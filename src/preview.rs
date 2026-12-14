use std::fs;
use std::io;
use std::path::Path;

use anyhow::Result;
use axum::Json;
use axum::extract::{Multipart, Path as AxumPath, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::character::{
    self, EditTarget, SavedCharacter, UploadError, drawing_permit, internal_error, random_id,
};
use crate::drawing::{self, PreviewOptions};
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
    rig_url: String,
    rig_type: RigKind,
    bones: Vec<Bone>,
    origin: [u32; 2],
    drawing_size: [u32; 2],
}

#[derive(Serialize, Deserialize)]
struct Revision {
    jpeg: bool,
    rig_type: RigKind,
}

pub(super) async fn upload(
    State(state): State<AppState>,
    form: Multipart,
) -> Result<(StatusCode, Json<Preview>), UploadError> {
    let permit = drawing_permit(&state)?;
    let (bytes, _) = character::read_upload(form).await?;
    let preview = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let id = random_id();
        let directory = state.config.data_dir.join("previews").join(&id);
        let preview = bake(&state, id, &bytes, &PreviewOptions::default())?;
        if let Err(err) = fs::write(directory.join("drawing"), bytes) {
            remove_failed_assets(&directory);
            return Err(internal_error(err));
        }
        Ok(preview)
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
    if options.rotation_steps > 3
        || !(-30..=30).contains(&options.threshold_offset)
        || options.nudged_joints.len() > 17
    {
        return Err((StatusCode::BAD_REQUEST, "Check the preview settings."));
    }
    let permit = drawing_permit(&state)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let bytes = fs::read(
            state
                .config
                .data_dir
                .join("previews")
                .join(&id)
                .join("drawing"),
        )
        .map_err(preview_io_error)?;
        bake(&state, id, &bytes, &options).map(Json)
    })
    .await
    .map_err(internal_error)?
}

fn bake(
    state: &AppState,
    id: String,
    bytes: &[u8],
    options: &PreviewOptions,
) -> Result<Preview, UploadError> {
    let cutout = drawing::process(bytes, state.pose_detector.as_ref(), options).ok_or(RETRY)?;
    let revision = random_id();
    let directory = state
        .config
        .data_dir
        .join("previews")
        .join(&id)
        .join(&revision);
    fs::create_dir_all(&directory).map_err(internal_error)?;
    let metadata = Revision {
        jpeg: cutout.format == image::ImageFormat::Jpeg,
        rig_type: cutout.rig.kind,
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
        texture_url: format!("/previews/{id}/{revision}/cutout.png"),
        rig_url: format!("/previews/{id}/{revision}/rig.json"),
        id,
        revision,
        rig_type: metadata.rig_type,
        bones: cutout.rig.bones,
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
        let drawing_file = if metadata.jpeg {
            "drawing.jpg"
        } else {
            "drawing.png"
        };
        character::persist(
            &state,
            &commit.name,
            drawing_file,
            metadata.rig_type.as_str(),
            commit.target,
            Some(&format!("{id}/{}", commit.submission)),
            |directory| {
                fs::hard_link(draft.join("drawing"), directory.join(drawing_file))?;
                for file in ["cutout.png", "rig.json"] {
                    fs::hard_link(revision.join(file), directory.join(file))?;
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
    if id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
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
