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
        let step = width.max(height).div_ceil(72);
        let columns = width.div_ceil(step);
        let rows = height.div_ceil(step);
        let mut occupied = vec![false; (columns * rows) as usize];
        for (x, y, pixel) in texture.enumerate_pixels() {
            if pixel[3] != 0 {
                occupied[((y / step) * columns + x / step) as usize] = true;
            }
        }
        let contains =
            |x: u32, y: u32| x < columns && y < rows && occupied[(y * columns + x) as usize];
        let mut indices = HashMap::new();
        let mut points = Vec::new();
        let mut edges = Vec::new();
        let mut vertex = |x: u32, y: u32| {
            *indices.entry((x, y)).or_insert_with(|| {
                let index = points.len();
                points.push(Point2::new(
                    f64::from((x * step).min(width)),
                    f64::from((y * step).min(height)),
                ));
                index
            })
        };
        // Constrain the boundary of the grid cells that cover the alpha mask.
        for y in 0..rows {
            for x in 0..columns {
                if !contains(x, y) {
                    continue;
                }
                let corners = [
                    vertex(x, y),
                    vertex(x + 1, y),
                    vertex(x + 1, y + 1),
                    vertex(x, y + 1),
                ];
                let neighbors = [
                    contains(x, y.wrapping_sub(1)),
                    contains(x + 1, y),
                    contains(x, y + 1),
                    contains(x.wrapping_sub(1), y),
                ];
                for (side, neighbor) in neighbors.into_iter().enumerate() {
                    if !neighbor {
                        edges.push([corners[side], corners[(side + 1) % 4]]);
                    }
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
                contains(center.x as u32 / step, center.y as u32 / step)
                    .then(|| face.vertices().map(|vertex| vertex.index()))
            })
            .collect();
        Some(Self {
            vertices,
            triangles,
        })
    }
}
