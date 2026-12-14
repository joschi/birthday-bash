use std::collections::HashMap;

use image::RgbaImage;
use serde::Serialize;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use crate::pose::Joint::{self, *};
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
                        parent: parent.map(|joint| joint as usize),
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
    [x, y]: [f64; 2],
    joints: &[[f64; 2]; 17],
    layer: Option<Layer>,
) -> (Segment, f64) {
    SEGMENTS
        .into_iter()
        .filter(|segment| layer.is_none_or(|layer| segment.layer == layer))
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
        let vertices = std::mem::take(&mut self.vertices);
        let mut layered_indices = HashMap::new();
        for triangle in &mut self.triangles {
            let [a, b, c] = triangle.map(|index| vertices[index]);
            let center = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
            let layer = nearest_segment(center, joints, None).0.layer;
            self.layers.push(layer as u8);

            // Give each layer its own vertices. A limb cannot pull on a face in another layer.
            for index in triangle {
                *index = *layered_indices.entry((*index, layer)).or_insert_with(|| {
                    let vertex = vertices[*index];
                    let (segment, fraction) = nearest_segment(vertex, joints, Some(layer));
                    let index = self.vertices.len();
                    self.vertices.push(vertex);
                    self.skin.push(VertexSkin {
                        joints: segment.skin,
                        weights: [1.0 - fraction, fraction],
                    });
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
