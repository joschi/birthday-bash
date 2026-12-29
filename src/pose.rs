use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow, ensure};
use image::{RgbImage, imageops};
use ort::session::Session;
use ort::value::{Tensor, TensorElementType, ValueType};

const KEYPOINT_COUNT: usize = 17;
const OUTPUT_CHANNELS: usize = 5 + KEYPOINT_COUNT * 3;
const MIN_DETECTION_CONFIDENCE: f32 = 0.55;
const DETECTION_CONFIDENCE_METADATA: &str = "birthday_bash_min_detection_confidence";
const MIN_KEYPOINT_CONFIDENCE: f32 = 0.35;
const MIN_VISIBLE_KEYPOINTS: usize = 8;

// These indices follow COCO keypoint order.
#[derive(Clone, Copy)]
pub(super) enum Joint {
    Nose,
    LeftEye,
    RightEye,
    LeftEar,
    RightEar,
    LeftShoulder,
    RightShoulder,
    LeftElbow,
    RightElbow,
    LeftWrist,
    RightWrist,
    LeftHip,
    RightHip,
    LeftKnee,
    RightKnee,
    LeftAnkle,
    RightAnkle,
}

/// Detection boundary for a normalized RGB Drawing.
pub trait PoseDetector: Send + Sync {
    fn detect(&self, drawing: &RgbImage) -> Result<Option<PoseDetection>>;
}

/// The most confident humanoid detection in a Drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct PoseDetection {
    pub bounds: BoundingBox,
    pub confidence: f32,
    /// Keypoints in COCO order.
    pub keypoints: [Keypoint; KEYPOINT_COUNT],
}

impl PoseDetection {
    pub(super) fn is_confident(&self) -> bool {
        self.has_confident_keypoints_in(|_| true)
    }

    fn is_valid(&self) -> bool {
        (MIN_DETECTION_CONFIDENCE..=1.0).contains(&self.confidence)
            && self.keypoints.iter().all(|point| {
                point.x.is_finite()
                    && point.y.is_finite()
                    && (0.0..=1.0).contains(&point.confidence)
            })
    }

    pub(super) fn has_confident_torso(&self, includes: impl Fn(&Keypoint) -> bool) -> bool {
        use Joint::*;

        self.is_valid()
            && [LeftShoulder, RightShoulder, LeftHip, RightHip]
                .iter()
                .filter(|&&joint| {
                    let point = &self.keypoints[joint as usize];
                    point.is_confident() && includes(point)
                })
                .count()
                >= 3
    }

    pub(super) fn has_confident_keypoints_in(&self, includes: impl Fn(&Keypoint) -> bool) -> bool {
        use Joint::*;

        if !self.is_valid() {
            return false;
        }
        let visible = self
            .keypoints
            .map(|point| point.is_confident() && includes(&point));
        let limbs = [
            [LeftElbow, LeftWrist],
            [RightElbow, RightWrist],
            [LeftKnee, LeftAnkle],
            [RightKnee, RightAnkle],
        ];
        visible.iter().filter(|&&value| value).count() >= MIN_VISIBLE_KEYPOINTS
            && limbs
                .iter()
                .all(|limb| limb.iter().any(|&joint| visible[joint as usize]))
    }
}

/// Box edges in Drawing pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
}

impl Keypoint {
    pub(super) fn is_confident(&self) -> bool {
        self.confidence >= MIN_KEYPOINT_CONFIDENCE
    }
}

/// Pose detector for the static, single-class YOLOv8 ONNX export.
pub struct OrtPoseDetector {
    session: Mutex<Session>,
    input_size: u32,
    min_detection_confidence: f32,
}

impl OrtPoseDetector {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let session = load_session(path)
            .with_context(|| format!("Cannot load pose model {}", path.display()))?;
        let [input] = session.inputs() else {
            anyhow::bail!("Expected one pose model input");
        };
        let ValueType::Tensor {
            ty: TensorElementType::Float32,
            shape,
            ..
        } = input.dtype()
        else {
            anyhow::bail!("Expected a float32 pose model input");
        };
        let [1, 3, height, width] = &shape[..] else {
            anyhow::bail!("Expected pose model input shape [1, 3, height, width]");
        };
        ensure!(
            height == width && (32..=640).contains(width),
            "Expected a static square pose model input up to 640 pixels"
        );
        let input_size = *width as u32;
        let min_detection_confidence =
            if let Some(value) = session.metadata()?.custom(DETECTION_CONFIDENCE_METADATA) {
                let confidence: f32 = value.parse().context("Invalid pose detection cutoff")?;
                ensure!(
                    (MIN_DETECTION_CONFIDENCE..=1.0).contains(&confidence),
                    "Pose detection cutoff must be between {MIN_DETECTION_CONFIDENCE} and 1.0"
                );
                confidence
            } else {
                MIN_DETECTION_CONFIDENCE
            };
        Ok(Self {
            session: Mutex::new(session),
            input_size,
            min_detection_confidence,
        })
    }
}

fn load_session(path: &Path) -> ort::Result<Session> {
    let environment = ort::init().build()?;
    let mut builder = Session::builder(&environment)?
        .with_intra_threads(4)
        .map_err(ort::Error::<()>::from)?;
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let coreml = ort::ep::CoreML::default()
            .with_model_format(ort::ep::coreml::ModelFormat::MLProgram)
            .build()
            .error_on_failure();
        let session = builder
            .clone()
            .with_execution_providers([coreml])
            .map_err(ort::Error::<()>::from)
            .and_then(|mut builder| builder.commit_from_file(path));
        match session {
            Ok(session) => return Ok(session),
            Err(error) => tracing::warn!(%error, "Cannot load pose model with CoreML. Using CPU."),
        }
    }
    builder.commit_from_file(path)
}

impl PoseDetector for OrtPoseDetector {
    fn detect(&self, drawing: &RgbImage) -> Result<Option<PoseDetection>> {
        ensure!(drawing.width() > 0 && drawing.height() > 0, "Empty Drawing");
        let pose = self.detect_once(drawing)?;
        if pose.is_some() || drawing.width() <= drawing.height() {
            return Ok(pose);
        }

        // A portrait Drawing can arrive sideways with no orientation tag.
        if let Some(mut pose) = self.detect_once(&imageops::rotate270(drawing))? {
            let width = drawing.width() as f32;
            let BoundingBox {
                left,
                top,
                right,
                bottom,
            } = pose.bounds;
            pose.bounds = BoundingBox {
                left: width - bottom,
                top: left,
                right: width - top,
                bottom: right,
            };
            for point in &mut pose.keypoints {
                (point.x, point.y) = (width - point.y, point.x);
            }
            return Ok(Some(pose));
        }

        let pose = self.detect_once(&imageops::rotate90(drawing))?;
        Ok(pose.map(|mut pose| {
            let height = drawing.height() as f32;
            let BoundingBox {
                left,
                top,
                right,
                bottom,
            } = pose.bounds;
            pose.bounds = BoundingBox {
                left: top,
                top: height - right,
                right: bottom,
                bottom: height - left,
            };
            for point in &mut pose.keypoints {
                (point.x, point.y) = (point.y, height - point.x);
            }
            pose
        }))
    }
}

impl OrtPoseDetector {
    fn detect_once(&self, drawing: &RgbImage) -> Result<Option<PoseDetection>> {
        let (width, height) = (drawing.width(), drawing.height());
        let scale = self.input_size as f32 / width.max(height) as f32;
        let resized_width = ((width as f32 * scale).round() as u32).max(1);
        let resized_height = ((height as f32 * scale).round() as u32).max(1);
        let pad_x = (self.input_size - resized_width) / 2;
        let pad_y = (self.input_size - resized_height) / 2;
        let resized = imageops::resize(
            drawing,
            resized_width,
            resized_height,
            imageops::FilterType::Triangle,
        );
        let side = self.input_size as usize;
        let plane_size = side * side;
        let mut pixels = vec![114.0 / 255.0; 3 * plane_size];
        for (x, y, pixel) in resized.enumerate_pixels() {
            let offset = ((y + pad_y) as usize * side) + (x + pad_x) as usize;
            for (channel, sample) in pixel.0.into_iter().enumerate() {
                pixels[channel * plane_size + offset] = f32::from(sample) / 255.0;
            }
        }

        let input = Tensor::from_array(([1, 3, side, side], pixels))?;
        let mut session = self
            .session
            .lock()
            .map_err(|_| anyhow!("Pose session lock failed"))?;
        let outputs = session.run(ort::inputs![input])?;
        ensure!(outputs.len() == 1, "Expected one pose model output");
        let (shape, values) = outputs[0].try_extract_tensor::<f32>()?;
        let [1, channels, candidates] = &shape[..] else {
            anyhow::bail!("Expected pose output shape [1, channels, candidates]");
        };
        ensure!(
            *channels as usize == OUTPUT_CHANNELS && *candidates > 0,
            "Expected YOLO output for one class and 17 keypoints"
        );
        let candidates = *candidates as usize;
        let mut best = None::<PoseDetection>;
        let mut partial = None::<PoseDetection>;
        let x = |coordinate: f32| {
            ((coordinate - pad_x as f32) * width as f32 / resized_width as f32)
                .clamp(0.0, width as f32)
        };
        let y = |coordinate: f32| {
            ((coordinate - pad_y as f32) * height as f32 / resized_height as f32)
                .clamp(0.0, height as f32)
        };
        for candidate in 0..candidates {
            let value = |channel: usize| values[channel * candidates + candidate];
            let confidence = value(4);
            if !(self.min_detection_confidence..=1.0).contains(&confidence)
                || best
                    .as_ref()
                    .is_some_and(|pose| pose.confidence >= confidence)
            {
                continue;
            }

            let [cx, cy, w, h] = std::array::from_fn(&value);
            if [cx, cy, w, h]
                .iter()
                .any(|coordinate| !coordinate.is_finite())
            {
                continue;
            }
            let bounds = BoundingBox {
                left: x(cx - w / 2.0),
                top: y(cy - h / 2.0),
                right: x(cx + w / 2.0),
                bottom: y(cy + h / 2.0),
            };
            let keypoints = std::array::from_fn(|index| {
                let start = 5 + index * 3;
                Keypoint {
                    x: x(value(start)),
                    y: y(value(start + 1)),
                    confidence: value(start + 2),
                }
            });
            let pose = PoseDetection {
                bounds,
                confidence,
                keypoints,
            };
            if bounds.left < bounds.right && bounds.top < bounds.bottom {
                if pose.is_confident() {
                    best = Some(pose);
                } else if best.is_none()
                    && pose.has_confident_torso(|_| true)
                    && partial
                        .as_ref()
                        .is_none_or(|other| other.confidence < confidence)
                {
                    partial = Some(pose);
                }
            }
        }
        Ok(best.or(partial))
    }
}

/// Detector for the server skeleton and tests.
#[derive(Debug, Default)]
pub struct StubPoseDetector;

impl PoseDetector for StubPoseDetector {
    fn detect(&self, _: &RgbImage) -> Result<Option<PoseDetection>> {
        Ok(None)
    }
}
