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
        // Budget the actual payload plus its power-of-two GPU allocation. Edit reserve
        // padding is optional (pack() skips it when it would not fit the allocation), so a
        // window whose reserve exceeds the next power of two still prepacks on the worker
        // instead of falling back to a main-loop raw upload.
        let payload_bytes = count
            .max(1)
            .next_power_of_two()
            .saturating_mul(size_of::<GpuQuad>())
            .saturating_add(
                chunks.len().max(1) * (voxy_core::CHUNK_VOLUME + size_of::<ChunkMeta>()),
            );
        if payload_bytes > Self::MAX_BYTES {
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

    /// Camera chunk anchor this staging was packed relative to.
    #[must_use]
    pub const fn camera_anchor(&self) -> ChunkPos {
        self.camera_anchor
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
                domain: super::voxel_visibility::Domain::new(mesh),
                cell_size: 1,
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
        self.chunk_layout_epoch = self.chunk_layout_epoch.wrapping_add(1);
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

/// Snapshot of the resident near-chunk slot layout, taken on the main loop and moved to a
/// worker so quad/light packing can run off-main. Carries no GPU handles.
#[derive(Clone, Debug)]
pub struct ChunkUpdateLayout {
    anchor: ChunkPos,
    epoch: u64,
    slots: BTreeMap<ChunkPos, pipelines::ResidentChunkSlot>,
    origins: Vec<[i32; 4]>,
}

impl ChunkUpdateLayout {
    /// Camera anchor the layout was captured at.
    #[must_use]
    pub const fn anchor(&self) -> ChunkPos {
        self.anchor
    }

    /// Resident layout epoch; must match at apply time.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }
}

/// CPU-packed near-chunk update (quads + light words + draw ranges) prepared on a worker.
#[derive(Debug)]
pub struct PreparedChunkUpdate {
    pos: ChunkPos,
    slot: pipelines::ResidentChunkSlot,
    quads: Vec<GpuQuad>,
    light_words: Vec<u32>,
    draw: pipelines::ChunkLayerDraws,
    bytes: usize,
}

impl PreparedChunkUpdate {
    /// Packs one rebuilt chunk against a resident layout snapshot; `None` when the chunk
    /// is not resident or no longer fits its slot (caller falls back to a full upload).
    ///
    /// # Errors
    /// Returns a device/light packing error.
    pub fn prepare(
        layout: &ChunkUpdateLayout,
        pos: ChunkPos,
        mesh: &ChunkMesh,
        light: &[u8],
    ) -> Result<Option<Self>, RendererError> {
        let Some(&slot) = layout.slots.get(&pos) else {
            return Ok(None);
        };
        let Some(&origin) = layout.origins.get(slot.index) else {
            return Ok(None);
        };
        let Some(draw) = slot.draw_ranges(mesh, origin) else {
            return Ok(None);
        };
        let mut light_words = Vec::new();
        pack_light_words(Some(light), &mut light_words)?;
        let gpu_slot = u16::try_from(slot.index)
            .map_err(|_| RendererError::TooManyChunks(layout.origins.len()))?;
        let quads: Vec<_> = mesh
            .opaque
            .iter()
            .chain(&mesh.cutout)
            .chain(&mesh.translucent)
            .map(|&quad| GpuQuad::from(quad).with_chunk_slot(gpu_slot))
            .collect();
        let bytes = size_of_val(quads.as_slice()) + size_of_val(light_words.as_slice());
        Ok(Some(Self {
            pos,
            slot,
            quads,
            light_words,
            draw,
            bytes,
        }))
    }

    /// Chunk position this update was packed for.
    #[must_use]
    pub const fn pos(&self) -> ChunkPos {
        self.pos
    }

    /// Packed upload bytes (quads + light words).
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.bytes
    }
}

impl Renderer {
    /// Captures the resident near-chunk layout for worker-side update packing.
    #[must_use]
    pub fn chunk_update_layout(&self) -> ChunkUpdateLayout {
        ChunkUpdateLayout {
            anchor: self.resident_camera_anchor,
            epoch: self.chunk_layout_epoch,
            slots: self.resident_chunk_slots.clone(),
            origins: self.chunk_draws.iter().map(|draw| draw.origin).collect(),
        }
    }

    /// Applies worker-prepared near-chunk updates if the resident layout is unchanged.
    ///
    /// Validation is all-or-nothing before any GPU write: a stale anchor/epoch, a changed
    /// slot or a missing resident chunk returns `Ok(false)` and publishes nothing. The
    /// caller then falls back to a full window upload (existing atomic path). Exact same
    /// per-slot writes as [`Self::try_update_lit_chunks`].
    ///
    /// # Errors
    /// Returns a device-loss/queue error.
    pub fn apply_prepared_chunk_updates(
        &mut self,
        anchor: ChunkPos,
        epoch: u64,
        updates: &[PreparedChunkUpdate],
    ) -> Result<bool, RendererError> {
        self.check_device()?;
        if anchor != self.resident_camera_anchor
            || epoch != self.chunk_layout_epoch
            || self.resident_chunk_slots.len() != self.chunk_draws.len()
        {
            return Ok(false);
        }
        for update in updates {
            let Some(&slot) = self.resident_chunk_slots.get(&update.pos) else {
                return Ok(false);
            };
            if slot.index != update.slot.index
                || slot.start != update.slot.start
                || slot.end != update.slot.end
                || slot.light_word_offset != update.slot.light_word_offset
                || update.slot.index >= self.chunk_draws.len()
            {
                return Ok(false);
            }
        }
        self.chunk_upload_bytes = 0;
        for update in updates {
            self.chunk_upload_bytes += update.bytes;
            update.slot.write_update(
                &self.queue,
                &self.quad_buffer,
                &self.light_buffer,
                &update.quads,
                &update.light_words,
            );
            self.quad_count = self.quad_count
                - (self.chunk_draws[update.slot.index].translucent.end - update.slot.start)
                + (update.draw.translucent.end - update.slot.start);
            self.chunk_draws[update.slot.index] = update.draw.clone();
        }
        Ok(true)
    }
}

#[test]
fn prepared_chunk_update_packs_against_layout_and_rejects_stale_or_overflow() {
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
    let pos = ChunkPos { x: 4, y: 0, z: -3 };
    let layout = ChunkUpdateLayout {
        anchor: ChunkPos { x: 1, y: 0, z: 1 },
        epoch: 7,
        slots: BTreeMap::from([(
            pos,
            pipelines::ResidentChunkSlot {
                index: 0,
                start: 10,
                end: 13,
                light_word_offset: 2,
            },
        )]),
        origins: vec![[96, 0, -64, 0]],
    };
    assert_eq!(layout.anchor(), ChunkPos { x: 1, y: 0, z: 1 });
    assert_eq!(layout.epoch(), 7);
    let mesh = ChunkMesh {
        opaque: vec![quad; 2].into_boxed_slice(),
        cutout: vec![quad; 1].into_boxed_slice(),
        translucent: Box::new([]),
        bounds: voxy_mesher::LocalAabb::EMPTY,
    };
    let light = vec![0_u8; voxy_core::CHUNK_VOLUME];
    let update = PreparedChunkUpdate::prepare(&layout, pos, &mesh, &light)
        .unwrap()
        .expect("resident chunk fits its slot");
    assert_eq!(update.pos(), pos);
    assert_eq!(update.draw.origin, [96, 0, -64, 0]);
    assert_eq!(update.draw.opaque, 10..12);
    assert_eq!(update.draw.cutout, 12..13);
    assert_eq!(update.draw.translucent, 13..13);
    assert_eq!(update.quads.len(), 3);
    assert_eq!(
        update.bytes(),
        size_of_val(update.quads.as_slice()) + size_of_val(update.light_words.as_slice())
    );
    assert!(update.bytes() > 0);
    // Unknown position -> None (caller falls back to a full upload).
    assert!(
        PreparedChunkUpdate::prepare(&layout, ChunkPos::default(), &mesh, &light)
            .unwrap()
            .is_none()
    );
    // Mesh no longer fits the resident slot -> None.
    let oversized = ChunkMesh {
        opaque: vec![quad; 4].into_boxed_slice(),
        cutout: Box::new([]),
        translucent: Box::new([]),
        bounds: voxy_mesher::LocalAabb::EMPTY,
    };
    assert!(
        PreparedChunkUpdate::prepare(&layout, pos, &oversized, &light)
            .unwrap()
            .is_none()
    );
}
