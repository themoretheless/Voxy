//! Static index ranges. A binary tree over the authored triangle order lets a
//! large level mesh reject whole regions without reordering coplanar surfaces,
//! duplicating vertices, uploading transient indices or disturbing shadow draws.
use crate::visibility::planes::{Clip, Planes};
use crate::{SceneBounds, SceneMesh};
use glam::{Mat4, Vec3};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const MIN_FACES: usize = 6144;
const MAX_LEAVES: usize = 128;
const MAX_DRAWS: usize = 8;
const MIN_GAP: u32 = 1024 * 3;

#[derive(Debug)]
pub(super) struct Clusters {
    valid: Arc<AtomicBool>,
    bounds: Box<[SceneBounds]>,
    stride: u32,
    indices: u32,
}

impl Clusters {
    pub(super) fn build(mesh: &SceneMesh) -> Option<Arc<Self>> {
        let indices = mesh.indices();
        let triangles = indices.len() / 3;
        if triangles < MIN_FACES {
            return None;
        }
        Some(Self::from_indices(
            indices,
            |v| Vec3::from(mesh.vertices()[v].position),
            Arc::new(AtomicBool::new(true)),
        ))
    }

    // A simplified mesh can join distant vertices and change face order.
    // Only the vertex stream and its invalidation flag are shared. Build
    // boxes for the indices actually submitted, never reuse base ranges.
    pub(super) fn variant(&self, positions: &[[f32; 3]], indices: &[u32]) -> Arc<Self> {
        let valid = Arc::clone(&self.valid);
        // Bound extra work during index streaming. Even tiny variants must
        // invalidate the family on writes through a cloned geometry.
        if !(MIN_FACES..=196_608).contains(&(indices.len() / 3))
            || positions.is_empty()
            || !valid.load(Ordering::Acquire)
        {
            return Arc::new(Self {
                valid,
                bounds: Box::default(),
                stride: 0,
                indices: 0,
            });
        }
        Self::from_indices(indices, |v| Vec3::from(positions[v]), valid)
    }

    fn from_indices(
        indices: &[u32],
        vertex: impl Fn(usize) -> Vec3,
        valid: Arc<AtomicBool>,
    ) -> Arc<Self> {
        let triangles = indices.len() / 3;
        let leaves = triangles.div_ceil(256).next_power_of_two().min(MAX_LEAVES);
        let stride = triangles.div_ceil(leaves) * 3;
        let empty = SceneBounds {
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
        };
        let mut bounds = vec![empty; 2 * leaves];
        for (i, block) in indices.chunks(stride).enumerate() {
            bounds[leaves + i] =
                SceneBounds::from_positions(block.iter().map(|&v| vertex(v as usize)));
        }
        for i in (1..leaves).rev() {
            let (a, b) = (bounds[2 * i], bounds[2 * i + 1]);
            bounds[i] = SceneBounds {
                min: a.min.min(b.min),
                max: a.max.max(b.max),
            };
        }
        Arc::new(Self {
            valid,
            bounds: bounds.into_boxed_slice(),
            stride: stride as u32,
            indices: indices.len() as u32,
        })
    }

    // Clones share the underlying GPU storage. A write through *any* alias
    // invalidates all cached boxes, including an earlier published clone.
    pub(super) fn invalidate(&self) {
        self.valid.store(false, Ordering::Release);
    }

    pub(super) fn ranges(&self, mvp: Mat4, indices: u32) -> Ranges {
        if self.bounds.is_empty()
            || !self.valid.load(Ordering::Acquire)
            || self.indices != indices
            || !mvp.is_finite()
            || mvp.to_cols_array().iter().any(|v| v.abs() > f32::MAX / 4.)
        {
            return Ranges::full(indices);
        }
        let leaves = self.bounds.len() / 2;
        let mut visible = 0_u128;
        let frustum = Planes::new(mvp);
        self.traverse(&frustum, 1, 0, leaves, &mut visible);
        Ranges::merge(visible, self.stride, indices)
    }

    fn traverse(
        &self,
        planes: &Planes,
        index: usize,
        first: usize,
        count: usize,
        visible: &mut u128,
    ) {
        match planes.classify(self.bounds[index]) {
            Clip::Outside => {}
            Clip::Partial if count > 1 => {
                let half = count / 2;
                self.traverse(planes, index * 2, first, half, visible);
                self.traverse(planes, index * 2 + 1, first + half, half, visible);
            }
            _ => *visible |= (u128::MAX >> (128 - count)) << first,
        }
    }
}

#[derive(Debug)]
pub(super) struct Ranges {
    spans: [(u32, u32); MAX_DRAWS],
    count: usize,
}

impl Ranges {
    pub(super) fn full(end: u32) -> Self {
        let mut spans = [(0, 0); MAX_DRAWS];
        spans[0] = (0, end);
        Self { spans, count: 1 }
    }

    pub(super) fn spans(&self) -> &[(u32, u32)] {
        &self.spans[..self.count]
    }

    // Preserve index order. Prefer a little overdraw to many small draws,
    // and bound the worst case for interleaved or adversarial index streams.
    fn merge(mut bits: u128, stride: u32, indices: u32) -> Self {
        let mut result = Self {
            spans: [(0, 0); MAX_DRAWS],
            count: 0,
        };
        while bits != 0 {
            let first = bits.trailing_zeros();
            let end = first + (bits >> first).trailing_ones();
            let start = first.saturating_mul(stride);
            let stop = end.saturating_mul(stride).min(indices);
            if start >= indices {
                break;
            }
            if let Some(i) = result.count.checked_sub(1)
                && (result.count == MAX_DRAWS || start - result.spans[i].1 < MIN_GAP)
            {
                result.spans[i].1 = stop;
            } else {
                result.spans[result.count] = (start, stop);
                result.count += 1;
            }
            if end == 128 {
                break;
            }
            bits &= u128::MAX << end;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn patches() -> SceneMesh {
        let quad = SceneMesh::quad([1.; 4]);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for i in 0..127 {
            let base = vertices.len() as u32;
            vertices.extend(quad.vertices().iter().map(|v| crate::SceneVertex {
                position: [
                    (i as f32 - 63.) * 0.1 + v.position[0] * 0.09,
                    v.position[1] * 0.4,
                    0.5,
                ],
                ..*v
            }));
            for _ in 0..145 {
                indices.extend(quad.indices().iter().map(|&id| base + id));
            }
        }
        SceneMesh::new(vertices, indices).unwrap()
    }

    #[test]
    fn moving_clip_retains_every_intersecting_patch_in_source_order() {
        let mesh = patches();
        let n = mesh.indices().len() as u32;
        let tree = Clusters::build(&mesh).unwrap();
        for i in -12..=12 {
            let mvp = Mat4::from_scale_rotation_translation(
                Vec3::new(1., 1., 1.),
                Quat::from_rotation_y(i as f32 * 0.032),
                Vec3::new(i as f32 * 0.53, 0., 0.),
            );
            let ranges = tree.ranges(mvp, n);
            let spans = ranges.spans();
            assert!(spans.windows(2).all(|s| s[0].1 < s[1].0));
            assert!(
                spans
                    .iter()
                    .all(|&(a, b)| a < b && b <= n && a % 3 == 0 && b % 3 == 0)
            );
            assert!(spans.iter().map(|&(a, b)| b - a).sum::<u32>() < n / 2);
            for (k, points) in mesh.vertices().chunks_exact(4).enumerate() {
                let visible = points.iter().any(|p| {
                    let q = mvp * Vec3::from(p.position).extend(1.);
                    q.x.abs() <= q.w && q.y.abs() <= q.w && q.z >= 0. && q.z <= q.w
                });
                if visible {
                    let first = k as u32 * 145 * 6;
                    assert!(
                        spans
                            .iter()
                            .any(|&(a, b)| a <= first && b >= first + 145 * 6)
                    );
                }
            }
        }
    }

    #[test]
    fn merging_disjoint_ranges_never_discards_a_set_bit_or_exceeds_budget() {
        let mut x = 23_u128;
        for i in 0..1024 {
            x = x
                .wrapping_mul(0x2360ed051fc65da44385df649fccf645)
                .wrapping_add(1);
            let bits = match i {
                0 => 0,
                1 => u128::MAX,
                2 => 1 << 127,
                _ => x,
            };
            let stride = if i % 2 == 0 { 3072 } else { 291 };
            let end = stride * 128 - 30;
            let ranges = Ranges::merge(bits, stride, end);
            assert!(ranges.count <= MAX_DRAWS);
            for leaf in 0..128 {
                if bits & (1 << leaf) != 0 {
                    assert!(
                        ranges
                            .spans()
                            .iter()
                            .any(|&(a, b)| a <= stride * leaf && b >= end.min(stride * (leaf + 1)))
                    );
                }
            }
        }
    }

    #[test]
    fn each_level_uses_its_own_ranges_but_writes_invalidate_siblings() {
        let base = patches();
        let tree = Clusters::build(&base).unwrap();
        let positions: Vec<_> = base.vertices().iter().map(|v| v.position).collect();
        // Reorder the left and right sides. One long triangle also crosses
        // the centre despite having no vertices inside the view.
        let mut indices = Vec::new();
        for chunk in base.indices().chunks_exact(6 * 145).rev() {
            indices.extend_from_slice(&chunk[..6 * 74]);
        }
        indices[..3].copy_from_slice(&[0, 1, 126 * 4]);
        let n = indices.len() as u32;
        let coarse = tree.variant(&positions, &indices);
        let tiny = tree.variant(&positions, &indices[..3]);
        let mut reduced = 0;
        for frame in -14..=14 {
            let x = frame as f32 * 0.5;
            let mvp = Mat4::from_translation(Vec3::X * x);
            let clipped = coarse.ranges(mvp, n);
            reduced += usize::from(clipped.spans().iter().map(|&(a, b)| b - a).sum::<u32>() < n);
            for (i, tri) in indices.chunks_exact(3).enumerate() {
                let xs = |j: usize| positions[tri[j] as usize][0] + x;
                let lo = xs(0).min(xs(1)).min(xs(2));
                let hi = xs(0).max(xs(1)).max(xs(2));
                if lo <= 1. && hi >= -1. {
                    let first = 3 * i as u32;
                    assert!(
                        clipped
                            .spans()
                            .iter()
                            .any(|&(a, b)| a <= first && b >= first + 3)
                    );
                }
            }
        }
        assert!(reduced > 20);
        tiny.invalidate();
        let away = Mat4::from_translation(Vec3::splat(22.));
        for batch in [tree, coarse] {
            assert_eq!(
                batch.ranges(away, batch.indices).spans(),
                &[(0, batch.indices)]
            );
        }
    }

    #[test]
    fn stale_or_nonfinite_domains_draw_full_range_for_all_aliases() {
        let mesh = patches();
        let n = mesh.indices().len() as u32;
        let tree = Clusters::build(&mesh).unwrap();
        let alias = Arc::clone(&tree);
        let away = Mat4::from_translation(Vec3::splat(4.));
        assert!(tree.ranges(away, n).spans().is_empty());
        assert_eq!(tree.ranges(away, n - 3).spans(), &[(0, n - 3)]);
        assert_eq!(tree.ranges(Mat4::NAN, n).spans(), &[(0, n)]);
        let mut huge = away;
        huge.x_axis.x = f32::MAX;
        assert_eq!(tree.ranges(huge, n).spans(), &[(0, n)]);
        alias.invalidate();
        assert_eq!(tree.ranges(away, n).spans(), &[(0, n)]);
    }
}
