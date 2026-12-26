use bytemuck::{Pod, Zeroable};
use glam::camera::rh::{
    proj::directx::{orthographic, perspective},
    view::look_at_mat4,
};
use glam::{Mat4, Vec3};
use voxy_core::{CHUNK_EDGE, ChunkPos};

use super::pipelines::create_camera_bind_group;
use super::{CameraView, RendererError};
use crate::BodycamRig;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct CameraUniform {
    pub(super) view_proj: [[f32; 4]; 4],
    pub(super) raster: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct PhotorealCameraUniform {
    pub(super) view_proj: [[f32; 4]; 4],
    pub(super) camera_eye: [f32; 4],
    pub(super) flashlight_pos: [f32; 4],
    pub(super) flashlight_dir: [f32; 4],
    pub(super) subject_spheres: [[f32; 4]; 12],
    pub(super) viewport: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct ChunkMeta {
    pub(super) relative_origin: [i32; 4],
    pub(super) light_info: [u32; 4],
}

#[derive(Debug)]
pub(super) struct SharedCameraBindings {
    ring: crate::SharedUploadRing,
    groups: Vec<wgpu::BindGroup>,
}

impl SharedCameraBindings {
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        camera: &wgpu::Buffer,
        metadata: &wgpu::Buffer,
        light: &wgpu::Buffer,
    ) -> Option<Self> {
        let ring =
            crate::SharedUploadRing::new(device, camera.size(), wgpu::BufferUsages::UNIFORM)?;
        let groups = ring
            .buffers()
            .map(|buffer| create_camera_bind_group(device, layout, buffer, metadata, light))
            .collect();
        Some(Self { ring, groups })
    }

    pub(super) fn refresh(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        metadata: &wgpu::Buffer,
        light: &wgpu::Buffer,
    ) {
        self.groups = self
            .ring
            .buffers()
            .map(|buffer| create_camera_bind_group(device, layout, buffer, metadata, light))
            .collect();
    }

    pub(super) fn select(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        legacy: &wgpu::Buffer,
        legacy_group: &wgpu::BindGroup,
        data: &[u8],
    ) -> wgpu::BindGroup {
        let (slot, _) = self
            .ring
            .write_or_stage(encoder, legacy, |mut bytes| bytes.copy_from_slice(data))
            .expect("live shared renderer camera");
        self.groups.get(slot).unwrap_or(legacy_group).clone()
    }
}

// One 128th of a pixel along each face axis closes fixed-point raster
// cracks at greedy T-junctions. Bound the extension on subpixel blocks
// even for tiny targets. The CPU expands its rejection tests accordingly.
pub(super) const MAX_EDGE_GUARD: f32 = 0.05;

pub(super) fn camera_uniform(width: u32, height: u32, camera: CameraView) -> CameraUniform {
    let vp = camera_view_projection(width, height, camera);
    let pixels_per_unit = 0.5 * height.max(1) as f32 * vp.row(1).truncate().length();
    let guard = (1. / (128. * pixels_per_unit)).min(MAX_EDGE_GUARD);
    CameraUniform {
        view_proj: vp.to_cols_array_2d(),
        raster: [guard, 0., 0., 0.],
    }
}

pub(super) fn photoreal_camera_uniform(
    width: u32,
    height: u32,
    camera: CameraView,
    rig: &BodycamRig,
    flashlight_pos: Vec3,
    flashlight_dir: Vec3,
    wetness: f32,
) -> PhotorealCameraUniform {
    PhotorealCameraUniform {
        subject_spheres: [[0.0; 4]; 12],
        viewport: [width as f32, height as f32, 0.0, 0.0],
        view_proj: perspective_camera_view_projection(width, height, camera).to_cols_array_2d(),
        camera_eye: [
            camera.eye.x,
            camera.eye.y,
            camera.eye.z,
            rig.elapsed_seconds,
        ],
        flashlight_pos: [
            flashlight_pos.x,
            flashlight_pos.y,
            flashlight_pos.z,
            if rig.flashlight_enabled { 1.0 } else { 0.0 },
        ],
        flashlight_dir: [
            flashlight_dir.x,
            flashlight_dir.y,
            flashlight_dir.z,
            wetness,
        ],
    }
}

pub(super) fn perspective_parameters(width: u32, height: u32, camera: CameraView) -> [f32; 4] {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let fov = camera.vertical_fov_radians.clamp(0.15, 2.65);
    let near = camera.near_plane.clamp(0.02, 10.0);
    [fov, aspect, near, 512.]
}

pub(super) fn perspective_camera_view_projection(
    width: u32,
    height: u32,
    camera: CameraView,
) -> Mat4 {
    let [fov, aspect, near, far] = perspective_parameters(width, height, camera);
    // Reverse-Z perspective projection: near maps to z=1, far (512.0) maps to z=0.
    let projection = perspective(fov, aspect, far, near);
    let view = look_at_mat4(camera.eye, camera.target, camera.up);
    projection * view
}

// Allow the elevated follow camera to see past the target at map
// distances. Normal views retain the old reverse-Z matrix bit for bit.
// Perspective bodycam keeps its own independent range.
pub(super) fn orthographic_far(camera: CameraView) -> f32 {
    (2. * camera.eye.distance(camera.target) + 32.).clamp(512., 4096.)
}

pub(super) fn camera_view_projection(width: u32, height: u32, camera: CameraView) -> Mat4 {
    let [half_width, half_height] = camera_half_extents(width, height, camera);
    // Swap near/far to retain the renderer's reverse-Z depth convention.
    let projection = orthographic(
        -half_width,
        half_width,
        -half_height,
        half_height,
        orthographic_far(camera),
        camera.near_plane,
    );
    let view = look_at_mat4(camera.eye, camera.target, camera.up);
    projection * view
}

pub(super) fn camera_half_extents(width: u32, height: u32, camera: CameraView) -> [f32; 2] {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let distance = camera.eye.distance(camera.target);
    let half_height = (distance * (camera.vertical_fov_radians * 0.5).tan()).max(1.0);
    let half_width = half_height * aspect;
    [half_width, half_height]
}

#[cfg(test)]
pub(super) fn chunk_intersects_frustum(view_projection: Mat4, relative_origin: [i32; 4]) -> bool {
    let min = Vec3::new(
        relative_origin[0] as f32,
        relative_origin[1] as f32,
        relative_origin[2] as f32,
    );
    let bounds = crate::SceneBounds {
        min,
        max: min + Vec3::splat(CHUNK_EDGE as f32),
    };
    crate::visibility::planes::Planes::new(view_projection).classify(bounds)
        != crate::visibility::planes::Clip::Outside
}

pub(super) fn relative_chunk_origin(
    pos: ChunkPos,
    anchor: ChunkPos,
) -> Result<[i32; 4], RendererError> {
    fn component(value: i64, anchor: i64) -> Result<i32, RendererError> {
        value
            .checked_sub(anchor)
            .and_then(|delta| delta.checked_mul(CHUNK_EDGE))
            .and_then(|voxels| i32::try_from(voxels).ok())
            .ok_or(RendererError::OriginOutOfRange)
    }
    Ok([
        component(pos.x, anchor.x)?,
        component(pos.y, anchor.y)?,
        component(pos.z, anchor.z)?,
        0,
    ])
}

pub(super) fn pack_light_words(
    light: Option<&[u8]>,
    output: &mut Vec<u32>,
) -> Result<(), RendererError> {
    let bytes = light.unwrap_or(&[]);
    if !bytes.is_empty() && bytes.len() != voxy_core::CHUNK_VOLUME {
        return Err(RendererError::InvalidLightVolume(bytes.len()));
    }
    output.reserve(voxy_core::CHUNK_VOLUME / 4);
    if bytes.is_empty() {
        output.resize(
            output.len() + voxy_core::CHUNK_VOLUME / 4,
            u32::from_le_bytes([0xf0; 4]),
        );
    } else if cfg!(target_endian = "little")
        && let Ok(words) = bytemuck::try_cast_slice::<u8, u32>(bytes)
    {
        output.extend_from_slice(words);
    } else {
        output.extend(
            bytes
                .chunks_exact(4)
                .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])),
        );
    }
    Ok(())
}

#[cfg(test)]
mod light_upload_tests {
    use super::*;

    #[test]
    fn packs_aligned_and_unaligned_light_without_changing_bytes() {
        let words = vec![0x89ab_cdef_u32; voxy_core::CHUNK_VOLUME / 4 + 1];
        let bytes = bytemuck::cast_slice::<u32, u8>(&words);
        for offset in 0..4 {
            let input = &bytes[offset..offset + voxy_core::CHUNK_VOLUME];
            let expected = input
                .chunks_exact(4)
                .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
                .collect::<Vec<_>>();
            let mut actual = vec![42];
            pack_light_words(Some(input), &mut actual).unwrap();
            assert_eq!(actual[0], 42);
            assert_eq!(actual[1..], expected);
        }
    }
}
