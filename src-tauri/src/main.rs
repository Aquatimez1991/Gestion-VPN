#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod connection;
#[cfg(test)]
mod connection_tests;
use connection::{ConnectionInfo, Gateway, Probe, Profile, Reply};
use serde_json::Value;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

fn allowed(method: &str, path: &str) -> bool {
    let route = path.split('?').next().unwrap_or("");
    if path.contains("..")
        || path.contains('#')
        || path.contains('\\')
        || (method != "GET" && path.contains('?'))
        || !path.starts_with("/api/")
    {
        return false;
    }
    match method {
        "GET" => {
            [
                "/api/health",
                "/api/me",
                "/api/requests",
                "/api/summary",
                "/api/export",
                "/api/users",
                "/api/audit",
                "/api/checklists",
                "/api/admin/server",
            ]
            .contains(&route)
                || route
                    .strip_prefix("/api/requests/")
                    .is_some_and(|id| uuid_like(id))
        }
        "POST" => {
            ["/api/login", "/api/logout", "/api/requests", "/api/users"].contains(&route)
                || route
                    .strip_prefix("/api/requests/")
                    .and_then(|r| r.strip_suffix("/events"))
                    .is_some_and(uuid_like)
        }
        "PUT" => {
            route.strip_prefix("/api/users/").is_some_and(uuid_like)
                || [
                    "/api/checklists/alta",
                    "/api/checklists/renovacion",
                    "/api/checklists/baja",
                    "/api/admin/server",
                ]
                .contains(&route)
        }
        _ => false,
    }
}
fn uuid_like(id: &str) -> bool {
    id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[tauri::command]
async fn api_request(
    state: tauri::State<'_, Gateway>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Reply, String> {
    state.request(&method, &path, body).await
}

#[tauri::command]
async fn connection_info(state: tauri::State<'_, Gateway>) -> Result<ConnectionInfo, String> {
    Ok(state.info().await)
}
#[tauri::command]
async fn check_connection(profile: Profile) -> Result<Probe, String> {
    Gateway::probe(&profile).await
}
#[tauri::command]
async fn configure_connection(
    state: tauri::State<'_, Gateway>,
    profile: Profile,
    username: String,
    password: String,
) -> Result<ConnectionInfo, String> {
    state.configure(profile, username, password).await
}
#[tauri::command]
async fn read_connection_profile(app: tauri::AppHandle) -> Result<Option<Profile>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("Configuración SIGES", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|_| "Archivo no válido.")?;
        if std::fs::metadata(&path)
            .map_err(|_| "No se pudo leer el archivo.")?
            .len()
            > 32768
        {
            return Err("El archivo supera el tamaño permitido.".into());
        }
        let profile: Profile = serde_json::from_slice(
            &std::fs::read(path).map_err(|_| "No se pudo leer el archivo.")?,
        )
        .map_err(|_| "Archivo de conexión no válido.")?;
        profile.validate()?;
        Ok(Some(profile))
    })
    .await
    .map_err(|_| "No se pudo abrir el selector de archivo.")?
}
#[tauri::command]
async fn save_connection_profile(app: tauri::AppHandle, profile: Profile) -> Result<bool, String> {
    profile.validate()?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("Configuración SIGES", &["json"])
            .set_file_name("SIGES-conexion.json")
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = file.into_path().map_err(|_| "Destino no válido.")?;
        if path.extension().and_then(|v| v.to_str()) != Some("json") {
            return Err("Seleccione un archivo .json.".into());
        }
        std::fs::write(
            path,
            serde_json::to_vec_pretty(&profile).map_err(|_| "Perfil no válido.")?,
        )
        .map_err(|_| "No se pudo guardar el archivo.")?;
        Ok(true)
    })
    .await
    .map_err(|_| "No se pudo abrir el diálogo de guardado.")?
}

#[tauri::command]
async fn save_export(app: tauri::AppHandle, filename: String, csv: String) -> Result<bool, String> {
    if !filename.ends_with(".csv")
        || filename.len() > 100
        || filename.contains(['/', '\\', ':'])
        || csv.len() > 20_000_000
    {
        return Err("Exportación inválida o demasiado grande.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let destination = app
            .dialog()
            .file()
            .add_filter("Archivo CSV", &["csv"])
            .set_file_name(filename)
            .blocking_save_file();
        let Some(destination) = destination else {
            return Ok(false);
        };
        let path = destination.into_path().map_err(|_| "Destino no válido.")?;
        if path.extension().and_then(|e| e.to_str()) != Some("csv") {
            return Err("Seleccione un archivo con extensión .csv.".into());
        }
        std::fs::write(path, csv.as_bytes()).map_err(|_| "No se pudo guardar la exportación.")?;
        Ok(true)
    })
    .await
    .map_err(|_| "No se pudo abrir el diálogo de guardado.")?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let file = std::env::var_os("SIGES_CONFIG_PATH")
                .map(std::path::PathBuf::from)
                .unwrap_or(app.path().app_data_dir()?.join("connection.json"));
            let base =
                std::env::var("VPN_API_URL").unwrap_or_else(|_| "http://127.0.0.1:8787".into());
            let gateway = Gateway::open(file, base).map_err(std::io::Error::other)?;
            app.manage(gateway);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            api_request,
            save_export,
            connection_info,
            check_connection,
            configure_connection,
            read_connection_profile,
            save_connection_profile
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar SIGES");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn gateway_limits_methods_and_paths() {
        let id = "12345678-1234-1234-1234-123456789abc";
        assert!(allowed("GET", &format!("/api/requests/{id}")));
        assert!(allowed("POST", &format!("/api/requests/{id}/events")));
        assert!(allowed("GET", "/api/requests?q=Persona&page=1"));
        for (method, path) in [
            ("DELETE", "/api/requests"),
            ("POST", "/api/export"),
            ("POST", "/api/login?alternate=true"),
            ("POST", "/api/logout?alternate=true"),
            ("GET", "https://example.invalid/api/health"),
            ("GET", "//example.invalid/api/health"),
            ("GET", "/api/requests/../users"),
            ("GET", "/api/requests/%2e%2e/users"),
            ("GET", "/api/health#fragment"),
            ("PUT", "/api/checklists/unknown"),
        ] {
            assert!(!allowed(method, path), "{method} {path}");
        }
    }

    #[tokio::test]
    async fn desktop_session_keeps_token_in_rust_and_revokes_on_logout() {
        let mut conn = vpn_server::db::open(":memory:").unwrap();
        vpn_server::seed_demo(&mut conn).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = vpn_server::app(vpn_server::AppState::new(conn, true));
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        let temp = tempfile::tempdir().unwrap();
        let gateway = Gateway::open(
            temp.path().join("connection.json"),
            format!("http://{address}"),
        )
        .unwrap();
        let health = gateway.request("GET", "/api/health", None).await.unwrap();
        assert_eq!(health.body["demo"], true);
        assert!(
            gateway
                .request(
                    "POST",
                    "/api/login?alternate=true",
                    Some(json!({
                        "username":"analista", "password":"Demo-Vpn-2026!"
                    }))
                )
                .await
                .is_err(),
            "Las rutas alternativas no deben saltarse el tratamiento del token"
        );
        let login = gateway
            .request(
                "POST",
                "/api/login",
                Some(json!({
                    "username":"analista", "password":"Demo-Vpn-2026!"
                })),
            )
            .await
            .unwrap();
        assert_eq!(login.status, 200);
        assert!(
            login.body.get("token").is_none(),
            "El token no debe llegar a Angular"
        );
        assert!(gateway.state.lock().await.token.is_some());
        let token = gateway.state.lock().await.token.clone().unwrap();
        let me = gateway.request("GET", "/api/me", None).await.unwrap();
        assert_eq!(me.body["role"], "analyst");
        let forbidden = gateway.request("GET", "/api/export", None).await.unwrap();
        assert_eq!(forbidden.status, 403);
        assert!(
            gateway.state.lock().await.token.is_some(),
            "Una denegación de permisos no cierra la sesión"
        );
        let logout = gateway.request("POST", "/api/logout", None).await.unwrap();
        assert_eq!(logout.status, 200);
        assert!(gateway.state.lock().await.token.is_none());
        let revoked = reqwest::Client::new()
            .get(format!("http://{address}/api/me"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        assert_eq!(revoked.status().as_u16(), 401);
        let expired = gateway.request("GET", "/api/requests", None).await.unwrap();
        assert_eq!(expired.status, 401);
        server.abort();
    }
}
