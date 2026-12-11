use crate::model::*;
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
pub fn hash_token(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
pub fn password_hash(password: &str) -> Result<String> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|_| ApiError::new(500, "No se pudo crear la sal."))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| ApiError::new(500, "No se pudo proteger la credencial."))
}
pub fn open(path: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.execute_batch(include_str!("schema.sql"))?;
    for kind in ["alta", "renovacion", "baja"] {
        let items = json!([
            "Solicitud y beneficiario identificados",
            "Autorización del responsable referenciada",
            "Documento de sustento completo"
        ]);
        conn.execute(
            "INSERT OR IGNORE INTO checklists(kind,version,items) VALUES(?1,1,?2)",
            params![kind, items.to_string()],
        )?;
    }
    Ok(conn)
}
pub fn audit(
    conn: &Connection,
    user: &User,
    action: &str,
    target: &str,
    details: Value,
) -> Result<()> {
    conn.execute("INSERT INTO audit(actor_id,actor_name,action,target,details,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![user.id, user.name, action, target, details.to_string(), now()])?;
    Ok(())
}
fn user_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        username: row.get(1)?,
        name: row.get(2)?,
        role: row.get(3)?,
        active: row.get(4)?,
    })
}
pub fn users(conn: &Connection) -> Result<Vec<User>> {
    Ok(conn
        .prepare("SELECT id,username,name,role,active FROM users ORDER BY name")?
        .query_map([], user_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}
pub fn add_user(conn: &mut Connection, actor: Option<&User>, input: UserInput) -> Result<User> {
    if let Some(actor) = actor {
        role(actor, &["admin"])?;
    }
    let username = required(&input.username, "Identificador", 80)?.to_lowercase();
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
    {
        return Err(ApiError::invalid(
            "El identificador contiene caracteres no permitidos.",
        ));
    }
    let name = required(&input.name, "Nombre", 150)?;
    one_of(
        &input.role,
        &["admin", "analyst", "technical", "supervisor"],
        "Rol",
    )?;
    if input.password.len() < 12 || input.password.len() > 128 {
        return Err(ApiError::invalid(
            "La contraseña de la aplicación requiere entre 12 y 128 caracteres.",
        ));
    }
    let hash = password_hash(&input.password)?;
    let tx = conn.transaction()?;
    if tx.query_row(
        "SELECT count(*) FROM users WHERE username=?1 COLLATE NOCASE",
        [&username],
        |r| r.get::<_, i64>(0),
    )? > 0
    {
        return Err(ApiError::new(409, "El identificador de usuario ya existe."));
    }
    let user = User {
        id: Uuid::new_v4().to_string(),
        username,
        name,
        role: input.role,
        active: true,
    };
    tx.execute(
        "INSERT INTO users(id,username,name,role,password_hash) VALUES(?1,?2,?3,?4,?5)",
        params![user.id, user.username, user.name, user.role, hash],
    )?;
    audit(
        &tx,
        actor.unwrap_or(&user),
        "usuario_creado",
        &user.id,
        json!({"role":user.role}),
    )?;
    tx.commit()?;
    Ok(user)
}
pub fn update_user(
    conn: &mut Connection,
    actor: &User,
    id: &str,
    input: UserUpdate,
) -> Result<Value> {
    role(actor, &["admin"])?;
    one_of(
        &input.role,
        &["admin", "analyst", "technical", "supervisor"],
        "Rol",
    )?;
    if id == actor.id && (!input.active || input.role != "admin") {
        return Err(ApiError::invalid(
            "No puede retirar su propio acceso de administrador.",
        ));
    }
    let tx = conn.transaction()?;
    if tx.execute(
        "UPDATE users SET role=?1,active=?2 WHERE id=?3",
        params![input.role, input.active, id],
    )? == 0
    {
        return Err(ApiError::new(404, "Usuario no encontrado."));
    }
    tx.execute("DELETE FROM sessions WHERE user_id=?1", [id])?;
    audit(
        &tx,
        actor,
        "permisos_actualizados",
        id,
        json!({"role":input.role,"active":input.active}),
    )?;
    tx.commit()?;
    Ok(json!({"ok":true}))
}
pub fn login(conn: &mut Connection, input: Login) -> Result<Value> {
    if input.username.len() > 80 || input.password.len() > 128 {
        return Err(ApiError::new(401, "Credenciales incorrectas."));
    }
    // The same Argon2 work is performed for unknown identities to reduce enumeration by timing.
    let found = conn.query_row("SELECT id,username,name,role,active,password_hash FROM users WHERE username=?1 COLLATE NOCASE", [input.username.trim()], |r| Ok((user_row(r)?, r.get::<_, String>(5)?))).optional()?;
    let dummy = password_hash("credencial-inexistente-aleatoria")?;
    let (user, hash) = match found {
        Some((u, h)) => (Some(u), h),
        None => (None, dummy),
    };
    let valid = PasswordHash::new(&hash).ok().is_some_and(|h| {
        Argon2::default()
            .verify_password(input.password.as_bytes(), &h)
            .is_ok()
    });
    let user = user
        .filter(|u| valid && u.active)
        .ok_or_else(|| ApiError::new(401, "Credenciales incorrectas o cuenta deshabilitada."))?;
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let expires =
        (Utc::now() + Duration::hours(8)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM sessions WHERE expires_at < ?1", [now()])?;
    tx.execute(
        "INSERT INTO sessions(token_hash,user_id,expires_at) VALUES(?1,?2,?3)",
        params![hash_token(&token), user.id, expires],
    )?;
    audit(&tx, &user, "sesion_iniciada", &user.id, json!({}))?;
    tx.commit()?;
    Ok(json!({"token":token,"user":user,"expires_at":expires}))
}
pub fn authenticate(conn: &Connection, token: &str) -> Result<User> {
    conn.query_row("SELECT u.id,u.username,u.name,u.role,u.active FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?1 AND s.expires_at>?2 AND u.active=1", params![hash_token(token),now()],user_row)
        .optional()?.ok_or_else(|| ApiError::new(401,"La sesión expiró. Inicie sesión nuevamente."))
}
pub fn logout(conn: &mut Connection, user: &User, token: &str) -> Result<Value> {
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM sessions WHERE token_hash=?1",
        [hash_token(token)],
    )?;
    audit(&tx, user, "sesion_cerrada", &user.id, json!({}))?;
    tx.commit()?;
    Ok(json!({"ok":true}))
}

const CASE_SELECT: &str = "SELECT r.id,r.code,r.beneficiary,r.requester,r.department,r.kind,r.channel,r.received_at,r.document_ref,r.status,r.version,r.assigned_to,u.name,r.ticket_ref,r.review_version,r.pending_reason,r.next_action,r.next_at,r.next_owner,r.final_result,r.evidence_ref,r.created_at,r.updated_at,COALESCE((SELECT action FROM events WHERE request_id=r.id ORDER BY sequence DESC LIMIT 1),'recepcion') FROM requests r LEFT JOIN users u ON u.id=r.assigned_to";
fn case_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Case> {
    Ok(Case {
        id: r.get(0)?,
        code: r.get(1)?,
        beneficiary: r.get(2)?,
        requester: r.get(3)?,
        department: r.get(4)?,
        kind: r.get(5)?,
        channel: r.get(6)?,
        received_at: r.get(7)?,
        document_ref: r.get(8)?,
        status: r.get(9)?,
        version: r.get(10)?,
        assigned_to: r.get(11)?,
        assigned_name: r.get(12)?,
        ticket_ref: r.get(13)?,
        review_version: r.get(14)?,
        pending_reason: r.get(15)?,
        next_action: r.get(16)?,
        next_at: r.get(17)?,
        next_owner: r.get(18)?,
        final_result: r.get(19)?,
        evidence_ref: r.get(20)?,
        created_at: r.get(21)?,
        updated_at: r.get(22)?,
        last_action: r.get(23)?,
    })
}
pub fn get_case(conn: &Connection, user: &User, id: &str) -> Result<Case> {
    let case = conn
        .query_row(&format!("{CASE_SELECT} WHERE r.id=?1"), [id], case_row)
        .optional()?
        .ok_or_else(|| ApiError::new(404, "Solicitud no encontrada."))?;
    can_read(user, &case)?;
    Ok(case)
}
pub fn all_cases(conn: &Connection, user: &User, filters: &Filters) -> Result<Vec<Case>> {
    let q = filters.q.as_deref().unwrap_or("").trim();
    if q.len() > 200 {
        return Err(ApiError::invalid("La búsqueda es demasiado larga."));
    }
    for date in [&filters.from, &filters.to].into_iter().flatten() {
        chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| ApiError::invalid("Fecha de filtro inválida."))?;
    }
    if let (Some(from), Some(to)) = (&filters.from, &filters.to) {
        if from > to {
            return Err(ApiError::invalid("El rango de fechas está invertido."));
        }
    }
    let mut statement=conn.prepare(&format!("{CASE_SELECT} WHERE (?1!='technical' OR r.assigned_to=?2) AND (?3='' OR r.status=?3) AND (?4='' OR r.kind=?4) AND (?5='' OR r.channel=?5) AND (?6='' OR r.assigned_to=?6) AND (?7='' OR date(r.received_at,'-5 hours')>=?7) AND (?8='' OR date(r.received_at,'-5 hours')<=?8) ORDER BY r.updated_at DESC,r.code DESC"))?;
    let rows = statement
        .query_map(
            params![
                user.role,
                user.id,
                filters.status.as_deref().unwrap_or(""),
                filters.kind.as_deref().unwrap_or(""),
                filters.channel.as_deref().unwrap_or(""),
                filters.assigned_to.as_deref().unwrap_or(""),
                filters.from.as_deref().unwrap_or(""),
                filters.to.as_deref().unwrap_or("")
            ],
            case_row,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let query = q.to_lowercase();
    Ok(rows
        .into_iter()
        .filter(|r| {
            query.is_empty()
                || [&r.code, &r.beneficiary, &r.requester, &r.department]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
        })
        .collect())
}
pub fn events(conn: &Connection, id: &str) -> Result<Vec<Value>> {
    Ok(conn.prepare("SELECT id,actor_name,actor_role,action,previous_status,new_status,note,details,created_at FROM events WHERE request_id=?1 ORDER BY sequence")?.query_map([id], |r| Ok(json!({"id":r.get::<_,String>(0)?,"actor_name":r.get::<_,String>(1)?,"actor_role":r.get::<_,String>(2)?,"action":r.get::<_,String>(3)?,"previous_status":r.get::<_,Option<String>>(4)?,"new_status":r.get::<_,String>(5)?,"note":r.get::<_,String>(6)?,"details":json_parse(&r.get::<_,String>(7)?),"created_at":r.get::<_,String>(8)?})))?.collect::<rusqlite::Result<Vec<_>>>()?)
}
fn append(
    conn: &Connection,
    user: &User,
    id: &str,
    action: &str,
    previous: Option<&str>,
    status: &str,
    note: &str,
    details: Value,
) -> Result<()> {
    conn.execute("INSERT INTO events(id,request_id,actor_id,actor_name,actor_role,action,previous_status,new_status,note,details,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",params![Uuid::new_v4().to_string(),id,user.id,user.name,user.role,action,previous,status,note,details.to_string(),now()])?;
    audit(conn, user, action, id, details)
}
fn date(value: &str, future: bool) -> Result<String> {
    let dt = DateTime::parse_from_rfc3339(value)
        .map_err(|_| ApiError::invalid("Fecha y hora inválidas."))?
        .with_timezone(&Utc);
    if future && dt <= Utc::now() {
        return Err(ApiError::invalid(
            "La próxima acción debe programarse para una fecha futura.",
        ));
    }
    if !future && dt > Utc::now() + Duration::minutes(5) {
        return Err(ApiError::invalid(
            "La recepción no puede estar en el futuro.",
        ));
    }
    Ok(dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}
pub fn create_case(conn: &mut Connection, user: &User, input: NewCase) -> Result<Case> {
    role(user, &["admin", "analyst"])?;
    let beneficiary = required(&input.beneficiary, "Beneficiario", 150)?;
    let requester = required(&input.requester, "Solicitante", 150)?;
    let department = required(&input.department, "Área", 150)?;
    let document_ref = required(&input.document_ref, "Referencia documental", 1000)?;
    one_of(
        &input.kind,
        &["alta", "renovacion", "baja"],
        "Tipo de trámite",
    )?;
    one_of(
        &input.channel,
        &["correo", "mesa_partes", "formulario", "otro"],
        "Canal",
    )?;
    let received = date(&input.received_at, false)?;
    let id = Uuid::new_v4().to_string();
    let time = now();
    let tx = conn.transaction()?;
    let sequence: i64 = tx.query_row("SELECT count(*)+1 FROM requests", [], |r| r.get(0))?;
    let code = format!("VPN-{}-{sequence:05}", Utc::now().format("%Y"));
    tx.execute("INSERT INTO requests(id,code,beneficiary,requester,department,kind,channel,received_at,document_ref,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'recibido',?10,?10)",params![id,code,beneficiary,requester,department,input.kind,input.channel,received,document_ref,time])?;
    append(
        &tx,
        user,
        &id,
        "recepcion",
        None,
        "recibido",
        "Solicitud recibida",
        json!({"document_ref":document_ref,"received_at":received}),
    )?;
    tx.commit()?;
    get_case(conn, user, &id)
}
pub fn checklists(conn: &Connection) -> Result<Vec<Checklist>> {
    Ok(conn
        .prepare("SELECT kind,version,items FROM checklists ORDER BY kind")?
        .query_map([], |r| {
            Ok(Checklist {
                kind: r.get(0)?,
                version: r.get(1)?,
                items: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}
pub fn change_checklist(
    conn: &mut Connection,
    user: &User,
    kind: &str,
    input: ChecklistInput,
) -> Result<Value> {
    role(user, &["admin"])?;
    one_of(kind, &["alta", "renovacion", "baja"], "Trámite")?;
    if input.items.is_empty() || input.items.len() > 20 {
        return Err(ApiError::invalid("Defina entre 1 y 20 criterios."));
    }
    let items = input
        .items
        .iter()
        .map(|x| required(x, "Criterio", 200))
        .collect::<Result<Vec<_>>>()?;
    let mut unique = items.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != items.len() {
        return Err(ApiError::invalid("Los criterios no pueden repetirse."));
    }
    let tx = conn.transaction()?;
    if tx.execute(
        "UPDATE checklists SET version=version+1,items=?1 WHERE kind=?2 AND version=?3",
        params![json!(items).to_string(), kind, input.version],
    )? != 1
    {
        return Err(ApiError::conflict());
    }
    audit(
        &tx,
        user,
        "criterios_actualizados",
        kind,
        json!({"items":items,"version":input.version+1}),
    )?;
    tx.commit()?;
    Ok(json!({"ok":true}))
}

pub fn add_event(conn: &mut Connection, user: &User, id: &str, input: NewEvent) -> Result<Case> {
    role(user, &["admin", "analyst", "technical"])?;
    let note = required(&input.note, "Comentario o motivo", 2000)?;
    let tx = conn.transaction()?;
    let mut case = get_case(&tx, user, id)?;
    if case.version != input.version {
        return Err(ApiError::conflict());
    }
    if case.status == "cerrado" {
        return Err(ApiError::invalid(
            "El expediente está cerrado y conserva su historial.",
        ));
    }
    let previous = case.status.clone();
    let mut details = json!({});
    match input.action.as_str() {
        "revision_conforme" | "observacion" => {
            role(user, &["admin", "analyst"])?;
            one_of(
                &case.status,
                &["recibido", "observado", "conforme"],
                "Estado para revisión",
            )?;
            let checklist = checklists(&tx)?
                .into_iter()
                .find(|c| c.kind == case.kind)
                .ok_or_else(|| ApiError::invalid("No hay criterios definidos."))?;
            if input.checklist_version != Some(checklist.version) {
                return Err(ApiError::conflict());
            }
            let checked = input.checked_items.clone().unwrap_or_default();
            if checked.iter().any(|c| !checklist.items.contains(c)) {
                return Err(ApiError::invalid(
                    "Un criterio no pertenece a esta revisión.",
                ));
            }
            if input.action == "revision_conforme" {
                if checklist.items.iter().any(|c| !checked.contains(c)) {
                    return Err(ApiError::invalid(
                        "Debe verificar todos los criterios para dar conformidad.",
                    ));
                }
                if case.status == "observado" {
                    return Err(ApiError::invalid(
                        "Registre primero la subsanación de las observaciones.",
                    ));
                }
                case.status = "conforme".into();
                case.review_version = Some(checklist.version);
            } else {
                case.status = "observado".into();
                case.review_version = None;
            }
            details = json!({"checklist_version":checklist.version,"criteria":checklist.items,"checked_items":checked,"document_ref":case.document_ref});
        }
        "subsanacion" => {
            role(user, &["admin", "analyst"])?;
            one_of(&case.status, &["observado"], "Estado para subsanación")?;
            case.document_ref = required(
                input.document_ref.as_deref().unwrap_or(""),
                "Referencia de subsanación",
                1000,
            )?;
            case.status = "recibido".into();
            case.review_version = None;
            details = json!({"document_ref":case.document_ref});
        }
        "derivacion" => {
            role(user, &["admin", "analyst"])?;
            one_of(&case.status, &["conforme"], "Estado para derivación")?;
            let current: i64 = tx.query_row(
                "SELECT version FROM checklists WHERE kind=?1",
                [&case.kind],
                |r| r.get(0),
            )?;
            if case.review_version != Some(current) {
                return Err(ApiError::invalid(
                    "Los criterios cambiaron. Registre una revisión conforme vigente.",
                ));
            }
            let assigned = required(
                input.assigned_to.as_deref().unwrap_or(""),
                "Responsable técnico",
                36,
            )?;
            if !users(&tx)?
                .iter()
                .any(|u| u.id == assigned && u.active && u.role == "technical")
            {
                return Err(ApiError::invalid("Seleccione un técnico activo."));
            }
            case.assigned_to = Some(assigned);
            case.ticket_ref = input
                .ticket_ref
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| required(s, "Ticket", 150))
                .transpose()?;
            case.status = "derivado".into();
            details = json!({"assigned_to":case.assigned_to,"ticket_ref":case.ticket_ref});
        }
        "contacto" | "reprogramacion" => {
            one_of(
                &case.status,
                &["derivado", "pendiente", "reprogramado"],
                "Estado para seguimiento",
            )?;
            let outcome = required(input.outcome.as_deref().unwrap_or(""), "Resultado", 80)?;
            one_of(
                &outcome,
                &[
                    "atendido",
                    "sin_respuesta",
                    "documentacion_pendiente",
                    "reprogramado",
                    "no_procede",
                ],
                "Resultado",
            )?;
            if input.action == "reprogramacion" && outcome != "reprogramado" {
                return Err(ApiError::invalid(
                    "Una reprogramación requiere ese resultado.",
                ));
            }
            case.pending_reason = Some(note.clone());
            case.next_action = Some(required(
                input.next_action.as_deref().unwrap_or(""),
                "Próxima acción",
                500,
            )?);
            case.next_owner = Some(required(
                input.next_owner.as_deref().unwrap_or(""),
                "Responsable de próxima acción",
                150,
            )?);
            case.next_at = Some(date(input.next_at.as_deref().unwrap_or(""), true)?);
            case.status = if outcome == "reprogramado" {
                "reprogramado"
            } else {
                "pendiente"
            }
            .into();
            case.final_result = Some(outcome.clone());
            details = json!({"outcome":outcome,"next_action":case.next_action,"next_owner":case.next_owner,"next_at":case.next_at});
        }
        "cierre" => {
            role(user, &["admin", "analyst"])?;
            one_of(
                &case.status,
                &["pendiente", "reprogramado"],
                "Estado para cierre",
            )?;
            if !matches!(
                case.final_result.as_deref(),
                Some("atendido" | "no_procede")
            ) {
                return Err(ApiError::invalid("Antes del cierre debe constar un resultado técnico final: atendido o no procede."));
            }
            let outcome = required(
                input.outcome.as_deref().unwrap_or(""),
                "Resultado final",
                500,
            )?;
            case.evidence_ref = Some(required(
                input.evidence_ref.as_deref().unwrap_or(""),
                "Referencia de evidencia",
                1000,
            )?);
            case.final_result = Some(outcome);
            case.status = "cerrado".into();
            details = json!({"outcome":case.final_result,"evidence_ref":case.evidence_ref});
            case.pending_reason = None;
            case.next_action = None;
            case.next_at = None;
            case.next_owner = None;
        }
        "nota" => {}
        _ => return Err(ApiError::invalid("Actuación no reconocida.")),
    }
    tx.execute("UPDATE requests SET document_ref=?1,status=?2,version=version+1,assigned_to=?3,ticket_ref=?4,review_version=?5,pending_reason=?6,next_action=?7,next_at=?8,next_owner=?9,final_result=?10,evidence_ref=?11,updated_at=?12 WHERE id=?13 AND version=?14",params![case.document_ref,case.status,case.assigned_to,case.ticket_ref,case.review_version,case.pending_reason,case.next_action,case.next_at,case.next_owner,case.final_result,case.evidence_ref,now(),id,input.version])?;
    append(
        &tx,
        user,
        id,
        &input.action,
        Some(&previous),
        &case.status,
        &note,
        details,
    )?;
    tx.commit()?;
    get_case(conn, user, id)
}

pub fn audit_list(conn: &Connection, user: &User, q: &str, page: usize) -> Result<Value> {
    role(user, &["admin", "supervisor"])?;
    let pattern = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    let where_sql="WHERE actor_name LIKE ?1 ESCAPE '\\' OR action LIKE ?1 ESCAPE '\\' OR target LIKE ?1 ESCAPE '\\'";
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM audit {where_sql}"),
        [&pattern],
        |r| r.get(0),
    )?;
    let rows=conn.prepare(&format!("SELECT sequence,actor_name,action,target,details,created_at FROM audit {where_sql} ORDER BY sequence DESC LIMIT 30 OFFSET ?2"))?.query_map(params![pattern,((page.clamp(1,100000)-1)*30) as i64],|r|Ok(json!({"sequence":r.get::<_,i64>(0)?,"actor_name":r.get::<_,String>(1)?,"action":r.get::<_,String>(2)?,"target":r.get::<_,String>(3)?,"details":json_parse(&r.get::<_,String>(4)?),"created_at":r.get::<_,String>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"items":rows,"total":total,"page":page,"page_size":30}))
}
fn csv_cell(value: &str) -> String {
    let safe = if value
        .trim_start()
        .starts_with(['=', '+', '-', '@', '\t', '\r'])
    {
        format!("'{value}")
    } else {
        value.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}
pub fn export(conn: &Connection, user: &User, filters: &Filters) -> Result<Value> {
    role(user, &["admin", "supervisor"])?;
    let cases = all_cases(conn, user, filters)?;
    let mut csv=String::from("\u{feff}ID,Beneficiario,Solicitante,Área,Trámite,Canal,Estado,Recepción,Última actuación,Responsable,Ticket,Próxima acción,Fecha próxima acción\r\n");
    for c in &cases {
        csv.push_str(
            &[
                c.code.as_str(),
                &c.beneficiary,
                &c.requester,
                &c.department,
                &c.kind,
                &c.channel,
                &c.status,
                &c.received_at,
                &c.updated_at,
                c.assigned_name.as_deref().unwrap_or(""),
                c.ticket_ref.as_deref().unwrap_or(""),
                c.next_action.as_deref().unwrap_or(""),
                c.next_at.as_deref().unwrap_or(""),
            ]
            .iter()
            .map(|s| csv_cell(s))
            .collect::<Vec<_>>()
            .join(","),
        );
        csv.push_str("\r\n");
    }
    audit(
        conn,
        user,
        "exportacion",
        "solicitudes",
        json!({"rows":cases.len()}),
    )?;
    Ok(
        json!({"filename":format!("solicitudes-vpn-{}.csv",Utc::now().with_timezone(&chrono::FixedOffset::west_opt(5*3600).unwrap()).format("%Y-%m-%d")),"csv":csv,"rows":cases.len()}),
    )
}
