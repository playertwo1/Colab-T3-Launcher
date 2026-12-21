//! Consumo de UC do Colab: histórico JSONL, calculadora, monitor assíncrono e
//! consulta de `colab usage` (porte de `src/CentralColab.Core/Consumo/`, exceto o
//! analisador, que vive em [`crate::analisadores::consumo`]).
//!
//! Referências no C#:
//! - `HistoricoConsumoJsonl.cs` → [`HistoricoConsumoJsonl`]
//! - `MonitorConsumo.cs` (`CalculadoraConsumo`, `PoliticaRecuoExponencial`, `MonitorConsumo`)
//!   → [`calcular_consumo`], [`PoliticaRecuoExponencial`], [`MonitorConsumo`]
//! - `ConsumoViewModel.AvaliarAlertasAjustes` e `LeituraEhRecente` (App) → [`avaliar_alertas_ajustes`]
//! - `ColabAdaptador.ConsultarConsumoAsync` (Core/Adaptador) → [`consultar_consumo`]
//! - `ConsumoViewModel.LoopPollingAsync` (App) → [`executar_monitoramento`]
//!
//! Divergências deliberadas (detalhes em cada item):
//! - Valores são `f64` (o C# usa `decimal`); somas são arredondadas a 9 casas.
//! - Mensagens de alerta usam vírgula decimal, como o `ToString` pt-BR do C# na máquina do usuário.
//! - O relógio é injetado, para que os testes controlem o tempo UTC.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::ajustes::AlertasConsumo;
use crate::analisadores::consumo::{AnalisadorConsumoColab, EstadoConsumo, LeituraConsumo};
use crate::analisadores::sanitizador::sanitizar;
use crate::processos::{EstadoExecucaoProcesso, ExecutorAssincrono, RequisicaoProcesso};

/// `LimiteLacuna` padrão do C# (15 min).
pub const LIMITE_LACUNA_PADRAO: Duration = Duration::from_secs(15 * 60);
/// `RecuoInicial` padrão do C# (15 s).
pub const RECUO_INICIAL_PADRAO: Duration = Duration::from_secs(15);
/// `RecuoMaximo` padrão do C# (10 min).
pub const RECUO_MAXIMO_PADRAO: Duration = Duration::from_secs(10 * 60);
/// `ColetasPerdidasParaLeituraAntiga` padrão do C# (2).
pub const COLETAS_PERDIDAS_PARA_LEITURA_ANTIGA_PADRAO: u32 = 2;
/// Tempo limite de `colab usage` no `ColabAdaptador` (75 s).
pub const TEMPO_LIMITE_CONSUMO_PADRAO: Duration = Duration::from_secs(75);
/// Janela mínima de recência para alertas de ajustes (5 min, `JanelaRecenciaMinima` no App).
pub const JANELA_RECENCIA_MINIMA: Duration = Duration::from_secs(5 * 60);

const NANOS_POR_HORA: f64 = 3_600_000_000_000.0;
const CASAS_ARREDONDAMENTO: i32 = 9;
const INSTANTE_MINIMO_JSONL: &str = "0001-01-01T00:00:00+00:00";

#[cfg(windows)]
const QUEBRA_DE_LINHA: &str = "\r\n";
#[cfg(not(windows))]
const QUEBRA_DE_LINHA: &str = "\n";

// ---------------------------------------------------------------------------
// Calculadora
// ---------------------------------------------------------------------------

/// Resumo de consumo de uma sessão (`ResumoConsumoSessao` no C#).
#[derive(Debug, Clone, PartialEq)]
pub struct ResumoConsumoSessao {
    pub estimativa_sessao: f64,
    pub delta_saldo: f64,
    pub total_recargas: f64,
    pub lacunas: usize,
    pub total_compartilhado: bool,
}

/// Porte de `CalculadoraConsumo.Calcular`.
///
/// Considera só leituras válidas, ordenadas por instante (ordenação estável).
/// Intervalos maiores que `limite_lacuna` contam como lacuna e não geram estimativa.
/// Saldo que sobe entre duas leituras conta como recarga.
pub fn calcular_consumo(leituras: &[LeituraConsumo], limite_lacuna: Duration) -> ResumoConsumoSessao {
    let mut validas: Vec<&LeituraConsumo> = leituras.iter().filter(|l| l.valida()).collect();
    validas.sort_by_key(|leitura| leitura.lida_em_utc);

    let (Some(primeira), Some(ultima)) = (validas.first().copied(), validas.last().copied()) else {
        return ResumoConsumoSessao {
            estimativa_sessao: 0.0,
            delta_saldo: 0.0,
            total_recargas: 0.0,
            lacunas: 0,
            total_compartilhado: false,
        };
    };

    let limite = TimeDelta::from_std(limite_lacuna).unwrap_or(TimeDelta::MAX);
    let mut estimativa = 0.0_f64;
    let mut recargas = 0.0_f64;
    let mut lacunas = 0_usize;
    let compartilhado = validas.iter().any(|leitura| leitura.total_compartilhado());

    for par in validas.windows(2) {
        let anterior: &LeituraConsumo = par[0];
        let atual: &LeituraConsumo = par[1];

        let intervalo = atual.lida_em_utc - anterior.lida_em_utc;
        if intervalo > limite {
            lacunas += 1;
        } else if intervalo > TimeDelta::zero() {
            estimativa += valor_ou_zero(anterior.taxa_horaria) * horas(intervalo);
        }

        let diferenca = valor_ou_zero(atual.saldo) - valor_ou_zero(anterior.saldo);
        if diferenca > 0.0 {
            recargas += diferenca;
        }
    }

    ResumoConsumoSessao {
        estimativa_sessao: arredondar(estimativa),
        delta_saldo: arredondar(valor_ou_zero(ultima.saldo) - valor_ou_zero(primeira.saldo)),
        total_recargas: arredondar(recargas),
        lacunas,
        total_compartilhado: compartilhado,
    }
}

fn valor_ou_zero(valor: Option<f64>) -> f64 {
    valor.unwrap_or(0.0)
}

fn horas(intervalo: TimeDelta) -> f64 {
    intervalo.num_nanoseconds().unwrap_or(i64::MAX) as f64 / NANOS_POR_HORA
}

/// Remove o ruído binário de somas como `100 - 98,6` (vira `1,4`).
fn arredondar(valor: f64) -> f64 {
    let fator = 10_f64.powi(CASAS_ARREDONDAMENTO);
    (valor * fator).round() / fator
}

// ---------------------------------------------------------------------------
// Alertas do monitor e recuo
// ---------------------------------------------------------------------------

/// Tipo de alerta do monitor (`TipoAlertaConsumo` no C#).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoAlertaConsumo {
    SaldoMinimo,
    HorasRestantes,
}

/// Alerta emitido pelo monitor (`AlertaConsumo` no C#).
#[derive(Debug, Clone, PartialEq)]
pub struct AlertaConsumo {
    pub tipo: TipoAlertaConsumo,
    pub valor_atual: f64,
    pub limite: f64,
    pub mensagem: String,
}

/// Configuração do monitor (`ConfiguracaoMonitoramentoConsumo` no C#).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfiguracaoMonitoramentoConsumo {
    pub limite_lacuna: Duration,
    /// Alerta quando o saldo fica `<=` este valor.
    pub saldo_minimo_alerta: Option<f64>,
    /// Alerta quando a autonomia (saldo / taxa) fica `<=` este valor em horas.
    pub horas_restantes_alerta: Option<f64>,
    pub recuo_inicial: Duration,
    pub recuo_maximo: Duration,
    pub coletas_perdidas_para_leitura_antiga: u32,
}

impl Default for ConfiguracaoMonitoramentoConsumo {
    fn default() -> Self {
        Self {
            limite_lacuna: LIMITE_LACUNA_PADRAO,
            saldo_minimo_alerta: None,
            horas_restantes_alerta: None,
            recuo_inicial: RECUO_INICIAL_PADRAO,
            recuo_maximo: RECUO_MAXIMO_PADRAO,
            coletas_perdidas_para_leitura_antiga: COLETAS_PERDIDAS_PARA_LEITURA_ANTIGA_PADRAO,
        }
    }
}

/// Recuo exponencial entre coletas que falharam (`PoliticaRecuoExponencial` no C#).
///
/// Cada falha dobra o recuo a partir de `inicial`, até `maximo`.
#[derive(Debug, Clone)]
pub struct PoliticaRecuoExponencial {
    inicial: Duration,
    maximo: Duration,
    falhas_consecutivas: u32,
}

impl PoliticaRecuoExponencial {
    /// `inicial` não positivo vira 1 s; `maximo` menor que `inicial` vira `inicial` (como no C#).
    pub fn new(inicial: Duration, maximo: Duration) -> Self {
        let inicial = if inicial > Duration::ZERO { inicial } else { Duration::from_secs(1) };
        let maximo = if maximo >= inicial { maximo } else { inicial };
        Self {
            inicial,
            maximo,
            falhas_consecutivas: 0,
        }
    }

    pub fn falhas_consecutivas(&self) -> u32 {
        self.falhas_consecutivas
    }

    /// Registra uma falha e devolve a espera até a próxima tentativa.
    /// C#: `RegistrarFalha` (multiplicador `2^min(falhas, 20)`).
    pub fn registrar_falha(&mut self) -> Duration {
        let multiplicador = 1_u128 << self.falhas_consecutivas.min(20);
        self.falhas_consecutivas = self.falhas_consecutivas.saturating_add(1);

        let nanos = self.inicial.as_nanos().saturating_mul(multiplicador);
        if nanos >= self.maximo.as_nanos() {
            self.maximo
        } else {
            duracao_de_nanos(nanos)
        }
    }

    /// Zera a contagem de falhas (`RegistrarSucesso` no C#).
    pub fn registrar_sucesso(&mut self) {
        self.falhas_consecutivas = 0;
    }
}

/// Duração a partir de nanos. Só é chamada com valores menores que `maximo`, que cabe em `Duration`.
fn duracao_de_nanos(nanos: u128) -> Duration {
    let segundos = u64::try_from(nanos / 1_000_000_000).unwrap_or(u64::MAX);
    let subsegundo = u32::try_from(nanos % 1_000_000_000).unwrap_or(0);
    Duration::new(segundos, subsegundo)
}

// ---------------------------------------------------------------------------
// Monitor
// ---------------------------------------------------------------------------

/// Resultado de uma leitura registrada (alertas novos e próxima espera após falha).
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoRegistro {
    pub alertas: Vec<AlertaConsumo>,
    /// `Some` quando a leitura foi inválida: espera até a próxima coleta.
    pub proximo_recuo: Option<Duration>,
}

/// Monitor de consumo (`MonitorConsumo` no C#).
///
/// Guarda as leituras da sessão, controla os alertas (disparam uma vez por cruzamento),
/// conta coletas perdidas e grava no histórico JSONL quando há um.
pub struct MonitorConsumo {
    config: ConfiguracaoMonitoramentoConsumo,
    historico: Option<Arc<HistoricoConsumoJsonl>>,
    leituras: Vec<LeituraConsumo>,
    recuo: PoliticaRecuoExponencial,
    alerta_saldo_ativo: bool,
    alerta_horas_ativo: bool,
    coletas_perdidas_consecutivas: u32,
    ultima_leitura_valida: Option<LeituraConsumo>,
}

impl MonitorConsumo {
    pub fn new(
        config: ConfiguracaoMonitoramentoConsumo,
        historico: Option<Arc<HistoricoConsumoJsonl>>,
    ) -> Self {
        let recuo = PoliticaRecuoExponencial::new(config.recuo_inicial, config.recuo_maximo);
        Self {
            config,
            historico,
            leituras: Vec::new(),
            recuo,
            alerta_saldo_ativo: false,
            alerta_horas_ativo: false,
            coletas_perdidas_consecutivas: 0,
            ultima_leitura_valida: None,
        }
    }

    pub fn ultima_leitura_valida(&self) -> Option<&LeituraConsumo> {
        self.ultima_leitura_valida.as_ref()
    }

    pub fn coletas_perdidas_consecutivas(&self) -> u32 {
        self.coletas_perdidas_consecutivas
    }

    /// `true` quando há uma leitura válida antiga e coletas seguidas falharam (`LeituraAntiga` no C#).
    pub fn leitura_antiga(&self) -> bool {
        self.ultima_leitura_valida.is_some()
            && self.coletas_perdidas_consecutivas >= self.config.coletas_perdidas_para_leitura_antiga
    }

    /// Resumo da sessão a partir de todas as leituras registradas.
    pub fn obter_resumo(&self) -> ResumoConsumoSessao {
        calcular_consumo(&self.leituras, self.config.limite_lacuna)
    }

    /// Porte de `MonitorConsumo.RegistrarLeitura`.
    ///
    /// Como no C#, a leitura entra na lista e é gravada no histórico antes de qualquer
    /// estado mudar. Se a gravação falhar, o erro volta e o estado de alertas, recuo e
    /// última válida não é atualizado (a leitura continua na lista da sessão).
    pub async fn registrar_leitura(
        &mut self,
        leitura: LeituraConsumo,
    ) -> Result<ResultadoRegistro, ErroHistorico> {
        self.leituras.push(leitura.clone());

        if let Some(historico) = &self.historico {
            let historico = Arc::clone(historico);
            let copia = leitura.clone();
            // Gravação de arquivo é bloqueante: fica fora do executor assíncrono.
            tokio::task::spawn_blocking(move || historico.registrar(&copia))
                .await
                .map_err(|erro| ErroHistorico::Interrompido(erro.to_string()))??;
        }

        if !leitura.valida() {
            self.coletas_perdidas_consecutivas += 1;
            let proximo = self.recuo.registrar_falha();
            return Ok(ResultadoRegistro {
                alertas: Vec::new(),
                proximo_recuo: Some(proximo),
            });
        }

        self.coletas_perdidas_consecutivas = 0;
        self.recuo.registrar_sucesso();
        self.ultima_leitura_valida = Some(leitura.clone());

        let mut alertas = Vec::new();
        self.avaliar_saldo(&leitura, &mut alertas);
        self.avaliar_autonomia(&leitura, &mut alertas);

        Ok(ResultadoRegistro {
            alertas,
            proximo_recuo: None,
        })
    }

    fn avaliar_saldo(&mut self, leitura: &LeituraConsumo, alertas: &mut Vec<AlertaConsumo>) {
        let Some(minimo) = self.config.saldo_minimo_alerta else {
            return;
        };
        let Some(saldo) = leitura.saldo else {
            return;
        };

        let abaixo = saldo <= minimo;
        if abaixo && !self.alerta_saldo_ativo {
            self.alerta_saldo_ativo = true;
            alertas.push(AlertaConsumo {
                tipo: TipoAlertaConsumo::SaldoMinimo,
                valor_atual: saldo,
                limite: minimo,
                mensagem: format!(
                    "Saldo ({} UC) atingiu o mínimo configurado ({} UC).",
                    formatar_ptbr(saldo, 2, false),
                    formatar_ptbr(minimo, 2, false)
                ),
            });
        } else if !abaixo {
            self.alerta_saldo_ativo = false;
        }
    }

    fn avaliar_autonomia(&mut self, leitura: &LeituraConsumo, alertas: &mut Vec<AlertaConsumo>) {
        let (Some(minimo), Some(autonomia)) =
            (self.config.horas_restantes_alerta, leitura.autonomia_horas())
        else {
            return;
        };

        let abaixo = autonomia <= minimo;
        if abaixo && !self.alerta_horas_ativo {
            self.alerta_horas_ativo = true;
            alertas.push(AlertaConsumo {
                tipo: TipoAlertaConsumo::HorasRestantes,
                valor_atual: autonomia,
                limite: minimo,
                mensagem: format!(
                    "Autonomia estimada ({} h) atingiu o mínimo configurado ({} h).",
                    formatar_ptbr(autonomia, 2, false),
                    formatar_ptbr(minimo, 2, false)
                ),
            });
        } else if !abaixo {
            self.alerta_horas_ativo = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Alertas de ajustes (App) e recência
// ---------------------------------------------------------------------------

/// `true` quando a leitura é válida e não passou de `max(5 min, 3 × intervalo)` (`LeituraEhRecente` no App).
pub fn leitura_recente(leitura: &LeituraConsumo, agora: DateTime<Utc>, intervalo: Duration) -> bool {
    if !leitura.valida() {
        return false;
    }
    let janela = JANELA_RECENCIA_MINIMA.max(intervalo.saturating_mul(3));
    let janela = TimeDelta::from_std(janela).unwrap_or(TimeDelta::MAX);
    agora - leitura.lida_em_utc <= janela
}

/// Porte de `ConsumoViewModel.AvaliarAlertasAjustes`: alertas de saldo mínimo (`<`) e taxa máxima (`>`).
///
/// Só dispara com alertas ativos, leitura válida e recente, e sem coletas perdidas seguidas.
/// Devolve as mensagens em pt-BR com separador de milhar (formato `N2` do C#).
pub fn avaliar_alertas_ajustes(
    leitura: &LeituraConsumo,
    alertas: &AlertasConsumo,
    agora: DateTime<Utc>,
    intervalo: Duration,
    leitura_antiga: bool,
) -> Vec<String> {
    let mut mensagens = Vec::new();
    if !alertas.ativos || leitura_antiga || !leitura_recente(leitura, agora, intervalo) {
        return mensagens;
    }

    if let (Some(minimo), Some(saldo)) = (alertas.saldo_minimo, leitura.saldo) {
        if saldo < minimo {
            mensagens.push(format!(
                "Saldo atual ({} UC) está abaixo do mínimo configurado ({} UC).",
                formatar_ptbr(saldo, 2, true),
                formatar_ptbr(minimo, 2, true)
            ));
        }
    }

    if let (Some(maximo), Some(taxa)) = (alertas.taxa_horaria_maxima, leitura.taxa_horaria) {
        if taxa > maximo {
            mensagens.push(format!(
                "Taxa atual ({} UC/h) está acima do máximo configurado ({} UC/h).",
                formatar_ptbr(taxa, 2, true),
                formatar_ptbr(maximo, 2, true)
            ));
        }
    }

    mensagens
}

/// Formata com `casas` decimais e vírgula, como o `ToString` pt-BR do C#.
/// `agrupar` põe ponto como separador de milhar (formato `N2`); sem ele, equivale a `F2`.
fn formatar_ptbr(valor: f64, casas: usize, agrupar: bool) -> String {
    let bruto = format!("{:.*}", casas, valor);
    let (sinal, resto) = match bruto.strip_prefix('-') {
        Some(sem_sinal) => ("-", sem_sinal),
        None => ("", bruto.as_str()),
    };
    let (inteiro, fracao) = match resto.split_once('.') {
        Some((inteiro, fracao)) => (inteiro, Some(fracao)),
        None => (resto, None),
    };
    let inteiro = if agrupar {
        agrupar_milhar(inteiro)
    } else {
        inteiro.to_string()
    };
    match fracao {
        Some(fracao) => format!("{sinal}{inteiro},{fracao}"),
        None => format!("{sinal}{inteiro}"),
    }
}

fn agrupar_milhar(digitos: &str) -> String {
    let mut resultado = String::new();
    for (indice, digito) in digitos.chars().enumerate() {
        if indice > 0 && (digitos.len() - indice).is_multiple_of(3) {
            resultado.push('.');
        }
        resultado.push(digito);
    }
    resultado
}

// ---------------------------------------------------------------------------
// Histórico JSONL
// ---------------------------------------------------------------------------

/// Erros do histórico e do monitor.
#[derive(Debug, thiserror::Error)]
pub enum ErroHistorico {
    #[error("caminho do histórico de consumo vazio")]
    CaminhoVazio,
    #[error("falha de E/S no histórico de consumo '{}': {origem}", .caminho.display())]
    Io {
        caminho: PathBuf,
        #[source]
        origem: io::Error,
    },
    #[error("gravação do histórico de consumo interrompida: {0}")]
    Interrompido(String),
}

/// Registro do histórico (`RegistroHistoricoConsumo` no C#).
#[derive(Debug, Clone, PartialEq)]
pub struct RegistroHistoricoConsumo {
    pub instante_utc: DateTime<Utc>,
    pub estado: EstadoConsumo,
    pub saldo: Option<f64>,
    pub taxa_horaria: Option<f64>,
    pub atribuicoes_ativas: Option<i32>,
    pub mensagem: Option<String>,
}

/// Resultado de [`HistoricoConsumoJsonl::ler_todos`] (`ResultadoLeituraHistorico` no C#).
#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoLeituraHistorico {
    pub registros: Vec<RegistroHistoricoConsumo>,
    pub linhas_corrompidas: usize,
}

/// Formato da linha JSONL, idêntico ao `System.Text.Json` do C# com `CamelCase`:
/// - `estado` é número (o C# não usa conversor de string para enum): 0, 1, 2, 3;
/// - `instanteUtc` é ISO 8601 com offset `+00:00`, fração sem zeros à direita;
/// - `mensagem` é sempre string (o C# grava `""` quando não há mensagem);
/// - campos nulos aparecem como `null`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RegistroJsonl {
    instante_utc: String,
    estado: i32,
    saldo: Option<f64>,
    taxa_horaria: Option<f64>,
    atribuicoes_ativas: Option<i32>,
    mensagem: Option<String>,
}

impl Default for RegistroJsonl {
    /// Valores padrão de campos ausentes, como o STJ do C# (`DateTimeOffset.MinValue`, enum 0).
    fn default() -> Self {
        Self {
            instante_utc: INSTANTE_MINIMO_JSONL.to_string(),
            estado: 0,
            saldo: None,
            taxa_horaria: None,
            atribuicoes_ativas: None,
            mensagem: None,
        }
    }
}

/// Histórico de leituras em JSONL, append-only (`HistoricoConsumoJsonl` no C#).
///
/// Uma linha por leitura, UTF-8 sem BOM. Linhas corrompidas são contadas e ignoradas.
/// A trava é só dentro do processo, como a `lock` do C#.
#[derive(Debug)]
pub struct HistoricoConsumoJsonl {
    caminho: PathBuf,
    trava: Mutex<()>,
}

impl HistoricoConsumoJsonl {
    pub fn new(caminho: impl Into<PathBuf>) -> Result<Self, ErroHistorico> {
        let caminho = caminho.into();
        if caminho.to_string_lossy().trim().is_empty() {
            return Err(ErroHistorico::CaminhoVazio);
        }
        Ok(Self {
            caminho,
            trava: Mutex::new(()),
        })
    }

    pub fn caminho(&self) -> &Path {
        &self.caminho
    }

    /// Anexa uma linha. Não reescreve o arquivo. Cria a pasta se faltar.
    pub fn registrar(&self, leitura: &LeituraConsumo) -> Result<(), ErroHistorico> {
        let registro = RegistroJsonl::de_leitura(leitura);
        let mut linha = serde_json::to_string(&registro)
            .map_err(|erro| self.erro_io(io::Error::new(io::ErrorKind::InvalidData, erro)))?;
        linha.push_str(QUEBRA_DE_LINHA);

        let _guarda = trava(&self.trava);
        if let Some(pasta) = self.caminho.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(pasta).map_err(|origem| self.erro_io(origem))?;
        }

        let mut arquivo = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.caminho)
            .map_err(|origem| self.erro_io(origem))?;
        arquivo
            .write_all(linha.as_bytes())
            .map_err(|origem| self.erro_io(origem))?;
        Ok(())
    }

    /// Lê todas as linhas. Arquivo inexistente vira lista vazia. Linha inválida conta como corrompida.
    pub fn ler_todos(&self) -> Result<ResultadoLeituraHistorico, ErroHistorico> {
        let _guarda = trava(&self.trava);
        if !self.caminho.is_file() {
            return Ok(ResultadoLeituraHistorico {
                registros: Vec::new(),
                linhas_corrompidas: 0,
            });
        }

        let bytes = fs::read(&self.caminho).map_err(|origem| self.erro_io(origem))?;
        let texto_lossy = String::from_utf8_lossy(&bytes);
        // BOM no início do arquivo é ignorado, como o `detectEncodingFromByteOrderMarks` do C#.
        let texto: &str = texto_lossy
            .strip_prefix('\u{feff}')
            .unwrap_or(&texto_lossy);

        let mut registros = Vec::new();
        let mut corrompidas = 0_usize;
        // Aceita \r\n, \n e \r sozinho, como o `ReadLine` do C#.
        for linha in texto.split(['\r', '\n']) {
            if linha.trim().is_empty() {
                continue;
            }
            match decodificar_linha(linha) {
                Some(registro) => registros.push(registro),
                None => corrompidas += 1,
            }
        }

        Ok(ResultadoLeituraHistorico {
            registros,
            linhas_corrompidas: corrompidas,
        })
    }

    fn erro_io(&self, origem: io::Error) -> ErroHistorico {
        ErroHistorico::Io {
            caminho: self.caminho.clone(),
            origem,
        }
    }
}

impl RegistroJsonl {
    /// Porte de `HistoricoConsumoJsonl.Registrar` (montagem do registro).
    fn de_leitura(leitura: &LeituraConsumo) -> Self {
        Self {
            instante_utc: formatar_instante(leitura.lida_em_utc),
            estado: codigo_do_estado(leitura.estado),
            saldo: leitura.saldo,
            taxa_horaria: leitura.taxa_horaria,
            atribuicoes_ativas: leitura.atribuicoes_ativas,
            // C#: `SanitizadorSaidaColab.Sanitizar(null)` devolve string vazia.
            mensagem: Some(sanitizar(leitura.mensagem.as_deref().unwrap_or(""))),
        }
    }
}

/// Decodifica uma linha. `None` equivale ao `JsonException` ou `null` do C#.
fn decodificar_linha(linha: &str) -> Option<RegistroHistoricoConsumo> {
    let bruto: RegistroJsonl = serde_json::from_str(linha).ok()?;
    let instante_utc = DateTime::parse_from_rfc3339(&bruto.instante_utc)
        .ok()?
        .with_timezone(&Utc);
    let estado = estado_do_codigo(bruto.estado)?;
    Some(RegistroHistoricoConsumo {
        instante_utc,
        estado,
        saldo: bruto.saldo,
        taxa_horaria: bruto.taxa_horaria,
        atribuicoes_ativas: bruto.atribuicoes_ativas,
        mensagem: bruto.mensagem,
    })
}

/// Valores do `enum EstadoConsumo` do C#, na ordem de declaração.
fn codigo_do_estado(estado: EstadoConsumo) -> i32 {
    match estado {
        EstadoConsumo::Disponivel => 0,
        EstadoConsumo::AutenticacaoNecessaria => 1,
        EstadoConsumo::Indisponivel => 2,
        EstadoConsumo::FormatoDesconhecido => 3,
    }
}

/// Inverso de [`codigo_do_estado`]. Código fora de 0..=3 é tratado como linha corrompida
/// (o C# aceitaria, mas o enum Rust não tem valor para ele).
fn estado_do_codigo(codigo: i32) -> Option<EstadoConsumo> {
    match codigo {
        0 => Some(EstadoConsumo::Disponivel),
        1 => Some(EstadoConsumo::AutenticacaoNecessaria),
        2 => Some(EstadoConsumo::Indisponivel),
        3 => Some(EstadoConsumo::FormatoDesconhecido),
        _ => None,
    }
}

/// ISO 8601 como o `System.Text.Json` escreve `DateTimeOffset` em UTC: `+00:00`,
/// fração de até 7 dígitos sem zeros à direita.
fn formatar_instante(instante: DateTime<Utc>) -> String {
    let base = instante.format("%Y-%m-%dT%H:%M:%S").to_string();
    let ticks = instante.timestamp_subsec_nanos() / 100;
    if ticks == 0 {
        return format!("{base}+00:00");
    }
    let fracao = format!("{ticks:07}");
    format!("{base}.{}+00:00", fracao.trim_end_matches('0'))
}

fn trava<T>(valor: &Mutex<T>) -> MutexGuard<'_, T> {
    valor.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------------------------------------------------------------------------
// Consulta de `colab usage` e laço do monitor
// ---------------------------------------------------------------------------

/// Como chamar `colab usage` no WSL: `wsl.exe -d <distro> -- bash -lc "colab usage"`,
/// com entrada fechada e tempo limite (`ColabAdaptador.ConsultarConsumoAsync`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FonteConsumo {
    pub executavel_wsl: String,
    pub distro: String,
    pub tempo_limite: Duration,
}

impl FonteConsumo {
    pub fn new(distro: impl Into<String>) -> Self {
        Self {
            executavel_wsl: "wsl.exe".to_string(),
            distro: distro.into(),
            tempo_limite: TEMPO_LIMITE_CONSUMO_PADRAO,
        }
    }

    pub fn requisicao(&self) -> RequisicaoProcesso {
        RequisicaoProcesso {
            executavel: self.executavel_wsl.clone(),
            argumentos: vec![
                "-d".to_string(),
                self.distro.clone(),
                "--".to_string(),
                "bash".to_string(),
                "-lc".to_string(),
                "colab usage".to_string(),
            ],
            manter_entrada_aberta: false,
            tempo_limite: Some(self.tempo_limite),
            ..RequisicaoProcesso::default()
        }
    }
}

/// Executa `colab usage` e devolve a leitura analisada (`ConsultarConsumoAsync` no C#).
///
/// Tempo esgotado ainda vira `AutenticacaoNecessaria` se a saída pedir login. Falha de
/// execução vira `Indisponivel` com mensagem sanitizada, nunca saldo zero.
/// O instante da leitura é tirado do relógio depois da execução, como no C#.
pub async fn consultar_consumo<E, R>(
    executor: &E,
    fonte: &FonteConsumo,
    cancelamento: &CancellationToken,
    relogio: &R,
) -> LeituraConsumo
where
    E: ExecutorAssincrono,
    R: Fn() -> DateTime<Utc> + Send + Sync,
{
    let resultado = executor.executar(&fonte.requisicao(), cancelamento).await;
    let instante = relogio();

    let linhas: Vec<&str> = resultado
        .linhas_stdout
        .iter()
        .chain(resultado.linhas_stderr.iter())
        .map(String::as_str)
        .collect();

    if resultado.estado == EstadoExecucaoProcesso::TempoEsgotado {
        let parcial = AnalisadorConsumoColab::analisar(
            linhas.iter().copied(),
            resultado.codigo_saida,
            instante.fixed_offset(),
        );
        if parcial.estado == EstadoConsumo::AutenticacaoNecessaria {
            return parcial;
        }
    }

    if resultado.estado != EstadoExecucaoProcesso::Concluido {
        let detalhe = match resultado.estado {
            EstadoExecucaoProcesso::ExecutavelAusente => "WSL não encontrado para consultar consumo.",
            EstadoExecucaoProcesso::TempoEsgotado => "Tempo esgotado ao consultar consumo do Colab.",
            EstadoExecucaoProcesso::Cancelado => "Consulta de consumo cancelada.",
            _ => "Falha ao executar colab usage.",
        };
        return LeituraConsumo {
            estado: EstadoConsumo::Indisponivel,
            saldo: None,
            taxa_horaria: None,
            atribuicoes_ativas: None,
            lida_em_utc: instante,
            mensagem: Some(sanitizar(detalhe)),
            avisos: Vec::new(),
        };
    }

    AnalisadorConsumoColab::analisar(
        linhas.iter().copied(),
        resultado.codigo_saida,
        instante.fixed_offset(),
    )
}

/// Evento enviado pelo laço de monitoramento a cada coleta.
#[derive(Debug)]
pub enum EventoConsumo {
    /// Coleta registrada. `leitura` é a leitura analisada (use-a com [`avaliar_alertas_ajustes`]).
    Atualizado {
        leitura: LeituraConsumo,
        registro: ResultadoRegistro,
        resumo: ResumoConsumoSessao,
        leitura_antiga: bool,
    },
    /// O histórico não pôde gravar a leitura. O laço continua com a espera normal.
    FalhaRegistro(ErroHistorico),
}

/// Laço assíncrono de consulta periódica (`LoopPollingAsync` no C#).
///
/// Espera `intervalo`, consulta, registra e repete. Se a leitura falhou, a espera seguinte
/// vem do recuo exponencial do monitor. A espera começa só depois de terminar a consulta,
/// então leituras nunca se sobrepõem. Para quando `cancelamento` é cancelado ou quando o
/// receptor de `eventos` é fechado.
///
/// Não verifica se a sessão do Colab continua ativa: quem chama cancela o token nesse caso.
pub async fn executar_monitoramento<E, R>(
    executor: &E,
    monitor: &mut MonitorConsumo,
    fonte: &FonteConsumo,
    intervalo: Duration,
    relogio: &R,
    cancelamento: &CancellationToken,
    eventos: &mpsc::Sender<EventoConsumo>,
) where
    E: ExecutorAssincrono,
    R: Fn() -> DateTime<Utc> + Send + Sync,
{
    let mut espera = intervalo;
    loop {
        tokio::select! {
            () = cancelamento.cancelled() => break,
            () = tokio::time::sleep(espera) => {}
        }

        let leitura = consultar_consumo(executor, fonte, cancelamento, relogio).await;
        if cancelamento.is_cancelled() {
            break;
        }

        let evento = match monitor.registrar_leitura(leitura.clone()).await {
            Ok(registro) => {
                espera = registro.proximo_recuo.unwrap_or(intervalo);
                let resumo = monitor.obter_resumo();
                let leitura_antiga = monitor.leitura_antiga();
                EventoConsumo::Atualizado {
                    leitura,
                    registro,
                    resumo,
                    leitura_antiga,
                }
            }
            Err(erro) => {
                espera = intervalo;
                EventoConsumo::FalhaRegistro(erro)
            }
        };

        if eventos.send(evento).await.is_err() {
            break;
        }
    }
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod testes {
    use super::*;
    use crate::processos::falso::ExecutorFalso;
    use crate::processos::{EstadoExecucaoProcesso, ResultadoProcesso};
    use chrono::TimeZone;
    use tempfile::TempDir;

    fn base_utc() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
            .single()
            .expect("data válida")
    }

    fn valida(saldo: f64, taxa: f64, atribuicoes: i32, lida: DateTime<Utc>) -> LeituraConsumo {
        LeituraConsumo {
            estado: EstadoConsumo::Disponivel,
            saldo: Some(saldo),
            taxa_horaria: Some(taxa),
            atribuicoes_ativas: Some(atribuicoes),
            lida_em_utc: lida,
            mensagem: None,
            avisos: Vec::new(),
        }
    }

    fn invalida(lida: DateTime<Utc>, mensagem: &str) -> LeituraConsumo {
        LeituraConsumo {
            estado: EstadoConsumo::Indisponivel,
            saldo: None,
            taxa_horaria: None,
            atribuicoes_ativas: None,
            lida_em_utc: lida,
            mensagem: Some(mensagem.to_string()),
            avisos: Vec::new(),
        }
    }

    fn minutos(n: i64) -> TimeDelta {
        TimeDelta::minutes(n)
    }

    fn linhas_validas(saldo: &str, taxa: &str) -> Vec<String> {
        vec![
            format!("Current balance: {saldo} compute units"),
            format!("Usage rate: {taxa}/hr"),
            "Active assignments: 1".to_string(),
        ]
    }

    // -- Calculadora ---------------------------------------------------------

    /// C#: `ConsumoTests.Calculadora_20MinA4Virgula2UcHora_IgualA1Virgula4Uc`.
    #[test]
    fn calculadora_20min_a_4_virgula_2_uc_hora_igual_a_1_virgula_4_uc() {
        let l1 = valida(100.00, 4.20, 1, base_utc());
        let l2 = valida(98.60, 4.20, 1, base_utc() + minutos(20));

        let resumo = calcular_consumo(&[l1, l2], Duration::from_secs(30 * 60));

        assert_eq!(resumo.estimativa_sessao, 1.4);
        assert_eq!(resumo.delta_saldo, -1.4);
        assert_eq!(resumo.total_recargas, 0.0);
        assert_eq!(resumo.lacunas, 0);
        assert!(!resumo.total_compartilhado);
    }

    /// C#: `ConsumoTests.Calculadora_Recarga_DuasSessoes_ELacuna`.
    #[test]
    fn calculadora_recarga_duas_sessoes_e_lacuna() {
        let l1 = valida(10.0, 3.0, 1, base_utc());
        let l2 = valida(109.5, 3.0, 2, base_utc() + minutos(10));
        let l3 = valida(105.0, 3.0, 2, base_utc() + minutos(120));

        let resumo = calcular_consumo(&[l1, l2, l3], Duration::from_secs(30 * 60));

        assert_eq!(resumo.estimativa_sessao, 0.5);
        assert_eq!(resumo.total_recargas, 99.5);
        assert_eq!(resumo.delta_saldo, 95.0);
        assert_eq!(resumo.lacunas, 1);
        assert!(resumo.total_compartilhado);
    }

    /// Complemento (sem análogo C#): inválidas são ignoradas e a ordem vem do instante, não da lista.
    #[test]
    fn calculadora_ignora_invalidas_e_ordena_por_instante() {
        let tarde = valida(8.0, 2.0, 1, base_utc() + minutos(20));
        let cedo = valida(10.0, 2.0, 1, base_utc());
        let ruido = invalida(base_utc() + minutos(10), "erro");

        let resumo = calcular_consumo(&[tarde, ruido, cedo], Duration::from_secs(30 * 60));

        // 2 UC/h durante 1/3 h = 0,6666… (C# decimal teria mais casas; aqui 9 casas).
        assert_eq!(resumo.estimativa_sessao, 0.666_666_667);
        assert_eq!(resumo.delta_saldo, -2.0);
    }

    /// Complemento (sem análogo C#): sem leituras válidas, tudo zero e sem lacuna.
    #[test]
    fn calculadora_sem_leituras_validas_zera_tudo() {
        let resumo = calcular_consumo(&[invalida(base_utc(), "erro")], LIMITE_LACUNA_PADRAO);

        assert_eq!(
            resumo,
            ResumoConsumoSessao {
                estimativa_sessao: 0.0,
                delta_saldo: 0.0,
                total_recargas: 0.0,
                lacunas: 0,
                total_compartilhado: false,
            }
        );
    }

    // -- Recuo ---------------------------------------------------------------

    /// Complemento (sem análogo C#): regras de construção do `PoliticaRecuoExponencial`.
    #[test]
    fn recuo_normaliza_limites_como_o_csharp() {
        let mut zero = PoliticaRecuoExponencial::new(Duration::ZERO, Duration::from_secs(5));
        assert_eq!(zero.registrar_falha(), Duration::from_secs(1));

        let mut maximo_menor =
            PoliticaRecuoExponencial::new(Duration::from_secs(10), Duration::from_secs(3));
        assert_eq!(maximo_menor.registrar_falha(), Duration::from_secs(10));
        assert_eq!(maximo_menor.registrar_falha(), Duration::from_secs(10));
        maximo_menor.registrar_sucesso();
        assert_eq!(maximo_menor.falhas_consecutivas(), 0);
    }

    // -- Monitor -------------------------------------------------------------

    /// C#: `ConsumoTests.MonitorConsumo_AlertaUmaVezPorCruzamento_LeituraAntigaERecuoExponencial`.
    #[tokio::test]
    async fn monitor_alerta_uma_vez_por_cruzamento_leitura_antiga_e_recuo_exponencial() {
        let mut monitor = MonitorConsumo::new(
            ConfiguracaoMonitoramentoConsumo {
                saldo_minimo_alerta: Some(20.0),
                horas_restantes_alerta: Some(5.0),
                recuo_inicial: Duration::from_secs(10),
                recuo_maximo: Duration::from_secs(30),
                coletas_perdidas_para_leitura_antiga: 2,
                ..ConfiguracaoMonitoramentoConsumo::default()
            },
            None,
        );

        let r1 = monitor.registrar_leitura(valida(15.0, 5.0, 1, base_utc())).await.unwrap();
        assert_eq!(r1.proximo_recuo, None);
        assert_eq!(r1.alertas.len(), 2);

        let r2 = monitor
            .registrar_leitura(valida(14.0, 5.0, 1, base_utc() + minutos(1)))
            .await
            .unwrap();
        assert!(r2.alertas.is_empty());

        let invalida_1 = invalida(base_utc() + minutos(2), "erro");
        let r3 = monitor.registrar_leitura(invalida_1.clone()).await.unwrap();
        assert!(!monitor.leitura_antiga());
        assert_eq!(r3.proximo_recuo, Some(Duration::from_secs(10)));

        let r4 = monitor.registrar_leitura(invalida_1.clone()).await.unwrap();
        assert!(monitor.leitura_antiga());
        assert_eq!(r4.proximo_recuo, Some(Duration::from_secs(20)));

        let r5 = monitor.registrar_leitura(invalida_1.clone()).await.unwrap();
        assert_eq!(r5.proximo_recuo, Some(Duration::from_secs(30)));

        let r6 = monitor.registrar_leitura(invalida_1).await.unwrap();
        assert_eq!(r6.proximo_recuo, Some(Duration::from_secs(30)));
    }

    /// Complemento (sem análogo C#): a autonomia alerta de novo só depois de sair do limite.
    #[tokio::test]
    async fn monitor_autonomia_rearma_depois_de_sair_do_limite() {
        let mut monitor = MonitorConsumo::new(
            ConfiguracaoMonitoramentoConsumo {
                horas_restantes_alerta: Some(2.0),
                ..ConfiguracaoMonitoramentoConsumo::default()
            },
            None,
        );

        let abaixo = monitor.registrar_leitura(valida(4.0, 2.0, 1, base_utc())).await.unwrap();
        assert_eq!(abaixo.alertas.len(), 1);
        assert_eq!(abaixo.alertas[0].tipo, TipoAlertaConsumo::HorasRestantes);
        assert_eq!(
            abaixo.alertas[0].mensagem,
            "Autonomia estimada (2,00 h) atingiu o mínimo configurado (2,00 h)."
        );

        let acima = monitor
            .registrar_leitura(valida(10.0, 2.0, 1, base_utc() + minutos(1)))
            .await
            .unwrap();
        assert!(acima.alertas.is_empty());

        let de_novo = monitor
            .registrar_leitura(valida(3.0, 2.0, 1, base_utc() + minutos(2)))
            .await
            .unwrap();
        assert_eq!(de_novo.alertas.len(), 1);
    }

    /// Complemento (sem análogo C#): leitura inválida não substitui a última válida.
    #[tokio::test]
    async fn monitor_invalida_nao_substitui_ultima_valida() {
        let mut monitor = MonitorConsumo::new(ConfiguracaoMonitoramentoConsumo::default(), None);
        let boa = valida(7.0, 1.0, 1, base_utc());
        monitor.registrar_leitura(boa.clone()).await.unwrap();
        monitor
            .registrar_leitura(invalida(base_utc() + minutos(1), "erro"))
            .await
            .unwrap();

        assert_eq!(monitor.ultima_leitura_valida(), Some(&boa));
        assert_eq!(monitor.coletas_perdidas_consecutivas(), 1);
    }

    /// Complemento (sem análogo C#): se a gravação falha, o erro volta e alertas/recuo não mudam.
    #[tokio::test]
    async fn monitor_falha_de_historico_devolve_erro_sem_mudar_estado() {
        let pasta = TempDir::new().unwrap();
        // Um arquivo no lugar da pasta faz o `create_dir_all` do histórico falhar.
        let bloqueio = pasta.path().join("bloqueio");
        fs::write(&bloqueio, "x").unwrap();
        let historico = HistoricoConsumoJsonl::new(bloqueio.join("consumo.jsonl")).unwrap();
        let mut monitor = MonitorConsumo::new(
            ConfiguracaoMonitoramentoConsumo {
                saldo_minimo_alerta: Some(20.0),
                ..ConfiguracaoMonitoramentoConsumo::default()
            },
            Some(Arc::new(historico)),
        );

        let erro = monitor.registrar_leitura(valida(5.0, 1.0, 1, base_utc())).await;

        assert!(matches!(erro, Err(ErroHistorico::Io { .. })));
        assert!(monitor.ultima_leitura_valida().is_none());
        assert_eq!(monitor.obter_resumo().lacunas, 0);
    }

    // -- Histórico JSONL -----------------------------------------------------

    /// C#: `ConsumoTests.HistoricoJsonl_AppendUtcEIgnoraLinhaCorrompidaComContagem`.
    #[test]
    fn historico_jsonl_append_utc_e_ignora_linha_corrompida_com_contagem() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("consumo.jsonl");
        let historico = HistoricoConsumoJsonl::new(&caminho).unwrap();

        let primeira = valida(50.5, 2.5, 1, base_utc());
        historico.registrar(&primeira).unwrap();

        let mut anexo = fs::OpenOptions::new().append(true).open(&caminho).unwrap();
        anexo.write_all(b"{linha corrompida\n").unwrap();
        drop(anexo);

        let segunda = invalida(base_utc() + minutos(5), "falha https://oauth.example a@b.com");
        historico.registrar(&segunda).unwrap();

        let lido = historico.ler_todos().unwrap();

        assert_eq!(lido.registros.len(), 2);
        assert_eq!(lido.linhas_corrompidas, 1);
        assert_eq!(lido.registros[0].instante_utc, base_utc());
        let mensagem = lido.registros[1].mensagem.clone().unwrap_or_default();
        assert!(!mensagem.contains("oauth.example"), "{mensagem}");
        assert!(!mensagem.contains("a@b.com"), "{mensagem}");
    }

    /// Complemento (sem análogo C#): formato escrito igual ao `System.Text.Json` do WPF.
    #[test]
    fn historico_formato_de_linha_igual_ao_do_wpf() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("consumo.jsonl");
        let historico = HistoricoConsumoJsonl::new(&caminho).unwrap();

        let mut leitura = valida(50.5, 2.5, 1, base_utc());
        leitura.mensagem = None;
        historico.registrar(&leitura).unwrap();

        let texto = fs::read_to_string(&caminho).unwrap();
        let esperado = concat!(
            r#"{"instanteUtc":"2026-12-20T12:00:00+00:00","estado":0,"saldo":50.5,"#,
            r#""taxaHoraria":2.5,"atribuicoesAtivas":1,"mensagem":""}"#
        );
        assert_eq!(texto, format!("{esperado}{QUEBRA_DE_LINHA}"));
        assert!(!texto.starts_with('\u{feff}'));
    }

    /// Complemento (sem análogo C#): linha escrita pelo WPF (BOM, CRLF, fração de segundo, offset -03:00) é lida.
    #[test]
    fn historico_le_linha_escrita_pelo_wpf() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("consumo.jsonl");
        let conteudo = concat!(
            "\u{feff}",
            r#"{"instanteUtc":"2026-12-20T09:00:00.1234567-03:00","estado":2,"saldo":null,"taxaHoraria":null,"atribuicoesAtivas":null,"mensagem":"Falha"}"#,
            "\r\n",
            "\r\n",
            r#"{"instanteUtc":"2026-12-20T12:30:00+00:00","estado":0,"saldo":1.25,"taxaHoraria":0.5,"atribuicoesAtivas":2,"mensagem":""}"#,
            "\r\n"
        );
        fs::write(&caminho, conteudo).unwrap();

        let lido = HistoricoConsumoJsonl::new(&caminho).unwrap().ler_todos().unwrap();

        assert_eq!(lido.linhas_corrompidas, 0);
        assert_eq!(lido.registros.len(), 2);
        assert_eq!(lido.registros[0].estado, EstadoConsumo::Indisponivel);
        assert_eq!(lido.registros[0].saldo, None);
        assert_eq!(
            lido.registros[0].instante_utc,
            Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap()
                + TimeDelta::nanoseconds(123_456_700)
        );
        assert_eq!(lido.registros[1].atribuicoes_ativas, Some(2));
        assert_eq!(lido.registros[1].mensagem.as_deref(), Some(""));
    }

    /// Complemento (sem análogo C#): anexar não reescreve o conteúdo que já existia.
    #[test]
    fn historico_anexa_sem_reescrever_o_arquivo() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("consumo.jsonl");
        let anterior = "linha antiga que não é JSON\n";
        fs::write(&caminho, anterior).unwrap();

        let historico = HistoricoConsumoJsonl::new(&caminho).unwrap();
        historico.registrar(&valida(1.0, 1.0, 1, base_utc())).unwrap();

        let texto = fs::read_to_string(&caminho).unwrap();
        assert!(texto.starts_with(anterior));
        assert_eq!(historico.ler_todos().unwrap().linhas_corrompidas, 1);
    }

    /// Complemento (sem análogo C#): estado fora do enum e data sem offset são corrompidos.
    #[test]
    fn historico_estado_desconhecido_e_data_sem_offset_sao_corrompidos() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("consumo.jsonl");
        fs::write(
            &caminho,
            concat!(
                r#"{"instanteUtc":"2026-12-20T12:00:00+00:00","estado":9}"#,
                "\n",
                r#"{"instanteUtc":"2026-12-20T12:00:00","estado":0}"#,
                "\n",
                "null\n",
                r#"{"instanteUtc":"2026-12-20T12:00:00+00:00","estado":1.0}"#,
                "\n"
            ),
        )
        .unwrap();

        let lido = HistoricoConsumoJsonl::new(&caminho).unwrap().ler_todos().unwrap();

        assert!(lido.registros.is_empty());
        assert_eq!(lido.linhas_corrompidas, 4);
    }

    /// Complemento (sem análogo C#): arquivo inexistente é histórico vazio; pasta é criada na primeira gravação.
    #[test]
    fn historico_inexistente_e_pasta_nova() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("a").join("b").join("consumo.jsonl");
        let historico = HistoricoConsumoJsonl::new(&caminho).unwrap();

        let vazio = historico.ler_todos().unwrap();
        assert!(vazio.registros.is_empty());
        assert_eq!(vazio.linhas_corrompidas, 0);

        historico.registrar(&valida(1.0, 1.0, 1, base_utc())).unwrap();
        assert_eq!(historico.ler_todos().unwrap().registros.len(), 1);
    }

    /// Complemento (sem análogo C#): caminho vazio é recusado, como o `ArgumentException` do C#.
    #[test]
    fn historico_recusa_caminho_vazio() {
        assert!(matches!(
            HistoricoConsumoJsonl::new("   "),
            Err(ErroHistorico::CaminhoVazio)
        ));
    }

    // -- Consulta de `colab usage` ------------------------------------------

    /// Complemento (sem análogo C#): requisição igual à do `ColabAdaptador` (bash -lc, entrada fechada, 75 s).
    #[tokio::test]
    async fn consulta_monta_requisicao_bash_lc_com_entrada_fechada() {
        let executor = ExecutorFalso::new();
        executor.responder(ResultadoProcesso::concluido(0, linhas_validas("1.00", "2.00")));
        let fonte = FonteConsumo::new("Ubuntu");

        let leitura = consultar_consumo(&executor, &fonte, &CancellationToken::new(), &base_utc_relogio).await;

        assert_eq!(leitura.estado, EstadoConsumo::Disponivel);
        let chamadas = executor.chamadas();
        assert_eq!(chamadas.len(), 1);
        assert_eq!(chamadas[0].executavel, "wsl.exe");
        assert_eq!(
            chamadas[0].argumentos,
            ["-d", "Ubuntu", "--", "bash", "-lc", "colab usage"]
        );
        assert!(!chamadas[0].manter_entrada_aberta);
        assert_eq!(chamadas[0].tempo_limite, Some(Duration::from_secs(75)));
    }

    fn base_utc_relogio() -> DateTime<Utc> {
        base_utc()
    }

    /// Complemento (sem análogo C#): tempo esgotado com pedido de login vira `AutenticacaoNecessaria`.
    #[tokio::test]
    async fn consulta_tempo_esgotado_com_login_pedido_vira_autenticacao() {
        let executor = ExecutorFalso::new();
        executor.responder(ResultadoProcesso {
            estado: EstadoExecucaoProcesso::TempoEsgotado,
            codigo_saida: None,
            linhas_stdout: vec!["Enter authorization code:".to_string()],
            linhas_stderr: Vec::new(),
            mensagem_erro: None,
        });

        let leitura = consultar_consumo(
            &executor,
            &FonteConsumo::new("Ubuntu"),
            &CancellationToken::new(),
            &base_utc_relogio,
        )
        .await;

        assert_eq!(leitura.estado, EstadoConsumo::AutenticacaoNecessaria);
        assert_eq!(leitura.saldo, None);
    }

    /// Complemento (sem análogo C#): cada falha de execução tem sua mensagem e nunca vira saldo zero.
    #[tokio::test]
    async fn consulta_falhas_de_execucao_viram_indisponivel_com_mensagem() {
        let casos = [
            (EstadoExecucaoProcesso::ExecutavelAusente, "WSL não encontrado para consultar consumo."),
            (EstadoExecucaoProcesso::TempoEsgotado, "Tempo esgotado ao consultar consumo do Colab."),
            (EstadoExecucaoProcesso::Cancelado, "Consulta de consumo cancelada."),
            (EstadoExecucaoProcesso::FalhaAoIniciar, "Falha ao executar colab usage."),
        ];

        for (estado, mensagem) in casos {
            let executor = ExecutorFalso::new();
            executor.responder(ResultadoProcesso {
                estado,
                codigo_saida: None,
                linhas_stdout: Vec::new(),
                linhas_stderr: Vec::new(),
                mensagem_erro: None,
            });

            let leitura = consultar_consumo(
                &executor,
                &FonteConsumo::new("Ubuntu"),
                &CancellationToken::new(),
                &base_utc_relogio,
            )
            .await;

            assert_eq!(leitura.estado, EstadoConsumo::Indisponivel, "{estado:?}");
            assert_eq!(leitura.saldo, None, "{estado:?}");
            assert_eq!(leitura.mensagem.as_deref(), Some(mensagem), "{estado:?}");
        }
    }

    /// Complemento (sem análogo C#): sem resposta programada, o `ExecutorFalso` devolve falha de início.
    #[tokio::test]
    async fn consulta_sem_resposta_programada_e_indisponivel() {
        let leitura = consultar_consumo(
            &ExecutorFalso::new(),
            &FonteConsumo::new("Ubuntu"),
            &CancellationToken::new(),
            &base_utc_relogio,
        )
        .await;

        assert_eq!(leitura.estado, EstadoConsumo::Indisponivel);
    }

    // -- Laço do monitor (relógio controlado) -------------------------------

    /// Espera o intervalo, respeita o recuo após falhas e nunca sobrepõe leituras.
    /// Com o relógio do tokio pausado, os instantes são exatos: 60 s, 70 s, 90 s, 120 s.
    #[tokio::test(start_paused = true)]
    async fn laco_respeita_intervalo_e_recuo_com_relogio_controlado() {
        let executor = ExecutorFalso::new();
        for _ in 0..3 {
            executor.responder(ResultadoProcesso::concluido(
                1,
                vec!["[colab] Warning: failed to fetch compute-unit info".to_string()],
            ));
        }
        executor.responder(ResultadoProcesso::concluido(0, linhas_validas("100.00", "2.00")));

        let inicio = tokio::time::Instant::now();
        let base = base_utc();
        let relogio = move || base + TimeDelta::from_std(inicio.elapsed()).expect("duração válida");

        let mut monitor = MonitorConsumo::new(
            ConfiguracaoMonitoramentoConsumo {
                recuo_inicial: Duration::from_secs(10),
                recuo_maximo: Duration::from_secs(30),
                ..ConfiguracaoMonitoramentoConsumo::default()
            },
            None,
        );
        let fonte = FonteConsumo::new("Ubuntu");
        let cancelamento = CancellationToken::new();
        let (tx, mut rx) = mpsc::channel(16);

        let laco = executar_monitoramento(
            &executor,
            &mut monitor,
            &fonte,
            Duration::from_secs(60),
            &relogio,
            &cancelamento,
            &tx,
        );
        let coleta = async {
            let mut instantes = Vec::new();
            while instantes.len() < 4 {
                match rx.recv().await {
                    Some(EventoConsumo::Atualizado { leitura, .. }) => {
                        instantes.push((leitura.lida_em_utc - base).num_seconds());
                    }
                    Some(EventoConsumo::FalhaRegistro(erro)) => panic!("falha inesperada: {erro}"),
                    None => break,
                }
            }
            cancelamento.cancel();
            instantes
        };

        let ((), instantes) = tokio::join!(laco, coleta);

        assert_eq!(instantes, vec![60, 70, 90, 120]);
        assert_eq!(executor.chamadas().len(), 4);
    }

    /// Cancelar antes da primeira espera encerra o laço sem consultar.
    #[tokio::test(start_paused = true)]
    async fn laco_cancelado_nao_consulta() {
        let executor = ExecutorFalso::new();
        let mut monitor = MonitorConsumo::new(ConfiguracaoMonitoramentoConsumo::default(), None);
        let cancelamento = CancellationToken::new();
        cancelamento.cancel();
        let (tx, _rx) = mpsc::channel(4);

        executar_monitoramento(
            &executor,
            &mut monitor,
            &FonteConsumo::new("Ubuntu"),
            Duration::from_secs(60),
            &base_utc_relogio,
            &cancelamento,
            &tx,
        )
        .await;

        assert!(executor.chamadas().is_empty());
    }

    /// Fechar o receptor encerra o laço na primeira tentativa de envio.
    #[tokio::test(start_paused = true)]
    async fn laco_para_quando_receptor_fecha() {
        let executor = ExecutorFalso::new();
        executor.responder(ResultadoProcesso::concluido(0, linhas_validas("5.00", "1.00")));
        let mut monitor = MonitorConsumo::new(ConfiguracaoMonitoramentoConsumo::default(), None);
        let (tx, rx) = mpsc::channel(4);
        drop(rx);

        executar_monitoramento(
            &executor,
            &mut monitor,
            &FonteConsumo::new("Ubuntu"),
            Duration::from_secs(60),
            &base_utc_relogio,
            &CancellationToken::new(),
            &tx,
        )
        .await;

        assert_eq!(executor.chamadas().len(), 1);
    }

    // -- Alertas de ajustes (App) -------------------------------------------

    /// Complemento (sem análogo C#): comparação estrita e formato `N2` pt-BR com milhar.
    #[test]
    fn alertas_ajustes_usam_comparacao_estrita_e_formato_ptbr() {
        let agora = base_utc();
        let leitura = valida(1_234.5, 3.0, 1, agora);
        let cfg = AlertasConsumo {
            saldo_minimo: Some(1_234.5),
            taxa_horaria_maxima: Some(2.5),
            ..AlertasConsumo::default()
        };

        // Saldo igual ao mínimo não alerta (estrito); taxa 3,00 > 2,50 alerta.
        let mensagens = avaliar_alertas_ajustes(&leitura, &cfg, agora, Duration::from_secs(30), false);
        assert_eq!(
            mensagens,
            vec!["Taxa atual (3,00 UC/h) está acima do máximo configurado (2,50 UC/h).".to_string()]
        );

        let cfg_saldo = AlertasConsumo {
            saldo_minimo: Some(2_000.0),
            ..AlertasConsumo::default()
        };
        let mensagens = avaliar_alertas_ajustes(&leitura, &cfg_saldo, agora, Duration::from_secs(30), false);
        assert_eq!(
            mensagens,
            vec!["Saldo atual (1.234,50 UC) está abaixo do mínimo configurado (2.000,00 UC).".to_string()]
        );
    }

    /// Complemento (sem análogo C#): sem alerta quando desativado, leitura antiga ou não recente.
    #[test]
    fn alertas_ajustes_respeitam_ativos_antiguidade_e_recencia() {
        let agora = base_utc();
        let leitura = valida(1.0, 9.0, 1, agora);
        let cfg = AlertasConsumo {
            saldo_minimo: Some(5.0),
            taxa_horaria_maxima: Some(1.0),
            ..AlertasConsumo::default()
        };
        let intervalo = Duration::from_secs(30);

        let desativado = AlertasConsumo { ativos: false, ..cfg.clone() };
        assert!(avaliar_alertas_ajustes(&leitura, &desativado, agora, intervalo, false).is_empty());
        assert!(avaliar_alertas_ajustes(&leitura, &cfg, agora, intervalo, true).is_empty());

        let depois = agora + minutos(6);
        assert!(avaliar_alertas_ajustes(&leitura, &cfg, depois, intervalo, false).is_empty());
        assert!(!avaliar_alertas_ajustes(&leitura, &cfg, agora + minutos(4), intervalo, false).is_empty());
        assert!(!leitura_recente(&invalida(agora, "x"), agora, intervalo));
    }
}
