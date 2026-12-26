//! Full-density fibre geometry from solved local frames; physics remains caller-owned.
use crate::SceneError;
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FiberSurfaceFrame {
    pub position_arc: [f32; 4],
    pub u_red: [f32; 4],
    pub v_green: [f32; 4],
    pub w_blue: [f32; 4],
}
#[derive(Debug, Clone)]
pub struct FiberSurfaceInput {
    words: Vec<u32>,
    output_word: usize,
    vertex_count: u32,
}
impl FiberSurfaceInput {
    pub fn new(
        frames: &[FiberSurfaceFrame],
        followers: u32,
        offsets: &[[f32; 4]],
        radius: f32,
        taper: f32,
    ) -> Result<Self, SceneError> {
        Self::build(frames, followers, offsets, radius, taper, None)
    }
    /// Extended constructor: an optional per-follower exposure/AO stream
    /// (`color.a`, same length as `offsets`) written to the vertex alpha channel
    /// by the scatter shader. The legacy [`Self::new`] path omits it and keeps
    /// writing opaque alpha `1.0`; RGB still comes from frame `w` × `offsets.w`.
    pub fn new_with_exposure(
        frames: &[FiberSurfaceFrame],
        followers: u32,
        offsets: &[[f32; 4]],
        radius: f32,
        taper: f32,
        exposure: &[f32],
    ) -> Result<Self, SceneError> {
        Self::build(frames, followers, offsets, radius, taper, Some(exposure))
    }
    #[allow(clippy::too_many_lines)]
    fn build(
        frames: &[FiberSurfaceFrame],
        followers: u32,
        offsets: &[[f32; 4]],
        radius: f32,
        taper: f32,
        exposure: Option<&[f32]>,
    ) -> Result<Self, SceneError> {
        let count = frames
            .len()
            .checked_mul(followers as usize)
            .and_then(|n| n.checked_mul(4))
            .filter(|n| *n > 0 && u32::try_from(*n).is_ok())
            .ok_or(SceneError::GeometryCapacityExceeded)?;
        if followers == 0
            || offsets.len() != count / 4
            || !radius.is_finite()
            || radius <= 0.
            || !taper.is_finite()
            || !(0.0..1.0).contains(&taper)
            || bytemuck::cast_slice::<_, f32>(frames)
                .iter()
                .any(|x| !x.is_finite())
            || offsets.iter().flatten().any(|x| !x.is_finite())
            || exposure.is_some_and(|values| {
                values.len() != count / 4
                    || values
                        .iter()
                        .any(|x| !x.is_finite() || !(0.0..=1.0).contains(x))
            })
        {
            return Err(SceneError::InvalidGeometry);
        }
        for f in frames {
            if !(0.0..=1.0).contains(&f.position_arc[3]) {
                return Err(SceneError::InvalidGeometry);
            }
            let u = glam::Vec3::from_slice(&f.u_red);
            let v = glam::Vec3::from_slice(&f.v_green);
            let w = glam::Vec3::from_slice(&f.w_blue);
            if [u, v, w]
                .iter()
                .any(|n| (n.length_squared() - 1.).abs() > 1e-4)
                || u.dot(v).abs() > 1e-4
                || u.cross(v).distance(w) > 1e-4
            {
                return Err(SceneError::InvalidGeometry);
            }
        }
        // Header (9 words): count, followers, frames_start, offsets_start,
        // output_start, radius, taper, transform_start, exposure_start (0 = none).
        let offsets_word = 9usize
            .checked_add(
                frames
                    .len()
                    .checked_mul(16)
                    .ok_or(SceneError::GeometryCapacityExceeded)?,
            )
            .ok_or(SceneError::GeometryCapacityExceeded)?;
        let transform_word = offsets_word
            .checked_add(
                offsets
                    .len()
                    .checked_mul(4)
                    .ok_or(SceneError::GeometryCapacityExceeded)?,
            )
            .ok_or(SceneError::GeometryCapacityExceeded)?;
        let exposure_word = transform_word
            .checked_add(16)
            .ok_or(SceneError::GeometryCapacityExceeded)?;
        let output_word = exposure_word
            .checked_add(exposure.map_or(0, <[f32]>::len))
            .ok_or(SceneError::GeometryCapacityExceeded)?;
        let total = output_word
            .checked_add(
                count
                    .checked_mul(12)
                    .ok_or(SceneError::GeometryCapacityExceeded)?,
            )
            .filter(|n| u32::try_from(*n).is_ok())
            .ok_or(SceneError::GeometryCapacityExceeded)?;
        let mut words = Vec::new();
        words
            .try_reserve_exact(total)
            .map_err(|_| SceneError::MemoryBudget)?;
        words.extend_from_slice(&[
            count as u32,
            followers,
            9,
            offsets_word as u32,
            output_word as u32,
            radius.to_bits(),
            taper.to_bits(),
            transform_word as u32,
            if exposure.is_some() {
                exposure_word as u32
            } else {
                0
            },
        ]);
        words.extend_from_slice(bytemuck::cast_slice(frames));
        words.extend(offsets.iter().flatten().map(|x| x.to_bits()));
        words.extend(glam::Mat4::IDENTITY.to_cols_array().map(f32::to_bits));
        if let Some(exposure) = exposure {
            words.extend(exposure.iter().map(|x| x.to_bits()));
        }
        words.resize(total, 0);
        Ok(Self {
            words,
            output_word,
            vertex_count: count as u32,
        })
    }
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.words)
    }
    #[must_use]
    pub fn vertex_count(&self) -> u32 {
        self.vertex_count
    }
    /// Atomically replaces only dynamic frames; immutable offsets and resident output remain intact.
    pub fn replace_frames(&mut self, frames: &[FiberSurfaceFrame]) -> Result<&[u8], SceneError> {
        let start = self.words[2] as usize;
        let end = self.words[3] as usize;
        if frames.len() != (end - start) / 16 {
            return Err(SceneError::InvalidGeometry);
        }
        // Reuse the same admission rules before changing any resident input words.
        for f in frames {
            let values: &[f32] = bytemuck::cast_slice(std::slice::from_ref(f));
            let u = glam::Vec3::from_slice(&f.u_red);
            let v = glam::Vec3::from_slice(&f.v_green);
            let w = glam::Vec3::from_slice(&f.w_blue);
            if values.iter().any(|x| !x.is_finite())
                || !(0.0..=1.0).contains(&f.position_arc[3])
                || [u, v, w]
                    .iter()
                    .any(|n| (n.length_squared() - 1.).abs() > 1e-4)
                || u.dot(v).abs() > 1e-4
                || u.cross(v).distance(w) > 1e-4
            {
                return Err(SceneError::InvalidGeometry);
            }
        }
        self.words[start..end].copy_from_slice(bytemuck::cast_slice(frames));
        Ok(bytemuck::cast_slice(&self.words[start..end]))
    }

    pub(crate) fn offsets(&self) -> &[[f32; 4]] {
        bytemuck::cast_slice(&self.words[self.words[3] as usize..self.words[7] as usize])
    }
    pub(crate) fn radius(&self) -> f32 {
        f32::from_bits(self.words[5])
    }

    pub(crate) fn frames(&self) -> &[FiberSurfaceFrame] {
        bytemuck::cast_slice(&self.words[self.words[2] as usize..self.words[3] as usize])
    }

    /// Enclose every vertex the scatter kernel can emit around each frame,
    /// including the maximal untapered radial displacement. The accepted
    /// basis differs from orthonormal by < 0.001 in operator norm (bounds
    /// on squared lengths, u.v, and w - u x v above). Never sample followers.
    pub(crate) fn station_radii(&self) -> Vec<f32> {
        let radius = f64::from(self.radius());
        self.offsets()
            .chunks_exact(self.followers() as usize)
            .map(|station| {
                let squared = station
                    .iter()
                    .map(|offset| glam::Vec3::from_slice(offset).as_dvec3().length_squared())
                    .fold(0.0, f64::max);
                (1.001 * (squared.sqrt() + radius)) as f32
            })
            .collect()
    }

    /// Object pose is applied after local follower/radial expansion, matching CPU order.
    pub fn transform_byte_offset(&self) -> u64 {
        u64::from(self.words[7]) * 4
    }
    pub fn replace_transform(&mut self, transform: glam::Mat4) -> Result<&[u8], SceneError> {
        let values = transform.to_cols_array();
        let determinant = transform.determinant();
        if !determinant.is_finite()
            || values.iter().any(|v| !v.is_finite())
            || transform.x_axis.w != 0.
            || transform.y_axis.w != 0.
            || transform.z_axis.w != 0.
            || transform.w_axis.w != 1.
            || determinant.abs() < 1e-12
        {
            return Err(SceneError::InvalidGeometry);
        }
        let start = self.words[7] as usize;
        self.words[start..start + 16].copy_from_slice(bytemuck::cast_slice(&values));
        Ok(bytemuck::cast_slice(&self.words[start..start + 16]))
    }

    pub fn output<'a>(&self, bytes: &'a [u8]) -> Result<&'a [u8], SceneError> {
        if bytes.len() != self.words.len() * 4 {
            return Err(SceneError::InvalidGeometry);
        }
        Ok(&bytes[self.output_word * 4..])
    }
    /// Frame count in this input (guides x nodes for the full groom, or the
    /// local frame count for a chunk).
    #[must_use]
    pub fn frame_count(&self) -> usize {
        ((self.words[3] - self.words[2]) / 16) as usize
    }
    /// Followers per frame (60 for the production groom).
    #[must_use]
    pub fn followers(&self) -> u32 {
        self.words[1]
    }
    /// Byte offset of the optional per-follower exposure/AO stream, if present.
    #[must_use]
    pub fn exposure_byte_offset(&self) -> Option<u64> {
        let word = self.words[8] as usize;
        (word != 0).then(|| (word * 4) as u64)
    }
    /// Number of per-follower exposure/AO values (0 for the legacy opaque path).
    #[must_use]
    pub fn exposure_len(&self) -> usize {
        if self.words[8] == 0 {
            0
        } else {
            self.vertex_count as usize / 4
        }
    }
    /// Atomically replaces only the dynamic per-follower exposure/AO stream
    /// (`color.a`) with the current-pose values. Same admission as
    /// [`Self::new_with_exposure`]: finite values in `0..=1`, exact length.
    /// Fails on the legacy opaque path (no exposure stream present).
    pub fn replace_exposure(&mut self, exposure: &[f32]) -> Result<&[u8], SceneError> {
        let start = self.words[8] as usize;
        if start == 0 || exposure.len() != self.exposure_len() {
            return Err(SceneError::InvalidGeometry);
        }
        if exposure
            .iter()
            .any(|x| !x.is_finite() || !(0.0..=1.0).contains(x))
        {
            return Err(SceneError::InvalidGeometry);
        }
        let end = start + exposure.len();
        self.words[start..end].copy_from_slice(bytemuck::cast_slice(exposure));
        Ok(bytemuck::cast_slice(&self.words[start..end]))
    }
    /// Split this input into self-contained chunks whose buffer size stays
    /// within `max_bytes` (at least one frame per chunk). Each chunk holds a
    /// contiguous frame range with local frames, offsets, exposure and output
    /// words, so the scatter shader and a transfer created against the chunk
    /// can run independently and write to `vertex_base + local_vertex` in one
    /// shared draw geometry. Used to keep large grooms (>= ~500 guides) below
    /// the 128 MiB Metal storage-binding limit without changing density or the
    /// shader ABI.
    pub fn split_chunks(&self, max_bytes: usize) -> Result<Vec<FiberSurfaceInput>, SceneError> {
        let followers = self.words[1] as usize;
        let frames_start = self.words[2] as usize;
        let frames_end = self.words[3] as usize;
        let offsets_start = self.words[3] as usize;
        let transform_start = self.words[7] as usize;
        let exposure_start = self.words[8] as usize;
        if followers == 0
            || frames_end <= frames_start
            || !(frames_end - frames_start).is_multiple_of(16)
        {
            return Err(SceneError::InvalidGeometry);
        }
        let frame_count = (frames_end - frames_start) / 16;
        let exposure_present = exposure_start != 0;
        let exposure_len = if exposure_present {
            self.vertex_count as usize / 4
        } else {
            0
        };
        let offsets_end = offsets_start + frame_count * followers * 4;
        if offsets_end > self.words.len()
            || (exposure_present && exposure_start + exposure_len > self.words.len())
        {
            return Err(SceneError::InvalidGeometry);
        }
        // Per-frame words: 16 frame + 4*followers offsets + followers exposure
        // + 48*followers output.
        let per_frame_words =
            16 + followers * 4 + if exposure_present { followers } else { 0 } + followers * 4 * 12;
        let max_frames = (max_bytes / (per_frame_words * 4)).max(1);
        let frames: Vec<FiberSurfaceFrame> =
            bytemuck::cast_slice(&self.words[frames_start..frames_end]).to_vec();
        let offsets: Vec<[f32; 4]> =
            bytemuck::cast_slice(&self.words[offsets_start..offsets_end]).to_vec();
        let exposure: Vec<f32> = if exposure_present {
            bytemuck::cast_slice(&self.words[exposure_start..exposure_start + exposure_len])
                .to_vec()
        } else {
            Vec::new()
        };
        let radius = f32::from_bits(self.words[5]);
        let taper = f32::from_bits(self.words[6]);
        let _ = transform_start;
        let mut chunks = Vec::new();
        let mut first = 0usize;
        while first < frame_count {
            let last = (first + max_frames).min(frame_count);
            let chunk = Self::build(
                &frames[first..last],
                followers as u32,
                &offsets[first * followers..last * followers],
                radius,
                taper,
                exposure_present.then(|| &exposure[first * followers..last * followers]),
            )?;
            chunks.push(chunk);
            first = last;
        }
        Ok(chunks)
    }
    /// Per-follower exposure/AO value when the input was built with
    /// [`Self::new_with_exposure`]; `None` for the legacy opaque path or an
    /// out-of-range follower index.
    #[must_use]
    pub fn exposure_value(&self, follower: usize) -> Option<f32> {
        let start = self.words[8] as usize;
        let followers = self.words[1] as usize;
        let frame_count = (self.words[3] as usize - self.words[2] as usize) / 16;
        if start == 0 || follower >= frame_count * followers {
            return None;
        }
        Some(f32::from_bits(self.words[start + follower]))
    }
}
pub const FIBER_SURFACE_SHADER: &str = include_str!("fiber_surface.wgsl");
/// Default per-chunk buffer budget for [`FiberSurfaceInput::split_chunks`]: 96 MiB
/// stays below Metal's 128 MiB `max_storage_buffer_binding_size` with headroom.
pub const FIBER_SURFACE_CHUNK_BYTES: usize = 96 * 1024 * 1024;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_admission_rejects_invalid_basis_and_density() {
        let f = FiberSurfaceFrame {
            position_arc: [0.; 4],
            u_red: [1., 0., 0., 0.1],
            v_green: [0., 1., 0., 0.2],
            w_blue: [0., 0., 1., 0.3],
        };
        let input = FiberSurfaceInput::new(&[f], 1, &[[0., 0., 0., 1.]], 0.0003, 0.6).unwrap();
        assert_eq!(input.vertex_count(), 4);
        assert_eq!(input.output(input.bytes()).unwrap().len(), 4 * 12 * 4);
        assert!(FiberSurfaceInput::new(&[f], 0, &[], 0.0003, 0.6).is_err());
        assert!(FiberSurfaceInput::new(&[f], 1, &[[f32::NAN; 4]], 0.0003, 0.6).is_err());
        let mut resident = input;
        let immutable = resident.bytes().to_vec();
        let mut invalid = f;
        invalid.w_blue[2] = -1.;
        assert!(resident.replace_frames(&[invalid]).is_err());
        assert_eq!(resident.bytes(), immutable);
        let mut moved = f;
        moved.position_arc[1] = 0.1;
        assert_eq!(resident.replace_frames(&[moved]).unwrap().len(), 64);
        assert_eq!(&resident.bytes()[100..], &immutable[100..]);
        assert!(FiberSurfaceInput::new(&[invalid], 1, &[[0., 0., 0., 1.]], 0.0003, 0.6).is_err());
        assert!(
            FiberSurfaceInput::new_with_exposure(&[f], 1, &[[0., 0., 0., 1.]], 0.0003, 0.6, &[0.5])
                .is_ok()
        );
        assert!(
            FiberSurfaceInput::new_with_exposure(&[f], 1, &[[0., 0., 0., 1.]], 0.0003, 0.6, &[1.5])
                .is_err()
        );
        // Exposure stream: alpha values are addressable per follower and survive
        // frame/transform replacement; the legacy constructor reports `None`.
        assert_eq!(resident.exposure_value(0), None);
        let mut exposed = FiberSurfaceInput::new_with_exposure(
            &[f, f],
            2,
            &[[0., 0., 0., 1.]; 4],
            0.0003,
            0.6,
            &[0.2, 0.9, 0.5, 0.75],
        )
        .unwrap();
        assert_eq!(exposed.exposure_value(0), Some(0.2));
        assert_eq!(exposed.exposure_value(3), Some(0.75));
        assert_eq!(exposed.exposure_value(4), None);
        assert_eq!(exposed.replace_frames(&[moved, moved]).unwrap().len(), 128);
        assert_eq!(exposed.exposure_value(2), Some(0.5));
        assert_eq!(
            exposed
                .replace_transform(glam::Mat4::from_translation(glam::Vec3::Y))
                .map(|_| ()),
            Ok(())
        );
        assert_eq!(exposed.exposure_value(3), Some(0.75));
        let before_pose = resident.bytes().to_vec();
        assert!(resident.replace_transform(glam::Mat4::ZERO).is_err());
        assert!(
            resident
                .replace_transform(glam::Mat4::from_cols_array(&[f32::NAN; 16]))
                .is_err()
        );
        assert_eq!(resident.bytes(), before_pose);
        let offset = resident.transform_byte_offset() as usize;
        let pose = glam::Mat4::from_translation(glam::Vec3::Y * 0.2);
        assert_eq!(
            resident.replace_transform(pose).unwrap(),
            bytemuck::cast_slice::<f32, u8>(&pose.to_cols_array())
        );
        assert_eq!(&resident.bytes()[..offset], &before_pose[..offset]);
        assert_eq!(
            &resident.bytes()[offset + 64..],
            &before_pose[offset + 64..]
        );
    }
    #[test]
    fn exposure_refresh_and_chunk_split_preserve_local_streams() {
        let frame = |y: f32| FiberSurfaceFrame {
            position_arc: [0., y, 0., 0.5],
            u_red: [1., 0., 0., 0.1],
            v_green: [0., 1., 0., 0.2],
            w_blue: [0., 0., 1., 0.3],
        };
        let frames = [frame(0.), frame(1.), frame(2.)];
        let offsets: Vec<[f32; 4]> = (0..6).map(|i| [0., 0., 0., 1. + i as f32]).collect();
        let exposure = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7];
        let mut input =
            FiberSurfaceInput::new_with_exposure(&frames, 2, &offsets, 0.0003, 0.6, &exposure)
                .unwrap();
        let offset = input.exposure_byte_offset().unwrap();
        assert_eq!(input.exposure_len(), 6);
        assert_eq!(input.frame_count(), 3);
        assert_eq!(input.followers(), 2);
        assert_eq!(input.words[offset as usize / 4], exposure[0].to_bits());
        // Dynamic exposure refresh: valid values replace atomically, invalid
        // length / non-finite / out-of-range values are rejected without writes.
        let before = input.bytes().to_vec();
        assert!(input.replace_exposure(&[0.5; 5]).is_err());
        assert!(input.replace_exposure(&[f32::NAN; 6]).is_err());
        assert!(input.replace_exposure(&[1.5; 6]).is_err());
        assert_eq!(input.bytes(), before);
        let refreshed = [0.9; 6];
        let written = input.replace_exposure(&refreshed).unwrap().len();
        assert_eq!(written, 24);
        assert_eq!(input.exposure_value(0), Some(0.9));
        assert_eq!(input.exposure_value(5), Some(0.9));
        assert_eq!(
            &input.bytes()[..offset as usize],
            &before[..offset as usize]
        );
        assert_eq!(
            &input.bytes()[offset as usize + 24..],
            &before[offset as usize + 24..]
        );
        // Legacy opaque inputs have no exposure stream to refresh or split with.
        let legacy = FiberSurfaceInput::new(&frames, 2, &offsets, 0.0003, 0.6).unwrap();
        assert_eq!(legacy.exposure_byte_offset(), None);
        assert_eq!(legacy.exposure_len(), 0);
        let mut legacy = legacy;
        assert!(legacy.replace_exposure(&exposure).is_err());
        // Chunk split: one frame per chunk (small budget) keeps local
        // frames/offsets/exposure/output and reproduces the full stream.
        let chunks = input.split_chunks(1).unwrap();
        assert_eq!(chunks.len(), 3);
        let mut seen = Vec::new();
        for (index, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.frame_count(), 1);
            assert_eq!(chunk.followers(), 2);
            assert_eq!(chunk.vertex_count(), 8);
            assert_eq!(chunk.output(chunk.bytes()).unwrap().len(), 8 * 12 * 4);
            assert!(chunk.exposure_byte_offset().is_some());
            assert_eq!(chunk.exposure_value(0), Some(0.9));
            assert_eq!(chunk.exposure_value(1), Some(0.9));
            // Local offset word: original follower offsets for this frame.
            let local_offset = f32::from_bits(chunk.words[chunk.words[3] as usize + 3]);
            assert_eq!(local_offset, 1. + (index * 2) as f32);
            seen.push(chunk.exposure_value(1).unwrap());
        }
        assert_eq!(seen.len(), 3);
        // Two-frame budget groups [2, 1] and keeps the exposure split aligned.
        let chunks = input.split_chunks(976).unwrap();
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].frame_count(), 2);
        assert_eq!(chunks[1].frame_count(), 1);
        assert_eq!(chunks[1].exposure_value(0), Some(0.9));
        let mut chunk = chunks[1].clone();
        assert!(chunk.replace_exposure(&[0.1, 0.2]).is_ok());
        assert_eq!(chunk.exposure_value(0), Some(0.1));
    }
}

/// Ordered scatter into the exact separate vertex/normal streams used by drawing.
#[derive(Debug)]
pub struct FiberSurfaceTransfer {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    _parameters: crate::ComputeStorage,
    groups: u32,
}
impl FiberSurfaceTransfer {
    pub async fn new(
        device: &wgpu::Device,
        geometry: &crate::SceneGeometry,
        source: &wgpu::Buffer,
        input: &FiberSurfaceInput,
        vertex_base: u32,
    ) -> Result<Self, crate::ComputeError> {
        Self::create(device, geometry, source, input, vertex_base, false).await
    }
    /// Scatter solved material directors into an independent draw tangent stream.
    pub async fn new_with_tangents(
        device: &wgpu::Device,
        geometry: &crate::SceneGeometry,
        source: &wgpu::Buffer,
        input: &FiberSurfaceInput,
        vertex_base: u32,
    ) -> Result<Self, crate::ComputeError> {
        Self::create(device, geometry, source, input, vertex_base, true).await
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    async fn create(
        device: &wgpu::Device,
        geometry: &crate::SceneGeometry,
        source: &wgpu::Buffer,
        input: &FiberSurfaceInput,
        vertex_base: u32,
        with_tangents: bool,
    ) -> Result<Self, crate::ComputeError> {
        use crate::{ComputeError, ManagedBufferDescriptor};
        let end = vertex_base
            .checked_add(input.vertex_count)
            .ok_or(ComputeError::InvalidBuffer)?;
        let groups = input.vertex_count.div_ceil(64);
        if !geometry.belongs_to(device) {
            return Err(ComputeError::DeviceMismatch);
        }
        if end as usize > geometry.deformation_vertex_capacity()
            || source.size() < input.bytes().len() as u64
            || !source.usage().contains(wgpu::BufferUsages::STORAGE)
            || !geometry
                .deformation_vertices()
                .usage()
                .contains(wgpu::BufferUsages::STORAGE)
            || !geometry
                .deformation_normals()
                .usage()
                .contains(wgpu::BufferUsages::STORAGE)
            || groups > device.limits().max_compute_workgroups_per_dimension
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let tangent = if with_tangents {
            let buffer = geometry
                .deformation_tangents()
                .ok_or(ComputeError::InvalidBuffer)?;
            if !buffer.usage().contains(wgpu::BufferUsages::STORAGE)
                || buffer.size() < u64::from(end) * 16
            {
                return Err(ComputeError::InvalidBuffer);
            }
            Some(buffer)
        } else {
            None
        };
        let parameters = [input.vertex_count, input.output_word as u32, vertex_base, 0];
        let mut buffers = crate::ComputeMemoryBudget::for_device(device)
            .allocate_buffer_batch(&[ManagedBufferDescriptor {
                label: "fibre scatter parameters",
                size: 16,
                contents: Some(bytemuck::cast_slice(&parameters)),
                usage: wgpu::BufferUsages::UNIFORM,
            }])
            .map_err(|_| ComputeError::MemoryBudget)?;
        let parameters = buffers.pop().ok_or(ComputeError::MemoryBudget)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fibre draw transfer"),
            source: wgpu::ShaderSource::Wgsl(
                if with_tangents {
                    include_str!("fiber_surface_transfer_tangent.wgsl")
                } else {
                    include_str!("fiber_surface_transfer.wgsl")
                }
                .into(),
            ),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fibre draw transfer"),
            layout: None,
            module: &shader,
            entry_point: Some("cs_main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: source.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: geometry.deformation_vertices().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: geometry.deformation_normals().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: parameters.as_entire_binding(),
            },
        ];
        if let Some(buffer) = tangent {
            entries.push(wgpu::BindGroupEntry {
                binding: 4,
                resource: buffer.as_entire_binding(),
            });
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fibre draw streams"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        if let Some(error) = scope.pop().await {
            return Err(ComputeError::Validation(error.to_string()));
        }
        Ok(Self {
            pipeline,
            group,
            _parameters: parameters,
            groups,
        })
    }
    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(self.groups, 1, 1);
    }
}

/// Evaluates Marschner / d'Eon azimuthal scattering distributions `[N_R, N_TT, N_TRT]` for hair and
/// fur strands as a function of `cos(Delta phi / 2)` and azimuthal roughness `beta_n`.
#[must_use]
pub fn marschner_azimuthal_scattering_n(cos_half_dphi: f32, roughness_azimuthal: f32) -> [f32; 3] {
    if !cos_half_dphi.is_finite() || !roughness_azimuthal.is_finite() {
        return [0.0; 3];
    }
    let c = cos_half_dphi.clamp(-1.0, 1.0);
    let beta = roughness_azimuthal.clamp(0.05, 1.0);
    let s2 = (beta * beta).max(1e-4);
    // R lobe: reflection peak around dphi = pi (cos(dphi/2) -> 0) and smooth cos(dphi/2) falloff.
    let n_r = (0.25 * c.abs()).max(0.0);
    // TT lobe: strong forward transmission peak near dphi = pi (c = 0).
    let n_tt = ((-c * c) / (2.0 * s2)).exp() / (2.0 * std::f32::consts::PI * s2).sqrt();
    // TRT lobe: secondary internal reflection glint peaks near |c| ~ 0.5 (dphi ~ +-120 deg).
    let trt_offset = c.abs() - 0.5;
    let n_trt =
        ((-trt_offset * trt_offset) / (2.0 * s2)).exp() / (2.0 * std::f32::consts::PI * s2).sqrt();
    [n_r, n_tt, n_trt]
}

/// Evaluates d'Eon et al. (2011) physical hair melanin absorption coefficient `sigma_a` (`[R, G, B]` in `mm^-1`)
/// from `eumelanin` (brown/black pigment concentration) and `pheomelanin` (red/blonde pigment concentration).
#[must_use]
pub fn hair_melanin_absorption_sigma_a(eumelanin: f32, pheomelanin: f32) -> [f32; 3] {
    let eu = if eumelanin.is_finite() {
        eumelanin.max(0.0)
    } else {
        0.0
    };
    let ph = if pheomelanin.is_finite() {
        pheomelanin.max(0.0)
    } else {
        0.0
    };
    let sigma_eu = [0.419_f32, 0.697, 1.37];
    let sigma_ph = [0.187_f32, 0.4, 1.05];
    [
        eu * sigma_eu[0] + ph * sigma_ph[0],
        eu * sigma_eu[1] + ph * sigma_ph[1],
        eu * sigma_eu[2] + ph * sigma_ph[2],
    ]
}

/// Evaluates Zinke et al. (2008) dual-scattering hair global multiple-scattering attenuation
/// `T_f = (forward_scatter ^ (strand_density * optical_depth)) * exp(-strand_density * optical_depth * (1 - forward_scatter))`.
#[must_use]
pub fn dual_scattering_hair_attenuation(
    forward_scatter: f32,
    strand_density: f32,
    optical_depth: f32,
) -> f32 {
    if !forward_scatter.is_finite() || !strand_density.is_finite() || !optical_depth.is_finite() {
        return 0.0;
    }
    let a_f = forward_scatter.clamp(0.0, 1.0);
    let n_b = (strand_density.max(0.0) * optical_depth.max(0.0)).min(60.0);
    if n_b == 0.0 {
        return 1.0;
    }
    if a_f <= 0.0 {
        return 0.0;
    }
    (a_f.powf(n_b) * (-n_b * (1.0 - a_f)).exp()).clamp(0.0, 1.0)
}

#[cfg(test)]
mod hair_tests {
    use super::*;

    #[test]
    fn marschner_azimuthal_and_melanin_absorption_follow_spectral_order() {
        let lobes_tx = marschner_azimuthal_scattering_n(0.0, 0.25);
        let lobes_back = marschner_azimuthal_scattering_n(1.0, 0.25);
        assert!(lobes_tx[1] > lobes_back[1]);
        assert!(lobes_back[0] > lobes_tx[0]);

        let sigma = hair_melanin_absorption_sigma_a(1.0, 0.5);
        // Blue absorbs strongest, Red absorbs weakest -> warm brown/reddish transmittance.
        assert!(sigma[0] < sigma[1] && sigma[1] < sigma[2]);
    }

    #[test]
    fn dual_scattering_attenuation_decays_with_optical_depth() {
        assert_eq!(dual_scattering_hair_attenuation(0.8, 0.7, 0.0), 1.0);
        let shallow = dual_scattering_hair_attenuation(0.8, 0.7, 1.0);
        let deep = dual_scattering_hair_attenuation(0.8, 0.7, 4.0);
        assert!(shallow > deep && deep > 0.0);
    }
}
