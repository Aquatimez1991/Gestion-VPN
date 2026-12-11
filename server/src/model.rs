use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub name: String,
    pub role: String,
    pub active: bool,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub code: String,
    pub beneficiary: String,
    pub requester: String,
    pub department: String,
    pub kind: String,
    pub channel: String,
    pub received_at: String,
    pub document_ref: String,
    pub status: String,
    pub version: i64,
    pub assigned_to: Option<String>,
    pub assigned_name: Option<String>,
    pub ticket_ref: Option<String>,
    pub review_version: Option<i64>,
    pub pending_reason: Option<String>,
    pub next_action: Option<String>,
    pub next_at: Option<String>,
    pub next_owner: Option<String>,
    pub final_result: Option<String>,
    pub evidence_ref: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub last_action: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewCase {
    pub beneficiary: String,
    pub requester: String,
    pub department: String,
    pub kind: String,
    pub channel: String,
    pub received_at: String,
    pub document_ref: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewEvent {
    pub version: i64,
    pub action: String,
    pub note: String,
    pub checklist_version: Option<i64>,
    pub checked_items: Option<Vec<String>>,
    pub document_ref: Option<String>,
    pub assigned_to: Option<String>,
    pub ticket_ref: Option<String>,
    pub outcome: Option<String>,
    pub next_action: Option<String>,
    pub next_at: Option<String>,
    pub next_owner: Option<String>,
    pub evidence_ref: Option<String>,
}
#[derive(Default, Debug, Deserialize)]
pub struct Filters {
    pub q: Option<String>,
    pub status: Option<String>,
    pub kind: Option<String>,
    pub channel: Option<String>,
    pub assigned_to: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub page: Option<usize>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Checklist {
    pub kind: String,
    pub version: i64,
    pub items: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecklistInput {
    pub version: i64,
    pub items: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserInput {
    pub username: String,
    pub name: String,
    pub role: String,
    pub password: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserUpdate {
    pub role: String,
    pub active: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub username: String,
    pub password: String,
}

pub type Result<T> = std::result::Result<T, ApiError>;
#[derive(Debug)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}
impl ApiError {
    pub fn new(status: u16, message: &str) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
    pub fn invalid(message: &str) -> Self {
        Self::new(422, message)
    }
    pub fn forbidden() -> Self {
        Self::new(403, "Su rol no tiene permiso para esta operación.")
    }
    pub fn conflict() -> Self {
        Self::new(
            409,
            "El registro cambió desde que lo abrió. Actualice y revise los datos antes de guardar.",
        )
    }
}
impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("Error de persistencia: {error}");
        Self::new(
            500,
            "No se pudo completar la operación. Intente nuevamente.",
        )
    }
}
impl axum::response::IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (
            axum::http::StatusCode::from_u16(self.status)
                .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR),
            axum::Json(serde_json::json!({"message": self.message})),
        )
            .into_response()
    }
}
pub fn json_parse(value: &str) -> Value {
    serde_json::from_str(value).unwrap_or(Value::Null)
}
pub fn required(value: &str, label: &str, max: usize) -> Result<String> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > max
        || value
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(ApiError::invalid(&format!(
            "{label}: ingrese entre 1 y {max} caracteres válidos."
        )));
    }
    Ok(value.into())
}
pub fn one_of(value: &str, options: &[&str], label: &str) -> Result<()> {
    if !options.contains(&value) {
        return Err(ApiError::invalid(&format!("{label} no válido.")));
    }
    Ok(())
}
pub fn role(user: &User, roles: &[&str]) -> Result<()> {
    if roles.contains(&user.role.as_str()) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}
pub fn can_read(user: &User, case: &Case) -> Result<()> {
    if user.role == "technical" && case.assigned_to.as_deref() != Some(&user.id) {
        return Err(ApiError::new(404, "Solicitud no disponible."));
    }
    Ok(())
}
