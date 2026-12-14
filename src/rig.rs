use std::collections::HashMap;

use image::RgbaImage;
use serde::Serialize;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use crate::{Keypoint, PoseDetection};

#[derive(Serialize)]
pub(super) struct Rig {
    bones: Vec<Bone>,
    mesh: Mesh,
}

#[derive(Serialize)]
struct Bone {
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
const JOINTS: [(&str, Option<usize>); 17] = [
    ("nose", Some(5)),
    ("left_eye", Some(0)),
    ("right_eye", Some(0)),
    ("left_ear", Some(1)),
    ("right_ear", Some(2)),
    ("left_shoulder", Some(11)),
    ("right_shoulder", Some(12)),
    ("left_elbow", Some(5)),
    ("right_elbow", Some(6)),
    ("left_wrist", Some(7)),
    ("right_wrist", Some(8)),
    ("left_hip", None),
    ("right_hip", Some(11)),
    ("left_knee", Some(11)),
    ("right_knee", Some(12)),
    ("left_ankle", Some(13)),
    ("right_ankle", Some(14)),
];

impl Rig {
    pub(super) fn from_texture(
        texture: &RgbaImage,
        origin: [u32; 2],
        pose: Option<&PoseDetection>,
    ) -> Option<Self> {
        let mut mesh = Mesh::from_texture(texture)?;
        if let Some(pose) = pose {
            let to_texture = |point: &Keypoint| {
                [
                    f64::from(point.x) - f64::from(origin[0]),
                    f64::from(point.y) - f64::from(origin[1]),
                ]
            };
            if pose.has_confident_keypoints_in(|point| {
                let [x, y] = to_texture(point);
                (0.0..f64::from(texture.width())).contains(&x)
                    && (0.0..f64::from(texture.height())).contains(&y)
            }) {
                let joints = pose.keypoints.map(|point| to_texture(&point));
                mesh.skin_humanoid(&joints);
                let bones = JOINTS
                    .into_iter()
                    .zip(joints)
                    .map(|((name, parent), position)| Bone {
                        name,
                        parent,
                        position,
                    })
                    .collect();
                return Some(Self { bones, mesh });
            }
        }

        let center_x = f64::from(texture.width()) / 2.0;
        let height = f64::from(texture.height() - 2);
        let bone = |name, parent, fraction| Bone {
            name,
            parent,
            position: [center_x, 1.0 + height * fraction],
        };
        Some(Self {
            bones: vec![
                bone("root", None, 1.0),
                bone("torso", Some(0), 0.5),
                bone("head", Some(1), 0.15),
            ],
            mesh,
        })
    }

    pub(super) fn kind(&self) -> &'static str {
        if self.mesh.skin.is_empty() {
            "wobble"
        } else {
            "humanoid"
        }
    }
}

#[derive(Clone, Copy)]
struct Segment {
    start: usize,
    end: usize,
    skin: [usize; 2],
    layer: u8,
}

// Use only the joints of the nearest body part for each vertex.
const fn segment(start: usize, end: usize, skin: [usize; 2], layer: u8) -> Segment {
    Segment {
        start,
        end,
        skin,
        layer,
    }
}

// List the depth layers from back to front.
const SEGMENTS: [Segment; 17] = [
    segment(6, 8, [8, 8], 0),
    segment(8, 10, [8, 10], 0),
    segment(12, 14, [14, 14], 1),
    segment(14, 16, [14, 16], 1),
    segment(11, 12, [5, 6], 2),
    segment(11, 5, [5, 5], 2),
    segment(12, 6, [6, 6], 2),
    segment(5, 6, [5, 6], 2),
    segment(5, 0, [5, 0], 3),
    segment(6, 0, [6, 0], 3),
    segment(0, 3, [0, 0], 3),
    segment(0, 4, [0, 0], 3),
    segment(3, 4, [0, 0], 3),
    segment(11, 13, [13, 13], 4),
    segment(13, 15, [13, 15], 4),
    segment(5, 7, [7, 7], 5),
    segment(7, 9, [7, 9], 5),
];

fn nearest_segment([x, y]: [f64; 2], joints: &[[f64; 2]; 17]) -> (Segment, f64) {
    SEGMENTS
        .into_iter()
        .map(|segment| {
            let [ax, ay] = joints[segment.start];
            let [bx, by] = joints[segment.end];
            let (dx, dy) = (bx - ax, by - ay);
            let length_squared = dx * dx + dy * dy;
            let fraction =
                (((x - ax) * dx + (y - ay) * dy) / length_squared.max(1.0)).clamp(0.0, 1.0);
            let distance = (x - ax - fraction * dx).powi(2) + (y - ay - fraction * dy).powi(2);
            (distance, segment, fraction)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, segment, fraction)| (segment, fraction))
        .expect("Humanoid Rig has segments")
}

impl Mesh {
    fn skin_humanoid(&mut self, joints: &[[f64; 2]; 17]) {
        self.skin = self
            .vertices
            .iter()
            .map(|&vertex| {
                let (segment, fraction) = nearest_segment(vertex, joints);
                VertexSkin {
                    joints: segment.skin,
                    weights: [1.0 - fraction, fraction],
                }
            })
            .collect();
        self.layers = self
            .triangles
            .iter()
            .map(|triangle| {
                let [a, b, c] = triangle.map(|index| self.vertices[index]);
                let center = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
                nearest_segment(center, joints).0.layer
            })
            .collect();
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
