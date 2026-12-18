mod animal;

use std::collections::HashMap;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use crate::pose::Joint::{self, *};
use crate::{Keypoint, PoseDetection};

#[derive(Serialize)]
pub(super) struct Rig {
    #[serde(skip)]
    pub kind: RigKind,
    pub bones: Vec<Bone>,
    #[serde(skip)]
    pub uncertain_joints: Vec<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    narrow_torso: bool,
    mesh: Mesh,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RigKind {
    Humanoid,
    Wobble,
    FourLeg,
    Winged,
}

impl RigKind {
    pub(super) fn is_animal(self) -> bool {
        matches!(self, Self::FourLeg | Self::Winged)
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Humanoid => "humanoid",
            Self::Wobble => "wobble",
            Self::FourLeg => "four_leg",
            Self::Winged => "winged",
        }
    }
}

#[derive(Serialize)]
pub(super) struct Bone {
    name: &'static str,
    parent: Option<usize>,
    position: [f64; 2],
}

#[derive(Serialize)]
struct Mesh {
    // Coordinates use texture pixels with the origin at the top left.
    vertices: Vec<[f64; 2]>,
    triangles: Vec<[usize; 3]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skin: Vec<VertexSkin>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    layers: Vec<u8>,
}

#[derive(Serialize)]
struct VertexSkin {
    joints: [usize; 2],
    weights: [f64; 2],
}

// Use COCO joint indices so the Drawing and its Rig use the same order.
const JOINTS: [(&str, Option<Joint>); 17] = [
    ("nose", Some(LeftShoulder)),
    ("left_eye", Some(Nose)),
    ("right_eye", Some(Nose)),
    ("left_ear", Some(LeftEye)),
    ("right_ear", Some(RightEye)),
    ("left_shoulder", Some(LeftHip)),
    ("right_shoulder", Some(RightHip)),
    ("left_elbow", Some(LeftShoulder)),
    ("right_elbow", Some(RightShoulder)),
    ("left_wrist", Some(LeftElbow)),
    ("right_wrist", Some(RightElbow)),
    ("left_hip", None),
    ("right_hip", Some(LeftHip)),
    ("left_knee", Some(LeftHip)),
    ("right_knee", Some(RightHip)),
    ("left_ankle", Some(LeftKnee)),
    ("right_ankle", Some(RightKnee)),
];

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
    pub(super) fn from_texture(
        texture: &RgbaImage,
        origin: [u32; 2],
        pose: Option<&PoseDetection>,
        requested_kind: Option<RigKind>,
        nudged_joints: &HashMap<String, [f64; 2]>,
        improved_fit: bool,
    ) -> Option<Self> {
        let mut mesh = Mesh::from_texture(texture)?;
        let width = f64::from(texture.width());
        let height = f64::from(texture.height());
        let [left, top] = origin.map(f64::from);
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
        let detected = pose.filter(|pose| {
            pose.has_confident_keypoints_in(in_cutout)
                || (improved_fit && pose.has_confident_torso(in_cutout))
        });
        let kind = requested_kind.unwrap_or(if detected.is_some() {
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
                .filter(|_| improved_fit)
                .and_then(|pose| fit_narrow_torso(texture, pose, to_texture));
            let joints = std::array::from_fn(|index| {
                let name = JOINTS[index].0;
                let [x, y] = DEFAULT_HUMANOID[index];
                let default = [x * width, y * height];
                let point = detected.map(|pose| &pose.keypoints[index]);
                if !improved_fit || nudged_joints.contains_key(name) {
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

// List the depth layers from back to front.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Layer {
    RightArm,
    RightLeg,
    Torso,
    Head,
    LeftLeg,
    LeftArm,
}

#[derive(Clone, Copy)]
struct Segment {
    start: usize,
    end: usize,
    skin: [usize; 2],
    layer: Layer,
}

const fn segment(start: Joint, end: Joint, skin: [Joint; 2], layer: Layer) -> Segment {
    Segment {
        start: start as usize,
        end: end as usize,
        skin: [skin[0] as usize, skin[1] as usize],
        layer,
    }
}

const SEGMENTS: [Segment; 17] = {
    use Layer::*;

    [
        segment(
            RightShoulder,
            RightElbow,
            [RightShoulder, RightElbow],
            RightArm,
        ),
        segment(RightElbow, RightWrist, [RightElbow, RightWrist], RightArm),
        segment(RightHip, RightKnee, [RightHip, RightKnee], RightLeg),
        segment(RightKnee, RightAnkle, [RightKnee, RightAnkle], RightLeg),
        segment(LeftHip, RightHip, [LeftShoulder, RightShoulder], Torso),
        segment(LeftHip, LeftShoulder, [LeftShoulder, LeftShoulder], Torso),
        segment(
            RightHip,
            RightShoulder,
            [RightShoulder, RightShoulder],
            Torso,
        ),
        segment(
            LeftShoulder,
            RightShoulder,
            [LeftShoulder, RightShoulder],
            Torso,
        ),
        segment(LeftShoulder, Nose, [LeftShoulder, Nose], Head),
        segment(RightShoulder, Nose, [RightShoulder, Nose], Head),
        segment(Nose, LeftEar, [Nose, Nose], Head),
        segment(Nose, RightEar, [Nose, Nose], Head),
        segment(LeftEar, RightEar, [Nose, Nose], Head),
        segment(LeftHip, LeftKnee, [LeftHip, LeftKnee], LeftLeg),
        segment(LeftKnee, LeftAnkle, [LeftKnee, LeftAnkle], LeftLeg),
        segment(LeftShoulder, LeftElbow, [LeftShoulder, LeftElbow], LeftArm),
        segment(LeftElbow, LeftWrist, [LeftElbow, LeftWrist], LeftArm),
    ]
};

fn nearest_segment(
    point: [f64; 2],
    joints: &[[f64; 2]; 17],
    layer: Option<Layer>,
) -> (Segment, f64) {
    SEGMENTS
        .into_iter()
        .filter(|segment| layer.is_none_or(|layer| segment.layer == layer))
        .map(|segment| {
            let (distance, fraction) = project(point, joints[segment.start], joints[segment.end]);
            (distance, segment, fraction)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, segment, fraction)| (segment, fraction))
        .expect("Humanoid Rig has segments")
}

fn project([x, y]: [f64; 2], [ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> (f64, f64) {
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    let fraction = (((x - ax) * dx + (y - ay) * dy) / length_squared.max(1.0)).clamp(0.0, 1.0);
    let distance = (x - ax - fraction * dx).powi(2) + (y - ay - fraction * dy).powi(2);
    (distance, fraction)
}

impl Mesh {
    fn skin_wobble(&mut self, [root, torso, head]: [[f64; 2]; 3]) {
        self.skin = self
            .vertices
            .iter()
            .map(|&vertex| {
                let lower = project(vertex, root, torso);
                let upper = project(vertex, torso, head);
                let (joints, fraction) = if lower.0 <= upper.0 {
                    ([0, 1], lower.1)
                } else {
                    ([1, 2], upper.1)
                };
                VertexSkin {
                    joints,
                    weights: [1.0 - fraction, fraction],
                }
            })
            .collect();
    }

    fn skin_humanoid(&mut self, joints: &[[f64; 2]; 17]) {
        self.skin_layers(
            |center| nearest_segment(center, joints, None).0.layer,
            |vertex, layer| {
                let (segment, fraction) = nearest_segment(vertex, joints, Some(layer));
                VertexSkin {
                    joints: segment.skin,
                    weights: [1.0 - fraction, fraction],
                }
            },
            |layer| layer as u8,
        );
    }

    fn join_humanoid_layers(&mut self) {
        let mut coincident = HashMap::<_, Vec<usize>>::new();
        for (index, [x, y]) in self.vertices.iter().enumerate() {
            coincident
                .entry((x.to_bits(), y.to_bits()))
                .or_default()
                .push(index);
        }
        for group in coincident.values().filter(|group| group.len() > 1) {
            let mut influences: [(usize, f64); JOINTS.len()] =
                std::array::from_fn(|joint| (joint, 0.0));
            for &index in group {
                let skin = &self.skin[index];
                for (joint, weight) in skin.joints.into_iter().zip(skin.weights) {
                    influences[joint].1 += weight;
                }
            }
            influences.sort_by(|a, b| b.1.total_cmp(&a.1));
            let [(a, first), (b, second), ..] = influences;
            let fraction = first / (first + second);
            // Coincident edges use the same weights and keep their depth layers.
            for &index in group {
                self.skin[index] = VertexSkin {
                    joints: [a, b],
                    weights: [fraction, 1.0 - fraction],
                };
            }
        }
    }

    fn skin_head(&mut self, [top, bottom]: [f64; 2]) {
        for (&[_, y], skin) in self.vertices.iter().zip(&mut self.skin) {
            if y <= bottom {
                let shoulder = ((y - top) / (bottom - top)).clamp(0.0, 1.0);
                *skin = VertexSkin {
                    joints: [Nose as usize, LeftShoulder as usize],
                    weights: [1.0 - shoulder, shoulder],
                };
            }
        }
    }

    fn skin_animal(&mut self, bones: &[Bone], layers: &[Vec<usize>]) {
        let nearest = |point, layer: &[usize]| {
            layer
                .windows(2)
                .map(|indices| {
                    let [a, b] = [indices[0], indices[1]];
                    let (distance, fraction) = project(point, bones[a].position, bones[b].position);
                    (
                        distance,
                        VertexSkin {
                            joints: [a, b],
                            weights: [1.0 - fraction, fraction],
                        },
                    )
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .expect("Animal Rig layer has a segment")
        };
        self.skin_layers(
            |center| {
                layers
                    .iter()
                    .enumerate()
                    .map(|(index, layer)| (nearest(center, layer).0, index as u8))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .expect("Animal Rig has layers")
                    .1
            },
            |vertex, layer| nearest(vertex, &layers[layer as usize]).1,
            |layer| layer,
        );
    }

    fn skin_layers<L: Copy + Eq + std::hash::Hash>(
        &mut self,
        layer_at: impl Fn([f64; 2]) -> L,
        skin_at: impl Fn([f64; 2], L) -> VertexSkin,
        layer_index: impl Fn(L) -> u8,
    ) {
        let vertices = std::mem::take(&mut self.vertices);
        let mut layered_indices = HashMap::new();
        for triangle in &mut self.triangles {
            let [a, b, c] = triangle.map(|index| vertices[index]);
            let center = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
            let layer = layer_at(center);
            self.layers.push(layer_index(layer));
            // Give each layer its own vertices.
            for index in triangle {
                *index = *layered_indices.entry((*index, layer)).or_insert_with(|| {
                    let vertex = vertices[*index];
                    let index = self.vertices.len();
                    self.vertices.push(vertex);
                    self.skin.push(skin_at(vertex, layer));
                    index
                });
            }
        }
    }

    fn from_texture(texture: &RgbaImage) -> Option<Self> {
        let (width, height) = texture.dimensions();
        let contains = |x, y| texture.get_pixel(x, y)[3] != 0;
        let mut indices = HashMap::new();
        let mut points = Vec::new();
        let mut edges = Vec::new();
        let mut vertex = |x: u32, y: u32| {
            *indices.entry((x, y)).or_insert_with(|| {
                let index = points.len();
                points.push(Point2::new(f64::from(x), f64::from(y)));
                index
            })
        };

        // The transparent margin lets both scans start outside the figure.
        for y in 1..height {
            trace_edges(
                width,
                |x| i8::from(contains(x, y)) - i8::from(contains(x, y - 1)),
                |start, end| edges.push([vertex(start, y), vertex(end, y)]),
            );
        }
        for x in 1..width {
            trace_edges(
                height,
                |y| i8::from(contains(x, y)) - i8::from(contains(x - 1, y)),
                |start, end| edges.push([vertex(x, start), vertex(x, end)]),
            );
        }

        // Add interior points so the mesh can bend between the bones.
        let step = width.max(height).div_ceil(48) as usize;
        for y in (1..height).step_by(step) {
            for x in (1..width).step_by(step) {
                if contains(x, y)
                    && contains(x - 1, y)
                    && contains(x, y - 1)
                    && contains(x - 1, y - 1)
                {
                    vertex(x, y);
                }
            }
        }

        let mesh =
            ConstrainedDelaunayTriangulation::<Point2<f64>>::bulk_load_cdt(points, edges).ok()?;
        let vertices = mesh
            .vertices()
            .map(|point| [point.position().x, point.position().y])
            .collect();
        let triangles = mesh
            .inner_faces()
            .filter_map(|face| {
                let center = face.center();
                contains(center.x as u32, center.y as u32)
                    .then(|| face.vertices().map(|vertex| vertex.index()))
            })
            .collect();
        Some(Self {
            vertices,
            triangles,
            skin: Vec::new(),
            layers: Vec::new(),
        })
    }
}

// Keep collinear edges together until the paper changes sides.
fn trace_edges(length: u32, side_at: impl Fn(u32) -> i8, mut add: impl FnMut(u32, u32)) {
    let (mut start, mut side) = (0, 0);
    for position in 1..length {
        let next = side_at(position);
        if next != side {
            if side != 0 {
                add(start, position);
            }
            start = position;
            side = next;
        }
    }
}
