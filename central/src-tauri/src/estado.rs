//! Estado compartilhado da Central Colab: ajustes em uso, histórico e monitor de consumo.
//!
//! Espelha o `AjustesCompartilhados` e o `MonitorConsumo` do WPF: uma única cópia dos
//! ajustes em memória (o arquivo só é relido na inicialização) e um único monitor.
//!
//! O monitor fica atrás de uma trava assíncrona. Enquanto o laço de monitoramento a
//! segura, uma leitura avulsa é recusada com mensagem clara; ao parar, a trava volta.

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use central_core::analisadores::consumo::LeituraConsumo;
use central_core::ajustes::{AjustesUsuario, ArmazenamentoAjustes};
use central_core::consumo::{ConfiguracaoMonitoramentoConsumo, HistoricoConsumoJsonl, MonitorConsumo};
use tokio::sync::Mutex as MutexAssincrono;
use tokio_util::sync::CancellationToken;

use crate::consumo::AtualizacaoConsumo;
use crate::drive::SondaAtiva;

/// Pasta da Central dentro do `LocalApplicationData` (mesma do WPF).
pub const PASTA_APP: &str = "CentralColab";
/// Histórico de consumo, mesmo nome e pasta do WPF (`App.xaml.cs`).
pub const NOME_HISTORICO_CONSUMO: &str = "consumo.jsonl";

/// Estado da leitura de consumo que sobrevive entre comandos e eventos.
#[derive(Debug, Default)]
pub struct SituacaoConsumo {
    /// Última leitura válida (`UltimaLeituraValida` no C#).
    pub ultima_valida: Option<LeituraConsumo>,
    /// Quantas leituras válidas a sessão já teve (`_leiturasValidas` no WPF).
    pub leituras_validas: u32,
    /// Último resultado mostrado à interface.
    pub ultima: Option<AtualizacaoConsumo>,
    /// Operação de monitoramento em curso, se houver.
    pub operacao_ativa: Option<String>,
    /// Cancela a operação de monitoramento em curso.
    pub cancelamento: Option<CancellationToken>,
}

/// Dados mutáveis compartilhados com as tarefas de fundo.
#[derive(Debug)]
pub struct Compartilhado {
    pub ajustes: Mutex<AjustesUsuario>,
    pub situacao: Mutex<SituacaoConsumo>,
}

/// Estado gerenciado pelo Tauri (`app.manage`).
pub struct EstadoApp {
    pub armazenamento: ArmazenamentoAjustes,
    pub caminho_ajustes: PathBuf,
    pub caminho_historico: PathBuf,
    /// Aviso de leitura (ex.: arquivo corrompido restaurado). Persiste na sessão.
    pub aviso_leitura_ajustes: Option<String>,
    pub compartilhado: Arc<Compartilhado>,
    pub historico: Arc<HistoricoConsumoJsonl>,
    pub monitor: Arc<MutexAssincrono<MonitorConsumo>>,
    /// Raiz do cancelamento: cancelada ao fechar a janela, cancela tudo que nasceu dela.
    pub encerramento: CancellationToken,
    pub contador_operacoes: AtomicU64,
    /// Trava das operações do Drive (procurar, escolher pasta, sonda). Recusa a concorrente.
    pub operacao_drive: MutexAssincrono<()>,
    /// Sonda ativa do Drive. Compartilhada com as tarefas de bloqueio que a leem ou gravam.
    pub sonda: Arc<Mutex<Option<SondaAtiva>>>,
}

impl EstadoApp {
    /// Monta o estado a partir da pasta `LocalApplicationData` do usuário.
    pub fn carregar(pasta_local_app_data: PathBuf) -> Result<Self, String> {
        let caminho_ajustes = ArmazenamentoAjustes::caminho_padrao(&pasta_local_app_data);
        let caminho_historico = pasta_local_app_data
            .join(PASTA_APP)
            .join(NOME_HISTORICO_CONSUMO);

        let armazenamento = ArmazenamentoAjustes::new(caminho_ajustes.clone());
        let leitura = armazenamento.carregar();

        let historico = Arc::new(
            HistoricoConsumoJsonl::new(caminho_historico.clone()).map_err(|erro| erro.to_string())?,
        );
        let monitor = MonitorConsumo::new(
            ConfiguracaoMonitoramentoConsumo::default(),
            Some(Arc::clone(&historico)),
        );

        Ok(Self {
            armazenamento,
            caminho_ajustes,
            caminho_historico,
            aviso_leitura_ajustes: leitura.aviso,
            compartilhado: Arc::new(Compartilhado {
                ajustes: Mutex::new(leitura.ajustes),
                situacao: Mutex::new(SituacaoConsumo::default()),
            }),
            historico,
            monitor: Arc::new(MutexAssincrono::new(monitor)),
            encerramento: CancellationToken::new(),
            contador_operacoes: AtomicU64::new(0),
            operacao_drive: MutexAssincrono::new(()),
            sonda: Arc::new(Mutex::new(None)),
        })
    }

    /// Cancela toda consulta e monitoramento em curso (janela fechada).
    pub fn encerrar_consumo(&self) {
        self.encerramento.cancel();
    }
}

/// Trava síncrona que ignora envenenamento: o estado continua válido após um pânico isolado.
pub fn bloquear<T>(trava: &Mutex<T>) -> MutexGuard<'_, T> {
    trava.lock().unwrap_or_else(PoisonError::into_inner)
}
