use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use anyhow::Result;
use axum::Json;
use axum::extract::{Multipart, Path as AxumPath, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::character::{
    self, DRAWING_JPEG, DRAWING_PNG, EditTarget, Publication, RIG_FILE, SavedCharacter,
    TEXTURE_FILE, UploadError, drawing_permit, drawing_request, internal_error, random_id,
};
use crate::drawing;
use crate::rig::fitting::{self, FitMode, FitSettings, ProcessedDrawing};
use crate::rig::{Bone, RigKind};

const MISSING: UploadError = (
    StatusCode::NOT_FOUND,
    "This preview is unavailable. Select the Drawing again.",
);
const RETRY: UploadError = (
    StatusCode::UNPROCESSABLE_ENTITY,
    "Try again. Check the cutout sensitivity or take a clear picture of the Drawing.",
);

#[derive(Serialize)]
pub(super) struct Preview {
    id: String,
    revision: String,
    texture_url: String,
    rig_type: RigKind,
    bones: Vec<Bone>,
    uncertain_joints: Vec<&'static str>,
    origin: [u32; 2],
    drawing_size: [u32; 2],
}

#[derive(Serialize, Deserialize)]
struct Revision {
    rig_type: RigKind,
    update_character: Option<bool>,
}

#[derive(Deserialize)]
pub(super) struct UploadOptions {
    update_character: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct PreviewOptions {
    rotation_steps: u8,
    threshold_offset: i16,
    rig_type: Option<RigKind>,
    update_character: Option<bool>,
    nudged_joints: HashMap<String, [f64; 2]>,
}

fn fit_mode(update_character: Option<bool>) -> FitMode {
    if update_character == Some(false) {
        FitMode::NewCharacter
    } else {
        FitMode::Original
    }
}

pub(super) async fn upload(
    State(state): State<AppState>,
    Query(options): Query<UploadOptions>,
    form: Multipart,
) -> Result<(StatusCode, Json<Preview>), UploadError> {
    let _request = drawing_request(&state)?;
    let (bytes, _) = character::read_upload(form).await?;
    let permit = drawing_permit(&state).await?;
    let preview = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let (drawing, format) = drawing::normalize(&bytes).ok_or(RETRY)?;
        let id = random_id();
        let directory = state.config.data_dir.join("previews").join(&id);
        let cutout = fitting::fit(
            drawing.clone(),
            state.pose_detector.as_ref(),
            &FitSettings::default(),
            fit_mode(options.update_character),
        )
        .ok_or(RETRY)?;
        fs::create_dir(&directory).map_err(internal_error)?;
        let cache = || -> Result<()> {
            fs::write(directory.join(character::drawing_file(format)), bytes)?;
            drawing.save(directory.join("normalized.png"))?;
            Ok(())
        };
        let result = cache()
            .map_err(internal_error)
            .and_then(|()| write_preview(&directory, id, cutout, options.update_character));
        if result.is_err() {
            remove_failed_assets(&directory);
        }
        result
    })
    .await
    .map_err(internal_error)??;
    Ok((StatusCode::CREATED, Json(preview)))
}

pub(super) async fn reprocess(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(options): Json<PreviewOptions>,
) -> Result<Json<Preview>, UploadError> {
    validate_id(&id)?;
    let mode = fit_mode(options.update_character);
    if options.rotation_steps > 3
        || !(-30..=30).contains(&options.threshold_offset)
        || options.nudged_joints.len() > 17
        || options.rig_type.is_some_and(|kind| !mode.allows(kind))
    {
        return Err((StatusCode::BAD_REQUEST, "Check the preview settings."));
    }
    let _request = drawing_request(&state)?;
    let permit = drawing_permit(&state).await?;
    let settings = FitSettings {
        rotation_steps: options.rotation_steps,
        threshold_offset: options.threshold_offset,
        rig_type: options.rig_type,
        nudged_joints: options.nudged_joints,
    };
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let draft = state.config.data_dir.join("previews").join(&id);
        let drawing = image::ImageReader::open(draft.join("normalized.png"))
            .map_err(preview_io_error)?
            .decode()
            .map_err(internal_error)?
            .into_rgba8();
        let cutout =
            fitting::fit(drawing, state.pose_detector.as_ref(), &settings, mode).ok_or(RETRY)?;
        write_preview(&draft, id, cutout, options.update_character).map(Json)
    })
    .await
    .map_err(internal_error)?
}

pub(super) async fn texture(
    State(state): State<AppState>,
    AxumPath((id, revision)): AxumPath<(String, String)>,
) -> Result<impl IntoResponse, UploadError> {
    validate_id(&id)?;
    validate_id(&revision)?;
    let path = state
        .config
        .data_dir
        .join("previews")
        .join(id)
        .join(revision)
        .join(TEXTURE_FILE);
    let png = tokio::fs::read(path).await.map_err(preview_io_error)?;
    Ok(([(header::CONTENT_TYPE, "image/png")], png))
}

fn write_preview(
    draft: &Path,
    id: String,
    cutout: ProcessedDrawing,
    update_character: Option<bool>,
) -> Result<Preview, UploadError> {
    let revision = random_id();
    let directory = draft.join(&revision);
    fs::create_dir(&directory).map_err(internal_error)?;
    let metadata = Revision {
        rig_type: cutout.rig.kind,
        update_character,
    };
    let write = || -> Result<()> {
        character::write_rig(&directory, &cutout)?;
        serde_json::to_writer(
            fs::File::create(directory.join("revision.json"))?,
            &metadata,
        )?;
        Ok(())
    };
    if let Err(err) = write() {
        remove_failed_assets(&directory);
        return Err(internal_error(err));
    }

    Ok(Preview {
        texture_url: format!("/previews/{id}/{revision}/{TEXTURE_FILE}"),
        id,
        revision,
        rig_type: metadata.rig_type,
        bones: cutout.rig.bones,
        uncertain_joints: cutout.rig.uncertain_joints,
        origin: cutout.origin,
        drawing_size: cutout.drawing_size,
    })
}

#[derive(Deserialize)]
pub(super) struct Commit {
    revision: String,
    submission: String,
    name: String,
    target: Option<EditTarget>,
}

pub(super) async fn commit(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(commit): Json<Commit>,
) -> Result<(StatusCode, Json<SavedCharacter>), UploadError> {
    validate_id(&id)?;
    validate_id(&commit.revision)?;
    validate_id(&commit.submission)?;
    let saved = tokio::task::spawn_blocking(move || {
        let draft = state.config.data_dir.join("previews").join(&id);
        let revision = draft.join(&commit.revision);
        let metadata: Revision = serde_json::from_reader(
            fs::File::open(revision.join("revision.json")).map_err(preview_io_error)?,
        )
        .map_err(internal_error)?;
        let updating = commit.target.is_some();
        if !fit_mode(Some(updating)).allows(metadata.rig_type)
            || metadata
                .update_character
                .is_some_and(|update| update != updating)
        {
            return Err((
                StatusCode::BAD_REQUEST,
                "Refresh the preview and try again.",
            ));
        }
        let drawing_file = if draft.join(DRAWING_JPEG).is_file() {
            DRAWING_JPEG
        } else {
            DRAWING_PNG
        };
        character::persist(
            &state,
            Publication {
                name: commit.name,
                drawing_file,
                rig_kind: metadata.rig_type,
                target: commit.target,
                submission: Some(format!("{id}/{}", commit.submission)),
            },
            |directory| {
                fs::copy(draft.join(drawing_file), directory.join(drawing_file))?;
                for file in [TEXTURE_FILE, RIG_FILE] {
                    fs::copy(revision.join(file), directory.join(file))?;
                }
                Ok(())
            },
        )
    })
    .await
    .map_err(internal_error)??;
    Ok((StatusCode::CREATED, Json(saved)))
}

fn validate_id(id: &str) -> Result<(), UploadError> {
    if character::is_asset_id(id) {
        Ok(())
    } else {
        Err(MISSING)
    }
}

fn preview_io_error(err: io::Error) -> UploadError {
    if err.kind() == io::ErrorKind::NotFound {
        MISSING
    } else {
        internal_error(err)
    }
}

fn remove_failed_assets(directory: &Path) {
    if let Err(err) = fs::remove_dir_all(directory) {
        tracing::warn!(%err, "Could not remove incomplete preview assets");
    }
}
