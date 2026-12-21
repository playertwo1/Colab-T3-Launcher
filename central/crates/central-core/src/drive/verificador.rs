//! Confere tamanho e SHA-256 de um arquivo recebido (porte de `VerificadorArquivoDrive.cs`).
//!
//! O arquivo é lido em blocos de 80 KiB, sem carregar tudo na memória. Abre com
//! compartilhamento de leitura (`FileShare.Read` do C#) e não altera o arquivo.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use sha2::{Digest, Sha256};

use super::hex_minusculo;

const TAMANHO_BUFFER: usize = 81_920;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgressoVerificacaoArquivo {
    pub bytes_lidos: u64,
    pub total_bytes: u64,
}

/// Callback de progresso. Chamado depois de cada bloco lido.
pub type Progresso = Arc<dyn Fn(ProgressoVerificacaoArquivo) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoVerificacaoArquivo {
    pub corresponde: bool,
    pub tamanho_corresponde: bool,
    pub sha256_corresponde: bool,
    pub tamanho_observado: u64,
    pub sha256_observado: String,
    pub mensagem: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ErroVerificacao {
    #[error("caminho do arquivo não informado")]
    CaminhoNaoInformado,
    #[error("operação cancelada")]
    Cancelado,
    #[error("erro de leitura: {0}")]
    Io(#[from] io::Error),
}

/// Confere `caminho` contra o tamanho e o SHA-256 informados pela outra ponta.
/// `tamanho_esperado` nulo ou `sha256_esperado` em branco significa "não conferir esse campo".
pub async fn verificar(
    caminho: PathBuf,
    tamanho_esperado: Option<u64>,
    sha256_esperado: Option<String>,
    progresso: Option<Progresso>,
    cancelamento: CancellationToken,
) -> Result<ResultadoVerificacaoArquivo, ErroVerificacao> {
    if caminho.as_os_str().to_string_lossy().trim().is_empty() {
        return Err(ErroVerificacao::CaminhoNaoInformado);
    }

    let tarefa = tokio::task::spawn_blocking(move || {
        verificar_bloqueante(
            &caminho,
            tamanho_esperado,
            sha256_esperado.as_deref(),
            progresso.as_ref(),
            &cancelamento,
        )
    });
    match tarefa.await {
        Ok(resultado) => resultado,
        Err(erro_tarefa) => Err(ErroVerificacao::Io(io::Error::other(erro_tarefa))),
    }
}

fn verificar_bloqueante(
    caminho: &Path,
    tamanho_esperado: Option<u64>,
    sha256_esperado: Option<&str>,
    progresso: Option<&Progresso>,
    cancelamento: &CancellationToken,
) -> Result<ResultadoVerificacaoArquivo, ErroVerificacao> {
    if !caminho.is_file() {
        return Ok(ResultadoVerificacaoArquivo {
            corresponde: false,
            tamanho_corresponde: false,
            sha256_corresponde: false,
            tamanho_observado: 0,
            sha256_observado: String::new(),
            mensagem: "Arquivo não encontrado para verificação.".to_owned(),
        });
    }

    let total_bytes = fs::metadata(caminho)?.len();
    let mut arquivo = abrir_com_leitura_compartilhada(caminho)?;
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; TAMANHO_BUFFER];
    let mut bytes_lidos: u64 = 0;

    loop {
        if cancelamento.is_cancelled() {
            return Err(ErroVerificacao::Cancelado);
        }
        let lidos = arquivo.read(&mut buffer)?;
        if lidos == 0 {
            break;
        }
        sha.update(&buffer[..lidos]);
        bytes_lidos += lidos as u64;
        if let Some(callback) = progresso {
            callback(ProgressoVerificacaoArquivo {
                bytes_lidos,
                total_bytes,
            });
        }
    }

    let hash_observado = hex_minusculo(&sha.finalize());
    let tamanho_ok = tamanho_esperado.is_none_or(|esperado| bytes_lidos == esperado);
    let hash_ok = match sha256_esperado.map(str::trim).filter(|h| !h.is_empty()) {
        None => true,
        Some(esperado) => hash_observado.eq_ignore_ascii_case(esperado),
    };

    let corresponde = tamanho_ok && hash_ok;
    let mensagem = match (corresponde, tamanho_ok, hash_ok) {
        (true, _, _) => {
            "Tamanho e SHA-256 conferem com os valores informados pela outra ponta.".to_owned()
        }
        (false, false, false) => "Tamanho e SHA-256 divergem dos valores informados.".to_owned(),
        (false, false, true) => format!(
            "Tamanho divergente: esperado {} bytes, encontrado {bytes_lidos} bytes.",
            tamanho_esperado.map_or_else(|| "?".to_owned(), |t| t.to_string())
        ),
        (false, true, _) => "SHA-256 divergente do valor informado.".to_owned(),
    };

    Ok(ResultadoVerificacaoArquivo {
        corresponde,
        tamanho_corresponde: tamanho_ok,
        sha256_corresponde: hash_ok,
        tamanho_observado: bytes_lidos,
        sha256_observado: hash_observado,
        mensagem,
    })
}

/// Abre para leitura permitindo que outros leiam (`FileShare.Read`); bloqueia escrita e exclusão.
fn abrir_com_leitura_compartilhada(caminho: &Path) -> io::Result<File> {
    let mut opcoes = fs::OpenOptions::new();
    opcoes.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        opcoes.share_mode(FILE_SHARE_READ);
    }
    opcoes.open(caminho)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::drive::sha256_hex;
    use std::sync::Mutex;
    use tempfile::TempDir;

    /// C#: DriveTestes.VerificadorArquivoDrive_ConfereSha256TamanhoEProgresso (linha 251)
    #[tokio::test]
    async fn verificador_arquivo_drive_confere_sha256_tamanho_e_progresso() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("payload.bin");
        let dados = b"conteudo-de-teste-drive-sha256";
        fs::write(&caminho, dados).unwrap();
        let sha = sha256_hex(dados);

        let ultimo_progresso = Arc::new(Mutex::new(0u64));
        let capturado = Arc::clone(&ultimo_progresso);
        let progresso: Progresso = Arc::new(move |p: ProgressoVerificacaoArquivo| {
            *capturado.lock().unwrap() = p.bytes_lidos;
        });

        let ok = verificar(
            caminho.clone(),
            Some(dados.len() as u64),
            Some(sha.clone()),
            Some(progresso),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(ok.corresponde);
        assert_eq!(*ultimo_progresso.lock().unwrap(), dados.len() as u64);

        let divergente = verificar(
            caminho,
            Some(dados.len() as u64 + 1),
            Some(sha),
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(!divergente.corresponde);
        assert!(!divergente.tamanho_corresponde);
        assert!(divergente.sha256_corresponde);
    }

    #[tokio::test]
    async fn arquivo_ausente_nao_gera_erro_e_informa_mensagem() {
        let pasta = TempDir::new().unwrap();
        let resultado = verificar(
            pasta.path().join("nao-existe.bin"),
            None,
            None,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(!resultado.corresponde);
        assert_eq!(
            resultado.mensagem,
            "Arquivo não encontrado para verificação."
        );
    }

    #[tokio::test]
    async fn cancelamento_antes_da_leitura_devolve_cancelado() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join("payload.bin");
        fs::write(&caminho, b"abc").unwrap();
        let cancelamento = CancellationToken::new();
        cancelamento.cancel();
        let erro = verificar(caminho, None, None, None, cancelamento)
            .await
            .unwrap_err();
        assert!(matches!(erro, ErroVerificacao::Cancelado));
    }

    #[tokio::test]
    async fn caminho_vazio_e_recusado() {
        let erro = verificar(
            PathBuf::from("  "),
            None,
            None,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
        assert!(matches!(erro, ErroVerificacao::CaminhoNaoInformado));
    }
}
