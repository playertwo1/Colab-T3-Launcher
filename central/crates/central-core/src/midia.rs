//! Leitura dos relatórios da VM de mídia (porte de `Core/Midia/LeitorRelatorioMidia.cs`).
//!
//! Só leitura: nunca apaga, move ou reescreve `_relatorio.json` nem `_conversao.jsonl`.
//! Arquivos ausentes, ilegíveis ou acima do limite viram avisos e totais `None`, sem
//! derrubar a leitura. A leitura é síncrona (arquivos de até 50 MiB); a UI deve chamá-la
//! fora da thread principal, como o C# fazia com `async`.
//!
//! Diferenças para o C# (todas pequenas e de mensagem, não de contagem):
//! - Os campos são lidos com correspondência de chave sem diferenciar maiúsculas
//!   (igual ao `PropertyNameCaseInsensitive`), mas o valor é validado por tipo como no
//!   `System.Text.Json`: tipo errado em qualquer campo torna o arquivo (ou a linha) ilegível.
//! - Os textos dos erros de JSON vêm do `serde_json`, não do .NET.
//! - Valores em bytes saem sem separador de milhar nos avisos.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use tokio_util::sync::CancellationToken;

use crate::drive::destinos::{resolver_destino, DestinoDrive};

/// Relatório consolidado do inventário (`_relatorio.json`).
pub const NOME_ARQUIVO_RELATORIO: &str = "_relatorio.json";
/// Registro de conversões, uma linha JSON por tentativa (`_conversao.jsonl`).
pub const NOME_ARQUIVO_CONVERSAO: &str = "_conversao.jsonl";
/// Limite de tamanho de cada arquivo lido (50 MiB), igual ao C#.
pub const LIMITE_TAMANHO_BYTES: u64 = 50 * 1024 * 1024;

const MENSAGEM_DESCONHECIDO: &str = "Desconhecido";

/// A leitura foi cancelada pelo chamador (`OperationCanceledException` no C#).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("leitura do relatório de mídia cancelada")]
pub struct LeituraCancelada;

/// Um item do inventário de `_relatorio.json`. Todos os campos são opcionais, como no C#.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ItemRelatorioMidia {
    pub tipo: Option<String>,
    pub titulo: Option<String>,
    pub ano: Option<i32>,
    pub temporada: Option<i32>,
    pub episodio: Option<i32>,
    pub codec_video: Option<String>,
    pub largura: Option<i32>,
    pub altura: Option<i32>,
    pub tamanho_bytes: Option<i64>,
    pub estado_saida: Option<String>,
    pub tem_legenda_pt_br: Option<bool>,
    pub origem: Option<String>,
    pub destino: Option<String>,
    /// Dois originais apontam para a mesma saída; o motor não converte nenhum dos dois.
    pub colisao_destino: Option<bool>,
}

impl ItemRelatorioMidia {
    /// `estado_saida == "danificada"` (comparação exata, como o C#).
    pub fn saida_danificada(&self) -> bool {
        self.estado_saida.as_deref() == Some("danificada")
    }

    /// Título, senão destino, senão origem, senão "Desconhecido" (ignora vazios e espaços).
    pub fn nome_exibicao(&self) -> &str {
        [
            self.titulo.as_deref(),
            self.destino.as_deref(),
            self.origem.as_deref(),
        ]
        .into_iter()
        .flatten()
        .find(|texto| !texto.trim().is_empty())
        .unwrap_or(MENSAGEM_DESCONHECIDO)
    }

    fn de_objeto(objeto: &Map<String, Value>) -> Result<Self, String> {
        Ok(Self {
            tipo: campo(objeto, "tipo")?,
            titulo: campo(objeto, "titulo")?,
            ano: campo(objeto, "ano")?,
            temporada: campo(objeto, "temporada")?,
            episodio: campo(objeto, "episodio")?,
            codec_video: campo(objeto, "codec_video")?,
            largura: campo(objeto, "largura")?,
            altura: campo(objeto, "altura")?,
            tamanho_bytes: campo(objeto, "tamanho_bytes")?,
            estado_saida: campo(objeto, "estado_saida")?,
            tem_legenda_pt_br: campo(objeto, "tem_legenda_pt_br")?,
            origem: campo(objeto, "origem")?,
            destino: campo(objeto, "destino")?,
            colisao_destino: campo(objeto, "colisao_destino")?,
        })
    }
}

/// Uma linha de `_conversao.jsonl`. `legenda` guarda o objeto cru de `legenda_pt_br`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RegistroConversaoMidia {
    pub ok: Option<bool>,
    pub origem_rel: Option<String>,
    pub destino: Option<String>,
    pub tamanho_antes: Option<i64>,
    pub tamanho_depois: Option<i64>,
    pub economia_bytes: Option<i64>,
    pub economia_pct: Option<f64>,
    pub encoder: Option<String>,
    pub duracao_s: Option<f64>,
    pub erro: Option<String>,
    /// Objeto `{"fonte": ...}` quando há legenda; `None` quando o campo é nulo ou ausente.
    pub legenda: Option<Value>,
    pub timestamp: Option<String>,
}

impl RegistroConversaoMidia {
    /// `Some(true)` se `legenda_pt_br.fonte` é texto; `Some(false)` se existe mas não é texto
    /// (nulo, por exemplo); `None` se não há o objeto ou a chave `fonte`.
    pub fn tem_legenda_pt_br(&self) -> Option<bool> {
        match self.legenda.as_ref() {
            Some(Value::Object(objeto)) => objeto.get("fonte").map(Value::is_string),
            _ => None,
        }
    }

    /// `tamanho_antes - tamanho_depois`, só quando os dois existem.
    pub fn economia_calculada(&self) -> Option<i64> {
        match (self.tamanho_antes, self.tamanho_depois) {
            (Some(antes), Some(depois)) => antes.checked_sub(depois),
            _ => None,
        }
    }

    fn de_objeto(objeto: &Map<String, Value>) -> Result<Self, String> {
        Ok(Self {
            ok: campo(objeto, "ok")?,
            origem_rel: campo(objeto, "origem_rel")?,
            destino: campo(objeto, "destino")?,
            tamanho_antes: campo(objeto, "tamanho_antes")?,
            tamanho_depois: campo(objeto, "tamanho_depois")?,
            economia_bytes: campo(objeto, "economia_bytes")?,
            economia_pct: campo(objeto, "economia_pct")?,
            encoder: campo(objeto, "encoder")?,
            duracao_s: campo(objeto, "duracao_s")?,
            erro: campo(objeto, "erro")?,
            legenda: achar(objeto, "legenda_pt_br")
                .filter(|v| !v.is_null())
                .cloned(),
            timestamp: campo(objeto, "timestamp")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TipoProblemaMidia {
    Falha,
    Conflito,
    SaidaDanificada,
    SemLegendaPtBr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProblemaMidia {
    pub tipo: TipoProblemaMidia,
    pub titulo: String,
    pub detalhe: String,
    pub origem: Option<String>,
    pub destino: Option<String>,
}

impl TipoProblemaMidia {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Falha => "Falha",
            Self::Conflito => "Conflito",
            Self::SaidaDanificada => "Saída danificada",
            Self::SemLegendaPtBr => "Sem legenda pt-BR",
        }
    }
}

/// Resultado completo da leitura. Totais `None` quando a fonte correspondente não foi lida.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultadoRelatorioMidia {
    pub relatorio_existe: bool,
    pub relatorio_ilegivel: bool,
    pub conversao_existe: bool,
    pub conversao_ilegivel: bool,
    pub linhas_ilegiveis: usize,
    pub resumo: Option<Map<String, Value>>,
    pub itens: Vec<ItemRelatorioMidia>,
    pub conversoes: Vec<RegistroConversaoMidia>,
    pub total_convertidos: Option<usize>,
    pub total_falhas: Option<usize>,
    pub total_sem_legenda_pt_br: Option<usize>,
    pub total_conflitos: Option<usize>,
    pub economia_bytes: Option<i64>,
    pub quantidade_com_economia: usize,
    pub problemas: Vec<ProblemaMidia>,
    pub avisos: Vec<String>,
}

impl ResultadoRelatorioMidia {
    fn vazio(avisos: Vec<String>) -> Self {
        Self {
            relatorio_existe: false,
            relatorio_ilegivel: false,
            conversao_existe: false,
            conversao_ilegivel: false,
            linhas_ilegiveis: 0,
            resumo: None,
            itens: Vec::new(),
            conversoes: Vec::new(),
            total_convertidos: None,
            total_falhas: None,
            total_sem_legenda_pt_br: None,
            total_conflitos: None,
            economia_bytes: None,
            quantidade_com_economia: 0,
            problemas: Vec::new(),
            avisos,
        }
    }
}

/// Lê `_relatorio.json` e `_conversao.jsonl` de `<raiz>/midia-av1/estado`, com limite de 50 MiB.
pub fn ler_relatorio(
    raiz_drive: &str,
    cancelamento: &CancellationToken,
) -> Result<ResultadoRelatorioMidia, LeituraCancelada> {
    ler_relatorio_com_limite(raiz_drive, LIMITE_TAMANHO_BYTES, cancelamento)
}

/// Igual a [`ler_relatorio`], com limite de tamanho por arquivo informado pelo chamador.
pub fn ler_relatorio_com_limite(
    raiz_drive: &str,
    limite_bytes: u64,
    cancelamento: &CancellationToken,
) -> Result<ResultadoRelatorioMidia, LeituraCancelada> {
    let mut avisos = Vec::new();
    let Some(pasta) =
        resolver_destino(Path::new(raiz_drive), DestinoDrive::MidiaEstado).caminho_completo
    else {
        return Ok(ResultadoRelatorioMidia::vazio(avisos));
    };

    if cancelamento.is_cancelled() {
        return Err(LeituraCancelada);
    }
    let caminho_relatorio = pasta.join(NOME_ARQUIVO_RELATORIO);
    let caminho_conversao = pasta.join(NOME_ARQUIVO_CONVERSAO);

    let (relatorio_existe, relatorio_ilegivel, relatorio) =
        ler_relatorio_arquivo(&caminho_relatorio, limite_bytes, &mut avisos);
    let (conversao_existe, conversao_ilegivel, linhas_ilegiveis, conversoes) =
        ler_conversao_arquivo(&caminho_conversao, limite_bytes, cancelamento, &mut avisos)?;

    let (resumo, itens) = match relatorio {
        Some(bruto) => (bruto.resumo, bruto.itens),
        None => (None, Vec::new()),
    };

    // A conversão é mais nova que o inventário: se ela trouxe a legenda, o item deixou de ser pendência.
    let legenda_por_destino: HashMap<String, bool> = conversoes
        .iter()
        .filter_map(|c| {
            let legenda = c.tem_legenda_pt_br()?;
            let chave = chave_destino(c.destino.as_deref()?)?;
            Some((chave, legenda))
        })
        .collect();

    let mut destinos_sem_legenda: HashSet<String> = HashSet::new();
    let mut problemas = Vec::new();
    let mut conflitos = 0usize;
    let mut sem_legenda = 0usize;

    for item in &itens {
        if item.saida_danificada() {
            problemas.push(ProblemaMidia {
                tipo: TipoProblemaMidia::SaidaDanificada,
                titulo: item.nome_exibicao().to_owned(),
                detalhe:
                    "A saída existente não passou na conferência. O original não foi alterado."
                        .to_owned(),
                origem: item.origem.clone(),
                destino: item.destino.clone(),
            });
        }

        if item.colisao_destino == Some(true) {
            conflitos += 1;
            problemas.push(ProblemaMidia {
                tipo: TipoProblemaMidia::Conflito,
                titulo: item.nome_exibicao().to_owned(),
                detalhe: "Mais de um original leva à mesma saída. Nenhum deles será convertido até você escolher."
                    .to_owned(),
                origem: item.origem.clone(),
                destino: item.destino.clone(),
            });
        }

        let legenda_na_conversao = item
            .destino
            .as_deref()
            .and_then(chave_destino)
            .and_then(|chave| legenda_por_destino.get(&chave).copied())
            .unwrap_or(false);

        if item.tem_legenda_pt_br == Some(false) && !legenda_na_conversao {
            sem_legenda += 1;
            if let Some(chave) = item.destino.as_deref().and_then(chave_destino) {
                destinos_sem_legenda.insert(chave);
            }
            problemas.push(ProblemaMidia {
                tipo: TipoProblemaMidia::SemLegendaPtBr,
                titulo: item.nome_exibicao().to_owned(),
                detalhe: "Legenda pt-BR ausente no relatório.".to_owned(),
                origem: item.origem.clone(),
                destino: item.destino.clone(),
            });
        }
    }

    let mut convertidos = 0usize;
    let mut falhas = 0usize;
    let mut economia_bytes: Option<i64> = None;
    let mut quantidade_com_economia = 0usize;

    for conv in &conversoes {
        if conv.ok == Some(true) {
            convertidos += 1;
        } else if conv.ok == Some(false) {
            falhas += 1;
            let titulo = texto_nao_vazio(conv.destino.as_deref())
                .or_else(|| texto_nao_vazio(conv.origem_rel.as_deref()))
                .unwrap_or(MENSAGEM_DESCONHECIDO)
                .to_owned();
            let motivo = texto_nao_vazio(conv.erro.as_deref())
                .map(str::trim)
                .unwrap_or(MENSAGEM_DESCONHECIDO);
            problemas.push(ProblemaMidia {
                tipo: TipoProblemaMidia::Falha,
                titulo,
                detalhe: format!("Motivo: {motivo}"),
                origem: conv.origem_rel.clone(),
                destino: conv.destino.clone(),
            });
        }

        if conv.ok == Some(true) && conv.tem_legenda_pt_br() == Some(false) {
            let chave_exibicao = texto_nao_vazio(conv.destino.as_deref()).map(str::trim);
            let contar = match chave_exibicao {
                None => true,
                Some(destino) => {
                    chave_destino(destino).is_some_and(|chave| destinos_sem_legenda.insert(chave))
                }
            };
            if contar {
                sem_legenda += 1;
                let titulo = chave_exibicao
                    .or_else(|| texto_nao_vazio(conv.origem_rel.as_deref()))
                    .unwrap_or(MENSAGEM_DESCONHECIDO)
                    .to_owned();
                problemas.push(ProblemaMidia {
                    tipo: TipoProblemaMidia::SemLegendaPtBr,
                    titulo,
                    detalhe: "Legenda pt-BR ausente na conversão.".to_owned(),
                    origem: conv.origem_rel.clone(),
                    destino: conv.destino.clone(),
                });
            }
        }

        if let Some(economia) = conv.economia_calculada() {
            economia_bytes = Some(economia_bytes.unwrap_or(0).wrapping_add(economia));
            quantidade_com_economia += 1;
        }
    }

    let fonte_relatorio = relatorio_existe && !relatorio_ilegivel;
    let fonte_conversao = conversao_existe && !conversao_ilegivel;
    let fonte_legenda = fonte_relatorio || fonte_conversao;

    Ok(ResultadoRelatorioMidia {
        relatorio_existe,
        relatorio_ilegivel,
        conversao_existe,
        conversao_ilegivel,
        linhas_ilegiveis,
        resumo,
        itens,
        conversoes,
        total_convertidos: fonte_conversao.then_some(convertidos),
        total_falhas: fonte_conversao.then_some(falhas),
        total_sem_legenda_pt_br: fonte_legenda.then_some(sem_legenda),
        total_conflitos: fonte_relatorio.then_some(conflitos),
        economia_bytes: if fonte_conversao {
            economia_bytes
        } else {
            None
        },
        quantidade_com_economia,
        problemas,
        avisos,
    })
}

/// Conteúdo já validado de `_relatorio.json`.
struct RelatorioBruto {
    resumo: Option<Map<String, Value>>,
    itens: Vec<ItemRelatorioMidia>,
}

/// Devolve (existe, ilegível, conteúdo). Nunca escreve nem apaga o arquivo.
fn ler_relatorio_arquivo(
    caminho: &Path,
    limite_bytes: u64,
    avisos: &mut Vec<String>,
) -> (bool, bool, Option<RelatorioBruto>) {
    if !caminho.is_file() {
        return (false, false, None);
    }

    let texto = match ler_texto_limitado(caminho, limite_bytes, NOME_ARQUIVO_RELATORIO, avisos) {
        Ok(texto) => texto,
        Err(()) => return (true, true, None),
    };

    match interpretar_relatorio(&texto) {
        Ok(Some(relatorio)) => (true, false, Some(relatorio)),
        Ok(None) => {
            avisos.push(format!(
                "O arquivo {NOME_ARQUIVO_RELATORIO} está vazio ou inválido."
            ));
            (true, true, None)
        }
        Err(erro) => {
            avisos.push(format!("Não consegui ler {NOME_ARQUIVO_RELATORIO}: {erro}"));
            (true, true, None)
        }
    }
}

/// `Ok(None)` para JSON `null`; `Err` para JSON inválido ou com tipos errados.
fn interpretar_relatorio(texto: &str) -> Result<Option<RelatorioBruto>, String> {
    let valor: Value = serde_json::from_str(texto).map_err(|erro| erro.to_string())?;
    let objeto = match valor {
        Value::Null => return Ok(None),
        Value::Object(objeto) => objeto,
        _ => return Err("o conteúdo raiz precisa ser um objeto JSON".to_owned()),
    };

    let resumo = match achar(&objeto, "resumo") {
        None | Some(Value::Null) => None,
        Some(Value::Object(resumo)) => Some(resumo.clone()),
        Some(_) => return Err("o campo 'resumo' precisa ser um objeto".to_owned()),
    };

    let itens = match achar(&objeto, "itens") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(itens)) => {
            let mut lidos = Vec::with_capacity(itens.len());
            for item in itens {
                match item {
                    Value::Null => {}
                    Value::Object(objeto_item) => {
                        lidos.push(ItemRelatorioMidia::de_objeto(objeto_item)?)
                    }
                    _ => return Err("cada item de 'itens' precisa ser um objeto".to_owned()),
                }
            }
            lidos
        }
        Some(_) => return Err("o campo 'itens' precisa ser uma lista".to_owned()),
    };

    Ok(Some(RelatorioBruto { resumo, itens }))
}

/// Devolve (existe, ilegível, linhas ilegíveis, registros). Uma linha inválida não invalida as outras.
fn ler_conversao_arquivo(
    caminho: &Path,
    limite_bytes: u64,
    cancelamento: &CancellationToken,
    avisos: &mut Vec<String>,
) -> Result<(bool, bool, usize, Vec<RegistroConversaoMidia>), LeituraCancelada> {
    if !caminho.is_file() {
        return Ok((false, false, 0, Vec::new()));
    }

    let texto = match ler_texto_limitado(caminho, limite_bytes, NOME_ARQUIVO_CONVERSAO, avisos) {
        Ok(texto) => texto,
        Err(()) => return Ok((true, true, 0, Vec::new())),
    };

    let mut indice_por_destino: HashMap<String, usize> = HashMap::new();
    let mut registros: Vec<RegistroConversaoMidia> = Vec::new();
    let mut ilegiveis = 0usize;

    for linha in texto.split(['\r', '\n']) {
        if cancelamento.is_cancelled() {
            return Err(LeituraCancelada);
        }
        if linha.trim().is_empty() {
            continue;
        }

        let registro = match ler_registro_conversao(linha) {
            Ok(Some(registro)) => registro,
            Ok(None) | Err(_) => {
                ilegiveis += 1;
                continue;
            }
        };

        // Repetição do mesmo destino: vale o último registro, na posição do primeiro.
        match registro.destino.as_deref().and_then(chave_destino) {
            Some(chave) => match indice_por_destino.get(&chave) {
                Some(&indice) => registros[indice] = registro,
                None => {
                    indice_por_destino.insert(chave, registros.len());
                    registros.push(registro);
                }
            },
            None => registros.push(registro),
        }
    }

    Ok((true, false, ilegiveis, registros))
}

/// `Ok(None)` para linha `null`; `Err` para JSON inválido, truncado ou com tipos errados.
fn ler_registro_conversao(linha: &str) -> Result<Option<RegistroConversaoMidia>, String> {
    let valor: Value = serde_json::from_str(linha).map_err(|erro| erro.to_string())?;
    match valor {
        Value::Null => Ok(None),
        Value::Object(objeto) => RegistroConversaoMidia::de_objeto(&objeto).map(Some),
        _ => Err("a linha precisa ser um objeto JSON".to_owned()),
    }
}

/// Lê o arquivo inteiro como texto UTF-8 (BOM removido), recusando arquivos acima do limite.
/// Em falha registra o aviso e devolve `Err(())`.
fn ler_texto_limitado(
    caminho: &Path,
    limite_bytes: u64,
    nome: &str,
    avisos: &mut Vec<String>,
) -> Result<String, ()> {
    let tamanho = match fs::metadata(caminho) {
        Ok(metadados) => metadados.len(),
        Err(erro) => {
            avisos.push(format!("Não consegui ler {nome}: {erro}"));
            return Err(());
        }
    };
    if tamanho > limite_bytes {
        avisos.push(format!(
            "O arquivo {nome} passa do limite de {} e foi ignorado.",
            formatar_limite(limite_bytes)
        ));
        return Err(());
    }

    match fs::read(caminho) {
        Ok(bytes) => {
            let texto = String::from_utf8_lossy(&bytes);
            Ok(texto.strip_prefix('\u{feff}').unwrap_or(&texto).to_owned())
        }
        Err(erro) => {
            avisos.push(format!("Não consegui ler {nome}: {erro}"));
            Err(())
        }
    }
}

/// Chave de comparação de destinos: sem espaços nas pontas e sem diferença de maiúsculas.
/// `None` quando o texto é vazio ou só tem espaços.
fn chave_destino(destino: &str) -> Option<String> {
    let aparado = destino.trim();
    (!aparado.is_empty()).then(|| aparado.to_lowercase())
}

fn texto_nao_vazio(texto: Option<&str>) -> Option<&str> {
    texto.filter(|t| !t.trim().is_empty())
}

/// Procura a chave sem diferenciar maiúsculas. Se houver duplicatas, vale a última (como o .NET).
fn achar<'a>(objeto: &'a Map<String, Value>, nome: &str) -> Option<&'a Value> {
    objeto
        .iter()
        .rev()
        .find(|(chave, _)| chave.eq_ignore_ascii_case(nome))
        .map(|(_, valor)| valor)
}

/// Campo opcional: ausente ou `null` vira `None`; tipo errado vira erro (como `JsonException`).
fn campo<T: DeserializeOwned>(
    objeto: &Map<String, Value>,
    nome: &str,
) -> Result<Option<T>, String> {
    match achar(objeto, nome) {
        None | Some(Value::Null) => Ok(None),
        Some(valor) => T::deserialize(valor)
            .map(Some)
            .map_err(|erro| format!("campo '{nome}' inválido: {erro}")),
    }
}

fn formatar_limite(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    if bytes >= MIB {
        format!("{:.0} MB", bytes as f64 / MIB as f64)
    } else {
        format!("{bytes} bytes")
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    /// Raiz temporária com `midia-av1/estado` criada sob demanda.
    struct Raiz {
        _dir: tempfile::TempDir,
        caminho: String,
        estado: PathBuf,
    }

    impl Raiz {
        fn nova() -> Self {
            let dir = tempfile::tempdir().expect("tempdir");
            let caminho = dir.path().to_string_lossy().into_owned();
            let estado = dir.path().join("midia-av1").join("estado");
            Self {
                _dir: dir,
                caminho,
                estado,
            }
        }

        fn pasta_estado(&self) -> &Path {
            fs::create_dir_all(&self.estado).expect("criar estado");
            &self.estado
        }

        fn escrever(&self, nome: &str, conteudo: &str) {
            fs::write(self.pasta_estado().join(nome), conteudo).expect("escrever");
        }

        fn ler(&self, limite: u64) -> ResultadoRelatorioMidia {
            ler_relatorio_com_limite(&self.caminho, limite, &CancellationToken::new())
                .expect("leitura")
        }
    }

    /// C#: `LeitorRelatorioMidiaTestes.ArquivosAusentes_RetornaTotaisNulosSemFalhar`.
    #[test]
    fn arquivos_ausentes_retorna_totais_nulos_sem_falhar() {
        let raiz = Raiz::nova();

        let resultado = ler_relatorio(&raiz.caminho, &CancellationToken::new()).expect("leitura");

        assert!(!resultado.relatorio_existe);
        assert!(!resultado.conversao_existe);
        assert_eq!(resultado.total_convertidos, None);
        assert_eq!(resultado.total_falhas, None);
        assert_eq!(resultado.total_sem_legenda_pt_br, None);
        assert_eq!(resultado.total_conflitos, None);
        assert_eq!(resultado.economia_bytes, None);
        assert!(resultado.problemas.is_empty());
    }

    /// C#: `LeitorRelatorioMidiaTestes.JsonlTruncado_IgnoraUltimaLinhaEContaComoIlegivel`.
    #[test]
    fn jsonl_truncado_ignora_ultima_linha_e_conta_como_ilegivel() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            &[
                r#"{"ok":true,"origem_rel":"a.mkv","destino":"a.av1.mkv","tamanho_antes":1000,"tamanho_depois":400,"legenda_pt_br":{"fonte":"existente"}}"#,
                r#"{"ok":false,"origem_rel":"b.mkv","destino":"b.av1.mkv","erro":"ffmpeg falhou","legenda_pt_br":{"fonte":null}}"#,
                r#"{"ok":true,"origem_rel":"c.mkv","desti"#,
            ]
            .join("\n"),
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert!(resultado.conversao_existe);
        assert!(!resultado.conversao_ilegivel);
        assert_eq!(resultado.linhas_ilegiveis, 1);
        assert_eq!(resultado.total_convertidos, Some(1));
        assert_eq!(resultado.total_falhas, Some(1));
        assert_eq!(resultado.total_sem_legenda_pt_br, Some(0));
        assert_eq!(resultado.economia_bytes, Some(600));
        assert_eq!(resultado.quantidade_com_economia, 1);
        assert!(resultado.problemas.iter().any(|p| {
            p.tipo == TipoProblemaMidia::Falha && p.detalhe.contains("ffmpeg falhou")
        }));
    }

    /// C#: `LeitorRelatorioMidiaTestes.RepeticaoMesmoDestino_ValeAUltima`.
    #[test]
    fn repeticao_mesmo_destino_vale_a_ultima() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            &[
                r#"{"ok":false,"origem_rel":"filme.mkv","destino":"filme.av1.mkv","erro":"timeout","tamanho_antes":2000,"tamanho_depois":null}"#,
                r#"{"ok":true,"origem_rel":"filme.mkv","destino":"filme.av1.mkv","tamanho_antes":2000,"tamanho_depois":800,"legenda_pt_br":{"fonte":"existente"}}"#,
            ]
            .join("\n"),
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert_eq!(resultado.conversoes.len(), 1);
        assert_eq!(resultado.total_convertidos, Some(1));
        assert_eq!(resultado.total_falhas, Some(0));
        assert_eq!(resultado.economia_bytes, Some(1200));
        assert_eq!(resultado.quantidade_com_economia, 1);
        assert!(!resultado
            .problemas
            .iter()
            .any(|p| p.tipo == TipoProblemaMidia::Falha));
    }

    /// C#: `LeitorRelatorioMidiaTestes.CamposNulos_PermanecemDesconhecidosEEconomiaSoSomaComAmbosTamanhos`.
    #[test]
    fn campos_nulos_permanecem_desconhecidos_e_economia_so_soma_com_ambos_tamanhos() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_RELATORIO,
            r#"{
              "resumo": { "total": null },
              "itens": [
                { "tipo": null, "titulo": null, "ano": null, "temporada": null, "episodio": null, "codec_video": null, "largura": null, "altura": null, "tamanho_bytes": null, "estado_saida": null, "tem_legenda_pt_br": null, "origem": "o.mkv", "destino": "d.mkv" }
              ]
            }"#,
        );
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            &[
                r#"{"ok":true,"destino":"d1.mkv","tamanho_antes":1000,"tamanho_depois":null,"legenda_pt_br":null}"#,
                r#"{"ok":null,"destino":"d2.mkv","tamanho_antes":null,"tamanho_depois":500,"legenda_pt_br":null}"#,
            ]
            .join("\n"),
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert_eq!(resultado.itens.len(), 1);
        assert_eq!(resultado.itens[0].titulo, None);
        assert_eq!(resultado.itens[0].tamanho_bytes, None);
        assert_eq!(resultado.itens[0].tem_legenda_pt_br, None);
        assert_eq!(resultado.economia_bytes, None);
        assert_eq!(resultado.quantidade_com_economia, 0);
        assert_eq!(resultado.total_sem_legenda_pt_br, Some(0));
        assert_eq!(resultado.total_conflitos, Some(0));
    }

    /// C#: `LeitorRelatorioMidiaTestes.ConflitosESemLegenda_SaoContadosEListados`.
    #[test]
    fn conflitos_e_sem_legenda_sao_contados_e_listados() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_RELATORIO,
            r#"{
              "resumo": {},
              "itens": [
                { "titulo": "Filme A", "estado_saida": "danificada", "colisao_destino": true, "tem_legenda_pt_br": false, "origem": "a.mkv", "destino": "a.av1.mkv" },
                { "titulo": "Filme B", "estado_saida": "valida", "colisao_destino": false, "tem_legenda_pt_br": true, "origem": "b.mkv", "destino": "b.av1.mkv" }
              ]
            }"#,
        );
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            r#"{"ok":true,"destino":"a.av1.mkv","tamanho_antes":500,"tamanho_depois":250,"legenda_pt_br":{"fonte":null}}"#,
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert_eq!(resultado.total_conflitos, Some(1));
        assert_eq!(resultado.total_sem_legenda_pt_br, Some(1));
        assert_eq!(resultado.economia_bytes, Some(250));
        assert!(resultado
            .problemas
            .iter()
            .any(|p| p.tipo == TipoProblemaMidia::Conflito));
        assert!(resultado
            .problemas
            .iter()
            .any(|p| p.tipo == TipoProblemaMidia::SaidaDanificada));
        assert!(resultado
            .problemas
            .iter()
            .any(|p| p.tipo == TipoProblemaMidia::SemLegendaPtBr));
    }

    /// C#: `LeitorRelatorioMidiaTestes.Legenda_obtida_na_conversao_tira_o_item_da_pendencia`.
    #[test]
    fn legenda_obtida_na_conversao_tira_o_item_da_pendencia() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_RELATORIO,
            r#"{"resumo":{},"itens":[{"titulo":"Filme","tem_legenda_pt_br":false,"origem":"f.mkv","destino":"f.av1.mkv"}]}"#,
        );
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            r#"{"ok":true,"destino":"f.av1.mkv","legenda_pt_br":{"fonte":"traducao","idioma_origem":"en"}}"#,
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert_eq!(resultado.linhas_ilegiveis, 0);
        assert_eq!(resultado.total_convertidos, Some(1));
        assert_eq!(resultado.total_sem_legenda_pt_br, Some(0));
        assert!(resultado.problemas.is_empty());
    }

    /// C#: `LeitorRelatorioMidiaTestes.ArquivoAcimaDoLimite_EhIgnoradoComAviso`.
    #[test]
    fn arquivo_acima_do_limite_e_ignorado_com_aviso() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            r#"{"ok":true,"destino":"grande.mkv","tamanho_antes":1000,"tamanho_depois":500}"#,
        );

        let resultado = raiz.ler(10);

        assert!(resultado.conversao_existe);
        assert!(resultado.conversao_ilegivel);
        assert_eq!(resultado.total_convertidos, None);
        assert!(!resultado.avisos.is_empty());
    }

    /// Complemento (sem análogo C#): caminho sem `midia-av1/estado` e raiz vazia devolvem vazio.
    #[test]
    fn raiz_vazia_devolve_resultado_vazio() {
        let resultado = ler_relatorio("", &CancellationToken::new()).expect("leitura");
        assert!(!resultado.relatorio_existe);
        assert!(resultado.avisos.is_empty());
    }

    /// Complemento: JSON `null` no relatório vira aviso de "vazio ou inválido", como no C#.
    #[test]
    fn relatorio_null_vira_aviso_de_invalido() {
        let raiz = Raiz::nova();
        raiz.escrever(NOME_ARQUIVO_RELATORIO, "null");

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert!(resultado.relatorio_existe);
        assert!(resultado.relatorio_ilegivel);
        assert_eq!(resultado.total_conflitos, None);
        assert!(resultado
            .avisos
            .iter()
            .any(|a| a.contains("vazio ou inválido")));
    }

    /// Complemento: a chave aceita qualquer caixa (`PropertyNameCaseInsensitive`).
    #[test]
    fn chaves_aceitam_qualquer_caixa() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_RELATORIO,
            r#"{"ITENS":[{"Titulo":"Filme","COLISAO_DESTINO":true}]}"#,
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert_eq!(resultado.itens.len(), 1);
        assert_eq!(resultado.itens[0].titulo.as_deref(), Some("Filme"));
        assert_eq!(resultado.total_conflitos, Some(1));
    }

    /// Complemento: tipo errado em um campo torna o relatório inteiro ilegível (como `JsonException`).
    #[test]
    fn tipo_errado_torna_relatorio_ilegivel() {
        let raiz = Raiz::nova();
        raiz.escrever(NOME_ARQUIVO_RELATORIO, r#"{"itens":[{"ano":"2024"}]}"#);

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert!(resultado.relatorio_ilegivel);
        assert!(resultado.itens.is_empty());
        assert_eq!(resultado.total_conflitos, None);
    }

    /// Complemento: BOM no início do arquivo não impede a leitura.
    #[test]
    fn bom_no_inicio_do_arquivo_e_ignorado() {
        let raiz = Raiz::nova();
        raiz.escrever(
            NOME_ARQUIVO_CONVERSAO,
            &format!("\u{feff}{}", r#"{"ok":true,"destino":"x.mkv"}"#),
        );

        let resultado = raiz.ler(LIMITE_TAMANHO_BYTES);

        assert_eq!(resultado.linhas_ilegiveis, 0);
        assert_eq!(resultado.total_convertidos, Some(1));
    }

    /// Complemento: o cancelamento interrompe a leitura da conversão.
    #[test]
    fn cancelamento_interrompe_a_leitura() {
        let raiz = Raiz::nova();
        raiz.escrever(NOME_ARQUIVO_CONVERSAO, r#"{"ok":true,"destino":"x.mkv"}"#);
        let cancelamento = CancellationToken::new();
        cancelamento.cancel();

        let resultado = ler_relatorio(&raiz.caminho, &cancelamento);

        assert_eq!(resultado, Err(LeituraCancelada));
    }

    /// Complemento: os arquivos de origem não são alterados pela leitura.
    #[test]
    fn leitura_nao_altera_os_arquivos() {
        let raiz = Raiz::nova();
        let conteudo = r#"{"ok":false,"destino":"y.mkv","erro":"x"}"#;
        raiz.escrever(NOME_ARQUIVO_CONVERSAO, conteudo);

        let _ = raiz.ler(LIMITE_TAMANHO_BYTES);

        let depois = fs::read_to_string(raiz.pasta_estado().join(NOME_ARQUIVO_CONVERSAO))
            .expect("arquivo continua existindo");
        assert_eq!(depois, conteudo);
    }
}
