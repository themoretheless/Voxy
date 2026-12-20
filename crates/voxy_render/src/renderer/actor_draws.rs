//! Independent subjects in one resident palette. Subjects keep their original
//! vertex/index streams and ordering. A groom is an area-sampled sequence of
//! complete ribbons, so a prefix is also distributed across the whole coat.
mod star;
mod surface;
use super::Renderer;
use crate::{LodPolicy, SceneBounds, SceneSkinEnvelope, SkinnedMesh, skinned::GpuSkinnedMesh};
use glam::Mat4;
use std::ops::Range;

#[derive(Debug)]
pub(super) struct Groups(Vec<Group>);

#[derive(Debug)]
struct Group {
    bounds: SceneSkinEnvelope,
    surface: Range<u32>,
    coat: Option<Coat>,
    levels: surface::Surface,
    buffer: Option<wgpu::Buffer>,
}

#[derive(Debug)]
struct Coat {
    // Absolute ends on whole-fibre boundaries. About 8 KiB per subject.
    ends: Box<[u32]>,
}

const STEPS: usize = 2048;

impl Coat {
    // The native groom contains two-sided ribbon quads. Check both the
    // topology and the encoded longitudinal coordinate before subsampling.
    fn new(mesh: &SkinnedMesh, range: Range<u32>) -> Option<Self> {
        let indices = &mesh.indices()[range.start as usize..range.end as usize];
        if indices.is_empty() || !indices.len().is_multiple_of(12) {
            return None;
        }
        let mut ends = Vec::with_capacity(STEPS + 1);
        let mut expected = None;
        let mut last = 0.;
        for (i, q) in indices.chunks_exact(12).enumerate() {
            let a = q[0];
            if a > u32::MAX - 3
                || q != [
                    a,
                    a + 1,
                    a + 2,
                    a + 1,
                    a + 3,
                    a + 2,
                    a + 2,
                    a + 1,
                    a,
                    a + 2,
                    a + 3,
                    a + 1,
                ]
            {
                return None;
            }
            let v = &mesh.vertices()[a as usize..][..4];
            let [u, x, w, y] = std::array::from_fn(|j| (-v[j].uv[1]).fract());
            if u + 0.5 != x || w + 0.5 != y || w <= u || w > 0.1875 {
                return None;
            }
            if let Some(next) = expected {
                if a != next || u != last {
                    return None;
                }
            } else {
                if u != 0.0625 {
                    return None;
                }
                // Round UP at the next root. Never leave half a tip.
                while ends.len() as u64 * indices.len() as u64 <= i as u64 * 12 * STEPS as u64 {
                    ends.push(range.start + (i * 12) as u32);
                }
            }
            last = w;
            expected = (w < 0.1875).then_some(a + 2);
        }
        if expected.is_some() {
            return None;
        }
        ends.resize(STEPS + 1, range.end);
        Some(Self {
            ends: ends.into_boxed_slice(),
        })
    }

    fn select(&self, px: f32, policy: Option<LodPolicy>) -> (u32, u32) {
        let full = self.ends[STEPS];
        let Some(policy) = policy.filter(|_| px.is_finite()) else {
            return (full, 0);
        };
        // A stable prefix grows continuously with projected area. Keep a
        // density floor for distant silhouettes. No frame-dependent mask.
        let target = (policy.target_pixels as f32).clamp(0.25, 2.);
        let diameter = px / (312. * target.sqrt());
        let fraction = (diameter * diameter).clamp(1. / 128., 1.);
        let end = self.ends[(fraction * STEPS as f32).ceil() as usize];
        if end == full {
            return (full, 0);
        }
        // Carry optical depth in first_instance (Q8) for the analytic fibre
        // pass. Do not enlarge the raster footprint or move vertices.
        let start = self.ends[0];
        let width = (full - start) as f32 / (end - start) as f32;
        (end, (width.min(48.) * 256.).round() as u32)
    }
}

impl Groups {
    pub(super) fn bytes(&self) -> u64 {
        self.0
            .iter()
            .filter_map(|g| g.buffer.as_ref())
            .map(wgpu::Buffer::size)
            .sum()
    }

    fn build_levels(&mut self, device: &wgpu::Device, mesh: &SkinnedMesh) {
        let start = std::time::Instant::now();
        let mut available = 32_u64 << 20;
        let mut requests = self.0.iter_mut().filter(|g| g.surface.len() >= 120_000);
        let mut install = |group: &mut Group, (levels, indices): (surface::Surface, Vec<u32>)| {
            let bytes = indices.len() as u64 * 4;
            if bytes <= available.min(device.limits().max_buffer_size) && !indices.is_empty() {
                group.buffer = surface::Surface::upload(device, &indices);
                group.levels = levels;
                available -= bytes;
            }
        };
        // One helper at startup, never one thread per actor or per frame.
        // Keep GPU uploads and budget admission in original draw order.
        while let Some(first) = requests.next() {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(second) = requests.next() {
                std::thread::scope(|scope| {
                    let range = second.surface.clone();
                    let worker = std::thread::Builder::new()
                        .spawn_scoped(scope, || surface::generate(mesh, range));
                    install(first, surface::generate(mesh, first.surface.clone()));
                    if let Ok(Ok(result)) = worker.map(std::thread::ScopedJoinHandle::join) {
                        install(second, result);
                    }
                });
                continue;
            }
            install(first, surface::generate(mesh, first.surface.clone()));
        }
        if std::env::var_os("VOXY_LOD_TRACE").is_some() {
            eprintln!(
                "ACTOR LOD prepare_ms={:.2} bytes={}",
                start.elapsed().as_secs_f64() * 1e3,
                self.bytes()
            );
        }
    }

    fn build(mesh: &SkinnedMesh, fibres: &[Range<u32>], ends: &[u32]) -> Option<Self> {
        if ends.is_empty()
            || ends.len() > 64
            || ends.last().copied()? as usize != mesh.indices().len()
        {
            return None;
        }
        let mut start = 0;
        let mut groups = Vec::with_capacity(ends.len());
        let mut remaining = fibres.iter().peekable();
        for &end in ends {
            if end <= start || !end.is_multiple_of(3) || end as usize > mesh.indices().len() {
                return None;
            }
            let mut surface = start..end;
            let mut coat = None;
            if let Some(range) = remaining.next_if(|r| r.start < end) {
                // A solid subject may have one terminal progressive groom.
                if range.end != end || range.start <= start {
                    return None;
                }
                surface.end = range.start;
                coat = Some(Coat::new(mesh, range.clone())?);
            }
            let bounds = SceneSkinEnvelope::part(mesh, start..end);
            groups.push(Group {
                bounds,
                surface,
                coat,
                levels: surface::Surface::default(),
                buffer: None,
            });
            start = end;
        }
        remaining.next().is_none().then_some(Self(groups))
    }
}

#[derive(Debug)]
pub(super) struct Draw<'a> {
    detail: Option<(&'a wgpu::Buffer, Range<u32>)>,
    surface: Range<u32>,
    end: u32,
    scale: u32,
}

pub(super) enum Draws<'a> {
    Full,
    Hidden,
    Selected(Vec<Draw<'a>>),
}

impl Draws<'_> {
    pub(super) fn visible(&self) -> bool {
        !matches!(self, Self::Hidden)
    }

    pub(super) fn lcd(&self, pass: &mut wgpu::RenderPass<'_>, gpu: &GpuSkinnedMesh) {
        match self {
            Self::Full => pass.draw_indexed(0..gpu.index_count, 0, 0..1),
            Self::Hidden => (),
            Self::Selected(draws) => {
                for d in draws {
                    if let Some((buffer, indices)) = &d.detail {
                        pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(indices.clone(), 0, 0..1);
                        pass.set_index_buffer(gpu.index.slice(..), wgpu::IndexFormat::Uint32);
                        if d.end > d.surface.end {
                            pass.draw_indexed(d.surface.end..d.end, 0, 0..1);
                        }
                    } else {
                        pass.draw_indexed(d.surface.start..d.end, 0, 0..1);
                    }
                }
            }
        }
    }

    pub(super) fn hdr(&self, pass: &mut wgpu::RenderPass<'_>, gpu: &GpuSkinnedMesh, fibres: bool) {
        match self {
            Self::Full => {
                let ranges = if fibres {
                    &gpu.fibre_ranges
                } else {
                    &gpu.opaque_ranges
                };
                for r in ranges {
                    pass.draw_indexed(r.clone(), 0, 0..1);
                }
            }
            Self::Hidden => (),
            Self::Selected(draws) => {
                for d in draws {
                    if !fibres {
                        if let Some((buffer, indices)) = &d.detail {
                            pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(indices.clone(), 0, 0..1);
                            pass.set_index_buffer(gpu.index.slice(..), wgpu::IndexFormat::Uint32);
                        } else {
                            pass.draw_indexed(d.surface.clone(), 0, 0..1);
                        }
                    } else if d.surface.end < d.end {
                        pass.draw_indexed(d.surface.end..d.end, 0, d.scale..d.scale + 1);
                    }
                }
            }
        }
    }
}

impl Renderer {
    /// Partition a plain uploaded skin by exclusive cumulative index ends.
    /// Each subject must be opaque, optionally followed by a complete,
    /// area-sampled native ribbon groom in progressive order. Only opt in
    /// for such grooms. Other meshes keep their existing rendering path.
    /// Returns false on incompatible input without changing the draw list.
    #[must_use]
    pub fn set_actor_draw_groups(&mut self, ends: &[u32]) -> bool {
        if self.skinned_lod.is_some() || self.skinned_envelope.is_none() {
            return false;
        }
        let Some((gpu, motion)) = self.skinned.as_ref().zip(self.skinned_motion.as_ref()) else {
            return false;
        };
        let Some(mut groups) = Groups::build(motion.history.mesh(), &gpu.fibre_ranges, ends) else {
            return false;
        };
        if LodPolicy::automatic().is_some() {
            groups.build_levels(&self.device, motion.history.mesh());
        }
        self.actor_groups = Some(groups);
        true
    }

    pub(super) fn actor_draws(
        &self,
        vp: Mat4,
        size: [u32; 2],
        cull: bool,
        hidden: impl Fn(SceneBounds) -> bool,
    ) -> Draws<'_> {
        let Some((whole, motion)) = self
            .skinned_envelope
            .as_ref()
            .zip(self.skinned_motion.as_ref())
        else {
            return Draws::Full;
        };
        let diameter = |skin: &SceneSkinEnvelope| {
            let Some(bounds) = skin
                .posed(&motion.joints, &[])
                .and_then(|b| b.transformed(motion.model))
            else {
                return Some(f32::INFINITY);
            };
            match bounds.project(vp, size) {
                None if !cull => Some(f32::INFINITY),
                Some(screen) if !cull || !hidden(bounds) => Some(screen.diameter_px()),
                _ => None,
            }
        };
        let Some(Groups(groups)) = &self.actor_groups else {
            return if cull && diameter(whole).is_none() {
                Draws::Hidden
            } else {
                Draws::Full
            };
        };
        // The optional paired-position pass uses all original triangles.
        let policy = if self.skinned_motion_enabled {
            None
        } else {
            LodPolicy::automatic()
        };
        if !cull && policy.is_none() {
            return Draws::Full;
        }
        let pass = usize::from(vp.row(3).truncate() != glam::Vec3::ZERO);
        let mut draws: Vec<Draw> = Vec::with_capacity(groups.len());
        let mut visible = 0;
        let mut full = true;
        for part in groups {
            let Some(px) = diameter(&part.bounds) else {
                part.levels.reset(pass);
                full = false;
                continue;
            };
            visible += 1;
            let mut surface = part.surface.clone();
            let (end, scale) = part
                .coat
                .as_ref()
                .map_or((surface.end, 0), |c| c.select(px, policy));
            let detail = part
                .buffer
                .as_ref()
                .zip(part.levels.select(px, pass, policy));
            full &= scale == 0 && detail.is_none();
            // Preserve contiguous opaque draws. Splitting coplanar detail
            // between draw calls can affect depth ties on tile GPUs.
            if let Some(last) = draws.last()
                && detail.is_none()
                && last.detail.is_none()
                && last.surface.end == surface.start
            {
                surface.start = last.surface.start;
                draws.pop();
            }
            draws.push(Draw {
                detail,
                surface,
                end,
                scale,
            });
        }
        if std::env::var_os("VOXY_LOD_TRACE").is_some() {
            let n: u64 = draws
                .iter()
                .map(|d| {
                    (u64::from(d.end - d.surface.end)
                        + d.detail.as_ref().map_or(d.surface.len(), |(_, r)| r.len()) as u64)
                        / 3
                })
                .sum();
            eprintln!(
                "ACTORS visible={}/{} triangles={n}/{}",
                visible,
                groups.len(),
                motion.history.mesh().indices().len() / 3
            );
        }
        if full {
            Draws::Full
        } else if draws.is_empty() {
            Draws::Hidden
        } else {
            Draws::Selected(draws)
        }
    }
}

#[cfg(test)]
mod tests;
