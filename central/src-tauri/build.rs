fn main() {
    // Só os comandos listados no manifesto recebem permissão; a capability libera apenas o nosso.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["diagnostico_consultar"]),
        ),
    )
    .expect("falha ao gerar as permissões do Tauri");
}
