//! Controle da VM Colab (página Compatibilidade): perfis, status, iniciar, cancelar a espera e
//! parar. Porte de `CompatibilidadeViewModel.cs` sobre o `ColabAdaptador` do core.
//!
//! Regras de segurança:
//! - Nenhum comando recebe caminho, URL ou comando da interface. O perfil é um índice validado
//!   contra o `CatalogoPerfis` e os processos saem sempre com argumentos separados.
//! - Uma operação de VM por vez (iniciar, parar ou consultar). A segunda é recusada com o código
//!   `operacaoVmEmAndamento`. Para iniciar, a trava nomeada `Local\CentralColab.InicioSessao`
//!   também barra outra instância da Central e a consulta prévia de sessões barra uma segunda
//!   reserva (`CoordenadorInicioSessao`).
//! - Iniciar e parar consomem unidades do Colab: o comando exige `confirmado: true`. A janela
//!   mostra o diálogo do WPF ("Iniciar VM no Colab" / "Parar VM no Colab") e só então chama.
//! - Tudo que vai para o registro, para o evento ou para a resposta passa pelo sanitizador.
//!
//! Progresso por evento `vm://progresso`: `iniciada`, `fase`, `linha` e `terminou`. O término
//! sempre chega, também quando a página foi fechada; `vm_situacao` devolve o que já aconteceu.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use central_core::adaptador::{ColabAdaptador, IniciadorProcesso, ResultadoIniciar};
use central_core::analisadores::perfis::{CatalogoPerfis, PerfilColab};
use central_core::analisadores::sanitizador::sanitizar;
use central_core::analisadores::status::{EstadoSessaoColab, StatusColab};
use central_core::processos::CallbackLinha;
use central_core::sessao::{
    CoordenadorInicioSessao, ErroSessao, IControleSessao, ResultadoCoordenacaoInicio, TravaInicioSessao,
};
use central_core::tunel::{endpoint_loopback, PORTA_LOCAL_PADRAO};
use serde::Serialize;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::comum::{AvisoDto, CodigoErro, ErroComando, NivelItem};
use crate::consumo::VERSAO_CONTRATO;
use crate::paginas_vm::formatar_inteiro_ptbr;

/// Evento de progresso das operações de VM.
pub const EVENTO_VM: &str = "vm://progresso";
/// Linhas guardadas para reabrir a página (`LimiteLinhasRegistro` do WPF).
pub const LIMITE_LINHAS_REGISTRO: usize = 500;
pub const TEXTO_DESCONHECIDO: &str = "Desconhecido";
const FASE_AGUARDANDO: &str = "Aguardando ação";

const MENSAGEM_OCUPADA: &str =
    "Já há uma operação de VM em andamento. Aguarde terminar antes de começar outra.";
const MENSAGEM_CONFIRMAR_INICIO: &str =
    "Iniciar uma VM consome unidades de computação do Google Colab. Confirme antes de iniciar.";
const MENSAGEM_CONFIRMAR_PARADA: &str =
    "Parar a VM encerra a sessão registrada no Colab. Confirme antes de parar.";
const MENSAGEM_PERFIL_INVALIDO: &str = "Perfil inválido: o índice deve estar entre 1 e 7.";
const MENSAGEM_VM_LIGADA: &str =
    "Atenção: a VM está ligada e consome unidades. Use Parar VM se não for usá-la.";
const MENSAGEM_SEM_RESERVA: &str = "Nenhuma reserva em andamento para cancelar.";
const MENSAGEM_JA_SOLICITADO: &str = "O cancelamento já foi solicitado.";
const MENSAGEM_CANCELAMENTO_ANTES_RESERVA: &str = "Cancelamento solicitado.";
const MENSAGEM_LAUNCHER_PADRAO: &str = "Arquivos do launcher não encontrados.";

/// Emissor do evento: o Tauri em produção, um coletor nos testes.
pub type EmissorVm = Arc<dyn Fn(EventoVm) + Send + Sync>;
/// Notificado com `true` quando uma VM inicia com sucesso e `false` quando a parada é confirmada.
pub type CallbackSessao = Arc<dyn Fn(bool) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TipoOperacaoVm {
    Iniciar,
    Parar,
    Status,
    ReabrirTunel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ResultadoOperacaoVm {
    Sucesso,
    Falha,
    Cancelada,
}

/// Por que o início nem chegou a reservar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BloqueioInicio {
    OutraInstancia,
    SessaoExistente,
    ConsultaDesconhecida,
}

/// Evento `vm://progresso`. O campo `tipo` discrimina o formato.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum EventoVm {
    Iniciada {
        versao_contrato: u8,
        id_operacao: String,
        operacao: TipoOperacaoVm,
        perfil: Option<u32>,
    },
    Fase {
        versao_contrato: u8,
        id_operacao: String,
        fase: String,
    },
    Linha {
        versao_contrato: u8,
        id_operacao: String,
        linha: String,
    },
    Terminou {
        versao_contrato: u8,
        id_operacao: String,
        operacao: TipoOperacaoVm,
        resultado: ResultadoOperacaoVm,
        fase: String,
        aviso: AvisoDto,
        bloqueio: Option<BloqueioInicio>,
        status: Option<StatusVmDto>,
    },
}

// ---------------------------------------------------------------------------------------------
// DTOs.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfilVmDto {
    pub indice: u32,
    pub nome: String,
    pub gpu: String,
    pub modelo: String,
    pub vram_minima_mib: u32,
    pub contexto: u32,
    /// "GPU: … • Modelo: … • Contexto: … tokens" (`ResumoPerfilSelecionado` do WPF).
    pub resumo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfisVmDto {
    pub versao_contrato: u8,
    pub perfis: Vec<PerfilVmDto>,
}

/// Estado de `--status-json` como a página Painel da VM mostra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusVmDto {
    pub estado: EstadoSessaoColab,
    pub estado_texto: String,
    pub gpu_texto: String,
    pub vram_texto: String,
    pub ollama_texto: String,
    pub modelo: Option<String>,
    pub porta_local: u16,
    pub endpoint_url: String,
    pub tunel_ativo: Option<bool>,
    pub porta_ssh_aberta: Option<bool>,
    pub api_acessivel: Option<bool>,
    pub status_tunel: String,
    pub status_tunel_texto: String,
    pub ultima_leitura: Option<String>,
    pub perfil: Option<String>,
    pub fase: Option<String>,
    pub nivel: NivelItem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperacaoVmDto {
    pub id_operacao: String,
    pub tipo: TipoOperacaoVm,
    pub perfil: Option<u32>,
    pub cancelamento_solicitado: bool,
}

/// Tudo que a página precisa para reabrir sem perder o estado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituacaoVmControleDto {
    pub versao_contrato: u8,
    pub launcher_disponivel: bool,
    pub operacao: Option<OperacaoVmDto>,
    pub fase: String,
    pub linhas: Vec<String>,
    pub status: Option<StatusVmDto>,
    pub sessao_ativa_conhecida: bool,
    pub resumo: String,
    pub nivel_resumo: NivelItem,
    pub aviso: Option<AvisoDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperacaoIniciadaDto {
    pub versao_contrato: u8,
    pub id_operacao: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoStatusVmDto {
    pub versao_contrato: u8,
    pub id_operacao: String,
    pub sucesso: bool,
    pub fase: String,
    pub aviso: AvisoDto,
    pub status: Option<StatusVmDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoPararVmDto {
    pub versao_contrato: u8,
    pub id_operacao: String,
    pub confirmada: bool,
    pub fase: String,
    pub aviso: AvisoDto,
    pub status: Option<StatusVmDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoReabrirTunelDto {
    pub versao_contrato: u8,
    pub id_operacao: String,
    pub sucesso: bool,
    pub fase: String,
    pub aviso: AvisoDto,
    pub status: Option<StatusVmDto>,
}

/// Retorno interno de uma leitura silenciosa do watchdog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeituraWatchdogVm {
    pub estava_ativa: bool,
    pub parada_intencional: bool,
    pub status: Option<StatusVmDto>,
    pub sucesso: bool,
    pub mensagem: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelamentoVmDto {
    pub versao_contrato: u8,
    pub solicitado: bool,
    pub mensagem: String,
}

// ---------------------------------------------------------------------------------------------
// Funções puras.
// ---------------------------------------------------------------------------------------------

/// Resumo do perfil, igual ao `ResumoPerfilSelecionado` do WPF.
pub fn resumo_do_perfil(perfil: &PerfilColab) -> String {
    format!(
        "GPU: {}   •   Modelo: {}   •   Contexto: {} tokens",
        perfil.gpu,
        perfil.modelo,
        formatar_inteiro_ptbr(perfil.contexto as usize)
    )
}

/// Catálogo dos sete perfis, com os rótulos do `CatalogoPerfis` do core.
pub fn perfis_do_catalogo() -> PerfisVmDto {
    PerfisVmDto {
        versao_contrato: VERSAO_CONTRATO,
        perfis: CatalogoPerfis::TODOS
            .iter()
            .map(|perfil| PerfilVmDto {
                indice: perfil.indice,
                nome: perfil.nome.to_owned(),
                gpu: perfil.gpu.to_owned(),
                modelo: perfil.modelo.to_owned(),
                vram_minima_mib: perfil.vram_minima_mib,
                contexto: perfil.contexto,
                resumo: resumo_do_perfil(perfil),
            })
            .collect(),
    }
}

fn texto_do_estado(estado: EstadoSessaoColab) -> &'static str {
    match estado {
        EstadoSessaoColab::Parada => "Parada",
        EstadoSessaoColab::Iniciando => "Iniciando",
        EstadoSessaoColab::Pronta => "Pronta",
        EstadoSessaoColab::NaoRegistrada => "Não registrada",
        EstadoSessaoColab::Desconhecido => TEXTO_DESCONHECIDO,
    }
}

fn nivel_do_estado(estado: EstadoSessaoColab) -> NivelItem {
    match estado {
        EstadoSessaoColab::Pronta | EstadoSessaoColab::Parada => NivelItem::Ok,
        EstadoSessaoColab::Iniciando => NivelItem::Andamento,
        EstadoSessaoColab::NaoRegistrada => NivelItem::Atencao,
        EstadoSessaoColab::Desconhecido => NivelItem::Desconhecido,
    }
}

fn nao_vazio(texto: &Option<String>) -> Option<&str> {
    texto.as_deref().filter(|valor| !valor.trim().is_empty())
}

/// Classifica o estado do túnel SSH em códigos estáveis usados pela interface.
pub fn classificar_status_tunel(status: &StatusColab, estado: EstadoSessaoColab) -> &'static str {
    if let Some(bruto) = status.status_tunel.as_deref() {
        match bruto {
            "open" => return "aberto",
            "port_only" => return "somentePorta",
            "closed" => return "fechado",
            "inactive" => return "inativo",
            "orphan" => return "orfao",
            "unknown" => return "desconhecido",
            _ => {}
        }
    }
    match estado {
        EstadoSessaoColab::Desconhecido => "desconhecido",
        EstadoSessaoColab::Parada => {
            if status.tunel_processo_ativo == Some(true) || status.porta_ssh_aberta == Some(true) {
                "orfao"
            } else {
                "inativo"
            }
        }
        EstadoSessaoColab::Pronta
        | EstadoSessaoColab::Iniciando
        | EstadoSessaoColab::NaoRegistrada => {
            if status.api_windows_acessivel == Some(true)
                && status.tunel_processo_ativo != Some(false)
            {
                "aberto"
            } else if status.porta_ssh_aberta == Some(true) {
                "somentePorta"
            } else {
                "fechado"
            }
        }
    }
}

/// Rótulo legível em pt-BR para o estado do túnel SSH.
pub fn texto_status_tunel(codigo: &str) -> &'static str {
    match codigo {
        "aberto" => "Aberto e respondendo",
        "somentePorta" => "Porta aberta (sem API)",
        "fechado" => "Fechado",
        "inativo" => "Inativo",
        "orfao" => "Processo pendente (VM parada)",
        _ => TEXTO_DESCONHECIDO,
    }
}

/// Texto de cada campo do status, como o `AplicarStatus` do WPF.
pub fn montar_status(status: &StatusColab) -> StatusVmDto {
    let estado = status.estado_sessao();
    let gpu = match (nao_vazio(&status.gpu_real), nao_vazio(&status.gpu_solicitada)) {
        (Some(real), _) => real.to_owned(),
        (None, Some(pedida)) => format!("{pedida} (solicitada)"),
        (None, None) => TEXTO_DESCONHECIDO.to_owned(),
    };
    let porta_local = status.porta_local.unwrap_or(PORTA_LOCAL_PADRAO);
    let status_tunel = classificar_status_tunel(status, estado);
    StatusVmDto {
        estado,
        estado_texto: texto_do_estado(estado).to_owned(),
        gpu_texto: gpu,
        vram_texto: status
            .vram_total_mib
            .map(|mib| format!("{} MiB", formatar_inteiro_ptbr(mib.max(0) as usize)))
            .unwrap_or_else(|| TEXTO_DESCONHECIDO.to_owned()),
        ollama_texto: nao_vazio(&status.processador_ollama)
            .map(str::to_owned)
            .unwrap_or_else(|| TEXTO_DESCONHECIDO.to_owned()),
        modelo: nao_vazio(&status.modelo).map(str::to_owned),
        porta_local,
        endpoint_url: endpoint_loopback(porta_local),
        tunel_ativo: status.tunel_processo_ativo,
        porta_ssh_aberta: status.porta_ssh_aberta,
        api_acessivel: status.api_windows_acessivel,
        status_tunel: status_tunel.to_owned(),
        status_tunel_texto: texto_status_tunel(status_tunel).to_owned(),
        ultima_leitura: status.ultima_leitura.map(|data| data.to_rfc3339()),
        perfil: nao_vazio(&status.perfil).map(str::to_owned),
        fase: nao_vazio(&status.fase).map(str::to_owned),
        nivel: nivel_do_estado(estado),
    }
}

/// `true` quando a CLI diz que há VM ligada ou subindo (`SessaoConfirmadaAtiva` do WPF).
pub fn sessao_ativa(estado: EstadoSessaoColab) -> bool {
    matches!(estado, EstadoSessaoColab::Pronta | EstadoSessaoColab::Iniciando)
}

// ---------------------------------------------------------------------------------------------
// Estado mutável.
// ---------------------------------------------------------------------------------------------

struct OperacaoAtiva {
    id: String,
    tipo: TipoOperacaoVm,
    perfil: Option<u32>,
    cancelamento: CancellationToken,
    cancelamento_solicitado: bool,
}

struct Dados {
    ativa: Option<OperacaoAtiva>,
    fase: String,
    linhas: VecDeque<String>,
    status: Option<StatusVmDto>,
    sessao_ativa: bool,
    parada_intencional: bool,
    resumo: String,
    nivel_resumo: NivelItem,
    aviso: Option<AvisoDto>,
}

fn bloquear<T>(trava: &Mutex<T>) -> MutexGuard<'_, T> {
    trava.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O que as operações em curso e a sessão conhecida dizem sobre fechar a janela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SituacaoOperacoesVm {
    pub operacao_em_curso: bool,
    pub iniciando: bool,
    pub sessao_ativa: bool,
}

/// Controle da VM. Um por aplicativo, compartilhado entre os comandos e as tarefas de fundo.
pub struct ControleVm<E: IniciadorProcesso, C: IControleSessao> {
    adaptador: Option<Arc<ColabAdaptador<E>>>,
    motivo_launcher: String,
    consulta: Arc<C>,
    trava: TravaInicioSessao,
    encerramento: CancellationToken,
    emissor: EmissorVm,
    ao_mudar_sessao: OnceLock<CallbackSessao>,
    contador: AtomicU64,
    dados: Mutex<Dados>,
}

impl<E, C> ControleVm<E, C>
where
    E: IniciadorProcesso + 'static,
    C: IControleSessao + 'static,
{
    /// `adaptador = None` quando o launcher não foi encontrado; `motivo_launcher` vira o aviso.
    pub fn new(
        adaptador: Result<ColabAdaptador<E>, String>,
        consulta: Arc<C>,
        trava: TravaInicioSessao,
        encerramento: CancellationToken,
        emissor: EmissorVm,
    ) -> Self {
        let (adaptador, motivo, resumo, nivel, fase, aviso) = match adaptador {
            Ok(adaptador) => (
                Some(Arc::new(adaptador)),
                String::new(),
                "Ainda não verificado".to_owned(),
                NivelItem::Desconhecido,
                FASE_AGUARDANDO.to_owned(),
                None,
            ),
            Err(motivo) => {
                let motivo = if motivo.trim().is_empty() {
                    MENSAGEM_LAUNCHER_PADRAO.to_owned()
                } else {
                    motivo
                };
                (
                    None,
                    motivo.clone(),
                    "Launcher não encontrado".to_owned(),
                    NivelItem::Erro,
                    "Launcher ausente".to_owned(),
                    Some(AvisoDto::new(NivelItem::Erro, motivo)),
                )
            }
        };
        Self {
            adaptador,
            motivo_launcher: motivo,
            consulta,
            trava,
            encerramento,
            emissor,
            ao_mudar_sessao: OnceLock::new(),
            contador: AtomicU64::new(0),
            dados: Mutex::new(Dados {
                ativa: None,
                fase,
                linhas: VecDeque::new(),
                status: None,
                sessao_ativa: false,
                parada_intencional: false,
                resumo,
                nivel_resumo: nivel,
                aviso,
            }),
        }
    }

    /// Registra o callback chamado quando uma VM inicia (`true`) ou é parada (`false`).
    pub fn definir_ao_mudar_sessao(&self, callback: CallbackSessao) {
        let _ = self.ao_mudar_sessao.set(callback);
    }

    fn notificar_sessao(&self, ativa: bool) {
        if let Some(callback) = self.ao_mudar_sessao.get() {
            callback(ativa);
        }
    }

    /// Último modelo conhecido no status da VM, se houver.
    pub fn ultimo_modelo(&self) -> Option<String> {
        bloquear(&self.dados)
            .status
            .as_ref()
            .and_then(|s| s.modelo.clone())
    }

    fn adaptador(&self) -> Result<Arc<ColabAdaptador<E>>, ErroComando> {
        self.adaptador
            .clone()
            .ok_or_else(|| ErroComando::new(CodigoErro::LauncherAusente, self.motivo_launcher.clone()))
    }

    /// Estado para reabrir a página sem perder a operação em curso, a fase e o registro.
    pub fn situacao(&self) -> SituacaoVmControleDto {
        let dados = bloquear(&self.dados);
        SituacaoVmControleDto {
            versao_contrato: VERSAO_CONTRATO,
            launcher_disponivel: self.adaptador.is_some(),
            operacao: dados.ativa.as_ref().map(|op| OperacaoVmDto {
                id_operacao: op.id.clone(),
                tipo: op.tipo,
                perfil: op.perfil,
                cancelamento_solicitado: op.cancelamento_solicitado,
            }),
            fase: dados.fase.clone(),
            linhas: dados.linhas.iter().cloned().collect(),
            status: dados.status.clone(),
            sessao_ativa_conhecida: dados.sessao_ativa,
            resumo: dados.resumo.clone(),
            nivel_resumo: dados.nivel_resumo,
            aviso: dados.aviso.clone(),
        }
    }

    /// Operações em curso e sessão conhecida: base da decisão ao fechar a janela.
    pub fn situacao_operacoes(&self) -> SituacaoOperacoesVm {
        let dados = bloquear(&self.dados);
        SituacaoOperacoesVm {
            operacao_em_curso: dados.ativa.is_some(),
            iniciando: dados
                .ativa
                .as_ref()
                .is_some_and(|op| op.tipo == TipoOperacaoVm::Iniciar),
            sessao_ativa: dados.sessao_ativa,
        }
    }

    // --- Registro e eventos -----------------------------------------------------------------

    fn emitir(&self, evento: EventoVm) {
        (self.emissor)(evento);
    }

    fn registrar_linha(&self, id: &str, linha: &str) {
        let limpa = sanitizar(linha);
        if limpa.trim().is_empty() {
            return;
        }
        {
            let mut dados = bloquear(&self.dados);
            while dados.linhas.len() >= LIMITE_LINHAS_REGISTRO {
                dados.linhas.pop_front();
            }
            dados.linhas.push_back(limpa.clone());
        }
        self.emitir(EventoVm::Linha {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.to_owned(),
            linha: limpa,
        });
    }

    fn definir_fase(&self, id: &str, fase: &str) {
        if fase.trim().is_empty() {
            return;
        }
        bloquear(&self.dados).fase = fase.to_owned();
        self.emitir(EventoVm::Fase {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.to_owned(),
            fase: fase.to_owned(),
        });
    }

    fn avisar(&self, nivel: NivelItem, texto: &str) {
        bloquear(&self.dados).aviso = Some(AvisoDto::new(nivel, sanitizar(texto)));
    }

    fn resumir(&self, resumo: &str, nivel: NivelItem) {
        let mut dados = bloquear(&self.dados);
        dados.resumo = resumo.to_owned();
        dados.nivel_resumo = nivel;
    }

    fn reservar(
        &self,
        tipo: TipoOperacaoVm,
        perfil: Option<u32>,
    ) -> Result<(String, CancellationToken), ErroComando> {
        let mut dados = bloquear(&self.dados);
        if dados.ativa.is_some() {
            return Err(ErroComando::new(CodigoErro::OperacaoVmEmAndamento, MENSAGEM_OCUPADA));
        }
        let id = format!("vm-{}", self.contador.fetch_add(1, Ordering::Relaxed) + 1);
        let token = self.encerramento.child_token();
        dados.ativa = Some(OperacaoAtiva {
            id: id.clone(),
            tipo,
            perfil,
            cancelamento: token.clone(),
            cancelamento_solicitado: false,
        });
        drop(dados);
        self.emitir(EventoVm::Iniciada {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.clone(),
            operacao: tipo,
            perfil,
        });
        Ok((id, token))
    }

    /// Libera a operação e só então avisa a interface: ao receber o término, `vm_situacao` já
    /// mostra a VM livre.
    fn terminar(
        &self,
        id: &str,
        tipo: TipoOperacaoVm,
        resultado: ResultadoOperacaoVm,
        bloqueio: Option<BloqueioInicio>,
    ) -> (String, AvisoDto, Option<StatusVmDto>) {
        let (fase, aviso, status) = {
            let mut dados = bloquear(&self.dados);
            dados.ativa = None;
            (
                dados.fase.clone(),
                dados
                    .aviso
                    .clone()
                    .unwrap_or_else(|| AvisoDto::new(NivelItem::Desconhecido, "")),
                dados.status.clone(),
            )
        };
        self.emitir(EventoVm::Terminou {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.to_owned(),
            operacao: tipo,
            resultado,
            fase: fase.clone(),
            aviso: aviso.clone(),
            bloqueio,
            status: status.clone(),
        });
        (fase, aviso, status)
    }

    fn aplicar_status(&self, status: &StatusColab) -> StatusVmDto {
        let dto = montar_status(status);
        let resumo = match &dto.perfil {
            Some(perfil) => format!("{} • {perfil}", dto.estado_texto),
            None => dto.estado_texto.clone(),
        };
        let mut dados = bloquear(&self.dados);
        let ativa = sessao_ativa(dto.estado);
        dados.status = Some(dto.clone());
        dados.sessao_ativa = ativa;
        if ativa {
            dados.parada_intencional = false;
        }
        dados.resumo = resumo;
        dados.nivel_resumo = dto.nivel;
        dto
    }

    // --- Iniciar ----------------------------------------------------------------------------

    /// Valida, reserva a operação e inicia em segundo plano. O resultado chega pelo evento
    /// `terminou`. Devolve também o `JoinHandle` para os testes esperarem o fim.
    pub fn iniciar(
        self: &Arc<Self>,
        indice: u32,
        confirmado: bool,
    ) -> Result<(OperacaoIniciadaDto, JoinHandle<()>), ErroComando> {
        let perfil = CatalogoPerfis::obter_por_indice(indice)
            .copied()
            .ok_or_else(|| ErroComando::new(CodigoErro::PerfilInvalido, MENSAGEM_PERFIL_INVALIDO))?;
        let adaptador = self.adaptador()?;
        if !confirmado {
            return Err(ErroComando::new(CodigoErro::ConfirmacaoNecessaria, MENSAGEM_CONFIRMAR_INICIO));
        }
        let (id, token) = self.reservar(TipoOperacaoVm::Iniciar, Some(perfil.indice))?;
        bloquear(&self.dados).parada_intencional = false;
        let dto = OperacaoIniciadaDto {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.clone(),
        };
        let este = Arc::clone(self);
        let tarefa = tokio::spawn(async move {
            este.executar_iniciar(id, perfil, adaptador, token).await;
        });
        Ok((dto, tarefa))
    }

    async fn executar_iniciar(
        self: Arc<Self>,
        id: String,
        perfil: PerfilColab,
        adaptador: Arc<ColabAdaptador<E>>,
        token: CancellationToken,
    ) {
        self.definir_fase(&id, &format!("Iniciando {}", perfil.nome));
        self.avisar(NivelItem::Andamento, &format!("Iniciando {}. Acompanhe o registro abaixo.", perfil.nome));
        self.registrar_linha(&id, &format!("[Início] Solicitado perfil {} ({}).", perfil.nome, perfil.gpu));

        let guardado: Arc<Mutex<Option<ResultadoIniciar>>> = Arc::new(Mutex::new(None));
        let relatorio = {
            let consulta = Arc::clone(&self.consulta);
            let este_consulta = Arc::clone(&self);
            let id_consulta = id.clone();
            let este_inicio = Arc::clone(&self);
            let id_inicio = id.clone();
            let adaptador = Arc::clone(&adaptador);
            let guardado = Arc::clone(&guardado);
            let coordenador = CoordenadorInicioSessao::new(self.trava.clone());
            coordenador
                .tentar_iniciar(
                    move |ct| async move {
                        este_consulta.definir_fase(&id_consulta, "Conferindo sessões ativas no Colab");
                        let resposta = consulta.consultar(&ct).await;
                        // Cancelar durante a consulta não pode virar "pode iniciar".
                        if ct.is_cancelled() {
                            return Err("consulta cancelada".to_owned());
                        }
                        Ok::<_, String>(resposta)
                    },
                    move |ct| async move {
                        let linha: CallbackLinha = {
                            let este = Arc::clone(&este_inicio);
                            let id = id_inicio.clone();
                            Arc::new(move |texto: &str| este.registrar_linha(&id, texto))
                        };
                        let fase: CallbackLinha = {
                            let este = Arc::clone(&este_inicio);
                            let id = id_inicio.clone();
                            Arc::new(move |texto: &str| este.definir_fase(&id, texto))
                        };
                        este_inicio.definir_fase(&id_inicio, &format!("Iniciando {}", perfil.nome));
                        let resultado = adaptador.iniciar(&perfil, Some(linha), Some(fase), &ct).await;
                        let sucesso = resultado.sucesso;
                        let mensagem = resultado.mensagem.clone();
                        *bloquear(&guardado) = Some(resultado);
                        (sucesso, mensagem)
                    },
                    &token,
                )
                .await
        };

        let resultado = match relatorio {
            Err(ErroSessao::Cancelado) => {
                self.definir_fase(&id, "Reserva cancelada");
                self.avisar(NivelItem::Atencao, "Início cancelado antes da reserva. Nenhuma VM foi pedida.");
                self.registrar_linha(&id, "Início cancelado antes da reserva. Nenhuma VM foi pedida.");
                self.resumir("Reserva cancelada", NivelItem::Atencao);
                (ResultadoOperacaoVm::Cancelada, None)
            }
            Err(erro) => {
                let texto = format!("Falha ao iniciar VM: {erro}");
                self.definir_fase(&id, "Falha ao iniciar");
                self.avisar(NivelItem::Erro, &texto);
                self.registrar_linha(&id, &texto);
                self.resumir("Falha ao iniciar", NivelItem::Erro);
                (ResultadoOperacaoVm::Falha, None)
            }
            Ok(relatorio) => match relatorio.resultado {
                ResultadoCoordenacaoInicio::BloqueadaPorOutraInstancia
                | ResultadoCoordenacaoInicio::BloqueadaPorSessaoExistente
                | ResultadoCoordenacaoInicio::BloqueadaPorConsultaDesconhecida => {
                    let bloqueio = match relatorio.resultado {
                        ResultadoCoordenacaoInicio::BloqueadaPorOutraInstancia => BloqueioInicio::OutraInstancia,
                        ResultadoCoordenacaoInicio::BloqueadaPorSessaoExistente => BloqueioInicio::SessaoExistente,
                        _ => BloqueioInicio::ConsultaDesconhecida,
                    };
                    self.definir_fase(&id, "Início bloqueado");
                    self.avisar(NivelItem::Atencao, &relatorio.mensagem);
                    self.registrar_linha(&id, &relatorio.mensagem);
                    self.resumir("Início bloqueado", NivelItem::Atencao);
                    (ResultadoOperacaoVm::Falha, Some(bloqueio))
                }
                ResultadoCoordenacaoInicio::Iniciada | ResultadoCoordenacaoInicio::FalhaAoIniciar => {
                    let resultado = bloquear(&guardado).take();
                    (self.concluir_inicio(&id, &perfil, &adaptador, &token, resultado).await, None)
                }
            },
        };

        self.terminar(&id, TipoOperacaoVm::Iniciar, resultado.0, resultado.1);
        if resultado.0 == ResultadoOperacaoVm::Sucesso {
            self.notificar_sessao(true);
        }
    }

    async fn concluir_inicio(
        &self,
        id: &str,
        perfil: &PerfilColab,
        adaptador: &Arc<ColabAdaptador<E>>,
        token: &CancellationToken,
        resultado: Option<ResultadoIniciar>,
    ) -> ResultadoOperacaoVm {
        let Some(resultado) = resultado else {
            self.definir_fase(id, "Falha ao iniciar");
            self.avisar(NivelItem::Erro, "Falha ao iniciar o perfil no Colab.");
            self.registrar_linha(id, "Falha ao iniciar o perfil no Colab.");
            self.resumir("Falha ao iniciar", NivelItem::Erro);
            return ResultadoOperacaoVm::Falha;
        };

        if resultado.ja_em_andamento {
            self.avisar(NivelItem::Atencao, &resultado.mensagem);
            self.registrar_linha(id, &resultado.mensagem);
            return ResultadoOperacaoVm::Falha;
        }

        if resultado.sucesso {
            self.definir_fase(id, resultado.fase_final.as_deref().unwrap_or("VM pronta"));
            self.avisar(NivelItem::Ok, &resultado.mensagem);
            self.registrar_linha(id, &resultado.mensagem);
            self.resumir(&format!("VM pronta ({})", perfil.nome), NivelItem::Ok);
            // A VM está ligada e consumindo unidades, mesmo que a consulta a seguir falhe.
            bloquear(&self.dados).sessao_ativa = true;
            self.consultar_status_interno(id, adaptador, token).await;
            return ResultadoOperacaoVm::Sucesso;
        }

        let cancelada = resultado.cancelada;
        if cancelada {
            self.definir_fase(id, "Reserva cancelada");
            self.avisar(NivelItem::Atencao, &resultado.mensagem);
            self.resumir("Reserva cancelada", NivelItem::Atencao);
        } else {
            self.definir_fase(id, "Falha ao iniciar");
            self.avisar(NivelItem::Erro, &resultado.mensagem);
            self.resumir("Falha ao iniciar", NivelItem::Erro);
        }
        self.registrar_linha(id, &resultado.mensagem);
        self.conferir_vm_apos_falha(id, adaptador, token).await;
        if cancelada {
            ResultadoOperacaoVm::Cancelada
        } else {
            ResultadoOperacaoVm::Falha
        }
    }

    /// Uma falha tardia pode deixar a VM ligada; sem conferir, fechar o app não avisaria.
    async fn conferir_vm_apos_falha(&self, id: &str, adaptador: &Arc<ColabAdaptador<E>>, token: &CancellationToken) {
        let resultado = adaptador.consultar_status(token).await;
        let Some(status) = resultado.status else {
            return;
        };
        if !sessao_ativa(status.estado_sessao()) {
            return;
        }
        self.aplicar_status(&status);
        self.avisar(NivelItem::Erro, MENSAGEM_VM_LIGADA);
        self.registrar_linha(id, MENSAGEM_VM_LIGADA);
    }

    /// `ConsultarStatusInternoAsync` do WPF.
    async fn consultar_status_interno(
        &self,
        id: &str,
        adaptador: &Arc<ColabAdaptador<E>>,
        token: &CancellationToken,
    ) -> bool {
        let resultado = adaptador.consultar_status(token).await;
        match &resultado.status {
            Some(status) => {
                let dto = self.aplicar_status(status);
                self.definir_fase(id, dto.fase.as_deref().unwrap_or(&dto.estado_texto));
                self.avisar(
                    if resultado.sucesso { NivelItem::Ok } else { NivelItem::Atencao },
                    &resultado.mensagem,
                );
                self.registrar_linha(id, &resultado.mensagem);
                resultado.sucesso
            }
            None => {
                {
                    // Sem status, a interface mostra "Desconhecido", mas a sessão conhecida não muda.
                    let mut dados = bloquear(&self.dados);
                    dados.status = None;
                }
                self.definir_fase(id, "Falha ao consultar estado");
                self.avisar(NivelItem::Erro, &resultado.mensagem);
                self.registrar_linha(id, &resultado.mensagem);
                self.resumir("Estado desconhecido", NivelItem::Atencao);
                false
            }
        }
    }

    // --- Cancelar a espera ------------------------------------------------------------------

    /// Cancela a espera de uma reserva em andamento: escreve `P` no processo do início. Antes da
    /// reserva (consulta prévia de sessões) cancela a própria consulta.
    pub async fn cancelar_espera(&self) -> Result<CancelamentoVmDto, ErroComando> {
        let adaptador = self.adaptador()?;
        enum Alvo {
            Nenhum,
            JaSolicitado,
            Consulta(CancellationToken),
            Reserva(String),
        }
        let alvo = {
            let mut dados = bloquear(&self.dados);
            match dados.ativa.as_mut() {
                Some(op) if op.tipo == TipoOperacaoVm::Iniciar => {
                    if op.cancelamento_solicitado {
                        Alvo::JaSolicitado
                    } else {
                        op.cancelamento_solicitado = true;
                        if adaptador.inicio_em_andamento() {
                            Alvo::Reserva(op.id.clone())
                        } else {
                            Alvo::Consulta(op.cancelamento.clone())
                        }
                    }
                }
                _ => Alvo::Nenhum,
            }
        };
        let resposta = |solicitado: bool, mensagem: &str| CancelamentoVmDto {
            versao_contrato: VERSAO_CONTRATO,
            solicitado,
            mensagem: mensagem.to_owned(),
        };

        match alvo {
            Alvo::Nenhum => Ok(resposta(false, MENSAGEM_SEM_RESERVA)),
            Alvo::JaSolicitado => Ok(resposta(false, MENSAGEM_JA_SOLICITADO)),
            Alvo::Consulta(token) => {
                let id = self.id_ativo();
                self.definir_fase(&id, "Cancelamento solicitado");
                self.registrar_linha(&id, "Solicitando cancelamento da espera...");
                token.cancel();
                self.avisar(NivelItem::Atencao, MENSAGEM_CANCELAMENTO_ANTES_RESERVA);
                self.registrar_linha(&id, MENSAGEM_CANCELAMENTO_ANTES_RESERVA);
                Ok(resposta(true, MENSAGEM_CANCELAMENTO_ANTES_RESERVA))
            }
            Alvo::Reserva(id) => {
                self.definir_fase(&id, "Cancelamento solicitado");
                self.registrar_linha(&id, "Solicitando cancelamento da espera...");
                let resultado = adaptador.cancelar_reserva().await;
                if !resultado.solicitado {
                    // Nada foi escrito: a pessoa pode tentar de novo.
                    if let Some(op) = bloquear(&self.dados).ativa.as_mut() {
                        op.cancelamento_solicitado = false;
                    }
                }
                self.avisar(
                    if resultado.solicitado { NivelItem::Atencao } else { NivelItem::Desconhecido },
                    &resultado.mensagem,
                );
                self.registrar_linha(&id, &resultado.mensagem);
                Ok(resposta(resultado.solicitado, &resultado.mensagem))
            }
        }
    }

    fn id_ativo(&self) -> String {
        bloquear(&self.dados)
            .ativa
            .as_ref()
            .map(|op| op.id.clone())
            .unwrap_or_default()
    }

    // --- Parar e consultar ------------------------------------------------------------------

    /// Para a VM (`--stop`, 150 s) e confirma pelo status posterior. Nunca `stop --all`.
    pub async fn parar(&self, confirmado: bool) -> Result<ResultadoPararVmDto, ErroComando> {
        if !confirmado {
            return Err(ErroComando::new(CodigoErro::ConfirmacaoNecessaria, MENSAGEM_CONFIRMAR_PARADA));
        }
        self.parar_sem_confirmacao().await
    }

    /// Parada sem o diálogo: usada ao fechar a janela com "Encerrar e verificar".
    pub async fn parar_sem_confirmacao(&self) -> Result<ResultadoPararVmDto, ErroComando> {
        let adaptador = self.adaptador()?;
        let (id, token) = self.reservar(TipoOperacaoVm::Parar, None)?;
        bloquear(&self.dados).parada_intencional = true;
        self.definir_fase(&id, "Encerrando VM e verificando");
        self.avisar(NivelItem::Andamento, "Encerrando sessão registrada e verificando status...");
        self.registrar_linha(&id, "[Parada] Solicitando encerramento da sessão registrada...");

        let resultado = adaptador.parar(&token).await;
        if let Some(status) = &resultado.status_posterior {
            self.aplicar_status(status);
        }
        if resultado.confirmada {
            self.definir_fase(&id, "Parada confirmada");
            self.avisar(NivelItem::Ok, &resultado.mensagem);
            self.resumir("Sessão parada (confirmada)", NivelItem::Ok);
        } else {
            self.definir_fase(&id, "Parada não confirmada");
            self.avisar(NivelItem::Erro, &resultado.mensagem);
            self.resumir("Parada não confirmada", NivelItem::Erro);
        }
        self.registrar_linha(&id, &resultado.mensagem);

        let desfecho = if resultado.confirmada {
            ResultadoOperacaoVm::Sucesso
        } else {
            ResultadoOperacaoVm::Falha
        };
        let (fase, aviso, status) = self.terminar(&id, TipoOperacaoVm::Parar, desfecho, None);
        if resultado.confirmada {
            self.notificar_sessao(false);
        }
        Ok(ResultadoPararVmDto {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id,
            confirmada: resultado.confirmada,
            fase,
            aviso,
            status,
        })
    }

    /// Reabre o túnel SSH local sem recriar a VM (`--reconnect-tunnel`).
    pub async fn reabrir_tunel(&self) -> Result<ResultadoReabrirTunelDto, ErroComando> {
        let adaptador = self.adaptador()?;
        let (id, token) = self.reservar(TipoOperacaoVm::ReabrirTunel, None)?;
        self.definir_fase(&id, "Reabrindo túnel SSH");
        self.avisar(
            NivelItem::Andamento,
            "Reabrindo o túnel SSH local sem recriar a VM...",
        );
        self.registrar_linha(&id, "[Túnel] Solicitando reabertura do túnel SSH local...");

        let resultado = adaptador.reabrir_tunel(&token).await;
        if let Some(status) = &resultado.status_posterior {
            self.aplicar_status(status);
        }
        if resultado.sucesso {
            self.definir_fase(&id, "Túnel SSH reaberto");
            self.avisar(NivelItem::Ok, &resultado.mensagem);
        } else {
            self.definir_fase(&id, "Falha ao reabrir túnel SSH");
            self.avisar(NivelItem::Erro, &resultado.mensagem);
        }
        self.registrar_linha(&id, &resultado.mensagem);

        let desfecho = if resultado.sucesso {
            ResultadoOperacaoVm::Sucesso
        } else {
            ResultadoOperacaoVm::Falha
        };
        let (fase, aviso, status) = self.terminar(&id, TipoOperacaoVm::ReabrirTunel, desfecho, None);
        Ok(ResultadoReabrirTunelDto {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id,
            sucesso: resultado.sucesso,
            fase,
            aviso,
            status,
        })
    }

    /// Leitura silenciosa usada pelo watchdog: nunca interfere em operações manuais em andamento
    /// e não emite eventos `Iniciada`/`Terminou` de operação.
    pub async fn verificar_silencioso(
        &self,
        token: &CancellationToken,
    ) -> Option<LeituraWatchdogVm> {
        let (estava_ativa, parada_intencional) = {
            let dados = bloquear(&self.dados);
            if dados.ativa.is_some() {
                return None;
            }
            (dados.sessao_ativa, dados.parada_intencional)
        };
        let adaptador = self.adaptador.clone()?;
        let resultado = adaptador.consultar_status(token).await;

        let mut dados = bloquear(&self.dados);
        if dados.ativa.is_some() {
            return None;
        }
        let status_dto = resultado.status.as_ref().map(|status| {
            let dto = montar_status(status);
            let ativa = sessao_ativa(dto.estado);
            let resumo = match &dto.perfil {
                Some(perfil) => format!("{} • {perfil}", dto.estado_texto),
                None => dto.estado_texto.clone(),
            };
            dados.status = Some(dto.clone());
            dados.sessao_ativa = ativa;
            if ativa {
                dados.parada_intencional = false;
            }
            dados.resumo = resumo;
            dados.nivel_resumo = dto.nivel;
            dto
        });

        Some(LeituraWatchdogVm {
            estava_ativa,
            parada_intencional,
            status: status_dto,
            sucesso: resultado.sucesso,
            mensagem: resultado.mensagem,
        })
    }

    /// Consulta `--status-json` (45 s).
    pub async fn status(&self) -> Result<ResultadoStatusVmDto, ErroComando> {
        let adaptador = self.adaptador()?;
        let (id, token) = self.reservar(TipoOperacaoVm::Status, None)?;
        self.definir_fase(&id, "Consultando estado");
        let sucesso = self.consultar_status_interno(&id, &adaptador, &token).await;
        let desfecho = if sucesso {
            ResultadoOperacaoVm::Sucesso
        } else {
            ResultadoOperacaoVm::Falha
        };
        let (fase, aviso, status) = self.terminar(&id, TipoOperacaoVm::Status, desfecho, None);
        Ok(ResultadoStatusVmDto {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id,
            sucesso,
            fase,
            aviso,
            status,
        })
    }

    /// `ExecutarPararParaFechamentoAsync` do WPF: com início em andamento só cancela a espera e
    /// não conta como encerrado; senão para a VM e devolve se a parada foi confirmada.
    pub async fn encerrar_para_fechamento(&self) -> bool {
        if self.adaptador.is_none() {
            return false;
        }
        if self.situacao_operacoes().iniciando {
            let _ = self.cancelar_espera().await;
            return false;
        }
        match self.parar_sem_confirmacao().await {
            Ok(resultado) => resultado.confirmada,
            Err(_) => false,
        }
    }
}

#[cfg(test)]
pub(crate) mod testes {
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    use central_core::adaptador::{EscritorDeEntrada, ProcessoIniciado};
    use central_core::analisadores::sessoes::{EstadoConsultaSessoes, ResultadoConsultaSessoes, SessaoColabListada};
    use central_core::processos::falso::ExecutorFalso;
    use central_core::processos::{
        EstadoExecucaoProcesso, ExecutorAssincrono, RequisicaoProcesso, ResultadoProcesso,
    };
    use tokio::sync::oneshot;

    use super::*;

    const JSON_PARADA: &str = r#"{"session_listed": false, "state": "stopped"}"#;
    const JSON_PRONTA: &str = r#"{"session_listed": true, "state": "ready", "profile_index": 1, "perfil": "Gemma 4 26B Q4 / L4", "actual_gpu": "NVIDIA L4", "vram_total_mib": 23034, "ollama_processor": "100% GPU"}"#;

    struct RegistroInicio {
        requisicao: RequisicaoProcesso,
        entradas: Arc<Mutex<Vec<String>>>,
        conclusao: Mutex<Option<oneshot::Sender<ResultadoProcesso>>>,
    }

    /// Porta de teste: `executar` delega ao `ExecutorFalso`; `iniciar` cria um processo falso.
    #[derive(Default)]
    struct InternoPorta {
        executor: ExecutorFalso,
        iniciados: Mutex<Vec<Arc<RegistroInicio>>>,
        linhas_ao_iniciar: Mutex<VecDeque<String>>,
    }

    /// Alça barata de clonar: o adaptador e o teste olham para o mesmo registro.
    #[derive(Clone, Default)]
    struct PortaTeste(Arc<InternoPorta>);

    impl std::ops::Deref for PortaTeste {
        type Target = InternoPorta;

        fn deref(&self) -> &InternoPorta {
            &self.0
        }
    }

    impl InternoPorta {
        fn entradas(&self, indice: usize) -> Vec<String> {
            self.iniciados.lock().unwrap()[indice].entradas.lock().unwrap().clone()
        }

        fn concluir(&self, indice: usize, resultado: ResultadoProcesso) {
            let registro = Arc::clone(&self.iniciados.lock().unwrap()[indice]);
            let envio = registro.conclusao.lock().unwrap().take().expect("já concluído");
            let _ = envio.send(resultado);
        }

        fn quantidade_iniciados(&self) -> usize {
            self.iniciados.lock().unwrap().len()
        }
    }

    impl ExecutorAssincrono for PortaTeste {
        async fn executar(&self, requisicao: &RequisicaoProcesso, cancelamento: &CancellationToken) -> ResultadoProcesso {
            self.executor.executar(requisicao, cancelamento).await
        }
    }

    impl IniciadorProcesso for PortaTeste {
        type Processo = ProcessoTeste;

        async fn iniciar(&self, requisicao: &RequisicaoProcesso) -> Result<ProcessoTeste, ResultadoProcesso> {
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

    struct ProcessoTeste {
        entrada_aberta: bool,
        entradas: Arc<Mutex<Vec<String>>>,
        conclusao: oneshot::Receiver<ResultadoProcesso>,
    }

    #[derive(Clone)]
    struct EscritorTeste {
        entradas: Arc<Mutex<Vec<String>>>,
    }

    impl EscritorDeEntrada for EscritorTeste {
        async fn escrever(&self, texto: &str) -> bool {
            self.entradas.lock().unwrap().push(texto.to_owned());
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
            self.entradas.lock().unwrap().push(texto.to_owned());
        }

        async fn aguardar_conclusao(&mut self, cancelamento: &CancellationToken) -> ResultadoProcesso {
            tokio::select! {
                resultado = &mut self.conclusao => resultado.unwrap_or_else(|_| {
                    ResultadoProcesso::falha(EstadoExecucaoProcesso::FalhaAoIniciar, "sem conclusão")
                }),
                () = cancelamento.cancelled() => {
                    ResultadoProcesso::falha(EstadoExecucaoProcesso::Cancelado, "cancelado")
                }
            }
        }
    }

    /// Consulta de sessões falsa: respostas na ordem; sem resposta, lista vazia.
    #[derive(Default)]
    pub(crate) struct ConsultaFalsa {
        pub(crate) respostas: Mutex<VecDeque<ResultadoConsultaSessoes>>,
        pub(crate) chamadas: AtomicUsize,
        pub(crate) espera: Mutex<Option<Duration>>,
    }

    impl IControleSessao for ConsultaFalsa {
        async fn consultar(&self, cancelamento: &CancellationToken) -> ResultadoConsultaSessoes {
            self.chamadas.fetch_add(1, Ordering::Relaxed);
            let espera = *self.espera.lock().unwrap();
            if let Some(espera) = espera {
                tokio::select! {
                    () = tokio::time::sleep(espera) => {}
                    () = cancelamento.cancelled() => {}
                }
            }
            self.respostas.lock().unwrap().pop_front().unwrap_or_else(lista_vazia)
        }

        async fn parar_vinculada(
            &self,
            _correlacao: &central_core::sessao::ResultadoCorrelacaoSessao,
            _cancelamento: &CancellationToken,
        ) -> Result<ResultadoProcesso, ErroSessao> {
            Ok(ResultadoProcesso::concluido(0, Vec::new()))
        }
    }

    pub(crate) fn lista_vazia() -> ResultadoConsultaSessoes {
        ResultadoConsultaSessoes {
            estado: EstadoConsultaSessoes::ListaVazia,
            sessoes: Vec::new(),
            linhas_nao_reconhecidas: Vec::new(),
            mensagem: "Nenhuma sessão.".to_owned(),
        }
    }

    pub(crate) fn com_sessao() -> ResultadoConsultaSessoes {
        ResultadoConsultaSessoes {
            estado: EstadoConsultaSessoes::Ok,
            sessoes: vec![SessaoColabListada {
                nome: "colab-1".to_owned(),
                endpoint: "https://exemplo".to_owned(),
                hardware: "L4".to_owned(),
                shape: "standard".to_owned(),
                variant: "GPU".to_owned(),
                status: None,
            }],
            linhas_nao_reconhecidas: Vec::new(),
            mensagem: "1 sessão.".to_owned(),
        }
    }

    pub(crate) fn desconhecida() -> ResultadoConsultaSessoes {
        ResultadoConsultaSessoes {
            estado: EstadoConsultaSessoes::Desconhecido,
            sessoes: Vec::new(),
            linhas_nao_reconhecidas: Vec::new(),
            mensagem: "Sem resposta.".to_owned(),
        }
    }

    type ControleTeste = ControleVm<PortaTeste, ConsultaFalsa>;

    struct Cenario {
        controle: Arc<ControleTeste>,
        porta: PortaTeste,
        eventos: Arc<Mutex<Vec<EventoVm>>>,
    }

    fn nome_trava() -> String {
        static CONTADOR: AtomicUsize = AtomicUsize::new(0);
        format!(
            r"Local\CentralColab.Teste.Vm.{}.{}",
            std::process::id(),
            CONTADOR.fetch_add(1, Ordering::Relaxed)
        )
    }

    fn cenario_com(consulta: ConsultaFalsa) -> Cenario {
        let porta = PortaTeste::default();
        let eventos: Arc<Mutex<Vec<EventoVm>>> = Arc::default();
        let coletor = Arc::clone(&eventos);
        let adaptador = ColabAdaptador::new(porta.clone(), r"C:\launcher", "wsl.exe", "Ubuntu").unwrap();
        let controle = ControleVm::new(
            Ok(adaptador),
            Arc::new(consulta),
            TravaInicioSessao::new(Some(&nome_trava())),
            CancellationToken::new(),
            Arc::new(move |evento| coletor.lock().unwrap().push(evento)),
        );
        Cenario {
            controle: Arc::new(controle),
            porta,
            eventos,
        }
    }

    fn cenario() -> Cenario {
        cenario_com(ConsultaFalsa::default())
    }

    fn terminou(eventos: &Arc<Mutex<Vec<EventoVm>>>) -> Vec<EventoVm> {
        eventos
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, EventoVm::Terminou { .. }))
            .cloned()
            .collect()
    }

    async fn esperar_reserva_aberta(porta: &PortaTeste) {
        for _ in 0..200 {
            if porta.quantidade_iniciados() > 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("o início nunca chegou ao adaptador");
    }

    #[test]
    fn catalogo_devolve_os_sete_perfis_com_rotulos_do_core() {
        let dto = perfis_do_catalogo();

        assert_eq!(dto.perfis.len(), 7);
        assert_eq!(dto.perfis[0].indice, 1);
        assert_eq!(dto.perfis[0].nome, CatalogoPerfis::TODOS[0].nome);
        assert_eq!(dto.perfis[6].indice, 7);
        assert!(dto.perfis[6].resumo.contains("Contexto: 262.144 tokens"));
        assert!(dto.perfis[0].resumo.starts_with("GPU: L4   •   Modelo: gemma4:26b-a4b-it-q4_K_M"));
        let json = serde_json::to_value(&dto).unwrap();
        assert_eq!(json["versaoContrato"], 1);
        assert_eq!(json["perfis"][0]["vramMinimaMib"], 21500);
    }

    #[tokio::test]
    async fn perfil_fora_do_catalogo_e_recusado_sem_chamar_processo() {
        let c = cenario();

        for indice in [0, 8, 99] {
            let erro = c.controle.iniciar(indice, true).expect_err("deve recusar");
            assert_eq!(erro.codigo, CodigoErro::PerfilInvalido);
            assert_eq!(erro.mensagem, "Perfil inválido: o índice deve estar entre 1 e 7.");
        }
        assert_eq!(c.porta.quantidade_iniciados(), 0);
        assert!(c.porta.executor.chamadas().is_empty());
        assert!(!c.controle.situacao_operacoes().operacao_em_curso);
    }

    #[tokio::test]
    async fn iniciar_sem_confirmacao_nao_consome_unidades() {
        let c = cenario();

        let erro = c.controle.iniciar(1, false).expect_err("deve recusar");

        assert_eq!(erro.codigo, CodigoErro::ConfirmacaoNecessaria);
        assert_eq!(c.porta.quantidade_iniciados(), 0);
    }

    #[tokio::test]
    async fn parar_sem_confirmacao_nao_chama_processo() {
        let c = cenario();

        let erro = c.controle.parar(false).await.expect_err("deve recusar");

        assert_eq!(erro.codigo, CodigoErro::ConfirmacaoNecessaria);
        assert!(c.porta.executor.chamadas().is_empty());
    }

    #[tokio::test]
    async fn launcher_ausente_recusa_com_o_motivo() {
        let eventos: Arc<Mutex<Vec<EventoVm>>> = Arc::default();
        let coletor = Arc::clone(&eventos);
        let controle: Arc<ControleTeste> = Arc::new(ControleVm::new(
            Err("Arquivos do launcher não foram encontrados.".to_owned()),
            Arc::new(ConsultaFalsa::default()),
            TravaInicioSessao::new(Some(&nome_trava())),
            CancellationToken::new(),
            Arc::new(move |e| coletor.lock().unwrap().push(e)),
        ));

        let erro = controle.iniciar(1, true).expect_err("deve recusar");

        assert_eq!(erro.codigo, CodigoErro::LauncherAusente);
        assert_eq!(erro.mensagem, "Arquivos do launcher não foram encontrados.");
        let situacao = controle.situacao();
        assert!(!situacao.launcher_disponivel);
        assert_eq!(situacao.fase, "Launcher ausente");
        assert_eq!(situacao.resumo, "Launcher não encontrado");
        assert_eq!(situacao.aviso.unwrap().nivel, NivelItem::Erro);
    }

    #[tokio::test]
    async fn segunda_operacao_de_vm_e_recusada_com_codigo_claro() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, Vec::new()));
        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        esperar_reserva_aberta(&c.porta).await;

        let segundo_inicio = c.controle.iniciar(2, true).expect_err("recusa");
        let parada = c.controle.parar(true).await.expect_err("recusa");
        let status = c.controle.status().await.expect_err("recusa");

        for erro in [segundo_inicio, parada, status] {
            assert_eq!(erro.codigo, CodigoErro::OperacaoVmEmAndamento);
        }
        // Só a primeira chegou ao processo: nenhum `--stop` nem `--status-json` saiu.
        assert_eq!(c.porta.quantidade_iniciados(), 1);
        assert_eq!(c.controle.situacao().operacao.unwrap().tipo, TipoOperacaoVm::Iniciar);

        c.porta.concluir(0, ResultadoProcesso::concluido(1, Vec::new()));
        tarefa.await.unwrap();
        assert!(!c.controle.situacao_operacoes().operacao_em_curso);
    }

    #[tokio::test]
    async fn inicio_com_sucesso_envia_indice_e_confirmacao_e_consulta_o_status() {
        let c = cenario();
        c.porta.linhas_ao_iniciar.lock().unwrap().push_back("Abra https://colab.exemplo.com/segredo para acompanhar".to_owned());
        // Consulta prévia: lista vazia (resposta padrão). Status depois do sucesso: pronta.
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_owned()]));

        let (dto, tarefa) = c.controle.iniciar(1, true).unwrap();
        esperar_reserva_aberta(&c.porta).await;
        for _ in 0..200 {
            if c.porta.entradas(0).len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(c.porta.entradas(0), vec!["1\n".to_owned(), "s\n".to_owned()]);
        let argumentos = &c.porta.iniciados.lock().unwrap()[0].requisicao.argumentos.clone();
        assert!(argumentos.contains(&"--gui-start".to_owned()));
        c.porta.concluir(0, ResultadoProcesso::concluido(0, Vec::new()));
        tarefa.await.unwrap();

        let fim = terminou(&c.eventos);
        assert_eq!(fim.len(), 1);
        match &fim[0] {
            EventoVm::Terminou { id_operacao, resultado, status, bloqueio, .. } => {
                assert_eq!(id_operacao, &dto.id_operacao);
                assert_eq!(*resultado, ResultadoOperacaoVm::Sucesso);
                assert!(bloqueio.is_none());
                let status = status.as_ref().expect("status depois do sucesso");
                assert_eq!(status.estado, EstadoSessaoColab::Pronta);
                assert_eq!(status.vram_texto, "23.034 MiB");
                assert_eq!(status.gpu_texto, "NVIDIA L4");
            }
            outro => panic!("evento inesperado: {outro:?}"),
        }
        let situacao = c.controle.situacao();
        assert!(situacao.sessao_ativa_conhecida);
        assert!(situacao.operacao.is_none());
        assert!(situacao.resumo.starts_with("Pronta"));
        // O registro nunca guarda o segredo cru.
        assert!(situacao.linhas.iter().all(|linha| !linha.contains("https://")), "{:?}", situacao.linhas);
        assert_eq!(c.controle.consulta.chamadas.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn sessao_existente_bloqueia_antes_de_reservar() {
        let consulta = ConsultaFalsa::default();
        consulta.respostas.lock().unwrap().push_back(com_sessao());
        let c = cenario_com(consulta);

        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        tarefa.await.unwrap();

        assert_eq!(c.porta.quantidade_iniciados(), 0, "nenhuma reserva pode sair");
        match &terminou(&c.eventos)[0] {
            EventoVm::Terminou { resultado, bloqueio, aviso, fase, .. } => {
                assert_eq!(*resultado, ResultadoOperacaoVm::Falha);
                assert_eq!(*bloqueio, Some(BloqueioInicio::SessaoExistente));
                assert_eq!(aviso.nivel, NivelItem::Atencao);
                assert_eq!(fase, "Início bloqueado");
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[tokio::test]
    async fn consulta_desconhecida_bloqueia_o_inicio() {
        let consulta = ConsultaFalsa::default();
        consulta.respostas.lock().unwrap().push_back(desconhecida());
        let c = cenario_com(consulta);

        let (_, tarefa) = c.controle.iniciar(3, true).unwrap();
        tarefa.await.unwrap();

        assert_eq!(c.porta.quantidade_iniciados(), 0);
        match &terminou(&c.eventos)[0] {
            EventoVm::Terminou { bloqueio, .. } => {
                assert_eq!(*bloqueio, Some(BloqueioInicio::ConsultaDesconhecida));
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[tokio::test]
    async fn outra_instancia_com_a_trava_bloqueia_o_inicio() {
        let c = cenario();
        // Segura a mesma trava nomeada, como outra Central aberta faria.
        let _retida = c.controle.trava.tentar_adquirir(Duration::ZERO);
        assert!(_retida.adquirida());

        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        tarefa.await.unwrap();

        assert_eq!(c.porta.quantidade_iniciados(), 0);
        assert_eq!(c.controle.consulta.chamadas.load(Ordering::Relaxed), 0);
        match &terminou(&c.eventos)[0] {
            EventoVm::Terminou { bloqueio, .. } => assert_eq!(*bloqueio, Some(BloqueioInicio::OutraInstancia)),
            outro => panic!("{outro:?}"),
        }
    }

    #[tokio::test]
    async fn cancelar_a_espera_escreve_p_e_termina_como_cancelada() {
        let c = cenario();
        // Depois do cancelamento, a conferência da VM encontra tudo parado.
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_owned()]));
        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        esperar_reserva_aberta(&c.porta).await;
        for _ in 0..200 {
            if c.porta.entradas(0).len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let resposta = c.controle.cancelar_espera().await.unwrap();
        let repetida = c.controle.cancelar_espera().await.unwrap();

        assert!(resposta.solicitado);
        assert_eq!(resposta.mensagem, "Cancelamento solicitado.");
        assert!(!repetida.solicitado);
        assert_eq!(c.porta.entradas(0).last().unwrap(), "P");
        assert!(c.controle.situacao().operacao.unwrap().cancelamento_solicitado);

        c.porta.concluir(0, ResultadoProcesso::concluido(3, Vec::new()));
        tarefa.await.unwrap();
        match &terminou(&c.eventos)[0] {
            EventoVm::Terminou { resultado, fase, aviso, .. } => {
                assert_eq!(*resultado, ResultadoOperacaoVm::Cancelada);
                assert_eq!(fase, "Reserva cancelada");
                assert_eq!(aviso.nivel, NivelItem::Atencao);
            }
            outro => panic!("{outro:?}"),
        }
        assert!(!c.controle.situacao().sessao_ativa_conhecida);
    }

    #[tokio::test]
    async fn cancelar_sem_inicio_em_andamento_nao_faz_nada() {
        let c = cenario();

        let resposta = c.controle.cancelar_espera().await.unwrap();

        assert!(!resposta.solicitado);
        assert_eq!(resposta.mensagem, "Nenhuma reserva em andamento para cancelar.");
    }

    #[tokio::test]
    async fn cancelar_durante_a_consulta_previa_para_a_consulta() {
        let consulta = ConsultaFalsa::default();
        *consulta.espera.lock().unwrap() = Some(Duration::from_secs(30));
        let c = cenario_com(consulta);
        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        for _ in 0..200 {
            if c.controle.consulta.chamadas.load(Ordering::Relaxed) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let resposta = c.controle.cancelar_espera().await.unwrap();
        tarefa.await.unwrap();

        assert!(resposta.solicitado);
        assert_eq!(c.porta.quantidade_iniciados(), 0, "nenhuma VM foi pedida");
        match &terminou(&c.eventos)[0] {
            EventoVm::Terminou { resultado, .. } => assert_eq!(*resultado, ResultadoOperacaoVm::Cancelada),
            outro => panic!("{outro:?}"),
        }
    }

    #[tokio::test]
    async fn falha_ao_iniciar_confere_a_vm_e_avisa_quando_ela_ficou_ligada() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_owned()]));
        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        esperar_reserva_aberta(&c.porta).await;
        c.porta.concluir(0, ResultadoProcesso::concluido(1, Vec::new()));
        tarefa.await.unwrap();

        match &terminou(&c.eventos)[0] {
            EventoVm::Terminou { resultado, aviso, .. } => {
                assert_eq!(*resultado, ResultadoOperacaoVm::Falha);
                assert_eq!(aviso.nivel, NivelItem::Erro);
                assert_eq!(aviso.texto, MENSAGEM_VM_LIGADA);
            }
            outro => panic!("{outro:?}"),
        }
        assert!(c.controle.situacao().sessao_ativa_conhecida);
    }

    #[tokio::test]
    async fn parar_usa_stop_com_confirmacao_e_nunca_stop_all() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, Vec::new()));
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_owned()]));

        let resultado = c.controle.parar(true).await.unwrap();

        assert!(resultado.confirmada);
        assert_eq!(resultado.fase, "Parada confirmada");
        assert_eq!(resultado.aviso.nivel, NivelItem::Ok);
        let chamadas = c.porta.executor.chamadas();
        assert!(chamadas[0].argumentos.contains(&"--stop".to_owned()));
        assert!(chamadas.iter().all(|c| !c.argumentos.iter().any(|a| a.contains("--all"))));
        assert_eq!(chamadas[0].tempo_limite, Some(Duration::from_secs(150)));
        assert!(!c.controle.situacao().sessao_ativa_conhecida);
        assert_eq!(c.controle.situacao().resumo, "Sessão parada (confirmada)");
    }

    #[tokio::test]
    async fn parada_nao_confirmada_mantem_a_sessao_conhecida() {
        let c = cenario();
        // A VM estava pronta (status anterior) e o `--stop` falhou.
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_owned()]));
        c.controle.status().await.unwrap();
        c.porta.executor.responder(ResultadoProcesso::concluido(2, Vec::new()));

        let resultado = c.controle.parar(true).await.unwrap();

        assert!(!resultado.confirmada);
        assert_eq!(resultado.aviso.nivel, NivelItem::Erro);
        assert_eq!(resultado.fase, "Parada não confirmada");
        assert!(c.controle.situacao().sessao_ativa_conhecida);
    }

    #[tokio::test]
    async fn status_traduz_os_textos_e_usa_45_segundos() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_owned()]));

        let resposta = c.controle.status().await.unwrap();

        assert!(resposta.sucesso);
        let status = resposta.status.unwrap();
        assert_eq!(status.estado_texto, "Pronta");
        assert_eq!(status.ollama_texto, "100% GPU");
        assert_eq!(status.nivel, NivelItem::Ok);
        assert_eq!(c.porta.executor.chamadas()[0].tempo_limite, Some(Duration::from_secs(45)));
        assert!(c.controle.situacao().sessao_ativa_conhecida);
    }

    #[tokio::test]
    async fn status_sem_json_vira_desconhecido_sem_mudar_a_sessao_conhecida() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_owned()]));
        c.controle.status().await.unwrap();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec!["lixo".to_owned()]));

        let resposta = c.controle.status().await.unwrap();

        assert!(!resposta.sucesso);
        assert!(resposta.status.is_none());
        assert_eq!(resposta.fase, "Falha ao consultar estado");
        assert_eq!(resposta.aviso.nivel, NivelItem::Erro);
        let situacao = c.controle.situacao();
        assert!(situacao.sessao_ativa_conhecida, "a última sessão confirmada continua valendo");
        assert_eq!(situacao.resumo, "Estado desconhecido");
    }

    #[tokio::test]
    async fn registro_guarda_no_maximo_500_linhas() {
        let c = cenario();
        for numero in 0..520 {
            c.controle.registrar_linha("vm-x", &format!("linha {numero}"));
        }

        let linhas = c.controle.situacao().linhas;

        assert_eq!(linhas.len(), LIMITE_LINHAS_REGISTRO);
        assert_eq!(linhas.first().unwrap(), "linha 20");
        assert_eq!(linhas.last().unwrap(), "linha 519");
    }

    #[tokio::test]
    async fn encerrar_para_fechamento_com_inicio_so_cancela_a_espera() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_owned()]));
        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        esperar_reserva_aberta(&c.porta).await;
        for _ in 0..200 {
            if c.porta.entradas(0).len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let confirmado = c.controle.encerrar_para_fechamento().await;

        assert!(!confirmado, "cancelar a espera não conta como encerrado");
        assert_eq!(c.porta.entradas(0).last().unwrap(), "P");
        c.porta.concluir(0, ResultadoProcesso::concluido(3, Vec::new()));
        tarefa.await.unwrap();
    }

    #[tokio::test]
    async fn eventos_serializam_com_tipo_e_campos_em_camel_case() {
        let evento = EventoVm::Terminou {
            versao_contrato: 1,
            id_operacao: "vm-1".to_owned(),
            operacao: TipoOperacaoVm::Iniciar,
            resultado: ResultadoOperacaoVm::Cancelada,
            fase: "Reserva cancelada".to_owned(),
            aviso: AvisoDto::new(NivelItem::Atencao, "x"),
            bloqueio: Some(BloqueioInicio::OutraInstancia),
            status: None,
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(json["tipo"], "terminou");
        assert_eq!(json["idOperacao"], "vm-1");
        assert_eq!(json["resultado"], "cancelada");
        assert_eq!(json["bloqueio"], "outraInstancia");
        assert_eq!(json["aviso"]["nivel"], "atencao");
        assert!(json["status"].is_null());
        let fase = serde_json::to_value(EventoVm::Fase {
            versao_contrato: 1,
            id_operacao: "vm-1".to_owned(),
            fase: "f".to_owned(),
        })
        .unwrap();
        assert_eq!(fase["tipo"], "fase");
        assert_eq!(fase["versaoContrato"], 1);
    }

    #[tokio::test]
    async fn dtos_de_situacao_serializam_em_camel_case() {
        let c = cenario();

        let json = serde_json::to_value(c.controle.situacao()).unwrap();

        assert_eq!(json["versaoContrato"], 1);
        assert_eq!(json["launcherDisponivel"], true);
        assert_eq!(json["fase"], "Aguardando ação");
        assert_eq!(json["sessaoAtivaConhecida"], false);
        assert!(json["operacao"].is_null());
        assert_eq!(json["nivelResumo"], "desconhecido");
    }

    #[tokio::test]
    async fn reabrir_tunel_sucesso_atualiza_status_e_emite_terminou() {
        let c = cenario();
        c.porta.executor.responder(ResultadoProcesso::concluido(
            0,
            vec!["TUNEL_REABERTO: http://127.0.0.1:18100/v1 | gemma4".to_owned()],
        ));
        let json_com_tunel = r#"{"session_listed": true, "state": "ready", "profile_index": 1, "profile": "Gemma 4 26B Q4 / L4 (32K)", "model": "gemma4:26b-a4b-it-q4_K_M", "tunnel_process_alive": true, "ssh_port_open": true, "local_port": 18100, "endpoint_url": "http://127.0.0.1:18100/v1", "tunnel_status": "open", "windows_api_accessible": true}"#;
        c.porta
            .executor
            .responder(ResultadoProcesso::concluido(0, vec![json_com_tunel.to_owned()]));

        let resultado = c.controle.reabrir_tunel().await.unwrap();

        assert!(resultado.sucesso);
        let status = resultado.status.expect("status posterior");
        assert_eq!(status.status_tunel, "aberto");
        assert_eq!(status.porta_local, 18100);
        assert_eq!(status.endpoint_url, "http://127.0.0.1:18100/v1");
        assert_eq!(status.modelo.as_deref(), Some("gemma4:26b-a4b-it-q4_K_M"));
        assert!(c.controle.situacao().operacao.is_none());
    }

    #[tokio::test]
    async fn verificar_silencioso_pula_quando_ha_operacao_ativa() {
        let c = cenario();
        c.porta
            .executor
            .responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_owned()]));
        let (_, tarefa) = c.controle.iniciar(1, true).unwrap();
        esperar_reserva_aberta(&c.porta).await;

        let leitura = c.controle.verificar_silencioso(&CancellationToken::new()).await;
        assert!(leitura.is_none());

        c.porta.concluir(0, ResultadoProcesso::concluido(3, Vec::new()));
        tarefa.await.unwrap();
    }

    #[tokio::test]
    async fn verificar_silencioso_detecta_queda_da_vm() {
        let c = cenario();
        c.porta
            .executor
            .responder(ResultadoProcesso::concluido(0, vec![JSON_PRONTA.to_owned()]));
        let _ = c.controle.status().await.unwrap();

        c.porta
            .executor
            .responder(ResultadoProcesso::concluido(0, vec![JSON_PARADA.to_owned()]));
        let leitura = c
            .controle
            .verificar_silencioso(&CancellationToken::new())
            .await
            .expect("leitura realizada");

        assert!(leitura.estava_ativa);
        assert!(!leitura.parada_intencional);
        assert_eq!(leitura.status.unwrap().estado, EstadoSessaoColab::Parada);
    }
}
