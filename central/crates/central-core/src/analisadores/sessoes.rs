//! Porte de `AnalisadorSessoesColab` e `ValidadorUrlNotebook`
//! (`src/CentralColab.Core/Sessao/AnalisadorSessoesColab.cs` e `ValidadorUrlNotebook.cs`).
//!
//! `analisar_resultado` lê o resultado de `colab sessions`; `analisar_linhas` lê só as linhas.
//! Silêncio ou linha desconhecida nunca vira "lista vazia": o estado fica `Desconhecido`.
//!
//! Divergências conhecidas:
//! - `ValidadorUrlNotebook` devolve a URL original (sem trim interno ou normalização do
//!   `System.Uri`, como escapar espaços ou pôr o host em minúsculas) e não tem a crate `url`.

use serde::Serialize;

use super::contem_sem_caixa;
use crate::processos::ResultadoProcesso;

/// Estado da consulta de sessões.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoConsultaSessoes {
    Ok,
    ListaVazia,
    Desconhecido,
}

/// Uma sessão listada pela CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessaoColabListada {
    pub nome: String,
    pub endpoint: String,
    pub hardware: String,
    pub shape: String,
    pub variant: String,
    pub status: Option<String>,
}

/// Resultado da análise de `colab sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoConsultaSessoes {
    pub estado: EstadoConsultaSessoes,
    pub sessoes: Vec<SessaoColabListada>,
    pub linhas_nao_reconhecidas: Vec<String>,
    pub mensagem: String,
}

impl ResultadoConsultaSessoes {
    /// `true` quando a consulta pode fundamentar uma decisão (não é `Desconhecido`).
    pub fn consulta_confiavel(&self) -> bool {
        self.estado != EstadoConsultaSessoes::Desconhecido
    }
}

const FRASES_LISTA_VAZIA: [&str; 4] = [
    "no active sessions",
    "no sessions",
    "nenhuma sessão",
    "nenhuma sessao",
];

regex_estatica!(
    regex_linha_sessao,
    r"(?i)^\[(?P<nome>[^\]]+)\]\s+(?P<endpoint>[^|\s]+)\s*\|\s*Hardware:\s*(?P<hardware>[^|]+?)\s*\|\s*Shape:\s*(?P<shape>[^|]+?)\s*\|\s*Variant:\s*(?P<variant>[^|]+?)(?:\s*\|\s*Status:\s*(?P<status>[^|]+?))?\s*$"
);

/// Porte de `AnalisadorSessoesColab`.
pub struct AnalisadorSessoesColab;

impl AnalisadorSessoesColab {
    /// Analisa o resultado do processo `colab sessions`. Falha de processo vira `Desconhecido`.
    /// Como no C#, usa `mensagem_erro` quando existe; senão descreve estado e código.
    pub fn analisar_resultado(resultado: &ResultadoProcesso) -> ResultadoConsultaSessoes {
        if !resultado.sucesso() {
            let detalhe = match resultado.mensagem_erro.as_deref().filter(|m| !m.trim().is_empty()) {
                Some(mensagem) => mensagem.to_string(),
                None => {
                    let codigo = resultado
                        .codigo_saida
                        .map_or_else(|| "nulo".to_string(), |c| c.to_string());
                    format!("estado={:?}, codigo={codigo}", resultado.estado)
                }
            };
            return ResultadoConsultaSessoes {
                estado: EstadoConsultaSessoes::Desconhecido,
                sessoes: Vec::new(),
                linhas_nao_reconhecidas: Vec::new(),
                mensagem: format!("Falha ao consultar sessões do Colab ({detalhe})."),
            };
        }

        Self::analisar_linhas(&resultado.linhas_stdout)
    }

    /// Analisa as linhas de saída de `colab sessions`.
    pub fn analisar_linhas<I, S>(linhas: I) -> ResultadoConsultaSessoes
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut sessoes = Vec::new();
        let mut nao_reconhecidas = Vec::new();
        let mut viu_aviso_lista_vazia = false;

        for linha_bruta in linhas {
            let linha = linha_bruta.as_ref().trim();
            if linha.is_empty() {
                continue;
            }

            if FRASES_LISTA_VAZIA
                .iter()
                .any(|frase| contem_sem_caixa(linha, frase))
            {
                viu_aviso_lista_vazia = true;
                continue;
            }

            let Some(captura) = regex_linha_sessao().captures(linha) else {
                nao_reconhecidas.push(linha.to_string());
                continue;
            };

            let grupo = |nome: &str| {
                captura
                    .name(nome)
                    .map_or_else(String::new, |m| m.as_str().trim().to_string())
            };
            let status = captura
                .name("status")
                .map(|m| m.as_str().trim().to_string())
                .filter(|s| !s.is_empty());

            sessoes.push(SessaoColabListada {
                nome: grupo("nome"),
                endpoint: grupo("endpoint"),
                hardware: grupo("hardware"),
                shape: grupo("shape"),
                variant: grupo("variant"),
                status,
            });
        }

        if !nao_reconhecidas.is_empty() {
            return ResultadoConsultaSessoes {
                estado: EstadoConsultaSessoes::Desconhecido,
                mensagem: format!(
                    "Saída de sessões contém {} linha(s) não reconhecida(s); estado considerado desconhecido.",
                    nao_reconhecidas.len()
                ),
                sessoes,
                linhas_nao_reconhecidas: nao_reconhecidas,
            };
        }

        // A CLI sempre escreve uma frase quando não há sessões. Silêncio não prova ausência.
        if sessoes.is_empty() && !viu_aviso_lista_vazia {
            return ResultadoConsultaSessoes {
                estado: EstadoConsultaSessoes::Desconhecido,
                sessoes: Vec::new(),
                linhas_nao_reconhecidas: Vec::new(),
                mensagem: "O Colab não informou nenhuma sessão nem confirmou a ausência delas; estado desconhecido."
                    .to_string(),
            };
        }

        if sessoes.is_empty() {
            return ResultadoConsultaSessoes {
                estado: EstadoConsultaSessoes::ListaVazia,
                sessoes: Vec::new(),
                linhas_nao_reconhecidas: Vec::new(),
                mensagem: "Nenhuma sessão ativa informada pelo Colab.".to_string(),
            };
        }

        let quantidade = sessoes.len();
        ResultadoConsultaSessoes {
            estado: EstadoConsultaSessoes::Ok,
            sessoes,
            linhas_nao_reconhecidas: Vec::new(),
            mensagem: format!("{quantidade} sessão(ões) ativa(s) encontrada(s)."),
        }
    }
}

/// Host permitido para o Colab.
pub const HOST_COLAB: &str = "colab.research.google.com";
/// Host permitido para o Drive.
pub const HOST_DRIVE: &str = "drive.google.com";

/// Resultado da validação de URL ou ID de notebook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoValidacaoNotebook {
    pub valido: bool,
    pub url_abertura: Option<String>,
    pub id_drive: Option<String>,
    pub mensagem_erro: Option<String>,
}

regex_estatica!(regex_id_drive, r"^[A-Za-z0-9_-]{10,128}$");
regex_estatica!(
    regex_id_na_url,
    r"/(?:drive|file/d)/(?P<id>[A-Za-z0-9_-]{10,128})(?:/|$)"
);

/// Partes de uma URL absoluta, extraídas sem a crate `url`.
struct PartesUrl<'a> {
    esquema: &'a str,
    userinfo: Option<&'a str>,
    host: &'a str,
    caminho: &'a str,
}

/// Porte de `ValidadorUrlNotebook`.
pub struct ValidadorUrlNotebook;

impl ValidadorUrlNotebook {
    /// Valida uma URL `https://colab.research.google.com/...` ou `https://drive.google.com/...`,
    /// ou um ID de arquivo do Drive.
    pub fn validar(entrada: &str) -> ResultadoValidacaoNotebook {
        let texto = entrada.trim();
        if texto.is_empty() {
            return invalido("Informe a URL do notebook ou o ID do arquivo no Google Drive.");
        }

        if !texto.contains("://") {
            if regex_id_drive().is_match(texto) {
                return ResultadoValidacaoNotebook {
                    valido: true,
                    url_abertura: Some(format!("https://{HOST_COLAB}/drive/{texto}")),
                    id_drive: Some(texto.to_string()),
                    mensagem_erro: None,
                };
            }

            return invalido(
                "Valor inválido. Use uma URL https://colab.research.google.com/..., https://drive.google.com/... ou o ID do arquivo no Drive.",
            );
        }

        let Some(partes) = dividir_url(texto) else {
            return invalido("URL do notebook inválida.");
        };

        if !partes.esquema.eq_ignore_ascii_case("https") {
            return invalido("A URL do notebook deve usar HTTPS.");
        }

        if partes.userinfo.is_some_and(|info| !info.is_empty()) {
            return invalido("A URL não pode conter credenciais embutidas.");
        }

        let host_permitido = partes.host.eq_ignore_ascii_case(HOST_COLAB)
            || partes.host.eq_ignore_ascii_case(HOST_DRIVE);
        if !host_permitido {
            return invalido(
                "Somente URLs de colab.research.google.com ou drive.google.com são permitidas.",
            );
        }

        ResultadoValidacaoNotebook {
            valido: true,
            url_abertura: Some(texto.to_string()),
            id_drive: extrair_id_drive(partes.caminho),
            mensagem_erro: None,
        }
    }
}

fn invalido(mensagem: &str) -> ResultadoValidacaoNotebook {
    ResultadoValidacaoNotebook {
        valido: false,
        url_abertura: None,
        id_drive: None,
        mensagem_erro: Some(mensagem.to_string()),
    }
}

fn extrair_id_drive(caminho: &str) -> Option<String> {
    regex_id_na_url()
        .captures(caminho)
        .and_then(|captura| captura.name("id"))
        .map(|m| m.as_str().to_string())
}

/// Separa `esquema://autoridade/caminho`. `None` quando a autoridade é vazia ou a porta é inválida.
fn dividir_url(texto: &str) -> Option<PartesUrl<'_>> {
    let (esquema, resto) = texto.split_once("://")?;
    if esquema.is_empty() {
        return None;
    }

    let fim_autoridade = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let autoridade = &resto[..fim_autoridade];
    if autoridade.is_empty() {
        return None;
    }

    let caminho_completo = &resto[fim_autoridade..];
    let caminho = caminho_completo
        .split(['?', '#'])
        .next()
        .unwrap_or_default();

    let (userinfo, host_porta) = match autoridade.rfind('@') {
        Some(arroba) => (Some(&autoridade[..arroba]), &autoridade[arroba + 1..]),
        None => (None, autoridade),
    };

    let host = if host_porta.starts_with('[') {
        host_porta
    } else {
        match host_porta.rfind(':') {
            Some(dois_pontos) => {
                let porta = &host_porta[dois_pontos + 1..];
                if !porta.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                &host_porta[..dois_pontos]
            }
            None => host_porta,
        }
    };

    if host.is_empty() {
        return None;
    }

    Some(PartesUrl {
        esquema,
        userinfo,
        host,
        caminho,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::processos::EstadoExecucaoProcesso;

    /// C#: `SessaoTestes.AnalisadorSessoes_ReconheceFormatosERecusaLinhasInvalidas`.
    #[test]
    fn analisador_sessoes_reconhece_formatos_e_recusa_linhas_invalidas() {
        let com_status = AnalisadorSessoesColab::analisar_linhas([
            "[opencode] m-s-111 | Hardware: L4 | Shape: HIGH_RAM | Variant: GPU | Status: READY",
            "[?] m-s-222 | Hardware: T4 | Shape: STANDARD | Variant: GPU",
        ]);

        assert_eq!(com_status.estado, EstadoConsultaSessoes::Ok);
        assert_eq!(com_status.sessoes.len(), 2);
        assert_eq!(com_status.sessoes[0].status.as_deref(), Some("READY"));
        assert_eq!(com_status.sessoes[1].nome, "?");
        assert_eq!(com_status.sessoes[1].status, None);

        let vazia = AnalisadorSessoesColab::analisar_linhas(["No active sessions."]);
        assert_eq!(vazia.estado, EstadoConsultaSessoes::ListaVazia);

        // Silêncio não prova que não há sessão.
        let silencio = AnalisadorSessoesColab::analisar_linhas(Vec::<&str>::new());
        assert_eq!(silencio.estado, EstadoConsultaSessoes::Desconhecido);

        let linha_estranha = AnalisadorSessoesColab::analisar_linhas(["aviso inesperado do servidor"]);
        assert_eq!(linha_estranha.estado, EstadoConsultaSessoes::Desconhecido);
        assert_eq!(linha_estranha.linhas_nao_reconhecidas.len(), 1);

        // Falha do processo (tempo esgotado) nunca vira "nenhuma sessão".
        let falha = AnalisadorSessoesColab::analisar_resultado(&ResultadoProcesso::falha(
            EstadoExecucaoProcesso::TempoEsgotado,
            "Tempo limite excedido",
        ));
        assert_eq!(falha.estado, EstadoConsultaSessoes::Desconhecido);
        // C#: `MensagemErro` preenchida vai para o texto da falha.
        assert_eq!(falha.mensagem, "Falha ao consultar sessões do Colab (Tempo limite excedido).");

        // Sem `mensagem_erro`, a falha descreve estado e código, como no C#.
        let sem_mensagem = AnalisadorSessoesColab::analisar_resultado(&ResultadoProcesso::concluido(3, vec![]));
        assert_eq!(sem_mensagem.estado, EstadoConsultaSessoes::Desconhecido);
        assert_eq!(
            sem_mensagem.mensagem,
            "Falha ao consultar sessões do Colab (estado=Concluido, codigo=3)."
        );
    }

    /// Complemento (sem análogo C#): `consulta_confiavel` acompanha o estado.
    #[test]
    fn consulta_confiavel_acompanha_o_estado() {
        assert!(AnalisadorSessoesColab::analisar_linhas(["No active sessions."]).consulta_confiavel());
        assert!(!AnalisadorSessoesColab::analisar_linhas(Vec::<&str>::new()).consulta_confiavel());
    }

    /// C#: `SessaoTestes.ValidadorUrlNotebook_ValidaHostsEsquemaEId` (Theory, 7 casos).
    #[test]
    fn validador_url_notebook_valida_hosts_esquema_e_id() {
        let casos: [(&str, bool, Option<&str>); 7] = [
            ("https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr", true, Some("1AbCdEfGhIjKlMnOpQr")),
            ("https://drive.google.com/file/d/1AbCdEfGhIjKlMnOpQr/view", true, Some("1AbCdEfGhIjKlMnOpQr")),
            ("1AbCdEfGhIjKlMnOpQr", true, Some("1AbCdEfGhIjKlMnOpQr")),
            ("http://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr", false, None),
            ("https://evil.example.com/drive/1AbCdEfGhIjKlMnOpQr", false, None),
            ("https://user:pass@colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr", false, None),
            ("", false, None),
        ];

        for (entrada, valido_esperado, id_esperado) in casos {
            let resultado = ValidadorUrlNotebook::validar(entrada);
            assert_eq!(resultado.valido, valido_esperado, "entrada: {entrada:?}");
            assert_eq!(resultado.id_drive.as_deref(), id_esperado, "entrada: {entrada:?}");
        }
    }

    /// Complemento (sem análogo C#): cada recusa devolve a mensagem em português esperada.
    #[test]
    fn validador_url_notebook_devolve_mensagem_de_recusa() {
        let credenciais = ValidadorUrlNotebook::validar("https://user:pass@colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr");
        assert_eq!(
            credenciais.mensagem_erro.as_deref(),
            Some("A URL não pode conter credenciais embutidas.")
        );

        let http = ValidadorUrlNotebook::validar("http://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr");
        assert_eq!(http.mensagem_erro.as_deref(), Some("A URL do notebook deve usar HTTPS."));
    }
}
