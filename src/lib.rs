//! Core server library for Birthday Bash.

use std::collections::HashSet;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path as AxumPath, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use qrcode::QrCode;
use qrcode::render::svg;
use rand::Rng;
use rusqlite::Connection;
use rust_embed::Embed;
use serde::{Deserialize, Serialize};
use tokio::sync::{Semaphore, broadcast};
use tower_http::services::{ServeDir, ServeFile};

mod character;
mod drawing;
mod host;
mod pose;
mod preview;
mod rig;

pub use character::Character;
pub use pose::{
    BoundingBox, Keypoint, OrtPoseDetector, PoseDetection, PoseDetector, StubPoseDetector,
};

/// Embedded production bundle built from `web/`.
#[derive(Embed)]
#[folder = "web/dist"]
struct WebAssets;

/// Runtime configuration for constructing the Birthday Bash router.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Directory where SQLite database and Character assets persist.
    pub data_dir: PathBuf,
    /// LAN URL players open via QR code on `/stage`.
    pub join_url: String,
    /// Optional 4-digit PIN guarding `/host`.
    pub host_pin: Option<String>,
}

/// Curated **Show Mode** presets for the **Stage**.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShowMode {
    DanceParty,
    BirthdayBash,
    RhymeTheater,
}

impl ShowMode {
    fn from_db(value: &str) -> Self {
        match value {
            "birthday_bash" => Self::BirthdayBash,
            "rhyme_theater" => Self::RhymeTheater,
            _ => Self::DanceParty,
        }
    }

    fn as_db(self) -> &'static str {
        match self {
            Self::DanceParty => "dance_party",
            Self::BirthdayBash => "birthday_bash",
            Self::RhymeTheater => "rhyme_theater",
        }
    }

    fn default_track(self) -> Track {
        match self {
            Self::DanceParty => Track::Dance,
            Self::BirthdayBash => Track::HappyBirthday,
            Self::RhymeTheater => Track::Twinkle,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Track {
    Dance,
    HappyBirthday,
    Twinkle,
    TwinkleSlow,
}

impl Track {
    fn from_db(value: &str) -> Option<Self> {
        match value {
            "dance" => Some(Self::Dance),
            "happy_birthday" => Some(Self::HappyBirthday),
            "twinkle" => Some(Self::Twinkle),
            "twinkle_slow" => Some(Self::TwinkleSlow),
            _ => None,
        }
    }

    fn as_db(self) -> &'static str {
        match self {
            Self::Dance => "dance",
            Self::HappyBirthday => "happy_birthday",
            Self::Twinkle => "twinkle",
            Self::TwinkleSlow => "twinkle_slow",
        }
    }

    fn show_mode(self) -> ShowMode {
        match self {
            Self::Dance => ShowMode::DanceParty,
            Self::HappyBirthday => ShowMode::BirthdayBash,
            Self::Twinkle | Self::TwinkleSlow => ShowMode::RhymeTheater,
        }
    }
}

/// Persisted snapshot of the single active party room.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RoomState {
    pub show_mode: ShowMode,
    pub track: Track,
    pub backdrop: ShowMode,
    pub birthday_name: String,
    pub birthday_age: Option<u8>,
    pub track_playing: bool,
    pub track_started_at_ms: Option<i64>,
    pub track_elapsed_ms: i64,
    pub show_qr: bool,
    pub show_nameplates: bool,
    pub spotlight_character_id: Option<String>,
    pub join_url: String,
    pub pin_required: bool,
    pub active_stage_count: usize,
    pub characters: Vec<Character>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    RoomState { room: RoomState },
}

#[derive(Clone)]
struct AppState {
    config: AppConfig,
    db: Arc<Mutex<Connection>>,
    tx: broadcast::Sender<String>,
    pose_detector: Arc<dyn PoseDetector>,
    drawing_requests: Arc<Semaphore>,
    drawing_workers: Arc<Semaphore>,
    host_sessions: Arc<host::Sessions>,
}

/// Builds the top-level Axum router for HTTP and WebSocket routes.
pub async fn build_app(config: AppConfig, pose_detector: Arc<dyn PoseDetector>) -> Result<Router> {
    build_app_with_assets(config, pose_detector, Path::new("assets")).await
}

/// Builds the router with a separate directory for the starter assets.
pub async fn build_app_with_assets(
    config: AppConfig,
    pose_detector: Arc<dyn PoseDetector>,
    assets_dir: &Path,
) -> Result<Router> {
    std::fs::create_dir_all(&config.data_dir)?;
    let conn = init_db(&config.data_dir.join("birthday.db"))?;
    let (tx, _) = broadcast::channel(64);
    let characters_dir = config.data_dir.join("characters");
    std::fs::create_dir_all(&characters_dir)?;
    let previews_dir = config.data_dir.join("previews");
    std::fs::create_dir_all(&previews_dir)?;
    if let Err(err) = character::purge_deleted_assets(&conn, &characters_dir, None) {
        tracing::warn!(%err, "Could not remove deleted Character assets");
    }
    if let Err(err) = discard_stale_assets(&conn, &previews_dir, &characters_dir) {
        tracing::warn!(%err, "Could not discard old preview or Character assets");
    }
    let state = AppState {
        config,
        db: Arc::new(Mutex::new(conn)),
        tx,
        pose_detector,
        drawing_requests: Arc::new(Semaphore::new(16)),
        drawing_workers: Arc::new(Semaphore::new(2)),
        host_sessions: Arc::new(host::Sessions::new()),
    };
    let source_archive = assets_dir.join("birthday-bash-source.tar.gz");
    let source_download = ServeFile::new(source_archive.clone());

    Ok(Router::new()
        .route("/", get(serve_spa_index))
        .route("/join", get(serve_spa_index))
        .route("/stage", get(serve_spa_index))
        .route("/host", get(serve_spa_index))
        .route("/source", get(move || source_and_license(source_archive)))
        .route_service("/source/birthday-bash-source.tar.gz", source_download)
        .route(
            "/license.txt",
            get(|| async { include_str!("../LICENSE.txt") }),
        )
        .route("/api/room", get(get_room_state))
        .merge(host::routes(state.clone()))
        .route(
            "/api/characters",
            post(character::upload).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .nest_service("/characters", ServeDir::new(characters_dir))
        .route(
            "/api/previews",
            post(preview::upload).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/api/previews/{id}", post(preview::reprocess))
        .route("/api/previews/{id}/commit", post(preview::commit))
        .route(
            "/previews/{id}/{revision}/cutout.png",
            get(preview::texture),
        )
        .route("/api/qr.svg", get(get_qr_svg))
        .route("/ws", get(ws_upgrade))
        .route("/assets/{*file}", get(serve_asset_file))
        .nest_service(
            "/assets/backdrops",
            ServeDir::new(assets_dir.join("backdrops")),
        )
        .nest_service("/assets/motion", ServeDir::new(assets_dir.join("motion")))
        .nest_service("/assets/music", ServeDir::new(assets_dir.join("music")))
        .nest_service("/assets/props", ServeDir::new(assets_dir.join("props")))
        .with_state(state))
}

/// Detects a non-loopback LAN IPv4 address (falling back to 127.0.0.1) and formats the `/join` URL.
pub fn detect_join_url(port: u16) -> String {
    let ipv4 = match local_ip_address::local_ip() {
        Ok(IpAddr::V4(addr)) if !addr.is_loopback() => Some(addr),
        _ => local_ip_address::list_afinet_netifas()
            .ok()
            .and_then(|ifaces| {
                ifaces.into_iter().find_map(|(_, ip)| match ip {
                    IpAddr::V4(addr) if !addr.is_loopback() => Some(addr),
                    _ => None,
                })
            }),
    };
    let host = ipv4
        .map(|addr| addr.to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    format!("http://{host}:{port}/join")
}

/// Generates a random 4-digit **Host** PIN unless `no_pin` is true.
pub fn resolve_startup_pin(no_pin: bool) -> Option<String> {
    if no_pin {
        return None;
    }
    let code: u16 = rand::rng().random_range(0..10_000);
    Some(format!("{code:04}"))
}

fn init_db(db_path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(db_path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS room_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            show_mode TEXT NOT NULL DEFAULT 'dance_party',
            show_qr INTEGER NOT NULL DEFAULT 1,
            show_nameplates INTEGER NOT NULL DEFAULT 1,
            spotlight_character_id TEXT
        );
        INSERT OR IGNORE INTO room_state (id, show_mode, show_qr, show_nameplates)
        VALUES (1, 'dance_party', 1, 1);
        CREATE TABLE IF NOT EXISTS settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            birthday_name TEXT NOT NULL DEFAULT '',
            birthday_age INTEGER
        );
        INSERT OR IGNORE INTO settings (id) VALUES (1);
        CREATE TABLE IF NOT EXISTS characters (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            rig_type TEXT NOT NULL,
            drawing_file TEXT NOT NULL,
            asset_id TEXT,
            edit_key TEXT,
            slot INTEGER UNIQUE CHECK (slot BETWEEN 0 AND 9),
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS preview_commits (
            submission TEXT PRIMARY KEY NOT NULL,
            response TEXT NOT NULL
        );",
    )?;
    let columns = conn
        .prepare("PRAGMA table_info(characters)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for column in ["asset_id", "edit_key"] {
        if !columns.iter().any(|name| name == column) {
            conn.execute(
                &format!("ALTER TABLE characters ADD COLUMN {column} TEXT"),
                [],
            )?;
        }
    }
    let room_columns = conn
        .prepare("PRAGMA table_info(room_state)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (column, definition) in [
        ("spotlight_character_id", "TEXT"),
        ("track_started_at_ms", "INTEGER"),
        ("track_offset_ms", "INTEGER NOT NULL DEFAULT 0"),
        ("track", "TEXT"),
        ("backdrop", "TEXT"),
    ] {
        if !room_columns.iter().any(|name| name == column) {
            conn.execute(
                &format!("ALTER TABLE room_state ADD COLUMN {column} {definition}"),
                [],
            )?;
        }
    }
    character::init_assets(&mut conn)?;
    Ok(conn)
}

fn discard_stale_assets(conn: &Connection, previews: &Path, characters: &Path) -> Result<()> {
    let active_assets = conn
        .prepare("SELECT COALESCE(asset_id, id) FROM characters")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    let minimum_age = Duration::from_secs(24 * 60 * 60);
    for (directory, is_preview) in [(previews, true), (characters, false)] {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(id) = name.to_str() else { continue };
            if !character::is_asset_id(id)
                || !entry.file_type()?.is_dir()
                || (!is_preview && active_assets.contains(id))
                || !entry
                    .metadata()?
                    .modified()?
                    .elapsed()
                    .is_ok_and(|age| age >= minimum_age)
            {
                continue;
            }
            fs::remove_dir_all(entry.path())?;
            if is_preview {
                conn.execute(
                    "DELETE FROM preview_commits WHERE substr(submission, 1, 32) = ?1",
                    [id],
                )?;
            } else {
                conn.execute("DELETE FROM character_assets WHERE asset_id = ?1", [id])?;
            }
        }
    }
    Ok(())
}

fn commit_room_change(state: &AppState, tx: rusqlite::Transaction<'_>) -> Result<()> {
    let room = read_room_state(&tx, &state.config)?;
    let event = serde_json::to_string(&ServerEvent::RoomState { room })?;
    tx.commit()?;
    let _ = state.tx.send(event);
    Ok(())
}

fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn read_room_state(conn: &Connection, config: &AppConfig) -> Result<RoomState> {
    let characters = character::read_stage(conn)?;
    Ok(conn.query_row(
        "SELECT show_mode, show_qr, show_nameplates, spotlight_character_id,
                track_started_at_ms, track_offset_ms, track, backdrop,
                birthday_name, birthday_age
         FROM room_state JOIN settings USING (id) WHERE id = 1",
        [],
        |row| {
            let show_mode = ShowMode::from_db(&row.get::<_, String>(0)?);
            let started_at = row.get::<_, Option<i64>>(4)?;
            let offset = row.get::<_, i64>(5)?;
            let track = row.get::<_, Option<String>>(6)?;
            let backdrop = row.get::<_, Option<String>>(7)?;
            Ok(RoomState {
                show_mode,
                track: track
                    .as_deref()
                    .and_then(Track::from_db)
                    .unwrap_or_else(|| show_mode.default_track()),
                backdrop: backdrop.as_deref().map_or(show_mode, ShowMode::from_db),
                birthday_name: row.get(8)?,
                birthday_age: row.get(9)?,
                track_playing: started_at.is_some(),
                track_started_at_ms: started_at,
                track_elapsed_ms: offset + started_at.map_or(0, |start| (unix_ms() - start).max(0)),
                show_qr: row.get(1)?,
                show_nameplates: row.get(2)?,
                spotlight_character_id: row.get(3)?,
                join_url: config.join_url.clone(),
                pin_required: config.host_pin.is_some(),
                active_stage_count: characters.len(),
                characters,
            })
        },
    )?)
}

async fn get_room_state(State(state): State<AppState>) -> Result<Json<RoomState>, StatusCode> {
    let conn = state
        .db
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let room =
        read_room_state(&conn, &state.config).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(room))
}

async fn get_qr_svg(State(state): State<AppState>) -> Result<Response, StatusCode> {
    let code = QrCode::new(state.config.join_url.as_bytes())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let svg_xml = code.render::<svg::Color>().min_dimensions(200, 200).build();
    Ok(([(header::CONTENT_TYPE, "image/svg+xml")], svg_xml).into_response())
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: AppState) {
    let (initial, mut rx) = {
        let Ok(conn) = state.db.lock() else {
            return;
        };
        let Ok(room) = read_room_state(&conn, &state.config) else {
            return;
        };
        (
            serde_json::to_string(&ServerEvent::RoomState { room }),
            state.tx.subscribe(),
        )
    };

    if let Ok(json) = initial
        && socket.send(Message::Text(json.into())).await.is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
            broadcast = rx.recv() => {
                match broadcast {
                    Ok(json) => {
                        if socket.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}

async fn serve_spa_index() -> Response {
    match WebAssets::get("index.html") {
        Some(content) => Html(content.data.into_owned()).into_response(),
        None => (StatusCode::NOT_FOUND, "missing index.html").into_response(),
    }
}

async fn source_and_license(archive: PathBuf) -> Html<String> {
    let source = if tokio::fs::metadata(archive)
        .await
        .is_ok_and(|metadata| metadata.is_file())
    {
        r#"<p><a href="/source/birthday-bash-source.tar.gz" download>Download the source for this release</a></p>"#
    } else {
        "<p>The source archive is included in the release bundle.</p>"
    };
    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Source and license · Birthday Bash</title>
  <link rel="icon" href="data:,">
</head>
<body>
  <main>
    <h1>Source and license</h1>
    <p>Birthday Bash is available under the GNU Affero General Public License, version 3 or later. You can share it under this license. It comes without warranty.</p>
    <p><a href="/license.txt">Read the license</a></p>
    {source}
  </main>
</body>
</html>"#
    ))
}

async fn serve_asset_file(AxumPath(file): AxumPath<String>) -> Response {
    let key = format!("assets/{file}");
    match WebAssets::get(&key) {
        Some(content) => {
            let mime = mime_guess::from_path(&key).first_or_octet_stream();
            (
                [(header::CONTENT_TYPE, mime.as_ref())],
                content.data.into_owned(),
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
