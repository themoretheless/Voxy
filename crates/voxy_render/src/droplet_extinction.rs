//! Physical droplet extinction upload through the existing compute job/readback owner.
use crate::ComputeError;
pub const DROPLET_EXTINCTION_REFERENCE_SHADER: &str =
    include_str!("droplet_extinction_reference.wgsl");
pub const DROPLET_EXTINCTION_SHADER: &str = concat!(
    include_str!("droplet_extinction_common.wgsl"),
    include_str!("droplet_extinction.wgsl")
);
pub const DROPLET_EXTINCTION_COMPOSITE_SHADER: &str = concat!(
    include_str!("droplet_extinction_common.wgsl"),
    include_str!("droplet_extinction_composite.wgsl")
);
/// Read-only physical field transport; the renderer does not own the simulation.
#[derive(Clone, Copy, Debug)]
pub struct ExtinctionGridView<'a> {
    pub origin: [f64; 3],
    pub spacing: [f64; 3],
    pub shape: [usize; 3],
    pub extinction_m_inverse: &'a [f64],
}
#[derive(Debug)]
pub struct DropletExtinctionComputeInput {
    words: Vec<u32>,
    cells: usize,
    rays: usize,
}
impl DropletExtinctionComputeInput {
    /// Pack one immutable extinction snapshot and finite line segments; budget includes ABI storage.
    /// Device compute/readback budgets are still admitted by `ComputeProgram::create_job`.
    pub fn new(
        grid: ExtinctionGridView<'_>,
        rays: &[([f64; 3], [f64; 3])],
        max_bytes: usize,
    ) -> Result<Self, ComputeError> {
        let cells = grid.extinction_m_inverse.len();
        let mut data = Self::pack_grid(grid, rays.len(), max_bytes, true)?;
        for &(start, end) in rays {
            let delta: [f32; 3] = std::array::from_fn(|k| (end[k] as f32) - (start[k] as f32));
            if delta.iter().any(|x| !x.is_finite())
                || !delta.iter().map(|x| x * x).sum::<f32>().is_finite()
            {
                return Err(ComputeError::InvalidBuffer);
            }
            for x in start.into_iter().chain(end) {
                data.push(Self::convert(x)?);
            }
            data.extend([0, 0]);
        }
        Ok(Self {
            words: data,
            cells,
            rays: rays.len(),
        })
    }
    fn convert(x: f64) -> Result<u32, ComputeError> {
        let v = x as f32;
        if !v.is_finite() || (x != 0. && v == 0.) {
            Err(ComputeError::InvalidBuffer)
        } else {
            Ok(v.to_bits())
        }
    }

    // Both compute and scene jobs use the same checked grid and segment layout.
    fn pack_grid(
        grid: ExtinctionGridView<'_>,
        ray_count: usize,
        max_bytes: usize,
        reserve_rays: bool,
    ) -> Result<Vec<u32>, ComputeError> {
        let cells = grid.extinction_m_inverse.len();
        let count = grid.shape.iter().try_fold(1usize, |n, &x| n.checked_mul(x));
        if grid.shape.iter().any(|&n| n > i32::MAX as usize)
            || grid
                .shape
                .iter()
                .try_fold(3usize, |sum, &n| sum.checked_add(n))
                .is_none_or(|sum| sum > u32::MAX as usize)
            || count != Some(cells)
            || cells == 0
            || grid.shape.contains(&0)
            || grid.spacing.iter().any(|&x| !x.is_finite() || x <= 0.)
            || grid
                .extinction_m_inverse
                .iter()
                .any(|&x| !x.is_finite() || x < 0.)
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let words = ray_count
            .checked_mul(8)
            .and_then(|r| r.checked_add(cells))
            .and_then(|n| n.checked_add(12))
            .ok_or(ComputeError::InvalidBuffer)?;
        if ray_count == 0
            || words > u32::MAX as usize
            || words
                .checked_mul(4)
                .is_none_or(|n| n > max_bytes || n / 4 > u32::MAX as usize)
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let shape = grid.shape;
        let mut data = Vec::with_capacity(if reserve_rays { words } else { 12 + cells });
        data.extend(shape.map(|n| n as u32));
        data.extend([cells as u32, ray_count as u32, 0]);
        for x in grid.origin.into_iter().chain(grid.spacing) {
            data.push(Self::convert(x)?);
        }
        for k in 0..3 {
            let origin = grid.origin[k] as f32;
            let spacing = grid.spacing[k] as f32;
            let end = origin + grid.shape[k] as f32 * spacing;
            let last = origin + (grid.shape[k] - 1) as f32 * spacing;
            if !end.is_finite() || origin + spacing == origin || last + spacing == last {
                return Err(ComputeError::InvalidBuffer);
            }
        }
        for &x in grid.extinction_m_inverse {
            data.push(Self::convert(x)?);
        }
        Ok(data)
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.words)
    }
    #[must_use]
    pub fn workgroups(&self) -> [u32; 3] {
        [(self.rays as u32).div_ceil(64), 1, 1]
    }
    /// Reject malformed/nonfinite GPU output before publishing transmission.
    pub fn decode(&self, bytes: &[u8]) -> Result<Vec<[f32; 2]>, ComputeError> {
        if bytes.len() != self.words.len() * 4 {
            return Err(ComputeError::InvalidBuffer);
        }
        let mut result = Vec::with_capacity(self.rays);
        for ray in 0..self.rays {
            let base = (12 + self.cells + 8 * ray + 6) * 4;
            let read = |offset| f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
            let tau = read(base);
            let transmission = read(base + 4);
            if !tau.is_finite()
                || tau < 0.
                || !transmission.is_finite()
                || !(0. ..=1.).contains(&transmission)
                || (transmission - (-tau).exp()).abs() > 1e-5
            {
                return Err(ComputeError::InvalidBuffer);
            }
            result.push([tau, transmission]);
        }
        Ok(result)
    }
}

/// Linear-light direct-transmission composition. Alpha is preserved; no in-scattering is inferred.
#[derive(Debug)]
pub struct DropletExtinctionCompositeInput {
    rays: DropletExtinctionComputeInput,
    words: Vec<u32>,
}
impl DropletExtinctionCompositeInput {
    pub fn new(
        grid: ExtinctionGridView<'_>,
        rays: &[([f64; 3], [f64; 3])],
        linear_rgba: &[[f32; 4]],
        max_bytes: usize,
    ) -> Result<Self, ComputeError> {
        if linear_rgba.len() != rays.len()
            || linear_rgba
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || *v < 0.)
            || linear_rgba.iter().any(|v| v[3] > 1.)
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let color_bytes = rays
            .len()
            .checked_mul(16)
            .ok_or(ComputeError::InvalidBuffer)?;
        let remaining = max_bytes
            .checked_sub(color_bytes)
            .ok_or(ComputeError::InvalidBuffer)?;
        let packed = DropletExtinctionComputeInput::new(grid, rays, remaining)?;
        let total = packed
            .words
            .len()
            .checked_add(color_bytes / 4)
            .ok_or(ComputeError::InvalidBuffer)?;
        if total > u32::MAX as usize {
            return Err(ComputeError::InvalidBuffer);
        }
        let mut words = packed.words.clone();
        words.extend(linear_rgba.iter().flatten().map(|v| v.to_bits()));
        Ok(Self {
            rays: packed,
            words,
        })
    }
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.words)
    }
    #[must_use]
    pub fn workgroups(&self) -> [u32; 3] {
        self.rays.workgroups()
    }
    pub fn decode(&self, bytes: &[u8]) -> Result<Vec<[f32; 4]>, ComputeError> {
        if bytes.len() != self.words.len() * 4 {
            return Err(ComputeError::InvalidBuffer);
        }
        let offset = self.rays.words.len() * 4;
        let attenuation = self.rays.decode(&bytes[..offset])?;
        let colors = bytes[offset..]
            .chunks_exact(16)
            .map(|pixel| {
                std::array::from_fn(|k| {
                    f32::from_le_bytes(pixel[k * 4..k * 4 + 4].try_into().unwrap())
                })
            })
            .collect::<Vec<[f32; 4]>>();
        for (i, color) in colors.iter().enumerate() {
            let initial = std::array::from_fn::<_, 4, _>(|k| {
                f32::from_bits(self.words[self.rays.words.len() + 4 * i + k])
            });
            if color.iter().any(|v| !v.is_finite() || *v < 0.)
                || color[3] != initial[3]
                || (0..3).any(|k| color[k] > initial[k])
                || (0..3).any(|k| {
                    (color[k] - initial[k] * attenuation[i][1]).abs() > 2e-6 * initial[k].max(1.)
                })
            {
                return Err(ComputeError::InvalidBuffer);
            }
        }
        Ok(colors)
    }
}

/// Construct world-space segments ending at supplied WebGPU 0..1 opaque depth.
/// Pixel centers use top-left image coordinates; orthographic rays begin at their near plane.
pub fn extinction_segments_from_depth(
    camera: crate::SceneCamera,
    width: u32,
    height: u32,
    depths: &[f32],
) -> Result<Vec<([f64; 3], [f64; 3])>, ComputeError> {
    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(ComputeError::InvalidBuffer)?;
    if width == 0
        || height == 0
        || depths.len() != count
        || depths
            .iter()
            .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
    {
        return Err(ComputeError::InvalidBuffer);
    }
    let inverse = camera
        .view_projection()
        .map_err(|_| ComputeError::InvalidBuffer)?
        .inverse();
    if !inverse.is_finite() {
        return Err(ComputeError::InvalidBuffer);
    }
    let mut rays = Vec::with_capacity(count);
    for (i, &depth) in depths.iter().enumerate() {
        let x = 2. * ((i % width as usize) as f32 + 0.5) / width as f32 - 1.;
        let y = 1. - 2. * ((i / width as usize) as f32 + 0.5) / height as f32;
        let endpoint = inverse.project_point3(glam::Vec3::new(x, y, depth));
        let start = match camera.projection {
            crate::SceneProjection::Perspective { .. } => camera.eye,
            crate::SceneProjection::Orthographic { .. } => {
                inverse.project_point3(glam::Vec3::new(x, y, 0.))
            }
        };
        if !start.is_finite() || !endpoint.is_finite() {
            return Err(ComputeError::InvalidBuffer);
        }
        rays.push((
            start.to_array().map(f64::from),
            endpoint.to_array().map(f64::from),
        ));
    }
    Ok(rays)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_storage_matches_composite_abi_and_admits_exact_byte_budget() {
        let grid = ExtinctionGridView {
            origin: [-1.5, 0., 2.],
            spacing: [0.25, 1., 2.],
            shape: [2, 1, 2],
            extinction_m_inverse: &[0., 0.125, 0.5, 1.],
        };
        let camera = crate::SceneCamera {
            eye: glam::Vec3::new(1., 0., 3.),
            target: glam::Vec3::ZERO,
            up: glam::Vec3::Y,
            projection: crate::SceneProjection::Orthographic {
                left: -2.,
                right: 2.,
                bottom: -1.,
                top: 1.,
                near: 0.,
                far: 10.,
            },
        };
        let reference = DropletExtinctionCompositeInput::new(
            grid,
            &[([0.; 3], [0.; 3]); 15],
            &[[0.; 4]; 15],
            usize::MAX,
        )
        .unwrap();
        let mut expected = reference.words;
        expected.extend(
            camera
                .view_projection()
                .unwrap()
                .inverse()
                .to_cols_array()
                .map(f32::to_bits),
        );
        expected.extend(camera.eye.to_array().map(f32::to_bits));
        expected.extend([1, 5, 3]);
        let budget = expected.len() * 4;
        let scene = DropletExtinctionSceneInput::new(grid, camera, 5, 3, budget).unwrap();
        assert_eq!(scene.words, expected);
        assert_eq!(scene.color_offset, reference.rays.words.len());
        let display = DropletExtinctionSceneInput::pack(grid, camera, 5, 3, budget, false).unwrap();
        let header = 12 + grid.extinction_m_inverse.len();
        assert_eq!(&display.words[..header], &expected[..header]);
        assert_eq!(&display.words[header..], &expected[expected.len() - 22..]);
        assert_eq!(display.workgroups(), scene.workgroups());
        assert!(DropletExtinctionSceneInput::pack(grid, camera, 5, 3, budget - 1, false).is_err());
        assert!(DropletExtinctionSceneInput::new(grid, camera, 5, 3, budget - 1).is_err());
        assert!(
            DropletExtinctionSceneInput::new(grid, camera, u32::MAX, u32::MAX, usize::MAX).is_err()
        );
        let invalid = ExtinctionGridView {
            origin: [f64::INFINITY; 3],
            ..grid
        };
        assert!(DropletExtinctionSceneInput::new(invalid, camera, 5, 3, budget).is_err());
    }

    #[test]
    fn opaque_depth_unprojection_preserves_pixel_center_and_projection_conventions() {
        for projection in [
            crate::SceneProjection::Perspective {
                vertical_fov: 1.,
                aspect: 1.,
                near: 0.1,
                far: 10.,
            },
            crate::SceneProjection::Orthographic {
                left: -1.,
                right: 1.,
                bottom: -1.,
                top: 1.,
                near: 0.1,
                far: 10.,
            },
        ] {
            let camera = crate::SceneCamera {
                eye: glam::Vec3::new(0., 0., 3.),
                target: glam::Vec3::ZERO,
                up: glam::Vec3::Y,
                projection,
            };
            let depths = [0., 0.2, 0.7, 1.];
            let rays = extinction_segments_from_depth(camera, 2, 2, &depths).unwrap();
            let vp = camera.view_projection().unwrap();
            for (i, &(start, end)) in rays.iter().enumerate() {
                let projected = vp.project_point3(glam::Vec3::from_array(end.map(|v| v as f32)));
                assert!((projected.x - [-0.5, 0.5][i % 2]).abs() < 1e-5);
                assert!((projected.y - [0.5, -0.5][i / 2]).abs() < 1e-5);
                assert!((projected.z - depths[i]).abs() < 1e-5);
                match projection {
                    crate::SceneProjection::Perspective { .. } => {
                        assert_eq!(start, camera.eye.to_array().map(f64::from));
                    }
                    crate::SceneProjection::Orthographic { .. } => {
                        let projected =
                            vp.project_point3(glam::Vec3::from_array(start.map(|v| v as f32)));
                        assert!(projected.z.abs() < 1e-5);
                    }
                }
            }
            assert!(extinction_segments_from_depth(camera, 0, 2, &[]).is_err());
            assert!(extinction_segments_from_depth(camera, 2, 2, &[0.; 3]).is_err());
            for depth in [f32::NAN, -0.1, 1.1] {
                assert!(extinction_segments_from_depth(camera, 1, 1, &[depth]).is_err());
            }
        }
    }
}

/// Scene-texture composition storage. Color/depth are sampled on GPU, never reconstructed on CPU.
#[derive(Debug)]
pub struct DropletExtinctionSceneInput {
    words: Vec<u32>,
    pixels: usize,
    color_offset: usize,
    size: [u32; 2],
}
impl DropletExtinctionSceneInput {
    pub fn new(
        grid: ExtinctionGridView<'_>,
        camera: crate::SceneCamera,
        width: u32,
        height: u32,
        max_bytes: usize,
    ) -> Result<Self, ComputeError> {
        Self::pack(grid, camera, width, height, max_bytes, true)
    }

    pub(crate) fn pack(
        grid: ExtinctionGridView<'_>,
        camera: crate::SceneCamera,
        width: u32,
        height: u32,
        max_bytes: usize,
        readback: bool,
    ) -> Result<Self, ComputeError> {
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(ComputeError::InvalidBuffer)?;
        let size = count
            .checked_mul(48)
            .and_then(|n| {
                grid.extinction_m_inverse
                    .len()
                    .checked_mul(4)
                    .and_then(|g| n.checked_add(g))
            })
            .and_then(|n| n.checked_add(136))
            .ok_or(ComputeError::InvalidBuffer)?;
        if count == 0 || size > max_bytes || size / 4 > u32::MAX as usize {
            return Err(ComputeError::InvalidBuffer);
        }
        let inverse = camera
            .view_projection()
            .map_err(|_| ComputeError::InvalidBuffer)?
            .inverse();
        if !inverse.is_finite() {
            return Err(ComputeError::InvalidBuffer);
        }
        // The shader writes the segments and colors. Preserve all zeroed ABI
        // slots without constructing CPU rays, checking each zero or cloning
        // the segment buffer. Reserve the optional nine lighting words only
        // when the caller's byte budget also admits them.
        let header = DropletExtinctionComputeInput::pack_grid(grid, count, max_bytes, false)?;
        let size = if readback {
            size
        } else {
            header.len() * 4 + 88
        };
        let color_offset = header.len() + count * 8;
        let capacity = size / 4 + if max_bytes - size >= 36 { 9 } else { 0 };
        let mut words = vec![0u32; capacity];
        words[..header.len()].copy_from_slice(&header);
        words.truncate(size / 4 - 22);
        words.extend(inverse.to_cols_array().map(f32::to_bits));
        words.extend(camera.eye.to_array().map(f32::to_bits));
        words.push(match camera.projection {
            crate::SceneProjection::Perspective { .. } => 0,
            crate::SceneProjection::Orthographic { .. } => 1,
        });
        words.extend([width, height]);
        Ok(Self {
            words,
            pixels: count,
            color_offset,
            size: [width, height],
        })
    }
    pub(crate) fn validate_scene(
        &self,
        shadow: bool,
        shadow_direction: Option<[f32; 3]>,
        color: &wgpu::Texture,
        depth: &wgpu::Texture,
        max_output_bytes: u64,
    ) -> Result<(), ComputeError> {
        if shadow && self.words[5] != 1 {
            return Err(ComputeError::InvalidBuffer);
        }
        if let Some(expected) = shadow_direction {
            let lighting = self.words.len() - 9;
            let cosine: f32 = (0..3)
                .map(|k| expected[k] * f32::from_bits(self.words[lighting + k]))
                .sum();
            if cosine < 1. - 1e-5 {
                return Err(ComputeError::InvalidBuffer);
            }
        }
        let width = self.size[0];
        let height = self.size[1];
        let output_bytes = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(8))
            .ok_or(ComputeError::InvalidBuffer)?;
        if output_bytes > max_output_bytes {
            return Err(ComputeError::MemoryBudget);
        }
        if [color, depth].iter().any(|t| {
            t.width() != width
                || t.height() != height
                || t.sample_count() != 1
                || t.dimension() != wgpu::TextureDimension::D2
                || !t.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
        }) {
            return Err(ComputeError::InvalidBuffer);
        }
        if self.words[5] == 1 {
            let lighting = self.words.len() - 9;
            let albedo = f32::from_bits(self.words[lighting + 6]);
            let g = f32::from_bits(self.words[lighting + 7]).abs();
            let maximum_phase = (1. + g) / (4. * std::f32::consts::PI * (1. - g).powi(2));
            if (0..3).any(|k| {
                f32::from_bits(self.words[lighting + 3 + k]) * (albedo * maximum_phase) > 65504.
            }) {
                return Err(ComputeError::Unsupported);
            }
        }
        Ok(())
    }

    /// Optional single scattering; scalar calibration remains explicit. The
    /// budget bounds DDA cell visits across every pixel, not measured GPU time.
    pub fn with_directional_scattering(
        self,
        lighting: DirectionalScatteringOptions,
        max_bytes: usize,
        max_cell_visits: u64,
    ) -> Result<Self, ComputeError> {
        let bound =
            u64::from(self.words[0]) + u64::from(self.words[1]) + u64::from(self.words[2]) + 3;
        let visits = (3 * u64::from(lighting.samples) + 1)
            .checked_mul(bound)
            .ok_or(ComputeError::InvalidBuffer)?;
        self.pack_scattering(lighting, max_bytes, max_cell_visits, visits)
    }

    // The grid and inverse projection are the only storage binding on the
    // display path. Keep the diagnostic layout limit of pack() unchanged.
    pub(crate) fn for_display(
        grid: ExtinctionGridView<'_>,
        camera: crate::SceneCamera,
        [width, height]: [u32; 2],
        lighting: Option<DirectionalScatteringOptions>,
        max_binding: usize,
        max_cell_visits: u64,
    ) -> Result<Self, ComputeError> {
        let grid_bytes = grid
            .extinction_m_inverse
            .len()
            .checked_mul(4)
            .and_then(|b| b.checked_add(if lighting.is_some() { 172 } else { 136 }))
            .ok_or(ComputeError::InvalidBuffer)?;
        if grid_bytes > max_binding {
            return Err(ComputeError::MemoryBudget);
        }
        // pack() still validates all offsets in the equivalent readback ABI.
        // It does not allocate the 48-byte segment and color records here.
        let logical_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(48))
            .and_then(|n| n.checked_add(grid_bytes))
            .ok_or(ComputeError::InvalidBuffer)?;
        let input = Self::pack(grid, camera, width, height, logical_len, false)?;
        let Some(light) = lighting else {
            return Ok(input);
        };
        if input.words[3] == 1 {
            // scene_segment_tau reads one cell, without DDA. One view ray,
            // one initial shadow ray, then one segment and one new shadow
            // ray per interval. Shared endpoints are never retraced.
            let visits = crate::scene_fog::one_cell_visits(light.samples);
            input.pack_scattering(light, max_binding, max_cell_visits, visits)
        } else {
            input.with_directional_scattering(light, max_binding, max_cell_visits)
        }
    }

    fn pack_scattering(
        mut self,
        lighting: DirectionalScatteringOptions,
        max_bytes: usize,
        max_cell_visits: u64,
        visits_per_pixel: u64,
    ) -> Result<Self, ComputeError> {
        if self.words[5] != 0
            || self
                .bytes()
                .len()
                .checked_add(36)
                .is_none_or(|n| n > max_bytes)
            || lighting.samples == 0
            || lighting.samples > 128
            || !lighting.albedo.is_finite()
            || !(0. ..=1.).contains(&lighting.albedo)
            || !lighting.asymmetry.is_finite()
            || lighting.asymmetry.abs() >= 1.
            || lighting
                .irradiance_rgb
                .iter()
                .any(|v| !v.is_finite() || *v < 0.)
            || lighting.direction_to_light.iter().any(|v| !v.is_finite())
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let scale = lighting
            .direction_to_light
            .iter()
            .map(|v| v.abs())
            .fold(0_f32, f32::max);
        let scaled = lighting.direction_to_light.map(|v| v / scale);
        let length = scaled.iter().fold(0_f32, |a, &v| a.hypot(v));
        if !length.is_finite() || length == 0. {
            return Err(ComputeError::InvalidBuffer);
        }
        let direction = scaled.map(|v| v / length);
        let g = lighting.asymmetry.abs();
        let maximum_phase = (1. + g) / (4. * std::f32::consts::PI * (1. - g).powi(2));
        if lighting
            .irradiance_rgb
            .iter()
            .any(|v| !(v * (lighting.albedo * maximum_phase)).is_finite())
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let extent = std::array::from_fn::<_, 3, _>(|k| {
            f32::from_bits(self.words[9 + k]) * self.words[k] as f32
        });
        let shadow_length = 2. * extent.iter().fold(0_f32, |a, &v| a.hypot(v));
        if !shadow_length.is_finite()
            || !(shadow_length * shadow_length).is_finite()
            || (0..3)
                .any(|k| !(f32::from_bits(self.words[6 + k]).abs() + shadow_length).is_finite())
        {
            return Err(ComputeError::InvalidBuffer);
        }
        let visits = (self.pixels as u64)
            .checked_mul(visits_per_pixel)
            .ok_or(ComputeError::InvalidBuffer)?;
        if visits > max_cell_visits {
            return Err(ComputeError::WorkBudget);
        }
        self.words[5] = 1;
        self.words.extend(direction.map(f32::to_bits));
        self.words.extend(lighting.irradiance_rgb.map(f32::to_bits));
        self.words.extend([
            lighting.albedo.to_bits(),
            lighting.asymmetry.to_bits(),
            lighting.samples,
        ]);
        Ok(self)
    }
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.words)
    }
    #[must_use]
    pub fn workgroups(&self) -> [u32; 3] {
        [self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1]
    }
    /// Borrow the compute job's output for direct linear-color composition.
    /// The job must have completed its scene dispatch before the graphics pass.
    #[must_use]
    pub fn color_output<'a>(&self, buffer: &'a wgpu::Buffer) -> crate::StorageColorView<'a> {
        crate::StorageColorView {
            buffer,
            width: self.size[0],
            height: self.size[1],
            offset_words: self.color_offset as u32,
        }
    }
    pub fn decode(&self, bytes: &[u8]) -> Result<Vec<[f32; 4]>, ComputeError> {
        if bytes.len() != self.words.len() * 4 {
            return Err(ComputeError::InvalidBuffer);
        }
        for ray in 0..self.pixels {
            let base = (12 + self.words[3] as usize + 8 * ray + 6) * 4;
            let read = |offset| f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
            let tau = read(base);
            let transmission = read(base + 4);
            if !tau.is_finite()
                || tau < 0.
                || !transmission.is_finite()
                || !(0. ..=1.).contains(&transmission)
                || (transmission - (-tau).exp()).abs() > 1e-5
            {
                return Err(ComputeError::InvalidBuffer);
            }
        }
        let end = self.color_offset * 4 + self.pixels * 16;
        let colors = bytes[self.color_offset * 4..end]
            .chunks_exact(16)
            .map(|pixel| {
                std::array::from_fn(|k| {
                    f32::from_le_bytes(pixel[k * 4..k * 4 + 4].try_into().unwrap())
                })
            })
            .collect::<Vec<[f32; 4]>>();
        if colors
            .iter()
            .any(|c| c.iter().any(|v| !v.is_finite() || *v < 0.) || c[3] > 1.)
        {
            return Err(ComputeError::InvalidBuffer);
        }
        Ok(colors)
    }
}
pub const DROPLET_EXTINCTION_SCENE_SHADER: &str = concat!(
    include_str!("medium_transport.wgsl"),
    include_str!("droplet_extinction_common.wgsl"),
    include_str!("droplet_extinction_scene.wgsl"),
    include_str!("scene_fog/optics.wgsl"),
    include_str!("droplet_extinction_readback.wgsl")
);

/// Reusable scene-texture extinction pipeline, independent of physical state owners.
/// Produces linear HDR color for the existing exposure/tone-mapping display passes.
#[derive(Debug)]
pub struct DropletExtinctionPass {
    device: wgpu::Device,
    compute: crate::ComputeProgram,
    blit: std::sync::Arc<crate::StorageColorBlit>,
    shadow: Option<crate::shadow_visibility::ShadowBindings>,
    shadow_direction: Option<[f32; 3]>,
}
impl DropletExtinctionPass {
    /// Retain an immutable light-transform/settings snapshot and the existing
    /// opaque raster shadow map. Encode that map before fog on the same queue.
    /// Requires an invertible affine projection with conventional depth. Prepare
    /// rejects scattering directions inconsistent with its light rays.
    /// Outside the shadow projection remains lit, matching surface lighting.
    pub async fn with_directional_shadow(
        device: &wgpu::Device,
        map: &crate::ShadowMap,
        settings: crate::ShadowSettings,
    ) -> Result<Self, ComputeError> {
        let shadow_direction = directional_shadow_direction(settings)?;
        let shadow = crate::shadow_visibility::ShadowBindings::with_visibility(
            device,
            map,
            settings,
            wgpu::ShaderStages::COMPUTE,
        )
        .map_err(|e| ComputeError::Validation(e.to_string()))?;
        let source = format!(
            "{}\n{}",
            DROPLET_EXTINCTION_SCENE_SHADER.replace(
                "fn solid_visibility(world:vec3<f32>)->f32 {return 1.0;}",
                "fn solid_visibility(world:vec3<f32>)->f32 {return shadow_visibility(world);}"
            ),
            crate::shadow_visibility::SHADOW.replace("@group(2)", "@group(1)")
        );
        Ok(Self {
            device: device.clone(),
            compute: crate::ComputeProgram::with_scene_binding_layout(
                device,
                &source,
                &shadow.layout,
            )
            .await?,
            blit: std::sync::Arc::new(
                crate::StorageColorBlit::new(device, wgpu::TextureFormat::Rgba16Float).await?,
            ),
            shadow: Some(shadow),
            shadow_direction,
        })
    }
    /// Replace the map/projection/bias/filter snapshot without recompiling the
    /// cached shader. Already prepared frames retain their prior bindings and
    /// direction. Map texels themselves are sampled at execution: order map
    /// writes, consumers, and subsequent map updates on the owning queue.
    /// Errors preserve the old snapshot. Requires a shadow-enabled pass and a
    /// map from this device; unsupported affine projections are rejected.
    pub fn update_directional_shadow(
        &mut self,
        map: &crate::ShadowMap,
        settings: crate::ShadowSettings,
    ) -> Result<(), ComputeError> {
        let current = self.shadow.as_ref().ok_or(ComputeError::Unsupported)?;
        if !map.belongs_to(&self.device) {
            return Err(ComputeError::DeviceMismatch);
        }
        let direction = directional_shadow_direction(settings)?;
        let snapshot = current
            .snapshot(&self.device, map, settings)
            .map_err(|e| ComputeError::Validation(e.to_string()))?;
        self.shadow = Some(snapshot);
        self.shadow_direction = direction;
        Ok(())
    }
    pub async fn new(device: &wgpu::Device) -> Result<Self, ComputeError> {
        Ok(Self {
            device: device.clone(),
            shadow: None,
            shadow_direction: None,
            compute: crate::ComputeProgram::with_scene_textures(
                device,
                DROPLET_EXTINCTION_SCENE_SHADER,
            )
            .await?,
            blit: std::sync::Arc::new(
                crate::StorageColorBlit::new(device, wgpu::TextureFormat::Rgba16Float).await?,
            ),
        })
    }
    /// Prepare only after surface acquisition. Input texture owners stay external;
    /// the frame owns its bounded compute storage and HDR output. Keep the frame
    /// alive through GPU completion. No CPU scene pixels enter this operation.
    pub async fn prepare(
        &self,
        input: &DropletExtinctionSceneInput,
        color: &wgpu::Texture,
        depth: &wgpu::Texture,
        max_output_bytes: u64,
    ) -> Result<DropletExtinctionFrame, ComputeError> {
        input.validate_scene(
            self.shadow.is_some(),
            self.shadow_direction,
            color,
            depth,
            max_output_bytes,
        )?;
        let [width, height] = input.size;
        let job = self
            .compute
            .create_scene_job(
                &self.device,
                input.bytes(),
                &color.create_view(&Default::default()),
                &depth.create_view(&Default::default()),
            )
            .await?;
        let output = crate::ProcessedColorTarget::new(&self.device, width, height, true)
            .map_err(|e| ComputeError::Validation(e.to_string()))?;
        Ok(DropletExtinctionFrame {
            device: self.device.clone(),
            job,
            output,
            shadow: self.shadow.as_ref().map(|s| s.group.clone()),
            blit: self.blit.clone(),
            size: [width, height],
            offset_words: input.color_offset as u32,
            workgroups: input.workgroups(),
        })
    }
}

pub(crate) fn directional_shadow_direction(
    settings: crate::ShadowSettings,
) -> Result<Option<[f32; 3]>, ComputeError> {
    // Conventional orthographic depth increases along photon travel.
    // Inverse clip Z gives the world ray direction, including affine shear.
    let matrix = settings.light_from_world;
    if !matrix.is_finite()
        || matrix.x_axis.w != 0.
        || matrix.y_axis.w != 0.
        || matrix.z_axis.w != 0.
        || matrix.w_axis.w <= 0.
    {
        return Err(ComputeError::InvalidBuffer);
    }
    let determinant = matrix.determinant();
    if !determinant.is_finite() || determinant == 0. {
        return Err(ComputeError::InvalidBuffer);
    }
    let inverse = matrix.inverse();
    let travel = inverse.z_axis.truncate();
    let scale = travel.abs().max_element();
    let scaled = travel / scale;
    let length = scaled.x.hypot(scaled.y).hypot(scaled.z);
    if !inverse.is_finite() || !length.is_finite() || length == 0. {
        return Err(ComputeError::InvalidBuffer);
    }
    Ok(settings.enabled.then_some((-scaled / length).to_array()))
}

/// Pending GPU extinction frame. Encode after scene production and before display.
#[derive(Debug)]
pub struct DropletExtinctionFrame {
    device: wgpu::Device,
    job: crate::ComputeJob,
    shadow: Option<wgpu::BindGroup>,
    output: crate::ProcessedColorTarget,
    blit: std::sync::Arc<crate::StorageColorBlit>,
    size: [u32; 2],
    offset_words: u32,
    workgroups: [u32; 3],
}
impl DropletExtinctionFrame {
    pub async fn encode(&self, encoder: &mut wgpu::CommandEncoder) -> Result<(), ComputeError> {
        self.job
            .encode_step_with_binding(encoder, self.workgroups, self.shadow.as_ref())?;
        self.blit
            .encode_checked(
                &self.device,
                encoder,
                crate::StorageColorView {
                    buffer: self.job.buffer(),
                    width: self.size[0],
                    height: self.size[1],
                    offset_words: self.offset_words,
                },
                self.output.view(),
            )
            .await
    }
    #[must_use]
    pub fn output(&self) -> &wgpu::Texture {
        self.output.texture()
    }
    #[must_use]
    pub fn allocation_bytes(&self) -> u64 {
        self.job.buffer().size()
            + u64::from(self.size[0]) * u64::from(self.size[1]) * 8
            + if self.shadow.is_some() { 80 } else { 0 }
    }
}

/// Optical transport inputs for one distant directional source. Irradiance is
/// incident RGB power per area on a plane normal to the beam outside the medium,
/// in units compatible with scene radiance. HG uses photon travel angles.
#[derive(Clone, Copy, Debug)]
pub struct DirectionalScatteringOptions {
    pub direction_to_light: [f32; 3],
    pub irradiance_rgb: [f32; 3],
    pub albedo: f32,
    pub asymmetry: f32,
    pub samples: u32,
}

/// Evaluates the dual-lobe Henyey-Greenstein volumetric phase function
/// `w * HG(cos_theta, g_forward) + (1 - w) * HG(cos_theta, g_backward)`
/// to capture both strong forward silver-lining Mie scattering (`g_forward > 0`)
/// and glory/fogbow backscattering (`g_backward < 0`) in clouds and mist.
#[must_use]
pub fn double_henyey_greenstein_phase(
    cos_theta: f32,
    g_forward: f32,
    g_backward: f32,
    forward_weight: f32,
) -> f32 {
    if !cos_theta.is_finite()
        || !g_forward.is_finite()
        || !g_backward.is_finite()
        || !forward_weight.is_finite()
    {
        return 0.0;
    }
    let mu = cos_theta.clamp(-1.0, 1.0);
    let w = forward_weight.clamp(0.0, 1.0);
    let hg = |g_raw: f32| -> f32 {
        let g = g_raw.clamp(-0.99, 0.99);
        let g2 = g * g;
        let denom = (1.0 + g2 - 2.0 * g * mu).max(1e-5).powf(1.5);
        (1.0 - g2) / (4.0 * std::f32::consts::PI * denom)
    };
    (w * hg(g_forward) + (1.0 - w) * hg(g_backward)).max(0.0)
}

#[cfg(test)]
mod double_hg_tests {
    use super::*;

    #[test]
    fn double_hg_produces_both_forward_and_backscatter_peaks() {
        let fwd = double_henyey_greenstein_phase(1.0, 0.75, -0.4, 0.7);
        let side = double_henyey_greenstein_phase(0.0, 0.75, -0.4, 0.7);
        let back = double_henyey_greenstein_phase(-1.0, 0.75, -0.4, 0.7);
        assert!(fwd > side && back > side);
    }
}
