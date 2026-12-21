//! Pasta do launcher empacotada como recurso do Tauri (`launcher/`), e os dois atalhos da
//! página Compatibilidade: configurar o OpenCode e abrir a central antiga (porte de
//! `ServicoDialogoWpf.AbrirConfigurarOpenCode` e `AbrirCentralAntiga`).
//!
//! Os scripts não são alterados nem movidos: o `Colab-T3.bat` continua sendo a recuperação.
//! Nada aqui recebe caminho da interface; os programas saem com argumentos separados.

use std::io;
use std::path::{Path, PathBuf};

use central_core::adaptador::{localizar_launcher, ARQUIVO_BAT};

pub const ARQUIVO_CONFIGURAR_OPENCODE: &str = "configurar-opencode.ps1";

const ERRO_SCRIPT_AUSENTE: &str = "O script 'configurar-opencode.ps1' não foi encontrado na pasta do launcher.";
const ERRO_SEM_POWERSHELL7: &str =
    "Este passo precisa do PowerShell 7. Instale pelo Terminal com: winget install Microsoft.PowerShell";
const ERRO_ABRIR_OPENCODE: &str =
    "Não foi possível abrir a configuração do OpenCode. Verifique se o PowerShell está disponível.";
const ERRO_ABRIR_CENTRAL_ANTIGA: &str = "Não foi possível abrir a central antiga.";

/// Remove o prefixo `\\?\` que o Windows põe em caminhos canônicos: o `wsl.exe --cd` e o
/// `cmd.exe` não o entendem.
pub fn sem_prefixo_verbatim(caminho: &Path) -> PathBuf {
    let texto = caminho.to_string_lossy();
    match texto.strip_prefix(r"\\?\") {
        Some(resto) if !resto.starts_with("UNC\\") => PathBuf::from(resto),
        _ => caminho.to_path_buf(),
    }
}

/// Procura o launcher a partir da pasta de recursos do aplicativo (`launcher\` dentro dela).
pub fn resolver_launcher(pasta_recursos: &Path) -> Result<PathBuf, String> {
    localizar_launcher(&sem_prefixo_verbatim(pasta_recursos))
        .map(|pasta| sem_prefixo_verbatim(&pasta))
        .map_err(|erro| erro.to_string())
}

/// Porta para abrir um programa em nova janela. Em produção, `std::process::Command`.
pub trait Lancador: Send + Sync {
    fn lancar(&self, programa: &Path, argumentos: &[String], pasta: &Path) -> io::Result<()>;
}

/// Lança o processo em um console novo, como o `UseShellExecute` do WPF.
pub struct LancadorSistema;

impl Lancador for LancadorSistema {
    fn lancar(&self, programa: &Path, argumentos: &[String], pasta: &Path) -> io::Result<()> {
        let mut comando = std::process::Command::new(programa);
        comando.args(argumentos).current_dir(pasta);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            comando.creation_flags(CREATE_NEW_CONSOLE);
        }
        comando.spawn().map(|_| ())
    }
}

/// Pastas onde procurar o `pwsh.exe`: `Program Files\PowerShell\7` primeiro, depois o PATH.
pub fn candidatos_powershell7(program_files: Option<&str>, path: Option<&str>) -> Vec<PathBuf> {
    let mut pastas = Vec::new();
    if let Some(base) = program_files.filter(|texto| !texto.trim().is_empty()) {
        pastas.push(PathBuf::from(base).join("PowerShell").join("7"));
    }
    if let Some(path) = path {
        pastas.extend(
            std::env::split_paths(path)
                .filter(|pasta| !pasta.as_os_str().is_empty()),
        );
    }
    pastas
}

/// Só aceita PowerShell 7 completo. Cópias embutidas em outros programas vêm sem a pasta
/// `Modules` e não executam o script. O atalho da Loja (`WindowsApps`) é aceito como está.
pub fn encontrar_powershell7(pastas: &[PathBuf]) -> Option<PathBuf> {
    pastas.iter().find_map(|pasta| {
        let candidato = pasta.join("pwsh.exe");
        let texto = pasta.to_string_lossy().trim_end_matches('\\').to_lowercase();
        let atalho_da_loja = texto.ends_with(r"microsoft\windowsapps");
        let completo = pasta.join("Modules").join("Microsoft.PowerShell.Utility").is_dir();
        (candidato.is_file() && (atalho_da_loja || completo)).then_some(candidato)
    })
}

/// `pwsh -NoProfile -NoExit -ExecutionPolicy Bypass -File <launcher>\configurar-opencode.ps1`.
pub fn abrir_configurar_opencode(
    launcher: &Path,
    lancador: &dyn Lancador,
    pastas_powershell: &[PathBuf],
) -> Result<(), String> {
    let script = launcher.join(ARQUIVO_CONFIGURAR_OPENCODE);
    if !script.is_file() {
        return Err(ERRO_SCRIPT_AUSENTE.to_owned());
    }
    let Some(pwsh) = encontrar_powershell7(pastas_powershell) else {
        return Err(ERRO_SEM_POWERSHELL7.to_owned());
    };
    let argumentos = [
        "-NoProfile".to_owned(),
        "-NoExit".to_owned(),
        "-ExecutionPolicy".to_owned(),
        "Bypass".to_owned(),
        "-File".to_owned(),
        script.to_string_lossy().into_owned(),
    ];
    lancador
        .lancar(&pwsh, &argumentos, launcher)
        .map_err(|_| ERRO_ABRIR_OPENCODE.to_owned())
}

/// Executa o `Colab-T3.bat` do launcher: a central antiga é o caminho de recuperação.
pub fn abrir_central_antiga(launcher: &Path, lancador: &dyn Lancador) -> Result<(), String> {
    let bat = launcher.join(ARQUIVO_BAT);
    if !bat.is_file() {
        return Err(format!("O arquivo '{ARQUIVO_BAT}' não foi encontrado na pasta do launcher."));
    }
    lancador
        .lancar(&bat, &[], launcher)
        .map_err(|_| ERRO_ABRIR_CENTRAL_ANTIGA.to_owned())
}

#[cfg(test)]
mod testes {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct LancadorFalso {
        chamadas: Mutex<Vec<(PathBuf, Vec<String>, PathBuf)>>,
        falhar: bool,
    }

    impl Lancador for LancadorFalso {
        fn lancar(&self, programa: &Path, argumentos: &[String], pasta: &Path) -> io::Result<()> {
            if self.falhar {
                return Err(io::Error::other("sem permissão"));
            }
            self.chamadas
                .lock()
                .unwrap()
                .push((programa.to_path_buf(), argumentos.to_vec(), pasta.to_path_buf()));
            Ok(())
        }
    }

    fn launcher_falso() -> tempfile::TempDir {
        let pasta = tempfile::tempdir().unwrap();
        for nome in [ARQUIVO_BAT, "colab-t3.sh", ARQUIVO_CONFIGURAR_OPENCODE] {
            std::fs::write(pasta.path().join(nome), "x").unwrap();
        }
        pasta
    }

    fn pwsh_completo() -> (tempfile::TempDir, Vec<PathBuf>) {
        let base = tempfile::tempdir().unwrap();
        let pasta = base.path().join("PowerShell").join("7");
        std::fs::create_dir_all(pasta.join("Modules").join("Microsoft.PowerShell.Utility")).unwrap();
        std::fs::write(pasta.join("pwsh.exe"), "x").unwrap();
        (base, vec![pasta])
    }

    #[test]
    fn prefixo_verbatim_sai_mas_unc_fica() {
        assert_eq!(sem_prefixo_verbatim(Path::new(r"\\?\C:\app\launcher")), PathBuf::from(r"C:\app\launcher"));
        assert_eq!(sem_prefixo_verbatim(Path::new(r"C:\app")), PathBuf::from(r"C:\app"));
        assert_eq!(
            sem_prefixo_verbatim(Path::new(r"\\?\UNC\servidor\pasta")),
            PathBuf::from(r"\\?\UNC\servidor\pasta")
        );
    }

    #[test]
    fn launcher_e_achado_na_subpasta_dos_recursos() {
        let recursos = tempfile::tempdir().unwrap();
        let sub = recursos.path().join("launcher");
        std::fs::create_dir_all(&sub).unwrap();
        for nome in [ARQUIVO_BAT, "colab-t3.sh"] {
            std::fs::write(sub.join(nome), "x").unwrap();
        }

        assert_eq!(resolver_launcher(recursos.path()).unwrap(), sub);
    }

    #[test]
    fn launcher_ausente_devolve_a_mensagem_do_core() {
        let vazio = tempfile::tempdir().unwrap();
        let isolado = vazio.path().join("a").join("b");
        std::fs::create_dir_all(&isolado).unwrap();

        let erro = resolver_launcher(&isolado).unwrap_err();

        assert!(erro.contains("Colab-T3.bat") && erro.contains("colab-t3.sh"), "{erro}");
    }

    #[test]
    fn configurar_opencode_usa_pwsh7_com_argumentos_separados() {
        let launcher = launcher_falso();
        let (_base, pastas) = pwsh_completo();
        let lancador = LancadorFalso::default();

        abrir_configurar_opencode(launcher.path(), &lancador, &pastas).unwrap();

        let chamadas = lancador.chamadas.lock().unwrap();
        assert_eq!(chamadas.len(), 1);
        let (programa, argumentos, pasta) = &chamadas[0];
        assert_eq!(programa.file_name().unwrap(), "pwsh.exe");
        assert_eq!(&argumentos[..5], ["-NoProfile", "-NoExit", "-ExecutionPolicy", "Bypass", "-File"]);
        assert_eq!(argumentos.len(), 6);
        assert!(argumentos[5].ends_with(ARQUIVO_CONFIGURAR_OPENCODE));
        assert_eq!(pasta, launcher.path());
    }

    #[test]
    fn configurar_opencode_sem_script_ou_sem_pwsh7_explica_o_que_falta() {
        let (_base, pastas) = pwsh_completo();
        let sem_script = tempfile::tempdir().unwrap();
        let lancador = LancadorFalso::default();

        assert_eq!(
            abrir_configurar_opencode(sem_script.path(), &lancador, &pastas).unwrap_err(),
            "O script 'configurar-opencode.ps1' não foi encontrado na pasta do launcher."
        );
        let launcher = launcher_falso();
        assert_eq!(
            abrir_configurar_opencode(launcher.path(), &lancador, &[]).unwrap_err(),
            "Este passo precisa do PowerShell 7. Instale pelo Terminal com: winget install Microsoft.PowerShell"
        );
        assert!(lancador.chamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn pwsh_embutido_sem_modulos_e_recusado_e_o_da_loja_e_aceito() {
        let base = tempfile::tempdir().unwrap();
        let embutido = base.path().join("outro");
        std::fs::create_dir_all(&embutido).unwrap();
        std::fs::write(embutido.join("pwsh.exe"), "x").unwrap();
        let loja = base.path().join("Microsoft").join("WindowsApps");
        std::fs::create_dir_all(&loja).unwrap();
        std::fs::write(loja.join("pwsh.exe"), "x").unwrap();

        assert_eq!(encontrar_powershell7(std::slice::from_ref(&embutido)), None);
        assert_eq!(encontrar_powershell7(&[embutido, loja.clone()]), Some(loja.join("pwsh.exe")));
    }

    #[test]
    fn candidatos_comecam_pelo_program_files_e_seguem_o_path() {
        let separador = if cfg!(windows) { ';' } else { ':' };
        let path = format!(r"C:\a{separador}C:\b");

        let candidatos = candidatos_powershell7(Some(r"C:\Program Files"), Some(&path));

        assert_eq!(candidatos[0], PathBuf::from(r"C:\Program Files").join("PowerShell").join("7"));
        assert_eq!(candidatos.len(), 3);
        assert_eq!(candidatos_powershell7(None, None), Vec::<PathBuf>::new());
    }

    #[test]
    fn falha_ao_lancar_vira_a_mensagem_do_wpf() {
        let launcher = launcher_falso();
        let (_base, pastas) = pwsh_completo();
        let lancador = LancadorFalso {
            falhar: true,
            ..LancadorFalso::default()
        };

        assert_eq!(
            abrir_configurar_opencode(launcher.path(), &lancador, &pastas).unwrap_err(),
            "Não foi possível abrir a configuração do OpenCode. Verifique se o PowerShell está disponível."
        );
        assert_eq!(
            abrir_central_antiga(launcher.path(), &lancador).unwrap_err(),
            "Não foi possível abrir a central antiga."
        );
    }

    #[test]
    fn central_antiga_executa_o_bat_do_launcher_sem_argumentos() {
        let launcher = launcher_falso();
        let lancador = LancadorFalso::default();

        abrir_central_antiga(launcher.path(), &lancador).unwrap();

        let chamadas = lancador.chamadas.lock().unwrap();
        assert_eq!(chamadas[0].0, launcher.path().join("Colab-T3.bat"));
        assert!(chamadas[0].1.is_empty());
        assert_eq!(chamadas[0].2, launcher.path());
    }

    #[test]
    fn central_antiga_sem_bat_explica() {
        let vazio = tempfile::tempdir().unwrap();

        assert_eq!(
            abrir_central_antiga(vazio.path(), &LancadorFalso::default()).unwrap_err(),
            "O arquivo 'Colab-T3.bat' não foi encontrado na pasta do launcher."
        );
    }
}
