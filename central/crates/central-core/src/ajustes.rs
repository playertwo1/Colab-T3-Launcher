//! Ajustes do usuário em `ajustes.json` (porte de `src/CentralColab.Core/Ajustes`).
//!
//! O formato em disco é o mesmo que o WPF grava (`ArmazenamentoAjustes`):
//! JSON identado com 2 espaços, fim de linha do SO (CRLF no Windows), nomes de
//! campo em `snake_case`, `versao_esquema = 1` e o campo calculado
//! `"IntervaloConsulta": "HH:MM:SS"`, que o C# também grava.
//!
//! Regras de leitura e escrita espelham o C#:
//! - Nomes de campo são casados sem diferenciar maiúsculas/minúsculas.
//! - Campo com tipo errado (ex.: `"raiz_drive": 5`) torna o arquivo corrompido.
//!   `null` em campo não anulável (inteiro, booleano) também é erro; `null` em
//!   campo anulável é aceito. `alertas_consumo: null` vira o padrão.
//! - Arquivo corrompido é renomeado para `ajustes.corrompido-{carimbo}[-n].json`
//!   e o padrão é usado com aviso. Se a renomeação falhar, o arquivo fica no lugar.
//! - Campos desconhecidos são preservados ao regravar (`[JsonExtensionData]` no C#).
//!   Chaves com `senha`, `token`, `secret`, `api_key` etc. são recusadas na escrita.
//!
//! Diferenças de representação, sem efeito no significado dos dados (o WPF lê os dois):
//! - Decimais viram `f64`: `10.50` é regravado como `10.5`, e precisão além de f64 se perde.
//! - Campos desconhecidos são regravados em ordem alfabética (`serde_json` sem
//!   `preserve_order`); no C# seguem a ordem original. Campos conhecidos vêm
//!   primeiro, na ordem do C#, em ambos.
//! - Caracteres não ASCII são gravados como UTF-8 literal; o C# escapa como `\uXXXX`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::arquivo::{self, ErroEscrita};

pub const VERSAO_ESQUEMA_ATUAL: i32 = 1;
pub const INTERVALO_CONSULTA_PADRAO_SEGUNDOS: i32 = 30;
pub const INTERVALO_CONSULTA_MINIMO_SEGUNDOS: i32 = 5;

const PASTA_APP: &str = "CentralColab";
const NOME_ARQUIVO: &str = "ajustes.json";
/// Termos (minúsculas) que não podem aparecer em chaves extras gravadas.
const TERMOS_PROIBIDOS: [&str; 9] = [
    "senha",
    "password",
    "token",
    "secret",
    "segredo",
    "apikey",
    "api_key",
    "credencial",
    "credential",
];
/// Campo calculado que o C# grava e ignora na leitura.
const CHAVE_INTERVALO_CONSULTA: &str = "IntervaloConsulta";
const BOM_UTF8: char = '\u{feff}';

#[cfg(windows)]
const QUEBRA_DE_LINHA: &str = "\r\n";
#[cfg(not(windows))]
const QUEBRA_DE_LINHA: &str = "\n";

/// Ajustes de alertas de consumo (`alertas_consumo`).
#[derive(Debug, Clone, PartialEq)]
pub struct AlertasConsumo {
    /// Padrão `true`, como no código C#. (A tabela do INVENTARIO-WPF diz `false`; o código é a referência.)
    pub ativos: bool,
    pub saldo_minimo: Option<f64>,
    pub taxa_horaria_maxima: Option<f64>,
    pub campos_extras: Map<String, Value>,
}

impl Default for AlertasConsumo {
    fn default() -> Self {
        Self {
            ativos: true,
            saldo_minimo: None,
            taxa_horaria_maxima: None,
            campos_extras: Map::new(),
        }
    }
}

/// Ajustes gerais do usuário (`ajustes.json`, esquema v1).
#[derive(Debug, Clone, PartialEq)]
pub struct AjustesUsuario {
    pub versao_esquema: i32,
    pub raiz_drive: Option<String>,
    pub notebook_opencode: Option<String>,
    pub notebook_midia: Option<String>,
    pub alertas_consumo: AlertasConsumo,
    pub intervalo_consulta_segundos: i32,
    /// Campos desconhecidos, preservados ao regravar.
    pub campos_extras: Map<String, Value>,
}

impl Default for AjustesUsuario {
    fn default() -> Self {
        Self {
            versao_esquema: VERSAO_ESQUEMA_ATUAL,
            raiz_drive: None,
            notebook_opencode: None,
            notebook_midia: None,
            alertas_consumo: AlertasConsumo::default(),
            intervalo_consulta_segundos: INTERVALO_CONSULTA_PADRAO_SEGUNDOS,
            campos_extras: Map::new(),
        }
    }
}

impl AjustesUsuario {
    /// Intervalo efetivo de consulta, nunca abaixo do mínimo (`IntervaloConsulta` no C#).
    pub fn intervalo_consulta(&self) -> Duration {
        let segundos = self
            .intervalo_consulta_segundos
            .max(INTERVALO_CONSULTA_MINIMO_SEGUNDOS);
        Duration::from_secs(u64::from(segundos.unsigned_abs()))
    }
}

/// Resultado de [`ArmazenamentoAjustes::carregar`] (`ResultadoLeituraAjustes` no C#).
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoLeitura {
    pub ajustes: AjustesUsuario,
    pub arquivo_existia: bool,
    pub restaurado_do_padrao: bool,
    pub caminho_backup_corrompido: Option<PathBuf>,
    pub aviso: Option<String>,
}

/// Erros de [`ArmazenamentoAjustes::salvar`].
#[derive(Debug, thiserror::Error)]
pub enum ErroAjustes {
    #[error(
        "O campo '{0}' não é permitido em ajustes.json: senhas e tokens nunca devem ser armazenados."
    )]
    CampoSensivel(String),
    #[error(transparent)]
    Gravacao(#[from] ErroEscrita),
    #[error("não foi possível serializar os ajustes: {0}")]
    Serializacao(#[from] serde_json::Error),
}

type Relogio = Box<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// Lê e grava `ajustes.json` no caminho recebido.
pub struct ArmazenamentoAjustes {
    caminho: PathBuf,
    relogio: Relogio,
}

impl ArmazenamentoAjustes {
    /// Usa exatamente `caminho`. Para o local padrão, combine com [`Self::caminho_padrao`].
    pub fn new(caminho: impl Into<PathBuf>) -> Self {
        Self {
            caminho: caminho.into(),
            relogio: Box::new(Utc::now),
        }
    }

    /// Troca o relógio usado no carimbo do backup de arquivo corrompido (testes).
    #[must_use]
    pub fn com_relogio(
        mut self,
        relogio: impl Fn() -> DateTime<Utc> + Send + Sync + 'static,
    ) -> Self {
        self.relogio = Box::new(relogio);
        self
    }

    /// `{pasta_local_app_data}\CentralColab\ajustes.json`, o mesmo caminho do WPF
    /// (`Environment.SpecialFolder.LocalApplicationData`). A pasta é recebida por
    /// parâmetro para que os testes não toquem no perfil real.
    pub fn caminho_padrao(pasta_local_app_data: &Path) -> PathBuf {
        pasta_local_app_data.join(PASTA_APP).join(NOME_ARQUIVO)
    }

    pub fn caminho(&self) -> &Path {
        &self.caminho
    }

    /// Carrega os ajustes. Ausência de arquivo devolve o padrão sem aviso.
    /// Erro de leitura e arquivo corrompido devolvem o padrão com aviso.
    pub fn carregar(&self) -> ResultadoLeitura {
        if !self.caminho.is_file() {
            return ResultadoLeitura {
                ajustes: AjustesUsuario::default(),
                arquivo_existia: false,
                restaurado_do_padrao: false,
                caminho_backup_corrompido: None,
                aviso: None,
            };
        }

        let bytes = match fs::read(&self.caminho) {
            Ok(bytes) => bytes,
            Err(erro) => {
                return ResultadoLeitura {
                    ajustes: AjustesUsuario::default(),
                    arquivo_existia: true,
                    restaurado_do_padrao: true,
                    caminho_backup_corrompido: None,
                    aviso: Some(format!(
                        "Não foi possível ler ajustes em '{}': {erro}. Usando valores padrão.",
                        self.caminho.display()
                    )),
                };
            }
        };

        // Como `File.ReadAllText(caminho, UTF8)`: tolera BOM e troca bytes inválidos.
        let texto = String::from_utf8_lossy(&bytes);
        let conteudo: &str = &texto;
        let conteudo = conteudo.strip_prefix(BOM_UTF8).unwrap_or(conteudo);

        match interpretar(conteudo) {
            Ok(ajustes) => ResultadoLeitura {
                ajustes: normalizar(ajustes),
                arquivo_existia: true,
                restaurado_do_padrao: false,
                caminho_backup_corrompido: None,
                aviso: None,
            },
            Err(motivo) => {
                let backup = self.preservar_corrompido();
                let aviso = match &backup {
                    None => format!(
                        "Arquivo de ajustes corrompido ({motivo}). Valores padrão foram restaurados."
                    ),
                    Some(destino) => format!(
                        "Arquivo de ajustes corrompido ({motivo}). Cópia preservada em '{}'. Valores padrão foram restaurados.",
                        destino.display()
                    ),
                };
                ResultadoLeitura {
                    ajustes: AjustesUsuario::default(),
                    arquivo_existia: true,
                    restaurado_do_padrao: true,
                    caminho_backup_corrompido: backup,
                    aviso: Some(aviso),
                }
            }
        }
    }

    /// Grava os ajustes de forma atômica. Recusa extras com nomes sensíveis, antes de tocar no disco.
    pub fn salvar(&self, ajustes: &AjustesUsuario) -> Result<(), ErroAjustes> {
        garantir_sem_campos_sensiveis(&ajustes.campos_extras)?;
        garantir_sem_campos_sensiveis(&ajustes.alertas_consumo.campos_extras)?;

        let json = serializar(&normalizar(ajustes.clone()))?;
        arquivo::gravar_texto(&self.caminho, &json)?;
        Ok(())
    }

    /// Renomeia o arquivo corrompido para `ajustes.corrompido-{carimbo}[-n].json`.
    /// Devolve `None` se a renomeação falhar (o arquivo fica no lugar).
    fn preservar_corrompido(&self) -> Option<PathBuf> {
        let diretorio = self.caminho.parent().unwrap_or(Path::new(""));
        let nome_base = self.caminho.file_stem()?.to_string_lossy().into_owned();
        let extensao = self
            .caminho
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let carimbo = (self.relogio)().format("%Y%m%d-%H%M%S%3f").to_string();

        let mut destino = diretorio.join(format!("{nome_base}.corrompido-{carimbo}{extensao}"));
        let mut contador = 1;
        while destino.exists() {
            destino = diretorio.join(format!(
                "{nome_base}.corrompido-{carimbo}-{contador}{extensao}"
            ));
            contador += 1;
        }

        fs::rename(&self.caminho, &destino).ok().map(|()| destino)
    }
}

/// Converte o JSON já validado como objeto em [`AjustesUsuario`].
/// `Err` com o motivo legível quando o arquivo deve ser tratado como corrompido.
fn interpretar(conteudo: &str) -> Result<AjustesUsuario, String> {
    let Value::Object(mut campos) =
        serde_json::from_str::<Value>(conteudo).map_err(|erro| erro.to_string())?
    else {
        return Err("A raiz do arquivo de ajustes precisa ser um objeto JSON.".to_string());
    };

    let mut ajustes = AjustesUsuario {
        versao_esquema: ler_inteiro(
            retirar(&mut campos, "versao_esquema"),
            "versao_esquema",
            VERSAO_ESQUEMA_ATUAL,
        )?,
        raiz_drive: ler_texto(retirar(&mut campos, "raiz_drive"), "raiz_drive")?,
        notebook_opencode: ler_texto(
            retirar(&mut campos, "notebook_opencode"),
            "notebook_opencode",
        )?,
        notebook_midia: ler_texto(retirar(&mut campos, "notebook_midia"), "notebook_midia")?,
        alertas_consumo: ler_alertas(retirar(&mut campos, "alertas_consumo"))?,
        intervalo_consulta_segundos: ler_inteiro(
            retirar(&mut campos, "intervalo_consulta_segundos"),
            "intervalo_consulta_segundos",
            INTERVALO_CONSULTA_PADRAO_SEGUNDOS,
        )?,
        campos_extras: campos,
    };

    // Campo calculado: o C# não o lê. Descartá-lo aqui impede que vire extra e seja regravado.
    ajustes
        .campos_extras
        .retain(|chave, _| !chave.eq_ignore_ascii_case(CHAVE_INTERVALO_CONSULTA));
    Ok(ajustes)
}

/// Remove e devolve a chave casada sem diferenciar maiúsculas/minúsculas.
fn retirar(campos: &mut Map<String, Value>, nome: &str) -> Option<Value> {
    let chave = campos
        .keys()
        .find(|c| c.eq_ignore_ascii_case(nome))?
        .clone();
    campos.remove(&chave)
}

fn formato_invalido(campo: &str, esperado: &str) -> String {
    format!("campo '{campo}' tem formato inválido (esperado {esperado})")
}

fn ler_inteiro(valor: Option<Value>, campo: &str, padrao: i32) -> Result<i32, String> {
    match valor {
        None => Ok(padrao),
        Some(Value::Number(numero)) => numero
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| formato_invalido(campo, "inteiro de 32 bits")),
        Some(_) => Err(formato_invalido(campo, "inteiro")),
    }
}

fn ler_texto(valor: Option<Value>, campo: &str) -> Result<Option<String>, String> {
    match valor {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(texto)) => Ok(Some(texto)),
        Some(_) => Err(formato_invalido(campo, "texto ou null")),
    }
}

fn ler_booleano(valor: Option<Value>, campo: &str, padrao: bool) -> Result<bool, String> {
    match valor {
        None => Ok(padrao),
        Some(Value::Bool(b)) => Ok(b),
        Some(_) => Err(formato_invalido(campo, "verdadeiro ou falso")),
    }
}

fn ler_decimal(valor: Option<Value>, campo: &str) -> Result<Option<f64>, String> {
    match valor {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(numero)) => Ok(numero.as_f64()),
        Some(_) => Err(formato_invalido(campo, "número ou null")),
    }
}

fn ler_alertas(valor: Option<Value>) -> Result<AlertasConsumo, String> {
    const CAMPO: &str = "alertas_consumo";
    match valor {
        // Como no C#: `alertas_consumo: null` vira o objeto padrão.
        None | Some(Value::Null) => Ok(AlertasConsumo::default()),
        Some(Value::Object(mut campos)) => Ok(AlertasConsumo {
            ativos: ler_booleano(
                retirar(&mut campos, "ativos"),
                "alertas_consumo.ativos",
                true,
            )?,
            saldo_minimo: ler_decimal(
                retirar(&mut campos, "saldo_minimo"),
                "alertas_consumo.saldo_minimo",
            )?,
            taxa_horaria_maxima: ler_decimal(
                retirar(&mut campos, "taxa_horaria_maxima"),
                "alertas_consumo.taxa_horaria_maxima",
            )?,
            campos_extras: campos,
        }),
        Some(_) => Err(formato_invalido(CAMPO, "objeto ou null")),
    }
}

fn normalizar(mut ajustes: AjustesUsuario) -> AjustesUsuario {
    if ajustes.intervalo_consulta_segundos < INTERVALO_CONSULTA_MINIMO_SEGUNDOS {
        ajustes.intervalo_consulta_segundos = INTERVALO_CONSULTA_MINIMO_SEGUNDOS;
    }
    ajustes
}

fn garantir_sem_campos_sensiveis(extras: &Map<String, Value>) -> Result<(), ErroAjustes> {
    for chave in extras.keys() {
        let normalizada = chave.to_lowercase();
        if TERMOS_PROIBIDOS
            .iter()
            .any(|termo| normalizada.contains(*termo))
        {
            return Err(ErroAjustes::CampoSensivel(chave.clone()));
        }
    }
    Ok(())
}

/// Ordem de escrita igual à declaração das propriedades do C#; extras por último.
#[derive(Serialize)]
struct AjustesEscrita<'a> {
    versao_esquema: i32,
    raiz_drive: Option<&'a str>,
    notebook_opencode: Option<&'a str>,
    notebook_midia: Option<&'a str>,
    alertas_consumo: AlertasEscrita<'a>,
    intervalo_consulta_segundos: i32,
    #[serde(rename = "IntervaloConsulta")]
    intervalo_consulta: String,
    #[serde(flatten)]
    campos_extras: &'a Map<String, Value>,
}

#[derive(Serialize)]
struct AlertasEscrita<'a> {
    ativos: bool,
    saldo_minimo: Option<f64>,
    taxa_horaria_maxima: Option<f64>,
    #[serde(flatten)]
    campos_extras: &'a Map<String, Value>,
}

fn serializar(ajustes: &AjustesUsuario) -> Result<String, serde_json::Error> {
    let alertas = &ajustes.alertas_consumo;
    let escrita = AjustesEscrita {
        versao_esquema: ajustes.versao_esquema,
        raiz_drive: ajustes.raiz_drive.as_deref(),
        notebook_opencode: ajustes.notebook_opencode.as_deref(),
        notebook_midia: ajustes.notebook_midia.as_deref(),
        alertas_consumo: AlertasEscrita {
            ativos: alertas.ativos,
            saldo_minimo: alertas.saldo_minimo,
            taxa_horaria_maxima: alertas.taxa_horaria_maxima,
            campos_extras: &alertas.campos_extras,
        },
        intervalo_consulta_segundos: ajustes.intervalo_consulta_segundos,
        intervalo_consulta: formatar_intervalo(ajustes.intervalo_consulta().as_secs()),
        campos_extras: &ajustes.campos_extras,
    };
    let json = serde_json::to_string_pretty(&escrita)?;
    Ok(json.replace('\n', QUEBRA_DE_LINHA))
}

/// Formato `TimeSpan.ToString()` do .NET: `HH:MM:SS`, ou `d.HH:MM:SS` a partir de 1 dia.
fn formatar_intervalo(total_segundos: u64) -> String {
    let dias = total_segundos / 86_400;
    let resto = total_segundos % 86_400;
    let (horas, minutos, segundos) = (resto / 3_600, (resto % 3_600) / 60, resto % 60);
    if dias > 0 {
        format!("{dias}.{horas:02}:{minutos:02}:{segundos:02}")
    } else {
        format!("{horas:02}:{minutos:02}:{segundos:02}")
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;
    use tempfile::TempDir;

    /// Entrada sintética: mesmos campos do exemplo do INVENTARIO-WPF 3.1, mais extras futuros.
    const ENTRADA_SINTETICA: &str = r#"{
  "versao_esquema": 1,
  "raiz_drive": "C:\\Usuarios\\EXEMPLO\\Meu Drive",
  "notebook_opencode": "https://colab.research.google.com/drive/EXEMPLO_ID_0001",
  "notebook_midia": "EXEMPLO_ID_0002",
  "alertas_consumo": { "ativos": true, "saldo_minimo": 10.0, "taxa_horaria_maxima": 2.5, "alerta_futuro": "ativado" },
  "intervalo_consulta_segundos": 30,
  "campo_futuro": { "ativo": true, "limite": 7 }
}
"#;

    /// Saída real do `ArmazenamentoAjustes.Salvar` do C# (.NET 10, Windows) para a entrada acima.
    /// Gerada compilando `src/CentralColab.Core/Ajustes/*.cs` sem alterações. Fim de linha LF aqui;
    /// o teste converte para o fim de linha do SO. Sem quebra final, como no C#.
    const SAIDA_CSHARP_ROUNDTRIP: &str = r#"{
  "versao_esquema": 1,
  "raiz_drive": "C:\\Usuarios\\EXEMPLO\\Meu Drive",
  "notebook_opencode": "https://colab.research.google.com/drive/EXEMPLO_ID_0001",
  "notebook_midia": "EXEMPLO_ID_0002",
  "alertas_consumo": {
    "ativos": true,
    "saldo_minimo": 10.0,
    "taxa_horaria_maxima": 2.5,
    "alerta_futuro": "ativado"
  },
  "intervalo_consulta_segundos": 30,
  "IntervaloConsulta": "00:00:30",
  "campo_futuro": {
    "ativo": true,
    "limite": 7
  }
}"#;

    /// Saída real do C# para `AjustesUsuario.Padrao`.
    const SAIDA_CSHARP_PADRAO: &str = r#"{
  "versao_esquema": 1,
  "raiz_drive": null,
  "notebook_opencode": null,
  "notebook_midia": null,
  "alertas_consumo": {
    "ativos": true,
    "saldo_minimo": null,
    "taxa_horaria_maxima": null
  },
  "intervalo_consulta_segundos": 30,
  "IntervaloConsulta": "00:00:30"
}"#;

    fn com_quebras_do_so(texto: &str) -> String {
        texto.replace('\n', QUEBRA_DE_LINHA)
    }

    fn caminho_em(pasta: &TempDir) -> PathBuf {
        pasta.path().join("ajustes.json")
    }

    fn relogio_fixo() -> impl Fn() -> DateTime<Utc> + Send + Sync + 'static {
        || Utc.with_ymd_and_hms(2026, 12, 20, 15, 30, 0).unwrap()
    }

    #[test]
    fn carregar_arquivo_inexistente_retorna_padrao_sem_aviso() {
        let pasta = TempDir::new().unwrap();
        let arm = ArmazenamentoAjustes::new(caminho_em(&pasta));

        let leitura = arm.carregar();

        assert!(!leitura.arquivo_existia);
        assert!(!leitura.restaurado_do_padrao);
        assert_eq!(leitura.aviso, None);
        assert_eq!(leitura.caminho_backup_corrompido, None);
        assert_eq!(
            leitura.ajustes.intervalo_consulta_segundos,
            INTERVALO_CONSULTA_PADRAO_SEGUNDOS
        );
    }

    #[test]
    fn salvar_e_carregar_preserva_todos_campos_e_extras_futuros() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        let arm = ArmazenamentoAjustes::new(&caminho);
        fs::write(
            &caminho,
            r#"{
  "versao_esquema": 3,
  "raiz_drive": "X:\\Meu Drive",
  "notebook_opencode": "1AbCdEfGhIjKlMnOpQr",
  "notebook_midia": "https://colab.research.google.com/drive/9ZyXwVuTsRqPoNmLkJi",
  "alertas_consumo": {
    "ativos": true,
    "saldo_minimo": 12.5,
    "taxa_horaria_maxima": 3.0,
    "alerta_futuro": "ativado"
  },
  "intervalo_consulta_segundos": 45,
  "campo_futuro": { "ativo": true, "limite": 7 }
}"#,
        )
        .unwrap();

        let leitura = arm.carregar();
        assert!(leitura.arquivo_existia);
        assert!(!leitura.restaurado_do_padrao);
        assert_eq!(leitura.ajustes.raiz_drive.as_deref(), Some("X:\\Meu Drive"));
        assert_eq!(
            leitura.ajustes.notebook_opencode.as_deref(),
            Some("1AbCdEfGhIjKlMnOpQr")
        );
        assert_eq!(leitura.ajustes.intervalo_consulta_segundos, 45);

        let mut alterado = leitura.ajustes.clone();
        alterado.raiz_drive = Some("D:\\My Drive".to_string());
        arm.salvar(&alterado).unwrap();

        let gravado: Value = serde_json::from_str(&fs::read_to_string(&caminho).unwrap()).unwrap();
        assert_eq!(gravado["raiz_drive"], "D:\\My Drive");
        assert_eq!(gravado["versao_esquema"], 3);
        assert_eq!(gravado["campo_futuro"]["limite"], 7);
        assert_eq!(gravado["alertas_consumo"]["alerta_futuro"], "ativado");
    }

    #[test]
    fn carregar_ajustes_corrompidos_preserva_backup_e_retorna_padrao_com_aviso() {
        for conteudo in ["{ json quebrado", "[1, 2, 3]"] {
            let pasta = TempDir::new().unwrap();
            let caminho = caminho_em(&pasta);
            fs::write(&caminho, conteudo).unwrap();

            let arm = ArmazenamentoAjustes::new(&caminho).com_relogio(relogio_fixo());
            let leitura = arm.carregar();

            assert!(leitura.arquivo_existia, "{conteudo}");
            assert!(leitura.restaurado_do_padrao, "{conteudo}");
            assert!(leitura.aviso.is_some(), "{conteudo}");
            let backup = leitura
                .caminho_backup_corrompido
                .as_ref()
                .unwrap_or_else(|| panic!("sem backup para {conteudo}"));
            assert_eq!(
                backup.file_name().unwrap().to_string_lossy(),
                "ajustes.corrompido-20261220-153000000.json"
            );
            assert_eq!(fs::read_to_string(backup).unwrap(), conteudo);
            assert!(!caminho.exists(), "{conteudo}");
        }
    }

    #[test]
    fn carregar_corrompido_com_backup_existente_usa_sufixo_numerico() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        fs::write(
            pasta
                .path()
                .join("ajustes.corrompido-20261220-153000000.json"),
            "antigo",
        )
        .unwrap();
        fs::write(&caminho, "{ quebrado").unwrap();

        let leitura = ArmazenamentoAjustes::new(&caminho)
            .com_relogio(relogio_fixo())
            .carregar();

        let backup = leitura.caminho_backup_corrompido.unwrap();
        assert_eq!(
            backup.file_name().unwrap().to_string_lossy(),
            "ajustes.corrompido-20261220-153000000-1.json"
        );
        assert_eq!(fs::read_to_string(backup).unwrap(), "{ quebrado");
    }

    #[test]
    fn tipo_errado_em_campo_torna_arquivo_corrompido() {
        let casos = [
            r#"{"versao_esquema":"3"}"#,
            r#"{"raiz_drive":5}"#,
            r#"{"intervalo_consulta_segundos":30.0}"#,
            r#"{"intervalo_consulta_segundos":null}"#,
            r#"{"intervalo_consulta_segundos":99999999999}"#,
            r#"{"alertas_consumo":{"ativos":null}}"#,
            r#"{"alertas_consumo":{"saldo_minimo":"12.5"}}"#,
            r#"{"alertas_consumo":5}"#,
        ];
        for conteudo in casos {
            let pasta = TempDir::new().unwrap();
            let caminho = caminho_em(&pasta);
            fs::write(&caminho, conteudo).unwrap();

            let leitura = ArmazenamentoAjustes::new(&caminho)
                .com_relogio(relogio_fixo())
                .carregar();

            assert!(leitura.restaurado_do_padrao, "{conteudo}");
            assert!(leitura.caminho_backup_corrompido.is_some(), "{conteudo}");
        }
    }

    #[test]
    fn bom_utf8_e_tolerado_na_leitura() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(br#"{"raiz_drive":"G:\\Meu Drive"}"#);
        fs::write(&caminho, bytes).unwrap();

        let leitura = ArmazenamentoAjustes::new(&caminho).carregar();

        assert!(!leitura.restaurado_do_padrao);
        assert_eq!(leitura.ajustes.raiz_drive.as_deref(), Some("G:\\Meu Drive"));
    }

    #[test]
    fn alertas_nulos_e_campos_ausentes_recebem_padroes() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        fs::write(&caminho, r#"{"alertas_consumo":null}"#).unwrap();

        let leitura = ArmazenamentoAjustes::new(&caminho).carregar();

        assert!(!leitura.restaurado_do_padrao);
        assert_eq!(leitura.ajustes.alertas_consumo, AlertasConsumo::default());
        assert!(leitura.ajustes.alertas_consumo.ativos);
        assert_eq!(leitura.ajustes.intervalo_consulta_segundos, 30);
        assert_eq!(leitura.ajustes.versao_esquema, VERSAO_ESQUEMA_ATUAL);
    }

    #[test]
    fn nomes_de_campo_sao_casados_sem_diferenciar_caixa() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        fs::write(
            &caminho,
            r#"{"Intervalo_Consulta_Segundos":40,"RAIZ_DRIVE":"X"}"#,
        )
        .unwrap();

        let leitura = ArmazenamentoAjustes::new(&caminho).carregar();

        assert_eq!(leitura.ajustes.intervalo_consulta_segundos, 40);
        assert_eq!(leitura.ajustes.raiz_drive.as_deref(), Some("X"));
        assert!(leitura.ajustes.campos_extras.is_empty());
    }

    #[test]
    fn intervalo_abaixo_do_minimo_e_normalizado_na_leitura_e_na_escrita() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        let arm = ArmazenamentoAjustes::new(&caminho);
        fs::write(&caminho, r#"{"intervalo_consulta_segundos":2}"#).unwrap();

        let leitura = arm.carregar();
        assert_eq!(leitura.ajustes.intervalo_consulta_segundos, 5);

        let ajustes = AjustesUsuario {
            intervalo_consulta_segundos: 1,
            ..AjustesUsuario::default()
        };
        arm.salvar(&ajustes).unwrap();

        let gravado: Value = serde_json::from_str(&fs::read_to_string(&caminho).unwrap()).unwrap();
        assert_eq!(gravado["intervalo_consulta_segundos"], 5);
        assert_eq!(gravado["IntervaloConsulta"], "00:00:05");
    }

    #[test]
    fn intervalo_consulta_calculado_e_ignorado_na_leitura_e_regenerado() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        let arm = ArmazenamentoAjustes::new(&caminho);
        // Valor divergente de propósito: o C# ignora e recalcula a partir do intervalo.
        fs::write(
            &caminho,
            r#"{"intervalo_consulta_segundos":45,"IntervaloConsulta":"00:00:30","intervaloconsulta":7}"#,
        )
        .unwrap();

        let leitura = arm.carregar();
        assert!(leitura.ajustes.campos_extras.is_empty());
        arm.salvar(&leitura.ajustes).unwrap();

        let texto = fs::read_to_string(&caminho).unwrap();
        assert!(texto.contains(r#""IntervaloConsulta": "00:00:45""#));
        assert_eq!(texto.matches("IntervaloConsulta").count(), 1);
    }

    #[test]
    fn intervalo_consulta_formata_como_timespan_do_dotnet() {
        assert_eq!(formatar_intervalo(5), "00:00:05");
        assert_eq!(formatar_intervalo(3_725), "01:02:05");
        assert_eq!(formatar_intervalo(86_400), "1.00:00:00");
        assert_eq!(formatar_intervalo(90_061), "1.01:01:01");
    }

    #[test]
    fn salvar_com_campo_extra_sensivel_recusa_sem_gravar() {
        for chave in ["token_colab", "senha", "api_key", "Client_SECRET"] {
            let pasta = TempDir::new().unwrap();
            let caminho = caminho_em(&pasta);
            let arm = ArmazenamentoAjustes::new(&caminho);
            let mut ajustes = AjustesUsuario::default();
            ajustes
                .campos_extras
                .insert(chave.to_string(), Value::String("valor".into()));

            let erro = arm.salvar(&ajustes).unwrap_err();

            assert!(matches!(erro, ErroAjustes::CampoSensivel(ref c) if c.as_str() == chave));
            assert!(!caminho.exists(), "{chave}");
        }
    }

    #[test]
    fn salvar_com_extra_sensivel_em_alertas_recusa() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        let arm = ArmazenamentoAjustes::new(&caminho);
        let mut ajustes = AjustesUsuario::default();
        ajustes
            .alertas_consumo
            .campos_extras
            .insert("minha_credencial".into(), Value::Bool(true));

        assert!(matches!(
            arm.salvar(&ajustes),
            Err(ErroAjustes::CampoSensivel(_))
        ));
        assert!(!caminho.exists());
    }

    #[test]
    fn salvar_com_pasta_bloqueada_retorna_erro_sem_criar_arquivo() {
        let pasta = TempDir::new().unwrap();
        // O "diretório" do arquivo é um arquivo comum: criar a pasta falha.
        let bloqueio = pasta.path().join("bloqueio");
        fs::write(&bloqueio, "x").unwrap();
        let arm = ArmazenamentoAjustes::new(bloqueio.join("ajustes.json"));

        let ajustes = AjustesUsuario {
            raiz_drive: Some("G:\\Meu Drive".to_string()),
            ..AjustesUsuario::default()
        };

        assert!(matches!(
            arm.salvar(&ajustes),
            Err(ErroAjustes::Gravacao(_))
        ));
        assert_eq!(fs::read_to_string(&bloqueio).unwrap(), "x");
    }

    #[test]
    fn compatibilidade_wpf_ida_e_volta_gera_o_mesmo_arquivo_do_csharp() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);
        fs::write(&caminho, ENTRADA_SINTETICA).unwrap();
        let arm = ArmazenamentoAjustes::new(&caminho);

        let leitura = arm.carregar();
        assert!(leitura.arquivo_existia);
        assert!(!leitura.restaurado_do_padrao);
        arm.salvar(&leitura.ajustes).unwrap();

        assert_eq!(
            fs::read_to_string(&caminho).unwrap(),
            com_quebras_do_so(SAIDA_CSHARP_ROUNDTRIP)
        );
    }

    #[test]
    fn padrao_gravado_bate_com_o_csharp() {
        let pasta = TempDir::new().unwrap();
        let caminho = caminho_em(&pasta);

        ArmazenamentoAjustes::new(&caminho)
            .salvar(&AjustesUsuario::default())
            .unwrap();

        assert_eq!(
            fs::read_to_string(&caminho).unwrap(),
            com_quebras_do_so(SAIDA_CSHARP_PADRAO)
        );
    }

    #[test]
    fn caminho_padrao_fica_na_pasta_centralcolab() {
        let base = Path::new("C:\\Users\\EXEMPLO\\AppData\\Local");

        assert_eq!(
            ArmazenamentoAjustes::caminho_padrao(base),
            base.join("CentralColab").join("ajustes.json")
        );
    }
}
