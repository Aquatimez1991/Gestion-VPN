use crate::model::{ApiError, Result};
use axum::Router;
use axum_server::{tls_rustls::RustlsConfig, Handle};
use rcgen::{CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, KeyPair};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{sync::Mutex, task::JoinHandle};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedNetwork {
    version: u64,
    instance_id: String,
    enabled: bool,
    hostname: String,
    port: u16,
    certificate_pem: String,
    private_key_pem: String,
    fingerprint: String,
    expires_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct ConnectionProfile {
    pub format: String,
    pub version: u8,
    pub url: String,
    pub instance_id: String,
    pub certificate_pem: String,
    pub fingerprint: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkInput {
    pub version: u64,
    pub enabled: bool,
    pub hostname: String,
    pub port: u16,
}

#[derive(Serialize)]
pub struct NetworkStatus {
    pub version: u64,
    pub enabled: bool,
    pub active: bool,
    pub hostname: String,
    pub port: u16,
    pub database_path: String,
    pub computer_name: String,
    pub profile: Option<ConnectionProfile>,
    pub certificate_expires_at: String,
    pub error: Option<String>,
}

struct Running {
    handle: Handle<std::net::SocketAddr>,
    tls: RustlsConfig,
    task: JoinHandle<()>,
    port: u16,
}
struct Runtime {
    saved: SavedNetwork,
    running: Option<Running>,
    error: Option<String>,
}
pub struct NetworkManager {
    file: PathBuf,
    database_path: String,
    computer_name: String,
    control_port: u16,
    instance_id: String,
    runtime: Mutex<Runtime>,
}

pub fn valid_hostname(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    if let Ok(ip) = value.parse::<Ipv4Addr>() {
        if ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
            return Err(ApiError::invalid(
                "Indique la IP del equipo, no una dirección de escucha o difusión.",
            ));
        }
        return Ok(value);
    }
    if value.is_empty()
        || value.len() > 253
        || value.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
    {
        return Err(ApiError::invalid(
            "Indique solo el nombre del equipo o su IPv4, sin https, puerto ni rutas.",
        ));
    }
    Ok(value)
}

fn save(file: &Path, value: &SavedNetwork) -> Result<()> {
    use std::io::Write;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|_| {
            ApiError::new(500, "No se pudo preparar la configuración del servidor.")
        })?;
    }
    let temp = file.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
        let mut output = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        output.write_all(&serde_json::to_vec_pretty(value)?)?;
        output.sync_all()?;
        std::fs::rename(&temp, file)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.map_err(|_| {
        ApiError::new(
            500,
            "No se pudo guardar la configuración. Se conserva la anterior.",
        )
    })
}

impl NetworkManager {
    pub fn open(file: PathBuf, database_path: String, control_port: u16) -> Result<Arc<Self>> {
        let computer_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".into());
        let saved = if file.exists() {
            serde_json::from_slice::<SavedNetwork>(&std::fs::read(&file).map_err(|_|ApiError::new(500,"No se pudo leer la configuración del servidor."))?)
                .map_err(|_|ApiError::new(500,"La configuración del servidor no es válida. No se reemplazará automáticamente."))?
        } else {
            let value = SavedNetwork {
                version: 1,
                instance_id: uuid::Uuid::new_v4().to_string(),
                enabled: false,
                hostname: valid_hostname(&computer_name)?,
                port: 8443,
                certificate_pem: String::new(),
                private_key_pem: String::new(),
                fingerprint: String::new(),
                expires_at: String::new(),
            };
            save(&file, &value)?;
            value
        };
        valid_hostname(&saved.hostname)?;
        Ok(Arc::new(Self {
            file,
            database_path,
            computer_name,
            control_port,
            instance_id: saved.instance_id.clone(),
            runtime: Mutex::new(Runtime {
                saved,
                running: None,
                error: None,
            }),
        }))
    }
    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }
    fn profile(saved: &SavedNetwork) -> Option<ConnectionProfile> {
        if !saved.enabled || saved.certificate_pem.is_empty() {
            return None;
        }
        Some(ConnectionProfile {
            format: "siges-connection".into(),
            version: 1,
            url: format!("https://{}:{}", saved.hostname, saved.port),
            instance_id: saved.instance_id.clone(),
            certificate_pem: saved.certificate_pem.clone(),
            fingerprint: saved.fingerprint.clone(),
        })
    }
    fn status_locked(&self, r: &Runtime) -> NetworkStatus {
        let active = r
            .running
            .as_ref()
            .is_some_and(|run| !run.task.is_finished());
        NetworkStatus {
            version: r.saved.version,
            enabled: r.saved.enabled,
            active,
            hostname: r.saved.hostname.clone(),
            port: r.saved.port,
            database_path: self.database_path.clone(),
            computer_name: self.computer_name.clone(),
            profile: Self::profile(&r.saved),
            certificate_expires_at: r.saved.expires_at.clone(),
            error: r.error.clone().or_else(|| {
                if r.saved.enabled && !active {
                    Some(
                        "El acceso de red no está activo. Revise el puerto y vuelva a guardar."
                            .into(),
                    )
                } else {
                    None
                }
            }),
        }
    }
    pub async fn status(&self) -> NetworkStatus {
        self.status_locked(&*self.runtime.lock().await)
    }
    pub async fn start_saved(&self, router: Router) {
        let mut r = self.runtime.lock().await;
        if r.saved.enabled {
            match Self::prepare(&r.saved).await {
                Ok((listener, tls)) => {
                    r.running = Some(Self::launch(listener, tls, r.saved.port, router))
                }
                Err(e) => r.error = Some(e.message),
            }
        }
    }
    async fn tls(saved: &SavedNetwork) -> Result<RustlsConfig> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        RustlsConfig::from_pem(
            saved.certificate_pem.as_bytes().to_vec(),
            saved.private_key_pem.as_bytes().to_vec(),
        )
        .await
        .map_err(|_| {
            ApiError::new(
                500,
                "No se pudo preparar el certificado HTTPS del servidor.",
            )
        })
    }
    async fn prepare(saved: &SavedNetwork) -> Result<(TcpListener, RustlsConfig)> {
        let tls = Self::tls(saved).await?;
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, saved.port)).map_err(|_| {
            ApiError::new(
                409,
                "El puerto está ocupado o no está permitido. Elija otro puerto.",
            )
        })?;
        listener
            .set_nonblocking(true)
            .map_err(|_| ApiError::new(500, "No se pudo preparar el puerto."))?;
        Ok((listener, tls))
    }
    fn launch(listener: TcpListener, tls: RustlsConfig, port: u16, router: Router) -> Running {
        let handle = Handle::new();
        let server_handle = handle.clone();
        let config = tls.clone();
        let task = tokio::spawn(async move {
            let result = async {
                axum_server::from_tcp_rustls(listener, config)?
                    .handle(server_handle)
                    .serve(router.into_make_service())
                    .await
            }
            .await;
            if let Err(error) = result {
                eprintln!("El listener HTTPS se detuvo: {error}");
            }
        });
        Running {
            handle,
            tls,
            task,
            port,
        }
    }
    pub async fn update(&self, input: NetworkInput, router: Router) -> Result<NetworkStatus> {
        let hostname = valid_hostname(&input.hostname)?;
        if input.port < 1024 || input.port == self.control_port {
            return Err(ApiError::invalid(
                "Use un puerto entre 1024 y 65535 distinto del puerto local de control.",
            ));
        }
        let mut r = self.runtime.lock().await;
        if input.version != r.saved.version {
            return Err(ApiError::conflict());
        }
        let mut next = r.saved.clone();
        next.version += 1;
        next.hostname = hostname;
        next.port = input.port;
        next.enabled = input.enabled;
        if next.enabled
            && (next.certificate_pem.is_empty()
                || next.hostname != r.saved.hostname
                || time::OffsetDateTime::parse(
                    &next.expires_at,
                    &time::format_description::well_known::Rfc3339,
                )
                .map_or(true, |date| {
                    date < time::OffsetDateTime::now_utc() + time::Duration::days(30)
                }))
        {
            let key = KeyPair::generate()
                .map_err(|_| ApiError::new(500, "No se pudo generar la clave HTTPS."))?;
            let mut params = CertificateParams::new(vec![next.hostname.clone()])
                .map_err(|_| ApiError::invalid("Nombre de servidor no válido para HTTPS."))?;
            params.not_before = time::OffsetDateTime::now_utc() - time::Duration::minutes(5);
            params.not_after = time::OffsetDateTime::now_utc() + time::Duration::days(365);
            params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
            params.distinguished_name = DistinguishedName::new();
            params
                .distinguished_name
                .push(DnType::CommonName, "SIGES servidor central");
            let expires = params
                .not_after
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap();
            let cert = params
                .self_signed(&key)
                .map_err(|_| ApiError::new(500, "No se pudo generar el certificado HTTPS."))?;
            next.fingerprint = format!("{:x}", Sha256::digest(cert.der().as_ref()));
            next.certificate_pem = cert.pem();
            next.private_key_pem = key.serialize_pem();
            next.expires_at = expires;
        }
        let same_port = r
            .running
            .as_ref()
            .is_some_and(|run| run.port == next.port && !run.task.is_finished());
        let prepared = if next.enabled && !same_port {
            Some(Self::prepare(&next).await?)
        } else {
            None
        };
        let reload = if next.enabled && same_port {
            Some(Self::tls(&next).await?)
        } else {
            None
        };
        save(&self.file, &next)?;
        if let Some(config) = reload {
            if let Some(run) = r.running.as_ref() {
                run.tls.reload_from_config(config.get_inner());
            }
        }
        if !next.enabled || !same_port {
            if let Some(old) = r.running.take() {
                old.handle
                    .graceful_shutdown(Some(std::time::Duration::from_secs(3)));
            }
        }
        if let Some((listener, tls)) = prepared {
            r.running = Some(Self::launch(listener, tls, next.port, router));
        }
        r.saved = next;
        r.error = None;
        Ok(self.status_locked(&r))
    }
    pub async fn shutdown(&self) {
        if let Some(run) = self.runtime.lock().await.running.take() {
            run.handle.shutdown();
            let _ = run.task.await;
        }
    }
}
