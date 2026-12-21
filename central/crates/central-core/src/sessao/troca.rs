//! Máquina de troca de VM (porte de `MaquinaTrocaVm.cs`) e estado persistido em `troca.json`.
//!
//! Ordem dos passos: AguardandoFimLoteOuCheckpoint → SincronizandoEConfirmando →
//! ParandoPonteTelegram → EncerrandoSessao → ConfirmandoAusencia → LiberandoNovaReserva.
//! Os passos podem repetir ao retomar. Antes do encerramento, cancelar deixa a sessão atual.
//!
//! Uma operação por vez: `iniciar`, `retomar` e `cancelar_antes_do_encerramento` disputam a
//! mesma guarda. Divergência do C#: no WPF o cancelamento não tinha essa guarda e podia gravar
//! "Cancelada" enquanto a troca ainda rodava. Aqui ele devolve `OperacaoEmAndamento`.

use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::Mutex;

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::serial::{self, EnumSerial};
use super::{bloquear, ErroSessao};
use crate::arquivo::{gravar_texto, ErroEscrita};
use crate::drive::{desserializar_sem_caixa, hex_aleatorio, texto_sem_bom, Relogio, RelogioSistema};
use crate::vm::ModalidadeVm;

/// Estados da troca (`EstadoPassoTroca`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPassoTroca {
    NaoIniciada,
    AguardandoFimLoteOuCheckpoint,
    SincronizandoEConfirmando,
    ParandoPonteTelegram,
    EncerrandoSessao,
    ConfirmandoAusencia,
    LiberandoNovaReserva,
    Concluida,
    Interrompida,
    Cancelada,
}

impl EnumSerial for EstadoPassoTroca {
    const VARIANTES: &'static [Self] = &[
        EstadoPassoTroca::NaoIniciada,
        EstadoPassoTroca::AguardandoFimLoteOuCheckpoint,
        EstadoPassoTroca::SincronizandoEConfirmando,
        EstadoPassoTroca::ParandoPonteTelegram,
        EstadoPassoTroca::EncerrandoSessao,
        EstadoPassoTroca::ConfirmandoAusencia,
        EstadoPassoTroca::LiberandoNovaReserva,
        EstadoPassoTroca::Concluida,
        EstadoPassoTroca::Interrompida,
        EstadoPassoTroca::Cancelada,
    ];

    fn nome(self) -> &'static str {
        match self {
            EstadoPassoTroca::NaoIniciada => "NaoIniciada",
            EstadoPassoTroca::AguardandoFimLoteOuCheckpoint => "AguardandoFimLoteOuCheckpoint",
            EstadoPassoTroca::SincronizandoEConfirmando => "SincronizandoEConfirmando",
            EstadoPassoTroca::ParandoPonteTelegram => "ParandoPonteTelegram",
            EstadoPassoTroca::EncerrandoSessao => "EncerrandoSessao",
            EstadoPassoTroca::ConfirmandoAusencia => "ConfirmandoAusencia",
            EstadoPassoTroca::LiberandoNovaReserva => "LiberandoNovaReserva",
            EstadoPassoTroca::Concluida => "Concluida",
            EstadoPassoTroca::Interrompida => "Interrompida",
            EstadoPassoTroca::Cancelada => "Cancelada",
        }
    }
}

/// Ordem dos seis passos que podem ser repetidos (`OrdemPassos`).
const ORDEM_PASSOS: [EstadoPassoTroca; 6] = [
    EstadoPassoTroca::AguardandoFimLoteOuCheckpoint,
    EstadoPassoTroca::SincronizandoEConfirmando,
    EstadoPassoTroca::ParandoPonteTelegram,
    EstadoPassoTroca::EncerrandoSessao,
    EstadoPassoTroca::ConfirmandoAusencia,
    EstadoPassoTroca::LiberandoNovaReserva,
];

const MOTIVO_CANCELADA: &str = "Troca cancelada antes do encerramento; sessão atual mantida.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusExecucaoPasso {
    Concluido,
    Falhou,
    Desconhecido,
}

/// Resultado de um passo (`ResultadoPassoTroca`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoPassoTroca {
    pub status: StatusExecucaoPasso,
    pub mensagem: String,
    pub proxima_acao: Option<String>,
}

impl ResultadoPassoTroca {
    pub fn ok(mensagem: impl Into<String>) -> Self {
        Self {
            status: StatusExecucaoPasso::Concluido,
            mensagem: mensagem.into(),
            proxima_acao: None,
        }
    }

    pub fn falha(mensagem: impl Into<String>, proxima_acao: impl Into<String>) -> Self {
        Self {
            status: StatusExecucaoPasso::Falhou,
            mensagem: mensagem.into(),
            proxima_acao: Some(proxima_acao.into()),
        }
    }

    pub fn desconhecido(mensagem: impl Into<String>, proxima_acao: impl Into<String>) -> Self {
        Self {
            status: StatusExecucaoPasso::Desconhecido,
            mensagem: mensagem.into(),
            proxima_acao: Some(proxima_acao.into()),
        }
    }
}

/// Conteúdo de `troca.json` (`EstadoTrocaVmPersistido`). Nomes de campo iguais aos do WPF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoTrocaVmPersistido {
    pub id_troca: String,
    #[serde(with = "serial::enumerado")]
    pub origem: ModalidadeVm,
    #[serde(with = "serial::enumerado")]
    pub destino: ModalidadeVm,
    #[serde(with = "serial::enumerado")]
    pub estado_atual: EstadoPassoTroca,
    #[serde(with = "serial::enumerado_opcional")]
    pub proximo_passo: Option<EstadoPassoTroca>,
    #[serde(with = "serial::enumerado_lista")]
    pub passos_concluidos: Vec<EstadoPassoTroca>,
    pub motivo: Option<String>,
    pub proxima_acao: Option<String>,
    #[serde(serialize_with = "serial::datetime_fixo")]
    pub atualizado_em: DateTime<FixedOffset>,
    pub nova_reserva_liberada: bool,
}

/// Erro de um passo, equivalente a uma exceção no C#: `Cancelado` é `OperationCanceledException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroPasso {
    Cancelado,
    Outro(String),
}

/// Os seis passos da troca (`IPassosTrocaVm`). Cada um devolve o resultado ou um erro.
pub trait IPassosTrocaVm: Send + Sync {
    fn aguardar_fim_lote_ou_checkpoint(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send;
    fn sincronizar_e_confirmar(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send;
    fn parar_ponte_telegram(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send;
    fn encerrar_sessao(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send;
    fn confirmar_ausencia(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send;
    fn liberar_nova_reserva(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send;
}

/// Permite compartilhar um conjunto de passos (útil para inspecionar chamadas nos testes).
impl<T: IPassosTrocaVm + ?Sized> IPassosTrocaVm for Arc<T> {
    fn aguardar_fim_lote_ou_checkpoint(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
        (**self).aguardar_fim_lote_ou_checkpoint(cancelamento)
    }

    fn sincronizar_e_confirmar(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
        (**self).sincronizar_e_confirmar(cancelamento)
    }

    fn parar_ponte_telegram(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
        (**self).parar_ponte_telegram(cancelamento)
    }

    fn encerrar_sessao(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
        (**self).encerrar_sessao(cancelamento)
    }

    fn confirmar_ausencia(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
        (**self).confirmar_ausencia(cancelamento)
    }

    fn liberar_nova_reserva(
        &self,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
        (**self).liberar_nova_reserva(cancelamento)
    }
}

/// Armazenamento do estado da troca (`IArmazenamentoEstadoTroca`).
pub trait IArmazenamentoEstadoTroca: Send + Sync {
    fn carregar(&self) -> Option<EstadoTrocaVmPersistido>;
    fn salvar(&self, estado: &EstadoTrocaVmPersistido) -> Result<(), ErroEscrita>;
    fn limpar(&self) -> io::Result<()>;
}

/// Estado só em memória (`ArmazenamentoEstadoTrocaEmMemoria`).
#[derive(Debug, Default)]
pub struct ArmazenamentoEstadoTrocaEmMemoria {
    estado: Mutex<Option<EstadoTrocaVmPersistido>>,
}

impl ArmazenamentoEstadoTrocaEmMemoria {
    pub fn new() -> Self {
        Self::default()
    }
}

impl IArmazenamentoEstadoTroca for ArmazenamentoEstadoTrocaEmMemoria {
    fn carregar(&self) -> Option<EstadoTrocaVmPersistido> {
        bloquear(&self.estado).clone()
    }

    fn salvar(&self, estado: &EstadoTrocaVmPersistido) -> Result<(), ErroEscrita> {
        *bloquear(&self.estado) = Some(estado.clone());
        Ok(())
    }

    fn limpar(&self) -> io::Result<()> {
        *bloquear(&self.estado) = None;
        Ok(())
    }
}

/// Estado em `troca.json` (`ArmazenamentoEstadoTrocaArquivo`). Arquivo corrompido vira `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmazenamentoEstadoTrocaArquivo {
    caminho: PathBuf,
}

impl ArmazenamentoEstadoTrocaArquivo {
    pub fn new(caminho: impl Into<PathBuf>) -> Self {
        Self { caminho: caminho.into() }
    }
}

impl IArmazenamentoEstadoTroca for ArmazenamentoEstadoTrocaArquivo {
    fn carregar(&self) -> Option<EstadoTrocaVmPersistido> {
        let bytes = std::fs::read(&self.caminho).ok()?;
        desserializar_sem_caixa::<EstadoTrocaVmPersistido>(&texto_sem_bom(&bytes))
            .ok()
            .flatten()
    }

    fn salvar(&self, estado: &EstadoTrocaVmPersistido) -> Result<(), ErroEscrita> {
        let texto = serde_json::to_string_pretty(estado).map_err(|erro| ErroEscrita {
            caminho: self.caminho.clone(),
            origem: io::Error::other(erro),
        })?;
        gravar_texto(&self.caminho, &texto)
    }

    fn limpar(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.caminho) {
            Ok(()) => Ok(()),
            Err(erro) if erro.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(erro) => Err(erro),
        }
    }
}

/// Guarda que marca a operação como em andamento e a libera ao sair de escopo.
struct GuardaOperacao<'a>(&'a AtomicBool);

impl Drop for GuardaOperacao<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Porte de `MaquinaTrocaVm`.
pub struct MaquinaTrocaVm<P: IPassosTrocaVm, A: IArmazenamentoEstadoTroca> {
    passos: P,
    armazenamento: A,
    relogio: Box<dyn Relogio>,
    ocupada: AtomicBool,
    ao_progredir: Option<CallbackProgresso>,
}

/// Chamado a cada gravação de estado (`AoProgredir` do C#).
pub type CallbackProgresso = Box<dyn Fn(&EstadoTrocaVmPersistido) + Send + Sync>;

impl<P: IPassosTrocaVm, A: IArmazenamentoEstadoTroca> MaquinaTrocaVm<P, A> {
    pub fn new(passos: P, armazenamento: A) -> Self {
        Self {
            passos,
            armazenamento,
            relogio: Box::new(RelogioSistema),
            ocupada: AtomicBool::new(false),
            ao_progredir: None,
        }
    }

    /// Troca a fonte de tempo (testes usam um relógio fixo).
    pub fn com_relogio(mut self, relogio: Box<dyn Relogio>) -> Self {
        self.relogio = relogio;
        self
    }

    /// Callback chamado a cada gravação de estado (`AoProgredir`).
    pub fn com_ao_progredir(mut self, callback: impl Fn(&EstadoTrocaVmPersistido) + Send + Sync + 'static) -> Self {
        self.ao_progredir = Some(Box::new(callback) as CallbackProgresso);
        self
    }

    /// Estado gravado por último (`EstadoSalvo`).
    pub fn estado_salvo(&self) -> Option<EstadoTrocaVmPersistido> {
        self.armazenamento.carregar()
    }

    fn adquirir(&self) -> Result<GuardaOperacao<'_>, ErroSessao> {
        self.ocupada
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| ErroSessao::OperacaoEmAndamento)?;
        Ok(GuardaOperacao(&self.ocupada))
    }

    fn agora(&self) -> DateTime<FixedOffset> {
        self.relogio.agora_utc().fixed_offset()
    }

    fn registrar(&self, estado: &EstadoTrocaVmPersistido) -> Result<(), ErroSessao> {
        self.armazenamento.salvar(estado)?;
        if let Some(callback) = &self.ao_progredir {
            callback(estado);
        }
        Ok(())
    }

    /// Inicia uma troca nova. Falha se já houver uma pendente.
    pub async fn iniciar(
        &self,
        origem: ModalidadeVm,
        destino: ModalidadeVm,
        cancelamento: &CancellationToken,
    ) -> Result<EstadoTrocaVmPersistido, ErroSessao> {
        if origem == destino {
            return Err(ErroSessao::ModalidadesIguais);
        }

        let _guarda = self.adquirir()?;
        if let Some(pendente) = self.armazenamento.carregar() {
            if !matches!(
                pendente.estado_atual,
                EstadoPassoTroca::Concluida | EstadoPassoTroca::Cancelada
            ) {
                return Err(ErroSessao::TrocaPendente);
            }
        }

        let inicial = EstadoTrocaVmPersistido {
            id_troca: hex_aleatorio(16)?,
            origem,
            destino,
            estado_atual: EstadoPassoTroca::NaoIniciada,
            proximo_passo: Some(ORDEM_PASSOS[0]),
            passos_concluidos: Vec::new(),
            motivo: None,
            proxima_acao: None,
            atualizado_em: self.agora(),
            nova_reserva_liberada: false,
        };
        self.registrar(&inicial)?;
        self.executar_a_partir_de(inicial, cancelamento).await
    }

    /// Retoma a troca pendente. Antes do encerramento, repete tudo: a pessoa pode ter mexido na VM.
    pub async fn retomar(&self, cancelamento: &CancellationToken) -> Result<EstadoTrocaVmPersistido, ErroSessao> {
        let _guarda = self.adquirir()?;
        let mut salvo = self.armazenamento.carregar().ok_or(ErroSessao::SemTrocaPendente)?;

        if matches!(salvo.estado_atual, EstadoPassoTroca::Concluida | EstadoPassoTroca::Cancelada) {
            return Ok(salvo);
        }

        if !salvo.passos_concluidos.contains(&EstadoPassoTroca::EncerrandoSessao) {
            salvo.proximo_passo = Some(ORDEM_PASSOS[0]);
            salvo.passos_concluidos.clear();
        }

        self.executar_a_partir_de(salvo, cancelamento).await
    }

    /// Cancela a troca se o encerramento da sessão ainda não começou.
    pub fn cancelar_antes_do_encerramento(&self) -> Result<EstadoTrocaVmPersistido, ErroSessao> {
        let _guarda = self.adquirir()?;
        let salvo = self.armazenamento.carregar().ok_or(ErroSessao::SemTrocaEmAndamento)?;

        if salvo.estado_atual == EstadoPassoTroca::Concluida {
            return Ok(salvo);
        }

        let encerramento_iniciado = matches!(
            salvo.estado_atual,
            EstadoPassoTroca::EncerrandoSessao
                | EstadoPassoTroca::ConfirmandoAusencia
                | EstadoPassoTroca::LiberandoNovaReserva
        ) || salvo.passos_concluidos.contains(&EstadoPassoTroca::EncerrandoSessao);

        if encerramento_iniciado {
            return Err(ErroSessao::EncerramentoJaIniciado);
        }

        let cancelada = EstadoTrocaVmPersistido {
            estado_atual: EstadoPassoTroca::Cancelada,
            proximo_passo: None,
            motivo: Some(MOTIVO_CANCELADA.to_owned()),
            proxima_acao: Some("Continue usando a sessão atual ou inicie uma nova troca quando desejar.".to_owned()),
            atualizado_em: self.agora(),
            nova_reserva_liberada: false,
            ..salvo
        };
        self.registrar(&cancelada)?;
        Ok(cancelada)
    }

    /// Estado "Cancelada" gravado quando o cancelamento chega antes do encerramento.
    fn cancelada_antes_do_encerramento(&self, estado: &EstadoTrocaVmPersistido, concluidos: &[EstadoPassoTroca]) -> EstadoTrocaVmPersistido {
        EstadoTrocaVmPersistido {
            estado_atual: EstadoPassoTroca::Cancelada,
            proximo_passo: None,
            passos_concluidos: concluidos.to_vec(),
            motivo: Some(MOTIVO_CANCELADA.to_owned()),
            proxima_acao: Some("Continue usando a sessão atual.".to_owned()),
            atualizado_em: self.agora(),
            nova_reserva_liberada: false,
            ..estado.clone()
        }
    }

    async fn executar_a_partir_de(
        &self,
        mut estado: EstadoTrocaVmPersistido,
        cancelamento: &CancellationToken,
    ) -> Result<EstadoTrocaVmPersistido, ErroSessao> {
        let mut concluidos = estado.passos_concluidos.clone();
        let indice_inicial = estado
            .proximo_passo
            .and_then(|proximo| ORDEM_PASSOS.iter().position(|passo| *passo == proximo))
            .unwrap_or(concluidos.len());

        for passo in ORDEM_PASSOS.iter().copied().skip(indice_inicial) {
            let encerramento_ja_feito = concluidos.contains(&EstadoPassoTroca::EncerrandoSessao);
            let passo_sem_cancelamento = matches!(
                passo,
                EstadoPassoTroca::EncerrandoSessao
                    | EstadoPassoTroca::ConfirmandoAusencia
                    | EstadoPassoTroca::LiberandoNovaReserva
            );
            if cancelamento.is_cancelled() && !encerramento_ja_feito && !passo_sem_cancelamento {
                let cancelada = self.cancelada_antes_do_encerramento(&estado, &concluidos);
                self.registrar(&cancelada)?;
                return Ok(cancelada);
            }

            estado = EstadoTrocaVmPersistido {
                estado_atual: passo,
                proximo_passo: Some(passo),
                passos_concluidos: concluidos.clone(),
                motivo: None,
                proxima_acao: None,
                atualizado_em: self.agora(),
                ..estado
            };
            self.registrar(&estado)?;

            let resultado = match self.executar_passo(passo, cancelamento).await {
                Ok(resultado) => resultado,
                Err(ErroPasso::Cancelado)
                    if !encerramento_ja_feito
                        && matches!(
                            passo,
                            EstadoPassoTroca::AguardandoFimLoteOuCheckpoint
                                | EstadoPassoTroca::SincronizandoEConfirmando
                                | EstadoPassoTroca::ParandoPonteTelegram
                        ) =>
                {
                    let cancelada = self.cancelada_antes_do_encerramento(&estado, &concluidos);
                    self.registrar(&cancelada)?;
                    return Ok(cancelada);
                }
                Err(ErroPasso::Cancelado) => ResultadoPassoTroca::desconhecido(
                    format!("Erro inesperado no passo {passo:?}: operação cancelada"),
                    "Verifique a conexão e retome a troca quando o estado estiver estável.",
                ),
                Err(ErroPasso::Outro(mensagem)) => ResultadoPassoTroca::desconhecido(
                    format!("Erro inesperado no passo {passo:?}: {mensagem}"),
                    "Verifique a conexão e retome a troca quando o estado estiver estável.",
                ),
            };

            if resultado.status != StatusExecucaoPasso::Concluido {
                let interrompida = EstadoTrocaVmPersistido {
                    estado_atual: EstadoPassoTroca::Interrompida,
                    proximo_passo: Some(passo),
                    passos_concluidos: concluidos.clone(),
                    motivo: Some(resultado.mensagem),
                    proxima_acao: Some(
                        resultado
                            .proxima_acao
                            .unwrap_or_else(|| "Corrija o problema e retome a troca.".to_owned()),
                    ),
                    atualizado_em: self.agora(),
                    nova_reserva_liberada: false,
                    ..estado
                };
                self.registrar(&interrompida)?;
                return Ok(interrompida);
            }

            concluidos.push(passo);
        }

        let concluida = EstadoTrocaVmPersistido {
            estado_atual: EstadoPassoTroca::Concluida,
            proximo_passo: None,
            passos_concluidos: concluidos,
            motivo: Some("Troca concluída. A outra VM já pode ser aberta.".to_owned()),
            proxima_acao: None,
            atualizado_em: self.agora(),
            nova_reserva_liberada: true,
            ..estado
        };
        self.registrar(&concluida)?;
        Ok(concluida)
    }

    async fn executar_passo(
        &self,
        passo: EstadoPassoTroca,
        cancelamento: &CancellationToken,
    ) -> Result<ResultadoPassoTroca, ErroPasso> {
        match passo {
            EstadoPassoTroca::AguardandoFimLoteOuCheckpoint => {
                self.passos.aguardar_fim_lote_ou_checkpoint(cancelamento).await
            }
            EstadoPassoTroca::SincronizandoEConfirmando => self.passos.sincronizar_e_confirmar(cancelamento).await,
            EstadoPassoTroca::ParandoPonteTelegram => self.passos.parar_ponte_telegram(cancelamento).await,
            EstadoPassoTroca::EncerrandoSessao => self.passos.encerrar_sessao(cancelamento).await,
            EstadoPassoTroca::ConfirmandoAusencia => self.passos.confirmar_ausencia(cancelamento).await,
            EstadoPassoTroca::LiberandoNovaReserva => self.passos.liberar_nova_reserva(cancelamento).await,
            outro => Err(ErroPasso::Outro(format!("Passo de troca inválido: {outro:?}"))),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::drive::testes_comuns::RelogioFalso;
    use chrono::{TimeZone, Utc};

    /// Passos falsos: falham uma vez no índice indicado e registram cada chamada.
    struct PassosFalso {
        falha_uma_vez: Option<usize>,
        ja_falhou: AtomicBool,
        chamadas: Mutex<Vec<usize>>,
    }

    impl PassosFalso {
        fn com_falha_em(indice: usize) -> Arc<Self> {
            Arc::new(Self {
                falha_uma_vez: Some(indice),
                ja_falhou: AtomicBool::new(false),
                chamadas: Mutex::new(Vec::new()),
            })
        }

        fn chamadas(&self) -> Vec<usize> {
            bloquear(&self.chamadas).clone()
        }

        async fn executar(&self, indice: usize, nome: &str) -> Result<ResultadoPassoTroca, ErroPasso> {
            bloquear(&self.chamadas).push(indice);
            if !self.ja_falhou.load(Ordering::SeqCst) && self.falha_uma_vez == Some(indice) {
                self.ja_falhou.store(true, Ordering::SeqCst);
                return Ok(ResultadoPassoTroca::falha(
                    format!("Queda de rede no passo {nome}."),
                    "Reconecte e retome a troca.",
                ));
            }
            Ok(ResultadoPassoTroca::ok(format!("{nome} ok.")))
        }
    }

    impl IPassosTrocaVm for PassosFalso {
        fn aguardar_fim_lote_ou_checkpoint(
            &self,
            _c: &CancellationToken,
        ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
            self.executar(0, "checkpoint")
        }
        fn sincronizar_e_confirmar(
            &self,
            _c: &CancellationToken,
        ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
            self.executar(1, "sync")
        }
        fn parar_ponte_telegram(
            &self,
            _c: &CancellationToken,
        ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
            self.executar(2, "telegram")
        }
        fn encerrar_sessao(
            &self,
            _c: &CancellationToken,
        ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
            self.executar(3, "encerrar")
        }
        fn confirmar_ausencia(
            &self,
            _c: &CancellationToken,
        ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
            self.executar(4, "ausencia")
        }
        fn liberar_nova_reserva(
            &self,
            _c: &CancellationToken,
        ) -> impl Future<Output = Result<ResultadoPassoTroca, ErroPasso>> + Send {
            self.executar(5, "liberar")
        }
    }

    fn relogio() -> Box<dyn Relogio> {
        Box::new(RelogioFalso::new(Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap()))
    }

    /// C#: `SessaoTestes.MaquinaTroca_QuedaDeRedeEmCadaPasso_InterrompeSemPularERetoma` (Theory, 6 casos; linha 187).
    #[tokio::test]
    async fn maquina_queda_de_rede_em_cada_passo_interrompe_sem_pular_e_retoma() {
        let cancelamento = CancellationToken::new();
        for indice in 0..=5usize {
            let pasta = tempfile::tempdir().unwrap();
            let caminho = pasta.path().join(format!("troca-{indice}.json"));
            let passos = PassosFalso::com_falha_em(indice);
            let historico: Arc<Mutex<Vec<EstadoPassoTroca>>> = Arc::new(Mutex::new(Vec::new()));

            let h = Arc::clone(&historico);
            let maquina = MaquinaTrocaVm::new(Arc::clone(&passos), ArmazenamentoEstadoTrocaArquivo::new(&caminho))
                .com_relogio(relogio())
                .com_ao_progredir(move |e| bloquear(&h).push(e.estado_atual));

            let interrompida = maquina
                .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
                .await
                .unwrap();

            assert_eq!(interrompida.estado_atual, EstadoPassoTroca::Interrompida, "passo {indice}");
            assert!(!interrompida.nova_reserva_liberada);
            assert!(!interrompida.motivo.clone().unwrap_or_default().is_empty());
            assert!(!interrompida.proxima_acao.clone().unwrap_or_default().is_empty());
            assert_eq!(interrompida.passos_concluidos.len(), indice, "passo {indice}");
            assert!(bloquear(&historico).contains(&EstadoPassoTroca::Interrompida));

            // Retoma numa nova instância, como após reabrir o app.
            let maquina_retomada = MaquinaTrocaVm::new(Arc::clone(&passos), ArmazenamentoEstadoTrocaArquivo::new(&caminho));
            let concluida = maquina_retomada.retomar(&cancelamento).await.unwrap();

            assert_eq!(concluida.estado_atual, EstadoPassoTroca::Concluida, "passo {indice}");
            assert!(concluida.nova_reserva_liberada);
            assert_eq!(concluida.passos_concluidos.len(), 6, "passo {indice}");
        }
    }

    /// C#: `SessaoTestes.MaquinaTroca_RetomarAntesDeEncerrarSalvaDeNovoENaoSobrescrevePendente` (linha 216).
    #[tokio::test]
    async fn maquina_retomar_antes_de_encerrar_salva_de_novo_e_nao_sobrescreve_pendente() {
        let cancelamento = CancellationToken::new();
        let passos = PassosFalso::com_falha_em(3);
        let maquina = MaquinaTrocaVm::new(Arc::clone(&passos), ArmazenamentoEstadoTrocaEmMemoria::new());
        maquina
            .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
            .await
            .unwrap();

        let segunda = maquina
            .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
            .await;
        assert!(matches!(segunda, Err(ErroSessao::TrocaPendente)));

        maquina.retomar(&cancelamento).await.unwrap();
        assert_eq!(passos.chamadas(), [0, 1, 2, 3, 0, 1, 2, 3, 4, 5]);
    }

    /// C#: `SessaoTestes.MaquinaTroca_RetomarDepoisDeEncerrarNaoRepeteEncerramento` (linha 230).
    #[tokio::test]
    async fn maquina_retomar_depois_de_encerrar_nao_repete_encerramento() {
        let cancelamento = CancellationToken::new();
        let passos = PassosFalso::com_falha_em(4);
        let maquina = MaquinaTrocaVm::new(Arc::clone(&passos), ArmazenamentoEstadoTrocaEmMemoria::new());
        maquina
            .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
            .await
            .unwrap();
        maquina.retomar(&cancelamento).await.unwrap();
        assert_eq!(passos.chamadas(), [0, 1, 2, 3, 4, 4, 5]);
    }

    /// C#: `SessaoTestes.MaquinaTroca_CancelarAntesDoEncerramentoMantemSessao` (linha 240).
    #[tokio::test]
    async fn maquina_cancelar_antes_do_encerramento_mantem_sessao() {
        let cancelamento = CancellationToken::new();
        let maquina = MaquinaTrocaVm::new(PassosFalso::com_falha_em(1), ArmazenamentoEstadoTrocaEmMemoria::new());
        let interrompida = maquina
            .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
            .await
            .unwrap();
        assert_eq!(interrompida.estado_atual, EstadoPassoTroca::Interrompida);

        let cancelada = maquina.cancelar_antes_do_encerramento().unwrap();
        assert_eq!(cancelada.estado_atual, EstadoPassoTroca::Cancelada);
        assert!(!cancelada.nova_reserva_liberada);

        // Depois do encerramento (índice 4 falha), não se pode mais cancelar.
        let maquina2 = MaquinaTrocaVm::new(PassosFalso::com_falha_em(4), ArmazenamentoEstadoTrocaEmMemoria::new());
        maquina2
            .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
            .await
            .unwrap();
        assert!(matches!(
            maquina2.cancelar_antes_do_encerramento(),
            Err(ErroSessao::EncerramentoJaIniciado)
        ));
    }

    /// Complemento: cancelamento antes do encerramento grava "Cancelada" com a mensagem do C#.
    #[tokio::test]
    async fn cancelamento_do_token_antes_do_encerramento_grava_cancelada() {
        let cancelamento = CancellationToken::new();
        cancelamento.cancel();
        let passos = PassosFalso::com_falha_em(99);
        let maquina = MaquinaTrocaVm::new(Arc::clone(&passos), ArmazenamentoEstadoTrocaEmMemoria::new());

        let cancelada = maquina
            .iniciar(ModalidadeVm::OpenCode, ModalidadeVm::Midia, &cancelamento)
            .await
            .unwrap();
        assert_eq!(cancelada.estado_atual, EstadoPassoTroca::Cancelada);
        assert_eq!(cancelada.motivo.as_deref(), Some(MOTIVO_CANCELADA));
        assert!(passos.chamadas().is_empty());
    }

    /// Complemento: `troca.json` grava enums como índice (como o WPF) e lê índice ou nome.
    #[test]
    fn troca_json_usa_formato_do_wpf_e_aceita_indice_numerico() {
        let estado = EstadoTrocaVmPersistido {
            id_troca: "troca-EXEMPLO-01".into(),
            origem: ModalidadeVm::OpenCode,
            destino: ModalidadeVm::Midia,
            estado_atual: EstadoPassoTroca::EncerrandoSessao,
            proximo_passo: Some(EstadoPassoTroca::ConfirmandoAusencia),
            passos_concluidos: vec![
                EstadoPassoTroca::AguardandoFimLoteOuCheckpoint,
                EstadoPassoTroca::SincronizandoEConfirmando,
            ],
            motivo: None,
            proxima_acao: Some("Confirmar no navegador".into()),
            atualizado_em: FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 5, 10, 14, 5, 0).unwrap(),
            nova_reserva_liberada: false,
        };
        let json = serde_json::to_string(&estado).unwrap();
        // Índices conforme a ordem do C# (NaoIniciada=0): origem OpenCode=0; destino Midia=1;
        // EncerrandoSessao=4; ConfirmandoAusencia=5; passos AguardandoFimLoteOuCheckpoint=1, SincronizandoEConfirmando=2.
        assert_eq!(
            json,
            r#"{"id_troca":"troca-EXEMPLO-01","origem":0,"destino":1,"estado_atual":4,"proximo_passo":5,"passos_concluidos":[1,2],"motivo":null,"proxima_acao":"Confirmar no navegador","atualizado_em":"2026-05-10T14:05:00+00:00","nova_reserva_liberada":false}"#
        );

        let ida_e_volta: EstadoTrocaVmPersistido = serde_json::from_str(&json).unwrap();
        assert_eq!(ida_e_volta, estado);

        // Leitura aceita também nomes (arquivos gerados à mão).
        let por_nome = json
            .replace(r#""origem":0"#, r#""origem":"OpenCode""#)
            .replace(r#""estado_atual":4"#, r#""estado_atual":"EncerrandoSessao""#);
        let lido_por_nome: EstadoTrocaVmPersistido = serde_json::from_str(&por_nome).unwrap();
        assert_eq!(lido_por_nome, estado);
    }

    /// Complemento: JSON literal no formato que o WPF grava (`WriteIndented`, índices, data com
    /// offset) é lido sem mudança e a Rust reconhece a troca pendente.
    #[test]
    fn troca_json_le_arquivo_gravado_pelo_wpf() {
        let pasta = tempfile::tempdir().unwrap();
        let caminho = pasta.path().join("troca.json");
        let do_wpf = "{\n  \"id_troca\": \"troca-EXEMPLO-02\",\n  \"origem\": 1,\n  \"destino\": 0,\n  \"estado_atual\": 2,\n  \"proximo_passo\": 2,\n  \"passos_concluidos\": [\n    1\n  ],\n  \"motivo\": null,\n  \"proxima_acao\": null,\n  \"atualizado_em\": \"2026-05-10T11:05:00.5-03:00\",\n  \"nova_reserva_liberada\": false\n}";
        std::fs::write(&caminho, do_wpf).unwrap();

        let lido = ArmazenamentoEstadoTrocaArquivo::new(&caminho)
            .carregar()
            .expect("deve ler o arquivo do WPF");
        assert_eq!(lido.id_troca, "troca-EXEMPLO-02");
        assert_eq!(lido.origem, ModalidadeVm::Midia);
        assert_eq!(lido.destino, ModalidadeVm::OpenCode);
        assert_eq!(lido.estado_atual, EstadoPassoTroca::SincronizandoEConfirmando);
        assert_eq!(lido.proximo_passo, Some(EstadoPassoTroca::SincronizandoEConfirmando));
        assert_eq!(lido.passos_concluidos, [EstadoPassoTroca::AguardandoFimLoteOuCheckpoint]);
        assert_eq!(lido.atualizado_em.offset().local_minus_utc(), -3 * 3600);
        assert_eq!(lido.atualizado_em.to_rfc3339(), "2026-05-10T11:05:00.500-03:00");
        assert!(!lido.nova_reserva_liberada);
    }

    /// Complemento: arquivo corrompido não derruba o app; a troca pendente simplesmente não existe.
    #[test]
    fn troca_json_corrompido_vira_sem_troca() {
        let pasta = tempfile::tempdir().unwrap();
        let caminho = pasta.path().join("troca.json");
        std::fs::write(&caminho, r#"{"id_troca":"x","estado_atual":"Inexistente"}"#).unwrap();
        assert!(ArmazenamentoEstadoTrocaArquivo::new(&caminho).carregar().is_none());
    }
}
