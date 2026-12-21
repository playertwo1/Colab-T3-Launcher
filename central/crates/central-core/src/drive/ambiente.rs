//! Acesso ao ambiente do Windows usado pelo localizador do Drive (porte de
//! `ProvedorAmbienteDriveSistema` em `LocalizadorDrive.cs`).
//!
//! Unidades, pasta de perfil e existência de pasta ficam atrás de um trait, para que os
//! testes usem falsos. Nenhum teste toca o Drive real.

use std::io;
use std::path::Path;

/// Ambiente consultado pelo localizador. `diretorio_existe` pode bloquear (unidade de rede
/// lenta); o localizador chama em thread de bloqueio com limite de tempo.
pub trait IProvedorAmbienteDrive: Send + Sync {
    /// Raízes de unidade no formato `D:\`. Podem não estar prontas (mídia removível vazia).
    fn listar_raizes_unidades(&self) -> Vec<String>;
    /// Pasta do perfil do usuário (`%USERPROFILE%`), se existir e não estiver em branco.
    fn obter_pasta_perfil_usuario(&self) -> Option<String>;
    /// `true` se o caminho for um diretório. Erro de E/S vira detalhe da candidata.
    fn diretorio_existe(&self, caminho: &Path) -> io::Result<bool>;
}

/// Implementação real, usada pela aplicação no Windows.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProvedorAmbienteDriveSistema;

impl IProvedorAmbienteDrive for ProvedorAmbienteDriveSistema {
    fn listar_raizes_unidades(&self) -> Vec<String> {
        unidades_logicas()
            .into_iter()
            .map(|letra| format!("{letra}:\\"))
            .collect()
    }

    fn obter_pasta_perfil_usuario(&self) -> Option<String> {
        std::env::var("USERPROFILE")
            .ok()
            .filter(|perfil| !perfil.trim().is_empty())
    }

    fn diretorio_existe(&self, caminho: &Path) -> io::Result<bool> {
        // `Directory.Exists` do C# também não lança exceção: falso quando não consegue ver.
        Ok(caminho.is_dir())
    }
}

/// Letras de unidade presentes segundo a máscara do sistema, sem tocar nas unidades.
#[cfg(windows)]
fn unidades_logicas() -> Vec<char> {
    // SAFETY: `GetLogicalDrives` não recebe ponteiros nem tem pré-condições; só devolve
    // a máscara de letras (bit 0 = A:). Não acessa nenhuma unidade.
    let mascara = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|bit| mascara & (1 << bit) != 0)
        .map(|bit| char::from(b'A' + bit as u8))
        .collect()
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
}

/// Fora do Windows não há unidades a listar (a aplicação é só para Windows).
#[cfg(not(windows))]
fn unidades_logicas() -> Vec<char> {
    Vec::new()
}
