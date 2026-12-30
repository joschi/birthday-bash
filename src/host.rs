use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::params;
use serde::Deserialize;

use crate::{
    AppState, RoomState, ShowMode, Track, character, commit_room_change, read_room_state,
    stage_roster, unix_ms,
};

pub(super) struct Sessions {
    token: String,
    failures: Mutex<PinFailures>,
}

struct PinFailures {
    window_start: Instant,
    count: usize,
}

impl Sessions {
    pub(super) fn new() -> Self {
        Self {
            token: character::random_id(),
            failures: Mutex::new(PinFailures {
                window_start: Instant::now(),
                count: 0,
            }),
        }
    }
}

pub(super) fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/api/host", get(roster).post(mutate))
        .route_layer(middleware::from_fn_with_state(state, authorize))
        .route("/api/host/session", post(login))
}

type HostError = (StatusCode, &'static str);

async fn authorize(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, HostError> {
    if state.config.host_pin.is_some()
        && request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            != Some(state.host_sessions.token.as_str())
    {
        return Err((StatusCode::UNAUTHORIZED, "Enter the Host PIN."));
    }
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

#[derive(Deserialize)]
struct Login {
    pin: String,
}

async fn login(
    State(state): State<AppState>,
    Json(login): Json<Login>,
) -> Result<
    (
        [(header::HeaderName, &'static str); 1],
        Json<serde_json::Value>,
    ),
    HostError,
> {
    if let Some(pin) = &state.config.host_pin {
        let mut failures = state
            .host_sessions
            .failures
            .lock()
            .map_err(internal_error)?;
        if failures.window_start.elapsed() >= Duration::from_secs(10) {
            failures.window_start = Instant::now();
            failures.count = 0;
        }
        if failures.count >= 5 {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                "Wait 10 seconds and try again.",
            ));
        }
        if login.pin != *pin {
            failures.count += 1;
            return Err((StatusCode::UNAUTHORIZED, "Incorrect Host PIN."));
        }
    }
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(serde_json::json!({ "token": state.host_sessions.token })),
    ))
}

async fn roster(State(state): State<AppState>) -> Result<Json<RoomState>, HostError> {
    let conn = state.db.lock().map_err(internal_error)?;
    let mut room = read_room_state(&conn, &state.config).map_err(internal_error)?;
    room.characters = character::read_roster(&conn).map_err(internal_error)?;
    Ok(Json(room))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Action {
    BringOnStage {
        id: String,
        replace_id: Option<String>,
    },
    SendBackstage {
        id: String,
    },
    Spotlight {
        id: Option<String>,
    },
    ClearStage,
    ShowMode {
        show_mode: ShowMode,
    },
    Track {
        track: Track,
    },
    Backdrop {
        backdrop: ShowMode,
    },
    Birthday {
        name: String,
        age: Option<u8>,
    },
    Playback {
        playing: bool,
    },
    Delete {
        id: String,
    },
    Overlays {
        show_qr: Option<bool>,
        show_nameplates: Option<bool>,
    },
}

const MISSING: HostError = (StatusCode::NOT_FOUND, "This Character is unavailable.");
const STAGE_CHANGED: HostError = (
    StatusCode::CONFLICT,
    "The Stage lineup changed. Check the roster and try again.",
);

async fn mutate(
    State(state): State<AppState>,
    Json(action): Json<Action>,
) -> Result<StatusCode, HostError> {
    tokio::task::spawn_blocking(move || apply_action(&state, action))
        .await
        .map_err(internal_error)?
}

fn apply_action(state: &AppState, action: Action) -> Result<StatusCode, HostError> {
    let mut conn = state.db.lock().map_err(internal_error)?;
    let tx = conn.transaction().map_err(internal_error)?;
    let mut deleted_id = None;
    match action {
        Action::BringOnStage { id, replace_id } => {
            let result = stage_roster::bring_on_stage(&tx, &id, replace_id.as_deref())
                .map_err(roster_error)?;
            if matches!(result, stage_roster::BringResult::AlreadyOnStage) {
                return Ok(StatusCode::OK);
            }
        }
        Action::SendBackstage { id } => {
            stage_roster::send_backstage(&tx, &id).map_err(roster_error)?;
        }
        Action::Spotlight { id } => {
            stage_roster::set_spotlight(&tx, id.as_deref()).map_err(roster_error)?;
        }
        Action::Delete { id } => {
            if !character::delete_record(&tx, &id).map_err(internal_error)? {
                return Err(MISSING);
            }
            stage_roster::compact_positions(&tx).map_err(internal_error)?;
            deleted_id = Some(id);
        }
        Action::Overlays {
            show_qr,
            show_nameplates,
        } => {
            tx.execute(
                "UPDATE room_state SET show_qr = COALESCE(?1, show_qr),
                 show_nameplates = COALESCE(?2, show_nameplates) WHERE id = 1",
                params![show_qr, show_nameplates],
            )
            .map_err(internal_error)?;
        }
        Action::ShowMode { show_mode } => {
            tx.execute(
                "UPDATE room_state SET show_mode = ?1, track = NULL, backdrop = NULL,
                     track_offset_ms = 0,
                     track_started_at_ms = CASE WHEN track_started_at_ms IS NOT NULL THEN ?2 END
                 WHERE id = 1 AND show_mode <> ?1",
                params![show_mode.as_db(), unix_ms()],
            )
            .map_err(internal_error)?;
        }
        Action::Track { track } => {
            let mode = track.show_mode();
            let show_mode: String = tx
                .query_row("SELECT show_mode FROM room_state WHERE id = 1", [], |row| {
                    row.get(0)
                })
                .map_err(internal_error)?;
            if mode != ShowMode::from_db(&show_mode) {
                return Err((
                    StatusCode::CONFLICT,
                    "Select a track for the active Show Mode.",
                ));
            }
            tx.execute(
                "UPDATE room_state SET track = ?1, track_offset_ms = 0,
                     track_started_at_ms = CASE WHEN track_started_at_ms IS NOT NULL THEN ?2 END
                 WHERE id = 1 AND COALESCE(track, ?3) <> ?1",
                params![track.as_db(), unix_ms(), mode.default_track().as_db()],
            )
            .map_err(internal_error)?;
        }
        Action::Backdrop { backdrop } => {
            tx.execute(
                "UPDATE room_state SET backdrop = ?1 WHERE id = 1",
                [backdrop.as_db()],
            )
            .map_err(internal_error)?;
        }
        Action::Birthday { name, age } => {
            let name = name.trim();
            if name.chars().count() > 80 {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "Use 80 characters or fewer for the Birthday Name.",
                ));
            }
            tx.execute(
                "UPDATE settings SET birthday_name = ?1, birthday_age = ?2 WHERE id = 1",
                params![name, age],
            )
            .map_err(internal_error)?;
        }
        Action::Playback { playing } => {
            let now = unix_ms();
            if playing {
                tx.execute(
                    "UPDATE room_state SET track_started_at_ms = ?1
                     WHERE id = 1 AND track_started_at_ms IS NULL",
                    [now],
                )
            } else {
                tx.execute(
                    "UPDATE room_state SET track_offset_ms =
                         track_offset_ms + MAX(0, ?1 - track_started_at_ms),
                         track_started_at_ms = NULL
                     WHERE id = 1 AND track_started_at_ms IS NOT NULL",
                    [now],
                )
            }
            .map_err(internal_error)?;
        }
        Action::ClearStage => {
            stage_roster::clear_stage(&tx).map_err(internal_error)?;
        }
    }
    stage_roster::clear_invalid_spotlight(&tx).map_err(internal_error)?;
    commit_room_change(state, tx).map_err(internal_error)?;
    if let Some(id) = deleted_id {
        character::purge_deleted_assets(
            &conn,
            &state.config.data_dir.join("characters"),
            Some(&id),
        )
        .map_err(internal_error)?;
    }
    Ok(StatusCode::OK)
}

fn roster_error(error: stage_roster::Error) -> HostError {
    match error {
        stage_roster::Error::CharacterMissing => MISSING,
        stage_roster::Error::StageChanged => STAGE_CHANGED,
        stage_roster::Error::StageFull => (
            StatusCode::CONFLICT,
            "The Stage is full. Select a Character to send Backstage.",
        ),
        stage_roster::Error::Database(error) => internal_error(error),
    }
}

fn internal_error(error: impl std::fmt::Display) -> HostError {
    tracing::error!(%error, "Could not update the Host Console");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "The Host Console is unavailable. Try again.",
    )
}
