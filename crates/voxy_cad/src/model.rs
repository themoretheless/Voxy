//! A finished part.

use crate::GRID;
use crate::kernel::Cut;
use std::collections::HashMap;

/// A closed surface in millimetres. Triangles are counterclockwise from outside.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub corners: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// The face of each triangle. A flat side or a whole curve is one face.
    pub faces: Vec<u32>,
}

impl Model {
    pub(crate) fn new(cut: Cut) -> Self {
        Self {
            corners: cut
                .corners
                .into_iter()
                .map(|p| p.map(|x| x / GRID))
                .collect(),
            triangles: cut.triangles,
            faces: cut.faces,
        }
    }

    fn normal(&self, triangle: [u32; 3]) -> [f64; 3] {
        let [a, b, c] = triangle.map(|i| self.corners[i as usize]);
        let side = |p: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| p[i] - a[i]) };
        let (b, c) = (side(b), side(c));
        std::array::from_fn(|i| {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            b[j] * c[k] - b[k] * c[j]
        })
    }

    /// Cubic millimetres.
    #[must_use]
    pub fn volume(&self) -> f64 {
        let part = |triangle: &[u32; 3]| {
            let (normal, corner) = (self.normal(*triangle), self.corners[triangle[0] as usize]);
            (0..3).map(|i| normal[i] * corner[i]).sum::<f64>()
        };
        self.triangles.iter().map(part).sum::<f64>() / 6.0
    }

    /// The lowest and the highest coordinates, or `None` without material.
    #[must_use]
    pub fn bounds(&self) -> Option<[[f64; 3]; 2]> {
        let first = *self.corners.first()?;
        Some(self.corners.iter().fold([first; 2], |[low, high], point| {
            [
                std::array::from_fn(|i| low[i].min(point[i])),
                std::array::from_fn(|i| high[i].max(point[i])),
            ]
        }))
    }

    /// Whether every edge has as many triangles on one side as on the other, so
    /// that the surface has no gap.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        let mut edges: HashMap<[u32; 2], i32> = HashMap::new();
        for triangle in &self.triangles {
            for i in 0..3 {
                let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
                *edges.entry([a.min(b), a.max(b)]).or_default() += if a < b { 1 } else { -1 };
            }
        }
        edges.values().all(|sum| *sum == 0)
    }

    /// Separate corners for drawing: position, normal and the triangles that use
    /// them. Curves are smooth and edges between faces are sharp.
    #[must_use]
    pub fn shaded(&self) -> (Vec<[f64; 3]>, Vec<[f64; 3]>, Vec<[u32; 3]>) {
        let mut numbers: HashMap<(u32, u32), u32> = HashMap::new();
        let (mut positions, mut normals) = (Vec::new(), Vec::<[f64; 3]>::new());
        let mut triangles = Vec::with_capacity(self.triangles.len());
        for (triangle, face) in self.triangles.iter().zip(&self.faces) {
            let normal = self.normal(*triangle);
            triangles.push(triangle.map(|corner| {
                let number = *numbers.entry((corner, *face)).or_insert_with(|| {
                    positions.push(self.corners[corner as usize]);
                    normals.push([0.0; 3]);
                    positions.len() as u32 - 1
                });
                for (sum, part) in normals[number as usize].iter_mut().zip(normal) {
                    *sum += part;
                }
                number
            }));
        }
        for normal in &mut normals {
            let length = normal.iter().map(|x| x * x).sum::<f64>().sqrt();
            *normal = if length > 0.0 {
                normal.map(|x| x / length)
            } else {
                [0.0, 0.0, 1.0]
            };
        }
        (positions, normals, triangles)
    }

    /// A binary STL file in millimetres.
    #[must_use]
    pub fn stl(&self) -> Vec<u8> {
        let mut file = vec![0; 80];
        file.extend((self.triangles.len() as u32).to_le_bytes());
        for triangle in &self.triangles {
            let normal = self.normal(*triangle);
            let length = normal.iter().map(|x| x * x).sum::<f64>().sqrt();
            let unit = normal.map(|x| if length > 0.0 { x / length } else { 0.0 });
            let corners = triangle.iter().map(|i| self.corners[*i as usize]);
            for value in std::iter::once(unit).chain(corners).flatten() {
                file.extend((value as f32).to_le_bytes());
            }
            file.extend([0; 2]);
        }
        file
    }
}
