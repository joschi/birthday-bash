use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use tempfile::TempDir;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

use birthday_bash::{
    AppConfig, StubPoseDetector, build_app, detect_join_url, resolve_startup_pin,
};

#[tokio::test]
async fn routes_serve_embedded_spa_html() {
    let dir = TempDir::new().expect("temp dir");
    let config = AppConfig {
        data_dir: dir.path().to_path_buf(),
        join_url: "http://127.0.0.1:8080/join".to_string(),
        host_pin: Some("1234".to_string()),
    };
    let app = build_app(config, Arc::new(StubPoseDetector::default()))
        .await
        .expect("app builds");

    for path in ["/", "/join", "/stage", "/host"] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .expect("request succeeds");

        assert_eq!(response.status(), StatusCode::OK, "path {path}");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let html = String::from_utf8_lossy(&body);
        assert!(html.contains("<div id=\"app\">"), "missing app root on {path}");
    }
}

#[tokio::test]
async fn room_state_initializes_and_survives_restart() {
    let dir = TempDir::new().expect("temp dir");
    let config = AppConfig {
        data_dir: dir.path().to_path_buf(),
        join_url: "http://192.168.1.42:8080/join".to_string(),
        host_pin: Some("4321".to_string()),
    };

    let app1 = build_app(config.clone(), Arc::new(StubPoseDetector::default()))
        .await
        .expect("app1 builds");
    let res1 = app1
        .oneshot(Request::builder().uri("/api/room").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res1.status(), StatusCode::OK);
    let json1: serde_json::Value =
        serde_json::from_slice(&res1.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(json1["show_mode"], "dance_party");
    assert_eq!(json1["show_qr"], true);
    assert_eq!(json1["show_nameplates"], true);
    assert_eq!(json1["join_url"], "http://192.168.1.42:8080/join");
    assert_eq!(json1["pin_required"], true);
    assert_eq!(json1["active_stage_count"], 0);

    let app2 = build_app(config, Arc::new(StubPoseDetector::default()))
        .await
        .expect("app2 restarts on same data_dir");
    let res2 = app2
        .oneshot(Request::builder().uri("/api/room").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res2.status(), StatusCode::OK);
    let json2: serde_json::Value =
        serde_json::from_slice(&res2.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(json1, json2);
}

#[tokio::test]
async fn qr_svg_endpoint_returns_valid_svg() {
    let dir = TempDir::new().expect("temp dir");
    let config = AppConfig {
        data_dir: dir.path().to_path_buf(),
        join_url: "http://192.168.1.42:8080/join".to_string(),
        host_pin: None,
    };
    let app = build_app(config, Arc::new(StubPoseDetector::default()))
        .await
        .unwrap();

    let res = app
        .oneshot(Request::builder().uri("/api/qr.svg").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers().get(axum::http::header::CONTENT_TYPE).unwrap(),
        "image/svg+xml"
    );
    let svg = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec())
        .expect("utf8 svg");
    assert!(svg.contains("<svg"), "expected <svg tag");
    assert!(svg.contains("</svg>"), "expected closing </svg> tag");
}

#[test]
fn startup_helpers_produce_valid_pin_and_join_url() {
    let pin = resolve_startup_pin(false).expect("pin enabled");
    assert_eq!(pin.len(), 4);
    assert!(pin.chars().all(|c| c.is_ascii_digit()));

    assert_eq!(resolve_startup_pin(true), None);

    let url = detect_join_url(8080);
    assert!(url.starts_with("http://"));
    assert!(url.ends_with(":8080/join"));
}

#[tokio::test]
async fn websocket_sends_initial_room_state_on_connect() {
    let dir = TempDir::new().expect("temp dir");
    let config = AppConfig {
        data_dir: dir.path().to_path_buf(),
        join_url: "http://192.168.1.42:8080/join".to_string(),
        host_pin: Some("1111".to_string()),
    };
    let app = build_app(config, Arc::new(StubPoseDetector::default()))
        .await
        .unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .expect("ws connects");

    let msg = ws
        .next()
        .await
        .expect("initial message")
        .expect("valid ws frame");
    let Message::Text(text) = msg else {
        panic!("expected text frame, got {msg:?}");
    };
    let payload: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(payload["type"], "room_state");
    assert_eq!(payload["room"]["show_mode"], "dance_party");
    assert_eq!(payload["room"]["show_qr"], true);
    assert_eq!(payload["room"]["join_url"], "http://192.168.1.42:8080/join");

    server.abort();
}



