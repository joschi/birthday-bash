use std::fs;
use std::path::Path;

use anyhow::Result;
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use image::ImageFormat;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedSemaphorePermit;

use crate::drawing::{self, PreviewOptions, ProcessedDrawing};
use crate::rig::RigKind;
use crate::{AppState, ServerEvent, read_room_state};

const RETRY: &str =
    "Try again. Put the Drawing on light paper, use dark lines, and take a clear picture.";
pub(super) const DRAWING_JPEG: &str = "drawing.jpg";
pub(super) const DRAWING_PNG: &str = "drawing.png";
pub(super) const TEXTURE_FILE: &str = "cutout.png";
pub(super) const RIG_FILE: &str = "rig.json";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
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
        asset_id: &str,
    ) -> Self {
        Self {
            drawing_url: format!("/characters/{asset_id}/{drawing_file}"),
            texture_url: format!("/characters/{asset_id}/{TEXTURE_FILE}"),
            rig_url: format!("/characters/{asset_id}/{RIG_FILE}"),
            id,
            name,
            rig_type,
            slot,
        }
    }
}

pub(super) fn read_stage(conn: &Connection) -> Result<Vec<Character>> {
    let mut statement = conn.prepare(
        "SELECT id, name, rig_type, slot, drawing_file, COALESCE(asset_id, id)
         FROM characters WHERE slot IS NOT NULL ORDER BY slot",
    )?;
    let characters = statement.query_map([], |row| {
        Ok(Character::new(
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            &row.get::<_, String>(4)?,
            &row.get::<_, String>(5)?,
        ))
    })?;
    Ok(characters.collect::<rusqlite::Result<_>>()?)
}

pub(super) type UploadError = (StatusCode, &'static str);

pub(super) async fn upload(
    State(state): State<AppState>,
    form: Multipart,
) -> Result<(StatusCode, Json<Character>), UploadError> {
    let permit = drawing_permit(&state)?;
    let (bytes, name) = read_upload(form).await?;
    let character = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let unreadable = (StatusCode::UNPROCESSABLE_ENTITY, RETRY);
        let (drawing, format) = drawing::normalize(&bytes).ok_or(unreadable)?;
        let cutout = drawing::process(
            drawing,
            state.pose_detector.as_ref(),
            &PreviewOptions::default(),
        )
        .ok_or(unreadable)?;
        let drawing_file = drawing_file(format);
        persist(
            &state,
            Publication {
                name,
                drawing_file,
                rig_kind: cutout.rig.kind,
                target: None,
                submission: None,
            },
            |directory| {
                fs::write(directory.join(drawing_file), &bytes)?;
                write_rig(directory, &cutout)
            },
        )
        .map(|saved| saved.character)
    })
    .await
    .map_err(internal_error)??;
    Ok((StatusCode::CREATED, Json(character)))
}

pub(super) async fn read_upload(mut form: Multipart) -> Result<(Bytes, String), UploadError> {
    let mut name = None;
    let mut bytes = None;
    while let Some(field) = form.next_field().await.map_err(multipart_error)? {
        match field.name() {
            Some("drawing") if bytes.is_none() => {
                bytes = Some(field.bytes().await.map_err(multipart_error)?);
            }
            Some("name") if name.is_none() => {
                let value = field.text().await.map_err(multipart_error)?;
                name = Some(value);
            }
            _ => {}
        }
    }
    let bytes = bytes.ok_or((StatusCode::UNPROCESSABLE_ENTITY, RETRY))?;
    Ok((bytes, character_name(name.as_deref().unwrap_or_default())))
}

pub(super) fn drawing_permit(state: &AppState) -> Result<OwnedSemaphorePermit, UploadError> {
    state
        .drawing_workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "The Stage is busy. Try again in a moment.",
            )
        })
}

fn character_name(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        "New Character".to_owned()
    } else {
        name.chars().take(40).collect()
    }
}

fn multipart_error(err: axum::extract::multipart::MultipartError) -> UploadError {
    (err.status(), RETRY)
}

pub(super) fn internal_error(err: impl std::fmt::Display) -> UploadError {
    tracing::error!(%err, "Could not process Drawing or save Character");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Could not save the Character. Try again.",
    )
}

pub(super) fn random_id() -> String {
    format!("{:032x}", rand::random::<u128>())
}

pub(super) fn is_asset_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn drawing_file(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Jpeg => DRAWING_JPEG,
        _ => DRAWING_PNG,
    }
}

pub(super) fn write_rig(directory: &Path, cutout: &ProcessedDrawing) -> Result<()> {
    cutout.texture.save(directory.join(TEXTURE_FILE))?;
    serde_json::to_writer(fs::File::create(directory.join(RIG_FILE))?, &cutout.rig)?;
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct EditTarget {
    id: String,
    edit_key: String,
}

#[derive(Deserialize, Serialize)]
pub(super) struct SavedCharacter {
    #[serde(flatten)]
    character: Character,
    edit_key: String,
}

pub(super) struct Publication {
    pub name: String,
    pub drawing_file: &'static str,
    pub rig_kind: RigKind,
    pub target: Option<EditTarget>,
    pub submission: Option<String>,
}

enum Registration {
    Published(SavedCharacter),
    Replayed(SavedCharacter),
}

pub(super) fn persist(
    state: &AppState,
    publication: Publication,
    write_assets: impl FnOnce(&Path) -> Result<()>,
) -> Result<SavedCharacter, UploadError> {
    let asset_id = random_id();
    let directory = state.config.data_dir.join("characters").join(&asset_id);
    fs::create_dir(&directory).map_err(internal_error)?;
    let result = write_assets(&directory)
        .map_err(internal_error)
        .and_then(|()| register(state, &asset_id, publication));
    if !matches!(&result, Ok(Registration::Published(_)))
        && let Err(err) = fs::remove_dir_all(&directory)
    {
        tracing::warn!(%err, "Could not remove incomplete Character assets");
    }
    result.map(|result| match result {
        Registration::Published(saved) | Registration::Replayed(saved) => saved,
    })
}

fn register(
    state: &AppState,
    asset_id: &str,
    publication: Publication,
) -> Result<Registration, UploadError> {
    let Publication {
        name,
        drawing_file,
        rig_kind,
        target,
        submission,
    } = publication;
    let name = character_name(&name);
    let rig_type = rig_kind.as_str();
    let mut conn = state.db.lock().map_err(internal_error)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(internal_error)?;
    if let Some(submission) = &submission
        && let Some(saved) = tx
            .query_row(
                "SELECT response FROM preview_commits WHERE submission = ?1",
                [submission],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(internal_error)?
    {
        return Ok(Registration::Replayed(
            serde_json::from_str(&saved).map_err(internal_error)?,
        ));
    }
    let (id, slot, edit_key) =
        if let Some(target) = target {
            let slot = tx.query_row(
            "SELECT slot FROM characters WHERE id = ?1 AND edit_key = ?2",
            params![target.id, target.edit_key],
            |row| row.get::<_, Option<u8>>(0),
        ).optional().map_err(internal_error)?.ok_or((
            StatusCode::NOT_FOUND,
            "This Character is unavailable. Select Create New Character to send this Drawing.",
        ))?;
            tx.execute(
                "UPDATE characters SET name = ?2, rig_type = ?3, drawing_file = ?4,
             asset_id = ?5, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                params![target.id, name, rig_type, drawing_file, asset_id],
            )
            .map_err(internal_error)?;
            (target.id, slot, target.edit_key)
        } else {
            let slot = free_slot(&tx).map_err(internal_error)?;
            let edit_key = random_id();
            tx.execute(
                "INSERT INTO characters (id, name, rig_type, drawing_file, slot, edit_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![asset_id, name, rig_type, drawing_file, slot, edit_key],
            )
            .map_err(internal_error)?;
            (asset_id.to_owned(), slot, edit_key)
        };
    let saved = SavedCharacter {
        character: Character::new(id, name, rig_type.to_owned(), slot, drawing_file, asset_id),
        edit_key,
    };
    if let Some(submission) = submission {
        tx.execute(
            "INSERT INTO preview_commits (submission, response) VALUES (?1, ?2)",
            params![
                submission,
                serde_json::to_string(&saved).map_err(internal_error)?
            ],
        )
        .map_err(internal_error)?;
    }
    let room = read_room_state(&tx, &state.config).map_err(internal_error)?;
    let event = serde_json::to_string(&ServerEvent::RoomState { room }).map_err(internal_error)?;
    tx.commit().map_err(internal_error)?;
    let _ = state.tx.send(event);
    Ok(Registration::Published(saved))
}

fn free_slot(conn: &Connection) -> Result<Option<u8>> {
    let mut filled = [false; 10];
    {
        let mut statement = conn.prepare("SELECT slot FROM characters WHERE slot IS NOT NULL")?;
        for slot in statement.query_map([], |row| row.get::<_, usize>(0))? {
            filled[slot?] = true;
        }
    }
    Ok(filled
        .iter()
        .position(|occupied| !occupied)
        .map(|slot| slot as u8))
}
