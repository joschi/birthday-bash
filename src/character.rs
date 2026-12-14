use std::fs;
use std::path::Path;

use anyhow::Result;
use axum::Json;
use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use image::ImageFormat;
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::drawing::{self, ProcessedDrawing};
use crate::{AppState, ServerEvent, read_room_state};

const RETRY: &str =
    "Try again. Put the Drawing on light paper, use dark lines, and take a clear picture.";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Character {
    id: String,
    name: String,
    rig_type: String,
    slot: Option<u8>,
    drawing_url: String,
    texture_url: String,
    rig_url: String,
}

impl Character {
    fn new(
        id: String,
        name: String,
        rig_type: String,
        slot: Option<u8>,
        drawing_file: &str,
    ) -> Self {
        Self {
            drawing_url: format!("/characters/{id}/{drawing_file}"),
            texture_url: format!("/characters/{id}/cutout.png"),
            rig_url: format!("/characters/{id}/rig.json"),
            id,
            name,
            rig_type,
            slot,
        }
    }
}

pub(super) fn read_stage(conn: &Connection) -> Result<Vec<Character>> {
    let mut statement = conn.prepare(
        "SELECT id, name, rig_type, slot, drawing_file
         FROM characters WHERE slot IS NOT NULL ORDER BY slot",
    )?;
    let characters = statement.query_map([], |row| {
        Ok(Character::new(
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            &row.get::<_, String>(4)?,
        ))
    })?;
    Ok(characters.collect::<rusqlite::Result<_>>()?)
}

type UploadError = (StatusCode, &'static str);

pub(super) async fn upload(
    State(state): State<AppState>,
    mut form: Multipart,
) -> Result<(StatusCode, Json<Character>), UploadError> {
    let permit = state
        .drawing_workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "The Stage is busy. Try again in a moment.",
            )
        })?;
    let mut name = None;
    let mut bytes = None;
    while let Some(field) = form.next_field().await.map_err(multipart_error)? {
        match field.name() {
            Some("drawing") if bytes.is_none() => {
                bytes = Some(field.bytes().await.map_err(multipart_error)?);
            }
            Some("name") if name.is_none() => {
                let value = field.text().await.map_err(multipart_error)?;
                name = Some(value.trim().chars().take(40).collect::<String>());
            }
            _ => {}
        }
    }
    let bytes = bytes.ok_or((StatusCode::UNPROCESSABLE_ENTITY, RETRY))?;
    let name = name
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "New Character".to_owned());

    let character = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let cutout = drawing::process(&bytes, state.pose_detector.as_ref())
            .ok_or((StatusCode::UNPROCESSABLE_ENTITY, RETRY))?;
        let character = save(&state, name, &bytes, cutout).map_err(|err| {
            tracing::error!(%err, "Could not save Character");
            save_error()
        })?;
        Ok(character)
    })
    .await
    .map_err(|err| {
        tracing::error!(%err, "Drawing worker failed");
        save_error()
    })??;
    Ok((StatusCode::CREATED, Json(character)))
}

fn multipart_error(err: axum::extract::multipart::MultipartError) -> UploadError {
    (err.status(), RETRY)
}

fn save_error() -> UploadError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Could not save the Character. Try again.",
    )
}

fn save(
    state: &AppState,
    name: String,
    bytes: &[u8],
    cutout: ProcessedDrawing,
) -> Result<Character> {
    let id = format!("{:032x}", rand::random::<u128>());
    let directory = state.config.data_dir.join("characters").join(&id);
    fs::create_dir(&directory)?;
    let result = write_assets(&directory, bytes, &cutout)
        .and_then(|drawing_file| register(state, id, name, drawing_file, cutout.rig.kind()));
    if result.is_err()
        && let Err(err) = fs::remove_dir_all(&directory)
    {
        tracing::warn!(%err, "Could not remove incomplete Character assets");
    }
    result
}

fn write_assets(directory: &Path, bytes: &[u8], cutout: &ProcessedDrawing) -> Result<&'static str> {
    let drawing_file = match cutout.format {
        ImageFormat::Jpeg => "drawing.jpg",
        _ => "drawing.png",
    };
    fs::write(directory.join(drawing_file), bytes)?;
    cutout.texture.save(directory.join("cutout.png"))?;
    serde_json::to_writer(fs::File::create(directory.join("rig.json"))?, &cutout.rig)?;
    Ok(drawing_file)
}

fn register(
    state: &AppState,
    id: String,
    name: String,
    drawing_file: &str,
    rig_type: &str,
) -> Result<Character> {
    let mut conn = state
        .db
        .lock()
        .map_err(|_| anyhow::anyhow!("Room database lock failed"))?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut filled = [false; 10];
    {
        let mut statement = tx.prepare("SELECT slot FROM characters WHERE slot IS NOT NULL")?;
        for slot in statement.query_map([], |row| row.get::<_, usize>(0))? {
            filled[slot?] = true;
        }
    }
    let slot = filled
        .iter()
        .position(|occupied| !occupied)
        .map(|slot| slot as u8);
    let character = Character::new(id, name, rig_type.to_owned(), slot, drawing_file);
    tx.execute(
        "INSERT INTO characters (id, name, rig_type, drawing_file, slot) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![character.id, character.name, character.rig_type, drawing_file, character.slot],
    )?;
    let room = read_room_state(&tx, &state.config)?;
    let event = serde_json::to_string(&ServerEvent::RoomState { room })?;
    tx.commit()?;
    let _ = state.tx.send(event);
    Ok(character)
}
