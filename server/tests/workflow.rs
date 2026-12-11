use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use rusqlite::Connection;
use serde_json::{json, Value};
use tower::ServiceExt;
use vpn_server::{app, db::*, model::*, AppState};

struct Fixture {
    conn: Connection,
    admin: User,
    analyst: User,
    tech: User,
    supervisor: User,
}
fn fixture() -> Fixture {
    let mut conn = open(":memory:").unwrap();
    let mut add = |name: &str, role: &str| {
        add_user(
            &mut conn,
            None,
            UserInput {
                username: name.into(),
                name: name.into(),
                role: role.into(),
                password: "Testing-Password-2026!".into(),
            },
        )
        .unwrap()
    };
    let admin = add("admin", "admin");
    let analyst = add("analyst", "analyst");
    let tech = add("tech", "technical");
    let supervisor = add("supervisor", "supervisor");
    Fixture {
        conn,
        admin,
        analyst,
        tech,
        supervisor,
    }
}
fn new_case() -> NewCase {
    serde_json::from_value(json!({"beneficiary":"Persona ficticia","requester":"Solicitante ficticio","department":"Área de prueba","kind":"alta","channel":"correo","received_at":Utc::now().to_rfc3339(),"document_ref":"REPO / solicitud.pdf"})).unwrap()
}
fn event(version: i64, action: &str, extra: Value) -> NewEvent {
    let mut v = json!({"version":version,"action":action,"note":"Registro de prueba"});
    for (k, val) in extra.as_object().unwrap() {
        v[k] = val.clone();
    }
    serde_json::from_value(v).unwrap()
}
fn conform(f: &mut Fixture, c: &Case) -> Case {
    let list = checklists(&f.conn)
        .unwrap()
        .into_iter()
        .find(|x| x.kind == c.kind)
        .unwrap();
    add_event(
        &mut f.conn,
        &f.analyst,
        &c.id,
        event(
            c.version,
            "revision_conforme",
            json!({"checklist_version":list.version,"checked_items":list.items}),
        ),
    )
    .unwrap()
}
fn derive(f: &mut Fixture, c: &Case) -> Case {
    add_event(
        &mut f.conn,
        &f.analyst,
        &c.id,
        event(
            c.version,
            "derivacion",
            json!({"assigned_to":f.tech.id,"ticket_ref":"TEST-1"}),
        ),
    )
    .unwrap()
}
fn contact(f: &mut Fixture, c: &Case, outcome: &str) -> Case {
    add_event(&mut f.conn,&f.tech,&c.id,event(c.version,"contacto",json!({"outcome":outcome,"next_action":"Confirmar resultado","next_owner":"Analista","next_at":(Utc::now()+Duration::days(1)).to_rfc3339()}))).unwrap()
}

#[test]
fn full_lifecycle_preserves_history_and_final_evidence() {
    let mut f = fixture();
    let received = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    let list = checklists(&f.conn)
        .unwrap()
        .into_iter()
        .find(|x| x.kind == "alta")
        .unwrap();
    let observed = add_event(
        &mut f.conn,
        &f.analyst,
        &received.id,
        event(
            1,
            "observacion",
            json!({"checklist_version":list.version,"checked_items":[]}),
        ),
    )
    .unwrap();
    let resolved = add_event(
        &mut f.conn,
        &f.analyst,
        &received.id,
        event(
            observed.version,
            "subsanacion",
            json!({"document_ref":"REPO / subsanacion.pdf"}),
        ),
    )
    .unwrap();
    assert_eq!(resolved.status, "recibido");
    let reviewed = conform(&mut f, &resolved);
    let derived = derive(&mut f, &reviewed);
    let pending = contact(&mut f, &derived, "reprogramado");
    assert_eq!(pending.status, "reprogramado");
    assert!(pending.next_action.is_some());
    let attended = contact(&mut f, &pending, "atendido");
    let closed = add_event(
        &mut f.conn,
        &f.analyst,
        &received.id,
        event(
            attended.version,
            "cierre",
            json!({"outcome":"Atención confirmada","evidence_ref":"REPO / constancia.pdf"}),
        ),
    )
    .unwrap();
    assert_eq!(closed.status, "cerrado");
    assert_eq!(closed.last_action, "cierre");
    assert!(closed.next_at.is_none());
    assert_eq!(
        closed.evidence_ref.as_deref(),
        Some("REPO / constancia.pdf")
    );
    let history = events(&f.conn, &received.id).unwrap();
    assert_eq!(history.len(), 8);
    assert_eq!(history[1]["action"], "observacion");
    assert_eq!(
        history[2]["details"]["document_ref"],
        "REPO / subsanacion.pdf"
    );
    assert!(history
        .iter()
        .all(|e| e["actor_name"].is_string() && e["created_at"].is_string()));
}
#[test]
fn derivation_requires_current_complete_review() {
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.analyst,
            &c.id,
            event(1, "derivacion", json!({"assigned_to":f.tech.id}))
        )
        .unwrap_err()
        .status,
        422
    );
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.analyst,
            &c.id,
            event(
                1,
                "revision_conforme",
                json!({"checklist_version":1,"checked_items":[]})
            )
        )
        .unwrap_err()
        .status,
        422
    );
    let c = conform(&mut f, &c);
    change_checklist(
        &mut f.conn,
        &f.admin,
        "alta",
        ChecklistInput {
            version: 1,
            items: vec!["Autorización adicional".into()],
        },
    )
    .unwrap();
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.analyst,
            &c.id,
            event(c.version, "derivacion", json!({"assigned_to":f.tech.id}))
        )
        .unwrap_err()
        .status,
        422
    );
    let c = conform(&mut f, &c);
    assert_eq!(derive(&mut f, &c).status, "derivado");
}
#[test]
fn observed_case_requires_subsanation_before_conformity() {
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    let list = checklists(&f.conn)
        .unwrap()
        .into_iter()
        .find(|x| x.kind == "alta")
        .unwrap();
    let c = add_event(
        &mut f.conn,
        &f.analyst,
        &c.id,
        event(1, "observacion", json!({"checklist_version":1})),
    )
    .unwrap();
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.analyst,
            &c.id,
            event(
                c.version,
                "revision_conforme",
                json!({"checklist_version":1,"checked_items":list.items})
            )
        )
        .unwrap_err()
        .status,
        422
    );
    assert_eq!(events(&f.conn, &c.id).unwrap().len(), 2);
}
#[test]
fn pending_requires_reason_action_owner_and_future_date() {
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    let c = conform(&mut f, &c);
    let c = derive(&mut f, &c);
    for missing in ["next_action", "next_owner", "next_at"] {
        let mut fields = json!({"outcome":"sin_respuesta","next_action":"Volver a contactar","next_owner":"Responsable","next_at":(Utc::now()+Duration::days(1)).to_rfc3339()});
        fields.as_object_mut().unwrap().remove(missing);
        assert_eq!(
            add_event(
                &mut f.conn,
                &f.tech,
                &c.id,
                event(c.version, "contacto", fields)
            )
            .unwrap_err()
            .status,
            422
        );
    }
    assert_eq!(
        get_case(&f.conn, &f.analyst, &c.id).unwrap().status,
        "derivado"
    );
    assert_eq!(contact(&mut f, &c, "sin_respuesta").status, "pendiente");
}
#[test]
fn closure_requires_final_technical_result_and_evidence() {
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    let c = conform(&mut f, &c);
    let c = derive(&mut f, &c);
    let c = contact(&mut f, &c, "sin_respuesta");
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.analyst,
            &c.id,
            event(
                c.version,
                "cierre",
                json!({"outcome":"Cierre","evidence_ref":"x"})
            )
        )
        .unwrap_err()
        .status,
        422
    );
    let c = contact(&mut f, &c, "atendido");
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.analyst,
            &c.id,
            event(c.version, "cierre", json!({"outcome":"Cierre"}))
        )
        .unwrap_err()
        .status,
        422
    );
}
#[test]
fn stale_update_is_rejected_without_partial_event() {
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    add_event(&mut f.conn, &f.analyst, &c.id, event(1, "nota", json!({}))).unwrap();
    assert_eq!(
        add_event(&mut f.conn, &f.analyst, &c.id, event(1, "nota", json!({})))
            .unwrap_err()
            .status,
        409
    );
    assert_eq!(events(&f.conn, &c.id).unwrap().len(), 2);
    assert_eq!(get_case(&f.conn, &f.analyst, &c.id).unwrap().version, 2);
}
#[test]
fn roles_and_assigned_scope_enforced_in_service() {
    let mut f = fixture();
    assert_eq!(
        create_case(&mut f.conn, &f.supervisor, new_case())
            .unwrap_err()
            .status,
        403
    );
    assert_eq!(
        create_case(&mut f.conn, &f.tech, new_case())
            .unwrap_err()
            .status,
        403
    );
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    assert_eq!(get_case(&f.conn, &f.tech, &c.id).unwrap_err().status, 404);
    assert!(all_cases(&f.conn, &f.tech, &Filters::default())
        .unwrap()
        .is_empty());
    assert_eq!(
        export(&f.conn, &f.analyst, &Filters::default())
            .unwrap_err()
            .status,
        403
    );
    let c = conform(&mut f, &c);
    let c = derive(&mut f, &c);
    assert_eq!(get_case(&f.conn, &f.tech, &c.id).unwrap().id, c.id);
    assert_eq!(
        add_event(
            &mut f.conn,
            &f.tech,
            &c.id,
            event(c.version, "observacion", json!({}))
        )
        .unwrap_err()
        .status,
        403
    );
}
#[test]
fn user_updates_revoke_sessions_and_preserve_admin() {
    let mut f = fixture();
    let session = login(
        &mut f.conn,
        Login {
            username: "analyst".into(),
            password: "Testing-Password-2026!".into(),
        },
    )
    .unwrap();
    let token = session["token"].as_str().unwrap();
    assert_eq!(authenticate(&f.conn, token).unwrap().id, f.analyst.id);
    update_user(
        &mut f.conn,
        &f.admin,
        &f.analyst.id,
        UserUpdate {
            role: "supervisor".into(),
            active: true,
        },
    )
    .unwrap();
    assert_eq!(authenticate(&f.conn, token).unwrap_err().status, 401);
    assert_eq!(
        update_user(
            &mut f.conn,
            &f.admin,
            &f.admin.id,
            UserUpdate {
                role: "analyst".into(),
                active: true
            }
        )
        .unwrap_err()
        .status,
        422
    );
}
#[test]
fn no_event_or_audit_update_delete_and_csv_formula_guard() {
    let mut f = fixture();
    let mut input = new_case();
    input.beneficiary = "=HYPERLINK(\"https://example.invalid\")".into();
    create_case(&mut f.conn, &f.analyst, input).unwrap();
    for sql in [
        "DELETE FROM events",
        "UPDATE events SET note='changed'",
        "DELETE FROM audit",
        "UPDATE audit SET action='changed'",
    ] {
        assert!(f.conn.execute(sql, []).is_err(), "{sql}");
    }
    let result = export(&f.conn, &f.supervisor, &Filters::default()).unwrap();
    assert!(result["csv"].as_str().unwrap().contains("'=HYPERLINK"));
    assert_eq!(result["rows"], 1);
}
#[test]
fn unique_ids_and_combined_filters() {
    let mut f = fixture();
    let a = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    let mut input = new_case();
    input.kind = "baja".into();
    let b = create_case(&mut f.conn, &f.analyst, input).unwrap();
    assert_ne!(a.id, b.id);
    assert_ne!(a.code, b.code);
    let result = all_cases(
        &f.conn,
        &f.supervisor,
        &Filters {
            q: Some("FICTICIA".into()),
            kind: Some("alta".into()),
            status: Some("recibido".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].id, a.id);
}
#[test]
fn backup_restores_complete_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.sqlite");
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    add_event(&mut f.conn, &f.analyst, &c.id, event(1, "nota", json!({}))).unwrap();
    f.conn.backup("main", &path, None).unwrap();
    let restored = open(path.to_str().unwrap()).unwrap();
    assert_eq!(
        restored
            .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert_eq!(events(&restored, &c.id).unwrap().len(), 2);
    assert_eq!(get_case(&restored, &f.analyst, &c.id).unwrap().version, 2);
}
async fn call(
    router: axum::Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if let Some(t) = token {
        request = request.header("authorization", format!("Bearer {t}"));
    }
    let response = router
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
#[tokio::test]
async fn http_auth_permissions_validation_and_logout() {
    let f = fixture();
    let router = app(AppState::new(f.conn, false));
    assert_eq!(
        call(router.clone(), "GET", "/api/requests", None, json!({}))
            .await
            .0,
        401
    );
    let (status, session) = call(
        router.clone(),
        "POST",
        "/api/login",
        None,
        json!({"username":"supervisor","password":"Testing-Password-2026!"}),
    )
    .await;
    assert_eq!(status, 200);
    let token = session["token"].as_str().unwrap();
    assert_eq!(call(router.clone(),"POST","/api/requests",Some(token),serde_json::to_value(json!({"beneficiary":"A","requester":"B","department":"C","kind":"alta","channel":"correo","received_at":Utc::now().to_rfc3339(),"document_ref":"ref"})).unwrap()).await.0,403);
    assert_eq!(
        call(
            router.clone(),
            "GET",
            "/api/summary",
            Some(token),
            json!({})
        )
        .await
        .1["total"],
        0
    );
    assert_eq!(
        call(
            router.clone(),
            "POST",
            "/api/logout",
            Some(token),
            json!({})
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(router, "GET", "/api/me", Some(token), json!({}))
            .await
            .0,
        401
    );
}
#[tokio::test]
async fn concurrent_http_updates_return_one_conflict() {
    let mut f = fixture();
    let c = create_case(&mut f.conn, &f.analyst, new_case()).unwrap();
    let session = login(
        &mut f.conn,
        Login {
            username: "analyst".into(),
            password: "Testing-Password-2026!".into(),
        },
    )
    .unwrap();
    let token = session["token"].as_str().unwrap();
    let router = app(AppState::new(f.conn, false));
    let url = format!("/api/requests/{}/events", c.id);
    let body = json!({"version":1,"action":"nota","note":"Concurrente"});
    let (a, b) = tokio::join!(
        call(router.clone(), "POST", &url, Some(token), body.clone()),
        call(router, "POST", &url, Some(token), body)
    );
    let mut statuses = vec![a.0.as_u16(), b.0.as_u16()];
    statuses.sort();
    assert_eq!(statuses, vec![200, 409]);
}

#[test]
fn date_filters_follow_lima_calendar_not_utc_midnight() {
    let mut f = fixture();
    let mut input = new_case();
    input.received_at = "2026-01-03T02:30:00Z".into();
    create_case(&mut f.conn, &f.analyst, input).unwrap();
    let filters = Filters {
        from: Some("2026-01-02".into()),
        to: Some("2026-01-02".into()),
        ..Default::default()
    };
    assert_eq!(all_cases(&f.conn, &f.analyst, &filters).unwrap().len(), 1);
}
