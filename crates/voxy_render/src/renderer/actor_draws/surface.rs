//! Index-only levels for dense packed-colour actor surfaces. Never generate
//! positions, skin weights or UVs. A screen-space heuristic, not a certified
//! deformation error: large views and temporal correspondence use the source.
use super::star::{self, Star};
use crate::{LodPolicy, SkinnedMesh, SkinnedVertex};
use glam::Vec3;
use std::{
    ops::Range,
    sync::atomic::{AtomicU8, Ordering},
};
use wgpu::util::DeviceExt;

#[derive(Debug, Default)]
pub(super) struct Surface {
    ranges: Vec<(f32, Range<u32>)>,
    last: [AtomicU8; 2],
}

impl Surface {
    pub(super) fn reset(&self, pass: usize) {
        self.last[pass].store(0, Ordering::Relaxed);
    }

    pub(super) fn upload(device: &wgpu::Device, indices: &[u32]) -> Option<wgpu::Buffer> {
        if indices.is_empty() {
            return None;
        }
        Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Voxy native actor index levels"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        )
    }

    pub(super) fn select(
        &self,
        px: f32,
        pass: usize,
        policy: Option<LodPolicy>,
    ) -> Option<Range<u32>> {
        if self.ranges.is_empty() {
            return None;
        }
        let p = policy?;
        let previous = self.last[pass].load(Ordering::Relaxed) as usize;
        let size = px / (p.target_pixels as f32).clamp(0.25, 2.).sqrt();
        let mut level = 0_usize;
        for (i, (threshold, _)) in self.ranges.iter().enumerate() {
            let m = p.hysteresis as f32;
            let boundary = if previous > i { 1. + m } else { 1. - m };
            if !size.is_finite() || size > threshold * boundary {
                break;
            }
            level += 1;
        }
        self.last[pass].store(level as u8, Ordering::Relaxed);
        level.checked_sub(1).map(|k| self.ranges[k].1.clone())
    }
}

struct Reduction<'a> {
    v: &'a [SkinnedVertex],
    stars: Vec<Star>,
    radius: Vec<f32>,
    faces: Vec<u32>,
    parent: Vec<u32>,
    live: Vec<u32>,
}

fn color_gap(a: f32, b: f32) -> u32 {
    let a = a as u32;
    let b = b as u32;
    let gap = |s: u32| ((a >> s) & 255).abs_diff((b >> s) & 255);
    gap(0).max(gap(8)).max(gap(16))
}

// Packed native skin has four ordered influences. Comparing slots is
// conservative if the same bones appear in different slots.
fn weight_gap(a: &SkinnedVertex, b: &SkinnedVertex) -> u32 {
    if a.weights == b.weights && a.joints == b.joints {
        return 0;
    }
    let mut delta = 0;
    for i in 0..4 {
        let (x, y) = (u32::from(a.weights[i]), u32::from(b.weights[i]));
        delta += if a.joints[i] == b.joints[i] {
            x.abs_diff(y)
        } else {
            x + y
        };
    }
    delta
}

#[derive(Clone, Copy)]
struct Limits {
    length: f32,
    facing: f32,
    weight: u32,
    pigment: u32,
}

impl Reduction<'_> {
    fn candidate(&self, src: u32, limits: Limits) -> Option<(usize, usize, f32)> {
        let i = src as usize;
        let a = &self.v[i];
        // Only the built-in coat material is decimated. Preserve glass,
        // whiskers, digits, wet eye surfaces and regular textured UVs.
        let remaining = limits.length - self.radius[i];
        if a.uv[1] > -10_000.
            || a.uv[1] <= -11_000.
            || remaining <= 0.
            || !star::writable(&self.stars, src)
        {
            return None;
        }
        let p = Vec3::from(a.position);
        let normal = Vec3::from(a.normal);
        let mut best = remaining * remaining;
        let mut pick = None;
        for (k, &dst) in self.stars[i].ring().iter().enumerate() {
            let b = &self.v[dst as usize];
            let distance = p.distance_squared(Vec3::from(b.position));
            if distance >= best
                || a.uv[1] != b.uv[1]
                || normal.dot(Vec3::from(b.normal)) < limits.facing
                || color_gap(a.uv[0], b.uv[0]) > limits.pigment
                || weight_gap(a, b) > limits.weight
            {
                continue;
            }
            best = distance;
            pick = Some(k);
        }
        let k = pick?;
        let at = star::admissible(&self.stars, self.v, src, k)?;
        Some((k, at, self.radius[i] + best.sqrt()))
    }

    fn pass(&mut self, limits: Limits) {
        let mut remaining = 0;
        for i in 0..self.live.len() {
            let src = self.live[i];
            if let Some((k, at, r)) = self.candidate(src, limits) {
                let dst = self.stars[src as usize].ring()[k];
                self.parent[src as usize] = dst;
                self.radius[dst as usize] = self.radius[dst as usize].max(r);
                star::contract(&mut self.stars, src, k, at);
            } else {
                self.live[remaining] = src;
                remaining += 1;
            }
        }
        self.live.truncate(remaining);
        let mut count = 0;
        for t in 0..self.faces.len() / 3 {
            let mut mapped = [0; 3];
            for (j, id) in mapped.iter_mut().enumerate() {
                let first = self.faces[t * 3 + j] as usize;
                *id = self.parent[first];
                while self.parent[*id as usize] != *id {
                    *id = self.parent[*id as usize];
                }
                self.parent[first] = *id;
            }
            let [a, b, c] = mapped;
            if a != b && b != c && a != c {
                self.faces[count..count + 3].copy_from_slice(&mapped);
                count += 3;
            }
        }
        self.faces.truncate(count);
    }
}

pub(super) fn generate(mesh: &SkinnedMesh, part: Range<u32>) -> (Surface, Vec<u32>) {
    let mut result = Surface::default();
    let mut levels = Vec::new();
    let indices = &mesh.indices()[part.start as usize..part.end as usize];
    if !(120_000..=4_500_000).contains(&indices.len()) {
        return (result, levels);
    }
    let (lo, hi) = indices
        .iter()
        .fold((u32::MAX, 0), |(lo, hi), &i| (lo.min(i), hi.max(i)));
    if hi - lo >= 750_000 {
        return (result, levels);
    }
    let v = &mesh.vertices()[lo as usize..=hi as usize];
    let bounds = crate::SceneBounds::from_positions(v.iter().map(|v| Vec3::from(v.position)));
    let span = (bounds.max - bounds.min).max_element();
    if !span.is_finite() || span <= 0. {
        return (result, levels);
    }
    let faces = indices.iter().map(|&i| i - lo).collect::<Vec<_>>();
    let count = v.len() as u32;
    let mut r = Reduction {
        v,
        stars: Star::build(v.len(), &faces),
        radius: vec![0.; v.len()],
        parent: (0..count).collect(),
        live: (0..count).collect(),
        faces,
    };
    let mut previous = indices.len();
    for (pixels, grid, facing, weight, pigment) in [
        (278., 310., 0.945, 5500, 8),
        (130., 151., 0.901, 8200, 14),
        (60., 73., 0.845, 12800, 22),
        (28., 36., 0.78, 17200, 37),
    ] {
        let limits = Limits {
            length: span / grid,
            facing,
            weight,
            pigment,
        };
        for _ in 0..2 {
            r.pass(limits);
        }
        if r.faces.len() < previous * 4 / 5
            && !r.faces.is_empty()
            && levels.len() + r.faces.len() <= indices.len()
        {
            previous = r.faces.len();
            let start = levels.len() as u32;
            levels.extend(r.faces.iter().map(|&i| i + lo));
            result.ranges.push((pixels, start..levels.len() as u32));
        }
    }
    (result, levels)
}
