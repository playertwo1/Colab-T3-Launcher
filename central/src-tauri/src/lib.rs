//! Casca Tauri da Central Colab. A lógica fica em `central-core`; aqui só há
//! comandos específicos, estado gerenciado e validação de argumentos.

mod ajustes;
mod comum;
mod consumo;
mod drive;
mod estado;
mod paginas_vm;

use central_core::processos::ExecutorProcesso;
use central_core::{consultar_diagnostico, validar_distro, ConsultaDiagnostico};
use tauri::{Manager, WindowEvent};

use crate::estado::EstadoApp;

/// Executa o diagnóstico de dependências locais com processos reais.
/// `distro` é opcional e validado no Rust.
#[tauri::command]
async fn diagnostico_consultar(distro: Option<String>) -> Result<ConsultaDiagnostico, String> {
    let distro = validar_distro(distro.as_deref())?;
    Ok(consultar_diagnostico(&ExecutorProcesso, &distro).await)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Mesma pasta que o WPF usa (`Environment.SpecialFolder.LocalApplicationData`).
            let pasta_local = app.path().local_data_dir()?;
            let estado = EstadoApp::carregar(pasta_local)?;
            app.manage(estado);
            Ok(())
        })
        .on_window_event(|janela, evento| {
            // Fechar a janela cancela consultas e o monitoramento de consumo.
            if let WindowEvent::CloseRequested { .. } = evento {
                janela.app_handle().state::<EstadoApp>().encerrar_consumo();
            }
        })
        .invoke_handler(tauri::generate_handler![
            diagnostico_consultar,
            ajustes::ajustes_carregar,
            ajustes::ajustes_salvar,
            consumo::consumo_consultar,
            consumo::consumo_iniciar_monitoramento,
            consumo::consumo_parar_monitoramento,
            consumo::consumo_situacao,
            consumo::consumo_historico,
            drive::drive_procurar,
            drive::drive_escolher_pasta,
            drive::drive_emitir_sonda,
            drive::drive_verificar_sonda,
            drive::drive_abrir_pasta,
            drive::drive_abrir_link,
            paginas_vm::opencode_consultar,
            paginas_vm::midia_consultar,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar a Central Colab");
}
