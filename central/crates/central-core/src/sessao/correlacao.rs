//! Correlação entre o vínculo local e as sessões listadas pelo Colab
//! (porte de `CorrelacionadorSessao.cs`).
//!
//! Regra central: só `Vinculada` permite parar, e só para o endpoint exato do vínculo.
//! Nunca se monta `stop --all`.

use crate::analisadores::sessoes::{EstadoConsultaSessoes, ResultadoConsultaSessoes, SessaoColabListada};

use super::vinculo::VinculoSessao;
use super::ErroSessao;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoCorrelacaoSessao {
    Vinculada,
    Ausente,
    NaoVinculada,
    Ambigua,
    Desconhecida,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoCorrelacaoSessao {
    pub estado: EstadoCorrelacaoSessao,
    pub sessao_correspondente: Option<SessaoColabListada>,
    pub permite_parar: bool,
    pub mensagem: String,
}

/// Texto do endpoint do vínculo, se houver algum que não seja só espaços.
fn endpoint_do_vinculo(vinculo: &VinculoSessao) -> Option<&str> {
    vinculo
        .endpoint_remoto
        .as_deref()
        .filter(|endpoint| !endpoint.trim().is_empty())
}

fn iguais_sem_caixa(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn sem_permissao(estado: EstadoCorrelacaoSessao, mensagem: &str) -> ResultadoCorrelacaoSessao {
    ResultadoCorrelacaoSessao {
        estado,
        sessao_correspondente: None,
        permite_parar: false,
        mensagem: mensagem.to_owned(),
    }
}

/// Porte de `CorrelacionadorSessao.Correlacionar`.
pub fn correlacionar(vinculo: Option<&VinculoSessao>, consulta: &ResultadoConsultaSessoes) -> ResultadoCorrelacaoSessao {
    if consulta.estado == EstadoConsultaSessoes::Desconhecido {
        return sem_permissao(
            EstadoCorrelacaoSessao::Desconhecida,
            "Não foi possível correlacionar a sessão porque a consulta está desconhecida.",
        );
    }

    let Some(vinculo) = vinculo else {
        return if consulta.sessoes.is_empty() {
            sem_permissao(EstadoCorrelacaoSessao::Ausente, "Nenhum vínculo local e nenhuma sessão ativa.")
        } else {
            sem_permissao(
                EstadoCorrelacaoSessao::NaoVinculada,
                "Há sessão(ões) ativa(s) sem vínculo registrado neste aplicativo. Parada remota bloqueada.",
            )
        };
    };

    if consulta.sessoes.is_empty() {
        return sem_permissao(
            EstadoCorrelacaoSessao::Ausente,
            "A sessão vinculada não está listada no Colab.",
        );
    }

    let Some(endpoint) = endpoint_do_vinculo(vinculo) else {
        return sem_permissao(
            EstadoCorrelacaoSessao::NaoVinculada,
            "Vínculo sem endpoint remoto inequívoco. Mantenha controle assistido no notebook; parada remota bloqueada.",
        );
    };

    let por_endpoint: Vec<&SessaoColabListada> = consulta
        .sessoes
        .iter()
        .filter(|sessao| iguais_sem_caixa(&sessao.endpoint, endpoint))
        .collect();

    if por_endpoint.len() > 1 {
        return sem_permissao(
            EstadoCorrelacaoSessao::Ambigua,
            "Mais de uma sessão corresponde ao mesmo endpoint do vínculo. Parada remota bloqueada.",
        );
    }

    if let [unica] = por_endpoint.as_slice() {
        return ResultadoCorrelacaoSessao {
            estado: EstadoCorrelacaoSessao::Vinculada,
            sessao_correspondente: Some((*unica).clone()),
            permite_parar: true,
            mensagem: format!("Sessão vinculada confirmada pelo endpoint '{}'.", unica.endpoint),
        };
    }

    let mesmo_nome = vinculo
        .nome_sessao
        .as_deref()
        .map(str::trim)
        .is_some_and(|nome| !nome.is_empty() && nome != "?")
        && consulta.sessoes.iter().any(|sessao| {
            iguais_sem_caixa(&sessao.nome, vinculo.nome_sessao.as_deref().unwrap_or_default())
        });

    sem_permissao(
        EstadoCorrelacaoSessao::NaoVinculada,
        if mesmo_nome {
            "Existe sessão com o mesmo nome, mas endpoint diferente do vínculo (nome reutilizado). Parada remota bloqueada."
        } else {
            "Existe outra sessão ativa que não corresponde ao vínculo atual. Parada remota bloqueada."
        },
    )
}

/// Porte de `CorrelacionadorSessao.MontarArgumentosParar`. Sempre `["stop", "-s", endpoint]`.
pub fn montar_argumentos_parar(correlacao: &ResultadoCorrelacaoSessao) -> Result<Vec<String>, ErroSessao> {
    let endpoint = correlacao
        .sessao_correspondente
        .as_ref()
        .map(|sessao| sessao.endpoint.trim())
        .filter(|endpoint| !endpoint.is_empty());

    match endpoint {
        Some(endpoint)
            if correlacao.permite_parar && correlacao.estado == EstadoCorrelacaoSessao::Vinculada =>
        {
            Ok(vec!["stop".to_owned(), "-s".to_owned(), endpoint.to_owned()])
        }
        _ => Err(ErroSessao::CorrelacaoNaoPermiteParar),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::analisadores::sessoes::AnalisadorSessoesColab;
    use crate::vm::ModalidadeVm;
    use crate::sessao::vinculo::{OrigemVinculoSessao, VinculoSessao};
    use chrono::{FixedOffset, TimeZone};

    fn vinculo_com(endpoint: &str, nome: &str) -> VinculoSessao {
        let agora = FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        VinculoSessao::criar(
            ModalidadeVm::OpenCode,
            OrigemVinculoSessao::Cli,
            agora,
            Some(endpoint),
            None,
            Some(nome),
        )
        .expect("marcador")
    }

    /// C#: `SessaoTestes.Correlacionador_NomeReutilizadoBloqueiaParadaENuncaUsaStopAll` (linha 81).
    #[test]
    fn correlacionador_nome_reutilizado_bloqueia_parada_e_nunca_usa_stop_all() {
        let vinculo = vinculo_com("m-s-antigo", "opencode");

        let consulta_reutilizado = AnalisadorSessoesColab::analisar_linhas([
            "[opencode] m-s-novo | Hardware: L4 | Shape: STANDARD | Variant: GPU | Status: READY",
        ]);
        let corr_reutilizado = correlacionar(Some(&vinculo), &consulta_reutilizado);
        assert_eq!(corr_reutilizado.estado, EstadoCorrelacaoSessao::NaoVinculada);
        assert!(!corr_reutilizado.permite_parar);
        assert!(montar_argumentos_parar(&corr_reutilizado).is_err());

        let consulta_ok = AnalisadorSessoesColab::analisar_linhas([
            "[opencode] m-s-antigo | Hardware: L4 | Shape: STANDARD | Variant: GPU | Status: READY",
        ]);
        let corr_ok = correlacionar(Some(&vinculo), &consulta_ok);
        assert_eq!(corr_ok.estado, EstadoCorrelacaoSessao::Vinculada);
        assert!(corr_ok.permite_parar);

        let args = montar_argumentos_parar(&corr_ok).unwrap();
        assert_eq!(args, ["stop", "-s", "m-s-antigo"]);
        assert!(!args.iter().any(|a| a == "--all"));
    }

    /// Complemento: endpoints ambíguos (mais de uma sessão igual) bloqueiam a parada.
    #[test]
    fn correlacionador_endpoint_duplicado_e_ambiguo() {
        let vinculo = vinculo_com("m-s-x", "opencode");
        let consulta = AnalisadorSessoesColab::analisar_linhas([
            "[a] m-s-x | Hardware: L4 | Shape: STANDARD | Variant: GPU",
            "[b] M-S-X | Hardware: T4 | Shape: STANDARD | Variant: GPU",
        ]);
        let corr = correlacionar(Some(&vinculo), &consulta);
        assert_eq!(corr.estado, EstadoCorrelacaoSessao::Ambigua);
        assert!(!corr.permite_parar);
    }

    /// Complemento: consulta desconhecida nunca autoriza parada.
    #[test]
    fn correlacionador_consulta_desconhecida_nao_permite_parar() {
        let vinculo = vinculo_com("m-s-x", "opencode");
        let consulta = AnalisadorSessoesColab::analisar_linhas(Vec::<&str>::new());
        let corr = correlacionar(Some(&vinculo), &consulta);
        assert_eq!(corr.estado, EstadoCorrelacaoSessao::Desconhecida);
        assert!(!corr.permite_parar);
    }
}
