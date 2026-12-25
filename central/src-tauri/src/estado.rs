//! Estado compartilhado da Central Colab: ajustes em uso, histórico e monitor de consumo.
//!
//! Espelha o `AjustesCompartilhados` e o `MonitorConsumo` do WPF: uma única cópia dos
//! ajustes em memória (o arquivo só é relido na inicialização) e um único monitor.
//!
//! O monitor fica atrás de uma trava assíncrona. Enquanto o laço de monitoramento a
//! segura, uma leitura avulsa é recusada com mensagem clara; ao parar, a trava volta.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use central_core::analisadores::consumo::LeituraConsumo;
use central_core::diagnostico::ConsultaDiagnostico;
use central_core::ajustes::{AjustesUsuario, ArmazenamentoAjustes};
use central_core::adaptador::ColabAdaptador;
use central_core::consumo::{ConfiguracaoMonitoramentoConsumo, HistoricoConsumoJsonl, MonitorConsumo};
use central_core::processos::ExecutorProcesso;
use central_core::sessao::{ControleSessaoColab, TravaInicioSessao};
use central_core::DISTRO_PADRAO;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex as MutexAssincrono;
use tokio_util::sync::CancellationToken;

use crate::consumo::AtualizacaoConsumo;
use crate::drive::SondaAtiva;
use crate::sessao::{AbridorUrl, ConfigSessao, ServicoSessao, EVENTO_TROCA};
use crate::vm_controle::{ControleVm, EVENTO_VM};
use crate::watchdog::{emissor_tauri, ServicoWatchdog};

/// Pasta da Central dentro do `LocalApplicationData` (mesma do WPF).
pub const PASTA_APP: &str = "CentralColab";
/// Histórico de consumo, mesmo nome e pasta do WPF (`App.xaml.cs`).
pub const NOME_HISTORICO_CONSUMO: &str = "consumo.jsonl";

/// Nome do WSL, igual ao usado pelo adaptador e pelo diagnóstico.
const EXECUTAVEL_WSL: &str = "wsl.exe";
/// Nome de `troca.json` dentro de `CentralColab` (mesmo do WPF).
pub const NOME_TROCA: &str = "troca.json";
const MENSAGEM_LAUNCHER_NAO_RESOLVIDO: &str = "Arquivos do launcher não encontrados.";

pub type ConsultaSessoes = ControleSessaoColab<ExecutorProcesso>;
pub type ControleVmReal = ControleVm<ExecutorProcesso, ConsultaSessoes>;
pub type ServicoSessaoReal = ServicoSessao<ConsultaSessoes>;

/// Abre o notebook com `explorer.exe` e um único argumento, como o resto da Central.
struct AbridorExplorer;

impl AbridorUrl for AbridorExplorer {
    fn abrir(&self, url: &str) -> io::Result<()> {
        crate::drive::abrir_no_explorador(url)
    }
}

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
    /// Consulta avulsa (`consumo_consultar`) em curso, se houver. Some enquanto ela roda, mesmo
    /// que a página que a pediu já tenha sido fechada.
    pub consulta_avulsa: Option<String>,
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
    /// Candidatas da última `drive_procurar`, na ordem da tela: a interface só manda o índice.
    pub candidatas_drive: Mutex<Vec<PathBuf>>,
    /// Pasta do launcher nos recursos do aplicativo, ou o motivo de não ter sido achada.
    pub launcher: Result<PathBuf, String>,
    /// Última verificação do diagnóstico. A exportação grava este relatório, não o que a tela mandar.
    pub ultimo_diagnostico: Mutex<Option<ConsultaDiagnostico>>,
    /// Janela do Tauri, conhecida só depois do `setup`. Os eventos de VM e troca saem por ela.
    pub app: Arc<OnceLock<AppHandle>>,
    pub consulta_sessoes: Arc<ConsultaSessoes>,
    /// Controle da VM (página Painel da VM).
    pub vm: Arc<ControleVmReal>,
    /// Watchdog periódico de VM, porta SSH local e API.
    pub watchdog: Arc<ServicoWatchdog>,
    /// Página Sessão: estado das VMs e troca.
    pub sessao: Arc<ServicoSessaoReal>,
    /// A pessoa já decidiu fechar: o próximo `CloseRequested` passa.
    pub fechamento_liberado: AtomicBool,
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

        let encerramento = CancellationToken::new();
        let app: Arc<OnceLock<AppHandle>> = Arc::new(OnceLock::new());
        let consulta_sessoes = Arc::new(
            ControleSessaoColab::new(ExecutorProcesso, EXECUTAVEL_WSL, None).map_err(|erro| erro.to_string())?,
        );
        let compartilhado = Arc::new(Compartilhado {
            ajustes: Mutex::new(leitura.ajustes),
            situacao: Mutex::new(SituacaoConsumo::default()),
        });
        let launcher = Err(MENSAGEM_LAUNCHER_NAO_RESOLVIDO.to_owned());
        let watchdog = Arc::new(ServicoWatchdog::new(
            encerramento.clone(),
            emissor_tauri(Arc::clone(&app)),
        ));
        let vm = montar_vm(&launcher, &consulta_sessoes, &watchdog, &encerramento, &app);
        let sessao = montar_sessao(
            &consulta_sessoes,
            pasta_local_app_data.join(PASTA_APP).join(NOME_TROCA),
            &compartilhado,
            &encerramento,
            &app,
        );

        Ok(Self {
            armazenamento,
            caminho_ajustes,
            caminho_historico,
            aviso_leitura_ajustes: leitura.aviso,
            compartilhado,
            historico,
            monitor: Arc::new(MutexAssincrono::new(monitor)),
            encerramento,
            contador_operacoes: AtomicU64::new(0),
            operacao_drive: MutexAssincrono::new(()),
            sonda: Arc::new(Mutex::new(None)),
            candidatas_drive: Mutex::new(Vec::new()),
            launcher,
            ultimo_diagnostico: Mutex::new(None),
            app,
            consulta_sessoes,
            vm,
            watchdog,
            sessao,
            fechamento_liberado: AtomicBool::new(false),
        })
    }

    /// Informa a pasta do launcher (ou por que não foi achada) e refaz o controle da VM com ela.
    pub fn com_launcher(mut self, launcher: Result<PathBuf, String>) -> Self {
        self.vm = montar_vm(
            &launcher,
            &self.consulta_sessoes,
            &self.watchdog,
            &self.encerramento,
            &self.app,
        );
        self.launcher = launcher;
        self
    }

    /// Liga os eventos de VM e de troca à janela. Chamado uma vez, no `setup`.
    pub fn definir_app(&self, handle: AppHandle) {
        let _ = self.app.set(handle);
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

/// Controle da VM com o adaptador do launcher, se ele foi achado. Cada instância do Tauri usa a
/// trava `Local\CentralColab.InicioSessao`: só uma reserva por vez, também entre janelas.
fn montar_vm(
    launcher: &Result<PathBuf, String>,
    consulta: &Arc<ConsultaSessoes>,
    watchdog: &Arc<ServicoWatchdog>,
    encerramento: &CancellationToken,
    app: &Arc<OnceLock<AppHandle>>,
) -> Arc<ControleVmReal> {
    let adaptador = match launcher {
        Ok(pasta) => ColabAdaptador::new(
            ExecutorProcesso,
            &pasta.to_string_lossy(),
            EXECUTAVEL_WSL,
            DISTRO_PADRAO,
        )
        .map_err(|erro| erro.to_string()),
        Err(motivo) => Err(motivo.clone()),
    };
    let app = Arc::clone(app);
    let vm = Arc::new(ControleVm::new(
        adaptador,
        Arc::clone(consulta),
        TravaInicioSessao::new(None),
        encerramento.clone(),
        Arc::new(move |evento| {
            if let Some(handle) = app.get() {
                let _ = handle.emit(EVENTO_VM, evento);
            }
        }),
    ));
    let watchdog_cb = Arc::clone(watchdog);
    let vm_weak = Arc::downgrade(&vm);
    vm.definir_ao_mudar_sessao(Arc::new(move |ativa| {
        if ativa {
            if let Some(vm_ref) = vm_weak.upgrade() {
                let _ = watchdog_cb.iniciar(vm_ref, None);
            }
        } else {
            let _ = watchdog_cb.parar();
        }
    }));
    vm
}

fn montar_sessao(
    consulta: &Arc<ConsultaSessoes>,
    caminho_troca: PathBuf,
    compartilhado: &Arc<Compartilhado>,
    encerramento: &CancellationToken,
    app: &Arc<OnceLock<AppHandle>>,
) -> Arc<ServicoSessaoReal> {
    let ajustes = Arc::clone(compartilhado);
    let app = Arc::clone(app);
    Arc::new(ServicoSessao::new(
        Arc::clone(consulta),
        caminho_troca,
        Arc::new(move || {
            let ajustes = bloquear(&ajustes.ajustes);
            ConfigSessao {
                raiz_drive: ajustes.raiz_drive.clone(),
                notebook_opencode: ajustes.notebook_opencode.clone(),
                notebook_midia: ajustes.notebook_midia.clone(),
            }
        }),
        Arc::new(AbridorExplorer),
        encerramento.clone(),
        Arc::new(move |evento| {
            if let Some(handle) = app.get() {
                let _ = handle.emit(EVENTO_TROCA, evento);
            }
        }),
    ))
}
