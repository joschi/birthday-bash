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

use crate::drawing;
use crate::rig::RigKind;
use crate::rig::fitting::{self, FitMode, FitSettings, ProcessedDrawing};
use crate::{AppState, commit_room_change};

const RETRY: &str =
    "Try again. Put the Drawing on light paper, use dark lines, and take a clear picture.";
pub(super) const DRAWING_JPEG: &str = "drawing.jpg";
pub(super) const DRAWING_PNG: &str = "drawing.png";
pub(super) const TEXTURE_FILE: &str = "cutout.png";
pub(super) const RIG_FILE: &str = "rig.json";
const ASSET_URL_PREFIX: &str = "/characters/";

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
            drawing_url: format!("{ASSET_URL_PREFIX}{asset_id}/{drawing_file}"),
            texture_url: format!("{ASSET_URL_PREFIX}{asset_id}/{TEXTURE_FILE}"),
            rig_url: format!("{ASSET_URL_PREFIX}{asset_id}/{RIG_FILE}"),
            id,
            name,
            rig_type,
            slot,
        }
    }
}

pub(super) fn read_stage(conn: &Connection) -> Result<Vec<Character>> {
    read_characters(conn, false)
}

pub(super) fn read_roster(conn: &Connection) -> Result<Vec<Character>> {
    read_characters(conn, true)
}

fn read_characters(conn: &Connection, include_backstage: bool) -> Result<Vec<Character>> {
    let mut statement = conn.prepare(
        "SELECT id, name, rig_type, slot, drawing_file, COALESCE(asset_id, id)
         FROM characters WHERE ?1 OR slot IS NOT NULL
         ORDER BY slot NULLS LAST, created_at, id",
    )?;
    let characters = statement.query_map([include_backstage], |row| {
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
    let _request = drawing_request(&state)?;
    let (bytes, name) = read_upload(form).await?;
    let permit = drawing_permit(&state).await?;
    let character = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let unreadable = (StatusCode::UNPROCESSABLE_ENTITY, RETRY);
        let (drawing, format) = drawing::normalize(&bytes).ok_or(unreadable)?;
        let cutout = fitting::fit(
            drawing,
            state.pose_detector.as_ref(),
            &FitSettings::default(),
            FitMode::Original,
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

pub(super) fn drawing_request(state: &AppState) -> Result<OwnedSemaphorePermit, UploadError> {
    state
        .drawing_requests
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "The Stage is busy. Try again in a moment.",
            )
        })
}

pub(super) async fn drawing_permit(state: &AppState) -> Result<OwnedSemaphorePermit, UploadError> {
    state
        .drawing_workers
        .clone()
        .acquire_owned()
        .await
        .map_err(internal_error)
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

const UNAVAILABLE: UploadError = (
    StatusCode::NOT_FOUND,
    "This Character is unavailable. Select Create New Character to send this Drawing.",
);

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
        let mut saved = serde_json::from_str::<Option<SavedCharacter>>(&saved)
            .map_err(internal_error)?
            .ok_or(UNAVAILABLE)?;
        saved.character.slot = tx
            .query_row(
                "SELECT slot FROM characters WHERE id = ?1",
                [&saved.character.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(internal_error)?
            .ok_or(UNAVAILABLE)?;
        return Ok(Registration::Replayed(saved));
    }
    let (id, slot, edit_key) = if let Some(target) = target {
        let slot = tx
            .query_row(
                "SELECT slot FROM characters WHERE id = ?1 AND edit_key = ?2",
                params![target.id, target.edit_key],
                |row| row.get::<_, Option<u8>>(0),
            )
            .optional()
            .map_err(internal_error)?
            .ok_or(UNAVAILABLE)?;
        tx.execute(
            "UPDATE characters SET name = ?2, rig_type = ?3, drawing_file = ?4,
             asset_id = ?5, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![target.id, name, rig_type, drawing_file, asset_id],
        )
        .map_err(internal_error)?;
        (target.id, slot, target.edit_key)
    } else {
        let slot = next_stage_position(&tx).map_err(internal_error)?;
        let edit_key = random_id();
        tx.execute(
            "INSERT INTO characters (id, name, rig_type, drawing_file, slot, edit_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![asset_id, name, rig_type, drawing_file, slot, edit_key],
        )
        .map_err(internal_error)?;
        (asset_id.to_owned(), slot, edit_key)
    };
    track_assets(&tx, &id, asset_id).map_err(internal_error)?;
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
    commit_room_change(state, tx).map_err(internal_error)?;
    Ok(Registration::Published(saved))
}

pub(super) fn next_stage_position(conn: &Connection) -> Result<Option<u8>> {
    let count = compact_stage_order(conn)?;
    Ok((count < 10).then_some(count))
}

pub(super) fn compact_stage_order(conn: &Connection) -> Result<u8> {
    let positions = conn
        .prepare("SELECT slot FROM characters WHERE slot IS NOT NULL ORDER BY slot")?
        .query_map([], |row| row.get::<_, u8>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (index, &old) in (0u8..).zip(&positions) {
        if index != old {
            conn.execute(
                "UPDATE characters SET slot = ?1 WHERE slot = ?2",
                params![index, old],
            )?;
        }
    }
    Ok(positions.len() as u8)
}

pub(super) fn init_assets(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name = 'character_assets')",
        [],
        |row| row.get(0),
    )?;
    if exists {
        return Ok(());
    }

    tx.execute_batch(
        "CREATE TABLE character_assets (
            asset_id TEXT PRIMARY KEY NOT NULL,
            character_id TEXT NOT NULL
        );
        CREATE INDEX character_assets_owner ON character_assets (character_id);
        INSERT INTO character_assets (asset_id, character_id)
        SELECT id, id FROM characters
        UNION SELECT COALESCE(asset_id, id), id FROM characters;",
    )?;
    {
        let mut statement = tx.prepare(
            "SELECT response FROM preview_commits
             WHERE json_extract(response, '$.id') IN (SELECT id FROM characters)",
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let saved: SavedCharacter = serde_json::from_str(&row.get::<_, String>(0)?)?;
            let texture_url = saved.character.texture_url;
            if let Some((id, _)) = texture_url
                .strip_prefix(ASSET_URL_PREFIX)
                .and_then(|path| path.split_once('/'))
                && is_asset_id(id)
            {
                track_assets(&tx, &saved.character.id, id)?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

fn track_assets(conn: &Connection, character_id: &str, asset_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO character_assets (asset_id, character_id) VALUES (?1, ?2)",
        params![asset_id, character_id],
    )?;
    Ok(())
}

pub(super) fn delete_record(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    if conn.execute("DELETE FROM characters WHERE id = ?1", [id])? == 0 {
        return conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_assets WHERE character_id = ?1)",
            [id],
            |row| row.get(0),
        );
    }
    conn.execute(
        "UPDATE preview_commits SET response = 'null' WHERE json_extract(response, '$.id') = ?1",
        [id],
    )?;
    Ok(true)
}

pub(super) fn purge_deleted_assets(
    conn: &Connection,
    characters_dir: &Path,
    character_id: Option<&str>,
) -> Result<()> {
    let ids = conn
        .prepare(
            "SELECT asset_id FROM character_assets AS asset
             WHERE (?1 IS NULL OR asset.character_id = ?1)
             AND NOT EXISTS (SELECT 1 FROM characters WHERE id = asset.character_id)",
        )?
        .query_map([character_id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut result = Ok(());
    for id in ids {
        if is_asset_id(&id)
            && let Err(error) = fs::remove_dir_all(characters_dir.join(&id))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            result = Err(error.into());
            continue;
        }
        conn.execute("DELETE FROM character_assets WHERE asset_id = ?1", [id])?;
    }
    result
}
