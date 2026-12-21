//! Comandos de consumo de UC: leitura avulsa, monitoramento contínuo e histórico.
//!
//! Regras de apresentação (estado da leitura, aviso, alertas) seguem o `ConsumoViewModel`
//! do WPF. A montagem é uma função pura ([`montar_atualizacao`]) para ser testada sem Tauri.
//!
//! Eventos: cada coleta do monitoramento sai em `consumo://evento` com o identificador da
//! operação (`operacao`), para a interface ignorar eventos de operações antigas.

use std::sync::Arc;
use std::time::Duration;

use central_core::ajustes::AlertasConsumo;
use central_core::analisadores::consumo::{EstadoConsumo, LeituraConsumo};
use central_core::consumo::{
    avaliar_alertas_ajustes, consultar_consumo, executar_monitoramento, AlertaConsumo,
    EventoConsumo, FonteConsumo, MonitorConsumo, RegistroHistoricoConsumo, ResumoConsumoSessao,
};
use central_core::processos::ExecutorProcesso;
use central_core::DISTRO_PADRAO;
use chrono::{DateTime, Utc};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{mpsc, OwnedMutexGuard};

use crate::estado::{bloquear, Compartilhado, EstadoApp};

/// Nome do evento emitido a cada coleta do monitoramento.
pub const EVENTO_CONSUMO: &str = "consumo://evento";
/// Versão do contrato de resposta lido pela interface (`contratos.ts`).
pub const VERSAO_CONTRATO: u8 = 1;

const LIMITE_HISTORICO_PADRAO: u32 = 500;
const LIMITE_HISTORICO_MAXIMO: u32 = 5000;
const MENSAGEM_OCUPADO: &str = "O monitoramento contínuo está ativo ou outra consulta está em andamento. Pare o monitoramento para consultar agora, ou aguarde a próxima coleta.";
const MENSAGEM_GRAVAR_HISTORICO: &str = "Não foi possível gravar o histórico de consumo";
const TEXTO_LOGIN: &str =
    "Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.";
const TEXTO_INDISPONIVEL: &str = "Consumo indisponível no momento.";
const TEXTO_FORMATO: &str = "Não foi possível interpretar o retorno do consumo.";

/// Estado de apresentação da leitura (`EstadoLeituraTexto` do WPF, sem o texto).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoLeituraConsumo {
    Disponivel,
    DisponivelCompartilhado,
    LeituraAntiga,
    LoginNecessario,
    Indisponivel,
    FormatoDesconhecido,
}

/// Leitura crua de `colab usage`, com a autonomia calculada (estimativa).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeituraDto {
    pub estado: EstadoConsumo,
    pub saldo: Option<f64>,
    pub taxa_horaria: Option<f64>,
    pub atribuicoes_ativas: Option<i32>,
    pub autonomia_horas: Option<f64>,
    pub lida_em_utc: DateTime<Utc>,
    pub mensagem: Option<String>,
    pub valida: bool,
    pub total_compartilhado: bool,
}

/// Última leitura válida, mostrada como "(antiga)" quando a coleta falha.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UltimaValidaDto {
    pub saldo: f64,
    pub taxa_horaria: f64,
    pub atribuicoes_ativas: i32,
    pub autonomia_horas: Option<f64>,
    pub lida_em_utc: DateTime<Utc>,
}

/// Gasto estimado da sessão (`ResumoConsumoSessao` do core).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumoDto {
    pub estimativa_sessao: f64,
    pub delta_saldo: f64,
    pub total_recargas: f64,
    pub lacunas: usize,
    pub total_compartilhado: bool,
}

/// Aviso exibido na página. Hoje só há nível de atenção; erros de comando vão como `Err`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvisoConsumo {
    pub nivel: NivelAvisoConsumo,
    pub texto: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NivelAvisoConsumo {
    Atencao,
}

/// Resultado de uma coleta (avulsa ou do monitoramento), pronto para a interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtualizacaoConsumo {
    pub versao_contrato: u8,
    pub operacao: String,
    pub leitura: LeituraDto,
    pub ultima_valida: Option<UltimaValidaDto>,
    pub leitura_antiga: bool,
    pub leituras_validas: u32,
    pub resumo: ResumoDto,
    pub estado_leitura: EstadoLeituraConsumo,
    pub aviso: Option<AvisoConsumo>,
    /// Espera até a próxima coleta quando esta falhou (recuo exponencial).
    pub proxima_espera_ms: Option<u64>,
}

/// Evento de `consumo://evento`. O campo `tipo` discrimina o formato.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum EventoConsumoDto {
    // Boxed: a atualização é grande e o enum inteiro não deve crescer para todos os variantes.
    // serde serializa `Box<T>` como `T`, então o JSON enviado à interface não muda.
    Atualizado(Box<AtualizacaoConsumo>),
    /// Fim de uma consulta avulsa. O resultado já está no estado; a página aberta só atualiza a tela.
    ConsultaAvulsa(Box<AtualizacaoConsumo>),
    /// A consulta avulsa terminou sem resultado gravado (ex.: histórico não gravado). Destrava a página.
    ConsultaAvulsaFalhou { operacao: String, mensagem: String },
    FalhaRegistro { operacao: String, mensagem: String },
    Encerrado { operacao: String },
}

/// Situação atual para a página se reconectar ao voltar da navegação.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituacaoConsumoDto {
    pub versao_contrato: u8,
    pub monitorando: bool,
    pub operacao: Option<String>,
    /// Há uma consulta avulsa em andamento (botão "Atualizar consumo" travado).
    pub consultando: bool,
    pub ultima: Option<AtualizacaoConsumo>,
}

/// Registro do histórico `consumo.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistroHistoricoDto {
    pub instante_utc: DateTime<Utc>,
    pub estado: EstadoConsumo,
    pub saldo: Option<f64>,
    pub taxa_horaria: Option<f64>,
    pub atribuicoes_ativas: Option<i32>,
    pub mensagem: Option<String>,
}

/// Últimos registros do histórico, do mais antigo para o mais recente.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricoConsumoDto {
    pub versao_contrato: u8,
    pub registros: Vec<RegistroHistoricoDto>,
    pub linhas_corrompidas: usize,
}

/// Entrada de [`montar_atualizacao`]: tudo o que a apresentação precisa, sem efeitos.
pub struct DadosAtualizacao<'a> {
    pub operacao: &'a str,
    pub leitura: &'a LeituraConsumo,
    pub ultima_valida: Option<&'a LeituraConsumo>,
    pub leituras_validas: u32,
    pub resumo: &'a ResumoConsumoSessao,
    pub leitura_antiga: bool,
    pub alertas_monitor: &'a [AlertaConsumo],
    pub alertas_ajustes: &'a AlertasConsumo,
    pub intervalo: Duration,
    pub agora: DateTime<Utc>,
    pub proximo_recuo: Option<Duration>,
}

/// Monta o resultado mostrado à interface. Porte de `ConsumoViewModel.AplicarLeitura`.
pub fn montar_atualizacao(dados: DadosAtualizacao<'_>) -> AtualizacaoConsumo {
    let leitura = dados.leitura;
    let ultima_valida = dados.ultima_valida.and_then(ultima_valida_dto);

    AtualizacaoConsumo {
        versao_contrato: VERSAO_CONTRATO,
        operacao: dados.operacao.to_string(),
        leitura: LeituraDto {
            estado: leitura.estado,
            saldo: leitura.saldo,
            taxa_horaria: leitura.taxa_horaria,
            atribuicoes_ativas: leitura.atribuicoes_ativas,
            autonomia_horas: leitura.autonomia_horas(),
            lida_em_utc: leitura.lida_em_utc,
            mensagem: leitura.mensagem.clone(),
            valida: leitura.valida(),
            total_compartilhado: leitura.total_compartilhado(),
        },
        ultima_valida,
        leitura_antiga: dados.leitura_antiga,
        leituras_validas: dados.leituras_validas,
        resumo: ResumoDto {
            estimativa_sessao: dados.resumo.estimativa_sessao,
            delta_saldo: dados.resumo.delta_saldo,
            total_recargas: dados.resumo.total_recargas,
            lacunas: dados.resumo.lacunas,
            total_compartilhado: dados.resumo.total_compartilhado,
        },
        estado_leitura: estado_leitura(leitura, dados.leitura_antiga, dados.ultima_valida.is_some()),
        aviso: aviso(&dados),
        proxima_espera_ms: dados
            .proximo_recuo
            .map(|espera| u64::try_from(espera.as_millis()).unwrap_or(u64::MAX)),
    }
}

fn ultima_valida_dto(leitura: &LeituraConsumo) -> Option<UltimaValidaDto> {
    match (leitura.saldo, leitura.taxa_horaria, leitura.atribuicoes_ativas) {
        (Some(saldo), Some(taxa), Some(atribuicoes)) => Some(UltimaValidaDto {
            saldo,
            taxa_horaria: taxa,
            atribuicoes_ativas: atribuicoes,
            autonomia_horas: leitura.autonomia_horas(),
            lida_em_utc: leitura.lida_em_utc,
        }),
        _ => None,
    }
}

/// Mesma ordem de decisão do `AplicarLeitura` + `DefinirEstadoNaoValido` do WPF.
fn estado_leitura(
    leitura: &LeituraConsumo,
    leitura_antiga: bool,
    tem_ultima_valida: bool,
) -> EstadoLeituraConsumo {
    if leitura.valida() {
        return if leitura.total_compartilhado() {
            EstadoLeituraConsumo::DisponivelCompartilhado
        } else {
            EstadoLeituraConsumo::Disponivel
        };
    }
    if tem_ultima_valida && leitura_antiga {
        return EstadoLeituraConsumo::LeituraAntiga;
    }
    match leitura.estado {
        EstadoConsumo::AutenticacaoNecessaria => EstadoLeituraConsumo::LoginNecessario,
        EstadoConsumo::Indisponivel => EstadoLeituraConsumo::Indisponivel,
        EstadoConsumo::Disponivel | EstadoConsumo::FormatoDesconhecido => {
            EstadoLeituraConsumo::FormatoDesconhecido
        }
    }
}

fn aviso(dados: &DadosAtualizacao<'_>) -> Option<AvisoConsumo> {
    let leitura = dados.leitura;
    let atencao = |texto: String| {
        Some(AvisoConsumo {
            nivel: NivelAvisoConsumo::Atencao,
            texto,
        })
    };

    if leitura.valida() {
        // Alertas do monitor e de ajustes saem juntos, separados por espaço (como no WPF).
        let mut mensagens: Vec<String> = dados
            .alertas_monitor
            .iter()
            .map(|alerta| alerta.mensagem.clone())
            .collect();
        mensagens.extend(avaliar_alertas_ajustes(
            leitura,
            dados.alertas_ajustes,
            dados.agora,
            dados.intervalo,
            dados.leitura_antiga,
        ));
        if !mensagens.is_empty() {
            return atencao(mensagens.join(" "));
        }
        if leitura.total_compartilhado() {
            if let Some(mensagem) = nao_vazia(leitura.mensagem.as_deref()) {
                return atencao(mensagem.to_string());
            }
        }
        return None;
    }

    let base = match leitura.estado {
        EstadoConsumo::AutenticacaoNecessaria => TEXTO_LOGIN.to_string(),
        EstadoConsumo::Indisponivel => nao_vazia(leitura.mensagem.as_deref())
            .unwrap_or(TEXTO_INDISPONIVEL)
            .to_string(),
        EstadoConsumo::Disponivel | EstadoConsumo::FormatoDesconhecido => {
            nao_vazia(leitura.mensagem.as_deref())
                .unwrap_or(TEXTO_FORMATO)
                .to_string()
        }
    };
    if dados.leitura_antiga {
        return atencao(format!(
            "Leitura antiga (novas tentativas falharam). {base}"
        ));
    }
    atencao(base)
}

fn nao_vazia(texto: Option<&str>) -> Option<&str> {
    texto.filter(|valor| !valor.trim().is_empty())
}

/// Valida o limite do histórico: sem valor usa o padrão; fora de 1..=5000 é recusado.
pub fn validar_limite_historico(limite: Option<u32>) -> Result<usize, String> {
    let limite = limite.unwrap_or(LIMITE_HISTORICO_PADRAO);
    if limite == 0 || limite > LIMITE_HISTORICO_MAXIMO {
        return Err(format!(
            "O limite do histórico deve ficar entre 1 e {LIMITE_HISTORICO_MAXIMO} registros."
        ));
    }
    usize::try_from(limite).map_err(|_| "Limite do histórico inválido.".to_string())
}

impl Compartilhado {
    /// Aplica uma coleta ao estado da sessão e devolve o resultado para a interface.
    pub fn aplicar(
        &self,
        operacao: &str,
        leitura: &LeituraConsumo,
        registro_alertas: &[AlertaConsumo],
        proximo_recuo: Option<Duration>,
        resumo: &ResumoConsumoSessao,
        leitura_antiga: bool,
    ) -> AtualizacaoConsumo {
        let (alertas_ajustes, intervalo) = {
            let ajustes = bloquear(&self.ajustes);
            (ajustes.alertas_consumo.clone(), ajustes.intervalo_consulta())
        };

        let mut situacao = bloquear(&self.situacao);
        if leitura.valida() {
            situacao.ultima_valida = Some(leitura.clone());
            situacao.leituras_validas += 1;
        }
        let atualizacao = montar_atualizacao(DadosAtualizacao {
            operacao,
            leitura,
            ultima_valida: situacao.ultima_valida.as_ref(),
            leituras_validas: situacao.leituras_validas,
            resumo,
            leitura_antiga,
            alertas_monitor: registro_alertas,
            alertas_ajustes: &alertas_ajustes,
            intervalo,
            agora: Utc::now(),
            proximo_recuo,
        });
        situacao.ultima = Some(atualizacao.clone());
        atualizacao
    }

    /// Limpa a operação quando o laço termina (só se ainda for a mesma operação).
    fn encerrar_operacao(&self, operacao: &str) {
        let mut situacao = bloquear(&self.situacao);
        if situacao.operacao_ativa.as_deref() == Some(operacao) {
            situacao.operacao_ativa = None;
            situacao.cancelamento = None;
        }
    }

    /// Marca o fim da consulta avulsa (só se ainda for a mesma operação).
    fn encerrar_consulta_avulsa(&self, operacao: &str) {
        let mut situacao = bloquear(&self.situacao);
        if situacao.consulta_avulsa.as_deref() == Some(operacao) {
            situacao.consulta_avulsa = None;
        }
    }

    /// Situação para a interface: monitoramento, consulta avulsa em curso e último resultado.
    pub fn situacao_dto(&self) -> SituacaoConsumoDto {
        let situacao = bloquear(&self.situacao);
        SituacaoConsumoDto {
            versao_contrato: VERSAO_CONTRATO,
            monitorando: situacao.operacao_ativa.is_some(),
            operacao: situacao.operacao_ativa.clone(),
            consultando: situacao.consulta_avulsa.is_some(),
            ultima: situacao.ultima.clone(),
        }
    }
}

impl EstadoApp {
    fn nova_operacao(&self, prefixo: &str) -> String {
        let numero = self
            .contador_operacoes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        format!("{prefixo}-{}-{numero}", Utc::now().timestamp_millis())
    }

    /// Uma leitura agora. Recusada enquanto o monitoramento segura a trava do monitor.
    /// Ao terminar, sai `consumo://evento` com `consultaAvulsa`, para a página aberta atualizar.
    pub async fn consultar_agora(&self, app: &AppHandle) -> Result<AtualizacaoConsumo, String> {
        let monitor = Arc::clone(&self.monitor)
            .try_lock_owned()
            .map_err(|_| MENSAGEM_OCUPADO.to_string())?;
        let operacao = self.nova_operacao("consulta");
        bloquear(&self.compartilhado.situacao).consulta_avulsa = Some(operacao.clone());

        let resultado = self.coletar_avulsa(monitor, &operacao).await;
        // O resultado já foi aplicado ao estado antes de limpar a marca: quem abrir a página
        // agora vê o valor novo, e quem estava na página recebe o evento logo abaixo.
        self.compartilhado.encerrar_consulta_avulsa(&operacao);
        // Sempre sai um evento de término, sucesso ou falha: quem saiu e voltou à página
        // durante a consulta não pode ficar esperando um evento que nunca chega.
        let _ = app.emit(EVENTO_CONSUMO, evento_fim_consulta_avulsa(&operacao, &resultado));
        resultado
    }

    async fn coletar_avulsa(
        &self,
        mut monitor: OwnedMutexGuard<MonitorConsumo>,
        operacao: &str,
    ) -> Result<AtualizacaoConsumo, String> {
        let token = self.encerramento.child_token();
        let fonte = FonteConsumo::new(DISTRO_PADRAO);

        let leitura = consultar_consumo(&ExecutorProcesso, &fonte, &token, &Utc::now).await;
        let registro = monitor
            .registrar_leitura(leitura.clone())
            .await
            .map_err(|erro| format!("{MENSAGEM_GRAVAR_HISTORICO}: {erro}."))?;
        let resumo = monitor.obter_resumo();
        let antiga = monitor.leitura_antiga();
        drop(monitor);

        Ok(self.compartilhado.aplicar(
            operacao,
            &leitura,
            &registro.alertas,
            registro.proximo_recuo,
            &resumo,
            antiga,
        ))
    }

    /// Inicia o laço de monitoramento em segundo plano. Devolve o identificador da operação.
    pub fn iniciar_monitoramento(&self, app: AppHandle) -> Result<String, String> {
        let mut guarda = Arc::clone(&self.monitor)
            .try_lock_owned()
            .map_err(|_| MENSAGEM_OCUPADO.to_string())?;
        let operacao = self.nova_operacao("monitor");
        let token = self.encerramento.child_token();
        {
            let mut situacao = bloquear(&self.compartilhado.situacao);
            situacao.operacao_ativa = Some(operacao.clone());
            situacao.cancelamento = Some(token.clone());
        }
        let intervalo = bloquear(&self.compartilhado.ajustes).intervalo_consulta();
        let (tx, rx) = mpsc::channel::<EventoConsumo>(8);

        tauri::async_runtime::spawn(async move {
            let fonte = FonteConsumo::new(DISTRO_PADRAO);
            executar_monitoramento(
                &ExecutorProcesso,
                &mut guarda,
                &fonte,
                intervalo,
                &Utc::now,
                &token,
                &tx,
            )
            .await;
        });
        tauri::async_runtime::spawn(encaminhar_eventos(
            app,
            Arc::clone(&self.compartilhado),
            operacao.clone(),
            rx,
        ));
        Ok(operacao)
    }

    /// Pede o cancelamento do monitoramento. O fim chega depois, como evento `encerrado`.
    pub fn parar_monitoramento(&self) {
        if let Some(token) = bloquear(&self.compartilhado.situacao).cancelamento.as_ref() {
            token.cancel();
        }
    }

    pub fn situacao(&self) -> SituacaoConsumoDto {
        self.compartilhado.situacao_dto()
    }
}

/// Evento de término de uma consulta avulsa: `consultaAvulsa` com o resultado, ou
/// `consultaAvulsaFalhou` com a mensagem. Função pura para ser testada sem Tauri.
pub fn evento_fim_consulta_avulsa(
    operacao: &str,
    resultado: &Result<AtualizacaoConsumo, String>,
) -> EventoConsumoDto {
    match resultado {
        Ok(atualizacao) => EventoConsumoDto::ConsultaAvulsa(Box::new(atualizacao.clone())),
        Err(mensagem) => EventoConsumoDto::ConsultaAvulsaFalhou {
            operacao: operacao.to_string(),
            mensagem: mensagem.clone(),
        },
    }
}

/// Transforma as coletas do core em eventos Tauri, até o laço encerrar.
async fn encaminhar_eventos(
    app: AppHandle,
    compartilhado: Arc<Compartilhado>,
    operacao: String,
    mut eventos: mpsc::Receiver<EventoConsumo>,
) {
    while let Some(evento) = eventos.recv().await {
        let dto = match evento {
            EventoConsumo::Atualizado {
                leitura,
                registro,
                resumo,
                leitura_antiga,
            } => EventoConsumoDto::Atualizado(Box::new(compartilhado.aplicar(
                &operacao,
                &leitura,
                &registro.alertas,
                registro.proximo_recuo,
                &resumo,
                leitura_antiga,
            ))),
            EventoConsumo::FalhaRegistro(erro) => EventoConsumoDto::FalhaRegistro {
                operacao: operacao.clone(),
                mensagem: format!("{MENSAGEM_GRAVAR_HISTORICO}: {erro}."),
            },
        };
        let _ = app.emit(EVENTO_CONSUMO, dto);
    }
    compartilhado.encerrar_operacao(&operacao);
    let _ = app.emit(EVENTO_CONSUMO, EventoConsumoDto::Encerrado { operacao });
}

/// Consulta `colab usage` uma vez e registra o resultado no histórico e na sessão.
#[tauri::command]
pub async fn consumo_consultar(
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<AtualizacaoConsumo, String> {
    estado.consultar_agora(&app).await
}

#[tauri::command]
pub async fn consumo_iniciar_monitoramento(
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<SituacaoConsumoDto, String> {
    estado.iniciar_monitoramento(app)?;
    Ok(estado.situacao())
}

#[tauri::command]
pub async fn consumo_parar_monitoramento(
    estado: State<'_, EstadoApp>,
) -> Result<SituacaoConsumoDto, String> {
    estado.parar_monitoramento();
    Ok(estado.situacao())
}

#[tauri::command]
pub async fn consumo_situacao(
    estado: State<'_, EstadoApp>,
) -> Result<SituacaoConsumoDto, String> {
    Ok(estado.situacao())
}

/// Lê o histórico em segundo plano (é E/S de arquivo) e devolve só os últimos `limite` registros.
#[tauri::command]
pub async fn consumo_historico(
    estado: State<'_, EstadoApp>,
    limite: Option<u32>,
) -> Result<HistoricoConsumoDto, String> {
    let limite = validar_limite_historico(limite)?;
    let historico = Arc::clone(&estado.historico);
    let lido = tauri::async_runtime::spawn_blocking(move || historico.ler_todos())
        .await
        .map_err(|erro| format!("Falha ao ler o histórico de consumo: {erro}."))?
        .map_err(|erro| erro.to_string())?;

    let inicio = lido.registros.len().saturating_sub(limite);
    let registros = lido
        .registros
        .into_iter()
        .skip(inicio)
        .map(registro_historico_dto)
        .collect();
    Ok(HistoricoConsumoDto {
        versao_contrato: VERSAO_CONTRATO,
        registros,
        linhas_corrompidas: lido.linhas_corrompidas,
    })
}

fn registro_historico_dto(registro: RegistroHistoricoConsumo) -> RegistroHistoricoDto {
    RegistroHistoricoDto {
        instante_utc: registro.instante_utc,
        estado: registro.estado,
        saldo: registro.saldo,
        taxa_horaria: registro.taxa_horaria,
        atribuicoes_ativas: registro.atribuicoes_ativas,
        mensagem: registro.mensagem,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::estado::SituacaoConsumo;
    use central_core::ajustes::AjustesUsuario;
    use chrono::TimeZone;
    use std::sync::Mutex;

    fn agora() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).single().expect("data válida")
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

    fn invalida(estado: EstadoConsumo, mensagem: Option<&str>) -> LeituraConsumo {
        LeituraConsumo {
            estado,
            saldo: None,
            taxa_horaria: None,
            atribuicoes_ativas: None,
            lida_em_utc: agora(),
            mensagem: mensagem.map(str::to_string),
            avisos: Vec::new(),
        }
    }

    fn resumo_vazio() -> ResumoConsumoSessao {
        ResumoConsumoSessao {
            estimativa_sessao: 0.0,
            delta_saldo: 0.0,
            total_recargas: 0.0,
            lacunas: 0,
            total_compartilhado: false,
        }
    }

    fn dados<'a>(
        leitura: &'a LeituraConsumo,
        ultima: Option<&'a LeituraConsumo>,
        resumo: &'a ResumoConsumoSessao,
        ajustes: &'a AlertasConsumo,
        antiga: bool,
    ) -> DadosAtualizacao<'a> {
        DadosAtualizacao {
            operacao: "teste",
            leitura,
            ultima_valida: ultima,
            leituras_validas: 1,
            resumo,
            leitura_antiga: antiga,
            alertas_monitor: &[],
            alertas_ajustes: ajustes,
            intervalo: Duration::from_secs(30),
            agora: agora(),
            proximo_recuo: None,
        }
    }

    #[test]
    fn leitura_valida_sem_alertas_nao_tem_aviso() {
        let leitura = valida(100.0, 4.2, 1, agora());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, Some(&leitura), &resumo, &ajustes, false));

        assert_eq!(atualizacao.estado_leitura, EstadoLeituraConsumo::Disponivel);
        assert!(atualizacao.aviso.is_none());
        assert!(atualizacao.leitura.valida);
        assert!(atualizacao.ultima_valida.is_some());
        assert_eq!(atualizacao.proxima_espera_ms, None);
    }

    #[test]
    fn autonomia_vem_de_saldo_sobre_taxa() {
        let leitura = valida(10.0, 4.0, 1, agora());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        assert_eq!(atualizacao.leitura.autonomia_horas, Some(2.5));
    }

    #[test]
    fn compartilhado_com_mensagem_gera_aviso_de_atencao() {
        let mut leitura = valida(100.0, 4.2, 2, agora());
        leitura.mensagem = Some("Outra sessão ativa consome o mesmo saldo.".to_string());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        assert_eq!(atualizacao.estado_leitura, EstadoLeituraConsumo::DisponivelCompartilhado);
        assert_eq!(
            atualizacao.aviso.map(|aviso| aviso.texto),
            Some("Outra sessão ativa consome o mesmo saldo.".to_string())
        );
    }

    #[test]
    fn alerta_de_saldo_minimo_usa_virgula_decimal_e_separador_de_milhar() {
        let leitura = valida(1234.5, 4.2, 1, agora());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo {
            ativos: true,
            saldo_minimo: Some(2000.0),
            taxa_horaria_maxima: None,
            campos_extras: Default::default(),
        };

        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        assert_eq!(
            atualizacao.aviso.map(|aviso| aviso.texto),
            Some("Saldo atual (1.234,50 UC) está abaixo do mínimo configurado (2.000,00 UC).".to_string())
        );
    }

    #[test]
    fn login_sem_leitura_anterior_mostra_login_necessario() {
        let leitura = invalida(EstadoConsumo::AutenticacaoNecessaria, None);
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        assert_eq!(atualizacao.estado_leitura, EstadoLeituraConsumo::LoginNecessario);
        assert!(atualizacao.ultima_valida.is_none());
        assert_eq!(atualizacao.aviso.map(|aviso| aviso.texto), Some(TEXTO_LOGIN.to_string()));
    }

    #[test]
    fn falha_com_leitura_antiga_mantem_ultima_valida_e_avisa() {
        let anterior = valida(50.0, 3.0, 1, agora());
        let leitura = invalida(EstadoConsumo::Indisponivel, Some("Falha de rede."));
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, Some(&anterior), &resumo, &ajustes, true));

        assert_eq!(atualizacao.estado_leitura, EstadoLeituraConsumo::LeituraAntiga);
        assert!(atualizacao.leitura_antiga);
        assert_eq!(
            atualizacao.aviso.map(|aviso| aviso.texto),
            Some("Leitura antiga (novas tentativas falharam). Falha de rede.".to_string())
        );
    }

    #[test]
    fn indisponivel_sem_mensagem_usa_texto_padrao() {
        let leitura = invalida(EstadoConsumo::Indisponivel, Some("   "));
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        assert_eq!(atualizacao.estado_leitura, EstadoLeituraConsumo::Indisponivel);
        assert_eq!(
            atualizacao.aviso.map(|aviso| aviso.texto),
            Some(TEXTO_INDISPONIVEL.to_string())
        );
    }

    #[test]
    fn formato_desconhecido_usa_texto_de_interpretacao() {
        let leitura = invalida(EstadoConsumo::FormatoDesconhecido, None);
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();

        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        assert_eq!(atualizacao.estado_leitura, EstadoLeituraConsumo::FormatoDesconhecido);
        assert_eq!(atualizacao.aviso.map(|aviso| aviso.texto), Some(TEXTO_FORMATO.to_string()));
    }

    #[test]
    fn falha_informa_proxima_espera_em_milissegundos() {
        let leitura = invalida(EstadoConsumo::Indisponivel, None);
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();
        let mut entrada = dados(&leitura, None, &resumo, &ajustes, false);
        entrada.proximo_recuo = Some(Duration::from_millis(15_500));

        let atualizacao = montar_atualizacao(entrada);

        assert_eq!(atualizacao.proxima_espera_ms, Some(15_500));
    }

    #[test]
    fn evento_serializa_com_tipo_e_nomes_em_camel_case() {
        let leitura = valida(10.0, 2.0, 1, agora());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();
        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        let json = serde_json::to_value(EventoConsumoDto::Atualizado(Box::new(atualizacao))).expect("serializa");

        assert_eq!(json["tipo"], "atualizado");
        assert_eq!(json["versaoContrato"], 1);
        assert_eq!(json["estadoLeitura"], "disponivel");
        assert_eq!(json["leitura"]["estado"], "disponivel");
        assert_eq!(json["leitura"]["taxaHoraria"], 2.0);

        let encerrado = serde_json::to_value(EventoConsumoDto::Encerrado {
            operacao: "monitor-1".to_string(),
        })
        .expect("serializa");
        assert_eq!(encerrado, serde_json::json!({ "tipo": "encerrado", "operacao": "monitor-1" }));
    }

    #[test]
    fn limite_do_historico_aceita_faixa_valida_e_recusa_o_resto() {
        assert_eq!(validar_limite_historico(None), Ok(500));
        assert_eq!(validar_limite_historico(Some(1)), Ok(1));
        assert_eq!(validar_limite_historico(Some(5000)), Ok(5000));
        assert!(validar_limite_historico(Some(0)).is_err());
        assert!(validar_limite_historico(Some(5001)).is_err());
    }

    fn compartilhado_vazio() -> Compartilhado {
        Compartilhado {
            ajustes: Mutex::new(AjustesUsuario::default()),
            situacao: Mutex::new(SituacaoConsumo::default()),
        }
    }

    #[test]
    fn situacao_mostra_consulta_avulsa_em_curso_sem_resultado() {
        let compartilhado = compartilhado_vazio();
        bloquear(&compartilhado.situacao).consulta_avulsa = Some("consulta-1-1".to_string());

        let situacao = compartilhado.situacao_dto();

        assert!(situacao.consultando);
        assert!(!situacao.monitorando);
        assert!(situacao.ultima.is_none());
    }

    #[test]
    fn situacao_apos_o_termino_traz_o_resultado_da_consulta_avulsa() {
        let compartilhado = compartilhado_vazio();
        bloquear(&compartilhado.situacao).consulta_avulsa = Some("consulta-1-1".to_string());
        let leitura = invalida(EstadoConsumo::AutenticacaoNecessaria, None);

        // Mesma ordem de `consultar_agora`: aplica o resultado e só depois limpa a marca.
        compartilhado.aplicar("consulta-1-1", &leitura, &[], None, &resumo_vazio(), false);
        compartilhado.encerrar_consulta_avulsa("consulta-1-1");

        let situacao = compartilhado.situacao_dto();
        assert!(!situacao.consultando);
        let ultima = situacao.ultima.expect("resultado guardado após o término");
        assert_eq!(ultima.operacao, "consulta-1-1");
        assert_eq!(ultima.estado_leitura, EstadoLeituraConsumo::LoginNecessario);
    }

    #[test]
    fn encerrar_consulta_de_outra_operacao_nao_mexe_na_marca_atual() {
        let compartilhado = compartilhado_vazio();
        bloquear(&compartilhado.situacao).consulta_avulsa = Some("consulta-2-2".to_string());

        compartilhado.encerrar_consulta_avulsa("consulta-1-1");

        assert!(compartilhado.situacao_dto().consultando);
    }

    #[test]
    fn fim_de_consulta_avulsa_com_falha_emite_evento_de_falha() {
        let falha: Result<AtualizacaoConsumo, String> = Err(
            "Não foi possível gravar o histórico de consumo: disco cheio.".to_string(),
        );

        let json = serde_json::to_value(evento_fim_consulta_avulsa("consulta-1-1", &falha))
            .expect("serializa");

        assert_eq!(
            json,
            serde_json::json!({
                "tipo": "consultaAvulsaFalhou",
                "operacao": "consulta-1-1",
                "mensagem": "Não foi possível gravar o histórico de consumo: disco cheio."
            })
        );
    }

    #[test]
    fn fim_de_consulta_avulsa_com_sucesso_emite_consulta_avulsa() {
        let leitura = valida(10.0, 2.0, 1, agora());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();
        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        let json = serde_json::to_value(evento_fim_consulta_avulsa("consulta-1-1", &Ok(atualizacao)))
            .expect("serializa");

        assert_eq!(json["tipo"], "consultaAvulsa");
    }

    #[test]
    fn evento_de_consulta_avulsa_usa_o_tipo_consulta_avulsa() {
        let leitura = valida(10.0, 2.0, 1, agora());
        let resumo = resumo_vazio();
        let ajustes = AlertasConsumo::default();
        let atualizacao = montar_atualizacao(dados(&leitura, None, &resumo, &ajustes, false));

        let json = serde_json::to_value(EventoConsumoDto::ConsultaAvulsa(Box::new(atualizacao)))
            .expect("serializa");

        assert_eq!(json["tipo"], "consultaAvulsa");
        assert_eq!(json["estadoLeitura"], "disponivel");
    }
}
