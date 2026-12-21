fn main() {
    // Só os comandos listados no manifesto recebem permissão; a capability libera apenas o nosso.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "diagnostico_consultar",
                "ajustes_carregar",
                "ajustes_salvar",
                "consumo_consultar",
                "consumo_iniciar_monitoramento",
                "consumo_parar_monitoramento",
                "consumo_situacao",
                "consumo_historico",
                "drive_procurar",
                "drive_escolher_pasta",
                "drive_emitir_sonda",
                "drive_verificar_sonda",
                "drive_abrir_pasta",
                "drive_abrir_link",
                "opencode_consultar",
                "midia_consultar",
            ]),
        ),
    )
    .expect("falha ao gerar as permissões do Tauri");
}
