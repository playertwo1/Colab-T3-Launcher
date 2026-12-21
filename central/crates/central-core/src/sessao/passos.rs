//! Troca assistida (porte de `PassosTrocaAssistida.cs`).
//!
//! Quem salva e encerra é a célula "Encerrar" do notebook. O aplicativo confere o que ela gravou
//! no Drive (`vm.json`) e o que o Colab lista, e só libera a outra VM quando a ausência da
//! primeira está confirmada. Sem resposta do Colab, só a pessoa pode confirmar no navegador.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use tokio_util::sync::CancellationToken;

use super::controle::IControleSessao;
use super::correlacao::{correlacionar, ResultadoCorrelacaoSessao};
use super::troca::{ErroPasso, IPassosTrocaVm, ResultadoPassoTroca};
use super::{bloquear, ErroSessao, VinculoSessao};
use crate::vm::{LeituraEstadoVm, ModalidadeVm, SituacaoEstadoVm};

const RODAR_ENCERRAR: &str =
    "No notebook, rode a célula Encerrar com CONFIRMAR_ENCERRAMENTO = True. Depois volte aqui e retome a troca.";

/// Leitura atual de `vm.json` da modalidade.
pub type LerEstado = Box<dyn Fn() -> LeituraEstadoVm + Send + Sync>;
/// Vínculo local, se houver (hoje a produção passa `None`).
pub type LerVinculo = Box<dyn Fn() -> Option<VinculoSessao> + Send + Sync>;
/// Pergunta à pessoa, no navegador, se não há sessão ativa.
pub type ConfirmarNoNavegador = Box<dyn Fn(CancellationToken) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

/// Passos da troca assistida (`PassosTrocaAssistida`).
pub struct PassosTrocaAssistida<C: IControleSessao> {
    origem: ModalidadeVm,
    ler_estado: LerEstado,
    controle: C,
    ler_vinculo: LerVinculo,
    confirmar_no_navegador: Option<ConfirmarNoNavegador>,
    /// Última resposta da pessoa no navegador (`_confirmadoNoNavegador` do C#).
    confirmado_no_navegador: Mutex<bool>,
}

impl<C: IControleSessao> PassosTrocaAssistida<C> {
    pub fn new(
        origem: ModalidadeVm,
        ler_estado: LerEstado,
        controle: C,
        ler_vinculo: LerVinculo,
        confirmar_no_navegador: Option<ConfirmarNoNavegador>,
    ) -> Self {
        Self {
            origem,
            ler_estado,
            controle,
            ler_vinculo,
            confirmar_no_navegador,
            confirmado_no_navegador: Mutex::new(false),
        }
    }

    async fn conferir_ausencia(
        &self,
        cancelamento: &CancellationToken,
        ja_confirmado_no_navegador: bool,
    ) -> Result<ResultadoPassoTroca, ErroPasso> {
        let situacao = (self.ler_estado)().situacao;
        if situacao == SituacaoEstadoVm::Recente {
            return Ok(ResultadoPassoTroca::desconhecido(
                "O notebook voltou a dar sinal depois do encerramento.",
                RODAR_ENCERRAR,
            ));
        }

        let consulta = self.controle.consultar(cancelamento).await;
        if !consulta.sessoes.is_empty() {
            return Ok(ResultadoPassoTroca::falha(
                "O Colab ainda lista uma sessão ativa.",
                "Encerre-a em Gerenciar sessões, no Colab, e retome a troca. Só uma VM pode ficar ligada.",
            ));
        }

        // Se a VM foi reaberta e caiu, o Drive não diz mais "encerrada": só a pessoa pode liberar.
        if consulta.consulta_confiavel() && situacao == SituacaoEstadoVm::Encerrada {
            return Ok(ResultadoPassoTroca::ok(
                "O notebook encerrou e o Colab não lista nenhuma sessão.",
            ));
        }

        let ja_confirmou = *bloquear(&self.confirmado_no_navegador);
        if ja_confirmado_no_navegador && ja_confirmou {
            return Ok(ResultadoPassoTroca::ok("Liberado com a sua confirmação no navegador."));
        }

        // Sem resposta do Colab, só a pessoa pode conferir; a resposta dela fica registrada como tal.
        let confirmou = match &self.confirmar_no_navegador {
            Some(perguntar) => perguntar(cancelamento.clone()).await,
            None => false,
        };
        *bloquear(&self.confirmado_no_navegador) = confirmou;

        Ok(if confirmou {
            ResultadoPassoTroca::ok("Você confirmou no navegador que não há sessão ativa.")
        } else {
            ResultadoPassoTroca::desconhecido(
                "Não consegui confirmar no Colab que a VM foi desligada.",
                "Confira em Gerenciar sessões, no Colab, e retome a troca.",
            )
        })
    }
}

/// Se a leitura não serve para decidir, devolve o motivo; senão `None`.
fn exigir_legivel(leitura: &LeituraEstadoVm) -> Option<ResultadoPassoTroca> {
    match leitura.situacao {
        SituacaoEstadoVm::Ausente | SituacaoEstadoVm::Ilegivel => Some(ResultadoPassoTroca::desconhecido(
            leitura.mensagem.clone(),
            "Confira a pasta do Google Drive e retome a troca.",
        )),
        SituacaoEstadoVm::SemSinalRecente => Some(ResultadoPassoTroca::desconhecido(
            leitura.mensagem.clone(),
            "Abra o notebook. Se a VM ainda estiver ligada, rode a célula Encerrar. Se ela caiu, cancele esta troca e abra a outra VM por aqui; a Central pede sua confirmação antes.",
        )),
        SituacaoEstadoVm::Recente | SituacaoEstadoVm::Encerrada => None,
    }
}

impl<C: IControleSessao> IPassosTrocaVm for PassosTrocaAssistida<C> {
    async fn aguardar_fim_lote_ou_checkpoint(
        &self,
        _cancelamento: &CancellationToken,
    ) -> Result<ResultadoPassoTroca, ErroPasso> {
        let leitura = (self.ler_estado)();
        let convertendo = leitura.situacao == SituacaoEstadoVm::Recente
            && leitura.estado.as_ref().and_then(|e| e.fase.as_deref()) == Some("convertendo");
        if self.origem == ModalidadeVm::Midia && convertendo {
            return Ok(ResultadoPassoTroca::falha(
                "Há um vídeo em conversão.",
                "Espere o item atual terminar ou interrompa a célula de conversão; o original não é alterado. Depois rode a célula Encerrar.",
            ));
        }

        Ok(exigir_legivel(&leitura).unwrap_or_else(|| ResultadoPassoTroca::ok("Nenhum lote em andamento.")))
    }

    async fn sincronizar_e_confirmar(
        &self,
        _cancelamento: &CancellationToken,
    ) -> Result<ResultadoPassoTroca, ErroPasso> {
        let leitura = (self.ler_estado)();
        if let Some(bloqueio) = exigir_legivel(&leitura) {
            return Ok(bloqueio);
        }
        Ok(if leitura.situacao == SituacaoEstadoVm::Encerrada {
            ResultadoPassoTroca::ok("O notebook informou que salvou tudo no Drive.")
        } else {
            ResultadoPassoTroca::falha("O notebook ainda não informou o salvamento final.", RODAR_ENCERRAR)
        })
    }

    async fn parar_ponte_telegram(
        &self,
        _cancelamento: &CancellationToken,
    ) -> Result<ResultadoPassoTroca, ErroPasso> {
        if self.origem == ModalidadeVm::Midia {
            return Ok(ResultadoPassoTroca::ok("A VM de mídia não usa o bot."));
        }

        let leitura = (self.ler_estado)();
        let ligado = leitura
            .estado
            .as_ref()
            .and_then(|estado| estado.servicos.as_ref())
            .and_then(|servicos| servicos.get("telegram").copied());

        Ok(match (leitura.situacao, ligado) {
            (SituacaoEstadoVm::Encerrada, Some(true)) => {
                ResultadoPassoTroca::falha("O bot do Telegram ainda consta como ligado.", RODAR_ENCERRAR)
            }
            (SituacaoEstadoVm::Encerrada, Some(false)) => ResultadoPassoTroca::ok("Bot do Telegram desligado."),
            _ => ResultadoPassoTroca::desconhecido("Não sei se o bot do Telegram foi desligado.", RODAR_ENCERRAR),
        })
    }

    async fn encerrar_sessao(&self, cancelamento: &CancellationToken) -> Result<ResultadoPassoTroca, ErroPasso> {
        let consulta = self.controle.consultar(cancelamento).await;
        let vinculo = (self.ler_vinculo)();
        let correlacao: ResultadoCorrelacaoSessao = correlacionar(vinculo.as_ref(), &consulta);
        if !correlacao.permite_parar {
            // O próprio notebook já pediu o desligamento; o passo seguinte confere se aconteceu.
            return Ok(ResultadoPassoTroca::ok("O notebook pediu o desligamento da VM."));
        }

        match self.controle.parar_vinculada(&correlacao, cancelamento).await {
            Ok(parada) if parada.sucesso() => {
                Ok(ResultadoPassoTroca::ok("Parada enviada somente para a sessão vinculada."))
            }
            Ok(_) => Ok(ResultadoPassoTroca::desconhecido(
                "A parada da sessão vinculada não foi confirmada.",
                "Confira em Gerenciar sessões, no Colab, e retome a troca.",
            )),
            // No C# a exceção do controle cai no `catch` genérico do passo.
            Err(erro @ ErroSessao::EnderecoInvalido | erro @ ErroSessao::CorrelacaoNaoPermiteParar) => {
                Err(ErroPasso::Outro(erro.to_string()))
            }
            Err(erro) => Err(ErroPasso::Outro(erro.to_string())),
        }
    }

    async fn confirmar_ausencia(&self, cancelamento: &CancellationToken) -> Result<ResultadoPassoTroca, ErroPasso> {
        self.conferir_ausencia(cancelamento, false).await
    }

    // A pessoa pode ter aberto outra VM depois da confirmação, então a conferência se repete.
    async fn liberar_nova_reserva(
        &self,
        cancelamento: &CancellationToken,
    ) -> Result<ResultadoPassoTroca, ErroPasso> {
        self.conferir_ausencia(cancelamento, true).await
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::analisadores::sessoes::AnalisadorSessoesColab;
    use crate::processos::falso::ExecutorFalso;
    use crate::sessao::controle::ControleSessaoColab;
    use crate::sessao::troca::{
        ArmazenamentoEstadoTrocaEmMemoria, EstadoPassoTroca, EstadoTrocaVmPersistido, MaquinaTrocaVm,
    };
    use crate::sessao::vinculo::{OrigemVinculoSessao, VinculoSessao};
    use crate::vm::EstadoVm;
    use chrono::{DateTime, FixedOffset, TimeZone};
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    const VAZIA: &str = "[colab] No active sessions.";
    const ENDPOINT: &str = "gpu-l4-s-abc123";

    fn agora() -> DateTime<FixedOffset> {
        FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap()
    }

    /// Leitura de `vm.json`. `telegram = None` deixa `servicos` ausente (desconhecido).
    fn leitura(situacao: SituacaoEstadoVm, fase: &str, telegram: Option<bool>) -> LeituraEstadoVm {
        let servicos = telegram.map(|t| BTreeMap::from([("telegram".to_owned(), t)]));
        LeituraEstadoVm {
            situacao,
            estado: Some(EstadoVm {
                modo: Some("opencode".into()),
                geracao_id: Some("g1".into()),
                inicio_utc: Some(agora()),
                atualizacao_utc: Some(agora()),
                fase: Some(fase.into()),
                contexto: None,
                modelo: None,
                servicos,
                painel_url: None,
                item_atual: None,
                encoder: None,
                totais: None,
            }),
            idade: None,
            mensagem: "leitura de teste".into(),
        }
    }

    /// Controle que devolve uma saída fixa de `colab sessions` e conta as paradas.
    struct ControleFalso {
        saida: String,
        paradas: Arc<AtomicUsize>,
    }

    impl IControleSessao for ControleFalso {
        async fn consultar(&self, _cancelamento: &CancellationToken) -> crate::analisadores::sessoes::ResultadoConsultaSessoes {
            AnalisadorSessoesColab::analisar_linhas([self.saida.as_str()])
        }

        async fn parar_vinculada(
            &self,
            _correlacao: &ResultadoCorrelacaoSessao,
            _cancelamento: &CancellationToken,
        ) -> Result<crate::processos::ResultadoProcesso, ErroSessao> {
            self.paradas.fetch_add(1, Ordering::SeqCst);
            Ok(crate::processos::ResultadoProcesso::concluido(0, vec![]))
        }
    }

    fn confirmacao(valor: bool, perguntas: Arc<AtomicUsize>) -> ConfirmarNoNavegador {
        Box::new(move |_ct| {
            perguntas.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { valor })
        })
    }

    /// Roda uma troca (`origem` → destino oposto) e devolve o estado final.
    async fn trocar(
        leitura_fixa: LeituraEstadoVm,
        controle: ControleFalso,
        origem: ModalidadeVm,
        vinculo: Option<VinculoSessao>,
        confirmar: Option<ConfirmarNoNavegador>,
    ) -> EstadoTrocaVmPersistido {
        let destino = if origem == ModalidadeVm::OpenCode { ModalidadeVm::Midia } else { ModalidadeVm::OpenCode };
        let passos = PassosTrocaAssistida::new(
            origem,
            Box::new(move || leitura_fixa.clone()),
            controle,
            Box::new(move || vinculo.clone()),
            confirmar,
        );
        let maquina = MaquinaTrocaVm::new(passos, ArmazenamentoEstadoTrocaEmMemoria::new());
        maquina
            .iniciar(origem, destino, &CancellationToken::new())
            .await
            .unwrap()
    }

    fn controle(saida: &str) -> (ControleFalso, Arc<AtomicUsize>) {
        let paradas = Arc::new(AtomicUsize::new(0));
        (
            ControleFalso {
                saida: saida.to_owned(),
                paradas: Arc::clone(&paradas),
            },
            paradas,
        )
    }

    /// C#: `TrocaAssistidaTestes.Libera_quando_o_notebook_encerrou_e_o_colab_nao_lista_sessao` (linha 36).
    #[tokio::test]
    async fn libera_quando_notebook_encerrou_e_colab_nao_lista_sessao() {
        let (ctl, paradas) = controle(VAZIA);
        let fim = trocar(leitura(SituacaoEstadoVm::Encerrada, "encerrado", Some(false)), ctl, ModalidadeVm::OpenCode, None, None).await;

        assert!(fim.nova_reserva_liberada);
        assert_eq!(paradas.load(Ordering::SeqCst), 0);
    }

    /// C#: `TrocaAssistidaTestes.Lista_vazia_sozinha_nao_prova_que_a_vm_do_navegador_acabou` (Theory, 4 casos; linha 50).
    #[tokio::test]
    async fn lista_vazia_sozinha_nao_prova_que_vm_do_navegador_acabou() {
        for situacao in [
            SituacaoEstadoVm::Recente,
            SituacaoEstadoVm::SemSinalRecente,
            SituacaoEstadoVm::Ausente,
            SituacaoEstadoVm::Ilegivel,
        ] {
            let (ctl, paradas) = controle(VAZIA);
            let confirma = confirmacao(true, Arc::new(AtomicUsize::new(0)));
            let fim = trocar(leitura(situacao, "pronto", Some(false)), ctl, ModalidadeVm::OpenCode, None, Some(confirma)).await;

            assert_eq!(fim.estado_atual, EstadoPassoTroca::Interrompida, "{situacao:?}");
            assert!(!fim.nova_reserva_liberada, "{situacao:?}");
            assert_eq!(paradas.load(Ordering::SeqCst), 0, "{situacao:?}");
        }
    }

    /// C#: `TrocaAssistidaTestes.Conversao_em_andamento_interrompe_a_troca` (linha 61).
    #[tokio::test]
    async fn conversao_em_andamento_interrompe_a_troca() {
        let (ctl, _) = controle(VAZIA);
        let fim = trocar(leitura(SituacaoEstadoVm::Recente, "convertendo", Some(false)), ctl, ModalidadeVm::Midia, None, None).await;

        assert_eq!(fim.proximo_passo, Some(EstadoPassoTroca::AguardandoFimLoteOuCheckpoint));
        assert!(!fim.nova_reserva_liberada);
    }

    /// C#: `TrocaAssistidaTestes.Bot_ligado_ou_desconhecido_impede_a_troca` (Theory, 2 casos; linha 73).
    #[tokio::test]
    async fn bot_ligado_ou_desconhecido_impede_a_troca() {
        for telegram in [Some(true), None] {
            let (ctl, _) = controle(VAZIA);
            let fim = trocar(leitura(SituacaoEstadoVm::Encerrada, "encerrado", telegram), ctl, ModalidadeVm::OpenCode, None, None).await;

            assert_eq!(fim.proximo_passo, Some(EstadoPassoTroca::ParandoPonteTelegram), "telegram: {telegram:?}");
            assert!(!fim.nova_reserva_liberada, "telegram: {telegram:?}");
        }
    }

    /// C#: `TrocaAssistidaTestes.Consulta_sem_resposta_so_libera_com_confirmacao_da_pessoa` (Theory, 2 casos; linha 84).
    #[tokio::test]
    async fn consulta_sem_resposta_so_libera_com_confirmacao_da_pessoa() {
        for (confirma, libera) in [(false, false), (true, true)] {
            let perguntas = Arc::new(AtomicUsize::new(0));
            let ctl = ControleFalso {
                saida: "precisa entrar na conta".to_owned(),
                paradas: Arc::new(AtomicUsize::new(0)),
            };
            let fim = trocar(
                leitura(SituacaoEstadoVm::Encerrada, "encerrado", Some(false)),
                ctl,
                ModalidadeVm::OpenCode,
                None,
                Some(confirmacao(confirma, Arc::clone(&perguntas))),
            )
            .await;

            assert_eq!(fim.nova_reserva_liberada, libera, "confirma: {confirma}");
            assert_eq!(perguntas.load(Ordering::SeqCst), 1, "confirma: {confirma}");
        }
    }

    /// C#: `TrocaAssistidaTestes.Outra_sessao_ativa_bloqueia_e_nunca_e_parada` (linha 97).
    #[tokio::test]
    async fn outra_sessao_ativa_bloqueia_e_nunca_e_parada() {
        let saida = "[outra] gpu-l4-s-abc123 | Hardware: L4 | Shape: STANDARD | Variant: GPU";
        let (ctl, paradas) = controle(saida);
        let vinculo = VinculoSessao::criar(
            ModalidadeVm::OpenCode,
            OrigemVinculoSessao::Cli,
            agora(),
            Some("gpu-l4-s-diferente"),
            None,
            Some("outra"),
        )
        .unwrap();
        assert_eq!(
            ctl.consultar(&CancellationToken::new()).await.sessoes.len(),
            1,
            "a sessão listada precisa existir para o teste ser significativo"
        );

        let fim = trocar(
            leitura(SituacaoEstadoVm::Encerrada, "encerrado", Some(false)),
            ctl,
            ModalidadeVm::OpenCode,
            Some(vinculo),
            Some(confirmacao(true, Arc::new(AtomicUsize::new(0)))),
        )
        .await;

        assert_eq!(paradas.load(Ordering::SeqCst), 0);
        assert!(!fim.nova_reserva_liberada);
        assert_eq!(fim.estado_atual, EstadoPassoTroca::Interrompida);
        assert_eq!(fim.proximo_passo, Some(EstadoPassoTroca::ConfirmandoAusencia));
    }

    /// Complemento: o controle real (`ControleSessaoColab`) só para a sessão vinculada no passo de encerrar.
    #[tokio::test]
    async fn encerrar_com_controle_real_para_so_a_sessao_vinculada() {
        let executor = ExecutorFalso::new();
        // 1.º: `colab sessions` lista a sessão vinculada; 2.º: `colab stop -s` confirma.
        executor.responder(crate::processos::ResultadoProcesso::concluido(
            0,
            vec![format!("[opencode] {ENDPOINT} | Hardware: L4 | Shape: STANDARD | Variant: GPU")],
        ));
        executor.responder(crate::processos::ResultadoProcesso::concluido(0, vec![]));
        let controle = ControleSessaoColab::new(executor, "wsl.exe", None).unwrap();
        let vinculo = VinculoSessao::criar(
            ModalidadeVm::OpenCode,
            OrigemVinculoSessao::Cli,
            agora(),
            Some(ENDPOINT),
            None,
            Some("opencode"),
        )
        .unwrap();
        let passos = PassosTrocaAssistida::new(
            ModalidadeVm::OpenCode,
            Box::new(|| leitura(SituacaoEstadoVm::Encerrada, "encerrado", Some(false))),
            controle,
            Box::new(move || Some(vinculo.clone())),
            None,
        );

        let resultado = passos.encerrar_sessao(&CancellationToken::new()).await.unwrap();
        assert_eq!(resultado.status, crate::sessao::troca::StatusExecucaoPasso::Concluido);
        assert_eq!(resultado.mensagem, "Parada enviada somente para a sessão vinculada.");
    }
}
