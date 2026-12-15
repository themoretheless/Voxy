use super::*;

/// CPU staging for one immutable terrain snapshot. No device resources are held.
#[derive(Debug)]
pub struct PreparedLitWindow {
    quads: Vec<GpuQuad>,
    metadata: Vec<ChunkMeta>,
    light_words: Vec<u32>,
    chunk_draws: Vec<pipelines::ChunkLayerDraws>,
    slots: BTreeMap<ChunkPos, ResidentChunkSlot>,
    quad_count: u32,
    camera_anchor: ChunkPos,
}

impl PreparedLitWindow {
    /// Limit for the three staged GPU payloads. Layout bookkeeping is bounded by 1024 chunks.
    pub const MAX_BYTES: usize = 32 * 1024 * 1024;
    /// Returns None before allocating large buffers if the layout needs the renderer's
    /// previous capacity, exceeds the staging budget or has duplicate positions.
    pub fn try_pack(
        chunks: &[(ChunkPos, &ChunkMesh, &LightVolume)],
        camera_anchor: ChunkPos,
    ) -> Result<Option<Self>, RendererError> {
        if chunks.len() > 1024 {
            return Err(RendererError::TooManyChunks(chunks.len()));
        }
        let count = chunks.iter().map(|(_, m, _)| m.quad_count()).sum::<usize>();
        let padded = count
            + chunks
                .iter()
                .map(|(_, m, _)| reserve(m, true))
                .sum::<usize>();
        if padded > count.max(1).next_power_of_two()
            || padded.saturating_mul(size_of::<GpuQuad>()).saturating_add(
                chunks.len().max(1) * (voxy_core::CHUNK_VOLUME + size_of::<ChunkMeta>()),
            ) > Self::MAX_BYTES
        {
            return Ok(None);
        }
        let input = chunks
            .iter()
            .map(|&(pos, m, l)| (pos, m, Some(l.bytes())))
            .collect::<Vec<_>>();
        let packed = Self::pack(&input, camera_anchor, 0)?;
        Ok((packed.slots.len() == chunks.len()).then_some(packed))
    }
    pub fn bytes(&self) -> usize {
        size_of_val(self.quads.as_slice())
            + size_of_val(self.light_words.as_slice())
            + size_of_val(self.metadata.as_slice())
    }
    pub(super) fn reanchor(&mut self, anchor: ChunkPos) -> Result<(), RendererError> {
        if anchor != self.camera_anchor {
            for (&pos, slot) in &self.slots {
                let origin = relative_chunk_origin(pos, anchor)?;
                self.metadata[slot.index].relative_origin = origin;
                self.chunk_draws[slot.index].origin = origin;
            }
            self.camera_anchor = anchor;
        }
        Ok(())
    }
    pub(super) fn pack(
        chunks: &[(ChunkPos, &ChunkMesh, Option<&[u8]>)],
        camera_anchor: ChunkPos,
        previous_capacity: usize,
    ) -> Result<Self, RendererError> {
        if chunks.len() > 1024 {
            return Err(RendererError::TooManyChunks(chunks.len()));
        }
        let quad_count: usize = chunks.iter().map(|(_, mesh, _)| mesh.quad_count()).sum();
        let quad_count = u32::try_from(quad_count).map_err(|_| RendererError::MeshTooLarge)?;
        let extra: usize = chunks
            .iter()
            .map(|(_, mesh, light)| reserve(mesh, light.is_some()))
            .sum();
        let packed_count = quad_count as usize;
        // Give editable chunks room to grow only within an allocation size
        // that the packed mesh already requires (or has already allocated).
        let allocation = previous_capacity.max(packed_count.max(1).next_power_of_two());
        let padded =
            packed_count + extra <= allocation && u32::try_from(packed_count + extra).is_ok();
        let mut quads = Vec::with_capacity(if padded {
            packed_count + extra
        } else {
            packed_count
        });
        let mut metadata = Vec::with_capacity(chunks.len().max(1));
        let mut light_words =
            Vec::with_capacity((chunks.len() * voxy_core::CHUNK_VOLUME / 4).max(1));
        let mut chunk_draws = Vec::with_capacity(chunks.len());
        let mut slots = BTreeMap::new();
        for &(pos, mesh, light) in chunks {
            let relative_origin = relative_chunk_origin(pos, camera_anchor)?;
            let slot = u16::try_from(metadata.len())
                .map_err(|_| RendererError::TooManyChunks(chunks.len()))?;
            let light_word_offset =
                u32::try_from(light_words.len()).map_err(|_| RendererError::LightDataTooLarge)?;
            pack_light_words(light, &mut light_words)?;
            metadata.push(ChunkMeta {
                relative_origin,
                light_info: [light_word_offset, 0, 0, 0],
            });
            let opaque_start =
                u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            let mut append = |source: &[voxy_mesher::Quad]| {
                quads.extend(
                    source
                        .iter()
                        .copied()
                        .map(|q| GpuQuad::from(q).with_chunk_slot(slot)),
                );
                u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)
            };
            let cutout_start = append(&mesh.opaque)?;
            let translucent_start = append(&mesh.cutout)?;
            append(&mesh.translucent)?;
            let end = u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            if padded {
                quads.resize(
                    quads.len() + reserve(mesh, light.is_some()),
                    GpuQuad::zeroed(),
                );
            }
            let slot_end = u32::try_from(quads.len()).map_err(|_| RendererError::MeshTooLarge)?;
            slots.insert(
                pos,
                ResidentChunkSlot {
                    index: chunk_draws.len(),
                    start: opaque_start,
                    end: slot_end,
                    light_word_offset,
                },
            );
            chunk_draws.push(pipelines::ChunkLayerDraws {
                origin: relative_origin,
                opaque: opaque_start..cutout_start,
                cutout: cutout_start..translucent_start,
                translucent: translucent_start..end,
            });
        }
        if metadata.is_empty() {
            metadata.push(ChunkMeta::zeroed());
        }
        if light_words.is_empty() {
            light_words.push(u32::from_le_bytes([0xf0; 4]));
        }

        Ok(Self {
            quads,
            metadata,
            light_words,
            chunk_draws,
            slots,
            quad_count,
            camera_anchor,
        })
    }
}
fn reserve(mesh: &ChunkMesh, lit: bool) -> usize {
    if lit {
        (mesh.quad_count() / 4).clamp(16, 64)
    } else {
        0
    }
}

impl Renderer {
    pub(super) fn publish_packed(&mut self, packed: PreparedLitWindow) {
        let PreparedLitWindow {
            quads,
            metadata,
            light_words,
            chunk_draws,
            slots,
            quad_count,
            camera_anchor,
        } = packed;
        let mut camera_bindings_changed = pipelines::write_or_grow_buffer(
            &self.device,
            &self.queue,
            &mut self.chunk_meta_buffer,
            &mut self.chunk_meta_capacity,
            &metadata,
            wgpu::BufferUsages::STORAGE,
            "Voxy chunk metadata",
        );
        camera_bindings_changed |= pipelines::write_or_grow_buffer(
            &self.device,
            &self.queue,
            &mut self.light_buffer,
            &mut self.light_words_capacity,
            &light_words,
            wgpu::BufferUsages::STORAGE,
            "Voxy resident packed light",
        );
        pipelines::write_or_grow_buffer(
            &self.device,
            &self.queue,
            &mut self.quad_buffer,
            &mut self.quad_capacity,
            &quads,
            wgpu::BufferUsages::VERTEX,
            "Voxy resident chunk quads",
        );
        if camera_bindings_changed {
            self.camera_bind_group = create_camera_bind_group(
                &self.device,
                &self.camera_layout,
                &self.camera_buffer,
                &self.chunk_meta_buffer,
                &self.light_buffer,
            );
            self.photoreal_camera_bind_group = create_camera_bind_group(
                &self.device,
                &self.photoreal_camera_layout,
                &self.photoreal_camera_buffer,
                &self.chunk_meta_buffer,
                &self.light_buffer,
            );
            if let Some(shared) = &mut self.shared_camera {
                shared.refresh(
                    &self.device,
                    &self.camera_layout,
                    &self.chunk_meta_buffer,
                    &self.light_buffer,
                );
            }
            if let Some(shared) = &mut self.shared_photoreal_camera {
                shared.refresh(
                    &self.device,
                    &self.photoreal_camera_layout,
                    &self.chunk_meta_buffer,
                    &self.light_buffer,
                );
            }
        }
        self.chunk_upload_bytes = size_of_val(quads.as_slice())
            + size_of_val(light_words.as_slice())
            + size_of_val(metadata.as_slice());
        self.quad_count = quad_count;
        self.chunk_draws = chunk_draws;
        self.resident_chunk_slots = slots;
        if self.resident_camera_anchor != camera_anchor {
            self.reset_skinned_motion();
            self.resident_camera_anchor = camera_anchor;
        }
    }
}

#[test]
fn staged_window_reanchors_all_layers_without_reordering_or_repacking_light() {
    use std::num::NonZeroU8;
    let quad = Quad {
        origin: [1, 2, 3],
        extent_u: NonZeroU8::MIN,
        extent_v: NonZeroU8::MIN,
        face: FaceDir::PosZ,
        material: voxy_mesher::MaterialId(1),
        layer: RenderLayer::Opaque,
        ao: [0; 4],
        diagonal: QuadDiagonal::Uv,
    };
    let mesh = ChunkMesh {
        opaque: vec![quad; 150].into_boxed_slice(),
        cutout: vec![quad; 7].into_boxed_slice(),
        translucent: vec![quad; 2].into_boxed_slice(),
        bounds: voxy_mesher::LocalAabb::EMPTY,
    };
    let first = ChunkPos { x: 1, y: 1, z: -2 };
    let second = ChunkPos { x: -2, y: 0, z: 1 };
    let a = vec![3; voxy_core::CHUNK_VOLUME];
    let b = vec![7; voxy_core::CHUNK_VOLUME];
    let input = [
        (first, &mesh, Some(a.as_slice())),
        (second, &mesh, Some(b.as_slice())),
    ];
    let mut stage = PreparedLitWindow::pack(&input, first, 0).unwrap();
    let baseline = PreparedLitWindow::pack(&input, second, 2048).unwrap();
    stage.reanchor(second).unwrap();
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&stage.metadata),
        bytemuck::cast_slice::<_, u8>(&baseline.metadata)
    );
    assert_eq!(stage.quads, baseline.quads);
    assert_eq!(stage.light_words, baseline.light_words);
    assert_eq!(stage.chunk_draws[0].origin, [96, 32, -96, 0]);
    assert_eq!(stage.chunk_draws[1].origin, [0; 4]);
    assert_eq!(stage.chunk_draws[1].opaque, 198..348);
    assert_eq!(stage.chunk_draws[1].cutout, 348..355);
    assert_eq!(stage.chunk_draws[1].translucent, 355..357);
    assert_eq!(stage.quads[198], GpuQuad::from(quad).with_chunk_slot(1));
    assert!(
        stage
            .reanchor(ChunkPos {
                x: i64::MIN,
                ..second
            })
            .is_err()
    );
}
