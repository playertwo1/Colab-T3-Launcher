//! Casca Tauri da Central Colab. A lógica fica em `central-core`; aqui só há
//! comandos específicos, estado gerenciado e validação de argumentos.

mod ajustes;
mod comandos_vm;
mod comum;
mod consumo;
mod drive;
mod estado;
mod exportacao_diagnostico;
mod janela;
mod launcher;
mod paginas_vm;
mod sessao;
mod t3code;
mod vm_controle;
mod watchdog;

use central_core::powershell::{candidatos_powershell7, encontrar_powershell7, existe_algum_pwsh};
use central_core::processos::ExecutorProcesso;
use central_core::{consultar_diagnostico, validar_distro, ConsultaDiagnostico};
use tauri::{Manager, State, WindowEvent};

use crate::estado::{bloquear, EstadoApp};

/// Executa o diagnóstico de dependências locais com processos reais.
/// `distro` é opcional e validado no Rust. A verificação fica guardada para a exportação.
#[tauri::command]
async fn diagnostico_consultar(
    estado: State<'_, EstadoApp>,
    distro: Option<String>,
) -> Result<ConsultaDiagnostico, String> {
    let distro = validar_distro(distro.as_deref())?;
    // Mesma busca do "Configurar OpenCode": o diagnóstico executa o pwsh que o atalho abriria.
    let pastas = candidatos_powershell7(
        std::env::var("ProgramFiles").ok().as_deref(),
        std::env::var("PATH").ok().as_deref(),
    );
    let powershell7 = encontrar_powershell7(&pastas);
    let pwsh_incompleto = powershell7.is_none() && existe_algum_pwsh(&pastas);
    let consulta = consultar_diagnostico(&ExecutorProcesso, &distro, powershell7, pwsh_incompleto).await;
    *bloquear(&estado.ultimo_diagnostico) = Some(consulta.clone());
    Ok(consulta)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Mesma pasta que o WPF usa (`Environment.SpecialFolder.LocalApplicationData`).
            let pasta_local = app.path().local_data_dir()?;
            // Os scripts do launcher vão como recurso (`launcher/`); `Colab-T3.bat` segue sendo a recuperação.
            let launcher = match app.path().resource_dir() {
                Ok(recursos) => launcher::resolver_launcher(&recursos),
                Err(erro) => Err(erro.to_string()),
            };
            let estado = EstadoApp::carregar(pasta_local)?.com_launcher(launcher);
            estado.definir_app(app.handle().clone());
            app.manage(estado);
            app.manage(t3code::EstadoTesteT3::default());
            Ok(())
        })
        .on_window_event(|janela, evento| {
            // Com VM ou troca em curso, ou sessão ativa, a janela só fecha depois da decisão da pessoa
            // (`janela_decidir_fechamento`). Fechar nunca para a VM por conta própria.
            if let WindowEvent::CloseRequested { api, .. } = evento {
                let app = janela.app_handle();
                let estado = app.state::<EstadoApp>();
                if comandos_vm::pedir_confirmacao_de_fechamento(&estado, app) {
                    api.prevent_close();
                } else {
                    // Fechar a janela cancela consultas e o monitoramento de consumo.
                    estado.encerrar_consumo();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            diagnostico_consultar,
            exportacao_diagnostico::diagnostico_exportar,
            ajustes::ajustes_carregar,
            ajustes::ajustes_salvar,
            consumo::consumo_consultar,
            consumo::consumo_iniciar_monitoramento,
            consumo::consumo_parar_monitoramento,
            consumo::consumo_situacao,
            consumo::consumo_historico,
            drive::drive_procurar,
            drive::drive_escolher_pasta,
            drive::drive_usar_candidata,
            drive::drive_emitir_sonda,
            drive::drive_verificar_sonda,
            drive::drive_abrir_pasta,
            drive::drive_abrir_link,
            paginas_vm::opencode_consultar,
            paginas_vm::midia_consultar,
            comandos_vm::vm_perfis,
            comandos_vm::vm_status,
            comandos_vm::vm_iniciar,
            comandos_vm::vm_cancelar_espera,
            comandos_vm::vm_parar,
            comandos_vm::vm_situacao,
            comandos_vm::vm_reabrir_tunel,
            comandos_vm::vm_sondar_porta,
            comandos_vm::vm_testar_modelo,
            comandos_vm::vm_watchdog_situacao,
            comandos_vm::vm_watchdog_iniciar,
            comandos_vm::vm_watchdog_parar,
            comandos_vm::vm_configurar_opencode,
            comandos_vm::vm_abrir_central_antiga,
            comandos_vm::sessao_estado,
            comandos_vm::sessoes_conferir,
            comandos_vm::sessao_abrir_notebook,
            comandos_vm::troca_iniciar,
            comandos_vm::troca_retomar,
            comandos_vm::troca_cancelar,
            comandos_vm::janela_decidir_fechamento,
            t3code::t3code_info,
            t3code::t3code_testar,
            t3code::t3code_cancelar_teste,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar a Central Colab");
}
