use axum::{body::Body, http::Request, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use vpn_server::{
    app, db,
    network::{NetworkInput, NetworkManager},
    AppState,
};

async fn call(
    router: &Router,
    method: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = Request::builder().method(method).uri("/api/admin/server");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = router
        .clone()
        .oneshot(
            request
                .header("content-type", "application/json")
                .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
                .unwrap(),
        )
        .await
        .unwrap();
    (
        response.status().as_u16(),
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap(),
    )
}
#[tokio::test]
async fn admin_only_configuration_tls_conflicts_and_persistence() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("network.json");
    let manager = NetworkManager::open(file.clone(), "fictional.sqlite".into(), 8787).unwrap();
    let mut conn = db::open(":memory:").unwrap();
    vpn_server::seed_demo(&mut conn).unwrap();
    let mut tokens = Vec::new();
    for name in ["admin", "analista", "tecnico", "supervisor"] {
        let result = db::login(
            &mut conn,
            serde_json::from_value(json!({"username":name,"password":"Demo-Vpn-2026!"})).unwrap(),
        )
        .unwrap();
        tokens.push(result["token"].as_str().unwrap().to_owned());
    }
    let router = app(AppState::new(conn, true).with_network(manager.clone()));
    assert_eq!(call(&router, "GET", None, None).await.0, 401);
    // Occupy the same wildcard address used by the TLS listener; Windows can
    // otherwise allow a loopback-only bind and a wildcard bind on the same port.
    let occupied = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let port = occupied.local_addr().unwrap().port();
    let input = json!({"version":1,"enabled":true,"hostname":"127.0.0.1","port":port});
    for token in &tokens[1..] {
        assert_eq!(call(&router, "GET", Some(token), None).await.0, 403);
        assert_eq!(
            call(&router, "PUT", Some(token), Some(input.clone()))
                .await
                .0,
            403
        );
    }
    assert_eq!(
        call(&router, "PUT", Some(&tokens[0]), Some(input.clone()))
            .await
            .0,
        409
    );
    assert_eq!(manager.status().await.version, 1);
    drop(occupied);
    let (status, body) = call(&router, "PUT", Some(&tokens[0]), Some(input.clone())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["active"], true);
    assert!(!body.to_string().contains("PRIVATE KEY"));
    assert_eq!(
        call(&router, "PUT", Some(&tokens[0]), Some(input)).await.0,
        409
    );
    let profile = manager.status().await.profile.unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .tls_built_in_root_certs(false)
        .add_root_certificate(
            reqwest::Certificate::from_pem(profile.certificate_pem.as_bytes()).unwrap(),
        )
        .build()
        .unwrap();
    let health: Value = client
        .get(format!("{}/api/health", profile.url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["instance_id"], profile.instance_id);
    assert!(reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(format!("{}/api/health", profile.url))
        .send()
        .await
        .is_err());
    assert!(client
        .get(format!("https://localhost:{port}/api/health"))
        .send()
        .await
        .is_err());
    let next = manager
        .update(
            NetworkInput {
                version: 2,
                enabled: true,
                hostname: "127.0.0.1".into(),
                port,
            },
            router.clone(),
        )
        .await
        .unwrap();
    assert_eq!(next.version, 3);
    manager.shutdown().await;
    let restored = NetworkManager::open(file, "fictional.sqlite".into(), 8787).unwrap();
    assert_eq!(restored.status().await.version, 3);
    assert_eq!(restored.instance_id(), profile.instance_id);
    let restored_router =
        app(AppState::new(db::open(":memory:").unwrap(), true).with_network(restored.clone()));
    restored.start_saved(restored_router).await;
    assert!(
        restored.status().await.active,
        "Saved settings reactivate HTTPS after restart"
    );
    let resumed: Value = client
        .get(format!("{}/api/health", profile.url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(resumed["instance_id"], profile.instance_id);
    let available = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = available.local_addr().unwrap().port();
    drop(available);
    let router =
        app(AppState::new(db::open(":memory:").unwrap(), true).with_network(restored.clone()));
    let updated = restored
        .update(
            NetworkInput {
                version: 3,
                enabled: true,
                hostname: "localhost".into(),
                port,
            },
            router,
        )
        .await
        .unwrap();
    assert_ne!(updated.profile.unwrap().fingerprint, profile.fingerprint);
    restored.shutdown().await;
}
#[test]
fn invalid_hostnames_and_corrupt_settings_fail_closed() {
    for host in [
        "",
        "https://pc:8443",
        "pc/path",
        "0.0.0.0",
        "224.0.0.1",
        "-pc",
        "pc..local",
    ] {
        assert!(vpn_server::network::valid_hostname(host).is_err(), "{host}");
    }
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("broken.json");
    std::fs::write(&file, b"broken").unwrap();
    assert!(NetworkManager::open(file.clone(), "test.sqlite".into(), 8787).is_err());
    assert_eq!(std::fs::read(file).unwrap(), b"broken");
}
