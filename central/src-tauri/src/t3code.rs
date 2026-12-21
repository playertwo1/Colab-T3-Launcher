//! Página T3 Code (porte de `T3CodeViewModel.cs`): `t3code_info`, `t3code_testar` e
//! `t3code_cancelar_teste`.
//!
//! A ponte é o `central_mcp.py` do launcher, rodado com `uv run --script <caminho> --conferir`.
//! O Rust monta o executável e os argumentos sozinho: a interface não passa caminho nem comando.
//! O processo sai sem shell (um item por argumento), em UTF-8, com cwd no launcher e tempo limite
//! de 120 s. Só uma execução por vez. Cancelar encerra a árvore e não é erro.
//!
//! A análise da saída fica aqui (última linha de stdout como JSON). A apresentação (resumo, formas
//! de uso, textos de estado) fica em `paginas/estado-t3code.ts`, como nas outras páginas.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use central_core::processos::{
    Codificacao, EstadoExecucaoProcesso, ExecutorAssincrono, ExecutorProcesso, RequisicaoProcesso, ResultadoProcesso,
};
use serde::Serialize;
use serde_json::{Map, Value};
use tauri::State;
use tokio_util::sync::CancellationToken;

use crate::comum::{AvisoDto, CodigoErro, ErroComando, NivelItem};
use crate::consumo::VERSAO_CONTRATO;
use crate::estado::{bloquear, EstadoApp};

pub const ARQUIVO_SCRIPT_MCP: &str = "central_mcp.py";
pub const COMANDO_UV: &str = "uv";
pub const TEMPO_LIMITE_TESTE: Duration = Duration::from_secs(120);

const TEXTO_LAUNCHER_AUSENTE: &str =
    "Pasta do launcher não encontrada. Não é possível localizar o arquivo central_mcp.py.";
const TEXTO_UV_AUSENTE: &str = "O programa uv não foi encontrado neste PC. Instale com: winget install astral-sh.uv";
const TEXTO_TEMPO_ESGOTADO: &str =
    "O teste passou de 120 segundos e foi interrompido. Confira a conexão do uv e tente novamente.";
const TEXTO_FALHA_INICIAR_PADRAO: &str = "Não foi possível iniciar o uv. Confira se ele está instalado e tente novamente.";
const TEXTO_SEM_JSON: &str = "A ponte não retornou resposta JSON. Confira o arquivo central_mcp.py e tente novamente.";
const TEXTO_NAO_OBJETO: &str =
    "A resposta da ponte não é um objeto JSON válido. Atualize o launcher e tente novamente.";
const TEXTO_SEM_LISTA: &str =
    "A resposta da ponte não informou a lista de ferramentas. Atualize o launcher e tente novamente.";
const TEXTO_SEM_FERRAMENTAS: &str = "A ponte respondeu sem ferramentas disponíveis. Atualize o launcher e tente novamente.";
const TEXTO_JSON_INVALIDO: &str =
    "A resposta da ponte não é um JSON válido. Atualize o arquivo central_mcp.py e tente novamente.";
const TEXTO_TESTE_EM_ANDAMENTO: &str = "Já existe um teste da ponte em andamento.";

/// O que a página precisa antes de qualquer teste: o launcher foi achado e os textos de cópia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoT3CodeDto {
    pub versao_contrato: u8,
    pub launcher_encontrado: bool,
    /// Programa a copiar para o campo "Comando" do T3 Code (`uv`).
    pub comando: String,
    /// `run --script "<caminho>"` para o campo "Argumentos". `null` sem launcher.
    pub argumentos: Option<String>,
    /// Aviso da página quando o launcher não foi achado.
    pub aviso: Option<AvisoDto>,
}

/// Estado de `estado.opencode` da resposta da ponte. Só existe quando `estado` é objeto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoPonteT3 {
    /// `null` quando `estado.opencode` falta ou não é objeto.
    pub opencode: Option<OpenCodePonteT3>,
}

/// Situação do OpenCode na ponte. O endereço do painel não vai para a interface: só se existe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenCodePonteT3 {
    /// Texto cru da situação (`recente`, `ausente`...). `null` quando não é texto.
    pub situacao: Option<String>,
    pub painel_disponivel: bool,
}

/// Desfecho do teste. Cancelado não é erro: chega como `situacao: "cancelado"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "situacao", rename_all = "camelCase")]
pub enum DesfechoTesteT3 {
    Cancelado,
    #[serde(rename_all = "camelCase")]
    Concluido {
        /// Quantidade de nomes de ferramenta não vazios (sempre pelo menos 1).
        ferramentas: usize,
        aviso_ponte: Option<String>,
        estado: Option<EstadoPonteT3>,
    },
}

/// Dados do launcher e textos de cópia. Não toca em nenhum processo.
pub fn info_da_pasta(launcher: &Result<PathBuf, String>) -> InfoT3CodeDto {
    match launcher {
        Ok(pasta) => InfoT3CodeDto {
            versao_contrato: VERSAO_CONTRATO,
            launcher_encontrado: true,
            comando: COMANDO_UV.to_owned(),
            argumentos: Some(texto_argumentos_copiar(&caminho_script(pasta))),
            aviso: None,
        },
        Err(_) => InfoT3CodeDto {
            versao_contrato: VERSAO_CONTRATO,
            launcher_encontrado: false,
            comando: COMANDO_UV.to_owned(),
            argumentos: None,
            aviso: Some(AvisoDto::new(NivelItem::Atencao, TEXTO_LAUNCHER_AUSENTE)),
        },
    }
}

pub fn caminho_script(pasta_launcher: &Path) -> PathBuf {
    pasta_launcher.join(ARQUIVO_SCRIPT_MCP)
}

/// `run --script <caminho> --conferir`. Cada item vai separado: caminho com espaço é um argumento só.
pub fn argumentos_conferencia(script: &Path) -> Vec<String> {
    vec![
        "run".to_owned(),
        "--script".to_owned(),
        script.to_string_lossy().into_owned(),
        "--conferir".to_owned(),
    ]
}

/// Texto para copiar: `run --script "<caminho>"` (mesmo formato do campo Argumentos do WPF).
pub fn texto_argumentos_copiar(script: &Path) -> String {
    format!("run --script \"{}\"", script.to_string_lossy())
}

/// Pedido do teste: `uv` no launcher, UTF-8, 120 s. Nunca passa por shell.
pub fn requisicao_conferencia(pasta_launcher: &Path) -> RequisicaoProcesso {
    let mut requisicao = RequisicaoProcesso::novo(COMANDO_UV);
    requisicao.argumentos = argumentos_conferencia(&caminho_script(pasta_launcher));
    requisicao.diretorio_trabalho = Some(pasta_launcher.to_path_buf());
    requisicao.tempo_limite = Some(TEMPO_LIMITE_TESTE);
    requisicao.codificacao_saida = Codificacao::Utf8;
    requisicao
}

fn falha(mensagem: impl Into<String>) -> ErroComando {
    ErroComando::falha(mensagem)
}

fn mensagem_falha_ao_iniciar(motivo: Option<&str>) -> String {
    match motivo.map(str::trim).filter(|texto| !texto.is_empty()) {
        Some(texto) => format!("Não foi possível iniciar o uv: {texto} Confira a instalação e tente novamente."),
        None => TEXTO_FALHA_INICIAR_PADRAO.to_owned(),
    }
}

/// Converte o resultado do processo no desfecho do teste (mesmas mensagens do `ProcessarResultado`).
pub fn interpretar_resultado(resultado: &ResultadoProcesso) -> Result<DesfechoTesteT3, ErroComando> {
    match resultado.estado {
        EstadoExecucaoProcesso::Cancelado => Ok(DesfechoTesteT3::Cancelado),
        EstadoExecucaoProcesso::ExecutavelAusente => Err(falha(TEXTO_UV_AUSENTE)),
        EstadoExecucaoProcesso::TempoEsgotado => Err(falha(TEXTO_TEMPO_ESGOTADO)),
        EstadoExecucaoProcesso::FalhaAoIniciar => {
            Err(falha(mensagem_falha_ao_iniciar(resultado.mensagem_erro.as_deref())))
        }
        EstadoExecucaoProcesso::Concluido => {
            if resultado.codigo_saida != Some(0) {
                let codigo = resultado
                    .codigo_saida
                    .map_or_else(|| "desconhecido".to_owned(), |valor| valor.to_string());
                return Err(falha(format!(
                    "A ponte saiu com código {codigo}. Confira se o uv e o arquivo central_mcp.py estão íntegros e tente novamente."
                )));
            }
            analisar_ultima_linha(&resultado.linhas_stdout)
        }
    }
}

/// Lê a última linha não vazia do stdout como JSON: `ferramentas` (lista), `aviso` e `estado`.
pub fn analisar_ultima_linha(linhas: &[String]) -> Result<DesfechoTesteT3, ErroComando> {
    let linha = linhas
        .iter()
        .rev()
        .find(|texto| !texto.trim().is_empty())
        .ok_or_else(|| falha(TEXTO_SEM_JSON))?;
    let raiz: Value = serde_json::from_str(linha).map_err(|_| falha(TEXTO_JSON_INVALIDO))?;
    let objeto = raiz.as_object().ok_or_else(|| falha(TEXTO_NAO_OBJETO))?;

    let ferramentas = objeto
        .get("ferramentas")
        .and_then(Value::as_array)
        .ok_or_else(|| falha(TEXTO_SEM_LISTA))?;
    let quantidade = ferramentas
        .iter()
        .filter(|ferramenta| ferramenta.as_str().is_some_and(|nome| !nome.trim().is_empty()))
        .count();
    if quantidade == 0 {
        return Err(falha(TEXTO_SEM_FERRAMENTAS));
    }

    let aviso_ponte = objeto
        .get("aviso")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(str::to_owned);
    let estado = objeto.get("estado").and_then(Value::as_object).map(estado_da_ponte);

    Ok(DesfechoTesteT3::Concluido {
        ferramentas: quantidade,
        aviso_ponte,
        estado,
    })
}

fn estado_da_ponte(estado: &Map<String, Value>) -> EstadoPonteT3 {
    let opencode = estado.get("opencode").and_then(Value::as_object).map(|objeto| OpenCodePonteT3 {
        situacao: objeto.get("situacao").and_then(Value::as_str).map(str::to_owned),
        painel_disponivel: objeto
            .get("painel_url")
            .and_then(Value::as_str)
            .is_some_and(|url| !url.trim().is_empty()),
    });
    EstadoPonteT3 { opencode }
}

/// Executa o teste com o executor dado e interpreta a saída. Usado pelo comando e pelos testes.
pub async fn executar_conferencia<E: ExecutorAssincrono>(
    executor: &E,
    pasta_launcher: &Path,
    cancelamento: &CancellationToken,
) -> Result<DesfechoTesteT3, ErroComando> {
    let resultado = executor
        .executar(&requisicao_conferencia(pasta_launcher), cancelamento)
        .await;
    interpretar_resultado(&resultado)
}

/// Guarda o cancelamento do teste em andamento. Uma execução por vez.
#[derive(Debug, Default)]
pub struct EstadoTesteT3 {
    cancelamento: Mutex<Option<CancellationToken>>,
}

impl EstadoTesteT3 {
    fn reservar(&self, cancelamento: CancellationToken) -> Result<ReservaTesteT3<'_>, ErroComando> {
        let mut atual = bloquear(&self.cancelamento);
        if atual.is_some() {
            return Err(ErroComando::new(CodigoErro::OperacaoEmAndamento, TEXTO_TESTE_EM_ANDAMENTO));
        }
        *atual = Some(cancelamento);
        Ok(ReservaTesteT3(self))
    }

    fn cancelar(&self) {
        if let Some(cancelamento) = bloquear(&self.cancelamento).as_ref() {
            cancelamento.cancel();
        }
    }
}

/// Libera a vaga ao sair do teste, inclusive quando a execução é interrompida.
struct ReservaTesteT3<'a>(&'a EstadoTesteT3);

impl Drop for ReservaTesteT3<'_> {
    fn drop(&mut self) {
        *bloquear(&self.0.cancelamento) = None;
    }
}

/// Dados do launcher para a página. Instantâneo: não roda processo.
#[tauri::command]
pub fn t3code_info(estado: State<'_, EstadoApp>) -> InfoT3CodeDto {
    info_da_pasta(&estado.launcher)
}

/// Roda `uv run --script <launcher>\central_mcp.py --conferir` (120 s). Nunca toca na VM.
#[tauri::command]
pub async fn t3code_testar(
    estado: State<'_, EstadoApp>,
    teste: State<'_, EstadoTesteT3>,
) -> Result<DesfechoTesteT3, ErroComando> {
    let pasta = estado
        .launcher
        .clone()
        .map_err(|_| ErroComando::new(CodigoErro::LauncherAusente, TEXTO_LAUNCHER_AUSENTE))?;
    // Filho da raiz: fechar a janela cancela o teste também.
    let cancelamento = estado.encerramento.child_token();
    let _reserva = teste.reservar(cancelamento.clone())?;
    executar_conferencia(&ExecutorProcesso, &pasta, &cancelamento).await
}

/// Cancela o teste em andamento. Sem teste em curso, não faz nada.
#[tauri::command]
pub fn t3code_cancelar_teste(teste: State<'_, EstadoTesteT3>) {
    teste.cancelar();
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Executor que só guarda os pedidos e devolve um resultado fixo.
    struct ExecutorFalso {
        requisicoes: Mutex<Vec<RequisicaoProcesso>>,
        resposta: ResultadoProcesso,
    }

    impl ExecutorFalso {
        fn com(resposta: ResultadoProcesso) -> Self {
            Self {
                requisicoes: Mutex::new(Vec::new()),
                resposta,
            }
        }
    }

    impl ExecutorAssincrono for ExecutorFalso {
        async fn executar(&self, requisicao: &RequisicaoProcesso, _cancelamento: &CancellationToken) -> ResultadoProcesso {
            bloquear(&self.requisicoes).push(requisicao.clone());
            self.resposta.clone()
        }
    }

    fn concluido(linhas: &[&str]) -> ResultadoProcesso {
        ResultadoProcesso::concluido(0, linhas.iter().map(|linha| (*linha).to_owned()).collect())
    }

    fn erro_de(resultado: Result<DesfechoTesteT3, ErroComando>) -> String {
        resultado.unwrap_err().mensagem
    }

    #[test]
    fn json_com_aviso_estado_e_ferramentas_validas() {
        let resultado = analisar_ultima_linha(&[
            "baixando dependências...".to_owned(),
            r#"{"ferramentas":["central_estado","","  ","opencode_enviar"],"estado":{"opencode":{"situacao":"recente","painel_url":"https://vm.exemplo.ts.net"}},"aviso":"  Escolha a pasta.  "}"#
                .to_owned(),
        ]);

        assert_eq!(
            resultado,
            Ok(DesfechoTesteT3::Concluido {
                ferramentas: 2,
                aviso_ponte: Some("Escolha a pasta.".to_owned()),
                estado: Some(EstadoPonteT3 {
                    opencode: Some(OpenCodePonteT3 {
                        situacao: Some("recente".to_owned()),
                        painel_disponivel: true,
                    }),
                }),
            })
        );
    }

    #[test]
    fn estado_nulo_e_aviso_so_com_espacos_viram_ausencia() {
        let resultado = analisar_ultima_linha(&[r#"{"ferramentas":["a"],"estado":null,"aviso":"   "}"#.to_owned()]);

        assert_eq!(
            resultado,
            Ok(DesfechoTesteT3::Concluido {
                ferramentas: 1,
                aviso_ponte: None,
                estado: None,
            })
        );
    }

    #[test]
    fn opencode_ausente_ou_painel_vazio_nao_contam_como_painel() {
        let sem_opencode = analisar_ultima_linha(&[r#"{"ferramentas":["a"],"estado":{"midia":{}}}"#.to_owned()]);
        let painel_vazio = analisar_ultima_linha(&[
            r#"{"ferramentas":["a"],"estado":{"opencode":{"situacao":7,"painel_url":"  "}}}"#.to_owned(),
        ]);

        assert_eq!(
            sem_opencode,
            Ok(DesfechoTesteT3::Concluido {
                ferramentas: 1,
                aviso_ponte: None,
                estado: Some(EstadoPonteT3 { opencode: None }),
            })
        );
        assert_eq!(
            painel_vazio,
            Ok(DesfechoTesteT3::Concluido {
                ferramentas: 1,
                aviso_ponte: None,
                estado: Some(EstadoPonteT3 {
                    opencode: Some(OpenCodePonteT3 {
                        situacao: None,
                        painel_disponivel: false,
                    }),
                }),
            })
        );
    }

    #[test]
    fn vale_a_ultima_linha_nao_vazia() {
        let ok = analisar_ultima_linha(&[
            "ruído".to_owned(),
            r#"{"ferramentas":["a"]}"#.to_owned(),
            "   ".to_owned(),
            String::new(),
        ]);
        let invalida = analisar_ultima_linha(&[r#"{"ferramentas":["a"]}"#.to_owned(), "lixo".to_owned()]);

        assert!(ok.is_ok());
        assert_eq!(erro_de(invalida), TEXTO_JSON_INVALIDO);
    }

    #[test]
    fn sem_nenhuma_linha_com_texto_avisa_que_nao_ha_json() {
        assert_eq!(erro_de(analisar_ultima_linha(&[])), TEXTO_SEM_JSON);
        assert_eq!(erro_de(analisar_ultima_linha(&["".to_owned(), " ".to_owned()])), TEXTO_SEM_JSON);
    }

    #[test]
    fn texto_que_nao_e_json_ou_nao_e_objeto_e_recusado() {
        assert_eq!(erro_de(analisar_ultima_linha(&["não é json".to_owned()])), TEXTO_JSON_INVALIDO);
        assert_eq!(erro_de(analisar_ultima_linha(&["[1,2]".to_owned()])), TEXTO_NAO_OBJETO);
        assert_eq!(erro_de(analisar_ultima_linha(&["42".to_owned()])), TEXTO_NAO_OBJETO);
    }

    #[test]
    fn falta_de_lista_ou_lista_sem_nomes_validos_e_erro() {
        assert_eq!(erro_de(analisar_ultima_linha(&[r#"{"aviso":null}"#.to_owned()])), TEXTO_SEM_LISTA);
        assert_eq!(erro_de(analisar_ultima_linha(&[r#"{"ferramentas":"a"}"#.to_owned()])), TEXTO_SEM_LISTA);
        assert_eq!(
            erro_de(analisar_ultima_linha(&[r#"{"ferramentas":["", "  ", 3]}"#.to_owned()])),
            TEXTO_SEM_FERRAMENTAS
        );
    }

    #[test]
    fn codigo_de_saida_diferente_de_zero_vira_erro_com_o_codigo() {
        let saiu_com_2 = ResultadoProcesso {
            codigo_saida: Some(2),
            ..concluido(&[r#"{"ferramentas":["a"]}"#])
        };
        let sem_codigo = ResultadoProcesso {
            codigo_saida: None,
            ..concluido(&[r#"{"ferramentas":["a"]}"#])
        };

        assert!(erro_de(interpretar_resultado(&saiu_com_2)).contains("código 2"));
        assert!(erro_de(interpretar_resultado(&sem_codigo)).contains("código desconhecido"));
    }

    #[test]
    fn uv_ausente_tempo_esgotado_e_falha_ao_iniciar_tem_as_mensagens_do_wpf() {
        let ausente = ResultadoProcesso::falha(EstadoExecucaoProcesso::ExecutavelAusente, "uv não encontrado");
        let tempo = ResultadoProcesso::falha(EstadoExecucaoProcesso::TempoEsgotado, "");
        let sem_motivo = ResultadoProcesso::falha(EstadoExecucaoProcesso::FalhaAoIniciar, "  ");
        let com_motivo = ResultadoProcesso::falha(EstadoExecucaoProcesso::FalhaAoIniciar, "acesso negado");

        assert_eq!(erro_de(interpretar_resultado(&ausente)), TEXTO_UV_AUSENTE);
        assert!(TEXTO_UV_AUSENTE.contains("winget install astral-sh.uv"));
        assert!(erro_de(interpretar_resultado(&tempo)).contains("120 segundos"));
        assert_eq!(erro_de(interpretar_resultado(&sem_motivo)), TEXTO_FALHA_INICIAR_PADRAO);
        assert_eq!(
            erro_de(interpretar_resultado(&com_motivo)),
            "Não foi possível iniciar o uv: acesso negado Confira a instalação e tente novamente."
        );
    }

    #[test]
    fn cancelado_nao_vira_erro() {
        let cancelado = ResultadoProcesso::falha(EstadoExecucaoProcesso::Cancelado, "");

        assert_eq!(interpretar_resultado(&cancelado), Ok(DesfechoTesteT3::Cancelado));
    }

    #[test]
    fn caminho_com_espaco_vira_um_argumento_so() {
        let script = PathBuf::from(r"C:\Meu Launcher\central_mcp.py");

        let argumentos = argumentos_conferencia(&script);

        assert_eq!(
            argumentos,
            ["run", "--script", r"C:\Meu Launcher\central_mcp.py", "--conferir"]
        );
        assert_eq!(texto_argumentos_copiar(&script), r#"run --script "C:\Meu Launcher\central_mcp.py""#);
    }

    #[test]
    fn requisicao_usa_uv_no_launcher_em_utf8_com_120_segundos() {
        let pasta = PathBuf::from(r"C:\Meu Launcher");

        let requisicao = requisicao_conferencia(&pasta);

        assert_eq!(requisicao.executavel, "uv");
        assert_eq!(requisicao.diretorio_trabalho, Some(pasta.clone()));
        assert_eq!(requisicao.tempo_limite, Some(Duration::from_secs(120)));
        assert_eq!(requisicao.codificacao_saida, Codificacao::Utf8);
        assert_eq!(requisicao.argumentos[2], pasta.join("central_mcp.py").to_string_lossy());
    }

    #[test]
    fn info_com_e_sem_launcher() {
        let com = info_da_pasta(&Ok(PathBuf::from(r"C:\L")));
        let sem = info_da_pasta(&Err("Arquivos do launcher não encontrados.".to_owned()));

        assert!(com.launcher_encontrado);
        assert_eq!(com.argumentos.as_deref(), Some(r#"run --script "C:\L\central_mcp.py""#));
        assert_eq!(com.aviso, None);
        assert_eq!(com.comando, "uv");

        assert!(!sem.launcher_encontrado);
        assert_eq!(sem.argumentos, None);
        assert_eq!(sem.aviso, Some(AvisoDto::new(NivelItem::Atencao, TEXTO_LAUNCHER_AUSENTE)));
    }

    #[tokio::test]
    async fn executar_envia_o_pedido_do_launcher_e_interpreta_a_saida() {
        let executor = ExecutorFalso::com(concluido(&[r#"{"ferramentas":["a","b"]}"#]));
        let pasta = PathBuf::from(r"C:\Meu Launcher");

        let desfecho = executar_conferencia(&executor, &pasta, &CancellationToken::new()).await;

        assert_eq!(
            desfecho,
            Ok(DesfechoTesteT3::Concluido {
                ferramentas: 2,
                aviso_ponte: None,
                estado: None,
            })
        );
        let pedidos = bloquear(&executor.requisicoes);
        assert_eq!(pedidos.len(), 1);
        assert_eq!(pedidos[0].executavel, "uv");
        assert_eq!(pedidos[0].diretorio_trabalho, Some(pasta));
        assert_eq!(pedidos[0].tempo_limite, Some(TEMPO_LIMITE_TESTE));
    }

    #[test]
    fn segunda_execucao_e_recusada_ate_a_primeira_soltar_a_vaga() {
        let estado = EstadoTesteT3::default();
        let token = CancellationToken::new();

        let primeira = estado.reservar(token.clone()).unwrap();
        let recusada = estado.reservar(CancellationToken::new()).err().expect("a segunda deveria ser recusada");
        assert_eq!(recusada.codigo, CodigoErro::OperacaoEmAndamento);

        drop(primeira);
        assert!(estado.reservar(CancellationToken::new()).is_ok());
    }

    #[test]
    fn cancelar_marca_o_teste_em_andamento_e_sem_teste_nao_faz_nada() {
        let estado = EstadoTesteT3::default();
        estado.cancelar();

        let token = CancellationToken::new();
        let _reserva = estado.reservar(token.clone()).unwrap();
        estado.cancelar();

        assert!(token.is_cancelled());
    }

    #[test]
    fn desfecho_serializa_com_os_nomes_da_interface() {
        let concluido = serde_json::to_value(DesfechoTesteT3::Concluido {
            ferramentas: 6,
            aviso_ponte: Some("Escolha a pasta.".to_owned()),
            estado: Some(EstadoPonteT3 {
                opencode: Some(OpenCodePonteT3 {
                    situacao: Some("recente".to_owned()),
                    painel_disponivel: true,
                }),
            }),
        })
        .unwrap();
        let cancelado = serde_json::to_value(DesfechoTesteT3::Cancelado).unwrap();

        assert_eq!(concluido["situacao"], "concluido");
        assert_eq!(concluido["ferramentas"], 6);
        assert_eq!(concluido["avisoPonte"], "Escolha a pasta.");
        assert_eq!(concluido["estado"]["opencode"]["painelDisponivel"], true);
        assert_eq!(cancelado, serde_json::json!({ "situacao": "cancelado" }));
    }
}
