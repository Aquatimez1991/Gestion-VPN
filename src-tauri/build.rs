fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "api_request",
            "save_export",
            "connection_info",
            "check_connection",
            "configure_connection",
            "read_connection_profile",
            "save_connection_profile",
        ]),
    ))
    .expect("No se pudo preparar Tauri");
}
