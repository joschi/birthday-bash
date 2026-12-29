#[cfg(test)]
mod tests;

use std::collections::HashMap;

use image::{DynamicImage, RgbaImage, imageops};

use super::{Bone, JOINTS, Mesh, Rig, RigKind, animal};
use crate::drawing;
use crate::pose::Joint::{self, *};
use crate::{Keypoint, PoseDetection, PoseDetector};

pub(crate) struct ProcessedDrawing {
    pub texture: RgbaImage,
    pub rig: Rig,
    pub origin: [u32; 2],
    pub drawing_size: [u32; 2],
}

#[derive(Default)]
pub(crate) struct FitSettings {
    pub rotation_steps: u8,
    pub threshold_offset: i16,
    pub rig_type: Option<RigKind>,
    pub nudged_joints: HashMap<String, [f64; 2]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FitMode {
    Original,
    NewCharacter,
}

impl FitMode {
    pub(crate) fn allows(self, kind: RigKind) -> bool {
        self == Self::NewCharacter || matches!(kind, RigKind::Humanoid | RigKind::Wobble)
    }

    fn accepts_pose(self, pose: &PoseDetection, includes: impl Fn(&Keypoint) -> bool) -> bool {
        pose.has_confident_keypoints_in(&includes)
            || (self == Self::NewCharacter && pose.has_confident_torso(includes))
    }
}

pub(crate) fn fit(
    drawing: RgbaImage,
    detector: &dyn PoseDetector,
    settings: &FitSettings,
    mode: FitMode,
) -> Option<ProcessedDrawing> {
    if settings.rig_type.is_some_and(|kind| !mode.allows(kind)) {
        return None;
    }
    let drawing = match settings.rotation_steps {
        1 => imageops::rotate90(&drawing),
        2 => imageops::rotate180(&drawing),
        3 => imageops::rotate270(&drawing),
        _ => drawing,
    };
    let pose = match detector.detect(&DynamicImage::ImageRgba8(drawing.clone()).into_rgb8()) {
        Ok(pose) => pose.filter(|pose| mode.accepts_pose(pose, |_| true)),
        Err(error) => {
            tracing::warn!(%error, "Could not detect a pose for the Drawing");
            None
        }
    };
    let (texture, origin) = drawing::cutout(&drawing, settings.threshold_offset, pose.is_some())?;
    let rig = Rig::from_cutout(&texture, origin, pose.as_ref(), settings, mode)?;
    Some(ProcessedDrawing {
        texture,
        rig,
        origin,
        drawing_size: [drawing.width(), drawing.height()],
    })
}

// COCO joint positions as fractions of the cutout width and height.
const DEFAULT_HUMANOID: [[f64; 2]; 17] = [
    [0.50, 0.13],
    [0.55, 0.10],
    [0.45, 0.10],
    [0.61, 0.13],
    [0.39, 0.13],
    [0.64, 0.28],
    [0.36, 0.28],
    [0.76, 0.42],
    [0.24, 0.42],
    [0.87, 0.55],
    [0.13, 0.55],
    [0.61, 0.53],
    [0.39, 0.53],
    [0.65, 0.74],
    [0.35, 0.74],
    [0.69, 0.94],
    [0.31, 0.94],
];

impl Rig {
    fn from_cutout(
        texture: &RgbaImage,
        origin: [u32; 2],
        pose: Option<&PoseDetection>,
        settings: &FitSettings,
        mode: FitMode,
    ) -> Option<Self> {
        let mut mesh = Mesh::from_texture(texture)?;
        let width = f64::from(texture.width());
        let height = f64::from(texture.height());
        let [left, top] = origin.map(f64::from);
        let nudged_joints = &settings.nudged_joints;
        let nudge = |name, position| {
            nudged_joints.get(name).map_or(position, |[x, y]| {
                [
                    (x - left).clamp(0.0, width - 1.0),
                    (y - top).clamp(0.0, height - 1.0),
                ]
            })
        };
        let to_texture = |point: &Keypoint| [f64::from(point.x) - left, f64::from(point.y) - top];
        let in_cutout = |point: &Keypoint| {
            let [x, y] = to_texture(point);
            (0.0..width).contains(&x) && (0.0..height).contains(&y)
        };
        let detected = pose.filter(|pose| mode.accepts_pose(pose, in_cutout));
        let kind = settings.rig_type.unwrap_or(if detected.is_some() {
            RigKind::Humanoid
        } else {
            RigKind::Wobble
        });
        let animal_fit = match kind {
            RigKind::FourLeg => Some(animal::fit_four_leg(texture)?),
            RigKind::Winged => Some(animal::fit_winged(texture)?),
            RigKind::Humanoid | RigKind::Wobble => None,
        };
        if let Some(animal_fit) = animal_fit {
            let animal::AnimalFit {
                mut bones,
                mut uncertain_joints,
                layers,
            } = animal_fit;
            uncertain_joints.retain(|name| !nudged_joints.contains_key(*name));
            for bone in &mut bones {
                bone.position = nudge(bone.name, bone.position);
            }
            mesh.skin_animal(&bones, &layers);
            return Some(Self {
                kind,
                bones,
                mesh,
                uncertain_joints,
                narrow_torso: false,
            });
        }
        if kind == RigKind::Humanoid {
            let mut uncertain_joints = Vec::new();
            let narrow_torso = detected
                .filter(|_| mode == FitMode::NewCharacter)
                .and_then(|pose| fit_narrow_torso(texture, pose, to_texture));
            let joints = std::array::from_fn(|index| {
                let name = JOINTS[index].0;
                let [x, y] = DEFAULT_HUMANOID[index];
                let default = [x * width, y * height];
                let point = detected.map(|pose| &pose.keypoints[index]);
                if mode == FitMode::Original || nudged_joints.contains_key(name) {
                    return nudge(name, point.map_or(default, to_texture));
                }

                let reliable = point.filter(|point| point.is_confident());
                let position = reliable.map_or(default, to_texture);
                let torso_joint = match index {
                    5 | 6 => narrow_torso.map(|[shoulders, _]| shoulders),
                    11 | 12 => narrow_torso.map(|[_, hips]| hips),
                    _ => None,
                };
                let on_figure = torso_joint
                    .or_else(|| detected.and_then(|_| snap_to_figure(texture, position)));
                if reliable.is_none() || on_figure.is_none() {
                    uncertain_joints.push(name);
                }
                on_figure.unwrap_or_else(|| {
                    let [x, y] = position;
                    [x.clamp(0.0, width - 1.0), y.clamp(0.0, height - 1.0)]
                })
            });
            mesh.skin_humanoid(&joints);
            if narrow_torso.is_some() {
                mesh.join_humanoid_layers();
                if let Some(neck) = fit_neck(texture, &joints) {
                    mesh.skin_head(neck);
                }
            }
            let bones = JOINTS
                .into_iter()
                .zip(joints)
                .map(|((name, parent), position)| Bone {
                    name,
                    parent: parent.map(|joint| joint as usize),
                    position,
                })
                .collect();
            return Some(Self {
                kind,
                bones,
                mesh,
                uncertain_joints,
                narrow_torso: narrow_torso.is_some(),
            });
        }

        let bone = |name, parent, fraction| Bone {
            name,
            parent,
            position: nudge(name, [width / 2.0, 1.0 + (height - 2.0) * fraction]),
        };
        let bones = [
            bone("root", None, 1.0),
            bone("torso", Some(0), 0.5),
            bone("head", Some(1), 0.15),
        ];
        if bones
            .iter()
            .any(|bone| nudged_joints.contains_key(bone.name))
        {
            mesh.skin_wobble(bones.each_ref().map(|bone| bone.position));
        }
        Some(Self {
            kind,
            bones: Vec::from(bones),
            uncertain_joints: Vec::new(),
            narrow_torso: false,
            mesh,
        })
    }
}

fn fit_narrow_torso(
    texture: &RgbaImage,
    pose: &PoseDetection,
    to_texture: impl Fn(&Keypoint) -> [f64; 2],
) -> Option<[[f64; 2]; 2]> {
    let midpoint = |left: Joint, right: Joint| {
        let [left, right] = [left, right].map(|joint| &pose.keypoints[joint as usize]);
        if !left.is_confident() || !right.is_confident() {
            return None;
        }
        let [lx, ly] = to_texture(left);
        let [rx, ry] = to_texture(right);
        Some([(lx + rx) / 2.0, (ly + ry) / 2.0])
    };
    let [shoulder_x, shoulder_y] = midpoint(LeftShoulder, RightShoulder)?;
    let [hip_x, hip_y] = midpoint(LeftHip, RightHip)?;
    let torso_height = hip_y - shoulder_y;
    let height = f64::from(texture.height());
    if shoulder_y < 0.0 || hip_y > height - 1.0 || torso_height < height * 0.15 {
        return None;
    }

    let run_at = |row: u32| {
        let fraction = (f64::from(row) - shoulder_y) / torso_height;
        let x = shoulder_x + fraction * (hip_x - shoulder_x);
        ink_run_near(texture, row, x)
    };

    let mut trunk_width = 0;
    for fraction in [0.25, 0.5, 0.75] {
        let row = (shoulder_y + fraction * torso_height).round() as u32;
        let (_, width) = run_at(row)?;
        if f64::from(width) > height * 0.04 {
            return None;
        }
        trunk_width = trunk_width.max(width);
    }

    // Follow the narrow stroke toward each bend. A wider run can mark a limb junction.
    let attachment = |anchor: f64, direction: i32| {
        let start = anchor.round() as i32;
        let search = (height * 0.1).ceil() as i32;
        let mut nearest = None;
        for offset in 0..=search {
            let row = start + direction * offset;
            if !(0..texture.height() as i32).contains(&row) {
                break;
            }
            if let Some((x, width)) = run_at(row as u32) {
                let position = [x, f64::from(row)];
                nearest.get_or_insert(position);
                if width * 2 > trunk_width * 3 && f64::from(width) <= height * 0.08 {
                    return Some(position);
                }
            }
        }
        nearest
    };
    Some([attachment(shoulder_y, -1)?, attachment(hip_y, 1)?])
}

fn ink_run_near(texture: &RgbaImage, row: u32, x: f64) -> Option<(f64, u32)> {
    let search = (f64::from(texture.height()) * 0.05).ceil();
    let start = (x - search).ceil().max(0.0) as u32;
    let end = (x + search).floor().min(f64::from(texture.width() - 1)) as u32;
    let ink = |column| texture.get_pixel(column, row)[3] != 0;
    let column = (start..=end)
        .filter(|&column| ink(column))
        .min_by(|&a, &b| {
            (f64::from(a) - x)
                .abs()
                .total_cmp(&(f64::from(b) - x).abs())
        })?;
    let left = (0..column).rev().find(|&column| !ink(column))? + 1;
    let right = (column + 1..texture.width()).find(|&column| !ink(column))? - 1;
    Some((f64::from(left + right) / 2.0, right - left + 1))
}

fn fit_neck(texture: &RgbaImage, joints: &[[f64; 2]; 17]) -> Option<[f64; 2]> {
    let [nose_x, nose_y] = joints[Nose as usize];
    let [shoulder_x, shoulder_y] = joints[LeftShoulder as usize];
    let span = shoulder_y - nose_y;
    if nose_y < 0.0 || shoulder_y >= f64::from(texture.height()) || span < 4.0 {
        return None;
    }
    let first = (nose_y + span * 0.25).ceil() as u32;
    let last = (shoulder_y - span * 0.25).floor() as u32;
    let runs = (first..=last).filter_map(|row| {
        let fraction = (f64::from(row) - nose_y) / span;
        let x = nose_x + (shoulder_x - nose_x) * fraction;
        ink_run_near(texture, row, x).map(|(_, width)| (row, width))
    });
    let (_, minimum) = runs.clone().min_by_key(|&(_, width)| width)?;
    if f64::from(minimum) > f64::from(texture.height()) * 0.04 {
        return None;
    }
    let (row, _) = runs
        .into_iter()
        .find(|&(_, width)| width * 2 <= minimum * 3)?;
    let top = f64::from(row);
    let bottom = top + (shoulder_y - top) * 0.7;
    // Keep an arm drawn beside the face on its own joint chain.
    if [LeftElbow, RightElbow, LeftWrist, RightWrist]
        .into_iter()
        .any(|joint| joints[joint as usize][1] < bottom)
    {
        return None;
    }
    Some([top, bottom])
}

fn snap_to_figure(texture: &RgbaImage, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
    let radius = (f64::from(texture.height()) * 0.1).max(3.0);
    let bounds = |coordinate: f64, size: u32| {
        let start = (coordinate - radius).ceil().max(0.0) as u32;
        let end = (coordinate + radius).floor().min(f64::from(size - 1)) as u32;
        start..=end
    };
    let mut nearest = None;
    let mut limit = radius.powi(2);
    for row in bounds(y, texture.height()) {
        for column in bounds(x, texture.width()) {
            let distance = (f64::from(column) - x).powi(2) + (f64::from(row) - y).powi(2);
            if distance <= limit && texture.get_pixel(column, row)[3] != 0 {
                nearest = Some([f64::from(column), f64::from(row)]);
                limit = distance;
            }
        }
    }
    nearest
}
