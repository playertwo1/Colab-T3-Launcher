//! Busca do PowerShell 7 usada pelo diagnóstico e pelo atalho "Configurar OpenCode".
//!
//! Uma única fonte para os dois lados: quem roda a sonda e quem abre o script precisam
//! escolher o mesmo `pwsh.exe`. Cópias embutidas em outros programas vêm sem a pasta
//! `Modules` e não executam scripts; o atalho da Loja (`WindowsApps`) é aceito como está.

use std::path::PathBuf;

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

/// `true` quando alguma das pastas tem um `pwsh.exe`, completo ou não.
/// Com `encontrar_powershell7` sem resultado, isso separa "há cópia incompleta" de "não há nenhum".
pub fn existe_algum_pwsh(pastas: &[PathBuf]) -> bool {
    pastas.iter().any(|pasta| pasta.join("pwsh.exe").is_file())
}

#[cfg(test)]
mod testes {
    use super::*;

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
    fn existe_algum_pwsh_enxerga_copia_incompleta() {
        let base = tempfile::tempdir().unwrap();
        let embutido = base.path().join("outro");
        std::fs::create_dir_all(&embutido).unwrap();
        std::fs::write(embutido.join("pwsh.exe"), "x").unwrap();
        let vazio = base.path().join("vazio");
        std::fs::create_dir_all(&vazio).unwrap();

        assert!(existe_algum_pwsh(&[vazio.clone(), embutido.clone()]));
        assert!(!existe_algum_pwsh(&[vazio]));
        assert_eq!(encontrar_powershell7(&[embutido]), None);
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
}
