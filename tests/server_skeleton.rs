use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use tempfile::TempDir;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

use birthday_bash::{AppConfig, StubPoseDetector, build_app, detect_join_url, resolve_startup_pin};

async fn build_test_app(data_dir: &Path, join_url: &str, host_pin: Option<&str>) -> Router {
    let config = AppConfig {
        data_dir: data_dir.to_path_buf(),
        join_url: join_url.to_string(),
        host_pin: host_pin.map(str::to_string),
    };
    build_app(config, Arc::new(StubPoseDetector))
        .await
        .expect("app builds")
}

#[tokio::test]
async fn routes_serve_embedded_spa_html() {
    let dir = TempDir::new().expect("temp dir");
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", Some("1234")).await;

    for path in ["/", "/join", "/stage", "/host"] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .expect("request succeeds");

        assert_eq!(response.status(), StatusCode::OK, "path {path}");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let html = String::from_utf8_lossy(&body);
        assert!(
            html.contains("<div id=\"app\">"),
            "missing app root on {path}"
        );
    }
}

#[tokio::test]
async fn room_state_initializes_and_survives_restart() {
    let dir = TempDir::new().expect("temp dir");
    let app1 = build_test_app(dir.path(), "http://192.168.1.42:8080/join", Some("4321")).await;
    let res1 = app1
        .oneshot(
            Request::builder()
                .uri("/api/room")
                .body(Body::empty())
                .unwrap(),
        )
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

    let app2 = build_test_app(dir.path(), "http://192.168.1.42:8080/join", Some("4321")).await;
    let res2 = app2
        .oneshot(
            Request::builder()
                .uri("/api/room")
                .body(Body::empty())
                .unwrap(),
        )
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
    let app = build_test_app(dir.path(), "http://192.168.1.42:8080/join", None).await;

    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/qr.svg")
                .body(Body::empty())
                .unwrap(),
        )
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
fn startup_helpers_produce_valid_pin_and_ipv4_join_url() {
    let pin = resolve_startup_pin(false).expect("pin enabled");
    assert_eq!(pin.len(), 4);
    assert!(pin.chars().all(|c| c.is_ascii_digit()));

    assert_eq!(resolve_startup_pin(true), None);

    let url = detect_join_url(8080);
    let host = url
        .strip_prefix("http://")
        .and_then(|s| s.strip_suffix(":8080/join"))
        .expect("http://<ipv4>:8080/join format");
    assert!(
        host.parse::<Ipv4Addr>().is_ok(),
        "expected IPv4 host, got {host}"
    );
}

#[tokio::test]
async fn websocket_sends_initial_room_state_on_connect() {
    let dir = TempDir::new().expect("temp dir");
    let app = build_test_app(dir.path(), "http://192.168.1.42:8080/join", Some("1111")).await;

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

fn upload_drawing(app: Router, drawing: &[u8]) -> impl Future<Output = axum::response::Response> {
    upload_drawing_to(app, "/api/characters", drawing)
}

fn upload_drawing_to(
    app: Router,
    path: &str,
    drawing: &[u8],
) -> impl Future<Output = axum::response::Response> {
    let request = drawing_upload(path, drawing);
    async move { app.oneshot(request).await.unwrap() }
}

fn drawing_upload(path: &str, drawing: &[u8]) -> Request<Body> {
    let mut body = b"--drawing\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nDancing Cake\r\n--drawing\r\nContent-Disposition: form-data; name=\"drawing\"; filename=\"drawing.png\"\r\nContent-Type: image/png\r\n\r\n".to_vec();
    body.extend_from_slice(drawing);
    body.extend_from_slice(b"\r\n--drawing--\r\n");
    Request::post(path)
        .header("host", "localhost")
        .header("content-type", "multipart/form-data; boundary=drawing")
        .body(Body::from(body))
        .unwrap()
}

async fn post_json(app: Router, path: &str, body: serde_json::Value) -> axum::response::Response {
    app.oneshot(
        Request::post(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
    .unwrap()
}

async fn json_body(response: axum::response::Response) -> serde_json::Value {
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

#[tokio::test]
async fn winged_rig_fits_spread_wings_and_lowered_flippers() {
    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;

    for (drawing, wings) in [
        (
            include_bytes!("fixtures/animal-rig/bird.png").as_slice(),
            [
                [110.0, 99.0],
                [74.0, 91.0],
                [32.0, 116.0],
                [146.0, 99.0],
                [182.0, 91.0],
                [224.0, 116.0],
            ],
        ),
        (
            include_bytes!("fixtures/animal-rig/penguin.png").as_slice(),
            [
                [104.0, 103.0],
                [80.0, 132.0],
                [60.0, 166.0],
                [152.0, 103.0],
                [176.0, 132.0],
                [196.0, 166.0],
            ],
        ),
    ] {
        let response = upload_drawing_to(app.clone(), "/api/previews", drawing).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let id = json_body(response).await["id"].as_str().unwrap().to_owned();
        let response = post_json(
            app.clone(),
            &format!("/api/previews/{id}"),
            serde_json::json!({"rig_type": "winged", "update_character": false}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let preview = json_body(response).await;
        assert_eq!(preview["rig_type"], "winged");
        assert_eq!(preview["uncertain_joints"], serde_json::json!([]));
        let names = [
            "left_wing_root",
            "left_wing_elbow",
            "left_wing_tip",
            "right_wing_root",
            "right_wing_elbow",
            "right_wing_tip",
            "left_leg_root",
            "left_leg_knee",
            "left_leg_foot",
            "right_leg_root",
            "right_leg_knee",
            "right_leg_foot",
            "torso",
            "head",
        ];
        let body = [
            [115.0, 167.0],
            [113.0, 194.0],
            [108.0, 218.0],
            [141.0, 167.0],
            [143.0, 194.0],
            [148.0, 218.0],
            [128.0, 133.0],
            [128.0, 60.0],
        ];
        for (name, [x, y]) in names.into_iter().zip(wings.into_iter().chain(body)) {
            let bone = preview["bones"]
                .as_array()
                .unwrap()
                .iter()
                .find(|bone| bone["name"] == name)
                .unwrap();
            let placed = |axis: usize| {
                bone["position"][axis].as_f64().unwrap() + preview["origin"][axis].as_f64().unwrap()
            };
            assert!(
                (placed(0) - x).hypot(placed(1) - y) <= 14.0,
                "{name}: {bone}"
            );
        }
    }
}

#[tokio::test]
async fn winged_rig_marks_the_hidden_wing() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let mut drawing = image::load_from_memory(include_bytes!("fixtures/animal-rig/bird.png"))
        .unwrap()
        .to_luma8();
    for (x, _, pixel) in drawing.enumerate_pixels_mut() {
        if x < 97 {
            *pixel = image::Luma([250]);
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    drawing
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let response = upload_drawing_to(app.clone(), "/api/previews", bytes.get_ref()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let initial = json_body(response).await;
    let draft = format!("/api/previews/{}", initial["id"].as_str().unwrap());
    let response = post_json(
        app,
        &draft,
        json!({"rig_type": "winged", "update_character": false}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let preview = json_body(response).await;
    assert_eq!(preview["rig_type"], "winged");
    assert_eq!(
        preview["uncertain_joints"],
        json!(["left_wing_root", "left_wing_elbow", "left_wing_tip"])
    );
}

#[tokio::test]
async fn separated_ink_at_a_wing_tip_marks_the_joint_for_review() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let mut drawing = image::load_from_memory(include_bytes!("fixtures/animal-rig/bird.png"))
        .unwrap()
        .to_luma8();
    for (x, y, pixel) in drawing.enumerate_pixels_mut() {
        if ((27..=60).contains(&x) && (148..=153).contains(&y))
            || ((55..=60).contains(&x) && (100..=153).contains(&y))
        {
            *pixel = image::Luma([0]);
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    drawing
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let initial =
        json_body(upload_drawing_to(app.clone(), "/api/previews", bytes.get_ref()).await).await;
    let draft = format!("/api/previews/{}", initial["id"].as_str().unwrap());
    let response = post_json(
        app.clone(),
        &draft,
        json!({"rig_type": "winged", "update_character": false}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let preview = json_body(response).await;
    assert_eq!(preview["uncertain_joints"], json!(["left_wing_tip"]));
    let tip = preview["bones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|bone| bone["name"] == "left_wing_tip")
        .unwrap();
    let [x, y]: [f64; 2] = serde_json::from_value(tip["position"].clone()).unwrap();
    let texture = get(app, preview["texture_url"].as_str().unwrap()).await;
    let cutout = image::load_from_memory(&texture).unwrap().to_rgba8();
    assert!(cutout.get_pixel(x.round() as u32, y.round() as u32)[3] > 0);
}

#[tokio::test]
async fn touching_flipper_marks_affected_joints_and_keeps_mesh_layers_separate() {
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};

    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let response = upload_drawing_to(
        app.clone(),
        "/api/previews",
        include_bytes!("fixtures/animal-rig/penguin-touching.png"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let initial = json_body(response).await;
    let draft = format!("/api/previews/{}", initial["id"].as_str().unwrap());
    let response = post_json(
        app.clone(),
        &draft,
        json!({"rig_type": "winged", "update_character": false}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let preview = json_body(response).await;
    assert_eq!(preview["rig_type"], "winged");
    assert_eq!(
        preview["uncertain_joints"],
        json!(["left_wing_elbow", "left_wing_tip", "left_leg_knee"])
    );

    let response = post_json(
        app.clone(),
        &draft,
        json!({"rig_type": "winged", "update_character": false, "nudged_joints": {"left_wing_tip": [60,166]}}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let nudged = json_body(response).await;
    assert_eq!(
        nudged["uncertain_joints"],
        json!(["left_wing_elbow", "left_leg_knee"])
    );
    let tip = nudged["bones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|bone| bone["name"] == "left_wing_tip")
        .unwrap();
    for (axis, expected) in [(0, 60), (1, 166)] {
        assert_eq!(
            tip["position"][axis].as_f64().unwrap() + nudged["origin"][axis].as_f64().unwrap(),
            f64::from(expected)
        );
    }

    let response = post_json(
        app.clone(), &format!("{draft}/commit"),
        json!({"revision": nudged["revision"], "submission": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "name": "Penguin"}),
    ).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let saved = json_body(response).await;
    assert_eq!(saved["rig_type"], "winged");
    let rig: serde_json::Value =
        serde_json::from_slice(&get(app.clone(), saved["rig_url"].as_str().unwrap()).await)
            .unwrap();
    let mut layers: BTreeMap<u64, BTreeSet<&str>> = BTreeMap::new();
    let mesh = &rig["mesh"];
    for (triangle, layer) in mesh["triangles"]
        .as_array()
        .unwrap()
        .iter()
        .zip(mesh["layers"].as_array().unwrap())
    {
        for vertex in triangle.as_array().unwrap() {
            for joint in mesh["skin"][vertex.as_u64().unwrap() as usize]["joints"]
                .as_array()
                .unwrap()
            {
                let name = rig["bones"][joint.as_u64().unwrap() as usize]["name"]
                    .as_str()
                    .unwrap();
                let limb = name.rsplit_once('_').map_or("body", |(limb, _)| limb);
                layers
                    .entry(layer.as_u64().unwrap())
                    .or_default()
                    .insert(limb);
            }
        }
    }
    assert!(layers.values().all(|limbs| limbs.len() == 1), "{layers:?}");
    assert_eq!(
        layers.values().flatten().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from(["body", "left_wing", "right_wing", "left_leg", "right_leg"]),
    );

    let response = post_json(app.clone(), &draft, json!({"rig_type": "wobble"})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let wobble = json_body(response).await;
    assert_eq!(wobble["uncertain_joints"], json!([]));
    let response = post_json(
        app, &format!("{draft}/commit"),
        json!({"revision": wobble["revision"], "submission": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "name": "Wobble Penguin"}),
    ).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(json_body(response).await["rig_type"], "wobble");
}

#[tokio::test]
async fn preview_reprocesses_cached_drawing_and_commits_each_submission_once() {
    use image::{GrayImage, ImageFormat, Luma};
    use serde_json::json;

    let drawing = GrayImage::from_fn(160, 120, |x, y| {
        let level = match (x, y) {
            (30..=69, 25..=95) => 0,
            (70..=89, 55..=59) => 150,
            _ => 255,
        };
        Luma([level])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    drawing.write_to(&mut bytes, ImageFormat::Png).unwrap();
    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, None).await;
    let response = upload_drawing_to(app.clone(), "/api/previews", bytes.get_ref()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let initial = json_body(response).await;
    let initial_png = get(app.clone(), initial["texture_url"].as_str().unwrap()).await;
    let initial_cutout = image::load_from_memory(&initial_png).unwrap();
    let draft_path = format!("/api/previews/{}", initial["id"].as_str().unwrap());
    let commit_path = format!("{draft_path}/commit");
    drop(app);

    let app = build_test_app(dir.path(), join_url, None).await;
    let response = post_json(app.clone(), &draft_path, json!({ "threshold_offset": 30 })).await;
    assert_eq!(response.status(), StatusCode::OK);
    let preview = json_body(response).await;
    let preview_png = get(app.clone(), preview["texture_url"].as_str().unwrap()).await;
    let preview_cutout = image::load_from_memory(&preview_png).unwrap();
    assert!(preview_cutout.width() > initial_cutout.width() + 10);
    let room: serde_json::Value =
        serde_json::from_slice(&get(app.clone(), "/api/room").await).unwrap();
    assert_eq!(room["characters"], json!([]));

    let submission = json!({
        "revision": preview["revision"],
        "submission": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "name": "Paper Figure",
    });
    let (first, retry) = tokio::join!(
        post_json(app.clone(), &commit_path, submission.clone()),
        post_json(app.clone(), &commit_path, submission)
    );
    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(retry.status(), StatusCode::CREATED);
    let saved = json_body(first).await;
    assert_eq!(saved, json_body(retry).await);
    let room: serde_json::Value =
        serde_json::from_slice(&get(app.clone(), "/api/room").await).unwrap();
    assert_eq!(room["active_stage_count"], 1);
    assert!(room["characters"][0].get("edit_key").is_none());
    assert_eq!(
        get(app.clone(), saved["texture_url"].as_str().unwrap()).await,
        preview_png
    );

    let rejected = post_json(
        app.clone(),
        &commit_path,
        json!({
            "revision": initial["revision"],
            "submission": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "name": "Other Character",
            "target": { "id": saved["id"], "edit_key": "wrong" },
        }),
    )
    .await;
    assert_eq!(rejected.status(), StatusCode::NOT_FOUND);
    let after: serde_json::Value =
        serde_json::from_slice(&get(app.clone(), "/api/room").await).unwrap();
    assert_eq!(after, room);

    let asset_url = saved["texture_url"].as_str().unwrap();
    let replaced = post_json(
        app,
        &commit_path,
        json!({
            "revision": initial["revision"],
            "submission": "cccccccccccccccccccccccccccccccc",
            "name": "Changed Figure",
            "target": { "id": saved["id"], "edit_key": saved["edit_key"] },
        }),
    )
    .await;
    assert_eq!(replaced.status(), StatusCode::CREATED);
    let replacement = json_body(replaced).await;
    let expired = std::fs::FileTimes::new()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 60 * 60));
    for path in [
        dir.path()
            .join(asset_url.trim_start_matches('/'))
            .parent()
            .unwrap()
            .to_path_buf(),
        dir.path()
            .join("previews")
            .join(initial["id"].as_str().unwrap()),
    ] {
        std::fs::File::open(path)
            .unwrap()
            .set_times(expired)
            .unwrap();
    }

    let app = build_test_app(dir.path(), join_url, None).await;
    for url in [asset_url, initial["texture_url"].as_str().unwrap()] {
        let response = app
            .clone()
            .oneshot(Request::get(url).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    let room: serde_json::Value =
        serde_json::from_slice(&get(app.clone(), "/api/room").await).unwrap();
    assert_eq!(room["characters"][0]["id"], saved["id"]);
    assert_eq!(room["characters"][0]["slot"], saved["slot"]);
    assert_eq!(room["characters"][0]["name"], "Changed Figure");
    assert_eq!(
        get(app, replacement["texture_url"].as_str().unwrap()).await,
        initial_png
    );
}

#[tokio::test]
async fn shadowed_drawing_joins_stage_and_survives_restart() {
    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, None).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, app.clone()).into_future());

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .unwrap();
    ws.next().await.unwrap().unwrap();

    let drawing = shadowed_paper(true);
    let response = upload_drawing(app, &drawing).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let character: serde_json::Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(character["name"], "Dancing Cake");
    assert_eq!(character["slot"], 0);
    assert_eq!(character["rig_type"], "wobble");

    let message = tokio::time::timeout(std::time::Duration::from_secs(2), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let event: serde_json::Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
    assert_eq!(event["room"]["active_stage_count"], 1);
    assert_eq!(event["room"]["characters"][0], character);

    ws.close(None).await.unwrap();
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());

    let restarted = build_test_app(dir.path(), join_url, None).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, restarted.clone()).into_future());
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .unwrap();
    let message = tokio::time::timeout(std::time::Duration::from_secs(2), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let initial: serde_json::Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
    assert_eq!(initial, event);
    ws.close(None).await.unwrap();
    server.abort();

    let rig = get(restarted.clone(), character["rig_url"].as_str().unwrap()).await;
    let rig: serde_json::Value = serde_json::from_slice(&rig).unwrap();
    assert_eq!(rig["bones"][0]["name"], "root");
    assert_eq!(rig["bones"][1]["name"], "torso");
    assert_eq!(rig["bones"][2]["name"], "head");
    assert!(!rig["mesh"]["triangles"].as_array().unwrap().is_empty());

    assert_eq!(
        get(
            restarted.clone(),
            character["drawing_url"].as_str().unwrap()
        )
        .await,
        drawing
    );
    let png = get(restarted, character["texture_url"].as_str().unwrap()).await;
    let cutout = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(
        cutout.get_pixel(cutout.width() / 2, cutout.height() / 2).0[3],
        255
    );
    assert_eq!(cutout.get_pixel(0, 0).0[3], 0);
    let vertices = rig["mesh"]["vertices"].as_array().unwrap();
    let twice_mesh_area: f64 = rig["mesh"]["triangles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|triangle| {
            let corners: Vec<_> = triangle
                .as_array()
                .unwrap()
                .iter()
                .map(|index| {
                    let vertex = &vertices[index.as_u64().unwrap() as usize];
                    (vertex[0].as_f64().unwrap(), vertex[1].as_f64().unwrap())
                })
                .collect();
            let [(ax, ay), (bx, by), (cx, cy)] = corners[..] else {
                panic!("Each mesh face must have three vertices");
            };
            ((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)).abs()
        })
        .sum();
    let opaque = cutout.pixels().filter(|pixel| pixel[3] == 255).count();
    assert_eq!(twice_mesh_area, 2.0 * opaque as f64);
}

async fn get(app: Router, path: &str) -> Vec<u8> {
    let response = app
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
}

fn shadowed_paper(with_drawing: bool) -> Vec<u8> {
    let paper = image::GrayImage::from_fn(320, 240, |x, y| {
        let radius = (i64::from(x) - 160).pow(2) + (i64::from(y) - 120).pow(2);
        let shade = if x < 160 { 150 } else { 240 };
        image::Luma([if with_drawing && (3_600..4_900).contains(&radius) {
            shade / 5
        } else {
            shade
        }])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    paper.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[tokio::test]
async fn blank_or_unreadable_drawing_returns_a_retry_message() {
    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let partial_shadow = image::GrayImage::from_fn(320, 240, |x, y| {
        image::Luma([if (75..245).contains(&x) && (100..114).contains(&y) {
            120
        } else {
            240
        }])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    partial_shadow
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    for drawing in [
        shadowed_paper(false),
        bytes.into_inner(),
        b"unreadable drawing".to_vec(),
    ] {
        let response = upload_drawing(app.clone(), &drawing).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert!(String::from_utf8_lossy(&body).contains("Try again"));
    }
    let room: serde_json::Value = serde_json::from_slice(&get(app, "/api/room").await).unwrap();
    assert_eq!(room["active_stage_count"], 0);
}

#[tokio::test]
async fn a_solid_figure_on_shadowed_paper_joins_stage() {
    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let paper = image::GrayImage::from_fn(320, 240, |x, y| {
        let light = if x < 160 { 150 } else { 240 };
        image::Luma([if (100..220).contains(&x) && (65..175).contains(&y) {
            light / 5
        } else {
            light
        }])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    paper.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let response = upload_drawing(app.clone(), bytes.get_ref()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let character: serde_json::Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let png = get(app, character["texture_url"].as_str().unwrap()).await;
    let cutout = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(cutout.width() >= 120 && cutout.height() >= 110);
    assert_eq!(
        cutout.get_pixel(cutout.width() / 2, cutout.height() / 2).0[3],
        255
    );
}

#[tokio::test]
#[ignore = "requires a locally trained pose model"]
async fn real_model_fits_the_torso_and_limbs_in_new_previews() -> anyhow::Result<()> {
    let model = std::env::var_os("BIRTHDAY_BASH_POSE_MODEL")
        .unwrap_or_else(|| "assets/drawn_humanoid_pose.onnx".into());
    let detector = Arc::new(birthday_bash::OrtPoseDetector::load(model)?);
    let dir = TempDir::new()?;
    let app = build_app(
        AppConfig {
            data_dir: dir.path().to_path_buf(),
            join_url: "http://127.0.0.1:8080/join".into(),
            host_pin: None,
        },
        detector,
    )
    .await?;
    let stick = include_bytes!("../.scratch/birthday-bash/evidence/stick-figure-dance/drawing.jpg");
    for (name, drawing) in [
        ("upright", &include_bytes!("fixtures/pose/upright.jpg")[..]),
        ("stick figure", &stick[..]),
    ] {
        let response =
            upload_drawing_to(app.clone(), "/api/previews?update_character=false", drawing).await;
        assert_eq!(response.status(), StatusCode::CREATED, "{name}");
        let preview = json_body(response).await;
        assert_eq!(preview["rig_type"], "humanoid", "{name}");
        let texture = get(app.clone(), preview["texture_url"].as_str().unwrap()).await;
        let texture = image::load_from_memory(&texture)?.to_rgba8();
        let bones = preview["bones"].as_array().unwrap();
        for index in [5, 6, 9, 10, 11, 12, 15, 16] {
            let bone = &bones[index];
            let [x, y]: [f64; 2] = serde_json::from_value(bone["position"].clone())?;
            let [x, y] = [x.round() as u32, y.round() as u32];
            assert!(
                texture
                    .get_pixel_checked(x, y)
                    .is_some_and(|pixel| pixel[3] != 0),
                "{name}: {} at ({x}, {y}) is outside the cutout",
                bone["name"]
            );
        }
        let position = |index: usize| bones[index]["position"][0].as_f64().unwrap();
        if name == "stick figure" {
            let max_spacing = f64::from(texture.width()) * 0.1;
            assert!(
                (position(5) - position(6)).abs() <= max_spacing,
                "{bones:?}"
            );
            assert!((position(11) - position(12)).abs() <= max_spacing);
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires a locally trained pose model"]
async fn real_model_selects_the_rig_for_uploaded_drawings() -> anyhow::Result<()> {
    let model = std::env::var_os("BIRTHDAY_BASH_POSE_MODEL")
        .unwrap_or_else(|| "assets/drawn_humanoid_pose.onnx".into());
    let detector = Arc::new(birthday_bash::OrtPoseDetector::load(model)?);
    let dir = TempDir::new()?;
    let app = build_app(
        AppConfig {
            data_dir: dir.path().to_path_buf(),
            join_url: "http://127.0.0.1:8080/join".into(),
            host_pin: None,
        },
        detector,
    )
    .await?;
    let upright = image::open("tests/fixtures/pose/upright.jpg")?.into_rgb8();
    let mut shadowed = upright.clone();
    let midpoint = shadowed.width() / 2;
    for (x, _, pixel) in shadowed.enumerate_pixels_mut() {
        if x < midpoint {
            pixel.0 = pixel.0.map(|channel| (u16::from(channel) * 3 / 5) as u8);
        }
    }
    for (fixture, drawing, expected, joints) in [
        ("upright", upright.clone(), "humanoid", 17),
        ("shadowed", shadowed, "humanoid", 17),
        (
            "rotated",
            image::imageops::rotate90(&upright),
            "humanoid",
            17,
        ),
        (
            "cake",
            image::open("tests/fixtures/pose/non-humanoid.png")?.into_rgb8(),
            "wobble",
            3,
        ),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        drawing.write_to(&mut bytes, image::ImageFormat::Png)?;
        let response = upload_drawing(app.clone(), bytes.get_ref()).await;
        assert_eq!(response.status(), StatusCode::CREATED, "{fixture}");
        let character: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
        assert_eq!(character["rig_type"], expected, "{fixture}");
        let rig = get(app.clone(), character["rig_url"].as_str().unwrap()).await;
        let rig: serde_json::Value = serde_json::from_slice(&rig)?;
        assert_eq!(rig["bones"].as_array().unwrap().len(), joints, "{fixture}");
        if expected == "humanoid" {
            assert_limb_layers(&rig, fixture);
        }
    }
    Ok(())
}

fn assert_limb_layers(rig: &serde_json::Value, fixture: &str) {
    let mesh = &rig["mesh"];
    let skin = mesh["skin"].as_array().unwrap();
    assert_eq!(mesh["vertices"].as_array().unwrap().len(), skin.len());
    for vertex in skin {
        let weights = vertex["weights"].as_array().unwrap();
        assert!((1..=4).contains(&weights.len()));
        let weights: Vec<f64> = weights
            .iter()
            .map(|value| value.as_f64().unwrap())
            .collect();
        assert!(weights.iter().all(|weight| (0.0..=1.0).contains(weight)));
        assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        let indices = vertex["joints"].as_array().unwrap();
        assert_eq!(indices.len(), weights.len());
        assert!(indices.iter().all(|joint| joint.as_u64().unwrap() < 17));
    }
    let layers = mesh["layers"].as_array().unwrap();
    let triangles = mesh["triangles"].as_array().unwrap();
    assert_eq!(triangles.len(), layers.len());
    assert!(layers.iter().any(|layer| layer != &layers[0]));
    let mut vertex_layers = vec![None; skin.len()];
    for (triangle, layer) in triangles.iter().zip(layers) {
        for vertex in triangle.as_array().unwrap() {
            let vertex = vertex.as_u64().unwrap() as usize;
            let previous = vertex_layers[vertex].get_or_insert(layer);
            assert_eq!(*previous, layer, "{fixture}: vertex crosses limb layers");
        }
    }
}

#[tokio::test]
async fn touching_arms_use_separate_limb_layers() -> anyhow::Result<()> {
    use birthday_bash::{BoundingBox, Keypoint, PoseDetection, PoseDetector};

    struct TouchingArms;
    impl PoseDetector for TouchingArms {
        fn detect(&self, _: &image::RgbImage) -> anyhow::Result<Option<PoseDetection>> {
            let joints = [
                [160., 72.],
                [169., 65.],
                [151., 65.],
                [181., 71.],
                [139., 71.],
                [189., 107.],
                [131., 107.],
                [224., 151.],
                [96., 151.],
                [162., 152.],
                [158., 152.],
                [177., 189.],
                [143., 189.],
                [180., 224.],
                [140., 224.],
                [184., 261.],
                [136., 261.],
            ];
            Ok(Some(PoseDetection {
                bounds: BoundingBox {
                    left: 87.,
                    top: 54.,
                    right: 233.,
                    bottom: 268.,
                },
                confidence: 0.9,
                keypoints: joints.map(|[x, y]| Keypoint {
                    x,
                    y,
                    confidence: 0.9,
                }),
            }))
        }
    }

    let dir = TempDir::new()?;
    let app = build_app(
        AppConfig {
            data_dir: dir.path().to_path_buf(),
            join_url: "http://127.0.0.1:8080/join".into(),
            host_pin: None,
        },
        Arc::new(TouchingArms),
    )
    .await?;
    let drawing = image::GrayImage::from_fn(320, 320, |x, y| {
        let head = (133..188).contains(&x) && (54..104).contains(&y);
        let torso = (126..195).contains(&x) && (97..202).contains(&y);
        let shoulders = (88..233).contains(&x) && (100..116).contains(&y);
        let arms =
            [(88..105), (216..233)].iter().any(|arm| arm.contains(&x)) && (100..160).contains(&y);
        let touching_hands = (88..233).contains(&x) && (144..161).contains(&y);
        let legs =
            [(128..151), (171..193)].iter().any(|leg| leg.contains(&x)) && (187..268).contains(&y);
        image::Luma([
            if head || torso || shoulders || arms || touching_hands || legs {
                20
            } else {
                250
            },
        ])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    drawing.write_to(&mut bytes, image::ImageFormat::Png)?;
    let response = upload_drawing(app.clone(), bytes.get_ref()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let character: serde_json::Value =
        serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
    assert_eq!(character["rig_type"], "humanoid");
    let rig = get(app, character["rig_url"].as_str().unwrap()).await;
    let rig: serde_json::Value = serde_json::from_slice(&rig)?;
    assert_limb_layers(&rig, "touching arms");

    let mesh = &rig["mesh"];
    let layers = mesh["layers"].as_array().unwrap();
    let triangles = mesh["triangles"].as_array().unwrap();
    let skin = mesh["skin"].as_array().unwrap();
    let bones = rig["bones"].as_array().unwrap();
    for (layer, side) in [(0, "right"), (5, "left")] {
        assert!(layers.iter().any(|value| *value == layer));
        let arm = [
            format!("{side}_shoulder"),
            format!("{side}_elbow"),
            format!("{side}_wrist"),
        ];
        for (face, _) in triangles
            .iter()
            .zip(layers)
            .filter(|(_, depth)| **depth == layer)
        {
            for vertex in face.as_array().unwrap() {
                let skin = &skin[vertex.as_u64().unwrap() as usize];
                for (joint, weight) in skin["joints"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(skin["weights"].as_array().unwrap())
                {
                    if weight.as_f64().unwrap() > 0.0 {
                        let name = bones[joint.as_u64().unwrap() as usize]["name"]
                            .as_str()
                            .unwrap();
                        assert!(
                            arm.iter().any(|part| part == name),
                            "{side} arm uses {name}"
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn new_previews_mark_weak_limb_joints_and_replacements_keep_the_old_fit() -> anyhow::Result<()>
{
    use birthday_bash::{BoundingBox, Keypoint, PoseDetection, PoseDetector};

    struct LowConfidencePose;
    impl PoseDetector for LowConfidencePose {
        fn detect(&self, drawing: &image::RgbImage) -> anyhow::Result<Option<PoseDetection>> {
            let (width, height) = (drawing.width() as f32, drawing.height() as f32);
            Ok(Some(PoseDetection {
                bounds: BoundingBox {
                    left: width * 0.25,
                    top: height * 0.25,
                    right: width * 0.75,
                    bottom: height * 0.75,
                },
                confidence: 0.9,
                keypoints: std::array::from_fn(|index| Keypoint {
                    x: width / 2.0,
                    y: match index {
                        0..=4 => height * 0.25,
                        5 | 6 => height * 0.375,
                        _ => height * 0.6,
                    },
                    confidence: match index {
                        0..=6 | 11 | 12 => 0.9,
                        _ => 0.2,
                    },
                }),
            }))
        }
    }

    let dir = TempDir::new()?;
    let app = build_app(
        AppConfig {
            data_dir: dir.path().to_path_buf(),
            join_url: "http://127.0.0.1:8080/join".into(),
            host_pin: None,
        },
        Arc::new(LowConfidencePose),
    )
    .await?;
    let response = upload_drawing(app.clone(), &shadowed_paper(true)).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let character: serde_json::Value =
        serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
    assert_eq!(character["rig_type"], "wobble");

    let mut figure = image::GrayImage::from_pixel(320, 240, image::Luma([255]));
    use imageproc::drawing::{draw_filled_circle_mut, draw_filled_rect_mut, draw_line_segment_mut};
    draw_filled_circle_mut(&mut figure, (160, 60), 21, image::Luma([0]));
    draw_filled_rect_mut(
        &mut figure,
        imageproc::rect::Rect::at(155, 70).of_size(10, 78),
        image::Luma([0]),
    );
    for offset in -2..=2 {
        let x = (160 + offset) as f32;
        draw_line_segment_mut(&mut figure, (x, 90.0), (105.0, 115.0), image::Luma([0]));
        draw_line_segment_mut(&mut figure, (x, 90.0), (215.0, 115.0), image::Luma([0]));
        draw_line_segment_mut(&mut figure, (x, 144.0), (125.0, 198.0), image::Luma([0]));
        draw_line_segment_mut(&mut figure, (x, 144.0), (195.0, 198.0), image::Luma([0]));
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    figure.write_to(&mut bytes, image::ImageFormat::Png)?;
    let older_page = upload_drawing_to(app.clone(), "/api/previews", bytes.get_ref()).await;
    assert_eq!(older_page.status(), StatusCode::CREATED);
    let older_page = json_body(older_page).await;
    assert_eq!(older_page["rig_type"], "wobble");
    let older_draft = format!("/api/previews/{}", older_page["id"].as_str().unwrap());
    let older_revision = post_json(app.clone(), &older_draft, serde_json::json!({})).await;
    assert_eq!(older_revision.status(), StatusCode::OK);
    let older_revision = json_body(older_revision).await;
    assert_eq!(older_revision["rig_type"], "wobble");

    let response = upload_drawing_to(
        app.clone(),
        "/api/previews?update_character=false",
        bytes.get_ref(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let preview = json_body(response).await;
    assert_eq!(preview["rig_type"], "humanoid");
    let uncertain = preview["uncertain_joints"].as_array().unwrap();
    assert!(uncertain.contains(&serde_json::json!("left_wrist")));
    assert!(!uncertain.contains(&serde_json::json!("nose")));

    let draft = format!("/api/previews/{}", preview["id"].as_str().unwrap());
    let origin: [f64; 2] = serde_json::from_value(preview["origin"].clone())?;
    let nudged = post_json(
        app.clone(),
        &draft,
        serde_json::json!({
            "rig_type": "humanoid",
            "update_character": false,
            "nudged_joints": {"left_wrist": [212, 114]},
        }),
    )
    .await;
    assert_eq!(nudged.status(), StatusCode::OK);
    let nudged = json_body(nudged).await;
    assert!(
        !nudged["uncertain_joints"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("left_wrist"))
    );
    let response = post_json(
        app.clone(),
        &format!("{draft}/commit"),
        serde_json::json!({
            "revision": nudged["revision"],
            "submission": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "name": "Corrected Rig",
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let corrected = json_body(response).await;
    let rig = get(app.clone(), corrected["rig_url"].as_str().unwrap()).await;
    let rig: serde_json::Value = serde_json::from_slice(&rig)?;
    assert_eq!(
        rig["bones"][9]["position"],
        serde_json::json!([212.0 - origin[0], 114.0 - origin[1]])
    );

    let saved = post_json(
        app.clone(),
        &format!("{older_draft}/commit"),
        serde_json::json!({
            "revision": older_revision["revision"],
            "submission": "dddddddddddddddddddddddddddddddd",
            "name": "Older Page",
            "target": {"id": corrected["id"], "edit_key": corrected["edit_key"]},
        }),
    )
    .await;
    assert_eq!(saved.status(), StatusCode::CREATED);
    assert_eq!(json_body(saved).await["id"], corrected["id"]);

    let legacy = post_json(
        app.clone(),
        &draft,
        serde_json::json!({"update_character": true}),
    )
    .await;
    assert_eq!(legacy.status(), StatusCode::OK);
    let legacy = json_body(legacy).await;
    assert_eq!(legacy["rig_type"], "wobble");
    assert_eq!(legacy["uncertain_joints"], serde_json::json!([]));
    let response = post_json(
        app.clone(),
        &format!("{draft}/commit"),
        serde_json::json!({
            "revision": legacy["revision"],
            "submission": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "name": "Replacement Rig",
            "target": {"id": corrected["id"], "edit_key": corrected["edit_key"]},
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let replacement = json_body(response).await;
    assert_eq!(replacement["id"], corrected["id"]);
    assert_eq!(replacement["rig_type"], "wobble");
    assert_eq!(
        json_body(
            app.clone()
                .oneshot(Request::get("/api/room").body(Body::empty()).unwrap())
                .await?
        )
        .await["characters"][0]["rig_type"],
        "wobble"
    );

    let response = upload_drawing(app, &shadowed_paper(false)).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    Ok(())
}

#[tokio::test]
async fn host_pin_controls_access_to_the_roster_and_stage_actions() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, Some("0123")).await;
    assert_eq!(
        host_request(app.clone(), None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        host_request(
            app.clone(),
            Some("0123"),
            Some(json!({"action": "clear_stage"}))
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let response = post_json(app.clone(), "/api/host/session", json!({"pin": "1234"})).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = post_json(app.clone(), "/api/host/session", json!({"pin": "0123"})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let session = json_body(response).await;
    let token = session["token"].as_str().unwrap();
    assert_eq!(
        host_request(app.clone(), Some(token), None).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        host_request(app, Some(token), Some(json!({"action": "clear_stage"})))
            .await
            .status(),
        StatusCode::OK
    );
    let restarted = build_test_app(dir.path(), join_url, Some("0123")).await;
    assert_eq!(
        host_request(restarted, Some(token), None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let open = build_test_app(dir.path(), join_url, None).await;
    assert_eq!(
        host_request(open, None, Some(json!({"action": "clear_stage"})))
            .await
            .status(),
        StatusCode::OK
    );
}

async fn host_request(
    app: Router,
    token: Option<&str>,
    action: Option<serde_json::Value>,
) -> axum::response::Response {
    let mut request = match action {
        Some(action) => Request::post("/api/host")
            .header("content-type", "application/json")
            .body(Body::from(action.to_string())),
        None => Request::get("/api/host").body(Body::empty()),
    }
    .unwrap();
    if let Some(token) = token {
        request.headers_mut().insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {token}").parse().unwrap(),
        );
    }
    app.oneshot(request).await.unwrap()
}

#[tokio::test]
async fn host_playback_reaches_live_and_late_stage_connections() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, None).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, app.clone()).into_future());
    let connect = || async {
        let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
            .await
            .unwrap();
        let initial = next_room(&mut socket).await;
        (socket, initial)
    };

    let (mut stage, lobby) = connect().await;
    assert_eq!(lobby["track_playing"], false);
    let send = |body| host_request(app.clone(), None, Some(body));
    assert_eq!(
        send(json!({"action": "playback", "playing": true}))
            .await
            .status(),
        StatusCode::OK
    );
    let playing = next_room(&mut stage).await;
    assert_eq!(playing["track_playing"], true);
    let (mut late_stage, snapshot) = connect().await;
    assert_eq!(snapshot["track_playing"], true);
    assert_eq!(
        snapshot["track_started_at_ms"],
        playing["track_started_at_ms"]
    );

    assert_eq!(
        send(json!({"action": "playback", "playing": false}))
            .await
            .status(),
        StatusCode::OK
    );
    let paused = next_room(&mut stage).await;
    assert_eq!(paused["track_playing"], false);
    assert_eq!(next_room(&mut late_stage).await["track_playing"], false);
    server.abort();
}

#[tokio::test]
async fn host_saves_show_choices_and_birthday_details_across_restart() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, None).await;
    for action in [
        json!({"action": "show_mode", "show_mode": "birthday_bash"}),
        json!({"action": "birthday", "name": "Ari", "age": 8}),
        json!({"action": "show_mode", "show_mode": "rhyme_theater"}),
        json!({"action": "track", "track": "twinkle_slow"}),
        json!({"action": "backdrop", "backdrop": "dance_party"}),
    ] {
        assert_eq!(
            host_request(app.clone(), None, Some(action)).await.status(),
            StatusCode::OK
        );
    }
    drop(app);
    let restarted = build_test_app(dir.path(), join_url, None).await;
    let room = json_body(host_request(restarted.clone(), None, None).await).await;
    assert_eq!(room["show_mode"], "rhyme_theater");
    assert_eq!(room["track"], "twinkle_slow");
    assert_eq!(room["backdrop"], "dance_party");
    assert_eq!(room["birthday_name"], "Ari");
    assert_eq!(room["birthday_age"], 8);
    assert_eq!(
        host_request(
            restarted.clone(),
            None,
            Some(json!({
                "action": "birthday", "name": "Ari", "age": null
            }))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let room = json_body(host_request(restarted, None, None).await).await;
    assert!(room["birthday_age"].is_null());
}

async fn next_room<S>(socket: &mut tokio_tungstenite::WebSocketStream<S>) -> serde_json::Value
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let frame = tokio::time::timeout(std::time::Duration::from_secs(3), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str::<serde_json::Value>(frame.to_text().unwrap()).unwrap()["room"].clone()
}

#[tokio::test]
async fn host_manages_the_stage_and_backstage_roster_live_and_across_restart() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, None).await;
    let drawing = shadowed_paper(true);
    let response = upload_drawing_to(app.clone(), "/api/previews", &drawing).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let preview = json_body(response).await;
    let commit_path = format!("/api/previews/{}/commit", preview["id"].as_str().unwrap());

    let mut characters = Vec::new();
    for index in 0..11 {
        let response = post_json(
            app.clone(),
            &commit_path,
            json!({
                "revision": preview["revision"],
                "submission": format!("{index:032x}"),
                "name": format!("Character {index}"),
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let saved = json_body(response).await;
        assert_eq!(
            saved["slot"],
            if index < 10 {
                json!(index)
            } else {
                json!(null)
            }
        );
        characters.push(saved);
    }
    let incoming = &characters[10];
    let outgoing = &characters[2];
    let roster = json_body(host_request(app.clone(), None, None).await).await;
    assert_eq!(roster["characters"].as_array().unwrap().len(), 11);
    assert_eq!(roster["characters"][10]["id"], incoming["id"]);
    assert!(roster["characters"][10].get("edit_key").is_none());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, app.clone()).into_future());
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .unwrap();
    assert_eq!(
        next_room(&mut socket).await["characters"]
            .as_array()
            .unwrap()
            .len(),
        10
    );
    let action = |body| host_request(app.clone(), None, Some(body));
    assert_eq!(
        action(json!({"action": "bring_on_stage", "id": incoming["id"]}))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        action(
            json!({"action": "bring_on_stage", "id": incoming["id"], "replace_id": outgoing["id"]})
        )
        .await
        .status(),
        StatusCode::OK
    );
    let stage = next_room(&mut socket).await;
    assert_eq!(stage["active_stage_count"], 10);
    assert_eq!(stage["characters"][2]["id"], incoming["id"]);
    assert_eq!(stage["characters"][2]["slot"], 2);

    assert_eq!(
        action(json!({"action": "bring_on_stage", "id": incoming["id"], "replace_id": characters[3]["id"]}))
            .await.status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        action(
            json!({"action": "bring_on_stage", "id": incoming["id"], "replace_id": outgoing["id"]})
        )
        .await
        .status(),
        StatusCode::OK
    );

    assert_eq!(
        action(json!({"action": "spotlight", "id": incoming["id"]}))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        next_room(&mut socket).await["spotlight_character_id"],
        incoming["id"]
    );
    assert_eq!(
        action(json!({"action": "send_backstage", "id": incoming["id"]}))
            .await
            .status(),
        StatusCode::OK
    );
    let stage = next_room(&mut socket).await;
    assert_eq!(stage["active_stage_count"], 9);
    assert!(stage["spotlight_character_id"].is_null());
    assert_eq!(
        action(json!({"action": "bring_on_stage", "id": outgoing["id"]}))
            .await
            .status(),
        StatusCode::OK
    );
    let restored = next_room(&mut socket).await;
    assert_eq!(restored["characters"][2]["id"], characters[3]["id"]);
    assert_eq!(restored["characters"][9]["id"], outgoing["id"]);
    let reopened = build_test_app(dir.path(), join_url, None).await;
    let reopened_roster = json_body(host_request(reopened, None, None).await).await;
    assert_eq!(
        &reopened_roster["characters"].as_array().unwrap()[..10],
        restored["characters"].as_array().unwrap().as_slice(),
    );

    assert_eq!(
        action(json!({"action": "overlays", "show_qr": false, "show_nameplates": false}))
            .await
            .status(),
        StatusCode::OK
    );
    let stage = next_room(&mut socket).await;
    assert_eq!(stage["show_qr"], false);
    assert_eq!(stage["show_nameplates"], false);

    assert_eq!(
        action(json!({"action": "clear_stage"})).await.status(),
        StatusCode::OK
    );
    assert_eq!(next_room(&mut socket).await["characters"], json!([]));
    let replay = post_json(
        app.clone(),
        &commit_path,
        json!({
            "revision": preview["revision"],
            "submission": format!("{:032x}", 2),
            "name": "Character 2",
        }),
    )
    .await;
    assert_eq!(replay.status(), StatusCode::CREATED);
    assert_eq!(json_body(replay).await["slot"], json!(null));
    let response = post_json(
        app.clone(),
        &commit_path,
        json!({
            "revision": preview["revision"],
            "submission": format!("{:032x}", 11),
            "target": {"id": incoming["id"], "edit_key": incoming["edit_key"]},
            "name": "New Drawing",
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let updated = json_body(response).await;
    assert_ne!(updated["texture_url"], incoming["texture_url"]);
    assert_eq!(next_room(&mut socket).await["characters"], json!([]));
    assert_eq!(
        action(json!({"action": "delete", "id": incoming["id"]}))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(next_room(&mut socket).await["characters"], json!([]));
    for version in [incoming, &updated] {
        for key in ["drawing_url", "texture_url", "rig_url"] {
            let path = version[key].as_str().unwrap();
            let response = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
            assert!(!dir.path().join(path.trim_start_matches('/')).exists());
        }
    }

    drop(socket);
    server.abort();
    drop(app);
    let app = build_test_app(dir.path(), join_url, None).await;
    let response = post_json(
        app.clone(),
        &commit_path,
        json!({
            "revision": preview["revision"],
            "submission": format!("{:032x}", 10),
            "name": "Character 10",
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let roster = json_body(host_request(app, None, None).await).await;
    assert_eq!(roster["active_stage_count"], 0);
    assert_eq!(roster["show_qr"], false);
    assert_eq!(roster["show_nameplates"], false);
    let backstage = roster["characters"].as_array().unwrap();
    assert_eq!(backstage.len(), 10);
    assert!(
        backstage
            .iter()
            .all(|character| character["slot"].is_null() && character["id"] != incoming["id"])
    );
}

#[tokio::test]
async fn host_delete_removes_superseded_assets_after_the_preview_expires() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let join_url = "http://127.0.0.1:8080/join";
    let app = build_test_app(dir.path(), join_url, None).await;
    let response = upload_drawing_to(app.clone(), "/api/previews", &shadowed_paper(true)).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let preview = json_body(response).await;
    let draft_id = preview["id"].as_str().unwrap();
    let commit_path = format!("/api/previews/{draft_id}/commit");
    let mut assets = Vec::new();
    let mut target = json!(null);
    for index in 0..3 {
        let response = post_json(
            app.clone(),
            &commit_path,
            json!({
                "revision": preview["revision"],
                "submission": format!("{index:032x}"),
                "name": "Dancing Cake",
                "target": target,
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let saved = json_body(response).await;
        target = json!({"id": saved["id"], "edit_key": saved["edit_key"]});
        assets.push(saved["texture_url"].as_str().unwrap().to_owned());
    }
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 60 * 60);
    std::fs::File::open(dir.path().join("previews").join(draft_id))
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(old))
        .unwrap();
    drop(app);
    let app = build_test_app(dir.path(), join_url, None).await;
    assert_eq!(
        host_request(
            app.clone(),
            None,
            Some(json!({"action": "delete", "id": target["id"]}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    for asset in assets {
        let path = dir.path().join(asset.trim_start_matches('/'));
        assert!(
            !path.parent().unwrap().exists(),
            "{asset} remains after deletion"
        );
    }
}

#[tokio::test]
async fn host_can_retry_when_character_files_could_not_be_removed() {
    use serde_json::json;

    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let response = upload_drawing(app.clone(), &shadowed_paper(true)).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let character = json_body(response).await;
    let texture = character["texture_url"].as_str().unwrap();
    let directory = dir.path().join(texture.trim_start_matches('/'));
    let directory = directory.parent().unwrap();
    let backup = dir.path().join("backup");
    std::fs::rename(directory, &backup).unwrap();
    std::fs::write(directory, b"file in place of the Character directory").unwrap();

    let delete = json!({"action": "delete", "id": character["id"]});
    let response = host_request(app.clone(), None, Some(delete.clone())).await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let roster = json_body(host_request(app.clone(), None, None).await).await;
    assert_eq!(roster["characters"], json!([]));

    std::fs::remove_file(directory).unwrap();
    std::fs::rename(backup, directory).unwrap();
    let response = host_request(app, None, Some(delete)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(!directory.exists());
}

#[tokio::test]
async fn ten_concurrent_previews_leave_the_stage_responsive() -> anyhow::Result<()> {
    check_ten_previews(Arc::new(birthday_bash::StubPoseDetector), false).await
}

#[tokio::test]
#[ignore = "requires a locally trained pose model"]
async fn real_model_handles_ten_concurrent_previews() -> anyhow::Result<()> {
    let model = std::env::var_os("BIRTHDAY_BASH_POSE_MODEL")
        .unwrap_or_else(|| "assets/drawn_humanoid_pose.onnx".into());
    let detector = Arc::new(birthday_bash::OrtPoseDetector::load(model)?);
    check_ten_previews(detector, true).await
}

async fn check_ten_previews(
    detector: Arc<dyn birthday_bash::PoseDetector>,
    expect_humanoid: bool,
) -> anyhow::Result<()> {
    use std::time::{Duration, Instant};

    use futures_util::stream::FuturesUnordered;
    use hyper_util::rt::TokioIo;
    use serde_json::json;

    let dir = TempDir::new()?;
    let app = build_app(
        AppConfig {
            data_dir: dir.path().to_path_buf(),
            join_url: "http://127.0.0.1:8080/join".into(),
            host_pin: None,
        },
        detector,
    )
    .await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server = tokio::spawn(axum::serve(listener, app.clone()).into_future());
    let (mut stage, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws")).await?;
    assert_eq!(next_room(&mut stage).await["track_playing"], false);

    let upright: &[u8] = include_bytes!("fixtures/pose/upright.jpg");
    let cake: &[u8] = include_bytes!("fixtures/pose/non-humanoid.png");
    let start = Instant::now();
    let mut uploads = (0..10)
        .map(|index| async move {
            let (drawing, rig_type) = if expect_humanoid && index % 2 == 0 {
                (upright, "humanoid")
            } else {
                (cake, "wobble")
            };
            let socket = tokio::net::TcpStream::connect(addr).await?;
            let (mut client, connection) =
                hyper::client::conn::http1::handshake(TokioIo::new(socket)).await?;
            tokio::spawn(connection);
            let response = client
                .send_request(drawing_upload("/api/previews", drawing))
                .await?;
            let (parts, body) = response.into_parts();
            let body = body.collect().await?.to_bytes();
            let response = axum::response::Response::from_parts(parts, Body::from(body));
            Ok::<_, anyhow::Error>((index, rig_type, response, start.elapsed()))
        })
        .collect::<FuturesUnordered<_>>();
    // Wait for the first preview so the Stage check runs after inference has started.
    let first = tokio::time::timeout(Duration::from_secs(60), uploads.next())
        .await?
        .unwrap()?;
    let (_, _, first_response, _) = &first;
    assert_eq!(first_response.status(), StatusCode::CREATED);

    let remaining = uploads.collect::<Vec<_>>();
    tokio::pin!(remaining);
    let update_start = Instant::now();
    let update = async {
        let response = host_request(
            app.clone(),
            None,
            Some(json!({
                "action": "playback", "playing": true,
            })),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(next_room(&mut stage).await["track_playing"], true);
    };
    tokio::select! {
        biased;
        _ = &mut remaining => panic!("Stage did not receive the update during the upload batch"),
        result = tokio::time::timeout(Duration::from_secs(1), update) => {
            result.expect("Stage update took more than one second under load");
        }
    }
    eprintln!(
        "Stage update during ten uploads: {:?}",
        update_start.elapsed()
    );
    let mut responses = tokio::time::timeout(Duration::from_secs(60), remaining)
        .await?
        .into_iter()
        .collect::<anyhow::Result<Vec<_>>>()?;
    responses.push(first);
    responses.sort_unstable_by_key(|(index, ..)| *index);
    for (index, rig_type, response, elapsed) in responses {
        eprintln!("Drawing {} preview: {elapsed:?}", index + 1);
        assert_eq!(
            response.status(),
            StatusCode::CREATED,
            "Drawing {}",
            index + 1
        );
        let preview = json_body(response).await;
        assert_eq!(preview["rig_type"], rig_type);
        let response = post_json(
            app.clone(),
            &format!("/api/previews/{}/commit", preview["id"].as_str().unwrap()),
            json!({
                "name": format!("Player {}", index + 1),
                "revision": preview["revision"],
                "submission": format!("{index:032x}"),
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let saved = json_body(response).await;
        assert_eq!(saved["slot"], index);
        let room = next_room(&mut stage).await;
        assert_eq!(room["track_playing"], true);
        assert_eq!(room["active_stage_count"], index + 1);
    }
    server.abort();
    Ok(())
}

#[tokio::test]
async fn four_leg_preview_fits_clear_drawings_and_marks_a_missing_leg() {
    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let dog = [
        [[75, 125], [68, 159], [62, 196]],
        [[111, 125], [112, 159], [114, 196]],
        [[155, 125], [154, 159], [153, 196]],
        [[185, 125], [193, 159], [202, 196]],
    ];
    let giraffe = [
        [[75, 138], [70, 181], [65, 225]],
        [[111, 138], [113, 181], [115, 225]],
        [[155, 138], [150, 181], [145, 225]],
        [[185, 138], [191, 181], [197, 225]],
    ];
    let mirrored_dog = [3, 2, 1, 0].map(|index| dog[index].map(|[x, y]| [255 - x, y]));
    for (drawing, legs, hidden) in [
        (
            include_bytes!("fixtures/animal-rig/dog.png").as_slice(),
            dog,
            false,
        ),
        (
            include_bytes!("fixtures/animal-rig/giraffe.png").as_slice(),
            giraffe,
            false,
        ),
        (
            include_bytes!("fixtures/animal-rig/dog-mirrored.png").as_slice(),
            mirrored_dog,
            false,
        ),
        (
            include_bytes!("fixtures/animal-rig/dog-hidden.png").as_slice(),
            dog,
            true,
        ),
    ] {
        let draft = upload_drawing_to(app.clone(), "/api/previews", drawing).await;
        assert_eq!(draft.status(), StatusCode::CREATED);
        let draft = json_body(draft).await;
        let path = format!("/api/previews/{}", draft["id"].as_str().unwrap());
        let request = serde_json::json!({"rig_type": "four_leg", "update_character": false});
        let response = post_json(app.clone(), &path, request).await;
        assert_eq!(response.status(), StatusCode::OK);
        let preview = json_body(response).await;
        assert_eq!(preview["rig_type"], "four_leg");
        assert_eq!(
            preview["uncertain_joints"],
            if hidden {
                serde_json::json!(["leg_2_root", "leg_2_knee", "leg_2_foot"])
            } else {
                serde_json::json!([])
            }
        );
        let origin = &preview["origin"];
        let bones = preview["bones"].as_array().unwrap();
        for (index, coordinates) in legs.into_iter().enumerate() {
            if hidden && index == 1 {
                continue;
            }
            for (part, [expected_x, expected_y]) in
                ["root", "knee", "foot"].into_iter().zip(coordinates)
            {
                let name = format!("leg_{}_{part}", index + 1);
                let joint = bones.iter().find(|bone| bone["name"] == name).unwrap();
                let x = joint["position"][0].as_f64().unwrap() + origin[0].as_f64().unwrap();
                let y = joint["position"][1].as_f64().unwrap() + origin[1].as_f64().unwrap();
                assert!(
                    (x - f64::from(expected_x)).hypot(y - f64::from(expected_y)) <= 14.0,
                    "{name}: {x}, {y}"
                );
            }
        }
        let response = post_json(
            app.clone(),
            &path,
            serde_json::json!({"rig_type": "four_leg", "update_character": true}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn touching_four_leg_layers_use_their_own_joint_chains() {
    let dir = TempDir::new().unwrap();
    let app = build_test_app(dir.path(), "http://127.0.0.1:8080/join", None).await;
    let mut drawing = image::load_from_memory(include_bytes!("fixtures/animal-rig/dog.png"))
        .unwrap()
        .into_rgba8();
    for x in 114..=153 {
        for y in 168..=172 {
            drawing.put_pixel(x, y, image::Rgba([0, 0, 0, 255]));
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    drawing
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let draft =
        json_body(upload_drawing_to(app.clone(), "/api/previews", bytes.get_ref()).await).await;
    let path = format!("/api/previews/{}", draft["id"].as_str().unwrap());
    let response = post_json(
        app.clone(),
        &path,
        serde_json::json!({"rig_type": "four_leg", "update_character": false}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let preview = json_body(response).await;
    assert_eq!(
        preview["uncertain_joints"],
        serde_json::json!(["leg_2_knee", "leg_3_knee"])
    );

    let dragged = post_json(
        app.clone(),
        &path,
        serde_json::json!({
            "rig_type": "four_leg", "update_character": false,
            "nudged_joints": {"leg_2_knee": [111.0, 157.0]}
        }),
    )
    .await;
    assert_eq!(dragged.status(), StatusCode::OK);
    let dragged = json_body(dragged).await;
    assert_eq!(
        dragged["uncertain_joints"],
        serde_json::json!(["leg_3_knee"])
    );

    let published = post_json(
        app.clone(), &format!("{path}/commit"),
        serde_json::json!({"revision": dragged["revision"], "name": "Dog", "submission": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}),
    ).await;
    assert_eq!(published.status(), StatusCode::CREATED);
    let saved = json_body(published).await;
    let rig: serde_json::Value =
        serde_json::from_slice(&get(app.clone(), saved["rig_url"].as_str().unwrap()).await)
            .unwrap();
    let triangles = rig["mesh"]["triangles"].as_array().unwrap();
    let layers = rig["mesh"]["layers"].as_array().unwrap();
    let skin = rig["mesh"]["skin"].as_array().unwrap();
    for (layer, joints) in [(0, 5..=7), (1, 11..=13), (4, 2..=4), (5, 8..=10)] {
        let mut faces = 0;
        for (face, _) in triangles
            .iter()
            .zip(layers)
            .filter(|(_, depth)| **depth == layer)
        {
            faces += 1;
            for index in face.as_array().unwrap() {
                let weight = &skin[index.as_u64().unwrap() as usize];
                assert!(
                    weight["joints"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|joint| joints.contains(&joint.as_u64().unwrap()))
                );
            }
        }
        assert!(faces > 0);
    }
    let wobble = post_json(
        app.clone(),
        &path,
        serde_json::json!({"rig_type": "wobble", "update_character": false}),
    )
    .await;
    assert_eq!(wobble.status(), StatusCode::OK);
    let wobble = json_body(wobble).await;
    assert_eq!(wobble["uncertain_joints"], serde_json::json!([]));
    let published = post_json(
        app, &format!("{path}/commit"),
        serde_json::json!({"revision": wobble["revision"], "name": "Wobble Dog", "submission": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}),
    ).await;
    assert_eq!(published.status(), StatusCode::CREATED);
    assert_eq!(json_body(published).await["rig_type"], "wobble");
}
