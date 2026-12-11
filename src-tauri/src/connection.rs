use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub format: String,
    pub version: u8,
    pub url: String,
    pub instance_id: String,
    pub certificate_pem: String,
    pub fingerprint: String,
}
#[derive(Serialize)]
pub struct ConnectionInfo {
    pub url: String,
    pub configured: bool,
    pub instance_id: String,
}
#[derive(Serialize)]
pub struct Probe {
    pub url: String,
    pub demo: bool,
    pub instance_id: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
}

pub fn normalize_origin(value: &str) -> Result<String, String> {
    let url =
        reqwest::Url::parse(value.trim()).map_err(|_| "Indique una dirección HTTPS válida.")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || (local && url.scheme() == "http"))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("La dirección debe ser solo https://equipo:puerto, sin usuario, contraseña ni rutas. HTTP se permite únicamente en este equipo.".into());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}
impl Profile {
    pub fn local(url: String) -> Result<Self, String> {
        Ok(Self {
            format: "siges-connection".into(),
            version: 1,
            url: normalize_origin(&url)?,
            instance_id: String::new(),
            certificate_pem: String::new(),
            fingerprint: String::new(),
        })
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.format != "siges-connection" || self.version != 1 || self.instance_id.len() != 36 {
            return Err("El archivo no es una configuración compatible de SIGES.".into());
        }
        if !normalize_origin(&self.url)?.starts_with("https://") {
            return Err("Los perfiles compartidos requieren HTTPS.".into());
        }
        if self.certificate_pem.len() > 16384 || self.certificate_pem.contains("PRIVATE KEY") {
            return Err(
                "El perfil solo debe contener el certificado público, nunca claves privadas."
                    .into(),
            );
        }
        let certificates =
            rustls_pemfile::certs(&mut std::io::Cursor::new(self.certificate_pem.as_bytes()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Certificado público no válido.")?;
        if certificates.len() != 1
            || format!("{:x}", Sha256::digest(certificates[0].as_ref()))
                != self.fingerprint.to_ascii_lowercase()
        {
            return Err("El certificado no coincide con la huella del perfil. Exporte nuevamente la configuración desde SIGES.".into());
        }
        Ok(())
    }
    pub fn client(&self) -> Result<reqwest::Client, String> {
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy();
        if !self.certificate_pem.is_empty() {
            self.validate()?;
            let certificate = reqwest::Certificate::from_pem(self.certificate_pem.as_bytes())
                .map_err(|_| "El certificado público no es válido.")?;
            // Trust only the explicitly imported server certificate, while preserving hostname and expiry checks.
            builder = builder
                .tls_built_in_root_certs(false)
                .add_root_certificate(certificate);
        }
        builder
            .build()
            .map_err(|_| "No se pudo preparar la conexión HTTPS.".into())
    }
}

pub struct Session {
    pub client: reqwest::Client,
    pub profile: Profile,
    pub token: Option<String>,
}
pub struct Gateway {
    pub state: Mutex<Session>,
    pub settings_file: PathBuf,
    pub configured: Mutex<bool>,
}

fn persist(path: &Path, profile: &Profile) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| "No se pudo preparar la configuración de este equipo.")?;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "No se pudo guardar la configuración.")?
        .as_nanos();
    let temporary = path.with_extension(format!("{stamp}.tmp"));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(profile)?)?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result.map_err(|_| {
        "No se pudo guardar la conexión. Se conserva la configuración anterior.".into()
    })
}
impl Gateway {
    pub fn open(settings_file: PathBuf, default_url: String) -> Result<Self, String> {
        let configured = settings_file.exists();
        let profile = if configured {
            let p:Profile=serde_json::from_slice(&std::fs::read(&settings_file).map_err(|_|"No se pudo leer la conexión guardada.")?).map_err(|_|"La conexión guardada no es válida. Conserve el archivo y vuelva a configurar el equipo.")?;
            p.validate()?;
            p
        } else {
            Profile::local(default_url)?
        };
        let client = profile.client()?;
        Ok(Self {
            state: Mutex::new(Session {
                client,
                profile,
                token: None,
            }),
            settings_file,
            configured: Mutex::new(configured),
        })
    }
    pub async fn info(&self) -> ConnectionInfo {
        let state = self.state.lock().await;
        ConnectionInfo {
            url: state.profile.url.clone(),
            configured: *self.configured.lock().await,
            instance_id: state.profile.instance_id.clone(),
        }
    }
    pub async fn probe(profile: &Profile) -> Result<Probe, String> {
        profile.validate()?;
        let reply=profile.client()?.get(format!("{}/api/health",normalize_origin(&profile.url)?)).send().await.map_err(|_|"No se pudo conectar por HTTPS. Compruebe nombre o IP, puerto, certificado, firewall y que el equipo central esté encendido.")?;
        if !reply.status().is_success() {
            return Err("El equipo no respondió como servidor SIGES.".into());
        }
        let body: Value = reply
            .json()
            .await
            .map_err(|_| "El servidor devolvió una respuesta incompatible.")?;
        if body["service"] != "siges"
            || body["api_version"] != 1
            || body["instance_id"] != profile.instance_id
        {
            return Err("La identidad del servidor no coincide con el perfil. Solicite un archivo actualizado al administrador.".into());
        }
        let demo = body["demo"]
            .as_bool()
            .ok_or("Respuesta de servidor incompatible.")?;
        Ok(Probe {
            url: normalize_origin(&profile.url)?,
            demo,
            instance_id: profile.instance_id.clone(),
        })
    }
    pub async fn configure(
        &self,
        mut profile: Profile,
        username: String,
        password: String,
    ) -> Result<ConnectionInfo, String> {
        profile.url = normalize_origin(&profile.url)?;
        profile.validate()?;
        if username.trim().is_empty()
            || username.len() > 80
            || password.is_empty()
            || password.len() > 128
        {
            return Err(
                "Ingrese las credenciales del administrador del servidor de destino.".into(),
            );
        }
        Self::probe(&profile).await?;
        let mut current = self.state.lock().await;
        let client = profile.client()?;
        let response = client
            .post(format!("{}/api/login", profile.url))
            .json(&json!({"username":username,"password":password}))
            .send()
            .await
            .map_err(|_| "No se pudo verificar al administrador.")?;
        if response.status().as_u16() == 429 {
            return Err("Demasiados intentos. Espere cinco minutos.".into());
        }
        if !response.status().is_success() {
            return Err("Usuario o contraseña del administrador no válidos.".into());
        }
        let body: Value = response.json().await.map_err(|_| "Sesión incompatible.")?;
        let candidate = body["token"]
            .as_str()
            .filter(|t| t.len() == 64)
            .ok_or("Sesión incompatible.")?;
        let administrator = body["user"]["role"] == "admin" && body["user"]["active"] == true;
        let revoked = client
            .post(format!("{}/api/logout", profile.url))
            .bearer_auth(candidate)
            .send()
            .await;
        if !administrator {
            return Err("Solo un administrador puede guardar la conexión del equipo.".into());
        }
        if !revoked.is_ok_and(|response| response.status().is_success()) {
            return Err(
                "No se pudo finalizar la comprobación de credenciales. Inténtelo otra vez.".into(),
            );
        }
        persist(&self.settings_file, &profile)?;
        if let Some(token) = current.token.take() {
            let _ = current
                .client
                .post(format!("{}/api/logout", current.profile.url))
                .bearer_auth(token)
                .send()
                .await;
        }
        *current = Session {
            client,
            profile,
            token: None,
        };
        *self.configured.lock().await = true;
        Ok(ConnectionInfo {
            url: current.profile.url.clone(),
            configured: true,
            instance_id: current.profile.instance_id.clone(),
        })
    }
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<Reply, String> {
        if !crate::allowed(method, path) {
            return Err("Operación no permitida por el cliente.".into());
        }
        // One lock covers the request and token update: a late response cannot cross a server switch.
        let mut state = self.state.lock().await;
        let mut request = state.client.request(
            method.parse().map_err(|_| "Método inválido")?,
            format!("{}{}", state.profile.url, path),
        );
        if let Some(token) = state.token.as_ref() {
            request = request.bearer_auth(token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await;
        if path == "/api/logout" {
            state.token = None;
        }
        let response =
            response.map_err(|_| "No se pudo conectar con el servicio. Compruebe la conexión.")?;
        let status = response.status().as_u16();
        let mut body: Value = response
            .json()
            .await
            .map_err(|_| "El servicio devolvió una respuesta incompatible.")?;
        if path == "/api/login" && status == 200 {
            state.token = Some(
                body["token"]
                    .as_str()
                    .filter(|token| token.len() == 64)
                    .ok_or("Sesión incompatible")?
                    .to_owned(),
            );
            if let Some(object) = body.as_object_mut() {
                object.remove("token");
            }
        }
        if status == 401 {
            state.token = None;
        }
        Ok(Reply { status, body })
    }
}
