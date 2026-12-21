//! Pastas do Drive usadas pela Central (porte de `DestinosDrive.cs`).
//!
//! Regras de segurança (iguais ao C#):
//! - caminho relativo não pode ser absoluto nem conter `..`;
//! - o caminho resolvido precisa ficar dentro da raiz;
//! - um segmento que seja junction ou link simbólico apontando para fora da raiz é recusado;
//! - pasta só é criada com pedido explícito (`resolver_e_criar_destino`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const URL_MEU_DRIVE_WEB: &str = "https://drive.google.com/drive/my-drive";

const SEPARADOR: char = std::path::MAIN_SEPARATOR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinoDrive {
    MeuDrive,
    OpenCodeWorkspace,
    OpenCodeOutputs,
    OpenCodeLogs,
    OpenCodeDiagnostico,
    MidiaEntrada,
    MidiaBiblioteca,
    MidiaEstado,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoDestinoDrive {
    pub valido: bool,
    pub destino: DestinoDrive,
    pub caminho_completo: Option<PathBuf>,
    pub url_web: &'static str,
    pub criada: bool,
    pub mensagem_erro: Option<String>,
}

/// Caminho relativo à raiz do Meu Drive. Vazio para `MeuDrive`.
pub fn caminho_relativo(destino: DestinoDrive) -> &'static str {
    match destino {
        DestinoDrive::MeuDrive => "",
        DestinoDrive::OpenCodeWorkspace => "opencode-glimmer-colab\\workspace",
        DestinoDrive::OpenCodeOutputs => "opencode-glimmer-colab\\outputs",
        DestinoDrive::OpenCodeLogs => "opencode-glimmer-colab\\logs",
        DestinoDrive::OpenCodeDiagnostico => "opencode-glimmer-colab\\diagnostico",
        DestinoDrive::MidiaEntrada => "midia-av1\\entrada",
        DestinoDrive::MidiaBiblioteca => "midia-av1\\biblioteca",
        DestinoDrive::MidiaEstado => "midia-av1\\estado",
    }
}

/// Resolve o destino sem criar nada no disco (`criarSeAusente: false` do C#).
pub fn resolver_destino(raiz: &Path, destino: DestinoDrive) -> ResultadoDestinoDrive {
    match validar_caminho_dentro_da_raiz(raiz, caminho_relativo(destino)) {
        Ok(caminho) => ResultadoDestinoDrive {
            valido: true,
            destino,
            caminho_completo: Some(caminho),
            url_web: URL_MEU_DRIVE_WEB,
            criada: false,
            mensagem_erro: None,
        },
        Err(mensagem) => invalido(destino, mensagem),
    }
}

/// Resolve e, se faltar, cria a pasta (`criarSeAusente: true` do C#). Só chamar com pedido explícito.
pub fn resolver_e_criar_destino(
    raiz: &Path,
    destino: DestinoDrive,
) -> io::Result<ResultadoDestinoDrive> {
    let mut resultado = resolver_destino(raiz, destino);
    if let Some(caminho) = resultado
        .caminho_completo
        .as_deref()
        .filter(|c| !c.is_dir())
    {
        fs::create_dir_all(caminho)?;
        resultado.criada = true;
    }
    Ok(resultado)
}

/// Valida `relativo` dentro de `raiz` e devolve o caminho completo, ou a mensagem de erro.
/// Não cria nada. Espelha `ValidarCaminhoDentroDaRaiz`.
pub fn validar_caminho_dentro_da_raiz(raiz: &Path, relativo: &str) -> Result<PathBuf, String> {
    if raiz.to_string_lossy().trim().is_empty() {
        return Err("A raiz do Meu Drive não foi informada.".to_owned());
    }
    if e_absoluto(relativo) {
        return Err("Caminho relativo não pode ser absoluto.".to_owned());
    }

    let partes: Vec<&str> = relativo
        .split(['\\', '/'])
        .filter(|parte| !parte.is_empty() && *parte != ".")
        .collect();
    if partes.contains(&"..") {
        return Err("Caminho não pode conter navegação '..'.".to_owned());
    }

    let raiz_completa = normalizar_diretorio(
        std::path::absolute(raiz).map_err(|erro| format!("Caminho inválido: {erro}"))?,
    );

    let mut destino = PathBuf::from(&raiz_completa);
    for parte in &partes {
        destino.push(parte);
    }
    let destino_completo = normalizar_diretorio(destino);

    if !esta_dentro_da_raiz(&raiz_completa, &destino_completo) {
        return Err("O caminho resolvido escapa da raiz do Meu Drive.".to_owned());
    }

    let raiz_canonica = match alvo_real_se_link(Path::new(&raiz_completa)) {
        Some(alvo) => normalizar_diretorio(alvo),
        None => raiz_completa.clone(),
    };

    let mut atual = PathBuf::from(&raiz_completa);
    for parte in &partes {
        atual.push(parte);
        if !atual.exists() {
            break;
        }
        if let Some(alvo) = alvo_real_se_link(&atual) {
            if !esta_dentro_da_raiz(&raiz_canonica, &normalizar_diretorio(alvo)) {
                return Err(format!(
                    "O segmento '{parte}' aponta para fora da raiz do Meu Drive (junction/link simbólico)."
                ));
            }
        }
    }

    Ok(PathBuf::from(destino_completo))
}

fn invalido(destino: DestinoDrive, mensagem: String) -> ResultadoDestinoDrive {
    ResultadoDestinoDrive {
        valido: false,
        destino,
        caminho_completo: None,
        url_web: URL_MEU_DRIVE_WEB,
        criada: false,
        mensagem_erro: Some(mensagem),
    }
}

/// `Path.IsPathRooted`: começa com separador (`\fora`) ou com unidade (`C:foo`).
fn e_absoluto(relativo: &str) -> bool {
    relativo.starts_with(['\\', '/']) || (relativo.len() >= 2 && relativo.as_bytes()[1] == b':')
}

/// Remove separadores finais, mas mantém a raiz de unidade (`C:\`), senão `C:` viraria caminho relativo.
fn normalizar_diretorio(caminho: impl Into<PathBuf>) -> String {
    let texto = caminho.into().to_string_lossy().into_owned();
    let aparado = texto.trim_end_matches(['\\', '/']);
    if aparado.len() == 2 && aparado.ends_with(':') {
        format!("{aparado}{SEPARADOR}")
    } else {
        aparado.to_owned()
    }
}

fn esta_dentro_da_raiz(raiz: &str, candidato: &str) -> bool {
    let raiz = raiz.to_lowercase();
    let candidato = candidato.to_lowercase();
    if raiz == candidato {
        return true;
    }
    let prefixo = if raiz.ends_with(SEPARADOR) {
        raiz
    } else {
        format!("{raiz}{SEPARADOR}")
    };
    candidato.starts_with(&prefixo)
}

/// Alvo real de um link (symlink ou junction). `None` para caminho comum.
/// `FileType::is_symlink` do Rust também cobre junctions (mount points) no Windows.
fn alvo_real_se_link(caminho: &Path) -> Option<PathBuf> {
    let metadados = fs::symlink_metadata(caminho).ok()?;
    if !metadados.file_type().is_symlink() {
        return None;
    }
    fs::canonicalize(caminho).ok().map(remover_prefixo_verbatim)
}

/// `canonicalize` no Windows devolve `\\?\C:\...`; o prefixo é removido para comparar com caminhos comuns.
fn remover_prefixo_verbatim(caminho: PathBuf) -> PathBuf {
    let texto = caminho.to_string_lossy();
    match texto.strip_prefix(r"\\?\") {
        Some(resto) if !resto.starts_with("UNC\\") => PathBuf::from(resto),
        _ => caminho,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use tempfile::TempDir;

    fn temp() -> TempDir {
        TempDir::new().expect("pasta temporária")
    }

    /// C#: DriveTestes.DestinosDrive_ValidaCaminhosENaoCriaSemPedidoExplicito (linha 110)
    #[test]
    fn destinos_drive_valida_caminhos_e_nao_cria_sem_pedido_explicito() {
        let pasta = temp();
        let raiz = pasta.path();

        let destino = resolver_destino(raiz, DestinoDrive::OpenCodeWorkspace);
        assert!(destino.valido);
        assert!(!destino.criada);
        assert_eq!(destino.url_web, URL_MEU_DRIVE_WEB);
        let caminho = destino.caminho_completo.expect("caminho");
        assert!(!caminho.exists(), "resolver não pode criar a pasta");

        let traversal = validar_caminho_dentro_da_raiz(raiz, "..\\fora");
        assert!(traversal.is_err());

        let absoluto = validar_caminho_dentro_da_raiz(raiz, &raiz.to_string_lossy());
        assert!(absoluto.is_err());
    }

    /// C#: DriveTestes.DestinosDrive_JunctionParaForaDaRaiz_Rejeita (linha 127)
    /// Cria um link de diretório; sem privilégio, cai para `mklink /J`. Se nenhum funcionar,
    /// o teste termina sem verificar (o C# faz o mesmo) e imprime aviso.
    #[test]
    fn destinos_drive_junction_para_fora_da_raiz_rejeita() {
        let pasta = temp();
        let raiz = pasta.path().join("raiz");
        let fora = pasta.path().join("fora");
        fs::create_dir_all(&raiz).unwrap();
        fs::create_dir_all(&fora).unwrap();
        let opencode = raiz.join("opencode-glimmer-colab");
        fs::create_dir_all(&opencode).unwrap();
        let link = opencode.join("workspace");

        if !criar_link_de_diretorio(&link, &fora) {
            eprintln!(
                "AVISO: ambiente sem permissão para symlink nem junction; teste não verificou nada"
            );
            return;
        }
        if !link.is_dir() {
            eprintln!(
                "AVISO: link criado mas não visível como diretório; teste não verificou nada"
            );
            return;
        }

        let resultado = resolver_destino(&raiz, DestinoDrive::OpenCodeWorkspace);
        assert!(!resultado.valido);
        let mensagem = resultado.mensagem_erro.unwrap_or_default();
        assert!(
            mensagem.to_lowercase().contains("fora da raiz"),
            "mensagem: {mensagem}"
        );
    }

    fn criar_link_de_diretorio(link: &Path, alvo: &Path) -> bool {
        #[cfg(windows)]
        {
            if std::os::windows::fs::symlink_dir(alvo, link).is_ok() {
                return true;
            }
            std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(alvo)
                .output()
                .map(|saida| saida.status.success())
                .unwrap_or(false)
        }
        #[cfg(not(windows))]
        {
            std::os::unix::fs::symlink(alvo, link).is_ok()
        }
    }

    #[test]
    fn criar_destino_so_com_pedido_explicito() {
        let pasta = temp();
        let sem_pedido = resolver_destino(pasta.path(), DestinoDrive::MidiaEntrada);
        assert!(!sem_pedido.criada);
        assert!(!sem_pedido.caminho_completo.unwrap().exists());

        let com_pedido =
            resolver_e_criar_destino(pasta.path(), DestinoDrive::MidiaEntrada).unwrap();
        assert!(com_pedido.criada);
        assert!(com_pedido.caminho_completo.unwrap().is_dir());
    }

    #[test]
    fn raiz_vazia_e_recusada() {
        let erro = validar_caminho_dentro_da_raiz(Path::new("   "), "midia-av1").unwrap_err();
        assert!(erro.contains("não foi informada"));
    }
}
