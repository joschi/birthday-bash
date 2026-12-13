use std::collections::HashMap;

use image::RgbaImage;
use serde::Serialize;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

#[derive(Serialize)]
pub(super) struct WobbleRig {
    bones: [Bone; 3],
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
}

impl WobbleRig {
    pub(super) fn from_texture(texture: &RgbaImage) -> Option<Self> {
        let center_x = f64::from(texture.width()) / 2.0;
        let height = f64::from(texture.height() - 2);
        let bone = |name, parent, fraction| Bone {
            name,
            parent,
            position: [center_x, 1.0 + height * fraction],
        };
        Some(Self {
            bones: [
                bone("root", None, 1.0),
                bone("torso", Some(0), 0.5),
                bone("head", Some(1), 0.15),
            ],
            mesh: Mesh::from_texture(texture)?,
        })
    }
}

impl Mesh {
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
