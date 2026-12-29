mod animal;
pub(super) mod fitting;

use std::collections::HashMap;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use crate::pose::Joint::{self, *};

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
