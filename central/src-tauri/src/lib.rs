//! Casca Tauri da Central Colab. A lógica fica em `central-core`; aqui só há
//! comandos específicos, validação de argumentos e a ponte com o sistema real.

mod sistema_windows;

use central_core::{consultar_diagnostico, validar_distro, ConsultaDiagnostico};
use sistema_windows::SistemaWindows;

/// Executa o diagnóstico de dependências locais. `distro` é opcional e validado no Rust.
#[tauri::command]
async fn diagnostico_consultar(distro: Option<String>) -> Result<ConsultaDiagnostico, String> {
    let distro = validar_distro(distro.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || consultar_diagnostico(&SistemaWindows, &distro))
        .await
        .map_err(|_| "A verificação foi interrompida inesperadamente.".to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![diagnostico_consultar])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar a Central Colab");
}
