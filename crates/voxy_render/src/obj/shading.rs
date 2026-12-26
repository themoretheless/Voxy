//! Missing normals follow OBJ smoothing groups. Explicit normals are authoritative.
use super::{ObjError, error};
use crate::SceneMesh;
use glam::DVec3;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Normal {
    Authored(usize),
    Flat(usize),
    Smooth(u32),
}

pub(super) type Corners = HashMap<(usize, Option<usize>, Normal), u32>;

#[derive(Default)]
pub(super) struct Smoothing(Option<u32>);

impl Smoothing {
    pub(super) fn set(&mut self, words: &[&str], line: usize) -> Result<(), ObjError> {
        let invalid = || error(line, "invalid smoothing group");
        let [token] = words else {
            return Err(invalid());
        };
        self.0 = Some(if token.eq_ignore_ascii_case("off") {
            0
        } else if token.eq_ignore_ascii_case("on") {
            1
        } else {
            token.parse().map_err(|_| invalid())?
        });
        Ok(())
    }

    pub(super) fn key(&self, normal: Option<usize>, face: usize) -> Normal {
        if let Some(n) = normal {
            return Normal::Authored(n);
        }
        match self.0 {
            Some(0) => Normal::Flat(face),
            // Untagged legacy faces retain their own smoothing domain.
            group => Normal::Smooth(group.unwrap_or(0)),
        }
    }

    pub(super) fn finish(
        &self,
        mesh: SceneMesh,
        corners: &Corners,
        imported: &[Option<[f32; 3]>],
    ) -> Result<SceneMesh, ObjError> {
        let complete = imported.iter().all(Option::is_some);
        if self.0.is_none() && !complete && imported.iter().all(Option::is_none) {
            // Leave the existing welded normal cache available for unmarked
            // assets, including geometry that changes in place.
            return Ok(mesh);
        }
        let mut normals = if complete {
            vec![[0.; 3]; imported.len()]
        } else if self.0.is_none() {
            crate::smooth_normals(&mesh)
        } else {
            grouped_normals(&mesh, corners)
        };
        for (dst, src) in normals.iter_mut().zip(imported) {
            if let Some(value) = src {
                *dst = *value;
            }
        }
        mesh.with_normals(normals)
            .map_err(|_| error(0, "invalid OBJ normals"))
    }
}

/// Use source position indices for a smooth fan across texture seams. Each
/// face of a flat group has distinct corners, already charged to the vertex
/// budget. Accumulate in face order, independent of hash-table iteration.
fn grouped_normals(mesh: &SceneMesh, corners: &Corners) -> Vec<[f32; 3]> {
    let mut fans = HashMap::new();
    let mut links = vec![0usize; corners.len()];
    for (&(position, _, normal), &index) in corners {
        let i = index as usize;
        links[i] = if let Normal::Smooth(group) = normal {
            *fans.entry((position, group)).or_insert(i)
        } else {
            i
        };
    }
    let mut sums = vec![DVec3::ZERO; corners.len()];
    for tri in mesh.indices().chunks_exact(3) {
        let point =
            |id: u32| glam::Vec3::from_array(mesh.vertices()[id as usize].position).as_dvec3();
        let origin = point(tri[0]);
        let area = (point(tri[1]) - origin).cross(point(tri[2]) - origin);
        for i in tri {
            sums[links[*i as usize]] += area;
        }
    }
    for sum in &mut sums {
        *sum = sum.normalize_or_zero();
    }
    links
        .into_iter()
        .map(|i| sums[i].as_vec3().to_array())
        .collect()
}
