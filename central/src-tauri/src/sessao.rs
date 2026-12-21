//! Página Sessão: estado das duas VMs, conferência de sessões, abrir notebook e troca de VM.
//! Porte de `SessaoViewModel.cs` sobre `central_core::sessao` e `central_core::vm`.
//!
//! Regras de segurança:
//! - Nenhum comando recebe caminho ou URL. A modalidade é um enum validado pelo serde e a URL do
//!   notebook vem dos ajustes salvos e passa pelo `ValidadorUrlNotebook`. O notebook abre com
//!   `explorer.exe` e um único argumento.
//! - Abrir o notebook nunca inicia a VM. Outra VM recente ou troca pendente bloqueia; outra VM
//!   sem sinal ou ilegível, ou sem pasta do Drive, só abre com `confirmado: true`.
//! - Uma operação de sessão por vez (conferir, abrir ou trocar), como o `Ocupada` do WPF.
//! - A confirmação "nenhuma VM ligada no navegador" não bloqueia a troca esperando a interface:
//!   `troca_retomar` recebe a resposta pronta. Sem ela, a troca para em `Interrompida`, com a
//!   próxima ação gravada, e a interface retoma depois com a resposta explícita.
//! - O vínculo de sessão continua desligado em produção (correlação `NaoVinculada`), como no WPF.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use central_core::analisadores::sanitizador::sanitizar;
use central_core::analisadores::sessoes::{
    EstadoConsultaSessoes, ResultadoConsultaSessoes, SessaoColabListada, ValidadorUrlNotebook,
};
use central_core::drive::{Relogio, RelogioSistema};
use central_core::processos::ResultadoProcesso;
use central_core::sessao::{
    ArmazenamentoEstadoTrocaArquivo, ErroSessao, EstadoPassoTroca, EstadoTrocaVmPersistido, IArmazenamentoEstadoTroca,
    IControleSessao, MaquinaTrocaVm, PassosTrocaAssistida, ResultadoCorrelacaoSessao,
};
use central_core::vm::{self, LeituraEstadoVm, ModalidadeVm, SituacaoEstadoVm};
use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::comum::{AvisoDto, CodigoErro, ErroComando, NivelItem};
use crate::consumo::VERSAO_CONTRATO;
use crate::paginas_vm::{formatar_idade, SituacaoVmDto};
use crate::vm_controle::OperacaoIniciadaDto;

/// Evento de progresso da troca de VM.
pub const EVENTO_TROCA: &str = "sessao://troca";

pub const TEXTO_AINDA_NAO_VERIFICADO: &str = "Ainda não verificado";
pub const TEXTO_FALHA_GRAVACAO: &str =
    "Não consegui gravar o andamento da troca neste PC, então parei. Confira o espaço em disco e retome a troca.";
const TEXTO_SEM_RAIZ: &str = "Pasta do Google Drive não configurada.";
const MENSAGEM_OCUPADA: &str =
    "Já há uma operação da página Sessão em andamento. Aguarde terminar antes de começar outra.";
const MENSAGEM_SEM_TROCA_PENDENTE: &str = "Não há troca de VM pendente para retomar.";

/// Passos da troca e seus títulos (`DefinicoesPassos` do WPF).
const PASSOS: [(EstadoPassoTroca, &str, &str); 6] = [
    (EstadoPassoTroca::AguardandoFimLoteOuCheckpoint, "aguardandoFimLoteOuCheckpoint", "Aguardar fim do lote ou checkpoint"),
    (EstadoPassoTroca::SincronizandoEConfirmando, "sincronizandoEConfirmando", "Confirmar salvamento no Drive"),
    (EstadoPassoTroca::ParandoPonteTelegram, "parandoPonteTelegram", "Confirmar parada do bot do Telegram"),
    (EstadoPassoTroca::EncerrandoSessao, "encerrandoSessao", "Encerrar sessão vinculada"),
    (EstadoPassoTroca::ConfirmandoAusencia, "confirmandoAusencia", "Confirmar ausência da sessão"),
    (EstadoPassoTroca::LiberandoNovaReserva, "liberandoNovaReserva", "Liberar a outra VM"),
];

// ---------------------------------------------------------------------------------------------
// Modalidade.
// ---------------------------------------------------------------------------------------------

/// Modalidade de VM. Só estes dois valores atravessam a fronteira com a interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModalidadeDto {
    OpenCode,
    Midia,
}

impl ModalidadeDto {
    pub fn para_core(self) -> ModalidadeVm {
        match self {
            Self::OpenCode => ModalidadeVm::OpenCode,
            Self::Midia => ModalidadeVm::Midia,
        }
    }

    pub fn do_core(modalidade: ModalidadeVm) -> Self {
        match modalidade {
            ModalidadeVm::OpenCode => Self::OpenCode,
            ModalidadeVm::Midia => Self::Midia,
        }
    }

    pub fn outra(self) -> Self {
        match self {
            Self::OpenCode => Self::Midia,
            Self::Midia => Self::OpenCode,
        }
    }

    /// Nome mostrado (`NomeModalidade` do WPF).
    pub fn nome(self) -> &'static str {
        match self {
            Self::OpenCode => "OpenCode",
            Self::Midia => "Mídia AV1",
        }
    }

    fn descricao(self) -> &'static str {
        match self {
            Self::OpenCode => "Ambiente de programação com Ollama e OpenCode",
            Self::Midia => "Conversão de vídeos em lote com AV1",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// DTOs.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CartaoModalidadeDto {
    pub modalidade: ModalidadeDto,
    pub titulo: String,
    pub descricao: String,
    pub situacao: Option<SituacaoVmDto>,
    pub situacao_texto: String,
    pub nivel: NivelItem,
    pub bloqueado: bool,
    pub motivo_bloqueio: Option<String>,
    /// A abertura exige o diálogo "Abrir mesmo assim" / "Já conferi, abrir".
    pub exige_confirmacao: bool,
    pub notebook_disponivel: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SituacaoPassoDto {
    Concluido,
    Interrompido,
    EmAndamento,
    Cancelado,
    Pendente,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PassoTrocaDto {
    pub numero: u32,
    pub passo: String,
    pub titulo: String,
    pub situacao: SituacaoPassoDto,
    pub situacao_texto: String,
    pub nivel: NivelItem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirecaoTrocaDto {
    pub origem: ModalidadeDto,
    pub destino: ModalidadeDto,
    pub rotulo: String,
}

/// Troca registrada em `troca.json`, já traduzida para a tela.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrocaDto {
    pub id_troca: String,
    pub origem: ModalidadeDto,
    pub destino: ModalidadeDto,
    pub estado: String,
    pub resumo: String,
    pub motivo: Option<String>,
    pub proxima_acao: Option<String>,
    pub passos: Vec<PassoTrocaDto>,
    pub pendente: bool,
    pub pode_cancelar: bool,
    pub pode_retomar: bool,
    pub em_andamento: bool,
    pub nova_reserva_liberada: bool,
    pub atualizado_em: DateTime<FixedOffset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessaoEstadoDto {
    pub versao_contrato: u8,
    pub raiz_configurada: bool,
    pub cartoes: Vec<CartaoModalidadeDto>,
    pub direcoes: Vec<DirecaoTrocaDto>,
    pub resumo_troca: String,
    pub troca: Option<TrocaDto>,
    pub passos: Vec<PassoTrocaDto>,
    pub operacao_em_andamento: bool,
    pub pode_iniciar_troca: bool,
    pub pode_retomar_troca: bool,
    pub pode_cancelar_troca: bool,
    pub aviso: Option<AvisoDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConferenciaSessoesDto {
    pub versao_contrato: u8,
    pub estado: EstadoConsultaSessoes,
    pub titulo: String,
    pub detalhe: String,
    pub nivel: NivelItem,
    pub sessoes: Vec<SessaoColabListada>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmacaoDto {
    pub titulo: String,
    pub mensagem: String,
    pub rotulo_confirmar: String,
    pub rotulo_cancelar: String,
    /// Aviso mostrado quando a pessoa cancela o diálogo.
    pub aviso_se_cancelar: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ResultadoAbertura {
    Aberto,
    Bloqueado,
    ConfirmacaoNecessaria,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoAbrirNotebookDto {
    pub versao_contrato: u8,
    pub resultado: ResultadoAbertura,
    pub aviso: AvisoDto,
    pub confirmacao: Option<ConfirmacaoDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelamentoTrocaDto {
    pub versao_contrato: u8,
    pub troca: TrocaDto,
    pub aviso: AvisoDto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TipoTroca {
    Iniciar,
    Retomar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ResultadoTroca {
    Concluida,
    Interrompida,
    Cancelada,
    Falha,
}

/// Evento `sessao://troca`. O campo `tipo` discrimina o formato.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum EventoTroca {
    Iniciada {
        versao_contrato: u8,
        id_operacao: String,
        operacao: TipoTroca,
    },
    Progresso {
        versao_contrato: u8,
        id_operacao: String,
        troca: TrocaDto,
    },
    Terminou {
        versao_contrato: u8,
        id_operacao: String,
        resultado: ResultadoTroca,
        troca: Option<TrocaDto>,
        aviso: AvisoDto,
    },
}

pub type EmissorTroca = Arc<dyn Fn(EventoTroca) + Send + Sync>;

// ---------------------------------------------------------------------------------------------
// Funções puras.
// ---------------------------------------------------------------------------------------------

/// Texto e nível do cartão (`AtualizarCartao` do WPF).
pub fn situacao_do_cartao(leitura: Option<&LeituraEstadoVm>, raiz_configurada: bool) -> (String, NivelItem) {
    let Some(leitura) = leitura else {
        return (
            if raiz_configurada { TEXTO_AINDA_NAO_VERIFICADO } else { TEXTO_SEM_RAIZ }.to_owned(),
            NivelItem::Desconhecido,
        );
    };
    let sufixo = leitura
        .idade
        .map(|idade| format!(" ({})", formatar_idade(idade.num_seconds())))
        .unwrap_or_default();
    match leitura.situacao {
        SituacaoEstadoVm::Recente => (format!("Sinal recente{sufixo}"), NivelItem::Ok),
        SituacaoEstadoVm::SemSinalRecente => (
            format!("Sem sinal recente{sufixo}. A VM pode ter caído ou o Drive pode estar atrasado"),
            NivelItem::Atencao,
        ),
        SituacaoEstadoVm::Encerrada => (format!("Encerrada{sufixo}"), NivelItem::Desconhecido),
        SituacaoEstadoVm::Ilegivel => ("Estado ilegível no Drive".to_owned(), NivelItem::Erro),
        SituacaoEstadoVm::Ausente => ("Nenhuma sessão registrada".to_owned(), NivelItem::Desconhecido),
    }
}

/// `true` enquanto a troca não terminou nem foi cancelada (`EhTrocaPendente` do WPF).
pub fn troca_pendente(estado: Option<&EstadoTrocaVmPersistido>) -> bool {
    estado.is_some_and(|e| !matches!(e.estado_atual, EstadoPassoTroca::Concluida | EstadoPassoTroca::Cancelada))
}

/// O encerramento da sessão já começou ou terminou: cancelar deixou de ser seguro.
fn encerramento_iniciado(estado: &EstadoTrocaVmPersistido) -> bool {
    matches!(
        estado.estado_atual,
        EstadoPassoTroca::EncerrandoSessao | EstadoPassoTroca::ConfirmandoAusencia | EstadoPassoTroca::LiberandoNovaReserva
    ) || estado.passos_concluidos.contains(&EstadoPassoTroca::EncerrandoSessao)
}

fn nome_do_estado(estado: EstadoPassoTroca) -> &'static str {
    match estado {
        EstadoPassoTroca::NaoIniciada => "naoIniciada",
        EstadoPassoTroca::Concluida => "concluida",
        EstadoPassoTroca::Interrompida => "interrompida",
        EstadoPassoTroca::Cancelada => "cancelada",
        outro => PASSOS
            .iter()
            .find(|(passo, _, _)| *passo == outro)
            .map(|(_, nome, _)| *nome)
            .unwrap_or("naoIniciada"),
    }
}

fn passos_pendentes() -> Vec<PassoTrocaDto> {
    PASSOS
        .iter()
        .enumerate()
        .map(|(indice, (_, nome, titulo))| PassoTrocaDto {
            numero: indice as u32 + 1,
            passo: (*nome).to_owned(),
            titulo: (*titulo).to_owned(),
            situacao: SituacaoPassoDto::Pendente,
            situacao_texto: "Pendente".to_owned(),
            nivel: NivelItem::Desconhecido,
        })
        .collect()
}

/// Troca da tela (`AplicarEstadoTroca` do WPF). `executando` é a troca rodando agora, neste app.
pub fn montar_troca(estado: &EstadoTrocaVmPersistido, executando: bool) -> TrocaDto {
    let origem = ModalidadeDto::do_core(estado.origem);
    let destino = ModalidadeDto::do_core(estado.destino);
    let direcao = format!("{} → {}", origem.nome(), destino.nome());
    let pendente = troca_pendente(Some(estado));
    let mut resumo = match estado.estado_atual {
        EstadoPassoTroca::Concluida => format!("Troca concluída ({direcao})"),
        EstadoPassoTroca::Cancelada => format!("Troca cancelada ({direcao})"),
        EstadoPassoTroca::Interrompida => format!("Troca interrompida ({direcao})"),
        EstadoPassoTroca::NaoIniciada => format!("Troca iniciada ({direcao})"),
        _ => format!("Troca em andamento ({direcao})"),
    };
    let mut motivo = estado.motivo.clone();
    let mut proxima_acao = estado.proxima_acao.clone();

    // Uma troca pendente sem estar rodando aqui é de uma Central que foi fechada no meio.
    let parada_no_meio = !executando && pendente && estado.estado_atual != EstadoPassoTroca::Interrompida;
    if parada_no_meio {
        resumo = format!("Troca interrompida ({direcao})");
        motivo = Some("A Central foi fechada durante a troca.".to_owned());
        proxima_acao = Some("Retome a troca. A Central confere o estado outra vez antes de continuar.".to_owned());
    }

    let passos = PASSOS
        .iter()
        .enumerate()
        .map(|(indice, (passo, nome, titulo))| {
            let (situacao, texto, nivel) = if estado.passos_concluidos.contains(passo) {
                (SituacaoPassoDto::Concluido, "Concluído", NivelItem::Ok)
            } else if (parada_no_meio || estado.estado_atual == EstadoPassoTroca::Interrompida)
                && estado.proximo_passo == Some(*passo)
            {
                (SituacaoPassoDto::Interrompido, "Interrompido", NivelItem::Atencao)
            } else if estado.estado_atual == *passo {
                (SituacaoPassoDto::EmAndamento, "Em andamento", NivelItem::Andamento)
            } else if estado.estado_atual == EstadoPassoTroca::Cancelada {
                (SituacaoPassoDto::Cancelado, "Cancelado", NivelItem::Desconhecido)
            } else {
                (SituacaoPassoDto::Pendente, "Pendente", NivelItem::Desconhecido)
            };
            PassoTrocaDto {
                numero: indice as u32 + 1,
                passo: (*nome).to_owned(),
                titulo: (*titulo).to_owned(),
                situacao,
                situacao_texto: texto.to_owned(),
                nivel,
            }
        })
        .collect();

    TrocaDto {
        id_troca: estado.id_troca.clone(),
        origem,
        destino,
        estado: nome_do_estado(estado.estado_atual).to_owned(),
        resumo,
        motivo: motivo.map(|texto| sanitizar(&texto)),
        proxima_acao: proxima_acao.map(|texto| sanitizar(&texto)),
        passos,
        pendente,
        pode_cancelar: !executando && pendente && !encerramento_iniciado(estado),
        pode_retomar: !executando && pendente,
        em_andamento: executando,
        nova_reserva_liberada: estado.nova_reserva_liberada,
        atualizado_em: estado.atualizado_em,
    }
}

/// Decisão de abrir o notebook (`AbrirNotebookAsync` do WPF), sem efeito colateral.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisaoAbertura {
    Liberar,
    Bloquear(String),
    Confirmar(ConfirmacaoDto),
}

pub fn avaliar_abertura(
    modalidade: ModalidadeDto,
    leitura_outra: Option<&LeituraEstadoVm>,
    pendente: bool,
) -> DecisaoAbertura {
    let atual = modalidade.nome();
    let outra = modalidade.outra().nome();
    if pendente {
        return DecisaoAbertura::Bloquear(format!(
            "Abertura de {atual} bloqueada: há uma troca de VM pendente ainda não concluída. Retome ou cancele a troca antes."
        ));
    }
    let Some(leitura) = leitura_outra else {
        return DecisaoAbertura::Confirmar(ConfirmacaoDto {
            titulo: format!("Abrir notebook de {atual}"),
            mensagem: format!(
                "Não foi possível verificar o estado de {outra} porque a pasta do Google Drive não está configurada. \
                 Antes de abrir, confira em Gerenciar sessões, no Colab, se não há outra VM ligada. Deseja abrir mesmo assim?"
            ),
            rotulo_confirmar: "Abrir mesmo assim".to_owned(),
            rotulo_cancelar: "Cancelar".to_owned(),
            aviso_se_cancelar: format!("Abertura de {atual} cancelada."),
        });
    };
    match leitura.situacao {
        SituacaoEstadoVm::Recente => DecisaoAbertura::Bloquear(format!(
            "Abertura de {atual} bloqueada: {outra} deu sinal recentemente. Use \"Trocar de VM\" para encerrar com segurança."
        )),
        SituacaoEstadoVm::SemSinalRecente | SituacaoEstadoVm::Ilegivel => {
            let motivo = if leitura.situacao == SituacaoEstadoVm::SemSinalRecente {
                format!("o último sinal de {outra} é antigo (a VM pode ainda estar ligada ou o Drive pode estar atrasado)")
            } else {
                format!("o estado de {outra} no Drive está ilegível")
            };
            DecisaoAbertura::Confirmar(ConfirmacaoDto {
                titulo: format!("Conferir antes de abrir {atual}"),
                mensagem: format!(
                    "Atenção: {motivo}. Confira em Gerenciar sessões, no Colab, se não há sessão ativa antes de abrir outro notebook. Deseja continuar?"
                ),
                rotulo_confirmar: "Já conferi, abrir".to_owned(),
                rotulo_cancelar: "Cancelar".to_owned(),
                aviso_se_cancelar: format!("Abertura de {atual} cancelada. Confira em Gerenciar sessões, no Colab."),
            })
        }
        SituacaoEstadoVm::Ausente | SituacaoEstadoVm::Encerrada => DecisaoAbertura::Liberar,
    }
}

fn montar_cartao(
    modalidade: ModalidadeDto,
    propria: Option<&LeituraEstadoVm>,
    outra: Option<&LeituraEstadoVm>,
    raiz_configurada: bool,
    pendente: bool,
    notebook_disponivel: bool,
) -> CartaoModalidadeDto {
    let (situacao_texto, nivel) = situacao_do_cartao(propria, raiz_configurada);
    let nome_outra = modalidade.outra().nome();
    let (bloqueado, motivo, exige) = if pendente {
        (true, Some("Bloqueado: há uma troca de VM pendente ainda não concluída.".to_owned()), false)
    } else if outra.is_some_and(|l| l.situacao == SituacaoEstadoVm::Recente) {
        (
            true,
            Some(format!("Bloqueado: {nome_outra} deu sinal recentemente. Use \"Trocar de VM\" primeiro.")),
            false,
        )
    } else if outra.is_some_and(|l| matches!(l.situacao, SituacaoEstadoVm::SemSinalRecente | SituacaoEstadoVm::Ilegivel)) {
        (
            false,
            Some(format!("Exige confirmação: confira {nome_outra} em Gerenciar sessões, no Colab.")),
            true,
        )
    } else {
        (false, None, outra.is_none())
    };
    CartaoModalidadeDto {
        modalidade,
        titulo: modalidade.nome().to_owned(),
        descricao: modalidade.descricao().to_owned(),
        situacao: propria.map(|l| SituacaoVmDto::from(l.situacao)),
        situacao_texto,
        nivel,
        bloqueado,
        motivo_bloqueio: motivo,
        exige_confirmacao: exige,
        notebook_disponivel,
    }
}

/// Resposta da conferência (`ConferirSessoesAsync` do WPF). Lista vazia nunca é prova.
pub fn montar_conferencia(resultado: &ResultadoConsultaSessoes) -> ConferenciaSessoesDto {
    let (nivel, titulo, detalhe) = match resultado.estado {
        EstadoConsultaSessoes::Ok => (
            NivelItem::Atencao,
            if resultado.sessoes.len() == 1 {
                "1 sessão ativa encontrada".to_owned()
            } else {
                format!("{} sessões ativas encontradas", resultado.sessoes.len())
            },
            resultado.mensagem.clone(),
        ),
        EstadoConsultaSessoes::ListaVazia => (
            NivelItem::Desconhecido,
            "O Colab não listou nenhuma sessão".to_owned(),
            "Uma VM aberta pelo navegador pode não aparecer aqui. Para ter certeza, confira em Gerenciar sessões, no Colab."
                .to_owned(),
        ),
        EstadoConsultaSessoes::Desconhecido => (
            NivelItem::Desconhecido,
            "Desconhecido".to_owned(),
            resultado.mensagem.clone(),
        ),
    };
    ConferenciaSessoesDto {
        versao_contrato: VERSAO_CONTRATO,
        estado: resultado.estado,
        titulo,
        detalhe: sanitizar(&detalhe),
        nivel,
        sessoes: resultado
            .sessoes
            .iter()
            .map(|sessao| SessaoColabListada {
                nome: sanitizar(&sessao.nome),
                endpoint: sanitizar(&sessao.endpoint),
                hardware: sanitizar(&sessao.hardware),
                shape: sanitizar(&sessao.shape),
                variant: sanitizar(&sessao.variant),
                status: sessao.status.as_deref().map(sanitizar),
            })
            .collect(),
    }
}

fn erro_de_sessao(erro: &ErroSessao) -> ErroComando {
    match erro {
        ErroSessao::Armazenamento(_) | ErroSessao::Io(_) => ErroComando::falha(TEXTO_FALHA_GRAVACAO),
        outro => ErroComando::new(CodigoErro::TrocaInvalida, outro.to_string()),
    }
}

fn aviso_do_fim(estado: &EstadoTrocaVmPersistido) -> (ResultadoTroca, AvisoDto) {
    let motivo = |padrao: &str| sanitizar(estado.motivo.as_deref().unwrap_or(padrao));
    match estado.estado_atual {
        EstadoPassoTroca::Concluida => (
            ResultadoTroca::Concluida,
            AvisoDto::new(NivelItem::Ok, motivo("Troca concluída. A outra VM já pode ser aberta.")),
        ),
        EstadoPassoTroca::Cancelada => (
            ResultadoTroca::Cancelada,
            AvisoDto::new(NivelItem::Atencao, motivo("Troca cancelada antes do encerramento.")),
        ),
        _ => (
            ResultadoTroca::Interrompida,
            AvisoDto::new(NivelItem::Atencao, motivo("Troca interrompida. Veja o motivo e a próxima ação abaixo.")),
        ),
    }
}

// ---------------------------------------------------------------------------------------------
// Portas.
// ---------------------------------------------------------------------------------------------

/// O que a página precisa dos ajustes salvos, lido a cada chamada.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigSessao {
    pub raiz_drive: Option<String>,
    pub notebook_opencode: Option<String>,
    pub notebook_midia: Option<String>,
}

impl ConfigSessao {
    fn notebook(&self, modalidade: ModalidadeDto) -> Option<&str> {
        match modalidade {
            ModalidadeDto::OpenCode => self.notebook_opencode.as_deref(),
            ModalidadeDto::Midia => self.notebook_midia.as_deref(),
        }
    }
}

pub type LeitorConfig = Arc<dyn Fn() -> ConfigSessao + Send + Sync>;

/// Abre um endereço no navegador padrão. Em produção, `explorer.exe` com um único argumento.
pub trait AbridorUrl: Send + Sync {
    fn abrir(&self, url: &str) -> io::Result<()>;
}

/// Compartilha o controle de sessões entre a consulta avulsa e os passos da troca.
pub struct ControleCompartilhado<C: IControleSessao>(pub Arc<C>);

impl<C: IControleSessao> IControleSessao for ControleCompartilhado<C> {
    async fn consultar(&self, cancelamento: &CancellationToken) -> ResultadoConsultaSessoes {
        self.0.consultar(cancelamento).await
    }

    async fn parar_vinculada(
        &self,
        correlacao: &ResultadoCorrelacaoSessao,
        cancelamento: &CancellationToken,
    ) -> Result<ResultadoProcesso, ErroSessao> {
        self.0.parar_vinculada(correlacao, cancelamento).await
    }
}

fn bloquear<T>(trava: &Mutex<T>) -> MutexGuard<'_, T> {
    trava.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ocupacao {
    Conferir,
    Abrir,
    Troca,
}

/// Serviço da página Sessão. Um por aplicativo.
pub struct ServicoSessao<C: IControleSessao> {
    consulta: Arc<C>,
    caminho_troca: PathBuf,
    config: LeitorConfig,
    abridor: Arc<dyn AbridorUrl>,
    relogio: Arc<dyn Relogio>,
    encerramento: CancellationToken,
    emissor: EmissorTroca,
    contador: AtomicU64,
    ocupada: Mutex<Option<Ocupacao>>,
}

struct GuardaOcupacao<'a>(&'a Mutex<Option<Ocupacao>>);

impl Drop for GuardaOcupacao<'_> {
    fn drop(&mut self) {
        *bloquear(self.0) = None;
    }
}

impl<C> ServicoSessao<C>
where
    C: IControleSessao + 'static,
{
    pub fn new(
        consulta: Arc<C>,
        caminho_troca: PathBuf,
        config: LeitorConfig,
        abridor: Arc<dyn AbridorUrl>,
        encerramento: CancellationToken,
        emissor: EmissorTroca,
    ) -> Self {
        Self {
            consulta,
            caminho_troca,
            config,
            abridor,
            relogio: Arc::new(RelogioSistema),
            encerramento,
            emissor,
            contador: AtomicU64::new(0),
            ocupada: Mutex::new(None),
        }
    }

    fn armazenamento(&self) -> ArmazenamentoEstadoTrocaArquivo {
        ArmazenamentoEstadoTrocaArquivo::new(self.caminho_troca.clone())
    }

    fn reservar(&self, tipo: Ocupacao) -> Result<GuardaOcupacao<'_>, ErroComando> {
        let mut ocupada = bloquear(&self.ocupada);
        if ocupada.is_some() {
            return Err(ErroComando::new(CodigoErro::OperacaoEmAndamento, MENSAGEM_OCUPADA));
        }
        *ocupada = Some(tipo);
        Ok(GuardaOcupacao(&self.ocupada))
    }

    /// Há uma troca rodando neste aplicativo agora.
    pub fn troca_em_andamento(&self) -> bool {
        *bloquear(&self.ocupada) == Some(Ocupacao::Troca)
    }

    fn ler_vms(&self, raiz: Option<&str>) -> (Option<LeituraEstadoVm>, Option<LeituraEstadoVm>) {
        match raiz.filter(|texto| !texto.trim().is_empty()) {
            None => (None, None),
            Some(raiz) => (
                Some(vm::ler(Path::new(raiz), ModalidadeVm::OpenCode, self.relogio.as_ref())),
                Some(vm::ler(Path::new(raiz), ModalidadeVm::Midia, self.relogio.as_ref())),
            ),
        }
    }

    /// Estado das duas VMs e da troca. Relê o disco a cada chamada (bloqueante: use
    /// `spawn_blocking` no comando).
    pub fn estado(&self) -> SessaoEstadoDto {
        let config = (self.config)();
        let raiz = config.raiz_drive.as_deref().filter(|texto| !texto.trim().is_empty());
        let (opencode, midia) = self.ler_vms(raiz);
        let salvo = self.armazenamento().carregar();
        let pendente = troca_pendente(salvo.as_ref());
        let executando = self.troca_em_andamento();
        let ocupada = bloquear(&self.ocupada).is_some();
        let troca = salvo.as_ref().map(|estado| montar_troca(estado, executando));
        let passos = troca.as_ref().map(|t| t.passos.clone()).unwrap_or_else(passos_pendentes);
        let disponivel = |m: ModalidadeDto| ValidadorUrlNotebook::validar(config.notebook(m).unwrap_or("")).valido;

        SessaoEstadoDto {
            versao_contrato: VERSAO_CONTRATO,
            raiz_configurada: raiz.is_some(),
            cartoes: vec![
                montar_cartao(
                    ModalidadeDto::OpenCode,
                    opencode.as_ref(),
                    midia.as_ref(),
                    raiz.is_some(),
                    pendente,
                    disponivel(ModalidadeDto::OpenCode),
                ),
                montar_cartao(
                    ModalidadeDto::Midia,
                    midia.as_ref(),
                    opencode.as_ref(),
                    raiz.is_some(),
                    pendente,
                    disponivel(ModalidadeDto::Midia),
                ),
            ],
            direcoes: vec![
                DirecaoTrocaDto {
                    origem: ModalidadeDto::OpenCode,
                    destino: ModalidadeDto::Midia,
                    rotulo: "OpenCode → Mídia AV1".to_owned(),
                },
                DirecaoTrocaDto {
                    origem: ModalidadeDto::Midia,
                    destino: ModalidadeDto::OpenCode,
                    rotulo: "Mídia AV1 → OpenCode".to_owned(),
                },
            ],
            resumo_troca: troca
                .as_ref()
                .map(|t| t.resumo.clone())
                .unwrap_or_else(|| "Nenhuma troca registrada.".to_owned()),
            passos,
            pode_iniciar_troca: !ocupada && !pendente,
            pode_retomar_troca: !ocupada && pendente,
            pode_cancelar_troca: troca.as_ref().is_some_and(|t| !ocupada && t.pode_cancelar),
            troca,
            operacao_em_andamento: ocupada,
            aviso: raiz
                .is_none()
                .then(|| AvisoDto::new(NivelItem::Atencao, TEXTO_SEM_RAIZ)),
        }
    }

    /// `colab sessions` (75 s). Lista vazia não prova que não há VM aberta pelo navegador.
    pub async fn conferir(&self) -> Result<ConferenciaSessoesDto, ErroComando> {
        let _guarda = self.reservar(Ocupacao::Conferir)?;
        let token = self.encerramento.child_token();
        let resultado = self.consulta.consultar(&token).await;
        if token.is_cancelled() {
            return Err(ErroComando::cancelado());
        }
        Ok(montar_conferencia(&resultado))
    }

    /// Abre o notebook da modalidade, depois de checar o estado da outra VM e a troca pendente.
    pub fn abrir_notebook(
        &self,
        modalidade: ModalidadeDto,
        confirmado: bool,
    ) -> Result<ResultadoAbrirNotebookDto, ErroComando> {
        let _guarda = self.reservar(Ocupacao::Abrir)?;
        let config = (self.config)();
        let url = crate::drive::url_do_notebook(config.notebook(modalidade))?;

        // Relê do disco no momento do clique, nunca confiando na última tela.
        let raiz = config.raiz_drive.as_deref().filter(|texto| !texto.trim().is_empty());
        let (opencode, midia) = self.ler_vms(raiz);
        let outra = match modalidade {
            ModalidadeDto::OpenCode => midia,
            ModalidadeDto::Midia => opencode,
        };
        let pendente = troca_pendente(self.armazenamento().carregar().as_ref());
        let nome = modalidade.nome();
        let resposta = |resultado, aviso: AvisoDto, confirmacao| ResultadoAbrirNotebookDto {
            versao_contrato: VERSAO_CONTRATO,
            resultado,
            aviso,
            confirmacao,
        };

        match avaliar_abertura(modalidade, outra.as_ref(), pendente) {
            DecisaoAbertura::Bloquear(texto) => {
                return Ok(resposta(ResultadoAbertura::Bloqueado, AvisoDto::new(NivelItem::Atencao, texto), None));
            }
            DecisaoAbertura::Confirmar(confirmacao) if !confirmado => {
                let aviso = AvisoDto::new(NivelItem::Atencao, confirmacao.mensagem.clone());
                return Ok(resposta(ResultadoAbertura::ConfirmacaoNecessaria, aviso, Some(confirmacao)));
            }
            DecisaoAbertura::Confirmar(_) | DecisaoAbertura::Liberar => {}
        }

        self.abridor
            .abrir(&url)
            .map_err(|_| ErroComando::falha(format!("Não consegui abrir o notebook de {nome} no navegador.")))?;
        Ok(resposta(
            ResultadoAbertura::Aberto,
            AvisoDto::new(NivelItem::Ok, format!("Notebook de {nome} aberto no navegador.")),
            None,
        ))
    }

    // --- Troca ------------------------------------------------------------------------------

    fn emitir(&self, evento: EventoTroca) {
        (self.emissor)(evento);
    }

    fn criar_maquina(
        &self,
        origem: ModalidadeDto,
        confirmacao_navegador: bool,
        id: &str,
    ) -> MaquinaTrocaVm<PassosTrocaAssistida<ControleCompartilhado<C>>, ArmazenamentoEstadoTrocaArquivo> {
        let raiz = (self.config)().raiz_drive.filter(|texto| !texto.trim().is_empty());
        let relogio = Arc::clone(&self.relogio);
        let modalidade = origem.para_core();
        let ler_estado = Box::new(move || match &raiz {
            None => LeituraEstadoVm {
                situacao: SituacaoEstadoVm::Ilegivel,
                estado: None,
                idade: None,
                mensagem: TEXTO_SEM_RAIZ.to_owned(),
            },
            Some(raiz) => vm::ler(Path::new(raiz), modalidade, relogio.as_ref()),
        });
        let passos = PassosTrocaAssistida::new(
            modalidade,
            ler_estado,
            ControleCompartilhado(Arc::clone(&self.consulta)),
            Box::new(|| None),
            // A pergunta não espera pela interface: a resposta já veio no comando.
            Some(Box::new(move |_cancelamento| Box::pin(async move { confirmacao_navegador }))),
        );
        let emissor = Arc::clone(&self.emissor);
        let id = id.to_owned();
        MaquinaTrocaVm::new(passos, self.armazenamento()).com_ao_progredir(move |estado| {
            emissor(EventoTroca::Progresso {
                versao_contrato: VERSAO_CONTRATO,
                id_operacao: id.clone(),
                troca: montar_troca(estado, true),
            });
        })
    }

    fn proximo_id(&self) -> String {
        format!("troca-{}", self.contador.fetch_add(1, Ordering::Relaxed) + 1)
    }

    /// Inicia a troca para `destino` em segundo plano. A origem é a outra modalidade.
    pub fn iniciar_troca(
        self: &Arc<Self>,
        destino: ModalidadeDto,
    ) -> Result<(OperacaoIniciadaDto, JoinHandle<()>), ErroComando> {
        if troca_pendente(self.armazenamento().carregar().as_ref()) {
            return Err(erro_de_sessao(&ErroSessao::TrocaPendente));
        }
        self.disparar_troca(TipoTroca::Iniciar, destino.outra(), Some(destino), false)
    }

    /// Retoma a troca pendente. `confirmacao_navegador` é a resposta da pessoa à pergunta
    /// "nenhuma VM ligada no navegador?"; sem ela, a troca para antes de liberar a outra VM.
    pub fn retomar_troca(
        self: &Arc<Self>,
        confirmacao_navegador: bool,
    ) -> Result<(OperacaoIniciadaDto, JoinHandle<()>), ErroComando> {
        let salvo = self.armazenamento().carregar();
        let Some(pendente) = salvo.filter(|estado| troca_pendente(Some(estado))) else {
            return Err(ErroComando::new(CodigoErro::TrocaInvalida, MENSAGEM_SEM_TROCA_PENDENTE));
        };
        self.disparar_troca(
            TipoTroca::Retomar,
            ModalidadeDto::do_core(pendente.origem),
            None,
            confirmacao_navegador,
        )
    }

    fn disparar_troca(
        self: &Arc<Self>,
        tipo: TipoTroca,
        origem: ModalidadeDto,
        destino: Option<ModalidadeDto>,
        confirmacao: bool,
    ) -> Result<(OperacaoIniciadaDto, JoinHandle<()>), ErroComando> {
        {
            let mut ocupada = bloquear(&self.ocupada);
            if ocupada.is_some() {
                return Err(ErroComando::new(CodigoErro::OperacaoEmAndamento, MENSAGEM_OCUPADA));
            }
            *ocupada = Some(Ocupacao::Troca);
        }
        let id = self.proximo_id();
        self.emitir(EventoTroca::Iniciada {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.clone(),
            operacao: tipo,
        });
        let dto = OperacaoIniciadaDto {
            versao_contrato: VERSAO_CONTRATO,
            id_operacao: id.clone(),
        };
        let este = Arc::clone(self);
        let token = self.encerramento.child_token();
        let tarefa = tokio::spawn(async move {
            let maquina = este.criar_maquina(origem, confirmacao, &id);
            let resultado = match (tipo, destino) {
                (TipoTroca::Iniciar, Some(destino)) => {
                    maquina.iniciar(origem.para_core(), destino.para_core(), &token).await
                }
                _ => maquina.retomar(&token).await,
            };
            let (resultado, troca, aviso) = match resultado {
                Ok(estado) => {
                    let (resultado, aviso) = aviso_do_fim(&estado);
                    (resultado, Some(montar_troca(&estado, false)), aviso)
                }
                Err(erro) => {
                    let comando = erro_de_sessao(&erro);
                    let nivel = if comando.codigo == CodigoErro::Falha { NivelItem::Erro } else { NivelItem::Atencao };
                    (ResultadoTroca::Falha, None, AvisoDto::new(nivel, comando.mensagem))
                }
            };
            // Libera antes do aviso: ao receber o término, `sessao_estado` já mostra tudo livre.
            *bloquear(&este.ocupada) = None;
            este.emitir(EventoTroca::Terminou {
                versao_contrato: VERSAO_CONTRATO,
                id_operacao: id,
                resultado,
                troca,
                aviso,
            });
        });
        Ok((dto, tarefa))
    }

    /// Cancela a troca pendente enquanto o encerramento da sessão ainda não começou.
    pub fn cancelar_troca(&self) -> Result<CancelamentoTrocaDto, ErroComando> {
        let _guarda = self.reservar(Ocupacao::Abrir)?;
        let salvo = self.armazenamento().carregar();
        let Some(pendente) = salvo.filter(|estado| troca_pendente(Some(estado))) else {
            return Err(erro_de_sessao(&ErroSessao::SemTrocaEmAndamento));
        };
        let origem = ModalidadeDto::do_core(pendente.origem);
        let maquina = self.criar_maquina(origem, false, "cancelar");
        let cancelada = maquina.cancelar_antes_do_encerramento().map_err(|erro| erro_de_sessao(&erro))?;
        let (_, aviso) = aviso_do_fim(&cancelada);
        Ok(CancelamentoTrocaDto {
            versao_contrato: VERSAO_CONTRATO,
            troca: montar_troca(&cancelada, false),
            aviso,
        })
    }
}

#[cfg(test)]
mod testes {
    use std::time::Duration;

    use central_core::sessao::EstadoTrocaVmPersistido;
    use chrono::{Duration as DuracaoChrono, Utc};

    use super::*;
    use crate::vm_controle::testes::{com_sessao, desconhecida, lista_vazia, ConsultaFalsa};

    const NOTEBOOK_A: &str = "https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStUv";
    const NOTEBOOK_B: &str = "https://colab.research.google.com/drive/9ZyXwVuTsRqPoNmLkJiHgFe";

    #[derive(Default)]
    struct AbridorFalso {
        abertos: Mutex<Vec<String>>,
        falhar: Mutex<bool>,
    }

    impl AbridorUrl for AbridorFalso {
        fn abrir(&self, url: &str) -> io::Result<()> {
            if *self.falhar.lock().unwrap() {
                return Err(io::Error::other("falhou"));
            }
            self.abertos.lock().unwrap().push(url.to_owned());
            Ok(())
        }
    }

    struct Cenario {
        servico: Arc<ServicoSessao<ConsultaFalsa>>,
        consulta: Arc<ConsultaFalsa>,
        abridor: Arc<AbridorFalso>,
        eventos: Arc<Mutex<Vec<EventoTroca>>>,
        pasta: tempfile::TempDir,
        config: Arc<Mutex<ConfigSessao>>,
    }

    fn cenario() -> Cenario {
        let pasta = tempfile::tempdir().unwrap();
        let raiz = pasta.path().join("drive");
        std::fs::create_dir_all(&raiz).unwrap();
        let config = Arc::new(Mutex::new(ConfigSessao {
            raiz_drive: Some(raiz.to_string_lossy().into_owned()),
            notebook_opencode: Some(NOTEBOOK_A.to_owned()),
            notebook_midia: Some(NOTEBOOK_B.to_owned()),
        }));
        let leitor = Arc::clone(&config);
        let consulta = Arc::new(ConsultaFalsa::default());
        let abridor = Arc::new(AbridorFalso::default());
        let eventos: Arc<Mutex<Vec<EventoTroca>>> = Arc::default();
        let coletor = Arc::clone(&eventos);
        let servico = ServicoSessao::new(
            Arc::clone(&consulta),
            pasta.path().join("troca.json"),
            Arc::new(move || leitor.lock().unwrap().clone()),
            abridor.clone(),
            CancellationToken::new(),
            Arc::new(move |e| coletor.lock().unwrap().push(e)),
        );
        Cenario {
            servico: Arc::new(servico),
            consulta,
            abridor,
            eventos,
            pasta,
            config,
        }
    }

    impl Cenario {
        fn raiz(&self) -> PathBuf {
            self.pasta.path().join("drive")
        }

        /// Grava o `vm.json` de uma modalidade com a idade pedida.
        fn gravar_vm(&self, modalidade: ModalidadeVm, modo: &str, fase: &str, idade: DuracaoChrono) {
            let caminho = vm::caminho_vm(&self.raiz(), modalidade);
            std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            let atualizado = (Utc::now() - idade).to_rfc3339();
            let json = format!(
                r#"{{"modo":"{modo}","geracao_id":"g1","atualizacao_utc":"{atualizado}","fase":"{fase}","servicos":{{"telegram":false}}}}"#
            );
            std::fs::write(caminho, json).unwrap();
        }

        fn gravar_troca(&self, estado: EstadoPassoTroca, concluidos: Vec<EstadoPassoTroca>, proximo: Option<EstadoPassoTroca>) {
            let salvo = EstadoTrocaVmPersistido {
                id_troca: "abc".to_owned(),
                origem: ModalidadeVm::OpenCode,
                destino: ModalidadeVm::Midia,
                estado_atual: estado,
                proximo_passo: proximo,
                passos_concluidos: concluidos,
                motivo: None,
                proxima_acao: None,
                atualizado_em: Utc::now().fixed_offset(),
                nova_reserva_liberada: false,
            };
            self.servico.armazenamento().salvar(&salvo).unwrap();
        }

        fn troca_salva(&self) -> Option<EstadoTrocaVmPersistido> {
            self.servico.armazenamento().carregar()
        }
    }

    async fn esperar(tarefa: JoinHandle<()>) {
        tokio::time::timeout(Duration::from_secs(20), tarefa)
            .await
            .expect("a troca demorou demais")
            .unwrap();
    }

    fn terminou(c: &Cenario) -> EventoTroca {
        c.eventos
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|e| matches!(e, EventoTroca::Terminou { .. }))
            .cloned()
            .expect("sem evento de término")
    }

    // --- Abrir notebook ---------------------------------------------------------------------

    #[test]
    fn abrir_notebook_livre_usa_a_url_validada_dos_ajustes() {
        let c = cenario();
        c.gravar_vm(ModalidadeVm::Midia, "midia", "encerrado", DuracaoChrono::minutes(1));

        let resposta = c.servico.abrir_notebook(ModalidadeDto::OpenCode, false).unwrap();

        assert_eq!(resposta.resultado, ResultadoAbertura::Aberto);
        assert_eq!(resposta.aviso.texto, "Notebook de OpenCode aberto no navegador.");
        assert_eq!(*c.abridor.abertos.lock().unwrap(), vec![NOTEBOOK_A.to_owned()]);
    }

    #[test]
    fn outra_vm_recente_bloqueia_mesmo_com_confirmacao() {
        let c = cenario();
        c.gravar_vm(ModalidadeVm::Midia, "midia", "convertendo", DuracaoChrono::seconds(30));

        let resposta = c.servico.abrir_notebook(ModalidadeDto::OpenCode, true).unwrap();

        assert_eq!(resposta.resultado, ResultadoAbertura::Bloqueado);
        assert_eq!(
            resposta.aviso.texto,
            "Abertura de OpenCode bloqueada: Mídia AV1 deu sinal recentemente. Use \"Trocar de VM\" para encerrar com segurança."
        );
        assert!(c.abridor.abertos.lock().unwrap().is_empty());
    }

    #[test]
    fn troca_pendente_bloqueia_a_abertura() {
        let c = cenario();
        c.gravar_troca(EstadoPassoTroca::Interrompida, vec![], Some(EstadoPassoTroca::EncerrandoSessao));

        let resposta = c.servico.abrir_notebook(ModalidadeDto::Midia, true).unwrap();

        assert_eq!(resposta.resultado, ResultadoAbertura::Bloqueado);
        assert!(resposta.aviso.texto.starts_with("Abertura de Mídia AV1 bloqueada: há uma troca de VM pendente"));
        assert!(c.abridor.abertos.lock().unwrap().is_empty());
    }

    #[test]
    fn troca_concluida_ou_cancelada_nao_bloqueia() {
        let c = cenario();
        for estado in [EstadoPassoTroca::Concluida, EstadoPassoTroca::Cancelada] {
            c.gravar_troca(estado, vec![], None);

            let resposta = c.servico.abrir_notebook(ModalidadeDto::OpenCode, false).unwrap();

            assert_eq!(resposta.resultado, ResultadoAbertura::Aberto, "{estado:?}");
        }
    }

    #[test]
    fn outra_vm_sem_sinal_exige_confirmacao_e_abre_so_com_ela() {
        let c = cenario();
        c.gravar_vm(ModalidadeVm::Midia, "midia", "convertendo", DuracaoChrono::minutes(20));

        let sem = c.servico.abrir_notebook(ModalidadeDto::OpenCode, false).unwrap();
        assert_eq!(sem.resultado, ResultadoAbertura::ConfirmacaoNecessaria);
        let dialogo = sem.confirmacao.expect("diálogo");
        assert_eq!(dialogo.titulo, "Conferir antes de abrir OpenCode");
        assert_eq!(dialogo.rotulo_confirmar, "Já conferi, abrir");
        assert!(dialogo.mensagem.contains("o último sinal de Mídia AV1 é antigo"));
        assert_eq!(
            dialogo.aviso_se_cancelar,
            "Abertura de OpenCode cancelada. Confira em Gerenciar sessões, no Colab."
        );
        assert!(c.abridor.abertos.lock().unwrap().is_empty());

        let com = c.servico.abrir_notebook(ModalidadeDto::OpenCode, true).unwrap();
        assert_eq!(com.resultado, ResultadoAbertura::Aberto);
        assert_eq!(c.abridor.abertos.lock().unwrap().len(), 1);
    }

    #[test]
    fn outra_vm_ilegivel_exige_confirmacao() {
        let c = cenario();
        let caminho = vm::caminho_vm(&c.raiz(), ModalidadeVm::OpenCode);
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(caminho, "{ não é json").unwrap();

        let resposta = c.servico.abrir_notebook(ModalidadeDto::Midia, false).unwrap();

        assert_eq!(resposta.resultado, ResultadoAbertura::ConfirmacaoNecessaria);
        assert!(resposta.confirmacao.unwrap().mensagem.contains("o estado de OpenCode no Drive está ilegível"));
    }

    #[test]
    fn sem_raiz_do_drive_exige_abrir_mesmo_assim() {
        let c = cenario();
        c.config.lock().unwrap().raiz_drive = None;

        let sem = c.servico.abrir_notebook(ModalidadeDto::OpenCode, false).unwrap();
        let com = c.servico.abrir_notebook(ModalidadeDto::OpenCode, true).unwrap();

        assert_eq!(sem.resultado, ResultadoAbertura::ConfirmacaoNecessaria);
        let dialogo = sem.confirmacao.unwrap();
        assert_eq!(dialogo.titulo, "Abrir notebook de OpenCode");
        assert_eq!(dialogo.rotulo_confirmar, "Abrir mesmo assim");
        assert_eq!(dialogo.aviso_se_cancelar, "Abertura de OpenCode cancelada.");
        assert_eq!(com.resultado, ResultadoAbertura::Aberto);
    }

    #[test]
    fn url_invalida_nunca_chega_ao_abridor() {
        let c = cenario();
        c.config.lock().unwrap().notebook_opencode = Some("https://exemplo.com/malicioso".to_owned());

        let erro = c.servico.abrir_notebook(ModalidadeDto::OpenCode, true).unwrap_err();

        assert_eq!(erro.codigo, CodigoErro::UrlInvalida);
        assert!(c.abridor.abertos.lock().unwrap().is_empty());
    }

    #[test]
    fn falha_ao_abrir_vira_erro_com_a_mensagem_do_wpf() {
        let c = cenario();
        *c.abridor.falhar.lock().unwrap() = true;

        let erro = c.servico.abrir_notebook(ModalidadeDto::Midia, false).unwrap_err();

        assert_eq!(erro.codigo, CodigoErro::Falha);
        assert_eq!(erro.mensagem, "Não consegui abrir o notebook de Mídia AV1 no navegador.");
    }

    #[test]
    fn modalidade_so_aceita_os_dois_valores() {
        assert_eq!(serde_json::from_str::<ModalidadeDto>("\"openCode\"").unwrap(), ModalidadeDto::OpenCode);
        assert_eq!(serde_json::from_str::<ModalidadeDto>("\"midia\"").unwrap(), ModalidadeDto::Midia);
        for invalido in ["\"OpenCode\"", "\"outra\"", "\"\"", "0", "null"] {
            assert!(serde_json::from_str::<ModalidadeDto>(invalido).is_err(), "{invalido}");
        }
    }

    // --- Estado -----------------------------------------------------------------------------

    #[test]
    fn estado_traduz_cartoes_e_bloqueios_como_o_wpf() {
        let c = cenario();
        c.gravar_vm(ModalidadeVm::OpenCode, "opencode", "pronto", DuracaoChrono::seconds(90));

        let estado = c.servico.estado();

        assert!(estado.raiz_configurada);
        assert_eq!(estado.cartoes[0].situacao_texto, "Sinal recente (há 1 min)");
        assert_eq!(estado.cartoes[0].nivel, NivelItem::Ok);
        assert_eq!(estado.cartoes[1].situacao_texto, "Nenhuma sessão registrada");
        assert!(estado.cartoes[1].bloqueado);
        assert_eq!(
            estado.cartoes[1].motivo_bloqueio.as_deref(),
            Some("Bloqueado: OpenCode deu sinal recentemente. Use \"Trocar de VM\" primeiro.")
        );
        assert!(!estado.cartoes[0].bloqueado);
        assert_eq!(estado.resumo_troca, "Nenhuma troca registrada.");
        assert_eq!(estado.passos.len(), 6);
        assert!(estado.passos.iter().all(|p| p.situacao == SituacaoPassoDto::Pendente));
        assert!(estado.pode_iniciar_troca);
        assert!(!estado.pode_retomar_troca);
        assert_eq!(estado.direcoes[0].rotulo, "OpenCode → Mídia AV1");
        assert!(estado.cartoes[0].notebook_disponivel);
    }

    #[test]
    fn estado_sem_raiz_mostra_aviso_e_pasta_nao_configurada() {
        let c = cenario();
        c.config.lock().unwrap().raiz_drive = Some("   ".to_owned());

        let estado = c.servico.estado();

        assert!(!estado.raiz_configurada);
        assert_eq!(estado.cartoes[0].situacao_texto, "Pasta do Google Drive não configurada.");
        assert_eq!(estado.aviso.unwrap().nivel, NivelItem::Atencao);
        assert!(estado.cartoes[0].exige_confirmacao);
    }

    #[test]
    fn troca_pendente_aparece_como_interrompida_quando_a_central_fechou_no_meio() {
        let c = cenario();
        c.gravar_troca(
            EstadoPassoTroca::SincronizandoEConfirmando,
            vec![EstadoPassoTroca::AguardandoFimLoteOuCheckpoint],
            Some(EstadoPassoTroca::SincronizandoEConfirmando),
        );

        let estado = c.servico.estado();

        let troca = estado.troca.unwrap();
        assert_eq!(troca.resumo, "Troca interrompida (OpenCode → Mídia AV1)");
        assert_eq!(troca.motivo.as_deref(), Some("A Central foi fechada durante a troca."));
        assert!(troca.proxima_acao.unwrap().starts_with("Retome a troca."));
        assert_eq!(troca.passos[0].situacao, SituacaoPassoDto::Concluido);
        assert_eq!(troca.passos[1].situacao, SituacaoPassoDto::Interrompido);
        assert_eq!(troca.passos[2].situacao, SituacaoPassoDto::Pendente);
        assert!(estado.pode_retomar_troca);
        assert!(estado.pode_cancelar_troca);
        assert!(!estado.pode_iniciar_troca);
        assert!(estado.cartoes.iter().all(|cartao| cartao.bloqueado));
    }

    #[test]
    fn cancelar_some_depois_que_o_encerramento_comecou() {
        let c = cenario();
        c.gravar_troca(
            EstadoPassoTroca::Interrompida,
            vec![
                EstadoPassoTroca::AguardandoFimLoteOuCheckpoint,
                EstadoPassoTroca::SincronizandoEConfirmando,
                EstadoPassoTroca::ParandoPonteTelegram,
                EstadoPassoTroca::EncerrandoSessao,
            ],
            Some(EstadoPassoTroca::ConfirmandoAusencia),
        );

        let estado = c.servico.estado();

        assert!(!estado.pode_cancelar_troca);
        assert!(estado.pode_retomar_troca);
    }

    #[test]
    fn dto_de_estado_serializa_em_camel_case() {
        let c = cenario();

        let json = serde_json::to_value(c.servico.estado()).unwrap();

        assert_eq!(json["versaoContrato"], 1);
        assert_eq!(json["cartoes"][0]["modalidade"], "openCode");
        assert_eq!(json["cartoes"][1]["modalidade"], "midia");
        assert_eq!(json["cartoes"][0]["exigeConfirmacao"], false);
        assert_eq!(json["direcoes"][1]["origem"], "midia");
        assert_eq!(json["passos"][0]["passo"], "aguardandoFimLoteOuCheckpoint");
        assert!(json["troca"].is_null());
        assert_eq!(json["podeIniciarTroca"], true);
    }

    // --- Conferir sessões -------------------------------------------------------------------

    #[tokio::test]
    async fn conferir_traduz_lista_vazia_sem_tratar_como_prova() {
        let c = cenario();
        c.consulta.respostas.lock().unwrap().push_back(lista_vazia());

        let resposta = c.servico.conferir().await.unwrap();

        assert_eq!(resposta.estado, EstadoConsultaSessoes::ListaVazia);
        assert_eq!(resposta.titulo, "O Colab não listou nenhuma sessão");
        assert!(resposta.detalhe.contains("Gerenciar sessões"));
        assert_eq!(resposta.nivel, NivelItem::Desconhecido);
    }

    #[tokio::test]
    async fn conferir_com_sessoes_e_com_resposta_desconhecida() {
        let c = cenario();
        c.consulta.respostas.lock().unwrap().push_back(com_sessao());
        c.consulta.respostas.lock().unwrap().push_back(desconhecida());

        let ok = c.servico.conferir().await.unwrap();
        let ruim = c.servico.conferir().await.unwrap();

        assert_eq!(ok.titulo, "1 sessão ativa encontrada");
        assert_eq!(ok.nivel, NivelItem::Atencao);
        assert_eq!(ok.sessoes.len(), 1);
        assert_eq!(ruim.titulo, "Desconhecido");
        assert_eq!(ruim.detalhe, "Sem resposta.");
        assert!(ruim.sessoes.is_empty());
    }

    #[tokio::test]
    async fn conferir_recusa_operacao_dupla() {
        let c = cenario();
        *c.consulta.espera.lock().unwrap() = Some(Duration::from_millis(300));
        let servico = Arc::clone(&c.servico);
        let primeira = tokio::spawn(async move { servico.conferir().await });
        for _ in 0..200 {
            if c.consulta.chamadas.load(Ordering::Relaxed) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }

        let segunda = c.servico.conferir().await.unwrap_err();
        let abrir = c.servico.abrir_notebook(ModalidadeDto::OpenCode, true).unwrap_err();

        assert_eq!(segunda.codigo, CodigoErro::OperacaoEmAndamento);
        assert_eq!(abrir.codigo, CodigoErro::OperacaoEmAndamento);
        assert!(primeira.await.unwrap().is_ok());
    }

    // --- Troca ------------------------------------------------------------------------------

    #[tokio::test]
    async fn troca_completa_quando_o_notebook_encerrou_e_o_colab_nao_lista_nada() {
        let c = cenario();
        c.gravar_vm(ModalidadeVm::OpenCode, "opencode", "encerrado", DuracaoChrono::seconds(20));

        let (dto, tarefa) = c.servico.iniciar_troca(ModalidadeDto::Midia).unwrap();
        esperar(tarefa).await;

        assert!(dto.id_operacao.starts_with("troca-"));
        match terminou(&c) {
            EventoTroca::Terminou { resultado, troca, aviso, .. } => {
                assert_eq!(resultado, ResultadoTroca::Concluida);
                assert_eq!(aviso.nivel, NivelItem::Ok);
                assert_eq!(aviso.texto, "Troca concluída. A outra VM já pode ser aberta.");
                assert!(troca.unwrap().nova_reserva_liberada);
            }
            outro => panic!("{outro:?}"),
        }
        let progressos = c
            .eventos
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, EventoTroca::Progresso { .. }))
            .count();
        assert!(progressos >= 7, "um evento por gravação, vieram {progressos}");
        assert_eq!(c.troca_salva().unwrap().estado_atual, EstadoPassoTroca::Concluida);
        assert!(!c.servico.troca_em_andamento());
    }

    #[tokio::test]
    async fn troca_interrompida_sem_confirmacao_e_retomada_com_a_resposta_da_pessoa() {
        let c = cenario();
        // Origem encerrada, mas a consulta do Colab é desconhecida: só a pessoa pode confirmar.
        c.gravar_vm(ModalidadeVm::OpenCode, "opencode", "encerrado", DuracaoChrono::seconds(20));
        for _ in 0..3 {
            c.consulta.respostas.lock().unwrap().push_back(desconhecida());
        }

        let (_, primeira) = c.servico.iniciar_troca(ModalidadeDto::Midia).unwrap();
        esperar(primeira).await;

        match terminou(&c) {
            EventoTroca::Terminou { resultado, troca, aviso, .. } => {
                assert_eq!(resultado, ResultadoTroca::Interrompida);
                assert_eq!(aviso.nivel, NivelItem::Atencao);
                let troca = troca.unwrap();
                assert_eq!(troca.passos[4].situacao, SituacaoPassoDto::Interrompido);
                assert_eq!(
                    troca.proxima_acao.as_deref(),
                    Some("Confira em Gerenciar sessões, no Colab, e retome a troca.")
                );
                assert!(troca.pode_retomar);
            }
            outro => panic!("{outro:?}"),
        }
        assert!(!c.servico.troca_em_andamento(), "a interface não ficou presa esperando");

        // Retoma negando a confirmação: continua interrompida.
        for _ in 0..3 {
            c.consulta.respostas.lock().unwrap().push_back(desconhecida());
        }
        let (_, negada) = c.servico.retomar_troca(false).unwrap();
        esperar(negada).await;
        match terminou(&c) {
            EventoTroca::Terminou { resultado, .. } => assert_eq!(resultado, ResultadoTroca::Interrompida),
            outro => panic!("{outro:?}"),
        }

        // Retoma com a confirmação explícita: conclui.
        for _ in 0..3 {
            c.consulta.respostas.lock().unwrap().push_back(desconhecida());
        }
        let (_, confirmada) = c.servico.retomar_troca(true).unwrap();
        esperar(confirmada).await;
        match terminou(&c) {
            EventoTroca::Terminou { resultado, aviso, .. } => {
                assert_eq!(resultado, ResultadoTroca::Concluida);
                assert_eq!(aviso.nivel, NivelItem::Ok);
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[tokio::test]
    async fn troca_para_quando_o_colab_ainda_lista_uma_sessao() {
        let c = cenario();
        c.gravar_vm(ModalidadeVm::OpenCode, "opencode", "encerrado", DuracaoChrono::seconds(20));
        // A primeira consulta (passo de encerramento) é só informativa; a segunda confere a ausência.
        c.consulta.respostas.lock().unwrap().push_back(com_sessao());
        c.consulta.respostas.lock().unwrap().push_back(com_sessao());

        let (_, tarefa) = c.servico.iniciar_troca(ModalidadeDto::Midia).unwrap();
        esperar(tarefa).await;

        match terminou(&c) {
            EventoTroca::Terminou { resultado, troca, .. } => {
                assert_eq!(resultado, ResultadoTroca::Interrompida);
                assert_eq!(troca.unwrap().motivo.as_deref(), Some("O Colab ainda lista uma sessão ativa."));
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[tokio::test]
    async fn iniciar_troca_recusa_pendente_e_operacao_dupla() {
        let c = cenario();
        c.gravar_troca(EstadoPassoTroca::Interrompida, vec![], Some(EstadoPassoTroca::EncerrandoSessao));

        let erro = c.servico.iniciar_troca(ModalidadeDto::Midia).err().unwrap();

        assert_eq!(erro.codigo, CodigoErro::TrocaInvalida);
        assert_eq!(
            erro.mensagem,
            "Já existe uma troca pendente. Retome ou cancele antes de iniciar outra."
        );

        let limpa = cenario();
        limpa.gravar_vm(ModalidadeVm::OpenCode, "opencode", "encerrado", DuracaoChrono::seconds(20));
        *limpa.consulta.espera.lock().unwrap() = Some(Duration::from_millis(300));
        let (_, tarefa) = limpa.servico.iniciar_troca(ModalidadeDto::Midia).unwrap();
        let outra = limpa.servico.iniciar_troca(ModalidadeDto::OpenCode).err().unwrap();
        let retomar = limpa.servico.retomar_troca(false).err().unwrap();
        let cancelar = limpa.servico.cancelar_troca().err().unwrap();
        assert_eq!(outra.codigo, CodigoErro::OperacaoEmAndamento);
        assert_eq!(retomar.codigo, CodigoErro::TrocaInvalida);
        assert_eq!(cancelar.codigo, CodigoErro::OperacaoEmAndamento);
        esperar(tarefa).await;
    }

    #[tokio::test]
    async fn retomar_sem_troca_pendente_e_recusado() {
        let c = cenario();

        let erro = c.servico.retomar_troca(true).err().unwrap();

        assert_eq!(erro.codigo, CodigoErro::TrocaInvalida);
        assert_eq!(erro.mensagem, "Não há troca de VM pendente para retomar.");
    }

    #[test]
    fn cancelar_antes_do_encerramento_grava_cancelada() {
        let c = cenario();
        c.gravar_troca(
            EstadoPassoTroca::Interrompida,
            vec![EstadoPassoTroca::AguardandoFimLoteOuCheckpoint],
            Some(EstadoPassoTroca::SincronizandoEConfirmando),
        );

        let resposta = c.servico.cancelar_troca().unwrap();

        assert_eq!(resposta.troca.estado, "cancelada");
        assert_eq!(resposta.aviso.nivel, NivelItem::Atencao);
        assert_eq!(resposta.aviso.texto, "Troca cancelada antes do encerramento; sessão atual mantida.");
        assert_eq!(c.troca_salva().unwrap().estado_atual, EstadoPassoTroca::Cancelada);
        assert!(!c.servico.estado().pode_cancelar_troca);
    }

    #[test]
    fn cancelar_depois_do_encerramento_e_recusado() {
        let c = cenario();
        c.gravar_troca(
            EstadoPassoTroca::Interrompida,
            vec![EstadoPassoTroca::EncerrandoSessao],
            Some(EstadoPassoTroca::ConfirmandoAusencia),
        );

        let erro = c.servico.cancelar_troca().unwrap_err();

        assert_eq!(erro.codigo, CodigoErro::TrocaInvalida);
        assert_eq!(
            erro.mensagem,
            "Não é possível cancelar com segurança porque o encerramento da sessão já foi iniciado."
        );
        assert_eq!(c.troca_salva().unwrap().estado_atual, EstadoPassoTroca::Interrompida);
    }

    #[test]
    fn cancelar_sem_troca_e_recusado() {
        let c = cenario();

        let erro = c.servico.cancelar_troca().unwrap_err();

        assert_eq!(erro.codigo, CodigoErro::TrocaInvalida);
        assert_eq!(erro.mensagem, "Não há troca de VM em andamento para cancelar.");
    }

    #[test]
    fn eventos_de_troca_serializam_com_tipo_e_camel_case() {
        let troca = montar_troca(
            &EstadoTrocaVmPersistido {
                id_troca: "x".to_owned(),
                origem: ModalidadeVm::Midia,
                destino: ModalidadeVm::OpenCode,
                estado_atual: EstadoPassoTroca::ParandoPonteTelegram,
                proximo_passo: Some(EstadoPassoTroca::ParandoPonteTelegram),
                passos_concluidos: vec![],
                motivo: None,
                proxima_acao: None,
                atualizado_em: Utc::now().fixed_offset(),
                nova_reserva_liberada: false,
            },
            true,
        );
        let evento = EventoTroca::Progresso {
            versao_contrato: 1,
            id_operacao: "troca-1".to_owned(),
            troca,
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(json["tipo"], "progresso");
        assert_eq!(json["idOperacao"], "troca-1");
        assert_eq!(json["troca"]["origem"], "midia");
        assert_eq!(json["troca"]["estado"], "parandoPonteTelegram");
        assert_eq!(json["troca"]["emAndamento"], true);
        assert_eq!(json["troca"]["passos"][2]["situacao"], "emAndamento");
        let fim = serde_json::to_value(EventoTroca::Terminou {
            versao_contrato: 1,
            id_operacao: "troca-1".to_owned(),
            resultado: ResultadoTroca::Falha,
            troca: None,
            aviso: AvisoDto::new(NivelItem::Erro, TEXTO_FALHA_GRAVACAO),
        })
        .unwrap();
        assert_eq!(fim["tipo"], "terminou");
        assert_eq!(fim["resultado"], "falha");
        assert!(fim["troca"].is_null());
    }
}
