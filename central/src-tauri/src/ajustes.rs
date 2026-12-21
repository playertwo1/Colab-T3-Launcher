//! Comandos `ajustes_carregar` e `ajustes_salvar`: ajustes do usuário em `ajustes.json`.
//!
//! A validação dos campos segue o `ConfiguracoesViewModel.SalvarConfiguracoes` do WPF:
//! números em pt-BR (vírgula decimal), URLs de notebook pelo `ValidadorUrlNotebook`,
//! intervalo mínimo de 5 segundos. A gravação é atômica e feita pelo core. Se ela falhar,
//! nada muda em memória e a interface mantém o que a pessoa digitou.

use central_core::ajustes::{
    AjustesUsuario, AlertasConsumo, ErroAjustes, INTERVALO_CONSULTA_MINIMO_SEGUNDOS,
};
use central_core::analisadores::sessoes::ValidadorUrlNotebook;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::consumo::VERSAO_CONTRATO;
use crate::estado::{bloquear, EstadoApp};

const MENSAGEM_CORRIJA: &str = "Corrija os campos destacados antes de salvar.";
const MENSAGEM_FALHA_GRAVAR: &str =
    "Não consegui salvar os ajustes neste computador. Os valores anteriores continuam valendo.";
const MENSAGEM_NOTEBOOK_PADRAO: &str = "URL ou ID do notebook inválido.";

/// Campos enviados pela interface. Números chegam como texto, do jeito que a pessoa digitou,
/// e são convertidos e validados aqui.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntradaAjustes {
    pub notebook_opencode: String,
    pub notebook_midia: String,
    pub alertas_ativos: bool,
    pub saldo_minimo: String,
    pub taxa_horaria_maxima: String,
    pub intervalo_consulta_segundos: String,
}

/// Mensagem por campo, só para os campos que falharam.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CamposInvalidos {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notebook_opencode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notebook_midia: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saldo_minimo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taxa_horaria_maxima: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intervalo_consulta_segundos: Option<String>,
}

impl CamposInvalidos {
    fn esta_vazio(&self) -> bool {
        *self == Self::default()
    }
}

/// Valores já convertidos e validados, prontos para virar `AjustesUsuario`.
#[derive(Debug, Clone, PartialEq)]
pub struct ValoresAjustes {
    pub notebook_opencode: Option<String>,
    pub notebook_midia: Option<String>,
    pub alertas_ativos: bool,
    pub saldo_minimo: Option<f64>,
    pub taxa_horaria_maxima: Option<f64>,
    pub intervalo_consulta_segundos: i32,
}

/// Ajustes como a interface os recebe. Nomes e tipos espelham `AjustesUsuario`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AjustesDto {
    pub notebook_opencode: Option<String>,
    pub notebook_midia: Option<String>,
    pub alertas_ativos: bool,
    pub saldo_minimo: Option<f64>,
    pub taxa_horaria_maxima: Option<f64>,
    pub intervalo_consulta_segundos: i32,
}

/// Resposta de `ajustes_carregar` e de `ajustes_salvar`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RespostaAjustes {
    pub versao_contrato: u8,
    pub ajustes: AjustesDto,
    /// Aviso da leitura inicial (ex.: arquivo corrompido restaurado com os padrões).
    pub aviso_leitura: Option<String>,
    pub caminho_ajustes: String,
    pub caminho_historico_consumo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CodigoErroAjustes {
    /// Algum campo não passou na validação. Vem com `campos`.
    Validacao,
    /// O arquivo já tem um campo com nome sensível (senha, token...). Recusado sem gravar.
    CampoSensivel,
    /// Falha ao gravar `ajustes.json`.
    Gravacao,
}

/// Erro de `ajustes_salvar`. A interface mostra `mensagem` e marca os `campos`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErroAjustesComando {
    pub codigo: CodigoErroAjustes,
    pub mensagem: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campos: Option<CamposInvalidos>,
}

/// Lê um número decimal em pt-BR: vírgula separa a parte decimal e ponto não é aceito.
/// Vazio significa "sem valor" (desativado). Porte da `LerDecimalOpcionalPtBr` do WPF.
fn ler_decimal_ptbr(texto: &str, nome_campo: &str) -> Result<Option<f64>, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Ok(None);
    }
    let formato_invalido = || {
        format!("Use um número com vírgula, como 4,2, em {nome_campo}. Deixe vazio para não avisar.")
    };

    let sem_sinal = limpo.strip_prefix(['+', '-']).unwrap_or(limpo);
    let (inteiro, fracao) = match sem_sinal.split_once(',') {
        Some((inteiro, fracao)) => (inteiro, Some(fracao)),
        None => (sem_sinal, None),
    };
    let so_digitos = |parte: &str| parte.chars().all(|c| c.is_ascii_digit());
    let tem_digito = !inteiro.is_empty() || fracao.is_some_and(|parte| !parte.is_empty());
    if !tem_digito || !so_digitos(inteiro) || !fracao.is_none_or(so_digitos) {
        return Err(formato_invalido());
    }

    let valor: f64 = limpo
        .replace(',', ".")
        .parse()
        .map_err(|_| formato_invalido())?;
    if !valor.is_finite() {
        return Err(formato_invalido());
    }
    if valor < 0.0 {
        return Err(format!("O valor de {nome_campo} não pode ser negativo."));
    }
    Ok(Some(valor))
}

/// Intervalo de consulta em segundos inteiros, no mínimo de 5 (`int.TryParse` do WPF).
fn ler_intervalo(texto: &str) -> Result<i32, String> {
    let segundos: i32 = texto
        .trim()
        .parse()
        .map_err(|_| "Informe um número inteiro de segundos.".to_string())?;
    if segundos < INTERVALO_CONSULTA_MINIMO_SEGUNDOS {
        return Err(format!(
            "O intervalo mínimo é {INTERVALO_CONSULTA_MINIMO_SEGUNDOS} segundos."
        ));
    }
    Ok(segundos)
}

/// Notebook vazio é "sem notebook". Preenchido precisa passar pelo validador do core.
fn ler_notebook(texto: &str) -> Result<Option<String>, String> {
    if texto.trim().is_empty() {
        return Ok(None);
    }
    let resultado = ValidadorUrlNotebook::validar(texto);
    if resultado.valido {
        return Ok(Some(texto.trim().to_string()));
    }
    Err(resultado
        .mensagem_erro
        .unwrap_or_else(|| MENSAGEM_NOTEBOOK_PADRAO.to_string()))
}

/// Valida todos os campos de uma vez, para mostrar todos os erros juntos.
pub fn validar_entrada(entrada: &EntradaAjustes) -> Result<ValoresAjustes, CamposInvalidos> {
    let mut campos = CamposInvalidos::default();

    let notebook_opencode = recolher(ler_notebook(&entrada.notebook_opencode), &mut campos.notebook_opencode);
    let notebook_midia = recolher(ler_notebook(&entrada.notebook_midia), &mut campos.notebook_midia);
    let saldo_minimo = recolher(
        ler_decimal_ptbr(&entrada.saldo_minimo, "saldo mínimo"),
        &mut campos.saldo_minimo,
    )
    .flatten();
    let taxa_horaria_maxima = recolher(
        ler_decimal_ptbr(&entrada.taxa_horaria_maxima, "taxa máxima"),
        &mut campos.taxa_horaria_maxima,
    )
    .flatten();
    let intervalo = recolher(
        ler_intervalo(&entrada.intervalo_consulta_segundos),
        &mut campos.intervalo_consulta_segundos,
    );

    match (notebook_opencode, notebook_midia, intervalo) {
        (Some(notebook_opencode), Some(notebook_midia), Some(intervalo_consulta_segundos))
            if campos.esta_vazio() =>
        {
            Ok(ValoresAjustes {
                notebook_opencode,
                notebook_midia,
                alertas_ativos: entrada.alertas_ativos,
                saldo_minimo,
                taxa_horaria_maxima,
                intervalo_consulta_segundos,
            })
        }
        _ => Err(campos),
    }
}

/// Guarda o erro no campo certo e devolve o valor quando deu certo.
fn recolher<T>(resultado: Result<T, String>, campo: &mut Option<String>) -> Option<T> {
    match resultado {
        Ok(valor) => Some(valor),
        Err(erro) => {
            *campo = Some(erro);
            None
        }
    }
}

/// Aplica os valores validados sobre o estado atual. Campos que a tela não mostra
/// (ex.: `raiz_drive`, campos extras do arquivo) são preservados, como no `with` do WPF.
pub fn montar_ajustes(atual: &AjustesUsuario, valores: &ValoresAjustes) -> AjustesUsuario {
    let mut novo = atual.clone();
    novo.notebook_opencode = valores.notebook_opencode.clone();
    novo.notebook_midia = valores.notebook_midia.clone();
    novo.intervalo_consulta_segundos = valores.intervalo_consulta_segundos;
    novo.alertas_consumo = AlertasConsumo {
        ativos: valores.alertas_ativos,
        saldo_minimo: valores.saldo_minimo,
        taxa_horaria_maxima: valores.taxa_horaria_maxima,
        campos_extras: atual.alertas_consumo.campos_extras.clone(),
    };
    novo
}

/// Converte a falha do core em erro de comando. Detalhes de E/S não vão para a tela.
pub fn erro_de_gravacao(erro: ErroAjustes) -> ErroAjustesComando {
    match erro {
        ErroAjustes::CampoSensivel(_) => ErroAjustesComando {
            codigo: CodigoErroAjustes::CampoSensivel,
            mensagem: erro.to_string(),
            campos: None,
        },
        ErroAjustes::Gravacao(_) | ErroAjustes::Serializacao(_) => ErroAjustesComando {
            codigo: CodigoErroAjustes::Gravacao,
            mensagem: MENSAGEM_FALHA_GRAVAR.to_string(),
            campos: None,
        },
    }
}

fn ajustes_dto(ajustes: &AjustesUsuario) -> AjustesDto {
    AjustesDto {
        notebook_opencode: ajustes.notebook_opencode.clone(),
        notebook_midia: ajustes.notebook_midia.clone(),
        alertas_ativos: ajustes.alertas_consumo.ativos,
        saldo_minimo: ajustes.alertas_consumo.saldo_minimo,
        taxa_horaria_maxima: ajustes.alertas_consumo.taxa_horaria_maxima,
        intervalo_consulta_segundos: ajustes.intervalo_consulta_segundos,
    }
}

impl EstadoApp {
    fn resposta_ajustes(&self) -> RespostaAjustes {
        let ajustes = bloquear(&self.compartilhado.ajustes);
        RespostaAjustes {
            versao_contrato: VERSAO_CONTRATO,
            ajustes: ajustes_dto(&ajustes),
            aviso_leitura: self.aviso_leitura_ajustes.clone(),
            caminho_ajustes: self.caminho_ajustes.to_string_lossy().into_owned(),
            caminho_historico_consumo: self.caminho_historico.to_string_lossy().into_owned(),
        }
    }

    /// Valida, grava e só então publica os novos valores em memória.
    fn salvar_ajustes(&self, valores: &ValoresAjustes) -> Result<RespostaAjustes, Box<ErroAjustesComando>> {
        let mut atual = bloquear(&self.compartilhado.ajustes);
        let novo = montar_ajustes(&atual, valores);
        self.armazenamento
            .salvar(&novo)
            .map_err(|erro| Box::new(erro_de_gravacao(erro)))?;
        *atual = novo;
        drop(atual);
        Ok(self.resposta_ajustes())
    }
}

/// Devolve os ajustes em uso, o aviso da leitura inicial e os caminhos locais.
#[tauri::command]
pub async fn ajustes_carregar(
    estado: State<'_, EstadoApp>,
) -> Result<RespostaAjustes, Box<ErroAjustesComando>> {
    Ok(estado.resposta_ajustes())
}

/// Valida os campos, grava `ajustes.json` e devolve os valores gravados.
#[tauri::command]
pub async fn ajustes_salvar(
    estado: State<'_, EstadoApp>,
    entrada: EntradaAjustes,
) -> Result<RespostaAjustes, Box<ErroAjustesComando>> {
    let valores = validar_entrada(&entrada).map_err(|campos| {
        Box::new(ErroAjustesComando {
            codigo: CodigoErroAjustes::Validacao,
            mensagem: MENSAGEM_CORRIJA.to_string(),
            campos: Some(campos),
        })
    })?;
    estado.salvar_ajustes(&valores)
}

#[cfg(test)]
mod testes {
    use super::*;
    use central_core::ajustes::ArmazenamentoAjustes;
    use serde_json::Map;

    fn entrada_valida() -> EntradaAjustes {
        EntradaAjustes {
            notebook_opencode: String::new(),
            notebook_midia: String::new(),
            alertas_ativos: true,
            saldo_minimo: String::new(),
            taxa_horaria_maxima: String::new(),
            intervalo_consulta_segundos: "30".to_string(),
        }
    }

    #[test]
    fn decimal_aceita_virgula_e_recusa_ponto_como_decimal() {
        assert_eq!(ler_decimal_ptbr("4,2", "saldo mínimo"), Ok(Some(4.2)));
        assert_eq!(ler_decimal_ptbr("  7 ", "saldo mínimo"), Ok(Some(7.0)));
        assert_eq!(ler_decimal_ptbr("", "saldo mínimo"), Ok(None));
        assert_eq!(ler_decimal_ptbr("   ", "saldo mínimo"), Ok(None));
        assert!(ler_decimal_ptbr("4.2", "saldo mínimo").is_err());
        assert!(ler_decimal_ptbr("abc", "saldo mínimo").is_err());
        assert!(ler_decimal_ptbr(",", "saldo mínimo").is_err());
    }

    #[test]
    fn decimal_negativo_recebe_mensagem_do_campo() {
        assert_eq!(
            ler_decimal_ptbr("-1", "taxa máxima"),
            Err("O valor de taxa máxima não pode ser negativo.".to_string())
        );
    }

    #[test]
    fn intervalo_respeita_minimo_e_formato_inteiro() {
        assert_eq!(ler_intervalo(" 10 "), Ok(10));
        assert_eq!(ler_intervalo("+30"), Ok(30));
        assert_eq!(
            ler_intervalo("4"),
            Err("O intervalo mínimo é 5 segundos.".to_string())
        );
        assert!(ler_intervalo("30,5").is_err());
        assert!(ler_intervalo("").is_err());
    }

    #[test]
    fn notebook_aceita_colab_e_drive_e_recusa_outros_hosts() {
        let colab = "https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU";
        assert_eq!(ler_notebook(colab), Ok(Some(colab.to_string())));
        assert_eq!(ler_notebook("  "), Ok(None));
        assert!(ler_notebook("https://exemplo.com/drive/1AbCdEfGhIjKlMnOpQrStU").is_err());
        assert!(ler_notebook("http://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU").is_err());
    }

    #[test]
    fn validacao_junta_todos_os_erros_de_uma_vez() {
        let entrada = EntradaAjustes {
            notebook_opencode: "https://exemplo.com/x".to_string(),
            saldo_minimo: "1.5".to_string(),
            intervalo_consulta_segundos: "2".to_string(),
            ..entrada_valida()
        };

        let campos = validar_entrada(&entrada).expect_err("deve recusar");

        assert!(campos.notebook_opencode.is_some());
        assert!(campos.notebook_midia.is_none());
        assert!(campos.saldo_minimo.is_some());
        assert!(campos.taxa_horaria_maxima.is_none());
        assert!(campos.intervalo_consulta_segundos.is_some());
    }

    #[test]
    fn montar_preserva_raiz_drive_e_campos_extras() {
        let mut atual = AjustesUsuario {
            raiz_drive: Some("G:/Meu Drive".to_string()),
            ..AjustesUsuario::default()
        };
        atual.campos_extras.insert("futuro".to_string(), serde_json::json!(true));
        atual.alertas_consumo.campos_extras.insert("outro".to_string(), serde_json::json!(1));
        let valores = ValoresAjustes {
            notebook_opencode: Some("https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU".to_string()),
            notebook_midia: None,
            alertas_ativos: false,
            saldo_minimo: Some(2.5),
            taxa_horaria_maxima: None,
            intervalo_consulta_segundos: 60,
        };

        let novo = montar_ajustes(&atual, &valores);

        assert_eq!(novo.raiz_drive.as_deref(), Some("G:/Meu Drive"));
        assert_eq!(novo.intervalo_consulta_segundos, 60);
        assert!(!novo.alertas_consumo.ativos);
        assert_eq!(novo.alertas_consumo.saldo_minimo, Some(2.5));
        assert!(novo.campos_extras.contains_key("futuro"));
        assert!(novo.alertas_consumo.campos_extras.contains_key("outro"));
    }

    #[test]
    fn campo_sensivel_vira_codigo_proprio_sem_detalhe_de_gravacao() {
        let erro = erro_de_gravacao(ErroAjustes::CampoSensivel("api_key".to_string()));

        assert_eq!(erro.codigo, CodigoErroAjustes::CampoSensivel);
        assert!(erro.mensagem.contains("api_key"));
        assert!(erro.campos.is_none());
    }

    #[test]
    fn falha_de_gravacao_nao_expoe_caminho_nem_erro_de_so() {
        let erro = erro_de_gravacao(ErroAjustes::Serializacao(
            serde_json::from_str::<u8>("x").expect_err("inválido"),
        ));

        assert_eq!(erro.codigo, CodigoErroAjustes::Gravacao);
        assert_eq!(erro.mensagem, MENSAGEM_FALHA_GRAVAR);
    }

    #[test]
    fn campo_sensivel_no_arquivo_recusa_a_gravacao_e_nao_cria_o_arquivo() {
        let pasta = std::env::temp_dir().join(format!(
            "central-teste-ajustes-{}",
            std::process::id()
        ));
        let caminho = pasta.join("ajustes.json");
        let mut extras = Map::new();
        extras.insert("api_key".to_string(), serde_json::json!("nao-gravar"));
        let ajustes = AjustesUsuario {
            campos_extras: extras,
            ..AjustesUsuario::default()
        };

        let armazenamento = ArmazenamentoAjustes::new(caminho.clone());
        let resultado = armazenamento.salvar(&ajustes);

        assert!(matches!(resultado, Err(ErroAjustes::CampoSensivel(_))));
        assert!(!caminho.exists());
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
