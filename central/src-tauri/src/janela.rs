//! Fechamento da janela (`PrincipalViewModel.TentarFecharAsync` e `MainWindow.OnClosing`).
//!
//! Se houver operação de VM ou troca em curso, ou sessão ativa conhecida, o `CloseRequested` é
//! impedido e a interface recebe `janela://fechamento` para mostrar as três opções do WPF:
//! Voltar, Manter ligada e Encerrar e verificar. A resposta volta por `janela_decidir_fechamento`.
//!
//! Fechar a janela nunca é o mesmo que parar a VM: só "Encerrar e verificar" pede a parada, e a
//! janela só fecha se a parada for confirmada. Sem confirmação, a interface mostra
//! "Encerramento não confirmado" e a janela fica aberta.

use std::future::Future;

use serde::{Deserialize, Serialize};

use crate::comum::{AvisoDto, NivelItem};
use crate::consumo::VERSAO_CONTRATO;
use crate::vm_controle::SituacaoOperacoesVm;

/// Evento emitido quando o fechamento precisa de uma decisão da pessoa.
pub const EVENTO_FECHAMENTO: &str = "janela://fechamento";

const TITULO_NAO_CONFIRMADO: &str = "Encerramento não confirmado";
const TEXTO_NAO_CONFIRMADO: &str =
    "O encerramento da VM não pôde ser confirmado. A janela permanecerá aberta para que você acompanhe o estado.";
const TEXTO_TROCA_EM_ANDAMENTO: &str =
    "Há uma troca de VM em andamento. Aguarde terminar antes de encerrar a VM; a janela permanecerá aberta.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MotivoFechamento {
    InicioEmAndamento,
    OperacaoVmEmAndamento,
    TrocaEmAndamento,
    SessaoAtiva,
}

impl MotivoFechamento {
    /// Pergunta do diálogo. As duas primeiras frases são as do WPF.
    pub fn mensagem(self) -> &'static str {
        match self {
            Self::InicioEmAndamento => "Há uma inicialização de VM em andamento. O que deseja fazer?",
            Self::SessaoAtiva => "Há uma sessão ativa confirmada no Colab consumindo unidades. O que deseja fazer?",
            Self::OperacaoVmEmAndamento => "Há uma operação de VM em andamento. O que deseja fazer?",
            Self::TrocaEmAndamento => "Há uma troca de VM em andamento. O que deseja fazer?",
        }
    }
}

/// Quando a janela precisa de confirmação para fechar, e por quê.
pub fn motivo_do_fechamento(vm: SituacaoOperacoesVm, troca_em_andamento: bool) -> Option<MotivoFechamento> {
    if vm.iniciando {
        Some(MotivoFechamento::InicioEmAndamento)
    } else if vm.operacao_em_curso {
        Some(MotivoFechamento::OperacaoVmEmAndamento)
    } else if troca_em_andamento {
        Some(MotivoFechamento::TrocaEmAndamento)
    } else if vm.sessao_ativa {
        Some(MotivoFechamento::SessaoAtiva)
    } else {
        None
    }
}

/// Payload de `janela://fechamento`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PedidoFechamentoDto {
    pub versao_contrato: u8,
    pub motivo: MotivoFechamento,
    pub mensagem: String,
}

pub fn pedido_de_fechamento(motivo: MotivoFechamento) -> PedidoFechamentoDto {
    PedidoFechamentoDto {
        versao_contrato: VERSAO_CONTRATO,
        motivo,
        mensagem: motivo.mensagem().to_owned(),
    }
}

/// Resposta da pessoa ao diálogo de fechamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DecisaoFechamento {
    Voltar,
    ManterLigada,
    EncerrarEVerificar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoFechamentoDto {
    pub versao_contrato: u8,
    /// A janela vai fechar agora.
    pub fechando: bool,
    /// Título do aviso "Encerramento não confirmado", quando for o caso.
    pub titulo: Option<String>,
    pub aviso: Option<AvisoDto>,
    /// Página que a interface deve mostrar (`compatibilidade`) para acompanhar o estado.
    pub ir_para_pagina: Option<String>,
}

impl ResultadoFechamentoDto {
    fn novo(fechando: bool) -> Self {
        Self {
            versao_contrato: VERSAO_CONTRATO,
            fechando,
            titulo: None,
            aviso: None,
            ir_para_pagina: None,
        }
    }

    fn nao_confirmado(texto: &str) -> Self {
        Self {
            titulo: Some(TITULO_NAO_CONFIRMADO.to_owned()),
            aviso: Some(AvisoDto::new(NivelItem::Erro, texto)),
            ir_para_pagina: Some("compatibilidade".to_owned()),
            ..Self::novo(false)
        }
    }
}

/// Aplica a decisão. `encerrar_vm` para a VM e diz se a parada foi confirmada; só roda em
/// `EncerrarEVerificar` e nunca com uma troca em andamento.
pub async fn decidir_fechamento<F, Fut>(
    decisao: DecisaoFechamento,
    troca_em_andamento: bool,
    encerrar_vm: F,
) -> ResultadoFechamentoDto
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = bool>,
{
    match decisao {
        DecisaoFechamento::Voltar => ResultadoFechamentoDto::novo(false),
        DecisaoFechamento::ManterLigada => ResultadoFechamentoDto::novo(true),
        DecisaoFechamento::EncerrarEVerificar => {
            if troca_em_andamento {
                return ResultadoFechamentoDto::nao_confirmado(TEXTO_TROCA_EM_ANDAMENTO);
            }
            if encerrar_vm().await {
                ResultadoFechamentoDto::novo(true)
            } else {
                ResultadoFechamentoDto::nao_confirmado(TEXTO_NAO_CONFIRMADO)
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn vm(operacao: bool, iniciando: bool, sessao: bool) -> SituacaoOperacoesVm {
        SituacaoOperacoesVm {
            operacao_em_curso: operacao,
            iniciando,
            sessao_ativa: sessao,
        }
    }

    #[test]
    fn sem_nada_em_curso_a_janela_fecha_sem_perguntar() {
        assert_eq!(motivo_do_fechamento(vm(false, false, false), false), None);
    }

    #[test]
    fn cada_situacao_tem_seu_motivo_e_o_inicio_vence() {
        assert_eq!(
            motivo_do_fechamento(vm(true, true, true), true),
            Some(MotivoFechamento::InicioEmAndamento)
        );
        assert_eq!(
            motivo_do_fechamento(vm(true, false, true), true),
            Some(MotivoFechamento::OperacaoVmEmAndamento)
        );
        assert_eq!(
            motivo_do_fechamento(vm(false, false, true), true),
            Some(MotivoFechamento::TrocaEmAndamento)
        );
        assert_eq!(
            motivo_do_fechamento(vm(false, false, true), false),
            Some(MotivoFechamento::SessaoAtiva)
        );
    }

    #[test]
    fn mensagens_do_wpf_sao_preservadas() {
        assert_eq!(
            MotivoFechamento::InicioEmAndamento.mensagem(),
            "Há uma inicialização de VM em andamento. O que deseja fazer?"
        );
        assert_eq!(
            MotivoFechamento::SessaoAtiva.mensagem(),
            "Há uma sessão ativa confirmada no Colab consumindo unidades. O que deseja fazer?"
        );
    }

    #[tokio::test]
    async fn voltar_mantem_a_janela_e_nao_para_a_vm() {
        let chamadas = AtomicUsize::new(0);

        let resultado = decidir_fechamento(DecisaoFechamento::Voltar, false, || async {
            chamadas.fetch_add(1, Ordering::Relaxed);
            true
        })
        .await;

        assert!(!resultado.fechando);
        assert!(resultado.aviso.is_none());
        assert_eq!(chamadas.load(Ordering::Relaxed), 0);
    }

    #[tokio::test]
    async fn manter_ligada_fecha_sem_parar_a_vm() {
        let chamadas = AtomicUsize::new(0);

        let resultado = decidir_fechamento(DecisaoFechamento::ManterLigada, false, || async {
            chamadas.fetch_add(1, Ordering::Relaxed);
            true
        })
        .await;

        assert!(resultado.fechando);
        assert_eq!(chamadas.load(Ordering::Relaxed), 0, "fechar a janela não é parar a VM");
    }

    #[tokio::test]
    async fn encerrar_e_verificar_so_fecha_com_a_parada_confirmada() {
        let confirmada = decidir_fechamento(DecisaoFechamento::EncerrarEVerificar, false, || async { true }).await;
        let nao = decidir_fechamento(DecisaoFechamento::EncerrarEVerificar, false, || async { false }).await;

        assert!(confirmada.fechando);
        assert!(confirmada.titulo.is_none());
        assert!(!nao.fechando);
        assert_eq!(nao.titulo.as_deref(), Some("Encerramento não confirmado"));
        assert_eq!(
            nao.aviso.unwrap().texto,
            "O encerramento da VM não pôde ser confirmado. A janela permanecerá aberta para que você acompanhe o estado."
        );
        assert_eq!(nao.ir_para_pagina.as_deref(), Some("compatibilidade"));
    }

    #[tokio::test]
    async fn encerrar_com_troca_em_andamento_nao_para_a_vm() {
        let chamadas = AtomicUsize::new(0);

        let resultado = decidir_fechamento(DecisaoFechamento::EncerrarEVerificar, true, || async {
            chamadas.fetch_add(1, Ordering::Relaxed);
            true
        })
        .await;

        assert!(!resultado.fechando);
        assert_eq!(resultado.titulo.as_deref(), Some("Encerramento não confirmado"));
        assert_eq!(chamadas.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn decisao_so_aceita_os_tres_valores() {
        for (texto, esperado) in [
            ("\"voltar\"", DecisaoFechamento::Voltar),
            ("\"manterLigada\"", DecisaoFechamento::ManterLigada),
            ("\"encerrarEVerificar\"", DecisaoFechamento::EncerrarEVerificar),
        ] {
            assert_eq!(serde_json::from_str::<DecisaoFechamento>(texto).unwrap(), esperado);
        }
        for invalido in ["\"fechar\"", "\"ManterLigada\"", "\"\"", "1"] {
            assert!(serde_json::from_str::<DecisaoFechamento>(invalido).is_err(), "{invalido}");
        }
    }

    #[test]
    fn dtos_serializam_em_camel_case() {
        let pedido = serde_json::to_value(pedido_de_fechamento(MotivoFechamento::SessaoAtiva)).unwrap();
        assert_eq!(pedido["versaoContrato"], 1);
        assert_eq!(pedido["motivo"], "sessaoAtiva");
        assert!(pedido["mensagem"].as_str().unwrap().starts_with("Há uma sessão ativa"));

        let resultado = serde_json::to_value(ResultadoFechamentoDto::nao_confirmado("x")).unwrap();
        assert_eq!(resultado["fechando"], false);
        assert_eq!(resultado["irParaPagina"], "compatibilidade");
        assert_eq!(resultado["aviso"]["nivel"], "erro");
    }
}
