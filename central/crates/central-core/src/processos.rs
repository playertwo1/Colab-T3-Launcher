//! Execução assíncrona de processos (porte de `Core/Processos/ExecutorProcesso.cs`
//! e dos contratos de `ContratosProcesso.cs`).
//!
//! Regras da DECISOES V1.3 cobertas aqui:
//! - Argumentos sempre separados (`Vec<String>`); nunca há string de shell.
//! - Stdout e stderr são drenados em tarefas próprias, em paralelo; saída grande não trava.
//! - Timeout e cancelamento encerram a árvore de processos e devolvem estados distintos.
//! - `CREATE_NO_WINDOW` no Windows, para não abrir janela de console.
//!
//! Diferenças em relação ao C# (paridade de comportamento mantida no restante):
//! - `iniciar` é `async` e devolve `Result`: `Err(ResultadoProcesso)` quando o processo nem
//!   chegou a iniciar. No C# isso era um `IProcessoEmExecucao` com `Iniciado == false`.
//!   `ProcessoEmExecucao` só existe quando o processo foi iniciado.
//! - Codificação: o C# aceita qualquer `Encoding`. Aqui há `Codificacao::Utf8` (padrão, sem BOM)
//!   e `Codificacao::Utf16Le` (o mesmo `Encoding.Unicode` que o diagnóstico usa para `wsl.exe`).
//! - Callbacks de linha são `Arc<dyn Fn(&str) + Send + Sync>` (no C#, `Action<string>`).
//!   Eles rodam dentro das tarefas de drenagem, como no C#.
//! - Árvore de processos: no Windows usa `taskkill /PID n /T /F`, que equivale a
//!   `Kill(entireProcessTree: true)`. Fora do Windows só o processo direto é encerrado,
//!   porque sem `libc` não há como matar o grupo sem `unsafe`.
//! - `encerrar_arvore` é `async` e recebe `&mut self`. Para cancelar uma espera em andamento,
//!   use o `CancellationToken` passado a `aguardar_conclusao`.
//! - Diretório de trabalho inexistente falha antes do spawn, com `FalhaAoIniciar`.
//!   No C# o erro vinha do Win32 (código 267) e caía no mesmo estado.
//! - Mensagens de erro usam `Duration` do Rust (ex.: `350ms`), não o formato do `TimeSpan`.

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Espera máxima após encerrar a árvore e espera máxima de drenagem (ambas 5 s no C#).
const ESPERA_SAIDA: Duration = Duration::from_secs(5);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Codificação suportada para entrada e saída do processo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Codificacao {
    /// UTF-8 sem BOM (padrão do C#).
    #[default]
    Utf8,
    /// UTF-16 little-endian (`Encoding.Unicode` do C#).
    Utf16Le,
}

/// Como a execução terminou. Espelha `EstadoExecucaoProcesso`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoExecucaoProcesso {
    /// O processo terminou sozinho; o código de saída está em `codigo_saida`.
    Concluido,
    /// O tempo limite venceu; a árvore foi encerrada.
    TempoEsgotado,
    /// O chamador cancelou; a árvore foi encerrada.
    Cancelado,
    /// O executável não existe (ou o nome era vazio).
    ExecutavelAusente,
    /// O processo não pôde ser iniciado ou acompanhado por outro motivo.
    FalhaAoIniciar,
}

/// Callback que recebe cada linha lida de stdout ou stderr, sem o terminador.
pub type CallbackLinha = Arc<dyn Fn(&str) + Send + Sync>;

/// Pedido de execução. Espelha `RequisicaoProcesso`.
#[derive(Clone, Default)]
pub struct RequisicaoProcesso {
    /// Nome ou caminho do executável. Nunca passa por shell.
    pub executavel: String,
    /// Argumentos separados, entregues intactos ao processo.
    pub argumentos: Vec<String>,
    /// Diretório de trabalho; `None` herda o atual.
    pub diretorio_trabalho: Option<PathBuf>,
    /// Ajustes de ambiente: `Some(valor)` define e `None` remove a variável herdada.
    pub variaveis_ambiente: Vec<(String, Option<String>)>,
    /// Tempo limite; `None` significa sem limite.
    pub tempo_limite: Option<Duration>,
    /// Se `false`, a entrada padrão é fechada logo após o início.
    pub manter_entrada_aberta: bool,
    pub codificacao_saida: Codificacao,
    pub codificacao_entrada: Codificacao,
    pub ao_receber_stdout: Option<CallbackLinha>,
    pub ao_receber_stderr: Option<CallbackLinha>,
}

impl RequisicaoProcesso {
    /// Pedido mínimo: executável sem argumentos, sem limite e com entrada fechada.
    pub fn novo(executavel: impl Into<String>) -> Self {
        Self {
            executavel: executavel.into(),
            ..Self::default()
        }
    }
}

impl fmt::Debug for RequisicaoProcesso {
    // Não imprime valores de ambiente: podem conter segredos.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequisicaoProcesso")
            .field("executavel", &self.executavel)
            .field("argumentos", &self.argumentos)
            .field("diretorio_trabalho", &self.diretorio_trabalho)
            .field("variaveis_ambiente", &format_args!("{} entradas", self.variaveis_ambiente.len()))
            .field("tempo_limite", &self.tempo_limite)
            .field("manter_entrada_aberta", &self.manter_entrada_aberta)
            .field("codificacao_saida", &self.codificacao_saida)
            .field("codificacao_entrada", &self.codificacao_entrada)
            .field("ao_receber_stdout", &self.ao_receber_stdout.is_some())
            .field("ao_receber_stderr", &self.ao_receber_stderr.is_some())
            .finish()
    }
}

/// Resultado de uma execução. Espelha `ResultadoProcesso`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoProcesso {
    pub estado: EstadoExecucaoProcesso,
    pub codigo_saida: Option<i32>,
    pub linhas_stdout: Vec<String>,
    pub linhas_stderr: Vec<String>,
    pub mensagem_erro: Option<String>,
}

impl ResultadoProcesso {
    /// Verdadeiro somente quando terminou sozinho com código 0.
    pub fn sucesso(&self) -> bool {
        self.estado == EstadoExecucaoProcesso::Concluido && self.codigo_saida == Some(0)
    }

    /// Resultado de falha sem saída, útil para testes e para o caminho de erro do início.
    pub fn falha(estado: EstadoExecucaoProcesso, mensagem: impl Into<String>) -> Self {
        Self {
            estado,
            codigo_saida: None,
            linhas_stdout: Vec::new(),
            linhas_stderr: Vec::new(),
            mensagem_erro: Some(mensagem.into()),
        }
    }

    /// Resultado de processo concluído com código de saída e linhas de stdout.
    pub fn concluido(codigo_saida: i32, linhas_stdout: Vec<String>) -> Self {
        Self {
            estado: EstadoExecucaoProcesso::Concluido,
            codigo_saida: Some(codigo_saida),
            linhas_stdout,
            linhas_stderr: Vec::new(),
            mensagem_erro: None,
        }
    }
}

/// Porta assíncrona de execução. Os demais módulos dependem deste trait e
/// testam com [`falso::ExecutorFalso`]. Espelha `IExecutorProcesso.ExecutarAsync`.
pub trait ExecutorAssincrono: Send + Sync {
    /// Executa o pedido até o fim, respeitando o tempo limite e o cancelamento.
    fn executar(
        &self,
        requisicao: &RequisicaoProcesso,
        cancelamento: &CancellationToken,
    ) -> impl Future<Output = ResultadoProcesso> + Send;
}

/// Executor real, baseado em `tokio::process`. Espelha `ExecutorProcesso`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExecutorProcesso;

impl ExecutorProcesso {
    /// Inicia o processo e devolve o controle da execução.
    ///
    /// `Err` traz o resultado da falha imediata (executável ausente, diretório inválido,
    /// falha no spawn). `Ok` significa que o processo já está rodando.
    pub async fn iniciar(
        &self,
        requisicao: &RequisicaoProcesso,
    ) -> Result<ProcessoEmExecucao, ResultadoProcesso> {
        if vazio(&requisicao.executavel) {
            return Err(ResultadoProcesso::falha(
                EstadoExecucaoProcesso::ExecutavelAusente,
                "Nome do executável vazio ou inválido.",
            ));
        }

        if let Some(diretorio) = requisicao.diretorio_trabalho.as_ref() {
            let texto = diretorio.to_string_lossy();
            if !vazio(&texto) && !diretorio.is_dir() {
                return Err(ResultadoProcesso::falha(
                    EstadoExecucaoProcesso::FalhaAoIniciar,
                    format!("Diretório de trabalho inexistente: '{texto}'."),
                ));
            }
        }

        let mut comando = Command::new(&requisicao.executavel);
        comando.args(&requisicao.argumentos);
        if let Some(diretorio) = requisicao.diretorio_trabalho.as_ref() {
            if !vazio(&diretorio.to_string_lossy()) {
                comando.current_dir(diretorio);
            }
        }
        for (nome, valor) in &requisicao.variaveis_ambiente {
            match valor {
                Some(valor) => {
                    comando.env(nome, valor);
                }
                None => {
                    comando.env_remove(nome);
                }
            }
        }
        comando
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        sem_janela(comando.as_std_mut());

        let mut filho = match comando.spawn() {
            Ok(filho) => filho,
            Err(erro) if erro_executavel_ausente(&erro) => {
                return Err(ResultadoProcesso::falha(
                    EstadoExecucaoProcesso::ExecutavelAusente,
                    format!("Executável não encontrado: '{}'.", requisicao.executavel),
                ));
            }
            Err(erro) => {
                return Err(ResultadoProcesso::falha(
                    EstadoExecucaoProcesso::FalhaAoIniciar,
                    format!("Falha ao iniciar '{}': {erro}", requisicao.executavel),
                ));
            }
        };

        let pid = filho.id();
        let stdin = filho.stdin.take();
        let stdout_linhas = Arc::new(Mutex::new(Vec::new()));
        let stderr_linhas = Arc::new(Mutex::new(Vec::new()));
        let mut drenagem = Vec::with_capacity(2);
        if let Some(saida) = filho.stdout.take() {
            drenagem.push(iniciar_drenagem(
                saida,
                requisicao.codificacao_saida,
                Arc::clone(&stdout_linhas),
                requisicao.ao_receber_stdout.clone(),
            ));
        }
        if let Some(saida) = filho.stderr.take() {
            drenagem.push(iniciar_drenagem(
                saida,
                requisicao.codificacao_saida,
                Arc::clone(&stderr_linhas),
                requisicao.ao_receber_stderr.clone(),
            ));
        }

        Ok(ProcessoEmExecucao {
            filho,
            pid,
            executavel: requisicao.executavel.clone(),
            // Sem `manter_entrada_aberta`, o `filter` descarta o stdin agora e fecha o pipe.
            entrada: stdin
                .filter(|_| requisicao.manter_entrada_aberta)
                .map(|stdin| EscritorEntrada::iniciar(stdin, requisicao.codificacao_entrada)),
            stdout_linhas,
            stderr_linhas,
            drenagem,
            tempo_limite: requisicao.tempo_limite,
            status: None,
        })
    }
}

impl ExecutorAssincrono for ExecutorProcesso {
    async fn executar(
        &self,
        requisicao: &RequisicaoProcesso,
        cancelamento: &CancellationToken,
    ) -> ResultadoProcesso {
        match self.iniciar(requisicao).await {
            Err(falha) => falha,
            Ok(mut processo) => processo.aguardar_conclusao(cancelamento).await,
        }
    }
}

/// Comando enviado à tarefa que escreve na entrada padrão.
enum ComandoEscrita {
    Escrever {
        bytes: Vec<u8>,
        confirmacao: oneshot::Sender<bool>,
    },
    Fechar,
}

/// Escritor da entrada padrão de um processo (`ProcessoEmExecucao::separar_entrada`).
///
/// Uma tarefa dona do `ChildStdin` executa as escritas na ordem em que chegaram. Por isso
/// clones deste escritor podem ser usados de outras tarefas, sem `&mut` do processo: é o que
/// permite escrever (por exemplo `P`) enquanto `aguardar_conclusao` espera o fim.
#[derive(Clone)]
pub struct EscritorEntrada {
    canal: mpsc::UnboundedSender<ComandoEscrita>,
    codificacao: Codificacao,
}

impl EscritorEntrada {
    fn iniciar(stdin: ChildStdin, codificacao: Codificacao) -> Self {
        let (canal, comandos) = mpsc::unbounded_channel();
        tokio::spawn(executar_escritor(stdin, comandos));
        Self { canal, codificacao }
    }

    /// Escreve o texto e espera a escrita terminar. Devolve `false` se o pipe já estiver
    /// fechado ou a escrita falhar. Erros são ignorados pelo chamador, como no C#.
    pub async fn escrever(&self, texto: &str) -> bool {
        let (confirmacao, confirmado) = oneshot::channel();
        let comando = ComandoEscrita::Escrever {
            bytes: codificar(texto, self.codificacao),
            confirmacao,
        };
        if self.canal.send(comando).is_err() {
            return false;
        }
        confirmado.await.unwrap_or(false)
    }

    /// Pede o fechamento do pipe depois das escritas já enfileiradas.
    fn fechar(&self) {
        let _ = self.canal.send(ComandoEscrita::Fechar);
    }
}

/// Dona do `ChildStdin`: atende as escritas em ordem e fecha o pipe ao sair.
async fn executar_escritor(mut stdin: ChildStdin, mut comandos: mpsc::UnboundedReceiver<ComandoEscrita>) {
    while let Some(comando) = comandos.recv().await {
        match comando {
            ComandoEscrita::Escrever { bytes, confirmacao } => {
                let ok = stdin.write_all(&bytes).await.is_ok() && stdin.flush().await.is_ok();
                let _ = confirmacao.send(ok);
            }
            ComandoEscrita::Fechar => break,
        }
    }
    // `stdin` é solto aqui: o pipe fecha, mesmo com clones do escritor ainda vivos.
}

/// Processo iniciado. Espelha `IProcessoEmExecucao`.
///
/// Se for descartado ainda rodando, a árvore é encerrada (equivale ao `DisposeAsync` do C#).
pub struct ProcessoEmExecucao {
    filho: Child,
    pid: Option<u32>,
    executavel: String,
    entrada: Option<EscritorEntrada>,
    stdout_linhas: Arc<Mutex<Vec<String>>>,
    stderr_linhas: Arc<Mutex<Vec<String>>>,
    drenagem: Vec<JoinHandle<()>>,
    tempo_limite: Option<Duration>,
    status: Option<ExitStatus>,
}

impl ProcessoEmExecucao {
    /// Identificador do processo no sistema, quando disponível.
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Verdadeiro enquanto a entrada padrão estiver aberta.
    pub fn entrada_aberta(&self) -> bool {
        self.entrada.is_some()
    }

    /// Escreve texto na entrada padrão. Erros de escrita são ignorados, como no C#,
    /// porque o processo pode ter encerrado no meio da escrita.
    pub async fn escrever_entrada(&mut self, texto: &str) {
        if let Some(entrada) = self.entrada.as_ref() {
            entrada.escrever(texto).await;
        }
    }

    /// Devolve um escritor independente da entrada padrão. Ele escreve sem `&mut` deste processo,
    /// então pode ser usado enquanto `aguardar_conclusao` espera o fim. `None` se a entrada
    /// não está aberta. O escritor deixa de funcionar depois de `fechar_entrada`.
    pub fn separar_entrada(&self) -> Option<EscritorEntrada> {
        self.entrada.clone()
    }

    /// Fecha a entrada padrão. As escritas já enfileiradas saem antes; depois o pipe fecha,
    /// mesmo que ainda existam clones de `EscritorEntrada`.
    pub fn fechar_entrada(&mut self) {
        if let Some(entrada) = self.entrada.take() {
            entrada.fechar();
        }
    }

    /// Encerra a árvore de processos sem esperar a conclusão.
    /// Depois é preciso chamar `aguardar_conclusao` para obter o resultado.
    pub async fn encerrar_arvore(&mut self) {
        if self.status.is_some() || !self.ainda_rodando() {
            return;
        }
        if let Some(pid) = self.pid {
            matar_arvore(pid).await;
        }
        let _ = self.filho.start_kill();
    }

    /// Espera o fim do processo e das drenagens.
    ///
    /// Estados possíveis:
    /// - `Concluido`: terminou sozinho, com `codigo_saida`;
    /// - `TempoEsgotado`: o tempo limite venceu (árvore encerrada, sem código);
    /// - `Cancelado`: `cancelamento` foi acionado (árvore encerrada, sem código).
    pub async fn aguardar_conclusao(
        &mut self,
        cancelamento: &CancellationToken,
    ) -> ResultadoProcesso {
        let mut estado = EstadoExecucaoProcesso::Concluido;
        let mut mensagem = None;

        if self.status.is_none() {
            let limite = self.tempo_limite;
            let motivo = tokio::select! {
                biased;
                resultado = self.filho.wait() => Motivo::Saiu(resultado),
                () = cancelamento.cancelled() => Motivo::Cancelou,
                () = async {
                    match limite {
                        Some(duracao) => tokio::time::sleep(duracao).await,
                        None => std::future::pending::<()>().await,
                    }
                } => Motivo::Esgotou,
            };

            match motivo {
                Motivo::Saiu(Ok(status)) => self.status = Some(status),
                Motivo::Saiu(Err(erro)) => {
                    estado = EstadoExecucaoProcesso::FalhaAoIniciar;
                    mensagem = Some(format!(
                        "Falha ao acompanhar o processo '{}': {erro}",
                        self.executavel
                    ));
                }
                Motivo::Cancelou => {
                    estado = EstadoExecucaoProcesso::Cancelado;
                    mensagem = Some("Execução cancelada pelo chamador.".to_string());
                    self.encerrar_e_esperar_saida().await;
                }
                Motivo::Esgotou => {
                    estado = EstadoExecucaoProcesso::TempoEsgotado;
                    mensagem = Some(format!(
                        "Tempo limite excedido ({}).",
                        limite.map_or_else(String::new, |d| format!("{d:?}"))
                    ));
                    self.encerrar_e_esperar_saida().await;
                }
            }
        }

        // Espera as drenagens por no máximo 5 s. Se um filho órfão mantiver o pipe aberto,
        // devolvemos o que já foi lido, como no C#.
        let handles = std::mem::take(&mut self.drenagem);
        let _ = tokio::time::timeout(ESPERA_SAIDA, async {
            for handle in handles {
                let _ = handle.await;
            }
        })
        .await;

        let codigo_saida = if estado == EstadoExecucaoProcesso::Concluido {
            self.status.and_then(|status| status.code())
        } else {
            None
        };

        ResultadoProcesso {
            estado,
            codigo_saida,
            linhas_stdout: copiar(&self.stdout_linhas),
            linhas_stderr: copiar(&self.stderr_linhas),
            mensagem_erro: mensagem,
        }
    }

    /// Verifica se o processo ainda roda. Se já terminou, guarda o status.
    fn ainda_rodando(&mut self) -> bool {
        match self.filho.try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => {
                self.status = Some(status);
                false
            }
            // Erro ao consultar: tentamos encerrar mesmo assim, como no C#.
            Err(_) => true,
        }
    }

    /// Encerra a árvore após timeout ou cancelamento e aguarda a saída do processo raiz.
    async fn encerrar_e_esperar_saida(&mut self) {
        self.encerrar_arvore().await;
        if self.status.is_none() {
            if let Ok(Ok(status)) = tokio::time::timeout(ESPERA_SAIDA, self.filho.wait()).await {
                self.status = Some(status);
            }
        }
    }
}

impl Drop for ProcessoEmExecucao {
    fn drop(&mut self) {
        // O `kill_on_drop` do tokio cuida do processo raiz. Aqui encerramos também os filhos.
        if self.status.is_none() && self.ainda_rodando() {
            if let Some(pid) = self.pid {
                matar_arvore_sincrono(pid);
            }
        }
    }
}

/// Motivo que fez a espera terminar.
enum Motivo {
    Saiu(std::io::Result<ExitStatus>),
    Cancelou,
    Esgotou,
}

fn vazio(texto: &str) -> bool {
    texto.trim().is_empty()
}

/// Espelha `Win32Exception` com código 2 ou 3 e `FileNotFoundException` do C#.
fn erro_executavel_ausente(erro: &std::io::Error) -> bool {
    erro.kind() == std::io::ErrorKind::NotFound || matches!(erro.raw_os_error(), Some(2 | 3))
}

fn copiar(linhas: &Mutex<Vec<String>>) -> Vec<String> {
    trava(linhas).clone()
}

fn trava<T>(valor: &Mutex<T>) -> MutexGuard<'_, T> {
    valor.lock().unwrap_or_else(PoisonError::into_inner)
}

fn codificar(texto: &str, codificacao: Codificacao) -> Vec<u8> {
    match codificacao {
        Codificacao::Utf8 => texto.as_bytes().to_vec(),
        Codificacao::Utf16Le => texto.encode_utf16().flat_map(u16::to_le_bytes).collect(),
    }
}

/// Ajusta o comando para não abrir janela de console no Windows.
#[cfg(windows)]
fn sem_janela(comando: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    comando.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn sem_janela(_comando: &mut std::process::Command) {}

/// Comando `taskkill /T /F`, que mata a árvore inteira do processo.
#[cfg(windows)]
fn comando_taskkill(pid: u32) -> std::process::Command {
    let caminho = std::env::var_os("SystemRoot")
        .map(|raiz| PathBuf::from(raiz).join("System32").join("taskkill.exe"))
        .filter(|caminho| caminho.is_file())
        .unwrap_or_else(|| PathBuf::from("taskkill"));
    let mut comando = std::process::Command::new(caminho);
    comando
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    sem_janela(&mut comando);
    comando
}

#[cfg(windows)]
async fn matar_arvore(pid: u32) {
    let _ = Command::from(comando_taskkill(pid)).status().await;
}

#[cfg(windows)]
fn matar_arvore_sincrono(pid: u32) {
    let _ = comando_taskkill(pid).status();
}

#[cfg(not(windows))]
async fn matar_arvore(_pid: u32) {}

#[cfg(not(windows))]
fn matar_arvore_sincrono(_pid: u32) {}

/// Lê um fluxo em blocos, separa linhas e entrega cada linha ao destino e ao callback.
fn iniciar_drenagem<R>(
    mut leitor: R,
    codificacao: Codificacao,
    destino: Arc<Mutex<Vec<String>>>,
    callback: Option<CallbackLinha>,
) -> JoinHandle<()>
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut decodificador = DecodificadorLinhas::new(codificacao);
        let mut buffer = vec![0u8; 8192];
        let mut linhas = Vec::new();
        loop {
            match leitor.read(&mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(lidos) => {
                    decodificador.alimentar(&buffer[..lidos], &mut linhas);
                    entregar(&destino, callback.as_ref(), &mut linhas);
                }
            }
        }
        decodificador.finalizar(&mut linhas);
        entregar(&destino, callback.as_ref(), &mut linhas);
    })
}

fn entregar(destino: &Mutex<Vec<String>>, callback: Option<&CallbackLinha>, linhas: &mut Vec<String>) {
    if linhas.is_empty() {
        return;
    }
    if let Some(callback) = callback {
        for linha in linhas.iter() {
            callback(linha);
        }
    }
    trava(destino).append(linhas);
}

/// Separa linhas como `StreamReader.ReadLine` do C#: aceita `\n`, `\r\n` e `\r`.
/// Trabalha por unidades: bytes em UTF-8 e pares de bytes em UTF-16LE.
#[derive(Debug)]
struct DecodificadorLinhas {
    codificacao: Codificacao,
    linha: Vec<u16>,
    /// Byte isolado aguardando o par (apenas UTF-16LE).
    sobra: Option<u8>,
    ultimo_foi_cr: bool,
    primeira: bool,
}

impl DecodificadorLinhas {
    fn new(codificacao: Codificacao) -> Self {
        Self {
            codificacao,
            linha: Vec::new(),
            sobra: None,
            ultimo_foi_cr: false,
            primeira: true,
        }
    }

    fn alimentar(&mut self, dados: &[u8], saida: &mut Vec<String>) {
        match self.codificacao {
            Codificacao::Utf8 => {
                for &byte in dados {
                    self.unidade(u16::from(byte), saida);
                }
            }
            Codificacao::Utf16Le => {
                for &byte in dados {
                    match self.sobra.take() {
                        None => self.sobra = Some(byte),
                        Some(baixo) => self.unidade(u16::from_le_bytes([baixo, byte]), saida),
                    }
                }
            }
        }
    }

    fn unidade(&mut self, unidade: u16, saida: &mut Vec<String>) {
        if self.ultimo_foi_cr {
            self.ultimo_foi_cr = false;
            if unidade == u16::from(b'\n') {
                // Segunda metade de `\r\n`: a linha já foi fechada no `\r`.
                return;
            }
        }
        match unidade {
            0x0A => self.fechar(saida),
            0x0D => {
                self.fechar(saida);
                self.ultimo_foi_cr = true;
            }
            _ => self.linha.push(unidade),
        }
    }

    fn fechar(&mut self, saida: &mut Vec<String>) {
        let mut texto = match self.codificacao {
            Codificacao::Utf8 => {
                let bytes: Vec<u8> = self.linha.iter().map(|&u| u as u8).collect();
                String::from_utf8_lossy(&bytes).into_owned()
            }
            Codificacao::Utf16Le => String::from_utf16_lossy(&self.linha),
        };
        self.linha.clear();
        // Como o StreamReader do C#, remove o BOM apenas no início do fluxo.
        if std::mem::take(&mut self.primeira) {
            if let Some(resto) = texto.strip_prefix('\u{feff}') {
                texto = resto.to_string();
            }
        }
        saida.push(texto);
    }

    /// Fim do fluxo: a última linha só conta se tiver conteúdo, como no `ReadLine`.
    fn finalizar(&mut self, saida: &mut Vec<String>) {
        if !self.linha.is_empty() {
            self.fechar(saida);
        }
    }
}

/// Falsificação para testes dos módulos que dependem de processos.
pub mod falso {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use tokio_util::sync::CancellationToken;

    use super::{
        trava, EstadoExecucaoProcesso, ExecutorAssincrono, RequisicaoProcesso, ResultadoProcesso,
    };

    /// Executor com respostas programadas, consumidas na ordem em que foram definidas.
    ///
    /// Cada chamada grava o pedido e devolve a próxima resposta. As linhas da resposta
    /// são enviadas aos callbacks do pedido, como o processo real faria. Sem resposta
    /// programada, devolve `FalhaAoIniciar`. O cancelamento não é simulado: a resposta
    /// programada é sempre a que vale.
    #[derive(Default)]
    pub struct ExecutorFalso {
        respostas: Mutex<VecDeque<ResultadoProcesso>>,
        chamadas: Mutex<Vec<RequisicaoProcesso>>,
    }

    impl ExecutorFalso {
        pub fn new() -> Self {
            Self::default()
        }

        /// Adiciona uma resposta ao fim da fila.
        pub fn responder(&self, resultado: ResultadoProcesso) {
            trava(&self.respostas).push_back(resultado);
        }

        /// Pedidos recebidos até agora, na ordem da chamada.
        pub fn chamadas(&self) -> Vec<RequisicaoProcesso> {
            trava(&self.chamadas).clone()
        }
    }

    impl ExecutorAssincrono for ExecutorFalso {
        async fn executar(
            &self,
            requisicao: &RequisicaoProcesso,
            _cancelamento: &CancellationToken,
        ) -> ResultadoProcesso {
            trava(&self.chamadas).push(requisicao.clone());
            let resposta = trava(&self.respostas).pop_front().unwrap_or_else(|| {
                ResultadoProcesso::falha(
                    EstadoExecucaoProcesso::FalhaAoIniciar,
                    "ExecutorFalso sem resposta programada.",
                )
            });
            if let Some(callback) = &requisicao.ao_receber_stdout {
                for linha in &resposta.linhas_stdout {
                    callback(linha);
                }
            }
            if let Some(callback) = &requisicao.ao_receber_stderr {
                for linha in &resposta.linhas_stderr {
                    callback(linha);
                }
            }
            resposta
        }
    }
}

#[cfg(test)]
mod testes {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use super::falso::ExecutorFalso;
    use super::*;

    fn cmd(argumentos: &[&str]) -> RequisicaoProcesso {
        RequisicaoProcesso {
            executavel: "cmd.exe".into(),
            argumentos: argumentos.iter().map(|a| a.to_string()).collect(),
            ..RequisicaoProcesso::default()
        }
    }

    fn sem_cancelamento() -> CancellationToken {
        CancellationToken::new()
    }

    // ---- Portes diretos de ExecutorProcessoTests.cs ----

    #[tokio::test]
    async fn executar_com_saida_grande_em_stdout_e_stderr_drena_em_paralelo_sem_travamento() {
        let linhas_out = Arc::new(AtomicUsize::new(0));
        let linhas_err = Arc::new(AtomicUsize::new(0));
        let contador_out = Arc::clone(&linhas_out);
        let contador_err = Arc::clone(&linhas_err);

        let requisicao = RequisicaoProcesso {
            argumentos: vec![
                "/c".into(),
                "for /L %i in (1,1,400) do @(echo OUT_%i & echo ERR_%i 1>&2)".into(),
            ],
            tempo_limite: Some(Duration::from_secs(15)),
            ao_receber_stdout: Some(Arc::new(move |_| {
                contador_out.fetch_add(1, Ordering::SeqCst);
            })),
            ao_receber_stderr: Some(Arc::new(move |_| {
                contador_err.fetch_add(1, Ordering::SeqCst);
            })),
            ..cmd(&[])
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido);
        assert_eq!(resultado.codigo_saida, Some(0));
        assert_eq!(resultado.linhas_stdout.len(), 400);
        assert_eq!(resultado.linhas_stderr.len(), 400);
        assert_eq!(linhas_out.load(Ordering::SeqCst), 400);
        assert_eq!(linhas_err.load(Ordering::SeqCst), 400);
    }

    #[tokio::test]
    async fn executar_quando_tempo_esgota_retorna_tempo_esgotado() {
        let requisicao = RequisicaoProcesso {
            tempo_limite: Some(Duration::from_millis(350)),
            ..cmd(&["/c", "ping -n 10 127.0.0.1 >nul"])
        };

        let inicio = Instant::now();
        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::TempoEsgotado);
        assert_eq!(resultado.codigo_saida, None);
        assert!(resultado.mensagem_erro.is_some());
        // `ping -n 10` levaria cerca de 9 s; o teste prova que a árvore foi encerrada.
        assert!(inicio.elapsed() < Duration::from_secs(4), "{:?}", inicio.elapsed());
    }

    #[tokio::test]
    async fn executar_quando_cancelado_retorna_cancelado() {
        let token = CancellationToken::new();
        let gatilho = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            gatilho.cancel();
        });
        let requisicao = RequisicaoProcesso {
            tempo_limite: Some(Duration::from_secs(15)),
            ..cmd(&["/c", "ping -n 10 127.0.0.1 >nul"])
        };

        let inicio = Instant::now();
        let resultado = ExecutorProcesso.executar(&requisicao, &token).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Cancelado);
        assert_eq!(resultado.codigo_saida, None);
        assert!(inicio.elapsed() < Duration::from_secs(4), "{:?}", inicio.elapsed());
    }

    #[tokio::test]
    async fn executar_executavel_inexistente_retorna_executavel_ausente_sem_panico() {
        let requisicao = RequisicaoProcesso {
            argumentos: vec!["--version".into()],
            ..RequisicaoProcesso::novo("executavel_que_nao_existe_central_colab_xyz.exe")
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::ExecutavelAusente);
        assert_eq!(resultado.codigo_saida, None);
        assert!(resultado.mensagem_erro.as_deref().is_some_and(|m| !m.trim().is_empty()));
    }

    // ---- Casos extras pedidos para o porte ----

    #[tokio::test]
    async fn saida_maior_que_1_mb_em_stdout_e_stderr_ao_mesmo_tempo_nao_trava() {
        // 1200 linhas de 1000 caracteres em cada fluxo: cerca de 1,2 MB por fluxo.
        let script = "$s = 'x' * 1000; for ($i = 0; $i -lt 1200; $i++) { \
                      [Console]::Out.WriteLine($s); [Console]::Error.WriteLine($s) }";
        let requisicao = RequisicaoProcesso {
            tempo_limite: Some(Duration::from_secs(60)),
            ..RequisicaoProcesso {
                argumentos: vec!["-NoProfile".into(), "-Command".into(), script.into()],
                ..RequisicaoProcesso::novo("powershell.exe")
            }
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        assert_eq!(resultado.codigo_saida, Some(0));
        let linha = "x".repeat(1000);
        let out = resultado.linhas_stdout.iter().filter(|l| **l == linha).count();
        let err = resultado.linhas_stderr.iter().filter(|l| **l == linha).count();
        assert_eq!(out, 1200);
        assert_eq!(err, 1200);
    }

    #[tokio::test]
    async fn timeout_mata_o_processo_e_nao_espera_o_fim_natural() {
        // O `ping` herda o stderr do cmd, então só encerrar o cmd não liberaria a drenagem.
        let requisicao = RequisicaoProcesso {
            tempo_limite: Some(Duration::from_millis(300)),
            ..cmd(&["/c", "ping -n 20 127.0.0.1 >nul 2>&1 & ping -n 20 127.0.0.1 1>&2"])
        };

        let inicio = Instant::now();
        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::TempoEsgotado);
        assert!(inicio.elapsed() < Duration::from_secs(4), "{:?}", inicio.elapsed());
    }

    #[tokio::test]
    async fn codigo_de_saida_diferente_de_zero_e_concluido_mas_nao_sucesso() {
        let resultado = ExecutorProcesso
            .executar(&cmd(&["/c", "exit 3"]), &sem_cancelamento())
            .await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido);
        assert_eq!(resultado.codigo_saida, Some(3));
        assert!(!resultado.sucesso());
    }

    #[tokio::test]
    async fn argumentos_com_espacos_e_aspas_chegam_intactos() {
        // `node -e` imprime os argumentos em JSON. Node interpreta a linha de comando como o
        // MSVCRT, a mesma convenção que o Rust usa para montar argumentos no Windows.
        let esperados = vec![
            "um dois três".to_string(),
            "aspas \"internas\" aqui".to_string(),
            "barra\\final\\".to_string(),
            "&|<>%^ sem shell".to_string(),
            String::new(),
        ];
        let requisicao = RequisicaoProcesso {
            argumentos: std::iter::once("-e".to_string())
                .chain(std::iter::once(
                    "process.stdout.write(JSON.stringify(process.argv.slice(1)))".to_string(),
                ))
                .chain(esperados.iter().cloned())
                .collect(),
            ..RequisicaoProcesso::novo("node")
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        let recebidos: Vec<String> =
            serde_json::from_str(&resultado.linhas_stdout.concat()).expect("JSON de argumentos");
        assert_eq!(recebidos, esperados);
    }

    #[tokio::test]
    async fn variaveis_de_ambiente_definidas_e_removidas_chegam_ao_processo() {
        let requisicao = RequisicaoProcesso {
            variaveis_ambiente: vec![
                // Só ASCII: o cmd devolve a saída na codepage OEM, não em UTF-8.
                ("CENTRAL_COLAB_TESTE_DEFINIDA".into(), Some("valor com espaco".into())),
                ("PROCESSOR_ARCHITECTURE".into(), None),
            ],
            ..cmd(&["/V:ON", "/c", "echo definida=!CENTRAL_COLAB_TESTE_DEFINIDA! \
                     removida=%PROCESSOR_ARCHITECTURE%"])
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        assert_eq!(
            resultado.linhas_stdout,
            vec!["definida=valor com espaco removida=%PROCESSOR_ARCHITECTURE%".to_string()]
        );
    }

    #[tokio::test]
    async fn diretorio_de_trabalho_e_aplicado_ao_processo() {
        let pasta = tempfile::tempdir().expect("pasta temporária");
        let requisicao = RequisicaoProcesso {
            diretorio_trabalho: Some(pasta.path().to_path_buf()),
            ..cmd(&["/c", "cd"])
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        let esperado = pasta.path().to_string_lossy();
        assert_eq!(resultado.linhas_stdout.len(), 1);
        assert!(resultado.linhas_stdout[0].trim().eq_ignore_ascii_case(&esperado));
    }

    #[tokio::test]
    async fn diretorio_de_trabalho_inexistente_falha_antes_de_iniciar() {
        let requisicao = RequisicaoProcesso {
            diretorio_trabalho: Some(PathBuf::from("Z:\\pasta_que_nao_existe_central_colab")),
            ..cmd(&["/c", "echo oi"])
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::FalhaAoIniciar);
        assert_eq!(resultado.codigo_saida, None);
    }

    #[tokio::test]
    async fn executavel_vazio_retorna_executavel_ausente() {
        let resultado = ExecutorProcesso
            .executar(&RequisicaoProcesso::novo("   "), &sem_cancelamento())
            .await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::ExecutavelAusente);
    }

    #[tokio::test]
    async fn entrada_mantida_aberta_chega_ao_processo() {
        let requisicao = RequisicaoProcesso {
            manter_entrada_aberta: true,
            ..cmd(&["/V:ON", "/c", "set /p VALOR= & echo recebido=!VALOR!"])
        };

        let mut processo = ExecutorProcesso.iniciar(&requisicao).await.expect("iniciou");
        assert!(processo.entrada_aberta());
        processo.escrever_entrada("abc\r\n").await;
        let resultado = processo.aguardar_conclusao(&sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        assert_eq!(resultado.linhas_stdout, vec!["recebido=abc".to_string()]);
    }

    /// Regressão do cancelamento: um escritor separado escreve enquanto `aguardar_conclusao`
    /// corre até o fim. Em 20 repetições, o `P` sai em instantes diferentes da saída grande,
    /// e nenhuma linha de stdout pode se perder.
    #[tokio::test]
    async fn escritor_separado_enviado_perto_do_fim_nao_perde_saida_grande() {
        const LINHAS: usize = 3000;
        for repeticao in 0..20_u64 {
            let recebidas = Arc::new(AtomicUsize::new(0));
            let contador = Arc::clone(&recebidas);
            let script = format!("for /L %i in (1,1,{LINHAS}) do @echo OUT_%i");
            let requisicao = RequisicaoProcesso {
                manter_entrada_aberta: true,
                tempo_limite: Some(Duration::from_secs(30)),
                ao_receber_stdout: Some(Arc::new(move |_| {
                    contador.fetch_add(1, Ordering::SeqCst);
                })),
                ..cmd(&["/c", script.as_str()])
            };

            let mut processo = ExecutorProcesso.iniciar(&requisicao).await.expect("iniciou");
            let escritor = processo.separar_entrada().expect("entrada aberta");
            let token = sem_cancelamento();

            // O atraso varia por repetição: o `P` cai no início, no meio ou perto do fim da saída.
            let (resultado, _enviado) = tokio::join!(
                processo.aguardar_conclusao(&token),
                async {
                    tokio::time::sleep(Duration::from_millis(repeticao)).await;
                    escritor.escrever("P\r\n").await
                }
            );

            assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "repetição {repeticao}: {resultado:?}");
            assert_eq!(resultado.codigo_saida, Some(0), "repetição {repeticao}");
            assert_eq!(resultado.linhas_stdout.len(), LINHAS, "repetição {repeticao}: linhas perdidas");
            assert_eq!(recebidas.load(Ordering::SeqCst), LINHAS, "repetição {repeticao}: callback perdeu linhas");
        }
    }

    /// `fechar_entrada` fecha o pipe mesmo com um escritor separado ainda vivo.
    #[tokio::test]
    async fn fechar_entrada_fecha_o_pipe_mesmo_com_escritor_separado_vivo() {
        let requisicao = RequisicaoProcesso {
            manter_entrada_aberta: true,
            tempo_limite: Some(Duration::from_secs(10)),
            ..cmd(&["/V:ON", "/c", "set /p VALOR= & echo fim"])
        };

        let mut processo = ExecutorProcesso.iniciar(&requisicao).await.expect("iniciou");
        let escritor = processo.separar_entrada().expect("entrada aberta");
        processo.fechar_entrada();

        assert!(!processo.entrada_aberta());
        assert!(!escritor.escrever("tarde demais\r\n").await, "escrita depois de fechar deve falhar");
        let resultado = processo.aguardar_conclusao(&sem_cancelamento()).await;
        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
    }

    #[tokio::test]
    async fn entrada_fechada_por_padrao_nao_deixa_o_processo_esperando() {
        let requisicao = RequisicaoProcesso {
            tempo_limite: Some(Duration::from_secs(10)),
            ..cmd(&["/V:ON", "/c", "set /p VALOR= & echo fim"])
        };

        let inicio = Instant::now();
        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        assert!(inicio.elapsed() < Duration::from_secs(8));
    }

    #[tokio::test]
    async fn saida_utf16le_e_decodificada_em_linhas() {
        let requisicao = RequisicaoProcesso {
            codificacao_saida: Codificacao::Utf16Le,
            // Sem espaço antes do `&`: o cmd incluiria o espaço na linha.
            ..cmd(&["/U", "/c", "echo ola&echo mundo"])
        };

        let resultado = ExecutorProcesso.executar(&requisicao, &sem_cancelamento()).await;

        assert_eq!(resultado.estado, EstadoExecucaoProcesso::Concluido, "{resultado:?}");
        assert_eq!(resultado.linhas_stdout, vec!["ola".to_string(), "mundo".to_string()]);
    }

    #[tokio::test]
    async fn requisicao_nao_expoe_valores_de_ambiente_no_debug() {
        let requisicao = RequisicaoProcesso {
            variaveis_ambiente: vec![("SEGREDO".into(), Some("nao-mostrar".into()))],
            ..RequisicaoProcesso::novo("cmd.exe")
        };

        let texto = format!("{requisicao:?}");

        assert!(!texto.contains("nao-mostrar"));
        assert!(texto.contains("1 entradas"));
    }

    // ---- Decodificador de linhas (sem processo) ----

    fn linhas_utf8(partes: &[&[u8]]) -> Vec<String> {
        let mut decodificador = DecodificadorLinhas::new(Codificacao::Utf8);
        let mut saida = Vec::new();
        for parte in partes {
            decodificador.alimentar(parte, &mut saida);
        }
        decodificador.finalizar(&mut saida);
        saida
    }

    #[test]
    fn decodificador_separa_lf_crlf_e_cr_isolado() {
        assert_eq!(linhas_utf8(&[b"a\nb\r\nc\rd"]), vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn decodificador_nao_perde_crlf_partido_entre_blocos() {
        assert_eq!(linhas_utf8(&[b"a\r", b"\nb\n"]), vec!["a", "b"]);
    }

    #[test]
    fn decodificador_descarta_ultima_linha_vazia_e_mantem_parcial() {
        assert_eq!(linhas_utf8(&[b"a\n"]), vec!["a"]);
        assert_eq!(linhas_utf8(&[b"a\nsem fim"]), vec!["a", "sem fim"]);
    }

    #[test]
    fn decodificador_remove_bom_do_inicio_do_fluxo() {
        assert_eq!(linhas_utf8(&["\u{feff}ola\n".as_bytes()]), vec!["ola"]);
    }

    #[test]
    fn decodificador_utf8_partido_no_meio_de_um_caractere_nao_quebra() {
        // "ç" é C3 A7; o corte cai entre os dois bytes.
        assert_eq!(linhas_utf8(&[&[b'a', 0xC3], &[0xA7, b'\n']]), vec!["aç"]);
    }

    #[test]
    fn decodificador_utf16le_separa_linhas_e_respeita_bloco_de_um_byte() {
        let bytes: Vec<u8> = "ol\u{e1}\r\nmundo\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut decodificador = DecodificadorLinhas::new(Codificacao::Utf16Le);
        let mut saida = Vec::new();
        for byte in &bytes {
            decodificador.alimentar(&[*byte], &mut saida);
        }
        decodificador.finalizar(&mut saida);
        assert_eq!(saida, vec!["ol\u{e1}", "mundo"]);
    }

    #[test]
    fn codificar_utf16le_gera_dois_bytes_por_unidade() {
        assert_eq!(codificar("A", Codificacao::Utf16Le), vec![0x41, 0x00]);
        assert_eq!(codificar("A", Codificacao::Utf8), vec![0x41]);
    }

    // ---- Falso ----

    #[tokio::test]
    async fn falso_devolve_respostas_programadas_registra_pedidos_e_emite_linhas() {
        let falso = ExecutorFalso::new();
        falso.responder(ResultadoProcesso::concluido(0, vec!["p1".into()]));
        falso.responder(ResultadoProcesso::falha(EstadoExecucaoProcesso::TempoEsgotado, "demorou"));

        let recebidas = Arc::new(Mutex::new(Vec::new()));
        let copia = Arc::clone(&recebidas);
        let requisicao = RequisicaoProcesso {
            ao_receber_stdout: Some(Arc::new(move |linha: &str| {
                trava(&copia).push(linha.to_string());
            })),
            ..RequisicaoProcesso::novo("wsl.exe")
        };

        let primeira = falso.executar(&requisicao, &sem_cancelamento()).await;
        let segunda = falso.executar(&requisicao, &sem_cancelamento()).await;
        let terceira = falso.executar(&requisicao, &sem_cancelamento()).await;

        assert!(primeira.sucesso());
        assert_eq!(segunda.estado, EstadoExecucaoProcesso::TempoEsgotado);
        assert_eq!(terceira.estado, EstadoExecucaoProcesso::FalhaAoIniciar);
        assert_eq!(falso.chamadas().len(), 3);
        assert_eq!(*trava(&recebidas), vec!["p1".to_string()]);
    }
}
