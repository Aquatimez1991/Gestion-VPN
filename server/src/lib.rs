pub mod db;
pub mod model;
pub mod network;
use axum::{
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{DateTime, Utc};
use db::*;
use model::*;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct AppState {
    pub conn: Arc<Mutex<Connection>>,
    pub demo: bool,
    attempts: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    pub network: Option<Arc<network::NetworkManager>>,
    pub instance_id: String,
}
impl AppState {
    pub fn new(conn: Connection, demo: bool) -> Self {
        Self {
            conn: Arc::new(Mutex::new(conn)),
            demo,
            attempts: Arc::new(Mutex::new(HashMap::new())),
            network: None,
            instance_id: uuid::Uuid::new_v4().to_string(),
        }
    }
    pub fn with_network(mut self, network: Arc<network::NetworkManager>) -> Self {
        self.instance_id = network.instance_id().to_owned();
        self.network = Some(network);
        self
    }
}
// SQLite and password hashing stay off the async executor. One owner serializes short writes.
async fn work<T: Send + 'static>(
    state: AppState,
    op: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
) -> Result<Json<T>> {
    tokio::task::spawn_blocking(move || {
        let mut conn = state
            .conn
            .lock()
            .map_err(|_| ApiError::new(500, "Almacenamiento no disponible."))?;
        op(&mut conn).map(Json)
    })
    .await
    .map_err(|_| ApiError::new(500, "No se pudo completar la operación."))?
}
fn token(headers: &HeaderMap) -> Result<String> {
    headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .filter(|t| t.len() == 64)
        .map(str::to_owned)
        .ok_or_else(|| ApiError::new(401, "Inicie sesión para continuar."))
}
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/login", post(sign_in))
        .route("/api/logout", post(sign_out))
        .route("/api/me", get(me))
        .route("/api/requests", get(list).post(create))
        .route("/api/requests/{id}", get(detail))
        .route("/api/requests/{id}/events", post(event))
        .route("/api/summary", get(summary))
        .route("/api/export", get(download))
        .route("/api/users", get(user_list).post(user_create))
        .route("/api/users/{id}", put(user_update))
        .route("/api/checklists", get(checklist_list))
        .route("/api/checklists/{kind}", put(checklist_update))
        .route("/api/audit", get(audit_get))
        .route(
            "/api/admin/server",
            get(server_configuration).put(server_configuration_update),
        )
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            axum::http::header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            axum::http::header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .with_state(state)
}
async fn health(State(s): State<AppState>) -> Json<Value> {
    Json(
        json!({"status":"ok","service":"siges","api_version":1,"demo":s.demo,"instance_id":s.instance_id}),
    )
}

async fn administrator(s: AppState, h: &HeaderMap) -> Result<User> {
    let t = token(h)?;
    Ok(work(s, move |c| {
        let user = authenticate(c, &t)?;
        role(&user, &["admin"])?;
        Ok(user)
    })
    .await?
    .0)
}
async fn server_configuration(
    State(s): State<AppState>,
    h: HeaderMap,
) -> Result<Json<network::NetworkStatus>> {
    administrator(s.clone(), &h).await?;
    let network = s.network.as_ref().ok_or_else(|| {
        ApiError::new(
            503,
            "La administración de red no está habilitada en este proceso.",
        )
    })?;
    Ok(Json(network.status().await))
}
async fn server_configuration_update(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(input): Json<network::NetworkInput>,
) -> Result<Json<network::NetworkStatus>> {
    let user = administrator(s.clone(), &h).await?;
    let network = s.network.clone().ok_or_else(|| {
        ApiError::new(
            503,
            "La administración de red no está habilitada en este proceso.",
        )
    })?;
    let actor = user.clone();
    let target = s.instance_id.clone();
    let hostname = input.hostname.clone();
    let port = input.port;
    let enabled = input.enabled;
    let _ = work(s.clone(), move |c| {
        audit(
            c,
            &actor,
            "configuracion_servidor_solicitada",
            &target,
            json!({"hostname":hostname,"port":port,"enabled":enabled}),
        )
    })
    .await?;
    let result = network.update(input, app(s.clone())).await?;
    let target = s.instance_id.clone();
    let version = result.version;
    let _ = work(s, move |c| {
        audit(
            c,
            &user,
            "configuracion_servidor_aplicada",
            &target,
            json!({"version":version}),
        )
    })
    .await?;
    Ok(Json(result))
}
async fn sign_in(State(s): State<AppState>, Json(input): Json<Login>) -> Result<Json<Value>> {
    {
        let mut attempts = s
            .attempts
            .lock()
            .map_err(|_| ApiError::new(500, "Servicio no disponible."))?;
        attempts.retain(|_, times| {
            times.retain(|t| t.elapsed() < Duration::from_secs(300));
            !times.is_empty()
        });
        let total: usize = attempts.values().map(Vec::len).sum();
        if total >= 100 {
            return Err(ApiError::new(
                429,
                "Demasiados intentos. Espere cinco minutos.",
            ));
        }
        let times = attempts
            .entry(input.username.trim().to_lowercase())
            .or_default();
        if times.len() >= 8 {
            return Err(ApiError::new(
                429,
                "Demasiados intentos para este usuario. Espere cinco minutos.",
            ));
        }
        times.push(Instant::now());
    }
    work(s, move |c| login(c, input)).await
}
async fn me(State(s): State<AppState>, h: HeaderMap) -> Result<Json<User>> {
    let t = token(&h)?;
    work(s, move |c| authenticate(c, &t)).await
}
async fn sign_out(State(s): State<AppState>, h: HeaderMap) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        logout(c, &u, &t)
    })
    .await
}
async fn list(
    State(s): State<AppState>,
    h: HeaderMap,
    Query(f): Query<Filters>,
) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s,move|c|{let u=authenticate(c,&t)?;let items=all_cases(c,&u,&f)?;let total=items.len();let page=f.page.unwrap_or(1).clamp(1,100000);Ok(json!({"items":items.into_iter().skip((page-1)*20).take(20).collect::<Vec<_>>(),"total":total,"page":page,"page_size":20}))}).await
}
async fn detail(
    State(s): State<AppState>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        let case = get_case(c, &u, &id)?;
        Ok(json!({"request":case,"events":events(c,&id)?}))
    })
    .await
}
async fn create(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(input): Json<NewCase>,
) -> Result<Json<Case>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        create_case(c, &u, input)
    })
    .await
}
async fn event(
    State(s): State<AppState>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<NewEvent>,
) -> Result<Json<Case>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        add_event(c, &u, &id, input)
    })
    .await
}
async fn user_list(State(s): State<AppState>, h: HeaderMap) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        let people = users(c)?;
        if u.role == "admin" {
            Ok(json!(people))
        } else {
            Ok(json!(people
                .into_iter()
                .filter(|p| p.active && p.role == "technical")
                .map(|p| json!({"id":p.id,"name":p.name,"role":p.role}))
                .collect::<Vec<_>>()))
        }
    })
    .await
}
async fn user_create(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(input): Json<UserInput>,
) -> Result<Json<User>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        add_user(c, Some(&u), input)
    })
    .await
}
async fn user_update(
    State(s): State<AppState>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<UserUpdate>,
) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        update_user(c, &u, &id, input)
    })
    .await
}
async fn checklist_list(State(s): State<AppState>, h: HeaderMap) -> Result<Json<Vec<Checklist>>> {
    let t = token(&h)?;
    work(s, move |c| {
        authenticate(c, &t)?;
        checklists(c)
    })
    .await
}
async fn checklist_update(
    State(s): State<AppState>,
    h: HeaderMap,
    Path(kind): Path<String>,
    Json(input): Json<ChecklistInput>,
) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        change_checklist(c, &u, &kind, input)
    })
    .await
}
async fn audit_get(
    State(s): State<AppState>,
    h: HeaderMap,
    Query(f): Query<Filters>,
) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        audit_list(
            c,
            &u,
            f.q.as_deref().unwrap_or(""),
            f.page.unwrap_or(1).clamp(1, 100000),
        )
    })
    .await
}
async fn download(
    State(s): State<AppState>,
    h: HeaderMap,
    Query(f): Query<Filters>,
) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s, move |c| {
        let u = authenticate(c, &t)?;
        export(c, &u, &f)
    })
    .await
}
async fn summary(State(s): State<AppState>, h: HeaderMap) -> Result<Json<Value>> {
    let t = token(&h)?;
    work(s,move|c|{
    let u=authenticate(c,&t)?;let cases=all_cases(c,&u,&Filters::default())?;
    let mut counts=serde_json::Map::new();for state in ["recibido","observado","conforme","derivado","pendiente","reprogramado","cerrado"]{counts.insert(state.into(),json!(cases.iter().filter(|r|r.status==state).count()));}
    let current=Utc::now();let mut ages=[0usize;4];let mut overdue=0;
    for case in cases.iter().filter(|r|r.status!="cerrado"){
        if let Ok(date)=DateTime::parse_from_rfc3339(&case.received_at){let days=(current-date.with_timezone(&Utc)).num_days();ages[if days<3{0}else if days<8{1}else if days<15{2}else{3}]+=1;}
        if case.next_at.as_ref().and_then(|v|DateTime::parse_from_rfc3339(v).ok()).is_some_and(|d|d.with_timezone(&Utc)<current){overdue+=1;}
    }
    Ok(json!({"total":cases.len(),"counts":counts,"ages":ages,"overdue":overdue,"generated_at":now()}))
}).await
}

pub fn seed_demo(conn: &mut Connection) -> Result<()> {
    if !users(conn)?.is_empty() {
        return Ok(());
    }
    let mut people = Vec::new();
    for (username, name, role) in [
        ("admin", "Administración de demostración", "admin"),
        ("analista", "Analista de demostración", "analyst"),
        ("tecnico", "Técnico de demostración", "technical"),
        ("supervisor", "Supervisión de demostración", "supervisor"),
    ] {
        people.push(add_user(
            conn,
            None,
            UserInput {
                username: username.into(),
                name: name.into(),
                role: role.into(),
                password: "Demo-Vpn-2026!".into(),
            },
        )?);
    }
    let analyst = &people[1];
    let tech = &people[2];
    for (i, (name, area, kind)) in [
        ("Persona de prueba A", "Administración", "alta"),
        ("Persona de prueba B", "Logística", "renovacion"),
        (
            "Persona de prueba C",
            "Tecnologías de la información",
            "baja",
        ),
        ("Persona de prueba D", "Planeamiento", "alta"),
        ("Persona de prueba E", "Atención ciudadana", "renovacion"),
        ("Persona de prueba F", "Administración", "alta"),
    ]
    .iter()
    .enumerate()
    {
        let received = (Utc::now() - chrono::Duration::days(i as i64 * 3 + 1)).to_rfc3339();
        let mut case = create_case(
            conn,
            analyst,
            NewCase {
                beneficiary: (*name).into(),
                requester: "Solicitante de prueba".into(),
                department: (*area).into(),
                kind: (*kind).into(),
                channel: if i % 2 == 0 { "correo" } else { "mesa_partes" }.into(),
                received_at: received,
                document_ref: format!("Repositorio de demostración / expediente-{}.pdf", i + 1),
            },
        )?;
        if i == 0 {
            continue;
        }
        let checklist = checklists(conn)?
            .into_iter()
            .find(|c| c.kind == *kind)
            .unwrap();
        let action = if i == 1 {
            "observacion"
        } else {
            "revision_conforme"
        };
        let input = json!({"version":case.version,"action":action,"note":if i==1{"Falta referencia de autorización. Ejemplo ficticio."}else{"Criterios revisados con documentos ficticios."},"checklist_version":checklist.version,"checked_items":if i==1{vec![]}else{checklist.items}});
        case = add_event(
            conn,
            analyst,
            &case.id,
            serde_json::from_value(input).unwrap(),
        )?;
        if i == 1 || i == 2 {
            continue;
        }
        case=add_event(conn,analyst,&case.id,serde_json::from_value(json!({"version":case.version,"action":"derivacion","note":"Derivación de demostración.","assigned_to":tech.id,"ticket_ref":format!("DEMO-{}",i+1)})).unwrap())?;
        if i == 3 {
            continue;
        }
        case=add_event(conn,tech,&case.id,serde_json::from_value(json!({"version":case.version,"action":"contacto","note":"Resultado comunicado en entorno de demostración.","outcome":if i==5{"atendido"}else{"reprogramado"},"next_action":"Verificar resultado y evidencia","next_owner":analyst.name,"next_at":(Utc::now()+chrono::Duration::days(1)).to_rfc3339()})).unwrap())?;
        if i == 5 {
            add_event(conn,analyst,&case.id,serde_json::from_value(json!({"version":case.version,"action":"cierre","note":"Cierre de demostración.","outcome":"Atención confirmada en caso ficticio","evidence_ref":"DEMO / constancia-atencion.pdf"})).unwrap())?;
        }
    }
    Ok(())
}

pub async fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let path = std::env::var("VPN_DB").unwrap_or_else(|_| {
        if demo {
            ".runtime/demo.sqlite"
        } else {
            ".runtime/vpn.sqlite"
        }
        .into()
    });
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut conn = open(&path).map_err(|e| e.message)?;
    if let Some(index) = args.iter().position(|a| a == "--backup") {
        let destination = args
            .get(index + 1)
            .ok_or("Indique el archivo de respaldo nuevo")?;
        if std::path::Path::new(destination).exists() {
            return Err("El respaldo destino ya existe".into());
        }
        conn.backup("main", destination, None)?;
        let backup = Connection::open(destination)?;
        let integrity: String = backup.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if integrity != "ok" {
            return Err("Falló la comprobación del respaldo".into());
        }
        println!("Respaldo creado e integridad verificada.");
        return Ok(());
    }
    if demo {
        seed_demo(&mut conn).map_err(|e| e.message)?;
    } else if users(&conn).map_err(|e| e.message)?.is_empty() {
        let password = std::env::var("VPN_ADMIN_PASSWORD").map_err(|_| {
            "Defina VPN_ADMIN_PASSWORD para crear el primer administrador (mínimo 12 caracteres)."
        })?;
        add_user(
            &mut conn,
            None,
            UserInput {
                username: "admin".into(),
                name: "Administrador".into(),
                role: "admin".into(),
                password,
            },
        )
        .map_err(|e| e.message)?;
        std::env::remove_var("VPN_ADMIN_PASSWORD");
    }
    // The local control API stays on loopback; administrators can enable the separate TLS listener.
    let port = std::env::var("VPN_PORT")
        .unwrap_or_else(|_| "8787".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    println!(
        "Gestión VPN: http://127.0.0.1:{port} | modo {}",
        if demo { "DEMOSTRACIÓN" } else { "local" }
    );
    let database_path = std::fs::canonicalize(&path)?;
    let manager = network::NetworkManager::open(
        database_path.with_extension("network.json"),
        database_path.display().to_string(),
        port,
    )
    .map_err(|e| e.message)?;
    let router = app(AppState::new(conn, demo).with_network(manager.clone()));
    manager.start_saved(router.clone()).await;
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            manager.shutdown().await;
        })
        .await?;
    Ok(())
}
