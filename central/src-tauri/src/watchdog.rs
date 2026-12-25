//! Watchdog automático da VM Colab, porta SSH local (`127.0.0.1:18100`) e API OpenAI-compatible.
//!
//! Roda em segundo plano em um loop Tokio cancelável, sem disputar nem interromper operações
//! manuais (`vm_iniciar`, `vm_parar`, `vm_reabrir_tunel`). Emite `vm://watchdog` a cada leitura.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use central_core::analisadores::status::EstadoSessaoColab;
use central_core::sessao::IControleSessao;
use central_core::tunel::{sondar_porta_local, ResultadoSondaPorta, PORTA_LOCAL_PADRAO};
use chrono::Utc;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::comum::NivelItem;
use crate::consumo::VERSAO_CONTRATO;
use crate::vm_controle::{texto_status_tunel, ControleVm, LeituraWatchdogVm, StatusVmDto};

/// Nome do evento emitido pelo watchdog a cada verificação.
pub const EVENTO_WATCHDOG: &str = "vm://watchdog";
/// Intervalo padrão do watchdog em segundos.
pub const INTERVALO_WATCHDOG_PADRAO_SEGUNDOS: u32 = 25;
pub const INTERVALO_WATCHDOG_MINIMO_SEGUNDOS: u32 = 10;
pub const INTERVALO_WATCHDOG_MAXIMO_SEGUNDOS: u32 = 300;
/// Timeout da sonda TCP/HTTP na porta local de loopback.
pub const TIMEOUT_SONDA_PORTA: Duration = Duration::from_secs(2);

pub type EmissorWatchdog = Arc<dyn Fn(SituacaoWatchdogDto) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TipoAlertaWatchdog {
    VmFechou,
    TunelCaiu,
    ApiSemResposta,
    FalhaConsulta,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertaWatchdogDto {
    pub tipo: TipoAlertaWatchdog,
    pub nivel: NivelItem,
    pub mensagem: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SondaPortaDto {
    pub versao_contrato: u8,
    pub porta: u16,
    pub endpoint_url: String,
    pub porta_aberta: bool,
    pub api_respondendo: bool,
    pub modelos: Vec<String>,
    pub latencia_ms: Option<u64>,
    pub detalhe: String,
}

impl From<ResultadoSondaPorta> for SondaPortaDto {
    fn from(valor: ResultadoSondaPorta) -> Self {
        Self {
            versao_contrato: VERSAO_CONTRATO,
            porta: valor.porta,
            endpoint_url: valor.endpoint_url,
            porta_aberta: valor.porta_aberta,
            api_respondendo: valor.api_respondendo,
            modelos: valor.modelos,
            latencia_ms: valor.latencia_ms,
            detalhe: valor.detalhe,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoTesteModeloDto {
    pub versao_contrato: u8,
    pub sucesso: bool,
    pub modelo: String,
    pub resposta: Option<String>,
    pub latencia_ms: Option<u64>,
    pub detalhe: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituacaoWatchdogDto {
    pub versao_contrato: u8,
    pub ativo: bool,
    pub intervalo_segundos: u32,
    pub verificando: bool,
    pub ultima_verificacao_utc: Option<String>,
    pub status_vm: Option<StatusVmDto>,
    pub sonda_porta: Option<SondaPortaDto>,
    pub alerta: Option<AlertaWatchdogDto>,
}

/// Garante que o intervalo fique entre 10 s e 300 s.
pub fn normalizar_intervalo(intervalo: Option<u32>) -> u32 {
    intervalo
        .unwrap_or(INTERVALO_WATCHDOG_PADRAO_SEGUNDOS)
        .clamp(INTERVALO_WATCHDOG_MINIMO_SEGUNDOS, INTERVALO_WATCHDOG_MAXIMO_SEGUNDOS)
}

/// Avalia se o watchdog deve exibir alerta para a pessoa.
pub fn avaliar_alerta_watchdog(
    estava_ativa: bool,
    parada_intencional: bool,
    status: Option<&StatusVmDto>,
    sonda: &ResultadoSondaPorta,
) -> Option<AlertaWatchdogDto> {
    let Some(status) = status else {
        return Some(AlertaWatchdogDto {
            tipo: TipoAlertaWatchdog::FalhaConsulta,
            nivel: NivelItem::Atencao,
            mensagem: "Não foi possível consultar o estado da VM no Colab nesta checagem.".to_owned(),
        });
    };

    if estava_ativa && !parada_intencional && status.estado == EstadoSessaoColab::Parada {
        return Some(AlertaWatchdogDto {
            tipo: TipoAlertaWatchdog::VmFechou,
            nivel: NivelItem::Erro,
            mensagem: "A VM do Colab fechou inesperadamente. A sessão não está mais ativa."
                .to_owned(),
        });
    }

    if matches!(
        status.estado,
        EstadoSessaoColab::Pronta | EstadoSessaoColab::Iniciando
    ) && !sonda.porta_aberta
    {
        return Some(AlertaWatchdogDto {
            tipo: TipoAlertaWatchdog::TunelCaiu,
            nivel: NivelItem::Atencao,
            mensagem: format!(
                "A VM segue ligada no Colab (consumindo UC), mas a porta SSH {} fechou. Clique em Reabrir túnel SSH ou Parar VM.",
                sonda.porta
            ),
        });
    }

    if status.estado == EstadoSessaoColab::Pronta
        && sonda.porta_aberta
        && !sonda.api_respondendo
    {
        return Some(AlertaWatchdogDto {
            tipo: TipoAlertaWatchdog::ApiSemResposta,
            nivel: NivelItem::Atencao,
            mensagem: format!(
                "A porta {} está aberta, mas a API do Ollama não respondeu. Confira o modelo ou reabra o túnel.",
                sonda.porta
            ),
        });
    }

    None
}

/// Refina os campos de porta/API/túnel de um `StatusVmDto` com a sonda TCP/HTTP real do PC.
pub fn combinar_status_com_sonda(
    mut status: StatusVmDto,
    sonda: &ResultadoSondaPorta,
) -> StatusVmDto {
    status.porta_local = sonda.porta;
    status.endpoint_url = sonda.endpoint_url.clone();
    status.porta_ssh_aberta = Some(sonda.porta_aberta);
    status.api_acessivel = Some(sonda.api_respondendo);

    let codigo = match status.estado {
        EstadoSessaoColab::Desconhecido => "desconhecido",
        EstadoSessaoColab::Parada => {
            if status.tunel_ativo == Some(true) || sonda.porta_aberta {
                "orfao"
            } else {
                "inativo"
            }
        }
        EstadoSessaoColab::Pronta
        | EstadoSessaoColab::Iniciando
        | EstadoSessaoColab::NaoRegistrada => {
            if sonda.porta_aberta && sonda.api_respondendo {
                "aberto"
            } else if sonda.porta_aberta {
                "somentePorta"
            } else {
                "fechado"
            }
        }
    };
    status.status_tunel = codigo.to_owned();
    status.status_tunel_texto = texto_status_tunel(codigo).to_owned();
    status
}

struct EstadoWatchdog {
    ativo: bool,
    intervalo_segundos: u32,
    verificando: bool,
    ultima_verificacao_utc: Option<String>,
    status_vm: Option<StatusVmDto>,
    sonda_porta: Option<SondaPortaDto>,
    alerta: Option<AlertaWatchdogDto>,
    cancelamento_laco: Option<CancellationToken>,
    tarefa: Option<JoinHandle<()>>,
}

impl Default for EstadoWatchdog {
    fn default() -> Self {
        Self {
            ativo: false,
            intervalo_segundos: INTERVALO_WATCHDOG_PADRAO_SEGUNDOS,
            verificando: false,
            ultima_verificacao_utc: None,
            status_vm: None,
            sonda_porta: None,
            alerta: None,
            cancelamento_laco: None,
            tarefa: None,
        }
    }
}

fn bloquear<T>(trava: &Mutex<T>) -> MutexGuard<'_, T> {
    trava.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Serviço gerenciado pelo Tauri que coordena o watchdog em segundo plano.
pub struct ServicoWatchdog {
    estado: Mutex<EstadoWatchdog>,
    encerramento: CancellationToken,
    emissor: EmissorWatchdog,
}

impl ServicoWatchdog {
    pub fn new(encerramento: CancellationToken, emissor: EmissorWatchdog) -> Self {
        Self {
            estado: Mutex::new(EstadoWatchdog::default()),
            encerramento,
            emissor,
        }
    }

    pub fn situacao(&self) -> SituacaoWatchdogDto {
        let estado = bloquear(&self.estado);
        Self::dto_de(&estado)
    }

    fn dto_de(estado: &EstadoWatchdog) -> SituacaoWatchdogDto {
        SituacaoWatchdogDto {
            versao_contrato: VERSAO_CONTRATO,
            ativo: estado.ativo,
            intervalo_segundos: estado.intervalo_segundos,
            verificando: estado.verificando,
            ultima_verificacao_utc: estado.ultima_verificacao_utc.clone(),
            status_vm: estado.status_vm.clone(),
            sonda_porta: estado.sonda_porta.clone(),
            alerta: estado.alerta.clone(),
        }
    }

    fn emitir_atual(&self) {
        let dto = self.situacao();
        (self.emissor)(dto);
    }

    /// Inicia (ou reinicia com novo intervalo) o loop periódico do watchdog.
    pub fn iniciar<E, C>(
        self: &Arc<Self>,
        vm: Arc<ControleVm<E, C>>,
        intervalo_segundos: Option<u32>,
    ) -> SituacaoWatchdogDto
    where
        E: central_core::adaptador::IniciadorProcesso + 'static,
        C: IControleSessao + 'static,
    {
        let intervalo = normalizar_intervalo(intervalo_segundos);
        let token = self.encerramento.child_token();

        let dto = {
            let mut estado = bloquear(&self.estado);
            if let Some(anterior) = estado.cancelamento_laco.take() {
                anterior.cancel();
            }
            if let Some(handle) = estado.tarefa.take() {
                handle.abort();
            }
            estado.ativo = true;
            estado.intervalo_segundos = intervalo;
            estado.cancelamento_laco = Some(token.clone());
            Self::dto_de(&estado)
        };
        (self.emissor)(dto.clone());

        let este = Arc::clone(self);
        let tarefa = tokio::spawn(async move {
            let periodo = Duration::from_secs(u64::from(intervalo));
            loop {
                este.executar_ciclo(&vm, &token).await;
                tokio::select! {
                    _ = token.cancelled() => break,
                    _ = tokio::time::sleep(periodo) => {}
                }
            }
        });

        let mut estado = bloquear(&self.estado);
        if estado.ativo && estado.cancelamento_laco.as_ref().is_some_and(|t| !t.is_cancelled()) {
            estado.tarefa = Some(tarefa);
        } else {
            tarefa.abort();
        }
        Self::dto_de(&estado)
    }

    /// Para o watchdog imediatamente.
    pub fn parar(&self) -> SituacaoWatchdogDto {
        let dto = {
            let mut estado = bloquear(&self.estado);
            if let Some(token) = estado.cancelamento_laco.take() {
                token.cancel();
            }
            if let Some(handle) = estado.tarefa.take() {
                handle.abort();
            }
            estado.ativo = false;
            estado.verificando = false;
            Self::dto_de(&estado)
        };
        (self.emissor)(dto.clone());
        dto
    }

    async fn executar_ciclo<E, C>(&self, vm: &Arc<ControleVm<E, C>>, token: &CancellationToken)
    where
        E: central_core::adaptador::IniciadorProcesso + 'static,
        C: IControleSessao + 'static,
    {
        if token.is_cancelled() {
            return;
        }
        {
            let mut estado = bloquear(&self.estado);
            if !estado.ativo {
                return;
            }
            estado.verificando = true;
        }
        self.emitir_atual();

        let leitura = vm.verificar_silencioso(token).await;
        let Some(leitura) = leitura else {
            let mut estado = bloquear(&self.estado);
            estado.verificando = false;
            let dto = Self::dto_de(&estado);
            drop(estado);
            (self.emissor)(dto);
            return;
        };

        if token.is_cancelled() {
            bloquear(&self.estado).verificando = false;
            return;
        }

        let porta = leitura
            .status
            .as_ref()
            .map(|s| s.porta_local)
            .unwrap_or(PORTA_LOCAL_PADRAO);
        let sonda = tokio::task::spawn_blocking(move || sondar_porta_local(porta, TIMEOUT_SONDA_PORTA))
            .await
            .unwrap_or_else(|_| ResultadoSondaPorta {
                porta,
                endpoint_url: central_core::tunel::endpoint_loopback(porta),
                porta_aberta: false,
                api_respondendo: false,
                modelos: Vec::new(),
                latencia_ms: None,
                detalhe: "Falha interna ao sondar a porta local.".to_owned(),
            });

        let dto = self.registrar_leitura(leitura, sonda);
        (self.emissor)(dto);
    }

    fn registrar_leitura(
        &self,
        leitura: LeituraWatchdogVm,
        sonda: ResultadoSondaPorta,
    ) -> SituacaoWatchdogDto {
        let alerta = avaliar_alerta_watchdog(
            leitura.estava_ativa,
            leitura.parada_intencional,
            leitura.status.as_ref(),
            &sonda,
        );
        let status_refinado = leitura
            .status
            .map(|status| combinar_status_com_sonda(status, &sonda));
        let mut estado = bloquear(&self.estado);
        estado.verificando = false;
        estado.ultima_verificacao_utc = Some(Utc::now().to_rfc3339());
        estado.status_vm = status_refinado;
        estado.sonda_porta = Some(SondaPortaDto::from(sonda));
        estado.alerta = alerta;
        Self::dto_de(&estado)
    }
}

/// Cria o emissor padrão ligado ao `AppHandle` do Tauri.
pub fn emissor_tauri(app: Arc<std::sync::OnceLock<AppHandle>>) -> EmissorWatchdog {
    Arc::new(move |situacao| {
        if let Some(handle) = app.get() {
            let _ = handle.emit(EVENTO_WATCHDOG, situacao);
        }
    })
}

#[cfg(test)]
mod testes {
    use central_core::tunel::endpoint_loopback;

    use super::*;

    fn status_fake(estado: EstadoSessaoColab, nivel: NivelItem) -> StatusVmDto {
        StatusVmDto {
            estado,
            estado_texto: "x".to_owned(),
            gpu_texto: "NVIDIA L4".to_owned(),
            vram_texto: "23.034 MiB".to_owned(),
            ollama_texto: "100% GPU".to_owned(),
            modelo: Some("gemma4:26b-a4b-it-q4_K_M".to_owned()),
            porta_local: PORTA_LOCAL_PADRAO,
            endpoint_url: endpoint_loopback(PORTA_LOCAL_PADRAO),
            tunel_ativo: Some(true),
            porta_ssh_aberta: Some(true),
            api_acessivel: Some(true),
            status_tunel: "aberto".to_owned(),
            status_tunel_texto: "Aberto e respondendo".to_owned(),
            ultima_leitura: None,
            perfil: Some("Gemma 4 26B Q4 / L4 (32K)".to_owned()),
            fase: Some("ready".to_owned()),
            nivel,
        }
    }

    fn sonda(porta_aberta: bool, api_respondendo: bool) -> ResultadoSondaPorta {
        ResultadoSondaPorta {
            porta: PORTA_LOCAL_PADRAO,
            endpoint_url: endpoint_loopback(PORTA_LOCAL_PADRAO),
            porta_aberta,
            api_respondendo,
            modelos: Vec::new(),
            latencia_ms: None,
            detalhe: "ok".to_owned(),
        }
    }

    #[test]
    fn normalizar_intervalo_aplica_limites_10_e_300() {
        assert_eq!(normalizar_intervalo(None), 25);
        assert_eq!(normalizar_intervalo(Some(2)), 10);
        assert_eq!(normalizar_intervalo(Some(999)), 300);
        assert_eq!(normalizar_intervalo(Some(45)), 45);
    }

    #[test]
    fn detecta_vm_fechada_inesperadamente() {
        let alerta = avaliar_alerta_watchdog(
            true,
            false,
            Some(&status_fake(EstadoSessaoColab::Parada, NivelItem::Ok)),
            &sonda(false, false),
        )
        .expect("deve alertar");

        assert_eq!(alerta.tipo, TipoAlertaWatchdog::VmFechou);
        assert_eq!(alerta.nivel, NivelItem::Erro);
    }

    #[test]
    fn parada_intencional_nao_gera_alerta_de_queda() {
        let alerta = avaliar_alerta_watchdog(
            true,
            true,
            Some(&status_fake(EstadoSessaoColab::Parada, NivelItem::Ok)),
            &sonda(false, false),
        );

        assert!(alerta.is_none());
    }

    #[test]
    fn detecta_tunel_caido_e_api_sem_resposta() {
        let caiu = avaliar_alerta_watchdog(
            true,
            false,
            Some(&status_fake(EstadoSessaoColab::Pronta, NivelItem::Ok)),
            &sonda(false, false),
        )
        .expect("tunel caiu");
        assert_eq!(caiu.tipo, TipoAlertaWatchdog::TunelCaiu);
        assert_eq!(caiu.nivel, NivelItem::Atencao);

        let sem_api = avaliar_alerta_watchdog(
            true,
            false,
            Some(&status_fake(EstadoSessaoColab::Pronta, NivelItem::Ok)),
            &sonda(true, false),
        )
        .expect("api sem resposta");
        assert_eq!(sem_api.tipo, TipoAlertaWatchdog::ApiSemResposta);
        assert_eq!(sem_api.nivel, NivelItem::Atencao);
    }

    #[test]
    fn sem_alerta_quando_vm_pronta_e_porta_e_api_estao_ativas() {
        let alerta = avaliar_alerta_watchdog(
            true,
            false,
            Some(&status_fake(EstadoSessaoColab::Pronta, NivelItem::Ok)),
            &sonda(true, true),
        );
        assert!(alerta.is_none());
    }

    #[test]
    fn combinar_status_com_sonda_refina_estado_do_tunel() {
        let refinado = combinar_status_com_sonda(
            status_fake(EstadoSessaoColab::Pronta, NivelItem::Ok),
            &sonda(false, false),
        );
        assert_eq!(refinado.porta_ssh_aberta, Some(false));
        assert_eq!(refinado.api_acessivel, Some(false));
        assert_eq!(refinado.status_tunel, "fechado");
        assert_eq!(refinado.status_tunel_texto, "Fechado");

        let orfao = combinar_status_com_sonda(
            status_fake(EstadoSessaoColab::Parada, NivelItem::Ok),
            &sonda(true, false),
        );
        assert_eq!(orfao.status_tunel, "orfao");
    }

    #[test]
    fn falha_de_consulta_gera_alerta_de_atencao() {
        let alerta = avaliar_alerta_watchdog(false, false, None, &sonda(false, false))
            .expect("alerta falha");
        assert_eq!(alerta.tipo, TipoAlertaWatchdog::FalhaConsulta);
        assert_eq!(alerta.nivel, NivelItem::Atencao);
    }
}
