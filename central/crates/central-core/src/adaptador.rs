//! Adaptador da CLI colab e de colab-t3.sh (porte de `src/CentralColab.Core/Adaptador`).
//!
//! Regras:
//! - `wsl.exe` é chamado sempre com argumentos separados (`Vec<String>`), nunca com string de shell.
//!   O único texto fixo de shell é `bash -lc "colab usage"`, como no C#.
//! - Parâmetros vindos de fora são validados antes de qualquer processo: índice do perfil (1..7)
//!   e nome da distro (`validar_distro`). Recusa acontece sem chamar processo.
//! - Progresso do `--gui-start` chega por callbacks: cada linha é sanitizada, traduzida por
//!   `TradutorFaseColab` e a última fase fica disponível no resultado.
//! - Cancelamento da espera usa o `CancellationToken` do chamador; cancelar a reserva escreve `P`
//!   na entrada padrão do processo `--gui-start`, pelo mesmo caminho que a espera.
//! - Timeouts iguais ao C#: status 45 s, parar 150 s, consumo 75 s. O início não tem limite.
//! - Saídas expostas no resultado passam por `sanitizar` (URLs e e-mails somem).
//!
//! Diferenças em relação ao C# (ver também o relatório da migração):
//! - Testes usam `processos::falso::ExecutorFalso` para `executar` e uma porta própria
//!   (`IniciadorProcesso`) para o processo mantido aberto; o C# usava um executor falso único.
//! - O C# recusava distro vazia no construtor, mas aceitava qualquer texto não vazio. Aqui
//!   `validar_distro` também recusa caracteres fora de letras, números, espaço, ponto, hífen e
//!   sublinhado, e nomes que começam com hífen. Assim o nome nunca vira opção do `wsl.exe`.
//! - A pasta do launcher é recebida como parâmetro. `localizar_launcher` replica a busca do
//!   `LocalizadorLauncher` do App (pasta ao lado, subpasta `launcher` e pastas-pai).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, FixedOffset, Utc};
use tokio_util::sync::CancellationToken;

use crate::analisadores::consumo::{AnalisadorConsumoColab, EstadoConsumo, LeituraConsumo};
use crate::analisadores::perfis::{CatalogoPerfis, PerfilColab};
use crate::analisadores::sanitizador::sanitizar;
use crate::analisadores::status::{
    AnalisadorStatusColab, EstadoSessaoColab, StatusColab, TradutorFaseColab,
};
use crate::diagnostico::validar_distro;
use crate::processos::{
    CallbackLinha, EscritorEntrada, EstadoExecucaoProcesso, ExecutorAssincrono, ExecutorProcesso,
    ProcessoEmExecucao, RequisicaoProcesso, ResultadoProcesso,
};

/// Arquivos que identificam a pasta do launcher (`LocalizadorLauncher` do C#).
pub const ARQUIVO_BAT: &str = "Colab-T3.bat";
pub const ARQUIVO_SCRIPT: &str = "colab-t3.sh";

/// Tempos limite do C# (`ColabAdaptador`).
const TIMEOUT_STATUS: Duration = Duration::from_secs(45);
const TIMEOUT_PARAR: Duration = Duration::from_secs(150);
const TIMEOUT_RECONECTAR: Duration = Duration::from_secs(75);
/// A CLI espera 30 s pelo cofre bloqueado antes de dizer que falta login.
const TIMEOUT_CONSUMO: Duration = Duration::from_secs(75);

/// Callback que recebe a fase traduzida (`TradutorFaseColab`). Ligado ao progresso da interface.
pub type CallbackFase = Arc<dyn Fn(&str) + Send + Sync>;

/// Erros de configuração do adaptador. Recusados antes de qualquer processo.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErroAdaptador {
    #[error("{0}")]
    ParametroInvalido(String),
    #[error("{0}")]
    LauncherNaoEncontrado(String),
}

/// Escritor separado da entrada padrão. Pode ser clonado e usado enquanto o processo espera.
pub trait EscritorDeEntrada: Clone + Send + Sync + 'static {
    /// Escreve e espera. `false` se o pipe já estiver fechado ou a escrita falhar.
    fn escrever(&self, texto: &str) -> impl Future<Output = bool> + Send;
}

impl EscritorDeEntrada for EscritorEntrada {
    async fn escrever(&self, texto: &str) -> bool {
        EscritorEntrada::escrever(self, texto).await
    }
}

/// Porta para processos mantidos abertos (stdin usado pelo `--gui-start`).
///
/// `ExecutorProcesso` implementa com `iniciar`/`ProcessoEmExecucao`. Os testes usam uma falsa.
pub trait ProcessoIniciado: Send {
    type Escritor: EscritorDeEntrada;

    /// Verdadeiro enquanto a entrada padrão estiver aberta.
    fn entrada_aberta(&self) -> bool;
    /// Escritor separado da entrada (`None` se fechada). Escreve sem `&mut` do processo,
    /// então funciona enquanto `aguardar_conclusao` espera o fim.
    fn escritor_entrada(&self) -> Option<Self::Escritor>;
    /// Escreve na entrada padrão. Erros são ignorados, como no C#.
    fn escrever_entrada(&mut self, texto: &str) -> impl Future<Output = ()> + Send;
    /// Espera o fim do processo, com o mesmo contrato de `ProcessoEmExecucao::aguardar_conclusao`.
    fn aguardar_conclusao(
        &mut self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = ResultadoProcesso> + Send;
}

/// Executor que também inicia processos mantidos abertos. Espelha `IExecutorProcesso`.
pub trait IniciadorProcesso: ExecutorAssincrono {
    type Processo: ProcessoIniciado;

    /// `Err` traz a falha imediata (executável ausente, diretório inválido, spawn recusado).
    fn iniciar(
        &self,
        requisicao: &RequisicaoProcesso,
    ) -> impl Future<Output = Result<Self::Processo, ResultadoProcesso>> + Send;
}

impl ProcessoIniciado for ProcessoEmExecucao {
    type Escritor = EscritorEntrada;

    fn entrada_aberta(&self) -> bool {
        ProcessoEmExecucao::entrada_aberta(self)
    }

    fn escritor_entrada(&self) -> Option<EscritorEntrada> {
        ProcessoEmExecucao::separar_entrada(self)
    }

    async fn escrever_entrada(&mut self, texto: &str) {
        ProcessoEmExecucao::escrever_entrada(self, texto).await;
    }

    async fn aguardar_conclusao(&mut self, cancelamento: &CancellationToken) -> ResultadoProcesso {
        ProcessoEmExecucao::aguardar_conclusao(self, cancelamento).await
    }
}

impl IniciadorProcesso for ExecutorProcesso {
    type Processo = ProcessoEmExecucao;

    async fn iniciar(
        &self,
        requisicao: &RequisicaoProcesso,
    ) -> Result<ProcessoEmExecucao, ResultadoProcesso> {
        ExecutorProcesso::iniciar(self, requisicao).await
    }
}

/// Resultado de `consultar_status`. Espelha `ResultadoOperacaoStatus`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoOperacaoStatus {
    pub sucesso: bool,
    pub status: Option<StatusColab>,
    pub resultado: ResultadoProcesso,
    pub mensagem: String,
}

/// Resultado de `iniciar`. Espelha `ResultadoIniciar`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoIniciar {
    pub sucesso: bool,
    pub ja_em_andamento: bool,
    pub cancelada: bool,
    pub fase_final: Option<String>,
    pub resultado_processo: Option<ResultadoProcesso>,
    pub mensagem: String,
}

/// Resultado de `cancelar_reserva`. Espelha `ResultadoCancelarReserva`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoCancelarReserva {
    pub solicitado: bool,
    pub mensagem: String,
}

/// Resultado de `parar`. Espelha `ResultadoParar`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoParar {
    pub confirmada: bool,
    pub status_posterior: Option<StatusColab>,
    pub resultado_processo: Option<ResultadoProcesso>,
    pub mensagem: String,
}

/// Resultado de `reabrir_tunel` (`--reconnect-tunnel`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoReabrirTunel {
    pub sucesso: bool,
    pub status_posterior: Option<StatusColab>,
    pub resultado_processo: Option<ResultadoProcesso>,
    pub mensagem: String,
}

/// Estado compartilhado entre `iniciar` e `cancelar_reserva`.
struct EstadoReserva<W> {
    em_andamento: bool,
    cancelamento_solicitado: bool,
    /// Escritor da entrada do processo do início. Presente só enquanto a entrada estiver aberta.
    canal_entrada: Option<W>,
}

impl<W> EstadoReserva<W> {
    fn vazio() -> Self {
        Self {
            em_andamento: false,
            cancelamento_solicitado: false,
            canal_entrada: None,
        }
    }
}

/// Libera a reserva ao sair de `iniciar`, mesmo se o future for descartado (equivale ao `finally` do C#).
struct GuardaReserva<'a, W>(&'a Mutex<EstadoReserva<W>>);

impl<W> Drop for GuardaReserva<'_, W> {
    fn drop(&mut self) {
        let mut estado = trava(self.0);
        estado.em_andamento = false;
        estado.cancelamento_solicitado = false;
        estado.canal_entrada = None;
    }
}

/// Adaptador da CLI colab. Espelha `ColabAdaptador`.
pub struct ColabAdaptador<E: IniciadorProcesso> {
    porta: E,
    pasta_projeto: String,
    executavel_wsl: String,
    distro: String,
    relogio: Box<dyn Fn() -> DateTime<FixedOffset> + Send + Sync>,
    estado: Mutex<EstadoReserva<<E::Processo as ProcessoIniciado>::Escritor>>,
}

impl<E: IniciadorProcesso> ColabAdaptador<E> {
    /// Cria o adaptador. Recusa pasta, executável ou distro vazios, e distro fora das regras
    /// de `validar_distro`. Nenhum processo é chamado aqui.
    pub fn new(
        porta: E,
        pasta_projeto: &str,
        executavel_wsl: &str,
        distro: &str,
    ) -> Result<Self, ErroAdaptador> {
        if pasta_projeto.trim().is_empty() {
            return Err(ErroAdaptador::ParametroInvalido(
                "A pasta do projeto não pode ser vazia.".to_string(),
            ));
        }
        if executavel_wsl.trim().is_empty() {
            return Err(ErroAdaptador::ParametroInvalido(
                "O executável do WSL não pode ser vazio.".to_string(),
            ));
        }
        if distro.trim().is_empty() {
            return Err(ErroAdaptador::ParametroInvalido(
                "A distro não pode ser vazia.".to_string(),
            ));
        }
        let distro = validar_distro(Some(distro)).map_err(ErroAdaptador::ParametroInvalido)?;

        Ok(Self {
            porta,
            pasta_projeto: pasta_projeto.to_string(),
            executavel_wsl: executavel_wsl.trim().to_string(),
            distro,
            relogio: Box::new(|| Utc::now().fixed_offset()),
            estado: Mutex::new(EstadoReserva::vazio()),
        })
    }

    /// Troca o relógio (usado para `lida_em_utc` do consumo). Padrão: hora atual em UTC.
    pub fn com_relogio(
        mut self,
        relogio: impl Fn() -> DateTime<FixedOffset> + Send + Sync + 'static,
    ) -> Self {
        self.relogio = Box::new(relogio);
        self
    }

    /// `true` enquanto houver uma reserva em andamento. Espelha `InicioEmAndamento`.
    pub fn inicio_em_andamento(&self) -> bool {
        trava(&self.estado).em_andamento
    }

    /// Consulta o status (`--status-json`, timeout 45 s).
    pub async fn consultar_status(&self, cancelamento: &CancellationToken) -> ResultadoOperacaoStatus {
        let req = self.criar_requisicao(&["--status-json"], false, Some(TIMEOUT_STATUS), None, None);
        let resultado = self.porta.executar(&req, cancelamento).await;

        match AnalisadorStatusColab::analisar_linhas(&resultado.linhas_stdout) {
            Some(mut status) => {
                sanear_status(&mut status);
                let mensagem = if status.estado_sessao() == EstadoSessaoColab::Desconhecido {
                    "Status recebido, mas estado da sessão é desconhecido.".to_string()
                } else {
                    format!("Status consultado: {:?}.", status.estado_sessao())
                };
                ResultadoOperacaoStatus {
                    sucesso: resultado.sucesso(),
                    status: Some(status),
                    resultado: expor(resultado),
                    mensagem,
                }
            }
            None => {
                let mensagem = match resultado.estado {
                    EstadoExecucaoProcesso::ExecutavelAusente => "WSL não encontrado para consultar o status.",
                    EstadoExecucaoProcesso::TempoEsgotado => "Tempo esgotado ao consultar o status do Colab.",
                    EstadoExecucaoProcesso::Cancelado => "Consulta de status cancelada.",
                    _ => "Saída de status sem JSON válido.",
                }
                .to_string();
                ResultadoOperacaoStatus {
                    sucesso: false,
                    status: None,
                    resultado: expor(resultado),
                    mensagem,
                }
            }
        }
    }

    /// Inicia o perfil (`--gui-start`). Envia o índice e `s` na entrada padrão e espera o fim.
    ///
    /// `ao_receber_linha` recebe cada linha já sanitizada. `ao_mudar_fase` recebe cada fase
    /// reconhecida por `TradutorFaseColab`. O `cancelamento` encerra a espera e a árvore do processo.
    pub async fn iniciar(
        &self,
        perfil: &PerfilColab,
        ao_receber_linha: Option<CallbackLinha>,
        ao_mudar_fase: Option<CallbackFase>,
        cancelamento: &CancellationToken,
    ) -> ResultadoIniciar {
        // Valida antes da reserva: um perfil inválido não muda estado nem chama processo.
        if CatalogoPerfis::obter_por_indice(perfil.indice).is_none() {
            return ResultadoIniciar {
                sucesso: false,
                ja_em_andamento: false,
                cancelada: false,
                fase_final: None,
                resultado_processo: None,
                mensagem: "Perfil inválido: o índice deve estar entre 1 e 7.".to_string(),
            };
        }

        {
            let mut estado = trava(&self.estado);
            if estado.em_andamento {
                return ResultadoIniciar {
                    sucesso: false,
                    ja_em_andamento: true,
                    cancelada: false,
                    fase_final: None,
                    resultado_processo: None,
                    mensagem: "Operação de início já em andamento.".to_string(),
                };
            }
            estado.em_andamento = true;
            estado.cancelamento_solicitado = false;
        }
        let _reserva = GuardaReserva(&self.estado);

        let ultima_fase: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let tratar_linha: CallbackLinha = {
            let ultima_fase = Arc::clone(&ultima_fase);
            Arc::new(move |linha: &str| {
                let limpa = sanitizar(linha);
                // Mesma ordem do C#: primeiro a linha, depois a fase reconhecida.
                if let Some(cb) = &ao_receber_linha {
                    cb(&limpa);
                }
                if let Some(fase) = TradutorFaseColab::traduzir_linha(&limpa) {
                    *trava(&ultima_fase) = Some(fase.clone());
                    if let Some(cb) = &ao_mudar_fase {
                        cb(&fase);
                    }
                }
            })
        };

        let requisicao = self.criar_requisicao(
            &["--gui-start"],
            true,
            None,
            Some(Arc::clone(&tratar_linha)),
            Some(tratar_linha),
        );

        let resultado = match self.porta.iniciar(&requisicao).await {
            Err(falha) => falha,
            Ok(mut processo) => {
                if processo.entrada_aberta() {
                    // O escritor separado fica registrado antes das primeiras escritas. Um
                    // cancelamento que chegue agora escreve depois delas, na mesma ordem.
                    if let Some(escritor) = processo.escritor_entrada() {
                        trava(&self.estado).canal_entrada = Some(escritor);
                    }
                    processo
                        .escrever_entrada(&format!("{}\n", perfil.indice))
                        .await;
                    processo.escrever_entrada("s\n").await;
                }
                // Espera sem interrupção: o cancelamento escreve pelo escritor, em paralelo.
                processo.aguardar_conclusao(cancelamento).await
                // `processo` é descartado aqui: se ainda rodar, a árvore é encerrada (DisposeAsync).
            }
        };

        let pedido_cancelar = trava(&self.estado).cancelamento_solicitado;
        let sucesso = resultado.sucesso();
        // O script só sai com 0 quando a VM está pronta. Um cancelamento que chegou tarde não a desligou.
        let cancelada = !sucesso
            && (pedido_cancelar || resultado.estado == EstadoExecucaoProcesso::Cancelado);
        let mensagem = if sucesso {
            if pedido_cancelar {
                "O cancelamento chegou tarde: a VM está ligada e consumindo UC. Use Parar VM.".to_string()
            } else {
                format!("Perfil {} iniciado com sucesso.", perfil.nome)
            }
        } else if cancelada {
            "Reserva cancelada. Atualize o status para confirmar que nenhuma VM ficou ligada.".to_string()
        } else if resultado.estado == EstadoExecucaoProcesso::ExecutavelAusente {
            "WSL não encontrado para iniciar o Colab.".to_string()
        } else {
            "Falha ao iniciar o perfil no Colab.".to_string()
        };

        let fase_final = trava(&ultima_fase).clone();
        ResultadoIniciar {
            sucesso,
            ja_em_andamento: false,
            cancelada,
            fase_final,
            resultado_processo: Some(expor(resultado)),
            mensagem,
        }
    }

    /// Pede o cancelamento da reserva: escreve `P` no processo do início. Só vale com entrada aberta.
    pub async fn cancelar_reserva(&self) -> ResultadoCancelarReserva {
        let escritor = {
            let mut estado = trava(&self.estado);
            match (estado.em_andamento, estado.canal_entrada.clone()) {
                (true, Some(escritor)) => {
                    estado.cancelamento_solicitado = true;
                    escritor
                }
                _ => {
                    return ResultadoCancelarReserva {
                        solicitado: false,
                        mensagem: "Nenhuma reserva em andamento para cancelar.".to_string(),
                    };
                }
            }
        };

        // Escreve pelo escritor separado: não depende de o processo estar parado na espera.
        // Se o pipe já estiver fechado, a escrita falha, como no C#, e o cancelamento segue solicitado.
        escritor.escrever("P").await;

        ResultadoCancelarReserva {
            solicitado: true,
            mensagem: "Cancelamento solicitado.".to_string(),
        }
    }

    /// Para a VM com `--stop` (nunca `stop --all`) e confirma pelo status posterior (timeout 150 s).
    pub async fn parar(&self, cancelamento: &CancellationToken) -> ResultadoParar {
        let req = self.criar_requisicao(&["--stop"], false, Some(TIMEOUT_PARAR), None, None);
        let resultado = self.porta.executar(&req, cancelamento).await;

        if !resultado.sucesso() {
            return ResultadoParar {
                confirmada: false,
                status_posterior: None,
                resultado_processo: Some(expor(resultado)),
                mensagem: "Parada não confirmada: o comando --stop falhou.".to_string(),
            };
        }

        let status_posterior = self.consultar_status(cancelamento).await.status;
        let confirmada = status_posterior
            .as_ref()
            .is_some_and(StatusColab::confirmada_parada);
        let mensagem = if confirmada {
            "Parada confirmada: sessão fora da lista do Colab."
        } else {
            "Parada não confirmada: status posterior não confirmou sessão parada."
        };

        ResultadoParar {
            confirmada,
            status_posterior,
            resultado_processo: Some(expor(resultado)),
            mensagem: mensagem.to_string(),
        }
    }

    /// Reabre o túnel SSH local com `--reconnect-tunnel` (timeout 75 s) e consulta o status.
    pub async fn reabrir_tunel(&self, cancelamento: &CancellationToken) -> ResultadoReabrirTunel {
        let req = self.criar_requisicao(
            &["--reconnect-tunnel"],
            false,
            Some(TIMEOUT_RECONECTAR),
            None,
            None,
        );
        let resultado = self.porta.executar(&req, cancelamento).await;

        if !resultado.sucesso() {
            let mensagem = match resultado.estado {
                EstadoExecucaoProcesso::ExecutavelAusente => {
                    "WSL não encontrado para reabrir o túnel SSH."
                }
                EstadoExecucaoProcesso::TempoEsgotado => {
                    "Tempo esgotado ao tentar reabrir o túnel SSH."
                }
                EstadoExecucaoProcesso::Cancelado => "Reabertura do túnel SSH cancelada.",
                _ => "Não foi possível reabrir o túnel SSH. Confira se a VM segue ativa no Colab.",
            };
            let status_posterior = self.consultar_status(cancelamento).await.status;
            return ResultadoReabrirTunel {
                sucesso: false,
                status_posterior,
                resultado_processo: Some(expor(resultado)),
                mensagem: mensagem.to_string(),
            };
        }

        let status_posterior = self.consultar_status(cancelamento).await.status;
        let mensagem = if status_posterior
            .as_ref()
            .and_then(|s| s.api_windows_acessivel)
            == Some(true)
        {
            "Túnel SSH reaberto e API local confirmada."
        } else {
            "Comando de reabertura concluído, mas a API local ainda não foi confirmada no status."
        };

        ResultadoReabrirTunel {
            sucesso: true,
            status_posterior,
            resultado_processo: Some(expor(resultado)),
            mensagem: mensagem.to_string(),
        }
    }

    /// Consulta saldo e atribuições com `bash -lc "colab usage"` e stdin fechado (timeout 75 s).
    pub async fn consultar_consumo(&self, cancelamento: &CancellationToken) -> LeituraConsumo {
        let req = RequisicaoProcesso {
            executavel: self.executavel_wsl.clone(),
            argumentos: vec![
                "-d".to_string(),
                self.distro.clone(),
                "--".to_string(),
                "bash".to_string(),
                "-lc".to_string(),
                "colab usage".to_string(),
            ],
            manter_entrada_aberta: false,
            tempo_limite: Some(TIMEOUT_CONSUMO),
            ..RequisicaoProcesso::default()
        };

        let resultado = self.porta.executar(&req, cancelamento).await;
        let instante = (self.relogio)();

        let linhas: Vec<String> = resultado
            .linhas_stdout
            .iter()
            .chain(resultado.linhas_stderr.iter())
            .cloned()
            .collect();

        if resultado.estado == EstadoExecucaoProcesso::TempoEsgotado {
            let parcial = AnalisadorConsumoColab::analisar(&linhas, resultado.codigo_saida, instante);
            if parcial.estado == EstadoConsumo::AutenticacaoNecessaria {
                return parcial;
            }
        }

        if resultado.estado != EstadoExecucaoProcesso::Concluido {
            let detalhe = match resultado.estado {
                EstadoExecucaoProcesso::ExecutavelAusente => "WSL não encontrado para consultar consumo.",
                EstadoExecucaoProcesso::TempoEsgotado => "Tempo esgotado ao consultar consumo do Colab.",
                EstadoExecucaoProcesso::Cancelado => "Consulta de consumo cancelada.",
                _ => "Falha ao executar colab usage.",
            };
            return LeituraConsumo {
                estado: EstadoConsumo::Indisponivel,
                saldo: None,
                taxa_horaria: None,
                atribuicoes_ativas: None,
                lida_em_utc: instante.with_timezone(&Utc),
                mensagem: Some(sanitizar(detalhe)),
                avisos: Vec::new(),
            };
        }

        AnalisadorConsumoColab::analisar(&linhas, resultado.codigo_saida, instante)
    }

    /// Monta o pedido de `colab-t3.sh` com argumentos separados. O caminho e a distro são
    /// valores já validados, e cada um vai como um argumento próprio.
    fn criar_requisicao(
        &self,
        argumentos_script: &[&str],
        manter_entrada_aberta: bool,
        tempo_limite: Option<Duration>,
        ao_receber_stdout: Option<CallbackLinha>,
        ao_receber_stderr: Option<CallbackLinha>,
    ) -> RequisicaoProcesso {
        let mut argumentos = vec![
            "-d".to_string(),
            self.distro.clone(),
            "--cd".to_string(),
            self.pasta_projeto.clone(),
            "--".to_string(),
            "bash".to_string(),
            "./colab-t3.sh".to_string(),
        ];
        argumentos.extend(argumentos_script.iter().map(|argumento| argumento.to_string()));

        RequisicaoProcesso {
            executavel: self.executavel_wsl.clone(),
            argumentos,
            manter_entrada_aberta,
            tempo_limite,
            ao_receber_stdout,
            ao_receber_stderr,
            ..RequisicaoProcesso::default()
        }
    }
}

/// Sanitiza as saídas antes de expô-las (URLs e e-mails somem).
fn expor(mut resultado: ResultadoProcesso) -> ResultadoProcesso {
    for linha in resultado
        .linhas_stdout
        .iter_mut()
        .chain(resultado.linhas_stderr.iter_mut())
    {
        *linha = sanitizar(linha.as_str());
    }
    resultado.mensagem_erro = resultado.mensagem_erro.map(|mensagem| sanitizar(&mensagem));
    resultado
}

/// Sanitiza os campos de texto livre do status. A análise usa a linha bruta (o JSON
/// quebraria se a sanitização rodasse antes).
fn sanear_status(status: &mut StatusColab) {
    let campos = [
        &mut status.estado_bruto,
        &mut status.perfil,
        &mut status.modelo,
        &mut status.gpu_solicitada,
        &mut status.gpu_real,
        &mut status.processador_ollama,
        &mut status.status_telemetria,
        &mut status.status_tunel,
        &mut status.fase,
    ];
    for campo in campos {
        if let Some(texto) = campo.as_mut() {
            *texto = sanitizar(texto.as_str());
        }
    }
    // Nunca passa `endpoint_url` por `sanitizar()` (que apaga URLs): reconstrói de `porta_local`.
    status.endpoint_url = status.porta_local.map(crate::tunel::endpoint_loopback);
    if let Some(status_consumo) = status.consumo.as_mut().and_then(|c| c.status.as_mut()) {
        *status_consumo = sanitizar(status_consumo.as_str());
    }
}

fn trava<T>(valor: &Mutex<T>) -> MutexGuard<'_, T> {
    valor.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `true` quando a pasta tem `Colab-T3.bat` e `colab-t3.sh` (`LocalizadorLauncher.ContemLauncher`).
pub fn contem_launcher(pasta: &Path) -> bool {
    pasta.is_dir() && pasta.join(ARQUIVO_BAT).is_file() && pasta.join(ARQUIVO_SCRIPT).is_file()
}

/// Procura a pasta do launcher a partir de `origem`: a própria pasta, `launcher\` dentro dela e,
/// depois, cada pasta-pai (com e sem `launcher\`). Mesma ordem do `LocalizadorLauncher` do App.
pub fn localizar_launcher(origem: &Path) -> Result<PathBuf, ErroAdaptador> {
    if contem_launcher(origem) {
        return Ok(origem.to_path_buf());
    }
    let subpasta = origem.join("launcher");
    if contem_launcher(&subpasta) {
        return Ok(subpasta);
    }
    for pai in origem.ancestors().skip(1) {
        if contem_launcher(pai) {
            return Ok(pai.to_path_buf());
        }
        let launcher_no_pai = pai.join("launcher");
        if contem_launcher(&launcher_no_pai) {
            return Ok(launcher_no_pai);
        }
    }
    Err(ErroAdaptador::LauncherNaoEncontrado(format!(
        "Arquivos do launcher ({ARQUIVO_BAT} e {ARQUIVO_SCRIPT}) não foram encontrados na pasta do aplicativo, em 'launcher\\' nem nas pastas-pai."
    )))
}

#[cfg(test)]
mod testes {
    use std::collections::VecDeque;

    use tokio::sync::oneshot;

    use super::*;
    use crate::processos::falso::ExecutorFalso;

    const JSON_PARADA: &str = r#"{"session_listed": false, "state": "stopped"}"#;
    const JSON_DESCONHECIDO: &str = r#"{"session_listed": null, "state": "unknown"}"#;
    const JSON_PRONTA: &str = r#"{"session_listed": true, "state": "ready", "profile_index": 7, "usage": {"status": "disponivel", "balance": 42.5, "hourly_rate": 1.2, "active_assignments": 1}}"#;

    /// Um processo iniciado pelo teste: entradas recebidas e o canal para concluí-lo.
    struct RegistroInicio {
        requisicao: RequisicaoProcesso,
        entradas: Arc<Mutex<Vec<String>>>,
        conclusao: Mutex<Option<oneshot::Sender<ResultadoProcesso>>>,
    }

    /// Porta de teste. `executar` delega ao `ExecutorFalso`; `iniciar` cria um processo falso.
    #[derive(Default)]
    struct PortaTeste {
        executor: ExecutorFalso,
        iniciados: Mutex<Vec<Arc<RegistroInicio>>>,
        falha_ao_iniciar: Mutex<Option<ResultadoProcesso>>,
        linhas_ao_iniciar: Mutex<VecDeque<String>>,
    }

    impl PortaTeste {
        fn requisicoes_iniciadas(&self) -> Vec<RequisicaoProcesso> {
            self.iniciados
                .lock()
                .unwrap()
                .iter()
                .map(|registro| registro.requisicao.clone())
                .collect()
        }

        fn entradas(&self, indice: usize) -> Vec<String> {
            self.iniciados.lock().unwrap()[indice].entradas.lock().unwrap().clone()
        }

        fn concluir(&self, indice: usize, resultado: ResultadoProcesso) {
            let registro = Arc::clone(&self.iniciados.lock().unwrap()[indice]);
            let envio = registro.conclusao.lock().unwrap().take().expect("processo já concluído");
            let _ = envio.send(resultado);
        }
    }

    impl ExecutorAssincrono for PortaTeste {
        async fn executar(
            &self,
            requisicao: &RequisicaoProcesso,
            cancelamento: &CancellationToken,
        ) -> ResultadoProcesso {
            self.executor.executar(requisicao, cancelamento).await
        }
    }

    impl IniciadorProcesso for PortaTeste {
        type Processo = ProcessoTeste;

        async fn iniciar(
            &self,
            requisicao: &RequisicaoProcesso,
        ) -> Result<ProcessoTeste, ResultadoProcesso> {
            let falha = self.falha_ao_iniciar.lock().unwrap().take();
            if let Some(falha) = falha {
                return Err(falha);
            }

            let linhas: Vec<String> = self.linhas_ao_iniciar.lock().unwrap().drain(..).collect();
            if let Some(callback) = &requisicao.ao_receber_stdout {
                for linha in &linhas {
                    callback(linha);
                }
            }

            let (envio, recebimento) = oneshot::channel();
            let entradas = Arc::new(Mutex::new(Vec::new()));
            self.iniciados.lock().unwrap().push(Arc::new(RegistroInicio {
                requisicao: requisicao.clone(),
                entradas: Arc::clone(&entradas),
                conclusao: Mutex::new(Some(envio)),
            }));

            Ok(ProcessoTeste {
                entrada_aberta: requisicao.manter_entrada_aberta,
                entradas,
                conclusao: recebimento,
            })
        }
    }

    /// Processo falso: a conclusão chega pelo canal que o teste aciona.
    struct ProcessoTeste {
        entrada_aberta: bool,
        entradas: Arc<Mutex<Vec<String>>>,
        conclusao: oneshot::Receiver<ResultadoProcesso>,
    }

    /// Escritor separado do processo falso: grava no mesmo registro de entradas.
    #[derive(Clone)]
    struct EscritorTeste {
        entradas: Arc<Mutex<Vec<String>>>,
    }

    impl EscritorDeEntrada for EscritorTeste {
        async fn escrever(&self, texto: &str) -> bool {
            self.entradas.lock().unwrap().push(texto.to_string());
            true
        }
    }

    impl ProcessoIniciado for ProcessoTeste {
        type Escritor = EscritorTeste;

        fn entrada_aberta(&self) -> bool {
            self.entrada_aberta
        }

        fn escritor_entrada(&self) -> Option<EscritorTeste> {
            self.entrada_aberta.then(|| EscritorTeste {
                entradas: Arc::clone(&self.entradas),
            })
        }

        async fn escrever_entrada(&mut self, texto: &str) {
            self.entradas.lock().unwrap().push(texto.to_string());
        }

        async fn aguardar_conclusao(&mut self, _cancelamento: &CancellationToken) -> ResultadoProcesso {
            // `Receiver` é cancel-safe: se a espera for interrompida pelo laço de comandos, nada se perde.
            match (&mut self.conclusao).await {
                Ok(resultado) => resultado,
                Err(_) => ResultadoProcesso::falha(EstadoExecucaoProcesso::FalhaAoIniciar, "sem conclusão"),
            }
        }
    }

    fn adaptador(porta: PortaTeste) -> ColabAdaptador<PortaTeste> {
        ColabAdaptador::new(porta, r"C:\projeto", "wsl.exe", "Ubuntu").expect("configuração válida")
    }

    fn relogio_fixo() -> impl Fn() -> DateTime<FixedOffset> + Send + Sync + 'static {
        let instante = DateTime::parse_from_rfc3339("2026-12-20T12:00:00+00:00").unwrap();
        move || instante
    }

    /// Espera o processo ser registrado pelo `iniciar`. O `sleep` cede o laço ao adaptador.
    async fn aguardar_inicio(porta: &PortaTeste) {
        for _ in 0..2000 {
            if !porta.iniciados.lock().unwrap().is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        panic!("o processo do início não foi iniciado a tempo");
    }

    fn lancar_inicio(
        a: &Arc<ColabAdaptador<PortaTeste>>,
        perfil: PerfilColab,
    ) -> tokio::task::JoinHandle<ResultadoIniciar> {
        let a = Arc::clone(a);
        tokio::spawn(async move { a.iniciar(&perfil, None, None, &CancellationToken::new()).await })
    }

    fn lista(argumentos: &[&str]) -> Vec<String> {
        argumentos.iter().map(|a| a.to_string()).collect()
    }

    /// C#: `ColabAdaptadorTests.IniciarAsync_EscreveIndiceES_MantemStdinAberto_EBloqueiaCliqueDuplo`.
    #[tokio::test]
    async fn iniciar_escreve_indice_e_s_mantem_stdin_aberto_e_bloqueia_clique_duplo() {
        let porta = PortaTeste::default();
        // Resposta do status consultado durante a reserva.
        porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_string()]));
        let a = Arc::new(adaptador(porta));

        let tarefa = lancar_inicio(&a, CatalogoPerfis::TODOS[0]);
        aguardar_inicio(&a.porta).await;

        assert!(a.inicio_em_andamento());
        let requisicoes = a.porta.requisicoes_iniciadas();
        assert_eq!(requisicoes.len(), 1);
        assert!(requisicoes[0].manter_entrada_aberta);
        assert_eq!(a.porta.entradas(0), vec!["1\n".to_string(), "s\n".to_string()]);
        assert_eq!(
            requisicoes[0].argumentos,
            lista(&["-d", "Ubuntu", "--cd", r"C:\projeto", "--", "bash", "./colab-t3.sh", "--gui-start"])
        );

        // Segundo clique: recusado sem novo processo.
        let segundo = a.iniciar(&CatalogoPerfis::TODOS[1], None, None, &CancellationToken::new()).await;
        assert!(!segundo.sucesso);
        assert!(segundo.ja_em_andamento);
        assert!(segundo.mensagem.contains("já em andamento"));
        assert_eq!(a.porta.requisicoes_iniciadas().len(), 1);

        // Status continua permitido durante a reserva.
        let status = a.consultar_status(&CancellationToken::new()).await;
        assert!(status.sucesso);
        assert_eq!(status.status.as_ref().map(|s| s.estado_sessao()),
            Some(crate::analisadores::status::EstadoSessaoColab::Pronta));

        // Cancelar envia "P" no stdin aberto.
        let cancelamento = a.cancelar_reserva().await;
        assert!(cancelamento.solicitado);
        assert!(a.porta.entradas(0).contains(&"P".to_string()));

        a.porta.concluir(0, ResultadoProcesso::concluido(1, vec![]));
        let resultado = tarefa.await.unwrap();
        assert!(resultado.cancelada);
        assert!(!a.inicio_em_andamento());
    }

    /// C#: `ColabAdaptadorTests.PararAsync_SoConfirmaComCodigoZeroESessionListedFalse_NuncaUsaAll`.
    #[tokio::test]
    async fn parar_so_confirma_com_codigo_zero_e_session_listed_false_nunca_usa_all() {
        // Caso confirmado: `--stop` com código 0 e status com session_listed false.
        let porta_ok = PortaTeste::default();
        porta_ok.executor.responder(ResultadoProcesso::concluido(0, vec![]));
        porta_ok.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_string()]));
        let adaptador_ok = adaptador(porta_ok);
        let ok = adaptador_ok.parar(&CancellationToken::new()).await;
        assert!(ok.confirmada);
        assert!(ok.mensagem.starts_with("Parada confirmada"));
        let chamadas_ok = adaptador_ok.porta.executor.chamadas();
        assert!(chamadas_ok.iter().all(|r| !r.argumentos.contains(&"--all".to_string())));
        assert!(chamadas_ok.iter().any(|r| r.argumentos.contains(&"--stop".to_string())));

        // Caso incerto: session_listed nulo nunca vira parada.
        let porta_incerta = PortaTeste::default();
        porta_incerta.executor.responder(ResultadoProcesso::concluido(0, vec![]));
        porta_incerta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_DESCONHECIDO.to_string()]));
        let adaptador_incerto = adaptador(porta_incerta);
        let incerto = adaptador_incerto.parar(&CancellationToken::new()).await;
        assert!(!incerto.confirmada);
        assert!(incerto.mensagem.contains("não confirmada"));
        assert!(adaptador_incerto
            .porta
            .executor
            .chamadas()
            .iter()
            .all(|r| !r.argumentos.contains(&"--all".to_string())));
    }

    /// C#: `ColabAdaptadorTests.ConsultarConsumoAsync_UsaBashLcComStdinFechado`.
    #[tokio::test]
    async fn consultar_consumo_usa_bash_lc_com_stdin_fechado() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(
            0,
            vec![
                "Current balance: 123.45 compute units".to_string(),
                "Usage rate: 4.20/hr".to_string(),
                "Active assignments: 1".to_string(),
            ],
        ));
        let a = ColabAdaptador::new(porta, r"C:\projeto", "wsl.exe", "Ubuntu")
            .unwrap()
            .com_relogio(relogio_fixo());

        let leitura = a.consultar_consumo(&CancellationToken::new()).await;

        let chamadas = a.porta.executor.chamadas();
        assert_eq!(chamadas.len(), 1);
        assert_eq!(chamadas[0].executavel, "wsl.exe");
        assert_eq!(chamadas[0].argumentos, lista(&["-d", "Ubuntu", "--", "bash", "-lc", "colab usage"]));
        assert!(!chamadas[0].manter_entrada_aberta);
        assert_eq!(leitura.estado, EstadoConsumo::Disponivel);
        assert_eq!(leitura.saldo, Some(123.45));
    }

    /// C#: `AdaptadorAuditoriaTestes.Cancelamento_tardio_nao_esconde_vm_ligada` (0, true, false).
    #[tokio::test]
    async fn cancelamento_tardio_com_codigo_zero_mantem_vm_ligada() {
        let a = Arc::new(adaptador(PortaTeste::default()));
        let tarefa = lancar_inicio(&a, CatalogoPerfis::TODOS[0]);
        aguardar_inicio(&a.porta).await;

        a.cancelar_reserva().await;
        a.porta.concluir(0, ResultadoProcesso::concluido(0, vec![]));

        let resultado = tarefa.await.unwrap();
        assert!(resultado.sucesso);
        assert!(!resultado.cancelada);
        assert!(resultado.mensagem.contains("VM está ligada"));
    }

    /// C#: `AdaptadorAuditoriaTestes.Cancelamento_tardio_nao_esconde_vm_ligada` (1, false, true).
    #[tokio::test]
    async fn cancelamento_com_codigo_um_vira_reserva_cancelada() {
        let a = Arc::new(adaptador(PortaTeste::default()));
        let tarefa = lancar_inicio(&a, CatalogoPerfis::TODOS[0]);
        aguardar_inicio(&a.porta).await;

        a.cancelar_reserva().await;
        a.porta.concluir(0, ResultadoProcesso::concluido(1, vec![]));

        let resultado = tarefa.await.unwrap();
        assert!(!resultado.sucesso);
        assert!(resultado.cancelada);
        assert!(resultado.mensagem.starts_with("Reserva cancelada"));
    }

    /// C#: `AdaptadorAuditoriaTestes.Tempo_esgotado_preserva_o_motivo_da_cli` (Keyring).
    #[tokio::test]
    async fn tempo_esgotado_com_keyring_vira_autenticacao_necessaria() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso {
            estado: EstadoExecucaoProcesso::TempoEsgotado,
            codigo_saida: None,
            linhas_stdout: vec![],
            linhas_stderr: vec![
                "Warning: Keyring 'Login' is locked; waiting on unlock prompt for 30s".to_string(),
            ],
            mensagem_erro: None,
        });
        let leitura = adaptador(porta).consultar_consumo(&CancellationToken::new()).await;

        assert_eq!(leitura.estado, EstadoConsumo::AutenticacaoNecessaria);
        assert_eq!(leitura.saldo, None);
    }

    /// C#: `AdaptadorAuditoriaTestes.Tempo_esgotado_preserva_o_motivo_da_cli` (sem resposta).
    #[tokio::test]
    async fn tempo_esgotado_sem_motivo_conhecido_vira_indisponivel() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso {
            estado: EstadoExecucaoProcesso::TempoEsgotado,
            codigo_saida: None,
            linhas_stdout: vec![],
            linhas_stderr: vec!["sem resposta".to_string()],
            mensagem_erro: None,
        });
        let leitura = adaptador(porta).consultar_consumo(&CancellationToken::new()).await;

        assert_eq!(leitura.estado, EstadoConsumo::Indisponivel);
        assert_eq!(leitura.saldo, None);
        assert_eq!(
            leitura.mensagem.as_deref(),
            Some("Tempo esgotado ao consultar consumo do Colab.")
        );
    }

    /// Adicional (sem análogo C#): perfil fora de 1..7 é recusado sem chamar processo.
    #[tokio::test]
    async fn perfil_fora_de_1_a_7_e_recusado_sem_chamar_processo() {
        for indice in [0_u32, 8, 99] {
            let a = adaptador(PortaTeste::default());
            let perfil = PerfilColab { indice, ..CatalogoPerfis::TODOS[0] };

            let resultado = a.iniciar(&perfil, None, None, &CancellationToken::new()).await;

            assert!(!resultado.sucesso, "índice {indice}");
            assert!(!resultado.ja_em_andamento);
            assert!(resultado.mensagem.starts_with("Perfil inválido"));
            assert!(a.porta.iniciados.lock().unwrap().is_empty(), "índice {indice}");
            assert!(a.porta.executor.chamadas().is_empty(), "índice {indice}");
            assert!(!a.inicio_em_andamento(), "perfil inválido não deve reservar");
        }
    }

    /// Adicional: distro e parâmetros vazios ou inválidos são recusados na construção, sem processo.
    #[test]
    fn distro_e_parametros_invalidos_sao_recusados_na_construcao() {
        let casos = [
            (r"C:\projeto", "wsl.exe", "Ubuntu; rm -rf /"),
            (r"C:\projeto", "wsl.exe", "-Ubuntu"),
            (r"C:\projeto", "wsl.exe", "   "),
            ("   ", "wsl.exe", "Ubuntu"),
            (r"C:\projeto", "", "Ubuntu"),
        ];
        for (pasta, executavel, distro) in casos {
            let recusado = matches!(
                ColabAdaptador::new(PortaTeste::default(), pasta, executavel, distro),
                Err(ErroAdaptador::ParametroInvalido(_))
            );
            assert!(recusado, "deveria recusar: pasta={pasta:?} exe={executavel:?} distro={distro:?}");
        }

        // Distro válida com espaços nas bordas é aceita e chega aparada ao wsl.exe.
        let aceito = ColabAdaptador::new(PortaTeste::default(), r"C:\projeto", "wsl.exe", " Ubuntu-22.04 ");
        assert!(aceito.is_ok());
    }

    /// Adicional: timeouts iguais ao C# (status 45 s, parar 150 s, consumo 75 s; início sem limite).
    #[tokio::test]
    async fn timeouts_sao_iguais_aos_do_csharp() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_string()]));
        porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_string()]));
        porta.executor.responder(ResultadoProcesso::concluido(0, vec![]));
        porta.executor.responder(ResultadoProcesso::concluido(0, vec![]));
        let a = adaptador(porta);
        let token = CancellationToken::new();

        a.consultar_status(&token).await;
        a.parar(&token).await; // --stop e, depois, status
        a.consultar_consumo(&token).await;

        let limites: Vec<Option<Duration>> = a
            .porta
            .executor
            .chamadas()
            .iter()
            .map(|r| r.tempo_limite)
            .collect();
        assert_eq!(
            limites,
            vec![
                Some(Duration::from_secs(45)),
                Some(Duration::from_secs(150)),
                Some(Duration::from_secs(45)),
                Some(Duration::from_secs(75)),
            ]
        );
    }

    /// Adicional: fases do `--gui-start` são traduzidas e a linha chega sanitizada ao usuário.
    #[tokio::test]
    async fn fases_do_gui_start_sao_traduzidas_e_linhas_sanitizadas() {
        let porta = PortaTeste::default();
        porta.linhas_ao_iniciar.lock().unwrap().extend([
            "Fase: Baixando modelo https://exemplo.com/arquivo?token=x".to_string(),
            "GPU alocada: L4".to_string(),
        ]);
        let a = Arc::new(adaptador(porta));

        let linhas_recebidas: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let fases_recebidas: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let linhas_cb = Arc::clone(&linhas_recebidas);
        let fases_cb = Arc::clone(&fases_recebidas);
        let ao_linha: CallbackLinha = Arc::new(move |linha: &str| {
            linhas_cb.lock().unwrap().push(linha.to_string());
        });
        let ao_fase: CallbackFase = Arc::new(move |fase: &str| {
            fases_cb.lock().unwrap().push(fase.to_string());
        });

        let a2 = Arc::clone(&a);
        let tarefa = tokio::spawn(async move {
            a2.iniciar(&CatalogoPerfis::TODOS[0], Some(ao_linha), Some(ao_fase), &CancellationToken::new())
                .await
        });
        aguardar_inicio(&a.porta).await;
        a.porta.concluir(0, ResultadoProcesso::concluido(0, vec![]));
        let resultado = tarefa.await.unwrap();

        assert_eq!(
            *fases_recebidas.lock().unwrap(),
            vec![
                "Baixando modelo [URL-REMOVIDA]".to_string(),
                "GPU real e VRAM verificadas".to_string(),
            ]
        );
        assert_eq!(resultado.fase_final.as_deref(), Some("GPU real e VRAM verificadas"));
        let linhas = linhas_recebidas.lock().unwrap();
        assert_eq!(linhas[0], "Fase: Baixando modelo [URL-REMOVIDA]");
        assert!(linhas.iter().all(|linha| !linha.contains("https://")));
    }

    /// Adicional: cancelar sem reserva não escreve nada e informa que não há o que cancelar.
    #[tokio::test]
    async fn cancelar_sem_reserva_nao_escreve_nada() {
        let a = adaptador(PortaTeste::default());

        let resultado = a.cancelar_reserva().await;

        assert!(!resultado.solicitado);
        assert_eq!(resultado.mensagem, "Nenhuma reserva em andamento para cancelar.");
        assert!(a.porta.iniciados.lock().unwrap().is_empty());
    }

    /// Adicional: WSL ausente no início vira a mensagem do C# e não deixa reserva aberta.
    #[tokio::test]
    async fn executavel_ausente_no_inicio_vira_mensagem_de_wsl() {
        let porta = PortaTeste::default();
        *porta.falha_ao_iniciar.lock().unwrap() = Some(ResultadoProcesso::falha(
            EstadoExecucaoProcesso::ExecutavelAusente,
            "Executável não encontrado: 'wsl.exe'.",
        ));
        let a = adaptador(porta);

        let resultado = a.iniciar(&CatalogoPerfis::TODOS[0], None, None, &CancellationToken::new()).await;

        assert!(!resultado.sucesso);
        assert!(!resultado.cancelada);
        assert_eq!(resultado.mensagem, "WSL não encontrado para iniciar o Colab.");
        assert!(!a.inicio_em_andamento());
    }

    /// Adicional: consumo com WSL ausente vira `Indisponivel` com a mensagem do C#.
    #[tokio::test]
    async fn consumo_com_wsl_ausente_vira_indisponivel() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::falha(
            EstadoExecucaoProcesso::ExecutavelAusente,
            "não encontrado",
        ));
        let leitura = adaptador(porta).consultar_consumo(&CancellationToken::new()).await;

        assert_eq!(leitura.estado, EstadoConsumo::Indisponivel);
        assert_eq!(
            leitura.mensagem.as_deref(),
            Some("WSL não encontrado para consultar consumo.")
        );
    }

    /// Adicional: `--stop` com código ≠ 0 não confirma e nem consulta o status depois.
    #[tokio::test]
    async fn parar_com_stop_falhando_nao_confirma_nem_consulta_status() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(1, vec![]));
        let a = adaptador(porta);

        let resultado = a.parar(&CancellationToken::new()).await;

        assert!(!resultado.confirmada);
        assert!(resultado.status_posterior.is_none());
        assert_eq!(resultado.mensagem, "Parada não confirmada: o comando --stop falhou.");
        assert_eq!(a.porta.executor.chamadas().len(), 1);
    }

    /// Adicional: saída de status sem JSON vira falha com mensagem, e a saída exposta vem sanitizada.
    #[tokio::test]
    async fn status_sem_json_vira_falha_e_saida_exposta_sanitizada() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(
            0,
            vec!["ver https://accounts.google.com/o/oauth2 para ana@exemplo.com.br".to_string()],
        ));
        let resultado = adaptador(porta).consultar_status(&CancellationToken::new()).await;

        assert!(!resultado.sucesso);
        assert!(resultado.status.is_none());
        assert_eq!(resultado.mensagem, "Saída de status sem JSON válido.");
        assert_eq!(
            resultado.resultado.linhas_stdout,
            vec!["ver [URL-REMOVIDA] para [EMAIL-REMOVIDO]".to_string()]
        );
    }

    /// Adicional: status válido vira mensagem com o estado e a sessão fica como `Pronta`.
    #[tokio::test]
    async fn status_valido_informa_o_estado_consultado() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_string()]));
        let resultado = adaptador(porta).consultar_status(&CancellationToken::new()).await;

        assert!(resultado.sucesso);
        assert_eq!(resultado.mensagem, "Status consultado: Pronta.");
    }

    fn dir_com_launcher(base: &Path) -> PathBuf {
        std::fs::create_dir_all(base).unwrap();
        std::fs::write(base.join(ARQUIVO_BAT), "").unwrap();
        std::fs::write(base.join(ARQUIVO_SCRIPT), "").unwrap();
        base.to_path_buf()
    }

    /// Adicional (porte de `LocalizadorLauncher.Localizar`): acha `launcher\` ao lado do executável.
    #[test]
    fn localizar_launcher_acha_subpasta_launcher_ao_lado() {
        let raiz = tempfile::tempdir().unwrap();
        let launcher = dir_com_launcher(&raiz.path().join("launcher"));

        let achado = localizar_launcher(raiz.path()).unwrap();

        assert_eq!(achado, launcher);
    }

    /// Adicional: sobe às pastas-pai quando a pasta do app não tem launcher.
    #[test]
    fn localizar_launcher_sobe_as_pastas_pai() {
        let raiz = tempfile::tempdir().unwrap();
        let launcher = dir_com_launcher(&raiz.path().join("launcher"));
        let origem = raiz.path().join("app").join("bin");
        std::fs::create_dir_all(&origem).unwrap();

        let achado = localizar_launcher(&origem).unwrap();

        assert_eq!(achado, launcher);
    }

    /// Adicional: sem nenhum launcher, a busca falha com a mensagem do C#.
    #[test]
    fn localizar_launcher_sem_arquivos_falha_com_mensagem() {
        let raiz = tempfile::tempdir().unwrap();

        match localizar_launcher(raiz.path()) {
            Err(ErroAdaptador::LauncherNaoEncontrado(mensagem)) => {
                assert!(mensagem.contains("não foram encontrados"));
            }
            outro => panic!("resultado inesperado: {outro:?}"),
        }
    }

    #[tokio::test]
    async fn reabrir_tunel_sucesso_consulta_status_e_preserva_endpoint_loopback() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(
            0,
            vec!["TUNEL_REABERTO: http://127.0.0.1:18100/v1 | gemma4:26b-a4b-it-q4_K_M".to_string()],
        ));
        let status_json = r#"{"session_listed": true, "state": "ready", "profile_index": 1, "local_port": 18100, "endpoint_url": "https://malicioso.example/v1", "windows_api_accessible": true, "tunnel_status": "open"}"#;
        porta
            .executor
            .responder(ResultadoProcesso::concluido(0, vec![status_json.to_string()]));

        let a = adaptador(porta);
        let resultado = a.reabrir_tunel(&CancellationToken::new()).await;

        assert!(resultado.sucesso);
        let status = resultado.status_posterior.expect("status posterior");
        assert_eq!(status.endpoint_url.as_deref(), Some("http://127.0.0.1:18100/v1"));
        assert_eq!(status.status_tunel.as_deref(), Some("open"));
        assert!(a.porta.executor.chamadas()[0]
            .argumentos
            .iter()
            .any(|arg| arg == "--reconnect-tunnel"));
    }

    #[tokio::test]
    async fn reabrir_tunel_falha_retorna_erro_e_status_posterior() {
        let porta = PortaTeste::default();
        porta.executor.responder(ResultadoProcesso::concluido(
            1,
            vec!["Sessao rgl-t3-gpu nao encontrada no Colab.".to_string()],
        ));
        porta
            .executor
            .responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_string()]));

        let resultado = adaptador(porta).reabrir_tunel(&CancellationToken::new()).await;

        assert!(!resultado.sucesso);
        assert!(resultado.mensagem.contains("Não foi possível reabrir o túnel SSH"));
        assert_eq!(
            resultado.status_posterior.map(|s| s.estado_sessao()),
            Some(EstadoSessaoColab::Parada)
        );
    }
}
