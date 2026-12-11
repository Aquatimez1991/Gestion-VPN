use super::connection::{normalize_origin, Gateway, Profile};
use serde_json::json;
use vpn_server::{
    db,
    network::{NetworkInput, NetworkManager},
    AppState,
};

#[test]
fn remote_plain_http_and_unexpected_urls_are_rejected() {
    for url in [
        "http://192.168.1.10:8443",
        "https://user:pass@server",
        "https://server/api",
        "https://server/?a=b",
        "https://server/#x",
        "file:///test",
    ] {
        assert!(normalize_origin(url).is_err(), "{url}");
    }
    assert_eq!(
        normalize_origin("https://PC:8443/").unwrap(),
        "https://pc:8443"
    );
}
#[tokio::test]
async fn two_clients_share_tls_database_and_admin_authorizes_connection_changes() {
    let temp = tempfile::tempdir().unwrap();
    let manager = NetworkManager::open(
        temp.path().join("network.json"),
        "fictional.sqlite".into(),
        8787,
    )
    .unwrap();
    let mut conn = db::open(":memory:").unwrap();
    vpn_server::seed_demo(&mut conn).unwrap();
    let router = vpn_server::app(AppState::new(conn, true).with_network(manager.clone()));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let settings = manager
        .update(
            NetworkInput {
                version: 1,
                enabled: true,
                hostname: "127.0.0.1".into(),
                port,
            },
            router,
        )
        .await
        .unwrap();
    let profile: Profile =
        serde_json::from_value(serde_json::to_value(settings.profile.unwrap()).unwrap()).unwrap();
    let first = Gateway::open(
        temp.path().join("first.json"),
        "http://127.0.0.1:8787".into(),
    )
    .unwrap();
    let second = Gateway::open(
        temp.path().join("second.json"),
        "http://127.0.0.1:8787".into(),
    )
    .unwrap();
    let mut forged = profile.clone();
    forged.fingerprint = "0".repeat(64);
    assert!(Gateway::probe(&forged).await.is_err());
    forged = profile.clone();
    forged.instance_id = "00000000-0000-0000-0000-000000000000".into();
    assert!(Gateway::probe(&forged).await.is_err());
    assert!(first
        .configure(
            profile.clone(),
            "supervisor".into(),
            "Demo-Vpn-2026!".into()
        )
        .await
        .is_err());
    assert!(!first.settings_file.exists());
    for gateway in [&first, &second] {
        gateway
            .configure(profile.clone(), "admin".into(), "Demo-Vpn-2026!".into())
            .await
            .unwrap();
        assert!(gateway.state.lock().await.token.is_none());
        let saved = std::fs::read_to_string(&gateway.settings_file).unwrap();
        for secret in ["Demo-Vpn", "PRIVATE KEY", "token"] {
            assert!(!saved.contains(secret));
        }
        let login = gateway
            .request(
                "POST",
                "/api/login",
                Some(json!({"username":"analista","password":"Demo-Vpn-2026!"})),
            )
            .await
            .unwrap();
        assert_eq!(login.status, 200);
        assert!(login.body.get("token").is_none());
    }
    let cases = first.request("GET", "/api/requests", None).await.unwrap();
    let received_at = cases.body["items"][0]["received_at"].clone();
    let created=first.request("POST","/api/requests",Some(json!({"beneficiary":"Persona ficticia red","requester":"Solicitante ficticio","department":"Pruebas","kind":"alta","channel":"correo","received_at":received_at,"document_ref":"DEMO / prueba-red"}))).await.unwrap();
    assert!(created.status < 300, "{:?}", created);
    let id = created.body["id"].as_str().unwrap();
    let path = format!("/api/requests/{id}");
    let shared = second.request("GET", &path, None).await.unwrap();
    assert_eq!(shared.status, 200);
    assert!(shared.body.to_string().contains("Persona ficticia red"));
    let event = json!({"version":created.body["version"],"action":"nota","note":"Cambio desde un cliente ficticio"});
    let event_path = format!("{path}/events");
    let (a, b) = tokio::join!(
        first.request("POST", &event_path, Some(event.clone())),
        second.request("POST", &event_path, Some(event))
    );
    let mut statuses = vec![a.unwrap().status, b.unwrap().status];
    statuses.sort();
    assert_eq!(statuses, vec![200, 409]);
    let prior = first.state.lock().await.token.clone().unwrap();
    first
        .configure(profile.clone(), "admin".into(), "Demo-Vpn-2026!".into())
        .await
        .unwrap();
    assert!(first.state.lock().await.token.is_none());
    let revoked = profile
        .client()
        .unwrap()
        .get(format!("{}/api/me", profile.url))
        .bearer_auth(prior)
        .send()
        .await
        .unwrap();
    assert_eq!(revoked.status().as_u16(), 401);
    let restored = Gateway::open(first.settings_file.clone(), "http://127.0.0.1:1".into()).unwrap();
    assert_eq!(restored.info().await.url, profile.url);
    assert_eq!(
        restored
            .request("GET", "/api/me", None)
            .await
            .unwrap()
            .status,
        401
    );
    manager.shutdown().await;
}
