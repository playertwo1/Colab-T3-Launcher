//! Controle da sessão pelo `colab` dentro do WSL (porte de `ControleSessaoColab.cs`).
//!
//! Só dois comandos existem aqui: `colab sessions` e `colab stop -s <endpoint>`. Cada argumento
//! vai separado para `wsl.exe` (nunca string de shell). O endpoint é conferido antes de sair.

use std::future::Future;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::correlacao::{montar_argumentos_parar, ResultadoCorrelacaoSessao};
use super::ErroSessao;
use crate::analisadores::sessoes::{AnalisadorSessoesColab, ResultadoConsultaSessoes};
use crate::diagnostico::validar_distro;
use crate::processos::{ExecutorAssincrono, RequisicaoProcesso, ResultadoProcesso};

/// A CLI espera 30 s pelo cofre bloqueado antes de dizer que falta login.
pub const TEMPO_CONSULTA: Duration = Duration::from_secs(75);
/// Tempo limite da parada, como no C#.
pub const TEMPO_PARADA: Duration = Duration::from_secs(150);

/// Porta de controle de sessões. Os passos da troca dependem dela, e os testes a falsificam.
pub trait IControleSessao: Send + Sync {
    /// Lista as sessões. Falha de processo ou saída inesperada vira `Desconhecido`, nunca "vazio".
    fn consultar(&self, cancelamento: &CancellationToken) -> impl Future<Output = ResultadoConsultaSessoes> + Send;

    /// Para somente a sessão vinculada. Sucesso do comando não prova ausência: consulte de novo.
    fn parar_vinculada(
        &self,
        correlacao: &ResultadoCorrelacaoSessao,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = Result<ResultadoProcesso, ErroSessao>> + Send;
}

/// Porte de `ControleSessaoColab`, sobre `ExecutorAssincrono` (real ou `ExecutorFalso` nos testes).
pub struct ControleSessaoColab<E: ExecutorAssincrono> {
    executor: E,
    executavel_wsl: String,
    distro: String,
}

impl<E: ExecutorAssincrono> ControleSessaoColab<E> {
    /// `distro = None` usa `Ubuntu`. Nome inválido (com caracteres de shell ou começando com `-`)
    /// é recusado aqui, para nunca virar opção do `wsl.exe`.
    pub fn new(executor: E, executavel_wsl: &str, distro: Option<&str>) -> Result<Self, ErroSessao> {
        let distro = validar_distro(distro).map_err(ErroSessao::DistroInvalida)?;
        Ok(Self {
            executor,
            executavel_wsl: executavel_wsl.trim().to_owned(),
            distro,
        })
    }

    /// `-e` entrega cada argumento literalmente; sem ele o `wsl.exe` passaria por um shell.
    async fn executar(&self, argumentos: Vec<String>, limite: Duration, cancelamento: &CancellationToken) -> ResultadoProcesso {
        let mut requisicao = RequisicaoProcesso::novo(self.executavel_wsl.clone());
        requisicao.argumentos = [
            "-d",
            self.distro.as_str(),
            "-e",
            "bash",
            "-lc",
            "exec colab \"$@\"",
            "colab",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(argumentos)
        .collect();
        requisicao.tempo_limite = Some(limite);
        self.executor.executar(&requisicao, cancelamento).await
    }
}

/// Endpoint aceito: começa com letra ou dígito e tem só `A-Za-z0-9._:-`. Equivale à regex
/// `\A[A-Za-z0-9][A-Za-z0-9._:-]*\z` do C#, sem precisar de regex.
fn endpoint_valido(endpoint: &str) -> bool {
    let mut caracteres = endpoint.chars();
    match caracteres.next() {
        Some(primeiro) if primeiro.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    caracteres.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

impl<E: ExecutorAssincrono> IControleSessao for ControleSessaoColab<E> {
    async fn consultar(&self, cancelamento: &CancellationToken) -> ResultadoConsultaSessoes {
        let resultado = self
            .executar(vec!["sessions".to_owned()], TEMPO_CONSULTA, cancelamento)
            .await;
        AnalisadorSessoesColab::analisar_resultado(&resultado)
    }

    async fn parar_vinculada(
        &self,
        correlacao: &ResultadoCorrelacaoSessao,
        cancelamento: &CancellationToken,
    ) -> Result<ResultadoProcesso, ErroSessao> {
        let argumentos = montar_argumentos_parar(correlacao)?;
        let endpoint = argumentos.last().map(String::as_str).unwrap_or_default();
        if !endpoint_valido(endpoint) {
            return Err(ErroSessao::EnderecoInvalido);
        }
        Ok(self.executar(argumentos, TEMPO_PARADA, cancelamento).await)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::analisadores::sessoes::SessaoColabListada;
    use crate::processos::falso::ExecutorFalso;
    use crate::processos::EstadoExecucaoProcesso;
    use crate::sessao::correlacao::EstadoCorrelacaoSessao;

    const ENDPOINT: &str = "gpu-l4-s-abc123";

    fn vinculada(endpoint: &str) -> ResultadoCorrelacaoSessao {
        ResultadoCorrelacaoSessao {
            estado: EstadoCorrelacaoSessao::Vinculada,
            sessao_correspondente: Some(SessaoColabListada {
                nome: "s".into(),
                endpoint: endpoint.into(),
                hardware: "L4".into(),
                shape: "STANDARD".into(),
                variant: "GPU".into(),
                status: None,
            }),
            permite_parar: true,
            mensagem: String::new(),
        }
    }

    /// C#: `TrocaAssistidaTestes.Parada_usa_apenas_o_endereco_vinculado_como_argumento_literal` (linha 110).
    #[tokio::test]
    async fn parada_usa_apenas_o_endereco_vinculado_como_argumento_literal() {
        let executor = ExecutorFalso::new();
        executor.responder(ResultadoProcesso::concluido(0, vec![]));
        let controle = ControleSessaoColab::new(executor, "wsl.exe", None).unwrap();

        let resultado = controle
            .parar_vinculada(&vinculada(ENDPOINT), &CancellationToken::new())
            .await
            .unwrap();
        assert!(resultado.sucesso());

        let chamadas = controle.executor.chamadas();
        assert_eq!(chamadas.len(), 1);
        assert_eq!(
            chamadas[0].argumentos,
            [
                "-d", "Ubuntu", "-e", "bash", "-lc", "exec colab \"$@\"", "colab", "stop", "-s", ENDPOINT
            ]
        );
        assert_eq!(chamadas[0].executavel, "wsl.exe");
        assert_eq!(chamadas[0].tempo_limite, Some(TEMPO_PARADA));
    }

    /// C#: `TrocaAssistidaTestes.Endereco_suspeito_nunca_chega_a_cli` (Theory, 3 casos; linha 124).
    #[tokio::test]
    async fn endereco_suspeito_nunca_chega_a_cli() {
        for endpoint in ["--all", "a;reboot", "a b"] {
            let executor = ExecutorFalso::new();
            let controle = ControleSessaoColab::new(executor, "wsl.exe", None).unwrap();

            let erro = controle
                .parar_vinculada(&vinculada(endpoint), &CancellationToken::new())
                .await
                .unwrap_err();
            assert!(matches!(erro, ErroSessao::EnderecoInvalido), "endpoint: {endpoint:?}");
            assert!(controle.executor.chamadas().is_empty(), "endpoint: {endpoint:?}");
        }
    }

    /// Complemento (sem análogo C#): consulta com falha de processo vira `Desconhecido`.
    #[tokio::test]
    async fn consulta_com_falha_de_processo_e_desconhecida() {
        let executor = ExecutorFalso::new();
        executor.responder(ResultadoProcesso::falha(EstadoExecucaoProcesso::TempoEsgotado, "Tempo limite excedido"));
        let controle = ControleSessaoColab::new(executor, "wsl.exe", None).unwrap();

        let consulta = controle.consultar(&CancellationToken::new()).await;
        assert_eq!(consulta.estado, crate::analisadores::sessoes::EstadoConsultaSessoes::Desconhecido);
        let chamada = &controle.executor.chamadas()[0];
        assert_eq!(chamada.argumentos.last().map(String::as_str), Some("sessions"));
        assert_eq!(chamada.tempo_limite, Some(TEMPO_CONSULTA));
    }

    /// Complemento: distro com caractere de shell ou que começa com `-` é recusada na construção.
    /// Vazia ou só espaços usa o padrão `Ubuntu`, como no adaptador.
    #[test]
    fn distro_invalida_e_recusada_antes_de_qualquer_processo() {
        for distro in ["Ubuntu; rm -rf /", "-Ubuntu"] {
            assert!(
                ControleSessaoColab::new(ExecutorFalso::new(), "wsl.exe", Some(distro)).is_err(),
                "distro: {distro:?}"
            );
        }
        let padrao = ControleSessaoColab::new(ExecutorFalso::new(), "wsl.exe", Some("   ")).unwrap();
        assert_eq!(padrao.distro, "Ubuntu");
    }

    #[test]
    fn endpoint_valido_aceita_so_o_formato_do_colab() {
        assert!(endpoint_valido("m-s-abc123"));
        assert!(endpoint_valido("rgl-t3-gpu.v1:2"));
        assert!(!endpoint_valido("-s"));
        assert!(!endpoint_valido(""));
        assert!(!endpoint_valido("a/b"));
    }
}
