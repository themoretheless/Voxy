//! Renderer-side far-LOD macro chunk staging, upload and draw policy.
//!
//! # Scaled geometry
//!
//! Far macro meshes come from `voxy_mesher::build_macro_mesh`: quad origins and extents are
//! coarse macro cells. [`FarGpuQuad`] stores the camera-relative macro block origin, the
//! coarse cell size (`2` at LOD 1, `4` at LOD 2) and the macro cell origin/extents. The far
//! vertex shader (`far_lod.wgsl`) scales cells by the cell size and repeats the material
//! atlas per world block, so macro geometry lines up with near blocks at the handoff.
//!
//! # Lighting policy
//!
//! Far macro chunks do **not** carry per-voxel sky/block light. They are shaded with the
//! same sun direction, ambient floor and LCD quantisation as near chunks, but with full
//! sky light and no block light, plus coarse ambient occlusion from the macro volume. The
//! near layer keeps its exact packed light; far shading is a daylight approximation
//! documented here and in `far_lod.wgsl`.
//!
//! # Translucent policy
//!
//! Macro meshes preserve the opaque, cutout and translucent render layers classified from
//! coarse materials. Far opaque and cutout quads are drawn before near chunks; far
//! translucent quads are sorted back-to-front and drawn before near translucent quads.
//! Far chunks are culled with a macro-block AABB (`32 * cell_size` blocks per axis).
//!
//! Far chunks are drawn by the primary voxel pass (`encode_resident_voxels_to_targets`)
//! using `far_lod.wgsl`, and by the photoreal/bodycam capture pass using
//! `far_photoreal.wgsl` + `far_photoreal_pipeline` with the 320-byte `PhotorealCamera`
//! uniform and the HDR `Rgba16Float` target. The photoreal shader follows
//! `voxel_photoreal.wgsl` for overcast CIE sky/sun, the rock/moss/soil/water palette with
//! multi-scale FBM detail, porous wet darkening, dual-lobe wet clearcoat, screen-space
//! specular AA, puddle masks + rain ripples, sky/environment reflection approximation with
//! Lagarde specular occlusion, IES tactical flashlight and the volumetric dust cone. Far
//! macros carry no per-voxel light volume, so only the light-field exposure, ray-marched
//! voxel sun shadow/puddle wall occlusion, warm block light and skin/hair/eye coat paths
//! are omitted (documented at the shader top).

use super::*;
use bytemuck::{Pod, Zeroable};
use voxy_core::CHUNK_EDGE;
use voxy_mesher::{ChunkMesh, MacroChunkPos, Quad, QuadDiagonal};

/// Human-readable lighting policy for evidence and diagnostics.
pub const FAR_LOD_LIGHTING_POLICY: &str =
    "sun + full-sky ambient (no block light) with coarse macro AO; LCD palette shared with near";
/// Human-readable lighting policy for the far photoreal/bodycam capture path.
pub const FAR_LOD_PHOTOREAL_POLICY: &str = "overcast CIE sky + sun lobe + FBM palette/AA normals + wet clearcoat + puddles/ripples + sky reflection + flashlight + dust/fog; omits per-voxel light field, ray-marched shadows, block light and skin/hair/eye coats";
/// Human-readable translucent policy for evidence and diagnostics.
pub const FAR_LOD_TRANSLUCENT_POLICY: &str =
    "opaque/cutout before near; far translucent back-to-front before near translucent";

/// Maximum far macro chunks accepted by one upload.
pub const MAX_FAR_LOD_CHUNKS: usize = 256;
/// Maximum far quad payload bytes accepted by one upload.
pub const MAX_FAR_LOD_BYTES: usize = 32 * 1024 * 1024;

/// Scaled far macro quad in vertex-instance layout (32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Pod, Zeroable)]
pub struct FarGpuQuad {
    /// Coarse cell origin `x,y,z`; `w` is the macro cell size in blocks (`2` or `4`).
    pub origin: [u8; 4],
    /// Quad extents in coarse cells, face code, padding.
    pub extent_face: [u8; 4],
    /// Material atlas layer and render layer code.
    pub material_layer: [u16; 2],
    /// Coarse AO corners and quad diagonal flag, matching [`GpuQuad`].
    pub ao_diagonal: [u8; 4],
    /// Camera-relative world block origin of the macro chunk.
    pub macro_origin: [i32; 4],
}

impl FarGpuQuad {
    fn from_quad(quad: Quad, cell_size: u8, macro_origin: [i32; 4]) -> Self {
        Self {
            origin: [quad.origin[0], quad.origin[1], quad.origin[2], cell_size],
            extent_face: [
                quad.extent_u.get(),
                quad.extent_v.get(),
                pipelines::face_code(quad.face),
                0,
            ],
            material_layer: [quad.material.0, pipelines::layer_code(quad.layer)],
            ao_diagonal: [
                quad.ao[0],
                quad.ao[1],
                quad.ao[2],
                (quad.ao[3] & 0x7f) | (u8::from(quad.diagonal == QuadDiagonal::Vu) << 7),
            ],
            macro_origin,
        }
    }
}

/// One far macro chunk's draw ranges inside the prepared far quad buffer.
#[derive(Clone, Debug)]
pub(super) struct FarChunkDraws {
    pub origin: [i32; 4],
    pub cell_size: u8,
    pub opaque: std::ops::Range<u32>,
    pub cutout: std::ops::Range<u32>,
    pub translucent: std::ops::Range<u32>,
}

/// CPU staging of one far-LOD window relative to `camera_anchor`. Holds no GPU resources.
#[derive(Clone, Debug)]
pub struct PreparedFarLod {
    quads: Vec<FarGpuQuad>,
    draws: Vec<FarChunkDraws>,
    quad_count: u32,
    camera_anchor: ChunkPos,
    bytes: usize,
}

impl PreparedFarLod {
    /// Packs scaled far macro quads relative to `camera_anchor`.
    ///
    /// # Errors
    /// Rejects too many chunks, oversized quad payloads, invalid macro positions, or
    /// camera-relative origins outside `i32`.
    pub fn try_pack(
        chunks: &[(MacroChunkPos, &ChunkMesh)],
        camera_anchor: ChunkPos,
    ) -> Result<Self, RendererError> {
        if chunks.len() > MAX_FAR_LOD_CHUNKS {
            return Err(RendererError::TooManyChunks(chunks.len()));
        }
        let total_quads: usize = chunks.iter().map(|(_, mesh)| mesh.quad_count()).sum();
        let quad_count = u32::try_from(total_quads).map_err(|_| RendererError::MeshTooLarge)?;
        let bytes = total_quads
            .checked_mul(size_of::<FarGpuQuad>())
            .ok_or(RendererError::MeshTooLarge)?;
        if bytes > MAX_FAR_LOD_BYTES {
            return Err(RendererError::MeshTooLarge);
        }
        let anchor_origin = [
            camera_anchor
                .x
                .checked_mul(CHUNK_EDGE)
                .ok_or(RendererError::OriginOutOfRange)?,
            camera_anchor
                .y
                .checked_mul(CHUNK_EDGE)
                .ok_or(RendererError::OriginOutOfRange)?,
            camera_anchor
                .z
                .checked_mul(CHUNK_EDGE)
                .ok_or(RendererError::OriginOutOfRange)?,
        ];
        let mut quads = Vec::with_capacity(total_quads);
        let mut draws = Vec::with_capacity(chunks.len());
        for &(pos, mesh) in chunks {
            let origin = pos.block_origin().ok_or(RendererError::OriginOutOfRange)?;
            let mut offset = [0_i32; 3];
            for axis in 0..3 {
                offset[axis] = origin[axis]
                    .checked_sub(anchor_origin[axis])
                    .and_then(|delta| i32::try_from(delta).ok())
                    .ok_or(RendererError::OriginOutOfRange)?;
            }
            let relative = [offset[0], offset[1], offset[2], 0];
            let cell_size =
                u8::try_from(pos.cell_size()).map_err(|_| RendererError::MeshTooLarge)?;
            let opaque_start =
                u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            for quad in mesh.opaque.iter().copied() {
                quads.push(FarGpuQuad::from_quad(quad, cell_size, relative));
            }
            let cutout_start =
                u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            for quad in mesh.cutout.iter().copied() {
                quads.push(FarGpuQuad::from_quad(quad, cell_size, relative));
            }
            let translucent_start =
                u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            for quad in mesh.translucent.iter().copied() {
                quads.push(FarGpuQuad::from_quad(quad, cell_size, relative));
            }
            let end = u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            if end == opaque_start {
                continue;
            }
            draws.push(FarChunkDraws {
                origin: relative,
                cell_size,
                opaque: opaque_start..cutout_start,
                cutout: cutout_start..translucent_start,
                translucent: translucent_start..end,
            });
        }
        Ok(Self {
            quads,
            draws,
            quad_count,
            camera_anchor,
            bytes,
        })
    }

    /// Number of far macro quads staged (all layers).
    #[must_use]
    pub const fn quad_count(&self) -> u32 {
        self.quad_count
    }

    /// Number of far macro chunks staged (empty chunks excluded).
    #[must_use]
    pub fn chunk_count(&self) -> usize {
        self.draws.len()
    }

    /// Bytes of staged far quad vertices.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.bytes
    }

    /// Camera chunk anchor the staged quads are relative to.
    #[must_use]
    pub const fn camera_anchor(&self) -> ChunkPos {
        self.camera_anchor
    }
}

impl Renderer {
    /// Uploads a far-LOD layer and makes it resident for drawing.
    ///
    /// # Errors
    /// Returns device or packing errors before replacing the resident far layer.
    pub fn upload_far_lod(
        &mut self,
        chunks: &[(MacroChunkPos, &ChunkMesh)],
        camera_anchor: ChunkPos,
    ) -> Result<(), RendererError> {
        self.check_device()?;
        let prepared = PreparedFarLod::try_pack(chunks, camera_anchor)?;
        self.publish_far_lod(prepared);
        Ok(())
    }

    /// Publishes already packed far-LOD staging that was packed for the current anchor.
    ///
    /// # Errors
    /// Returns a device failure before replacing the resident far layer.
    pub fn upload_prepared_far_lod(
        &mut self,
        prepared: PreparedFarLod,
    ) -> Result<(), RendererError> {
        self.check_device()?;
        self.publish_far_lod(prepared);
        Ok(())
    }

    /// Removes the resident far-LOD layer without touching near chunks.
    pub fn clear_far_lod(&mut self) {
        self.far_draws.clear();
        self.far_chunk_count = 0;
        self.far_quad_count = 0;
        self.far_upload_bytes = 0;
    }

    fn publish_far_lod(&mut self, prepared: PreparedFarLod) {
        let PreparedFarLod {
            quads,
            draws,
            quad_count,
            camera_anchor,
            bytes,
        } = prepared;
        pipelines::write_or_grow_buffer(
            &self.device,
            &self.queue,
            &mut self.far_quad_buffer,
            &mut self.far_quad_capacity,
            &quads,
            wgpu::BufferUsages::VERTEX,
            "Voxy far LOD macro quads",
        );
        self.far_upload_bytes = bytes;
        self.far_quad_count = quad_count;
        self.far_chunk_count = draws.len();
        self.far_draws = draws;
        self.far_camera_anchor = camera_anchor;
    }

    /// Resident far macro chunk count.
    #[must_use]
    pub fn far_chunk_count(&self) -> usize {
        self.far_chunk_count
    }

    /// Resident far macro quad count (all layers).
    #[must_use]
    pub fn far_quad_count(&self) -> u32 {
        self.far_quad_count
    }

    /// Bytes written by the last far-LOD upload.
    #[must_use]
    pub fn far_upload_bytes(&self) -> usize {
        self.far_upload_bytes
    }

    /// Allocated size of the resident far quad buffer.
    #[must_use]
    pub fn far_buffer_bytes(&self) -> u64 {
        self.far_quad_buffer.size()
    }

    /// Camera anchor the resident far-LOD quads are relative to.
    #[must_use]
    pub fn far_camera_anchor(&self) -> ChunkPos {
        self.far_camera_anchor
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU8;
    use std::sync::Arc;

    use voxy_core::f16_to_f32;
    use voxy_mesher::{ChunkMesh, FaceDir, LocalAabb, MaterialId, Quad, QuadDiagonal, RenderLayer};

    use super::super::camera_math::perspective_camera_view_projection;
    use super::*;

    fn top_quad(origin_y: u8, material: u16) -> Quad {
        Quad {
            origin: [0, origin_y, 0],
            extent_u: NonZeroU8::new(32).unwrap(),
            extent_v: NonZeroU8::new(32).unwrap(),
            face: FaceDir::PosY,
            material: MaterialId(material),
            layer: RenderLayer::Opaque,
            ao: [3; 4],
            diagonal: QuadDiagonal::Uv,
        }
    }

    fn far_mesh(material: u16) -> ChunkMesh {
        ChunkMesh {
            opaque: vec![top_quad(0, material)].into_boxed_slice(),
            cutout: Box::new([]),
            translucent: Box::new([]),
            bounds: LocalAabb::EMPTY,
        }
    }

    #[test]
    fn prepared_far_lod_scales_origins_and_packs_layers() {
        let mut mesh = far_mesh(0);
        let mut translucent = top_quad(1, 2);
        translucent.layer = RenderLayer::Translucent;
        mesh.translucent = vec![translucent].into_boxed_slice();
        let pos = MacroChunkPos::new(2, 1, 0, -1).unwrap();
        let anchor = ChunkPos { x: 0, y: 0, z: 0 };
        let prepared = PreparedFarLod::try_pack(&[(pos, &mesh)], anchor).unwrap();
        assert_eq!(prepared.chunk_count(), 1);
        assert_eq!(prepared.quad_count(), 2);
        assert_eq!(prepared.bytes(), 2 * 32);
        assert_eq!(prepared.camera_anchor(), anchor);
        // LOD 2 macro chunk (1, 0, -1) starts at blocks (128, 0, -128).
        assert_eq!(prepared.draws[0].origin, [128, 0, -128, 0]);
        assert_eq!(prepared.draws[0].cell_size, 4);
        assert_eq!(prepared.quads[0].origin, [0, 0, 0, 4]);
        assert_eq!(prepared.quads[0].macro_origin, [128, 0, -128, 0]);
        assert_eq!(prepared.quads[0].material_layer, [0, 0]);
        assert_eq!(prepared.quads[1].origin, [0, 1, 0, 4]);
        assert_eq!(prepared.quads[1].material_layer, [2, 2]);
        assert_eq!(prepared.draws[0].opaque, 0..1);
        assert_eq!(prepared.draws[0].cutout, 1..1);
        assert_eq!(prepared.draws[0].translucent, 1..2);

        let anchored =
            PreparedFarLod::try_pack(&[(pos, &mesh)], ChunkPos { x: 1, y: 0, z: 0 }).unwrap();
        assert_eq!(anchored.draws[0].origin, [96, 0, -128, 0]);
        assert_eq!(std::mem::size_of::<FarGpuQuad>(), 32);

        let empty = ChunkMesh {
            opaque: Box::new([]),
            cutout: Box::new([]),
            translucent: Box::new([]),
            bounds: LocalAabb::EMPTY,
        };
        let prepared = PreparedFarLod::try_pack(&[(pos, &empty)], anchor).unwrap();
        assert_eq!(prepared.chunk_count(), 0);
        assert_eq!(prepared.quad_count(), 0);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "validates the far pipeline, buffers and both encoded layers in one scenario"
    )]
    fn noop_backend_validates_far_pipeline_and_encoded_layers() {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor {
            label: Some("Voxy far LOD validation device"),
            ..Default::default()
        });
        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera_layout = create_camera_layout(&device);
        let material_layout = create_material_layout(&device);
        let far_pipeline = pipelines::create_far_pipelines(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &camera_layout,
            &material_layout,
        );
        let camera = CameraView {
            eye: Vec3::new(32.0, 80.0, 96.0),
            target: Vec3::new(32.0, 0.0, 32.0),
            ..CameraView::default()
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far test camera"),
            contents: bytemuck::bytes_of(&camera_uniform(64, 64, camera)),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let chunk_meta = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far test metadata"),
            contents: bytemuck::bytes_of(&ChunkMeta::zeroed()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let light_data = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far test light"),
            contents: bytemuck::bytes_of(&u32::from_le_bytes([0xf0; 4])),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let camera_bind = create_camera_bind_group(
            &device,
            &camera_layout,
            &camera_buffer,
            &chunk_meta,
            &light_data,
        );
        let materials = MaterialSet::upload(&device, &queue, &default_material_pack());
        let material_bind = create_material_bind_group(&device, &material_layout, &materials);
        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let mut mesh = far_mesh(0);
        mesh.cutout = vec![top_quad(1, 1)].into_boxed_slice();
        mesh.translucent = vec![top_quad(2, 2)].into_boxed_slice();
        let prepared =
            PreparedFarLod::try_pack(&[(pos, &mesh)], ChunkPos { x: 0, y: 0, z: 0 }).unwrap();
        let quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far test quads"),
            contents: bytemuck::cast_slice(&prepared.quads),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("far test color"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        let (_depth, depth_view) = create_depth(&device, 64, 64);
        let view_projection = camera_view_projection(64, 64, camera);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("far test pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pipelines::encode_far_layers(
                &mut pass,
                &far_pipeline,
                &camera_bind,
                &material_bind,
                &quads,
                &prepared.draws,
                view_projection,
                camera.eye,
                false,
            );
            pipelines::encode_far_layers(
                &mut pass,
                &far_pipeline,
                &camera_bind,
                &material_bind,
                &quads,
                &prepared.draws,
                view_projection,
                camera.eye,
                true,
            );
        }
        queue.submit([encoder.finish()]);
        let validation_error = pollster::block_on(error_scope.pop());
        assert!(validation_error.is_none(), "{validation_error:?}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "offscreen Metal primary far/near handoff at 64x64 and 1920x1080; keeps setup and assertions together"
    )]
    fn metal_offscreen_draws_far_and_near_to_far_handoff() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera_layout = create_camera_layout(&device);
        let material_layout = create_material_layout(&device);
        let far_pipeline = pipelines::create_far_pipelines(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &camera_layout,
            &material_layout,
        );
        let near_pipeline = create_pipeline(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &camera_layout,
            &material_layout,
        );
        let camera = CameraView {
            eye: Vec3::new(16.0, 70.0, 90.0),
            target: Vec3::new(16.0, 32.0, 16.0),
            ..CameraView::default()
        };
        let chunk_meta = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far metal metadata"),
            contents: bytemuck::bytes_of(&ChunkMeta::zeroed()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let light_words = vec![0_u32; voxy_core::CHUNK_VOLUME / 4];
        let light_data = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far metal light"),
            contents: bytemuck::cast_slice(&light_words),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let pack = MaterialPack::new(
            1,
            1,
            vec![
                MaterialLayer {
                    rgba8_srgb: Arc::from([255_u8, 255, 255, 255]),
                },
                MaterialLayer {
                    rgba8_srgb: Arc::from([80_u8, 80, 80, 255]),
                },
            ],
        )
        .unwrap();
        let materials = MaterialSet::upload(&device, &queue, &pack);
        let material_bind = create_material_bind_group(&device, &material_layout, &materials);

        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let far_mesh = far_mesh(0);
        let prepared =
            PreparedFarLod::try_pack(&[(pos, &far_mesh)], ChunkPos { x: 0, y: 0, z: 0 }).unwrap();
        assert_eq!(prepared.chunk_count(), 1);
        let far_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far metal quads"),
            contents: bytemuck::cast_slice(&prepared.quads),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let near_quad = GpuQuad {
            origin: [0, 32, 0, 0],
            extent_face: [32, 32, 3, 0],
            material_layer: [1, 0],
            ao_diagonal: [3; 4],
            chunk_slot: [0, 0],
        };
        let near_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("near metal quad"),
            contents: bytemuck::bytes_of(&near_quad),
            usage: wgpu::BufferUsages::VERTEX,
        });
        for (width, height) in [(64_u32, 64_u32), (1920, 1080)] {
            let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("far metal camera"),
                contents: bytemuck::bytes_of(&camera_uniform(width, height, camera)),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let camera_bind = create_camera_bind_group(
                &device,
                &camera_layout,
                &camera_buffer,
                &chunk_meta,
                &light_data,
            );
            let color = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("far metal color"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let color_view = color.create_view(&Default::default());
            let (_depth, depth_view) = create_depth(&device, width, height);
            let row_bytes = width * 4;
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("far metal readback"),
                size: u64::from(row_bytes) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let view_projection = camera_view_projection(width, height, camera);
            let render = |draw_far: bool, draw_near: bool| -> Vec<u8> {
                let mut encoder = device.create_command_encoder(&Default::default());
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("far metal pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    if draw_far {
                        pipelines::encode_far_layers(
                            &mut pass,
                            &far_pipeline,
                            &camera_bind,
                            &material_bind,
                            &far_quads,
                            &prepared.draws,
                            view_projection,
                            camera.eye,
                            false,
                        );
                    }
                    if draw_near {
                        pass.set_pipeline(&near_pipeline.opaque);
                        pass.set_bind_group(0, &camera_bind, &[]);
                        pass.set_bind_group(1, &material_bind, &[]);
                        pass.set_vertex_buffer(0, near_quads.slice(..));
                        pass.draw(0..6, 0..1);
                    }
                }
                encoder.copy_texture_to_buffer(
                    color.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &staging,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row_bytes),
                            rows_per_image: Some(height),
                        },
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                let submission = queue.submit([encoder.finish()]);
                let (tx, rx) = std::sync::mpsc::channel();
                staging
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: Some(submission),
                        timeout: None,
                    })
                    .unwrap();
                rx.recv().unwrap().unwrap();
                let mapped = staging.slice(..).get_mapped_range().unwrap();
                let pixels = mapped.to_vec();
                drop(mapped);
                staging.unmap();
                pixels
            };
            let count = |pixels: &[u8]| -> (usize, usize) {
                let mut bright = 0;
                let mut mid = 0;
                for pixel in pixels.chunks_exact(4) {
                    let red = pixel[0];
                    if red > 150 {
                        bright += 1;
                    } else if red > 25 {
                        mid += 1;
                    }
                }
                (bright, mid)
            };
            let far_only = render(true, false);
            let near_only = render(false, true);
            let both = render(true, true);
            let (far_bright, far_mid) = count(&far_only);
            let (near_bright, near_mid) = count(&near_only);
            let (both_bright, both_mid) = count(&both);
            let total = (width as usize) * (height as usize);
            println!(
                "far LCD handoff {width}x{height}: far_bright={far_bright} far_mid={far_mid} near_bright={near_bright} near_mid={near_mid} both_bright={both_bright} both_mid={both_mid}"
            );
            assert!(
                far_bright > total / 40,
                "far bright={far_bright} mid={far_mid}"
            );
            assert_eq!(far_mid, 0, "far-only renders no near-colored pixels");
            assert!(
                near_mid > total / 40,
                "near bright={near_bright} mid={near_mid}"
            );
            assert_eq!(near_bright, 0, "near-only renders no far-colored pixels");
            assert!(
                both_bright > total / 80 && both_mid > total / 80,
                "handoff bright={both_bright} mid={both_mid}"
            );
            let center = (height as usize / 2) * row_bytes as usize + (width as usize / 2) * 4;
            assert_eq!(
                both[center], near_only[center],
                "near overwrites far at the handoff centre"
            );
        }
        let validation_error = pollster::block_on(scope.pop());
        assert!(validation_error.is_none(), "{validation_error:?}");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "validates the far photoreal pipeline, HDR target and both encoded layers in one scenario"
    )]
    fn noop_backend_validates_far_photoreal_pipeline_in_bodycam_pass() {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor {
            label: Some("Voxy far photoreal validation device"),
            ..Default::default()
        });
        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let photoreal_camera_layout = create_photoreal_camera_layout(&device);
        let material_layout = create_material_layout(&device);
        let far_pipeline = pipelines::create_far_photoreal_pipelines(
            &device,
            wgpu::TextureFormat::Rgba16Float,
            &photoreal_camera_layout,
            &material_layout,
        );
        let camera = CameraView {
            eye: Vec3::new(16.0, 70.0, 90.0),
            target: Vec3::new(16.0, 10.0, 16.0),
            ..CameraView::default()
        };
        let rig = BodycamRig::default();
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal test camera"),
            contents: bytemuck::bytes_of(&photoreal_camera_uniform(
                64,
                64,
                camera,
                &rig,
                Vec3::new(16.0, 20.0, 30.0),
                Vec3::new(0.0, -20.0, -14.0).normalize(),
                0.65,
            )),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let chunk_meta = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal test metadata"),
            contents: bytemuck::bytes_of(&ChunkMeta::zeroed()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let light_words = vec![0_u32; voxy_core::CHUNK_VOLUME / 4];
        let light_data = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal test light"),
            contents: bytemuck::cast_slice(&light_words),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let camera_bind = create_camera_bind_group(
            &device,
            &photoreal_camera_layout,
            &camera_buffer,
            &chunk_meta,
            &light_data,
        );
        let materials = MaterialSet::upload(&device, &queue, &default_material_pack());
        let material_bind = create_material_bind_group(&device, &material_layout, &materials);
        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let mut mesh = far_mesh(0);
        mesh.cutout = vec![top_quad(1, 1)].into_boxed_slice();
        mesh.translucent = vec![top_quad(2, 2)].into_boxed_slice();
        let prepared =
            PreparedFarLod::try_pack(&[(pos, &mesh)], ChunkPos { x: 0, y: 0, z: 0 }).unwrap();
        let quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal test quads"),
            contents: bytemuck::cast_slice(&prepared.quads),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("far photoreal test color"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        let (_depth, depth_view) = create_depth(&device, 64, 64);
        let view_projection = perspective_camera_view_projection(64, 64, camera);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("far photoreal test pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pipelines::encode_far_layers(
                &mut pass,
                &far_pipeline,
                &camera_bind,
                &material_bind,
                &quads,
                &prepared.draws,
                view_projection,
                camera.eye,
                false,
            );
            pipelines::encode_far_layers(
                &mut pass,
                &far_pipeline,
                &camera_bind,
                &material_bind,
                &quads,
                &prepared.draws,
                view_projection,
                camera.eye,
                true,
            );
        }
        queue.submit([encoder.finish()]);
        let validation_error = pollster::block_on(error_scope.pop());
        assert!(validation_error.is_none(), "{validation_error:?}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "offscreen Metal photoreal bodycam scenario at 64x64 and 1920x1080; keeps HDR readback and handoff assertions together"
    )]
    fn metal_offscreen_bodycam_photoreal_pass_draws_far_and_near_occludes_handoff() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let photoreal_camera_layout = create_photoreal_camera_layout(&device);
        let material_layout = create_material_layout(&device);
        let skin_layout = create_skin_layout(&device);
        let (photoreal_pipeline, _, _, _) = create_photoreal_pipelines(
            &device,
            wgpu::TextureFormat::Rgba16Float,
            &photoreal_camera_layout,
            &material_layout,
            &skin_layout,
        );
        let far_pipeline = pipelines::create_far_photoreal_pipelines(
            &device,
            wgpu::TextureFormat::Rgba16Float,
            &photoreal_camera_layout,
            &material_layout,
        );
        let camera = CameraView {
            eye: Vec3::new(16.0, 70.0, 90.0),
            target: Vec3::new(16.0, 10.0, 16.0),
            ..CameraView::default()
        };
        let rig = BodycamRig::default();
        let chunk_meta = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal metadata"),
            contents: bytemuck::bytes_of(&ChunkMeta::zeroed()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let light_words = vec![0_u32; voxy_core::CHUNK_VOLUME / 4];
        let light_data = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal light"),
            contents: bytemuck::cast_slice(&light_words),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let pack = MaterialPack::new(
            1,
            1,
            vec![
                MaterialLayer {
                    rgba8_srgb: Arc::from([255_u8, 255, 255, 255]),
                },
                MaterialLayer {
                    rgba8_srgb: Arc::from([80_u8, 80, 80, 255]),
                },
            ],
        )
        .unwrap();
        let materials = MaterialSet::upload(&device, &queue, &pack);
        let material_bind = create_material_bind_group(&device, &material_layout, &materials);

        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let far_mesh = far_mesh(0);
        let prepared =
            PreparedFarLod::try_pack(&[(pos, &far_mesh)], ChunkPos { x: 0, y: 0, z: 0 }).unwrap();
        let far_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal quads"),
            contents: bytemuck::cast_slice(&prepared.quads),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let near_quad = GpuQuad {
            origin: [0, 8, 0, 0],
            extent_face: [32, 32, 3, 0],
            material_layer: [1, 0],
            ao_diagonal: [3; 4],
            chunk_slot: [0, 0],
        };
        let near_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal near quad"),
            contents: bytemuck::bytes_of(&near_quad),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let close = |a: (f32, f32, f32), b: (f32, f32, f32)| {
            (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4 && (a.2 - b.2).abs() < 1e-4
        };
        let luma = |p: (f32, f32, f32)| p.0 + p.1 + p.2;
        for (width, height) in [(64_u32, 64_u32), (1920, 1080)] {
            let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("far photoreal metal camera"),
                contents: bytemuck::bytes_of(&photoreal_camera_uniform(
                    width,
                    height,
                    camera,
                    &rig,
                    Vec3::new(16.0, 20.0, 30.0),
                    Vec3::new(0.0, -20.0, -14.0).normalize(),
                    0.65,
                )),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let camera_bind = create_camera_bind_group(
                &device,
                &photoreal_camera_layout,
                &camera_buffer,
                &chunk_meta,
                &light_data,
            );
            // Dry variant (wetness 0, same flashlight) exercises the wet-clearcoat /
            // puddle / porous-darkening path against the wet far render.
            let dry_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("far photoreal metal dry camera"),
                contents: bytemuck::bytes_of(&photoreal_camera_uniform(
                    width,
                    height,
                    camera,
                    &rig,
                    Vec3::new(16.0, 20.0, 30.0),
                    Vec3::new(0.0, -20.0, -14.0).normalize(),
                    0.0,
                )),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let dry_camera_bind = create_camera_bind_group(
                &device,
                &photoreal_camera_layout,
                &dry_camera_buffer,
                &chunk_meta,
                &light_data,
            );
            // Opt-in fast far-detail LOD (`--far-photoreal-fast`): viewport.z = 1.
            let mut fast_uniform = photoreal_camera_uniform(
                width,
                height,
                camera,
                &rig,
                Vec3::new(16.0, 20.0, 30.0),
                Vec3::new(0.0, -20.0, -14.0).normalize(),
                0.65,
            );
            fast_uniform.viewport[2] = 1.0;
            let fast_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("far photoreal metal fast camera"),
                contents: bytemuck::bytes_of(&fast_uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let fast_camera_bind = create_camera_bind_group(
                &device,
                &photoreal_camera_layout,
                &fast_camera_buffer,
                &chunk_meta,
                &light_data,
            );
            let color = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("far photoreal metal hdr color"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let color_view = color.create_view(&Default::default());
            let (_depth, depth_view) = create_depth(&device, width, height);
            let row_bytes: u32 = width * 8;
            let view_projection = perspective_camera_view_projection(width, height, camera);
            let render = |draw_far: bool,
                          draw_near: bool,
                          camera_bind: &wgpu::BindGroup|
             -> Vec<u8> {
                let staging = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("far photoreal metal readback"),
                    size: u64::from(row_bytes) * u64::from(height),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut encoder = device.create_command_encoder(&Default::default());
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("far photoreal metal pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    if draw_far {
                        pipelines::encode_far_layers(
                            &mut pass,
                            &far_pipeline,
                            camera_bind,
                            &material_bind,
                            &far_quads,
                            &prepared.draws,
                            view_projection,
                            camera.eye,
                            false,
                        );
                    }
                    if draw_near {
                        pass.set_pipeline(&photoreal_pipeline.opaque);
                        pass.set_bind_group(0, camera_bind, &[]);
                        pass.set_bind_group(1, &material_bind, &[]);
                        pass.set_vertex_buffer(0, near_quads.slice(..));
                        pass.draw(0..6, 0..1);
                    }
                }
                encoder.copy_texture_to_buffer(
                    color.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &staging,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row_bytes),
                            rows_per_image: Some(height),
                        },
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                let submission = queue.submit([encoder.finish()]);
                let (tx, rx) = std::sync::mpsc::channel();
                staging
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: Some(submission),
                        timeout: None,
                    })
                    .unwrap();
                rx.recv().unwrap().unwrap();
                let mapped = staging.slice(..).get_mapped_range().unwrap();
                let pixels = mapped.to_vec();
                drop(mapped);
                staging.unmap();
                pixels
            };
            let pixel = |pixels: &[u8], x: usize, y: usize| -> (f32, f32, f32) {
                let offset = y * row_bytes as usize + x * 8;
                let channel = |i: usize| {
                    f16_to_f32(u16::from_le_bytes([
                        pixels[offset + i * 2],
                        pixels[offset + i * 2 + 1],
                    ]))
                };
                (channel(0), channel(1), channel(2))
            };
            let far_only = render(true, false, &camera_bind);
            let near_only = render(false, true, &camera_bind);
            let both = render(true, true, &camera_bind);
            let mut far_lit = 0;
            let mut near_lit = 0;
            let mut both_far = 0;
            let mut both_near = 0;
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let far_pixel = pixel(&far_only, x, y);
                    let near_pixel = pixel(&near_only, x, y);
                    let both_pixel = pixel(&both, x, y);
                    if luma(far_pixel) > 0.01 {
                        far_lit += 1;
                    }
                    if luma(near_pixel) > 0.01 {
                        near_lit += 1;
                    }
                    if close(both_pixel, far_pixel) && luma(both_pixel) > 0.01 {
                        both_far += 1;
                    }
                    if close(both_pixel, near_pixel) && luma(both_pixel) > 0.01 {
                        both_near += 1;
                    }
                }
            }
            let total = (width as usize) * (height as usize);
            println!(
                "far photoreal bodycam {width}x{height}: far_lit={far_lit} near_lit={near_lit} both_far={both_far} both_near={both_near}"
            );
            assert!(far_lit > total / 20, "far photoreal pixels={far_lit}");
            assert!(near_lit > total / 40, "near photoreal pixels={near_lit}");
            assert!(
                both_far > total / 40 && both_near > total / 40,
                "handoff far={both_far} near={both_near}"
            );
            let far_center = pixel(&far_only, width as usize / 2, height as usize / 2);
            let near_center = pixel(&near_only, width as usize / 2, height as usize / 2);
            let both_center = pixel(&both, width as usize / 2, height as usize / 2);
            assert!(luma(far_center) > 0.01, "far center={far_center:?}");
            assert!(luma(near_center) > 0.01, "near center={near_center:?}");
            assert!(
                !close(far_center, near_center),
                "far and near photoreal shading differ: far={far_center:?} near={near_center:?}"
            );
            assert!(
                close(both_center, near_center),
                "near photoreal occludes far at handoff centre: both={both_center:?} near={near_center:?}"
            );
            // Wetness/clearcoat/puddle path: dry far differs from wet far on many pixels.
            let far_dry = render(true, false, &dry_camera_bind);
            let mut wet_diff_pixels = 0;
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let wet = pixel(&far_only, x, y);
                    let dry = pixel(&far_dry, x, y);
                    if (wet.0 - dry.0).abs() + (wet.1 - dry.1).abs() + (wet.2 - dry.2).abs() > 0.01
                    {
                        wet_diff_pixels += 1;
                    }
                }
            }
            println!("far photoreal wet/dry {width}x{height}: differing_pixels={wet_diff_pixels}");
            assert!(
                wet_diff_pixels > total / 100,
                "wetness/clearcoat/puddle shading should differ from dry: {wet_diff_pixels} pixels"
            );
            // Fast far-detail LOD must stay lit and close to the full-detail render (same
            // palette/wet/clearcoat/reflection/flashlight model, cheaper FBM/normal/dust).
            let far_fast = render(true, false, &fast_camera_bind);
            let mut fast_diff_pixels = 0;
            let mut fast_lit = 0usize;
            let mut fast_abs_diff = 0.0_f64;
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let full = pixel(&far_only, x, y);
                    let fast = pixel(&far_fast, x, y);
                    if luma(fast) > 0.01 {
                        fast_lit += 1;
                    }
                    let delta =
                        (full.0 - fast.0).abs() + (full.1 - fast.1).abs() + (full.2 - fast.2).abs();
                    if delta > 0.01 {
                        fast_diff_pixels += 1;
                    }
                    fast_abs_diff += f64::from(delta);
                }
            }
            let fast_center = pixel(&far_fast, width as usize / 2, height as usize / 2);
            println!(
                "far photoreal fast/full {width}x{height}: fast_lit={fast_lit} diff_pixels={fast_diff_pixels} mean_abs_delta={:.5} full_center={far_center:?} fast_center={fast_center:?}",
                fast_abs_diff / f64::from(total as u32)
            );
            assert!(luma(fast_center) > 0.01, "fast far center={fast_center:?}");
            assert!(
                fast_diff_pixels > total / 100,
                "fast LOD should visibly differ from full detail: {fast_diff_pixels} pixels"
            );
            // Scaled HDR scene target + bodycam post upscale: full vs 0.5 render scale.
            let full_post = crate::BodycamPostProcess::new(
                &device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                width,
                height,
            );
            let half_post = crate::BodycamPostProcess::new_with_scale(
                &device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                width,
                height,
                0.5,
            );
            let three_quarter_post = crate::BodycamPostProcess::new_with_scale(
                &device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                width,
                height,
                0.75,
            );
            let render_with_post = |post: &crate::BodycamPostProcess| -> Vec<u8> {
                let (render_w, render_h) = post.render_size();
                // Production parity: bodycam builds the camera uniform at the scaled render
                // size (viewport + view-proj), not the full-res uniform; assert and bind it.
                let scaled_uniform = photoreal_camera_uniform(
                    render_w,
                    render_h,
                    camera,
                    &rig,
                    Vec3::new(16.0, 20.0, 30.0),
                    Vec3::new(0.0, -20.0, -14.0).normalize(),
                    0.65,
                );
                assert!(
                    scaled_uniform.viewport[..2] == [render_w as f32, render_h as f32]
                        && scaled_uniform.view_proj
                            == perspective_camera_view_projection(render_w, render_h, camera)
                                .to_cols_array_2d(),
                    "scaled camera uniform must match the scaled HDR target"
                );
                let scaled_camera_buffer =
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("bodycam scale camera"),
                        contents: bytemuck::bytes_of(&scaled_uniform),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });
                let camera_bind = create_camera_bind_group(
                    &device,
                    &photoreal_camera_layout,
                    &scaled_camera_buffer,
                    &chunk_meta,
                    &light_data,
                );
                let vp = perspective_camera_view_projection(render_w, render_h, camera);
                let out = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("bodycam scale post output"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let out_view = out.create_view(&Default::default());
                let out_row = width * 4;
                let staging = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("bodycam scale readback"),
                    size: u64::from(out_row) * u64::from(height),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut encoder = device.create_command_encoder(&Default::default());
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("bodycam scale HDR pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: post.hdr_view(),
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: post.depth_view(),
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pipelines::encode_far_layers(
                        &mut pass,
                        &far_pipeline,
                        &camera_bind,
                        &material_bind,
                        &far_quads,
                        &prepared.draws,
                        vp,
                        camera.eye,
                        false,
                    );
                    pass.set_pipeline(&photoreal_pipeline.opaque);
                    pass.set_bind_group(0, &camera_bind, &[]);
                    pass.set_bind_group(1, &material_bind, &[]);
                    pass.set_vertex_buffer(0, near_quads.slice(..));
                    pass.draw(0..6, 0..1);
                }
                post.encode(&mut encoder, &out_view);
                encoder.copy_texture_to_buffer(
                    out.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &staging,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(out_row),
                            rows_per_image: Some(height),
                        },
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                let submission = queue.submit([encoder.finish()]);
                let (tx, rx) = std::sync::mpsc::channel();
                staging
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: Some(submission),
                        timeout: None,
                    })
                    .unwrap();
                rx.recv().unwrap().unwrap();
                let mapped = staging.slice(..).get_mapped_range().unwrap();
                let pixels = mapped.to_vec();
                drop(mapped);
                staging.unmap();
                pixels
            };
            let full_img = render_with_post(&full_post);
            let compare_scale = |post: &crate::BodycamPostProcess| -> (usize, usize, f64, f64) {
                let img = render_with_post(post);
                let mut scale_diff = 0usize;
                let mut lit = 0usize;
                let mut abs_sum = 0.0_f64;
                let mut sq_sum = 0.0_f64;
                for y in 0..height as usize {
                    for x in 0..width as usize {
                        let offset = (y * width as usize + x) * 4;
                        let full_p = &full_img[offset..offset + 3];
                        let scaled_p = &img[offset..offset + 3];
                        let scaled_luma = (f64::from(scaled_p[0])
                            + f64::from(scaled_p[1])
                            + f64::from(scaled_p[2]))
                            / 3.0;
                        if scaled_luma > 4.0 {
                            lit += 1;
                        }
                        let mut pixel_delta = 0.0_f64;
                        for channel in 0..3 {
                            let delta =
                                (f64::from(full_p[channel]) - f64::from(scaled_p[channel])).abs();
                            pixel_delta += delta;
                            abs_sum += delta;
                            sq_sum += delta * delta;
                        }
                        if pixel_delta > 9.0 {
                            scale_diff += 1;
                        }
                    }
                }
                let channels = (width as usize * height as usize * 3) as f64;
                let mean_abs = abs_sum / channels;
                let mse = sq_sum / channels;
                let psnr = if mse > 0.0 {
                    10.0 * (255.0_f64 * 255.0_f64 / mse).log10()
                } else {
                    99.0
                };
                (scale_diff, lit, mean_abs, psnr)
            };
            for (label, post, scale) in [
                ("0.5", &half_post, 0.5_f32),
                ("0.75", &three_quarter_post, 0.75_f32),
            ] {
                let (scale_diff, lit, mean_abs, psnr) = compare_scale(post);
                println!(
                    "bodycam render scale 1.0 vs {label} {width}x{height}: lit={lit} diff_pixels={scale_diff} mean_abs_delta={mean_abs:.3} psnr_db={psnr:.2}"
                );
                assert!(lit > total / 20, "scaled bodycam output lit={lit}");
                assert!(
                    scale_diff > total / 200,
                    "scaled output must differ from full ({scale}): {scale_diff} pixels"
                );
                assert!(
                    mean_abs > 0.02 && mean_abs < 40.0 && psnr > 18.0,
                    "scaled bodycam upscale ({scale}) should stay close: mean_abs={mean_abs:.3} psnr={psnr:.2}"
                );
            }
        }
        let validation_error = pollster::block_on(scope.pop());
        assert!(validation_error.is_none(), "{validation_error:?}");
    }
}
