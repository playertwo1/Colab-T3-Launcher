//! Registro local de falhas sanitizado (porte de `App/Comum/RegistroFalhas.cs`, sem a parte de UI).
//!
//! Grava `falhas.log` em `<LocalAppData>/CentralColab/logs/` com o tipo e a pilha de cada nível
//! de falha, nunca a mensagem. Antes de gravar, remove URLs e e-mails (sanitizador) de tudo e
//! mascara tokens longos da origem e da pilha (nome de tipo fica sem mascarar). A caixa de
//! diálogo (`AvisarUsuario` no C#) fica fora deste crate.
//!
//! Diferenças para o C#:
//! - Em Rust não há pilha de exceção automática: quem registra passa os níveis (`NivelFalha`).
//! - Quebras de linha no `origem` viram espaço, para não quebrar o formato de uma linha por campo.
//! - Os textos são sanitizados também (o C# não sanitizava, porque só gravava tipos e pilha).
//! - O arquivo não tem BOM. Não há limite de tamanho nem rotação, como no C#.
//! - A falha de gravação volta como `io::Result`. O C# engolia o erro; quem chama em UI
//!   deve descartar com `let _ =`, como o C# fazia.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, FixedOffset, Local};

use crate::analisadores::sanitizador::sanitizar;

/// Nome do arquivo de registro (`falhas.log`).
pub const NOME_ARQUIVO: &str = "falhas.log";

/// Fim de linha do formato do C# no Windows (`AppendLine` com `Environment.NewLine`).
const FIM_LINHA: &str = "\r\n";
const PILHA_INDISPONIVEL: &str = "(sem pilha disponível)";
const TOKEN_MASCARADO: &str = "<token>";
/// Menor comprimento que um token longo pode ter (`{20,}` na regex original).
const TAMANHO_MINIMO_TOKEN: usize = 20;

/// Serializa as gravações do processo (o `lock (Trava)` do C#).
static TRAVA: Mutex<()> = Mutex::new(());

/// Caminho padrão: `<local_app_data>/CentralColab/logs/falhas.log`.
/// `local_app_data` é recebido por parâmetro, para que os testes usem pasta temporária.
pub fn caminho_padrao(local_app_data: &Path) -> PathBuf {
    local_app_data
        .join("CentralColab")
        .join("logs")
        .join(NOME_ARQUIVO)
}

/// Um nível da falha (equivalente a uma exceção interna do C#).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NivelFalha {
    /// Tipo da falha, por exemplo `"io::Error"` ou `"ErroConfiguracao"`.
    pub tipo: String,
    /// Pilha em texto (várias linhas); `None` ou vazia quando não há.
    pub pilha: Option<String>,
}

/// Monta o bloco de uma falha, no mesmo formato do C#:
///
/// ```text
/// [instante] origem=<origem>
///   excecao[0]=<tipo>
///     <linha da pilha>
/// <linha em branco>
/// ```
///
/// Sem níveis, a linha é `  excecao=desconhecida`. Todo texto sai sanitizado.
pub fn formatar_entrada(
    instante: DateTime<FixedOffset>,
    origem: &str,
    niveis: &[NivelFalha],
) -> String {
    // Formato "O" do .NET: 7 dígitos de fração (o chrono só aceita 3, 6 ou 9 em `%.nf`).
    let decimos_de_microsegundo = instante.timestamp_subsec_nanos() / 100;
    let mut texto = String::new();
    texto.push('[');
    texto.push_str(&instante.format("%Y-%m-%dT%H:%M:%S").to_string());
    texto.push_str(&format!(".{decimos_de_microsegundo:07}"));
    texto.push_str(&instante.format("%:z").to_string());
    texto.push_str("] origem=");
    texto.push_str(&sanitizar_origem(origem));
    texto.push_str(FIM_LINHA);

    for (nivel, falha) in niveis.iter().enumerate() {
        // Nome de tipo é identificador de código, não segredo: só URL e e-mail saem.
        // Mascarar tokens aqui apagaria nomes como `InvalidOperationException`.
        texto.push_str(&format!(
            "  excecao[{nivel}]={}{FIM_LINHA}",
            sanitizar(&falha.tipo)
        ));
        match falha.pilha.as_deref().filter(|p| !p.trim().is_empty()) {
            Some(pilha) => {
                for linha in pilha.split(['\r', '\n']).filter(|l| !l.is_empty()) {
                    texto.push_str("    ");
                    texto.push_str(&sanitizar_para_log(linha));
                    texto.push_str(FIM_LINHA);
                }
            }
            None => {
                texto.push_str("    ");
                texto.push_str(PILHA_INDISPONIVEL);
                texto.push_str(FIM_LINHA);
            }
        }
    }

    if niveis.is_empty() {
        texto.push_str("  excecao=desconhecida");
        texto.push_str(FIM_LINHA);
    }

    texto.push_str(FIM_LINHA);
    texto
}

/// Acrescenta uma falha em `caminho` com a hora local. Cria a pasta se faltar.
/// Chamadas do processo são serializadas por uma trava interna.
pub fn registrar(caminho: &Path, origem: &str, niveis: &[NivelFalha]) -> io::Result<()> {
    registrar_em(caminho, Local::now().fixed_offset(), origem, niveis)
}

fn registrar_em(
    caminho: &Path,
    instante: DateTime<FixedOffset>,
    origem: &str,
    niveis: &[NivelFalha],
) -> io::Result<()> {
    let texto = formatar_entrada(instante, origem, niveis);
    if let Some(pasta) = caminho.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(pasta)?;
    }

    let _guarda = TRAVA.lock().unwrap_or_else(PoisonError::into_inner);
    let mut arquivo = OpenOptions::new().create(true).append(true).open(caminho)?;
    arquivo.write_all(texto.as_bytes())
}

/// Sanitização completa de um texto antes de gravar: URLs e e-mails, depois tokens longos.
pub fn sanitizar_para_log(texto: &str) -> String {
    mascarar_tokens_longos(&sanitizar(texto))
}

fn sanitizar_origem(origem: &str) -> String {
    let uma_linha = origem
        .split(['\r', '\n'])
        .filter(|parte| !parte.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    sanitizar_para_log(&uma_linha)
}

/// Troca tokens longos por `<token>`, preservando o prefixo de `123456789:` (token do Telegram).
///
/// Porte da regra `RegexTokenLongo` de `App/Paginas/DiagnosticoViewModel.cs`:
/// `\b(?:[a-zA-Z0-9]{20,}|(?=[\w-]*\d)[\w-]{20,}|(?<=:)[\w-]{20,})\b`.
/// A regex do crate `regex` não tem lookaround, então a mesma regra é aplicada à mão:
/// para cada posição, testa as três alternativas nessa ordem, com a mesma fronteira `\b`.
///
/// `\w` e `\d` são aproximados por `char::is_alphanumeric`/`is_numeric` (inclui `_`).
pub fn mascarar_tokens_longos(texto: &str) -> String {
    let caracteres: Vec<char> = texto.chars().collect();
    if caracteres.len() < TAMANHO_MINIMO_TOKEN {
        return texto.to_owned();
    }

    let analise = AnaliseTokens::new(&caracteres);
    let mut saida = String::with_capacity(texto.len());
    let mut posicao = 0;
    while posicao < caracteres.len() {
        match analise.casar_em(posicao) {
            Some(fim) => {
                saida.push_str(TOKEN_MASCARADO);
                posicao = fim;
            }
            None => {
                saida.push(caracteres[posicao]);
                posicao += 1;
            }
        }
    }
    saida
}

fn e_palavra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn e_palavra_ou_hifen(c: char) -> bool {
    e_palavra(c) || c == '-'
}

/// Pré-cálculos sobre os caracteres, para que a varredura seja linear.
/// Índices vão de `0` a `n` (inclusive); `n` é o fim do texto.
struct AnaliseTokens<'a> {
    caracteres: &'a [char],
    /// `fronteira[i]`: há `\b` na posição `i`.
    fronteira: Vec<bool>,
    /// Fim da maior sequência `[a-zA-Z0-9]` que começa em `i`.
    fim_alfanumerico: Vec<usize>,
    /// Fim da maior sequência `[\w-]` que começa em `i`.
    fim_palavra_hifen: Vec<usize>,
    /// Menor `j >= i` com dígito, ou `n`.
    proximo_digito: Vec<usize>,
    /// Maior `e <= i` com `\b`, se existir.
    ultima_fronteira: Vec<Option<usize>>,
}

impl<'a> AnaliseTokens<'a> {
    fn new(caracteres: &'a [char]) -> Self {
        let n = caracteres.len();

        let fronteira: Vec<bool> = (0..=n)
            .map(|i| {
                let antes = i > 0 && e_palavra(caracteres[i - 1]);
                let depois = i < n && e_palavra(caracteres[i]);
                antes != depois
            })
            .collect();

        let mut fim_alfanumerico = vec![n; n + 1];
        let mut fim_palavra_hifen = vec![n; n + 1];
        let mut proximo_digito = vec![n; n + 1];
        for i in (0..n).rev() {
            let c = caracteres[i];
            fim_alfanumerico[i] = if c.is_ascii_alphanumeric() {
                fim_alfanumerico[i + 1]
            } else {
                i
            };
            fim_palavra_hifen[i] = if e_palavra_ou_hifen(c) {
                fim_palavra_hifen[i + 1]
            } else {
                i
            };
            proximo_digito[i] = if c.is_numeric() {
                i
            } else {
                proximo_digito[i + 1]
            };
        }

        let mut ultima_fronteira = vec![None; n + 1];
        for i in 0..=n {
            ultima_fronteira[i] = if fronteira[i] {
                Some(i)
            } else if i > 0 {
                ultima_fronteira[i - 1]
            } else {
                None
            };
        }

        Self {
            caracteres,
            fronteira,
            fim_alfanumerico,
            fim_palavra_hifen,
            proximo_digito,
            ultima_fronteira,
        }
    }

    /// Fim (exclusivo) do token que começa em `inicio`, se a regra casar ali.
    fn casar_em(&self, inicio: usize) -> Option<usize> {
        let n = self.caracteres.len();
        if !self.fronteira[inicio] {
            return None;
        }

        // Alternativa 1: [a-zA-Z0-9]{20,}\b. Só o fim da sequência alfanumérica pode ter \b.
        let fim_alfa = self.fim_alfanumerico[inicio];
        if fim_alfa - inicio >= TAMANHO_MINIMO_TOKEN && self.fronteira[fim_alfa] {
            return Some(fim_alfa);
        }

        // Alternativas 2 e 3 começam com [\w-]{20,}. O fim é a última fronteira dentro da sequência.
        if inicio >= n {
            return None;
        }
        let fim_sequencia = self.fim_palavra_hifen[inicio];
        if fim_sequencia - inicio < TAMANHO_MINIMO_TOKEN {
            return None;
        }
        let fim = self.ultima_fronteira[fim_sequencia]?;
        if fim < inicio + TAMANHO_MINIMO_TOKEN {
            return None;
        }

        // Alternativa 2: (?=[\w-]*\d) — há dígito em algum ponto da sequência.
        if self.proximo_digito[inicio] < fim_sequencia {
            return Some(fim);
        }

        // Alternativa 3: (?<=:) — precedido de dois-pontos.
        if inicio > 0 && self.caracteres[inicio - 1] == ':' {
            return Some(fim);
        }

        None
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;
    use std::io::Read;

    fn instante_fixo() -> DateTime<FixedOffset> {
        FixedOffset::west_opt(3 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 5, 10, 14, 10, 0)
            .unwrap()
    }

    fn pasta_temp() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    fn nivel(tipo: &str, pilha: &str) -> NivelFalha {
        NivelFalha {
            tipo: tipo.to_owned(),
            pilha: Some(pilha.to_owned()),
        }
    }

    /// C#: `DiagnosticoViewModel.RegexTokenLongo` — token do Telegram vira `123456789:<token>`.
    #[test]
    fn mascara_token_do_telegram_mantendo_o_prefixo() {
        assert_eq!(
            mascarar_tokens_longos("123456789:AAF-x_y9Z8w7V6u5T4s3R2q1P0o-n_m-L3k"),
            "123456789:<token>"
        );
    }

    /// Chave de API com prefixo `sk-` e dígitos vira `<token>`.
    #[test]
    fn mascara_chave_com_hifen_e_digitos() {
        assert_eq!(
            mascarar_tokens_longos("sk-proj-Ab3dE5fG7hI9jK1lM3nO5pQ7rS9t"),
            "<token>"
        );
    }

    /// Nome de pasta com hífens e sem dígitos fica como está.
    #[test]
    fn nome_com_hifens_sem_digitos_fica() {
        assert_eq!(
            mascarar_tokens_longos("Central-Colab-Launcher-Projeto-Windows"),
            "Central-Colab-Launcher-Projeto-Windows"
        );
    }

    /// Horas e URLs curtas ficam como estão.
    #[test]
    fn horas_e_url_curta_ficam() {
        assert_eq!(mascarar_tokens_longos("12:34"), "12:34");
        assert_eq!(
            mascarar_tokens_longos("https://exemplo.com/painel"),
            "https://exemplo.com/painel"
        );
    }

    /// Caminho do Windows com nome de projeto de 17 caracteres fica como está.
    #[test]
    fn caminho_windows_com_projeto_curto_fica() {
        assert_eq!(
            mascarar_tokens_longos(r"C:\Users\fulano\projetos\Colab-T3-Launcher"),
            r"C:\Users\fulano\projetos\Colab-T3-Launcher"
        );
    }

    /// Sequência só com letras e números, de 20 ou mais caracteres, vira `<token>` (alternativa 1).
    #[test]
    fn sequencia_alfanumerica_longa_vira_token() {
        assert_eq!(
            mascarar_tokens_longos("chave abcdefghijklmnopqrstuvwxyz fim"),
            "chave <token> fim"
        );
    }

    /// Sequência alfanumérica longa seguida de `-` tem fronteira no hífen: só ela é mascarada.
    #[test]
    fn alfanumerico_longo_antes_de_hifen_mantem_o_sufixo() {
        assert_eq!(
            mascarar_tokens_longos("aaaaaaaaaaaaaaaaaaaaaaaa-bbb"),
            "<token>-bbb"
        );
    }

    /// Sem dígito e sem `:` antes, uma sequência `[\w-]` de 20+ caracteres não é mascarada.
    #[test]
    fn hifenizado_sem_digito_e_sem_dois_pontos_nao_e_mascarado() {
        assert_eq!(
            mascarar_tokens_longos("alpha-beta-gamma-delta-epsilon"),
            "alpha-beta-gamma-delta-epsilon"
        );
    }

    /// Texto vazio ou menor que 20 caracteres volta igual.
    #[test]
    fn texto_curto_volta_igual() {
        assert_eq!(mascarar_tokens_longos(""), "");
        assert_eq!(mascarar_tokens_longos("a1:b2"), "a1:b2");
    }

    /// Casos de fronteira (dígitos, `:`, `_`, `-`, limite de 20) com a saída conferida contra a
    /// regex original do .NET (`RegexTokenLongo`), em comparação diferencial de 20 mil textos.
    #[test]
    fn casos_de_fronteira_conferidos_contra_o_dotnet() {
        let casos = [
            ("_____________________a1___________________", "<token>"),
            ("abcdefghijklmnopqrstu1: x", "<token>: x"),
            (
                "abcdefghijklmnopqrstu:-------------------1",
                "<token>:-------------------1",
            ),
            (":abcdefghijklmnopqrst-u1", ":<token>-u1"),
            (":-abcdefghijklmnopqrst1-", ":-<token>-"),
            ("x:abcdefghijklmnopqrstuvwxy1z", "x:<token>"),
            ("0123456789012345678901234567890", "<token>"),
            ("a0123456789012345678901234567890b", "<token>"),
            (
                "aaaaaaaaaaaaaaaaaaaaaaaa-1234567890123456789",
                "<token><token>",
            ),
            (
                "-----------------------1-----------------",
                "-----------------------1-----------------",
            ),
        ];

        for (entrada, esperado) in casos {
            assert_eq!(
                mascarar_tokens_longos(entrada),
                esperado,
                "entrada={entrada:?}"
            );
        }
    }

    /// Sanitização completa remove URL e e-mail antes de mascarar.
    #[test]
    fn sanitizar_para_log_remove_url_email_e_token() {
        let limpo = sanitizar_para_log(
            "falha em https://api.exemplo.com/v1?x=1 para ana@dominio.com.br com 123456789:AAF-x_y9Z8w7V6u5T4s3R2q1P0o-n_m-L3k",
        );

        assert!(!limpo.contains("https://"), "{limpo}");
        assert!(!limpo.contains("ana@dominio.com.br"), "{limpo}");
        assert!(!limpo.contains("AAF-x_y9"), "{limpo}");
        assert!(limpo.contains("[URL-REMOVIDA]"), "{limpo}");
        assert!(limpo.contains("[EMAIL-REMOVIDO]"), "{limpo}");
        assert!(limpo.contains("123456789:<token>"), "{limpo}");
    }

    #[test]
    fn caminho_padrao_fica_em_central_colab_logs() {
        let base = Path::new("C:\\Users\\fulano\\AppData\\Local");
        let caminho = caminho_padrao(base);

        assert_eq!(
            caminho,
            base.join("CentralColab").join("logs").join("falhas.log")
        );
    }

    #[test]
    fn formato_de_entrada_com_um_nivel_e_pilha() {
        let texto = formatar_entrada(
            instante_fixo(),
            "Telegram.Ponte",
            &[nivel(
                "System.InvalidOperationException",
                "em Exemplo.Metodo()\r\nem Exemplo.Outro()",
            )],
        );

        let esperado = "[2026-05-10T14:10:00.0000000-03:00] origem=Telegram.Ponte\r\n  excecao[0]=System.InvalidOperationException\r\n    em Exemplo.Metodo()\r\n    em Exemplo.Outro()\r\n\r\n";
        assert_eq!(texto, esperado);
    }

    #[test]
    fn sem_pilha_grava_marcador_e_sem_niveis_grava_desconhecida() {
        let sem_pilha = formatar_entrada(
            instante_fixo(),
            "Origem",
            &[NivelFalha {
                tipo: "Tipo".into(),
                pilha: None,
            }],
        );
        assert!(
            sem_pilha.contains("    (sem pilha disponível)\r\n"),
            "{sem_pilha}"
        );

        let sem_niveis = formatar_entrada(instante_fixo(), "Origem", &[]);
        assert!(
            sem_niveis.contains("  excecao=desconhecida\r\n"),
            "{sem_niveis}"
        );
    }

    #[test]
    fn niveis_aninhados_sao_numerados_em_ordem() {
        let texto = formatar_entrada(
            instante_fixo(),
            "Origem",
            &[nivel("Externa", "linha a"), nivel("Interna", "linha b")],
        );

        let posicao_0 = texto.find("excecao[0]=Externa").expect("nível 0");
        let posicao_1 = texto.find("excecao[1]=Interna").expect("nível 1");
        assert!(posicao_0 < posicao_1);
    }

    #[test]
    fn origem_com_quebra_de_linha_vira_uma_linha() {
        let texto = formatar_entrada(instante_fixo(), "linha1\r\nlinha2", &[]);

        assert!(texto.starts_with("[2026-05-10T14:10:00.0000000-03:00] origem=linha1 linha2\r\n"));
    }

    #[test]
    fn entrada_nao_grava_url_email_nem_token_longo() {
        let texto = formatar_entrada(
            instante_fixo(),
            "Origem",
            &[nivel(
                "Tipo",
                "em Metodo(https://x.exemplo.com/?t=1) ana@dominio.com.br sk-proj-Ab3dE5fG7hI9jK1lM3nO5pQ7rS9t",
            )],
        );

        assert!(!texto.contains("https://"), "{texto}");
        assert!(!texto.contains("ana@dominio.com.br"), "{texto}");
        assert!(!texto.contains("sk-proj-"), "{texto}");
    }

    #[test]
    fn registrar_cria_a_pasta_e_acrescenta_linhas() {
        let dir = pasta_temp();
        let caminho = caminho_padrao(dir.path());

        registrar_em(
            &caminho,
            instante_fixo(),
            "primeira",
            &[nivel("A", "pilha a")],
        )
        .expect("primeira");
        registrar_em(&caminho, instante_fixo(), "segunda", &[]).expect("segunda");

        let mut conteudo = String::new();
        fs::File::open(&caminho)
            .expect("arquivo criado")
            .read_to_string(&mut conteudo)
            .expect("ler");
        assert_eq!(conteudo.matches("origem=").count(), 2, "{conteudo}");
        assert!(
            conteudo.find("origem=primeira").unwrap() < conteudo.find("origem=segunda").unwrap()
        );
    }

    #[test]
    fn registrar_com_hora_atual_grava_no_formato_esperado() {
        let dir = pasta_temp();
        let caminho = dir.path().join(NOME_ARQUIVO);

        registrar(&caminho, "Teste", &[nivel("Tipo", "pilha")]).expect("gravar");

        let conteudo = fs::read_to_string(&caminho).expect("ler");
        assert!(conteudo.starts_with('['), "{conteudo}");
        assert!(
            conteudo.contains("] origem=Teste\r\n  excecao[0]=Tipo\r\n    pilha\r\n\r\n"),
            "{conteudo}"
        );
    }

    #[test]
    fn registrar_em_caminho_invalido_devolve_erro() {
        let dir = pasta_temp();
        // Um arquivo no lugar de uma pasta impede a criação do diretório pai.
        let bloqueio = dir.path().join("bloqueio");
        fs::write(&bloqueio, "x").expect("criar bloqueio");

        let resultado = registrar(&bloqueio.join("logs").join(NOME_ARQUIVO), "Origem", &[]);

        assert!(resultado.is_err());
    }
}
