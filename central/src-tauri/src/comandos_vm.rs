//! Comandos Tauri da página Compatibilidade (controle da VM), da página Sessão (notebooks e
//! troca de VM) e do fechamento da janela. A lógica fica em `vm_controle`, `sessao`, `launcher`
//! e `janela`; aqui só há a ponte para o estado gerenciado.
//!
//! Nenhum comando aceita caminho, URL ou comando da interface.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use central_core::analisadores::perfis::CatalogoPerfis;
use central_core::powershell::candidatos_powershell7;
use central_core::tunel::{sondar_porta_local, testar_modelo_local, PORTA_LOCAL_PADRAO};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::comum::{CodigoErro, ErroComando};
use crate::consumo::VERSAO_CONTRATO;
use crate::estado::EstadoApp;
use crate::janela::{
    decidir_fechamento, motivo_do_fechamento, pedido_de_fechamento, DecisaoFechamento, ResultadoFechamentoDto,
    EVENTO_FECHAMENTO,
};
use crate::launcher::{abrir_central_antiga, abrir_configurar_opencode, LancadorSistema};
use crate::sessao::{
    CancelamentoTrocaDto, ConferenciaSessoesDto, ModalidadeDto, ResultadoAbrirNotebookDto, SessaoEstadoDto,
};
use crate::vm_controle::{
    perfis_do_catalogo, CancelamentoVmDto, OperacaoIniciadaDto, PerfisVmDto, ResultadoPararVmDto,
    ResultadoReabrirTunelDto, ResultadoStatusVmDto, SituacaoVmControleDto,
};
use crate::watchdog::{
    ResultadoTesteModeloDto, SituacaoWatchdogDto, SondaPortaDto, TIMEOUT_SONDA_PORTA,
};

const MENSAGEM_FALHA_GERAL: &str = "Falha interna ao executar a operação.";
const TIMEOUT_TESTE_MODELO: Duration = Duration::from_secs(45);

fn launcher(estado: &EstadoApp) -> Result<PathBuf, ErroComando> {
    estado
        .launcher
        .clone()
        .map_err(|motivo| ErroComando::new(CodigoErro::LauncherAusente, motivo))
}

// --- Painel da VM / Compatibilidade ---------------------------------------------------------

/// Catálogo dos sete perfis (`CatalogoPerfis`).
#[tauri::command]
pub async fn vm_perfis() -> PerfisVmDto {
    perfis_do_catalogo()
}

/// `--status-json` (45 s).
#[tauri::command]
pub async fn vm_status(estado: State<'_, EstadoApp>) -> Result<ResultadoStatusVmDto, ErroComando> {
    estado.vm.status().await
}

/// Inicia o perfil em segundo plano. Consome unidades: exige `confirmado`.
#[tauri::command]
pub async fn vm_iniciar(
    perfil: u32,
    confirmado: bool,
    estado: State<'_, EstadoApp>,
) -> Result<OperacaoIniciadaDto, ErroComando> {
    estado.vm.iniciar(perfil, confirmado).map(|(dto, _)| dto)
}

/// Cancela a espera da reserva em andamento.
#[tauri::command]
pub async fn vm_cancelar_espera(estado: State<'_, EstadoApp>) -> Result<CancelamentoVmDto, ErroComando> {
    estado.vm.cancelar_espera().await
}

/// Para a VM (`--stop`, 150 s). Nunca `stop --all`. Exige `confirmado`.
#[tauri::command]
pub async fn vm_parar(
    confirmado: bool,
    estado: State<'_, EstadoApp>,
) -> Result<ResultadoPararVmDto, ErroComando> {
    estado.vm.parar(confirmado).await
}

/// Operação em curso, fase, registro sanitizado e último status, para reabrir a página.
#[tauri::command]
pub async fn vm_situacao(estado: State<'_, EstadoApp>) -> Result<SituacaoVmControleDto, ErroComando> {
    Ok(estado.vm.situacao())
}

/// Reabre o túnel SSH local sem recriar a VM (`--reconnect-tunnel`).
#[tauri::command]
pub async fn vm_reabrir_tunel(
    estado: State<'_, EstadoApp>,
) -> Result<ResultadoReabrirTunelDto, ErroComando> {
    estado.vm.reabrir_tunel().await
}

/// Testa se a porta local do túnel (`127.0.0.1:18100`) está aberta e responde `/v1/models`.
#[tauri::command]
pub async fn vm_sondar_porta() -> Result<SondaPortaDto, ErroComando> {
    tauri::async_runtime::spawn_blocking(|| {
        SondaPortaDto::from(sondar_porta_local(PORTA_LOCAL_PADRAO, TIMEOUT_SONDA_PORTA))
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))
}

/// Envia uma pergunta rápida para `POST /v1/chat/completions` na porta local.
#[tauri::command]
pub async fn vm_testar_modelo(
    modelo: Option<String>,
    estado: State<'_, EstadoApp>,
) -> Result<ResultadoTesteModeloDto, ErroComando> {
    let modelo_alvo = modelo
        .map(|m| m.trim().to_owned())
        .filter(|m| !m.is_empty())
        .or_else(|| estado.vm.ultimo_modelo())
        .or_else(|| CatalogoPerfis::obter_por_indice(1).map(|p| p.modelo.to_owned()))
        .unwrap_or_else(|| "gemma4:26b-a4b-it-q4_K_M".to_owned());

    tauri::async_runtime::spawn_blocking(move || {
        let res = testar_modelo_local(PORTA_LOCAL_PADRAO, &modelo_alvo, TIMEOUT_TESTE_MODELO);
        ResultadoTesteModeloDto {
            versao_contrato: VERSAO_CONTRATO,
            sucesso: res.sucesso,
            modelo: res.modelo,
            resposta: res.resposta,
            latencia_ms: res.latencia_ms,
            detalhe: res.detalhe,
        }
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))
}

/// Situação atual do watchdog de VM, porta SSH e API.
#[tauri::command]
pub async fn vm_watchdog_situacao(
    estado: State<'_, EstadoApp>,
) -> Result<SituacaoWatchdogDto, ErroComando> {
    Ok(estado.watchdog.situacao())
}

/// Inicia ou reinicia o watchdog periódico com o intervalo informado (10–300 s).
#[tauri::command]
pub async fn vm_watchdog_iniciar(
    intervalo_segundos: Option<u32>,
    estado: State<'_, EstadoApp>,
) -> Result<SituacaoWatchdogDto, ErroComando> {
    Ok(estado
        .watchdog
        .iniciar(Arc::clone(&estado.vm), intervalo_segundos))
}

/// Pausa o watchdog periódico.
#[tauri::command]
pub async fn vm_watchdog_parar(
    estado: State<'_, EstadoApp>,
) -> Result<SituacaoWatchdogDto, ErroComando> {
    Ok(estado.watchdog.parar())
}

/// Abre `configurar-opencode.ps1` do launcher no PowerShell 7.
#[tauri::command]
pub async fn vm_configurar_opencode(estado: State<'_, EstadoApp>) -> Result<(), ErroComando> {
    let pasta = launcher(&estado)?;
    tauri::async_runtime::spawn_blocking(move || {
        let pastas = candidatos_powershell7(
            std::env::var("ProgramFiles").ok().as_deref(),
            std::env::var("PATH").ok().as_deref(),
        );
        abrir_configurar_opencode(&pasta, &LancadorSistema, &pastas).map_err(ErroComando::falha)
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

/// Abre o `Colab-T3.bat` do launcher: a central antiga é o caminho de recuperação.
#[tauri::command]
pub async fn vm_abrir_central_antiga(estado: State<'_, EstadoApp>) -> Result<(), ErroComando> {
    let pasta = launcher(&estado)?;
    tauri::async_runtime::spawn_blocking(move || {
        abrir_central_antiga(&pasta, &LancadorSistema).map_err(ErroComando::falha)
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

// --- Sessão ---------------------------------------------------------------------------------

/// `vm.json` das duas modalidades e a troca pendente em `troca.json`.
#[tauri::command]
pub async fn sessao_estado(estado: State<'_, EstadoApp>) -> Result<SessaoEstadoDto, ErroComando> {
    let servico = estado.sessao.clone();
    tauri::async_runtime::spawn_blocking(move || servico.estado())
        .await
        .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))
}

/// `colab sessions` (75 s).
#[tauri::command]
pub async fn sessoes_conferir(estado: State<'_, EstadoApp>) -> Result<ConferenciaSessoesDto, ErroComando> {
    estado.sessao.conferir().await
}

/// Abre o notebook da modalidade. A URL vem dos ajustes. Nunca inicia a VM.
#[tauri::command]
pub async fn sessao_abrir_notebook(
    modalidade: ModalidadeDto,
    confirmado: bool,
    estado: State<'_, EstadoApp>,
) -> Result<ResultadoAbrirNotebookDto, ErroComando> {
    let servico = estado.sessao.clone();
    tauri::async_runtime::spawn_blocking(move || servico.abrir_notebook(modalidade, confirmado))
        .await
        .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

/// Inicia a troca para `destino` (a origem é a outra modalidade). Progresso por evento.
#[tauri::command]
pub async fn troca_iniciar(
    destino: ModalidadeDto,
    estado: State<'_, EstadoApp>,
) -> Result<OperacaoIniciadaDto, ErroComando> {
    estado.sessao.iniciar_troca(destino).map(|(dto, _)| dto)
}

/// Retoma a troca pendente. `confirmacao_navegador` é a resposta à pergunta "nenhuma VM
/// ligada no navegador?"; ausente conta como não.
#[tauri::command]
pub async fn troca_retomar(
    confirmacao_navegador: Option<bool>,
    estado: State<'_, EstadoApp>,
) -> Result<OperacaoIniciadaDto, ErroComando> {
    estado
        .sessao
        .retomar_troca(confirmacao_navegador.unwrap_or(false))
        .map(|(dto, _)| dto)
}

/// Cancela a troca pendente enquanto o encerramento da sessão não começou.
#[tauri::command]
pub async fn troca_cancelar(estado: State<'_, EstadoApp>) -> Result<CancelamentoTrocaDto, ErroComando> {
    let servico = estado.sessao.clone();
    tauri::async_runtime::spawn_blocking(move || servico.cancelar_troca())
        .await
        .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

// --- Fechamento da janela -------------------------------------------------------------------

/// Chamado no `CloseRequested`. Devolve `true` quando o fechamento deve ser impedido porque há
/// algo a decidir; nesse caso a interface recebe `janela://fechamento`.
pub fn pedir_confirmacao_de_fechamento(estado: &EstadoApp, app: &AppHandle) -> bool {
    if estado.fechamento_liberado.load(Ordering::Acquire) {
        return false;
    }
    let motivo = motivo_do_fechamento(estado.vm.situacao_operacoes(), estado.sessao.troca_em_andamento());
    match motivo {
        None => false,
        Some(motivo) => {
            let _ = app.emit(EVENTO_FECHAMENTO, pedido_de_fechamento(motivo));
            true
        }
    }
}

/// Resposta da pessoa ao diálogo de fechamento: voltar, manter a VM ligada ou encerrar e verificar.
#[tauri::command]
pub async fn janela_decidir_fechamento(
    decisao: DecisaoFechamento,
    janela: WebviewWindow,
    estado: State<'_, EstadoApp>,
) -> Result<ResultadoFechamentoDto, ErroComando> {
    let vm = estado.vm.clone();
    let troca = estado.sessao.troca_em_andamento();
    let resultado = decidir_fechamento(decisao, troca, || async move { vm.encerrar_para_fechamento().await }).await;
    if resultado.fechando {
        estado.fechamento_liberado.store(true, Ordering::Release);
        janela.close().map_err(|_| ErroComando::falha("Não foi possível fechar a janela."))?;
    }
    Ok(resultado)
}
