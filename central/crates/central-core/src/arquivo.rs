//! Escrita atômica de arquivos (porte de `EscritaAtomicaArquivo`, em
//! `src/CentralColab.Core/Ajustes/ArmazenamentoAjustes.cs`).
//!
//! Sequência: cria `.{nome}.{id}.tmp` no mesmo diretório (criação exclusiva),
//! grava, força a gravação em disco (`FILE_FLAG_WRITE_THROUGH` + `sync_all`),
//! fecha e troca pelo destino com `rename`. No Windows, o `rename` da std usa
//! `MoveFileEx(MOVEFILE_REPLACE_EXISTING)`, então substitui o destino existente
//! (equivalente ao `File.Move(..., overwrite: true)` do C#).
//! Se qualquer etapa falhar, o temporário é removido e o destino fica como estava.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Falha de gravação, com o caminho de destino para diagnóstico.
#[derive(Debug, thiserror::Error)]
#[error("falha ao gravar '{}': {origem}", .caminho.display())]
pub struct ErroEscrita {
    pub caminho: PathBuf,
    #[source]
    pub origem: io::Error,
}

/// `FILE_FLAG_WRITE_THROUGH`: mesmo flag usado pelo `FileStream` do C#.
#[cfg(windows)]
const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;

static CONTADOR_TEMPORARIOS: AtomicU64 = AtomicU64::new(0);

/// Grava `texto` em UTF-8 de forma atômica.
pub fn gravar_texto(destino: &Path, texto: &str) -> Result<(), ErroEscrita> {
    gravar_bytes(destino, texto.as_bytes())
}

/// Grava `bytes` de forma atômica. Cria o diretório do destino se faltar.
pub fn gravar_bytes(destino: &Path, bytes: &[u8]) -> Result<(), ErroEscrita> {
    gravar_com_etapa(destino, bytes, |_| Ok(())).map_err(|origem| ErroEscrita {
        caminho: destino.to_path_buf(),
        origem,
    })
}

/// Como [`gravar_bytes`], mas executa `antes_de_trocar` com o temporário já
/// gravado e fechado. Existe para simular falhas no meio da operação nos testes.
fn gravar_com_etapa(
    destino: &Path,
    bytes: &[u8],
    antes_de_trocar: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(diretorio) = destino.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(diretorio)?;
    }

    let temporario = caminho_temporario(destino);
    // Se a criação falhar, nada foi criado: não há temporário a limpar.
    let mut arquivo = abrir_temporario(&temporario)?;
    let escrita = arquivo.write_all(bytes).and_then(|()| arquivo.sync_all());
    // Fecha o handle antes da troca: no Windows, arquivo aberto sem
    // FILE_SHARE_DELETE não pode ser substituído.
    drop(arquivo);

    let resultado = escrita
        .and_then(|()| antes_de_trocar(&temporario))
        .and_then(|()| fs::rename(&temporario, destino));

    if resultado.is_err() {
        // Limpeza best-effort: o erro original é o que importa ao chamador.
        let _ = fs::remove_file(&temporario);
    }
    resultado
}

fn abrir_temporario(caminho: &Path) -> io::Result<File> {
    let mut opcoes = OpenOptions::new();
    opcoes.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opcoes.custom_flags(FILE_FLAG_WRITE_THROUGH);
    }
    opcoes.open(caminho)
}

/// Nome `.{nome}.{pid}-{nanos}-{seq}.tmp` no mesmo diretório do destino.
fn caminho_temporario(destino: &Path) -> PathBuf {
    let diretorio = destino.parent().unwrap_or(Path::new(""));
    let nome = destino
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let agora = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let sequencia = CONTADOR_TEMPORARIOS.fetch_add(1, Ordering::Relaxed);
    diretorio.join(format!(
        ".{nome}.{:x}-{agora:x}-{sequencia:x}.tmp",
        std::process::id()
    ))
}

#[cfg(test)]
mod testes {
    use super::*;
    use tempfile::TempDir;

    /// Temporários órfãos (`.*.tmp`) presentes em `pasta`.
    fn temporarios_em(pasta: &Path) -> Vec<String> {
        fs::read_dir(pasta)
            .unwrap()
            .map(|entrada| entrada.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|nome| nome.starts_with('.') && nome.ends_with(".tmp"))
            .collect()
    }

    #[test]
    fn gravar_cria_arquivo_novo_sem_temporario_sobrando() {
        let pasta = TempDir::new().unwrap();
        let destino = pasta.path().join("estado.json");

        gravar_texto(&destino, "{\"ok\":true}").unwrap();

        assert_eq!(fs::read_to_string(&destino).unwrap(), "{\"ok\":true}");
        assert!(temporarios_em(pasta.path()).is_empty());
    }

    #[test]
    fn gravar_substitui_arquivo_existente() {
        let pasta = TempDir::new().unwrap();
        let destino = pasta.path().join("estado.json");
        fs::write(&destino, "antigo").unwrap();

        gravar_texto(&destino, "novo").unwrap();

        assert_eq!(fs::read_to_string(&destino).unwrap(), "novo");
        assert!(temporarios_em(pasta.path()).is_empty());
    }

    #[test]
    fn gravar_cria_diretorio_inexistente() {
        let pasta = TempDir::new().unwrap();
        let destino = pasta.path().join("a").join("b").join("estado.json");

        gravar_texto(&destino, "conteudo").unwrap();

        assert_eq!(fs::read_to_string(&destino).unwrap(), "conteudo");
    }

    #[test]
    fn falha_ao_criar_diretorio_retorna_erro_e_nao_cria_nada() {
        let pasta = TempDir::new().unwrap();
        // O "diretório" do destino é um arquivo comum: criar a pasta falha.
        let bloqueio = pasta.path().join("bloqueio");
        fs::write(&bloqueio, "x").unwrap();
        let destino = bloqueio.join("estado.json");

        assert!(gravar_texto(&destino, "novo").is_err());
        assert_eq!(fs::read_to_string(&bloqueio).unwrap(), "x");
    }

    #[test]
    fn falha_antes_da_troca_preserva_destino_e_nao_deixa_temporario() {
        let pasta = TempDir::new().unwrap();
        let destino = pasta.path().join("estado.json");
        fs::write(&destino, "antigo").unwrap();

        let resultado = gravar_com_etapa(&destino, b"novo", |temporario| {
            // Quando a falha ocorre, o temporário já está gravado.
            assert!(temporario.exists());
            Err(io::Error::other("falha simulada no meio da gravação"))
        });

        assert!(resultado.is_err());
        assert_eq!(fs::read_to_string(&destino).unwrap(), "antigo");
        assert!(temporarios_em(pasta.path()).is_empty());
    }

    #[test]
    fn falha_na_troca_preserva_destino_e_remove_temporario() {
        // Destino é um diretório não vazio: substituí-lo por um arquivo falha
        // no `rename`, tanto no Windows quanto no Unix.
        let pasta = TempDir::new().unwrap();
        let destino = pasta.path().join("estado.json");
        fs::create_dir(&destino).unwrap();
        fs::write(destino.join("dentro.txt"), "preservado").unwrap();

        assert!(gravar_texto(&destino, "novo").is_err());

        assert!(destino.is_dir());
        assert_eq!(
            fs::read_to_string(destino.join("dentro.txt")).unwrap(),
            "preservado"
        );
        assert!(temporarios_em(pasta.path()).is_empty());
    }
}
