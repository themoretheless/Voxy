//! Keep only the last successful HUD submission. A full comparison also covers
//! font choice, live edits, clipping, alignment, colors, focus and tooltip state.
//! Scene changes discard both entries before any new fonts or owners are used.
use super::*;

use voxy_gameplay::{SceneUiSnapshot, UiTooltipView};
use voxy_render::{Sprite, SpriteBatch, UiQuad, upload_ui_quads, upload_ui_rects};

type UiRect = ([f32; 4], [f32; 4]);

fn flat_quad(rect: UiRect) -> UiQuad {
    UiQuad {
        rect: rect.0,
        color: rect.1,
        rotation: 0.0,
    }
}

#[derive(PartialEq)]
struct Labels {
    viewport: Vec2,
    snapshot: SceneUiSnapshot,
    controls: bool,
    cursor: Option<(voxy_scene::NodeId, usize)>,
    tooltip: Option<UiTooltipView>,
}

impl Labels {
    fn current(runtime: &StandaloneRuntime, viewport: Vec2) -> Option<Self> {
        let controls = runtime.rebind_overlay.is_some();
        let snapshot = runtime
            .rebind_overlay
            .clone()
            .or_else(|| runtime.ui.snapshot_with_text())?;
        let tooltip = if controls {
            None
        } else {
            runtime.ui.tooltip().cloned()
        };
        Some(Self {
            viewport,
            snapshot,
            controls,
            cursor: runtime.ui.focused_text_display_cursor(),
            tooltip,
        })
    }
}

#[derive(Default)]
pub(super) struct UiCache {
    labels: Option<Labels>,
    caret: Option<text_overlay::CaretLayout>,
    geometry: Option<(Vec2, Vec<UiQuad>)>,
    /// Cached textured 9-slice UI image draws keyed by viewport and snapshot.
    pub(super) images: Option<(Vec2, SceneUiSnapshot, Vec<ui_images::UploadedUiImage>)>,
    /// Depth-sorted particle batches for the current frame: trail and billboard
    /// quads plus, last, the mesh-renderer triangle batch.
    pub(super) particle_images: Option<Vec<ui_images::UploadedUiImage>>,
    // Draw above all game labels and below player notices.
    pub(super) tooltip: Option<(SceneGeometry, UiTextDraw)>,
}

impl UiCache {
    pub(super) fn clear_text(&mut self) {
        self.labels = None;
        self.caret = None;
        self.images = None;
        self.tooltip = None;
    }
}

/// Kept separate from the game HUD so notices can cover text, survive HUD
/// changes and disappear without invalidating the game's text atlas.
pub(super) struct NoticeDraw {
    notice: Notice,
    size: [u32; 2],
    pub(super) background: Option<SceneGeometry>,
    pub(super) label: UiTextDraw,
}

impl StandaloneGraphics {
    pub fn set_notice(
        &mut self,
        notice: Option<Notice>,
        surface: &voxy_render::SceneSurface,
        runtime: &StandaloneRuntime,
        size: [u32; 2],
    ) {
        let Some(notice) = notice else {
            self.notice = None;
            return;
        };
        if self
            .notice
            .as_ref()
            .is_some_and(|cached| cached.notice == notice && cached.size == size)
        {
            return;
        }
        self.notice = match self.notice_draw(notice, surface, runtime, size) {
            Ok(draw) => Some(draw),
            Err(error) => {
                eprintln!("voxy_player: could not display notice: {error}");
                None
            }
        };
    }

    fn notice_draw(
        &self,
        notice: Notice,
        surface: &voxy_render::SceneSurface,
        runtime: &StandaloneRuntime,
        size: [u32; 2],
    ) -> Result<NoticeDraw, String> {
        let viewport = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32);
        let snapshot = notice_snapshot(notice, viewport)?;
        let element = &snapshot.elements[0];
        let runs = prepare_ui_text(&snapshot, |_| Some(&runtime.controls_font))
            .map_err(|error| error.to_string())?;
        let run = runs.first().ok_or("empty player notice")?;
        let label = build_ui_text_draw(
            &self.renderer,
            surface.device(),
            surface.queue(),
            run,
            element,
            viewport,
        )?
        .ok_or("empty player notice draw")?;
        let background = upload_ui_rects(
            &self.renderer,
            surface.device(),
            viewport,
            &[(element.rect, element.descriptor.color)],
        )?;
        Ok(NoticeDraw {
            notice,
            size,
            background,
            label,
        })
    }

    fn tooltip_draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        viewport: Vec2,
        runtime: &StandaloneRuntime,
        tip: &UiTooltipView,
    ) -> Result<Option<(SceneGeometry, UiTextDraw)>, String> {
        let font = runtime
            .display_font(&tip.font)
            .ok_or("missing tooltip font")?;
        let Some((snapshot, run)) = tip
            .prepare(viewport.to_array(), font)
            .map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        let element = &snapshot.elements[0];
        let label = build_ui_text_draw(&self.renderer, device, queue, &run, element, viewport)?;
        let background = upload_ui_rects(
            &self.renderer,
            device,
            viewport,
            &[(element.rect, element.descriptor.color)],
        )?;
        Ok(background.zip(label))
    }

    pub(super) fn update_ui_geometry(
        &mut self,
        device: &wgpu::Device,
        runtime: &StandaloneRuntime,
        viewport: Vec2,
    ) -> Result<(), String> {
        // Include scroll bars, carets and moving particles in painter order.
        // While textured particle batches are present their sprites are drawn
        // from the textured overlay list instead of the untextured batch.
        let skip_particle_sprites = self.ui_cache.particle_images.is_some();
        let batch = (
            viewport,
            overlay_rects(
                runtime,
                viewport,
                self.ui_cache.caret.as_ref(),
                skip_particle_sprites,
            )?,
        );
        if self.ui_cache.geometry.as_ref() != Some(&batch) {
            self.ui_geometry = upload_ui_quads(&self.renderer, device, viewport, &batch.1)?;
            self.ui_cache.geometry = Some(batch);
        }
        Ok(())
    }

    pub(super) fn update_ui_images(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        runtime: &StandaloneRuntime,
        viewport: Vec2,
    ) -> Result<(), String> {
        let snapshot = runtime
            .rebind_overlay
            .as_ref()
            .or_else(|| runtime.ui.snapshot());
        let particle_keys = ui_images::particle_texture_keys(&runtime.particles);
        if snapshot.is_none() && particle_keys.is_empty() {
            self.ui_image_textures = ui_images::UiImageTextures::default();
            self.ui_cache.images = None;
            self.ui_cache.particle_images = None;
            return Ok(());
        }
        // UI images and particle billboards share the same decoded texture
        // cache, source-stamp reloading, count/byte budgets and white fallback.
        let mut keys = snapshot
            .map(ui_images::ui_image_texture_keys)
            .unwrap_or_default();
        keys.extend(particle_keys);
        self.ui_image_textures.refresh_keys(
            &self.renderer,
            device,
            queue,
            &runtime.project,
            &keys,
        )?;
        match snapshot {
            Some(snapshot) => {
                let cached =
                    self.ui_cache
                        .images
                        .as_ref()
                        .is_some_and(|(cached_viewport, cached, _)| {
                            *cached_viewport == viewport && cached == snapshot
                        });
                if !cached {
                    let images =
                        ui_images::upload_ui_images(&self.renderer, device, snapshot, viewport)?;
                    self.ui_cache.images = Some((viewport, snapshot.clone(), images));
                }
            }
            None => self.ui_cache.images = None,
        }
        // Mirror `overlay_rects`: particle billboards and trails are only part
        // of the regular HUD overlay when no rebind overlay is active and a UI
        // snapshot exists. Keeping the same gate leaves the legacy untextured
        // path's visibility unchanged in those modes. A trail texture or a
        // mesh-renderer particle also switches to this path (trail batches
        // first, then billboards, then the mesh triangle batch last).
        let particle_batches = if runtime.rebind_overlay.is_none()
            && runtime.ui.snapshot().is_some()
            && (runtime.particles.has_textured_particles()
                || runtime.particles.has_textured_trails()
                || runtime.particles.has_mesh_particles())
        {
            let vp = compute_view_projection_for(runtime.shaken_view().as_ref(), viewport)?;
            particle_quad_batches(&runtime.particles, vp, viewport)?
        } else {
            None
        };
        match particle_batches {
            Some(batches) => {
                let mut uploaded = Vec::with_capacity(batches.len());
                for batch in batches {
                    let geometry = self
                        .renderer
                        .upload_mesh(device, &batch.mesh)
                        .map_err(|error| error.to_string())?;
                    uploaded.push(ui_images::UploadedUiImage {
                        texture: batch.texture,
                        geometry,
                    });
                }
                self.ui_cache.particle_images = Some(uploaded);
            }
            None => self.ui_cache.particle_images = None,
        }
        Ok(())
    }

    pub(super) fn update_ui_text_draws(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        runtime: &StandaloneRuntime,
        viewport: Vec2,
    ) -> Result<(), String> {
        let Some(mut labels) = Labels::current(runtime, viewport) else {
            self.ui_text_draws.clear();
            self.ui_cache.clear_text();
            return Ok(());
        };
        if self.ui_viewport.is_some() && !labels.controls {
            labels.snapshot.apply_input_hints_with_extras(
                &runtime.project.loaded.graph,
                runtime.ui.localized_extras(),
                voxy_gameplay::UiHintSource::Gestures,
            );
        }
        if self.ui_cache.labels.as_ref() == Some(&labels) {
            return Ok(());
        }
        let mut draws: Vec<super::UiTextOverlayLayer> = Vec::new();
        let mut caret = None;
        let snapshot = &labels.snapshot;
        if snapshot
            .elements
            .iter()
            .any(|e| e.descriptor.text.is_some())
        {
            let runs = voxy_gameplay::prepare_ui_text_at_cursor(
                snapshot,
                |id| runtime.display_font(id),
                labels.cursor,
            )
            .map_err(|error| error.to_string())?;
            for label in &runs {
                if !labels.controls && labels.cursor.is_some_and(|(owner, _)| owner == label.owner)
                {
                    caret = Some(text_overlay::CaretLayout::new(label));
                }
                let element = snapshot
                    .elements
                    .iter()
                    .find(|e| e.owner == label.owner)
                    .ok_or("stale UI text owner")?;
                draws.extend(
                    build_ui_text_draws(&self.renderer, device, queue, label, element, viewport)?
                        .into_iter()
                        .map(super::UiTextOverlayLayer::Text),
                );
                // Underline/strikethrough quads paint after this label's main
                // pass (and after any bold copy), before the next label's
                // layers, through the untextured white fallback.
                let rects = super::ui_text_decoration_rects(label, element);
                if !rects.is_empty()
                    && let Some(geometry) =
                        upload_ui_rects(&self.renderer, device, viewport, &rects)?
                {
                    draws.push(super::UiTextOverlayLayer::Quads(geometry));
                }
            }
        }
        self.ui_cache.tooltip = labels.tooltip.as_ref().and_then(|tip| {
            self.tooltip_draw(device, queue, viewport, runtime, tip)
                .unwrap_or_else(|error| {
                    eprintln!("voxy_player: tooltip unavailable: {error}");
                    None
                })
        });
        // Commit only after the last dependent upload succeeds.
        self.ui_text_draws = draws;
        self.ui_cache.caret = caret;
        self.ui_cache.labels = Some(labels);
        Ok(())
    }
}

fn notice_snapshot(notice: Notice, viewport: Vec2) -> Result<SceneUiSnapshot, String> {
    let mut owners = voxy_scene::SceneGraph::new(1);
    let owner = owners
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    let width = (viewport.x - 16.).clamp(1., 256.);
    let height = (viewport.y - 16.).clamp(1., 40.);
    let rect = [
        (viewport.x - width) * 0.5,
        (viewport.y - height - 18.).max(0.),
        width,
        height,
    ];
    let color = if notice.failed {
        [0.34, 0.035, 0.035, 0.97]
    } else {
        [0.018, 0.13, 0.12, 0.97]
    };
    let size = (height * 0.5).min(width / 14.).max(1.);
    let element = overlay_line(
        owner,
        rect,
        notice.message.to_owned(),
        size,
        color,
        voxy_gameplay::UiTextAlign::Center,
    );
    Ok(SceneUiSnapshot {
        viewport: viewport.to_array(),
        elements: vec![element],
    })
}

fn overlay_rects(
    runtime: &StandaloneRuntime,
    viewport: Vec2,
    caret: Option<&text_overlay::CaretLayout>,
    skip_particle_sprites: bool,
) -> Result<Vec<UiQuad>, String> {
    if let Some(overlay) = &runtime.rebind_overlay {
        return Ok(overlay
            .elements
            .iter()
            .filter_map(|e| {
                Some(UiQuad {
                    rect: e.clip?,
                    color: e.descriptor.color,
                    rotation: 0.0,
                })
            })
            .collect());
    }
    let Some(snap) = runtime.ui.snapshot() else {
        return Ok(Vec::new());
    };
    let graph = &runtime.project.loaded.graph;
    let mut rects = Vec::new();
    for elem in &snap.elements {
        if let Some(clip) = elem.clip {
            if elem.descriptor.color[3] > 0.0 {
                rects.push(UiQuad {
                    rect: clip,
                    color: elem.descriptor.color,
                    rotation: 0.0,
                });
            }
            if let Ok(Some(control)) = graph.component::<UiControl>(elem.owner) {
                let state = runtime
                    .ui
                    .control_value(elem.owner)
                    .unwrap_or((control.value, control.checked));
                let mut control_rects = Vec::new();
                append_control_rects(
                    &mut control_rects,
                    control,
                    state,
                    elem.indicator_clip(clip),
                    elem.enabled,
                );
                rects.extend(control_rects.into_iter().map(flat_quad));
            }
        }
    }
    if !runtime.particles.is_empty() {
        let vp = compute_view_projection_for(runtime.shaken_view().as_ref(), viewport)?;
        // Textured trails, and every trail of a mesh-renderer system, are
        // emitted as sprite batches by `particle_quad_batches` (before the
        // billboards), so only untextured trails of a non-mesh system stay in
        // the legacy overlay geometry. Drawing them first keeps trails behind
        // the particle heads.
        let batched_trails =
            runtime.particles.has_textured_trails() || runtime.particles.has_mesh_particles();
        if !(skip_particle_sprites && batched_trails) {
            let trails = runtime.particles.trail_strips();
            rects.extend(particle_trail_quads(&trails, vp, viewport));
        }
        if !skip_particle_sprites {
            rects.extend(particle_sprites_for_system(
                &runtime.particles,
                vp,
                viewport,
            ));
        }
    }
    if let Some(owner) = runtime.ui.focused_owner()
        && let Some(element) = snap.elements.iter().find(|element| element.owner == owner)
        && let Some(clip) = element.clip
    {
        let mut focus = Vec::new();
        append_focus_ring(&mut focus, clip);
        rects.extend(focus.into_iter().map(flat_quad));
    }
    if let Some(caret) = caret {
        let mut caret_rects = Vec::new();
        caret.append(&mut caret_rects, &runtime.ui);
        rects.extend(caret_rects.into_iter().map(flat_quad));
    }
    for (_, rect, color) in voxy_gameplay::scrollbar_rects(snap, &runtime.project.loaded.graph) {
        rects.push(flat_quad((rect, color)));
    }
    Ok(rects)
}

/// One painter-ordered particle quad (billboard or trail segment) with its
/// optional texture attachment. `sort` carries the emitter's sort mode and
/// sorting fudge (and the live particle index for deterministic ties).
struct ParticleQuad {
    sort: voxy_gameplay::ParticleSortItem,
    texture: Option<String>,
    uv: [f32; 4],
    quad: UiQuad,
}

/// Sorts globally into painter order (per-particle renderer sort mode / fudge,
/// legacy far-to-near for defaults) and coalesces contiguous runs sharing one
/// texture key. `texture: None` runs draw through the shared cache's white
/// fallback.
fn particle_quad_runs(
    mut keyed: Vec<ParticleQuad>,
    viewport: Vec2,
) -> Result<Vec<ui_images::UiImageBatch>, String> {
    voxy_gameplay::sort_particles(&mut keyed, |quad| quad.sort);
    let mut batches = Vec::new();
    let mut start = 0;
    while start < keyed.len() {
        let texture = keyed[start].texture.as_deref();
        let mut end = start + 1;
        while end < keyed.len() && keyed[end].texture.as_deref() == texture {
            end += 1;
        }
        let mut batch = SpriteBatch::new(end - start);
        for item in &keyed[start..end] {
            let mut sprite = Sprite::from_logical_rect(
                Vec2::new(item.quad.rect[0], item.quad.rect[1]),
                Vec2::new(item.quad.rect[2], item.quad.rect[3]),
                viewport,
                item.quad.color,
            )
            .map_err(|error| error.to_string())?;
            sprite.rotation = item.quad.rotation;
            sprite.uv_min = Vec2::new(item.uv[0], item.uv[1]);
            sprite.uv_max = Vec2::new(item.uv[2], item.uv[3]);
            batch.push(sprite).map_err(|error| error.to_string())?;
        }
        batches.push(ui_images::UiImageBatch {
            texture: keyed[start].texture.clone(),
            mesh: batch.mesh().map_err(|error| error.to_string())?,
        });
        start = end;
    }
    Ok(batches)
}

/// Depth-sorted, texture-coalesced particle quad batches plus the mesh
/// triangle batch for systems that leave the legacy untextured path.
///
/// Returns `None` when no live billboard, trail or mesh-renderer particle
/// needs the batch path so the caller keeps the legacy untextured
/// `ui_geometry` sprite path bit-for-bit. Otherwise textured trail batches
/// come first (trails always paint behind billboard heads), built from the
/// system's captured trail settings through the shared
/// [`voxy_gameplay::particle_trail_strip_quads`] geometry: each strip carries
/// its U span — stretched across the whole strip or tiled and split at tile
/// boundaries — and its logical texture key. Untextured trails mixed into the
/// same frame use `[0, 0, 1, 1]` UVs and a `None` key.
///
/// Then every visible billboard (including untextured ones, which coalesce
/// into a `None`-texture batch drawn with the white fallback) is emitted in
/// the same far-to-near painter order as `particle_sprites`. Quads are split
/// into contiguous runs that share one texture key; `SpriteBatch` carries the
/// per-quad UV rectangle, rotation and interpolated tint.
///
/// Finally, mesh-renderer particles — which never produce billboard quads —
/// contribute depth-sorted, texture-coalesced triangle batches appended
/// **last**, after every trail and billboard batch, mirroring the editor
/// overlay. Sorted mesh particles are split into contiguous runs sharing one
/// `ParticleSystem::particle_mesh_texture` key: a textured mesh particle
/// carries its per-vertex template UVs and a `Some(key)` batch (resolved
/// through the shared texture cache, white fallback on a missing key with the
/// UVs and tint retained), while the legacy untextured path keeps
/// `texture: None` and `uv = [0, 0]`. Template UVs take precedence over
/// `texture_sheet` frames, which are billboard-only. A mesh system with
/// untextured billboards/trails also enters this path: those sprites become
/// `None`-key runs whose geometry stays bit-identical to the legacy quad
/// geometry, so the mesh triangles can paint on top of them.
fn particle_quad_batches(
    particles: &voxy_gameplay::ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<Vec<ui_images::UiImageBatch>>, String> {
    let textured_particles = particles.has_textured_particles();
    let textured_trails = particles.has_textured_trails();
    let mesh_particles = particles.has_mesh_particles();
    if !textured_particles && !textured_trails && !mesh_particles {
        return Ok(None);
    }
    let mut batches = Vec::new();
    // Trails travel through this path when they are textured (legacy
    // behaviour) and whenever a mesh emitter is present: the whole particle
    // overlay is then batched here so the mesh triangles can paint last.
    if textured_trails || mesh_particles {
        let trails = particles.trail_strips();
        let mut keyed = Vec::new();
        let mut sort_index = 0_usize;
        for trail in &trails {
            let settings = particles.trail_texture_settings(trail.particle_index);
            let texture = settings.as_ref().map(|settings| settings.texture.clone());
            for quad in voxy_gameplay::particle_trail_strip_quads(
                trail,
                settings.as_ref(),
                view_projection,
                viewport,
            ) {
                keyed.push(ParticleQuad {
                    sort: voxy_gameplay::ParticleSortItem::by_distance(sort_index, quad.depth),
                    texture: texture.clone(),
                    uv: quad.uv,
                    quad: UiQuad {
                        rect: quad.rect,
                        color: quad.color,
                        rotation: quad.rotation,
                    },
                });
                sort_index += 1;
            }
        }
        batches.extend(particle_quad_runs(keyed, viewport)?);
    }
    let mut keyed = Vec::with_capacity(particles.len());
    for (index, particle) in particles.particles().iter().enumerate() {
        // Mesh-renderer particles never produce billboard quads; their
        // projected triangles are appended after every sprite batch below.
        // The particle's trails still take the trail path above.
        if particles.particle_is_mesh(index) {
            continue;
        }
        let renderer = particles.particle_renderer(index).unwrap_or_default();
        let Some((depth, quad)) =
            particle_billboard_for(particle, renderer, view_projection, viewport)
        else {
            continue;
        };
        let (texture, uv) = match particles.sprite_frame(index) {
            Some(uv) => (particles.particle_texture(index).map(str::to_owned), uv),
            None => (None, [0.0, 0.0, 1.0, 1.0]),
        };
        keyed.push(ParticleQuad {
            sort: voxy_gameplay::ParticleSortItem::new(index, depth, particle.age, renderer),
            texture,
            uv,
            quad,
        });
    }
    batches.extend(particle_quad_runs(keyed, viewport)?);
    // The mesh triangle batches paint last (the editor overlay order): after
    // every trail and billboard batch, coalesced by texture key.
    for batch in super::particle_mesh::particle_mesh_batches(particles, view_projection, viewport)?
    {
        batches.push(ui_images::UiImageBatch {
            texture: batch.texture,
            mesh: batch.mesh,
        });
    }
    Ok(Some(batches))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{LoadedPlayerProject, build_player_registry};

    #[test]
    fn player_notices_fit_small_windows_without_game_fonts_or_actions() {
        let runtime = sample();
        for message in [
            "No startup save",
            "Game saved",
            "Game loaded",
            "Load failed",
            "Save failed",
            "Game reloaded",
            "Reload failed",
            "Screenshot saved",
            "Screenshot failed",
        ] {
            for viewport in [Vec2::new(200., 120.), Vec2::new(1920., 1080.)] {
                let snapshot = notice_snapshot(
                    Notice {
                        message,
                        failed: message.ends_with("failed"),
                    },
                    viewport,
                )
                .unwrap();
                let element = &snapshot.elements[0];
                assert!(element.descriptor.action.is_none());
                let runs = prepare_ui_text(&snapshot, |_| Some(&runtime.controls_font)).unwrap();
                let run = &runs[0];
                assert!(!run.run.glyphs().is_empty());
                assert!(run.run.advance()[0] <= element.rect[2], "{message}");
                assert!(element.rect[0] >= 0. && element.rect[0] + element.rect[2] <= viewport.x);
                assert!(element.rect[1] >= 0. && element.rect[1] + element.rect[3] <= viewport.y);
            }
        }
    }

    fn sample() -> StandaloneRuntime {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&path, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, [960., 540.])
            .unwrap();
        runtime
    }

    #[test]
    fn caret_follows_the_current_label_selection_and_focus() {
        let mut runtime = sample();
        let owner = runtime
            .ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.descriptor.text.is_some() && e.enabled && e.clip.is_some())
            .unwrap()
            .owner;
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                owner,
                voxy_gameplay::UiTextInput {
                    text: "Иван 猫!".into(),
                    max_bytes: 4096,
                    ..Default::default()
                },
            )
            .unwrap();
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, [960., 540.])
            .unwrap();
        runtime.ui.focus_text(Some(owner));
        let make = |ui: &voxy_gameplay::SceneUiRuntime| {
            let snapshot = ui.snapshot_with_text().unwrap();
            let labels = voxy_gameplay::prepare_ui_text_at_cursor(
                &snapshot,
                |id| runtime.ui_fonts.get(id),
                ui.focused_text_display_cursor(),
            )
            .unwrap();
            text_overlay::CaretLayout::new(
                labels.iter().find(|label| label.owner == owner).unwrap(),
            )
        };
        let layout = make(&runtime.ui);
        let mut rects = vec![];
        layout.append(&mut rects, &runtime.ui);
        assert_eq!(rects.len(), 1);
        let cursor = rects[0];
        let end = runtime.ui.text_cursor(owner).unwrap();
        assert!(runtime.ui.set_text_selection(owner, 0, end));
        rects.clear();
        layout.append(&mut rects, &runtime.ui);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0], cursor);
        assert!(rects[1].0[2] > 0.);
        runtime.ui.replace_selected_text(owner, "A").unwrap();
        let changed = make(&runtime.ui);
        rects.clear();
        changed.append(&mut rects, &runtime.ui);
        assert_eq!(rects.len(), 1);
        assert!(rects[0].0[0] < cursor.0[0]);
        runtime.ui.focus_text(None);
        rects.clear();
        changed.append(&mut rects, &runtime.ui);
        assert!(rects.is_empty());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one native label session covers placeholder, focus, empty and typed draws"
    )]
    fn placeholder_replaces_empty_native_label_text_until_focus_then_shows_runtime_text() {
        let mut runtime = sample();
        let viewport = [960., 540.];
        let owner = runtime
            .ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.descriptor.text.is_some() && e.enabled && e.clip.is_some())
            .unwrap()
            .owner;
        let authored_color = runtime
            .ui
            .snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|e| e.owner == owner)
            .unwrap()
            .descriptor
            .text
            .as_ref()
            .unwrap()
            .color;
        let placeholder_color = [0.25, 0.5, 0.75, 0.5];
        {
            let graph = &mut runtime.project.loaded.graph;
            graph
                .component_mut::<voxy_gameplay::UiElement>(owner)
                .unwrap()
                .unwrap()
                .text
                .as_mut()
                .unwrap()
                .content = String::new();
            graph
                .insert_component(
                    owner,
                    voxy_gameplay::UiTextInput {
                        text: String::new(),
                        max_bytes: 64,
                        placeholder: Some("Enter name".into()),
                        read_only: false,
                        placeholder_color,
                        content_type: voxy_gameplay::UiTextInputContentType::Standard,
                        character_limit: None,
                        line_type: voxy_gameplay::UiTextInputLineType::SingleLine,
                    },
                )
                .unwrap();
        }
        runtime
            .ui
            .refresh(&runtime.project.loaded.graph, viewport)
            .unwrap();
        let viewport = Vec2::new(viewport[0], viewport[1]);
        let labels = Labels::current(&runtime, viewport).unwrap();
        let element = labels
            .snapshot
            .elements
            .iter()
            .find(|e| e.owner == owner)
            .unwrap();
        assert!(element.text_input_placeholder_active);
        let text = element.descriptor.text.as_ref().unwrap();
        assert_eq!(text.content, "Enter name");
        assert_eq!(text.color, placeholder_color);
        assert_eq!(
            runtime.ui.text_input_display(owner).as_deref(),
            Some("Enter name")
        );
        assert_eq!(
            element.text_effect_passes().last().unwrap().color,
            placeholder_color
        );
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &labels.snapshot,
            |id| runtime.ui_fonts.get(id),
            labels.cursor,
        )
        .unwrap();
        let run = runs.iter().find(|run| run.owner == owner).unwrap();
        assert_eq!(run.source.content, "Enter name");
        assert!(!run.run.glyphs().is_empty());
        assert_eq!(runtime.ui.text_value(owner), Some(""));

        // A native pointer press places the caret at zero (empty value) and
        // hides the placeholder; no placeholder glyphs remain prepared.
        let center = [
            element.rect[0] + element.rect[2] * 0.5,
            element.rect[1] + element.rect[3] * 0.5,
        ];
        let _ = runtime
            .ui_pointer_press_at(center, viewport.to_array())
            .unwrap();
        let _ = runtime
            .ui_pointer_release_at(center, viewport.to_array())
            .unwrap();
        assert_eq!(runtime.ui.text_focus(), Some(owner));
        assert_eq!(runtime.ui.text_cursor(owner), Some(0));
        let focused = Labels::current(&runtime, viewport).unwrap();
        let element = focused
            .snapshot
            .elements
            .iter()
            .find(|e| e.owner == owner)
            .unwrap();
        assert!(!element.text_input_placeholder_active);
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "");
        assert_eq!(runtime.ui.text_input_display(owner).as_deref(), Some(""));
        let runs = voxy_gameplay::prepare_ui_text_at_cursor(
            &focused.snapshot,
            |id| runtime.ui_fonts.get(id),
            focused.cursor,
        )
        .unwrap();
        let run = runs.iter().find(|run| run.owner == owner).unwrap();
        assert!(
            run.run.glyphs().is_empty(),
            "placeholder glyphs must disappear while focused"
        );

        // Typing and blurring shows the runtime text in the authored color.
        runtime.ui.insert_text("Pilot").unwrap();
        runtime.ui.focus_text(None);
        let labels = Labels::current(&runtime, viewport).unwrap();
        let element = labels
            .snapshot
            .elements
            .iter()
            .find(|e| e.owner == owner)
            .unwrap();
        assert!(!element.text_input_placeholder_active);
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Pilot");
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().color,
            authored_color
        );
    }

    #[test]
    fn text_reuse_requires_matching_style_clip_content_and_output_size() {
        let runtime = sample();
        let viewport = Vec2::new(960., 540.);
        let make = || Labels::current(&runtime, viewport).unwrap();
        let original = make();
        let id = original
            .snapshot
            .elements
            .iter()
            .position(|e| e.descriptor.text.is_some() && e.clip.is_some())
            .unwrap();
        assert!(make() == original);
        assert!(Labels::current(&runtime, viewport * 2.).unwrap() != original);
        let mut changed = make();
        changed.controls = true;
        assert!(changed != original);
        let mut changed = make();
        changed.snapshot.elements[id]
            .descriptor
            .text
            .as_mut()
            .unwrap()
            .content
            .push('A');
        assert!(changed != original);
        let mut changed = make();
        changed.snapshot.elements[id]
            .descriptor
            .text
            .as_mut()
            .unwrap()
            .color[3] = 0.125;
        assert!(changed != original);
        let mut changed = make();
        changed.snapshot.elements[id].clip.as_mut().unwrap()[2] *= 0.5;
        assert!(changed != original);
        let mut changed = make();
        let label = &mut changed.snapshot.elements[id];
        label.text_align = match label.text_align {
            voxy_gameplay::UiTextAlign::End => voxy_gameplay::UiTextAlign::Start,
            _ => voxy_gameplay::UiTextAlign::End,
        };
        assert!(changed != original);
        let mut changed = make();
        changed.snapshot.elements[id].text_shadow = Some(voxy_gameplay::UiTextShadow::default());
        assert!(changed != original);
        let mut changed = make();
        changed.snapshot.elements[id].text_outline = Some(voxy_gameplay::UiTextOutline::default());
        assert!(changed != original);
        let mut changed = make();
        changed.tooltip = Some(UiTooltipView {
            owner: changed.snapshot.elements[id].owner,
            text: "TEST".into(),
            font: "test".into(),
            anchor: [50., 30., 15., 20.],
        });
        assert!(changed != original);
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn repeated_hud_keeps_the_same_gpu_buffers_and_resize_replaces_them() {
        let mut runtime = sample();
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut gfx = StandaloneGraphics::build(&device, &queue, renderer, &runtime).unwrap();
        let mut prepare = |gfx: &mut StandaloneGraphics, size| {
            gfx.prepare_draws(&device, &queue, &mut runtime, size, &mut None)
                .unwrap();
            let text_vertices = match &gfx.ui_text_draws[0] {
                UiTextOverlayLayer::Text(draw) => Arc::clone(&draw.geometry.vertices),
                UiTextOverlayLayer::Quads(geometry) => Arc::clone(&geometry.vertices),
            };
            (
                Arc::clone(&gfx.ui_geometry.as_ref().unwrap().vertices),
                text_vertices,
            )
        };
        let first = prepare(&mut gfx, [960, 540]);
        let repeat = prepare(&mut gfx, [960, 540]);
        assert!(Arc::ptr_eq(&first.0, &repeat.0));
        assert!(Arc::ptr_eq(&first.1, &repeat.1));
        let resized = prepare(&mut gfx, [1280, 720]);
        assert!(!Arc::ptr_eq(&first.0, &resized.0));
        assert!(!Arc::ptr_eq(&first.1, &resized.1));
    }

    fn textured_system(emitters: &[(&str, [f32; 3])]) -> voxy_gameplay::ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (json, translation) in emitters {
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::from_array(*translation),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, emitter).unwrap();
        }
        voxy_gameplay::ParticleSystem::build(&scene, 64).unwrap()
    }

    fn uv_range(vertices: &[voxy_render::SceneVertex]) -> [f32; 4] {
        let mut range = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for vertex in vertices {
            range[0] = range[0].min(vertex.uv[0]);
            range[1] = range[1].min(vertex.uv[1]);
            range[2] = range[2].max(vertex.uv[0]);
            range[3] = range[3].max(vertex.uv[1]);
        }
        range
    }

    /// Exact float bits plus indices, so legacy parity is bit-for-bit, not
    /// approximate equality.
    fn mesh_bits(mesh: &voxy_render::SceneMesh) -> (Vec<[u32; 9]>, Vec<u32>) {
        let vertices = mesh
            .vertices()
            .iter()
            .map(|vertex| {
                [
                    vertex.position[0].to_bits(),
                    vertex.position[1].to_bits(),
                    vertex.position[2].to_bits(),
                    vertex.uv[0].to_bits(),
                    vertex.uv[1].to_bits(),
                    vertex.color[0].to_bits(),
                    vertex.color[1].to_bits(),
                    vertex.color[2].to_bits(),
                    vertex.color[3].to_bits(),
                ]
            })
            .collect();
        (vertices, mesh.indices().to_vec())
    }

    /// The CPU loop of the legacy untextured path (`upload_ui_quads`), so
    /// legacy parity is checked against the real old geometry algorithm.
    fn legacy_quad_mesh(quads: &[voxy_render::UiQuad], viewport: Vec2) -> voxy_render::SceneMesh {
        let mut batch = SpriteBatch::new(quads.len());
        for quad in quads {
            let mut sprite = Sprite::from_logical_rect(
                Vec2::new(quad.rect[0], quad.rect[1]),
                Vec2::new(quad.rect[2], quad.rect[3]),
                viewport,
                quad.color,
            )
            .unwrap();
            sprite.rotation = quad.rotation;
            batch.push(sprite).unwrap();
        }
        batch.mesh().unwrap()
    }

    /// Builds a scene from `(emitter JSON, translation, has mesh template)`
    /// tuples. Mesh-renderer emitters use the shared 10 px template at size 1
    /// (`0.2` template units -> 10 logical pixels under identity projection).
    fn mesh_system(emitters: &[(&str, [f32; 3], bool)]) -> voxy_gameplay::ParticleSystem {
        stepped_mesh_system(emitters, 0)
    }

    fn stepped_mesh_system(
        emitters: &[(&str, [f32; 3], bool)],
        steps: usize,
    ) -> voxy_gameplay::ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (json, translation, mesh) in emitters {
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::from_array(*translation),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, emitter).unwrap();
            if *mesh {
                scene
                    .insert_component(
                        owner,
                        voxy_gameplay::ParticleMeshRenderer3D {
                            vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
                            triangles: vec![[0, 1, 2]],
                            uvs: None,
                        },
                    )
                    .unwrap();
            }
        }
        let mut system = voxy_gameplay::ParticleSystem::build(&scene, 16).unwrap();
        for _ in 0..steps {
            system.step(&scene, 0.5).unwrap();
        }
        system
    }

    /// A one-particle untextured mesh emitter sized so the standard `0.2`
    /// template spans 10 logical pixels under the identity projection.
    const MESH_ONLY: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,
        "size":1.0,"initial_burst":1}"#;
    /// The same emitter with a texture: mesh particles still ignore the
    /// billboard texture and never enter the textured billboard path.
    const MESH_TEXTURED: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,
        "size":1.0,"initial_burst":1,"texture":"fx/mesh"}"#;
    /// Untextured +X trail at size 1; after three 0.5 s steps its strip spans
    /// world x = 0..0.3 (screen 50..65 px) with three 4 px-wide segments.
    const MESH_TRAIL: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
        "direction":[1.0,0.0,0.0],"gravity":0.0,"size":1.0,"initial_burst":1,
        "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
                 "max_points":16,"width_start":4.0,"width_end":4.0,
                 "alpha_start":1.0,"alpha_end":1.0}}"#;
    /// Textured +X trail with a stretched `fx/trail` ribbon.
    const MESH_TEXTURED_TRAIL: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
        "direction":[1.0,0.0,0.0],"gravity":0.0,"size":1.0,"initial_burst":1,
        "texture":"fx/sprite",
        "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
                 "max_points":16,"width_start":4.0,"width_end":4.0,
                 "alpha_start":1.0,"alpha_end":1.0,
                 "texture":"fx/trail","texture_mode":"stretch"}}"#;

    const SPARK: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[1.0,0.5,0.25,1.0],"size":10.0,"initial_burst":1,
        "texture":"fx/spark","texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4}}"#;
    const SMOKE: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[0.25,0.5,1.0,0.8],"size":10.0,"initial_burst":1,"texture":"fx/smoke"}"#;
    const DUST: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[1.0,1.0,1.0,1.0],"size":10.0,"initial_burst":1}"#;

    /// Emitter moving +X at 0.2 u/s with a stretch-textured ribbon and a
    /// textured billboard. Three 0.5 s steps leave four strip points at world
    /// x = 0, 0.1, 0.2, 0.3 -> screen x 50, 55, 60, 65 under identity
    /// projection. Constant 4 px width and full alpha keep the quad arithmetic
    /// easy to check.
    const TRAIL_STRETCH: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
        "direction":[1.0,0.0,0.0],"gravity":0.0,"size":10.0,"initial_burst":1,
        "texture":"fx/sprite",
        "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
                 "max_points":16,"width_start":4.0,"width_end":4.0,
                 "alpha_start":1.0,"alpha_end":1.0,
                 "texture":"fx/trail","texture_mode":"stretch"}}"#;
    /// Same movement with a tiled 2x ribbon (U runs 0 -> 2 across the strip)
    /// and a tapered width/alpha gradient.
    const TRAIL_TILE: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
        "direction":[1.0,0.0,0.0],"gravity":0.0,"size":10.0,"initial_burst":1,
        "texture":"fx/sprite",
        "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
                 "max_points":16,"width_start":4.0,"width_end":0.0,
                 "alpha_start":1.0,"alpha_end":0.0,
                 "texture":"fx/trail","texture_mode":"tile","texture_scale":2.0}}"#;
    /// Same movement with an untextured ribbon (and no billboard texture), to
    /// mix with the textured strips in one frame.
    const TRAIL_PLAIN: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
        "direction":[1.0,0.0,0.0],"gravity":0.0,"size":10.0,"initial_burst":1,
        "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
                 "max_points":16,"width_start":4.0,"width_end":4.0,
                 "alpha_start":1.0,"alpha_end":1.0}}"#;

    /// Builds emitters at `(z, json)` and steps them three times so each has a
    /// four-point (three-segment) ribbon. The z translation sets a distinct
    /// clip depth so far-to-near ordering is deterministic.
    fn stepped_trail_system(emitters: &[(f32, &str)]) -> voxy_gameplay::ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (z, json) in emitters {
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::new(0.0, 0.0, *z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, emitter).unwrap();
        }
        let mut system = voxy_gameplay::ParticleSystem::build(&scene, 16).unwrap();
        for _ in 0..3 {
            system.step(&scene, 0.5).unwrap();
        }
        system
    }

    fn quad_width(vertices: &[voxy_render::SceneVertex], viewport: Vec2) -> f32 {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for vertex in vertices {
            let y = (0.5 - vertex.position[1] * 0.5) * viewport.y;
            min = min.min(y);
            max = max.max(y);
        }
        max - min
    }

    #[test]
    fn native_textured_trails_emit_stretch_uvs_and_paint_before_billboards() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = stepped_trail_system(&[(0.0, TRAIL_STRETCH)]);
        assert!(system.has_textured_trails());
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("textured trail system has batches");
        assert_eq!(batches.len(), 2, "trail batch then billboard batch");
        assert_eq!(batches[0].texture.as_deref(), Some("fx/trail"));
        assert_eq!(batches[1].texture.as_deref(), Some("fx/sprite"));
        let vertices = batches[0].mesh.vertices();
        assert_eq!(vertices.len(), 3 * 4);
        // Three segments share one 0..=1 U span; V spans the 4 px width.
        let expected = [
            [0.0, 0.0, 1.0 / 3.0, 1.0],
            [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0],
            [2.0 / 3.0, 0.0, 1.0, 1.0],
        ];
        for (segment, expected) in expected.into_iter().enumerate() {
            let quad = &vertices[segment * 4..segment * 4 + 4];
            let range = uv_range(quad);
            for (actual, expected) in range.into_iter().zip(expected) {
                assert!(
                    (actual - expected).abs() < 1.0e-6,
                    "{range:?} != {expected:?}"
                );
            }
            assert!((quad_width(quad, viewport) - 4.0).abs() < 1.0e-4);
            assert_eq!(quad[0].color, quad[3].color, "constant alpha trail");
        }
        assert_eq!(
            ui_images::particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/sprite".to_owned(), "fx/trail".to_owned()]
        );
    }

    #[test]
    fn native_tiled_trails_split_segments_and_coalesce_mixed_trails() {
        let viewport = Vec2::new(100.0, 100.0);
        // Far untextured ribbon (z 0.2), then the near tiled ribbon (z 0).
        let system = stepped_trail_system(&[(0.0, TRAIL_TILE), (0.2, TRAIL_PLAIN)]);
        assert!(system.has_textured_trails());
        assert!(system.has_textured_particles());
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(
            batches
                .iter()
                .map(|batch| batch.texture.as_deref())
                .collect::<Vec<_>>(),
            vec![None, Some("fx/trail"), None, Some("fx/sprite")],
            "untextured trail, tiled trail, untextured billboard, textured billboard"
        );
        // Untextured trail keeps the legacy one-quad-per-segment geometry.
        assert_eq!(batches[0].mesh.vertices().len(), 3 * 4);
        assert_eq!(uv_range(batches[0].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);
        // Tiled ribbon: U 0 -> 2 crosses U=1 in the middle of segment 1, so the
        // three 5 px segments become four quads (5, 2.5, 2.5, 5 px).
        let vertices = batches[1].mesh.vertices();
        assert_eq!(vertices.len(), 4 * 4);
        let expected = [
            [0.0, 0.0, 2.0 / 3.0, 1.0],
            [2.0 / 3.0, 0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0 / 3.0, 1.0],
            [1.0 / 3.0, 0.0, 1.0, 1.0],
        ];
        let mut widths = Vec::new();
        let mut alphas = Vec::new();
        for (index, expected) in expected.into_iter().enumerate() {
            let quad = &vertices[index * 4..index * 4 + 4];
            let range = uv_range(quad);
            for (actual, expected) in range.into_iter().zip(expected) {
                assert!(
                    (actual - expected).abs() < 1.0e-6,
                    "{range:?} != {expected:?}"
                );
            }
            assert!(
                quad.iter()
                    .all(|vertex| vertex.uv.iter().all(|uv| (0.0..=1.0).contains(uv))),
                "tile UVs stay clamped to 0..=1"
            );
            widths.push(quad_width(quad, viewport));
            alphas.push(quad[0].color[3]);
        }
        assert!(
            widths.windows(2).all(|pair| pair[0] < pair[1]),
            "{widths:?}"
        );
        assert!(
            alphas.windows(2).all(|pair| pair[0] < pair[1]),
            "{alphas:?}"
        );
        assert!((widths[0] - 2.0 / 3.0).abs() < 1.0e-4, "{widths:?}");
        assert!((widths[3] - 10.0 / 3.0).abs() < 1.0e-4, "{widths:?}");
        assert!((alphas[0] - 1.0 / 6.0).abs() < 1.0e-5, "{alphas:?}");
        assert!((alphas[3] - 5.0 / 6.0).abs() < 1.0e-5, "{alphas:?}");
        // The trailing billboard batches are the untextured plain billboard
        // (far) and the textured billboard (near), after every trail quad.
        assert_eq!(batches[2].mesh.vertices().len(), 4);
        assert_eq!(uv_range(batches[2].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(batches[3].mesh.vertices().len(), 4);
    }

    #[test]
    fn native_untextured_trails_keep_the_legacy_ui_geometry_path() {
        // Without a trail texture the textured path stays off: no sprite
        // batches, so `overlay_rects` keeps drawing the legacy trail quads.
        let system = stepped_trail_system(&[(0.0, TRAIL_PLAIN)]);
        assert!(!system.has_textured_trails());
        assert!(!system.has_textured_particles());
        assert!(
            particle_quad_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_none()
        );
        let trails = system.trail_strips();
        let quads = particle_trail_quads(&trails, Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 3);
        // Legacy trail geometry is unchanged: 5 px long, 4 px wide quads.
        assert!((quads[0].rect[2] - 5.0).abs() < 1.0e-4);
        assert!((quads[0].rect[3] - 4.0).abs() < 1.0e-4);
    }

    #[test]
    fn native_particle_texture_keys_preload_trail_textures_before_the_first_spawn() {
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/sprite",
                "trail":{"texture":"fx/trail"}}"#,
        )
        .unwrap();
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let system = voxy_gameplay::ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        assert!(!system.has_textured_trails());
        assert_eq!(
            ui_images::particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/sprite".to_owned(), "fx/trail".to_owned()]
        );
    }

    #[test]
    fn textured_particle_batches_map_uv_rotation_tint_and_depth_order() {
        // Near spark quad + far smoke quad, both age 0 with zero rotation.
        let system = textured_system(&[(SPARK, [0.0, 0.0, 0.2]), (SMOKE, [0.0, 0.0, 0.8])]);
        assert_eq!(system.len(), 2);
        assert!(system.has_textured_particles());
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .expect("textured system has batches");
        assert_eq!(batches.len(), 2);
        // Far smoke is painted first; near spark second.
        assert_eq!(batches[0].texture.as_deref(), Some("fx/smoke"));
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[1].mesh.vertices().len(), 4);
        for (vertex, expected_uv) in
            batches[1]
                .mesh
                .vertices()
                .iter()
                .zip([[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]])
        {
            for (actual, expected) in vertex.uv.iter().zip(expected_uv) {
                assert!((actual - expected).abs() < 1e-6, "{:?}", vertex.uv);
            }
        }
        for vertex in batches[1].mesh.vertices() {
            assert_eq!(vertex.color, [1.0, 0.5, 0.25, 1.0]);
            // Identity projection: a 10 px quad at ndc (0, 0) is centered at
            // logical (50, 50); clip-space x/y map to +-0.1 around the center.
            assert!((vertex.position[0].abs() - 0.1).abs() < 1e-6);
            assert!((vertex.position[1].abs() - 0.1).abs() < 1e-6);
        }
        assert_eq!(
            uv_range(batches[0].mesh.vertices()),
            [0.0, 0.0, 1.0, 1.0],
            "a textured billboard without a sheet samples the whole texture"
        );
        // Rotating a particle rotates its textured quad around the center.
        let system = textured_system(&[(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":1,"rotation_min":1.25,"rotation_max":1.25,
                "texture":"fx/spark"}"#,
            [0.0, 0.0, 0.5],
        )]);
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(batches.len(), 1);
        let first = Vec2::from_array([
            batches[0].mesh.vertices()[0].position[0],
            batches[0].mesh.vertices()[0].position[1],
        ]);
        let unrotated = Vec2::new(-0.1, -0.1);
        let expected = Vec2::new(
            unrotated.x * 1.25f32.cos() - unrotated.y * 1.25f32.sin(),
            unrotated.x * 1.25f32.sin() + unrotated.y * 1.25f32.cos(),
        );
        assert!(first.distance(expected) < 1e-5, "{first:?} != {expected:?}");
    }

    #[test]
    fn textured_and_untextured_particles_coalesce_by_texture_and_keep_legacy_path() {
        // Untextured system: no textured batches, the legacy sprite helper is
        // used unchanged and exposes exactly the same quads.
        let plain = textured_system(&[(DUST, [0.0, 0.0, 0.5])]);
        assert!(!plain.has_textured_particles());
        assert!(
            particle_quad_batches(&plain, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_none()
        );
        let legacy = particle_sprites(plain.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].rect, [45.0, 45.0, 10.0, 10.0]);

        // Mixed depths: far untextured, near textured => one `None`-texture
        // batch first, then the textured batch. The untextured batch gets the
        // full UV rect and draws from the white fallback texture at the call
        // site, matching the legacy white quad.
        let mixed = textured_system(&[(SPARK, [0.0, 0.0, 0.2]), (DUST, [0.0, 0.0, 0.8])]);
        let batches = particle_quad_batches(&mixed, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture, None);
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
        assert_eq!(uv_range(batches[0].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);

        // Two particles on the same textured emitter share one batch run and
        // each group carries the UV rectangle selected for that particle.
        let shared = textured_system(&[(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":8,"texture":"fx/spark",
                "texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4,
                                 "random_start":true}}"#,
            [0.0, 0.0, 0.5],
        )]);
        assert!(shared.has_textured_particles());
        let batches = particle_quad_batches(&shared, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(batches.len(), 1, "one texture run for one texture");
        assert_eq!(batches[0].mesh.vertices().len(), 8 * 4);
        let mut distinct_cells = std::collections::BTreeSet::new();
        for index in 0..shared.len() {
            let frame = shared.sprite_frame(index).unwrap();
            let group = &batches[0].mesh.vertices()[index * 4..index * 4 + 4];
            let range = uv_range(group);
            for (actual, expected) in range.into_iter().zip(frame) {
                assert!((actual - expected).abs() < 1e-6);
            }
            distinct_cells.insert([frame[0].to_bits(), frame[1].to_bits()]);
        }
        assert!(
            distinct_cells.len() > 1,
            "random_start selects varied cells"
        );
        // The batch keeps the missing-or-present key so the draw call resolves
        // it through the shared cache and falls back to white when absent.
        assert_eq!(batches[0].texture.as_deref(), Some("fx/spark"));
    }

    #[test]
    fn particle_texture_keys_cover_active_emitters_before_the_first_particle() {
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/preload",
                "texture_sheet":{"tiles_x":4,"tiles_y":1,"frame_count":4}}"#,
        )
        .unwrap();
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let system = voxy_gameplay::ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        assert!(!system.has_textured_particles());
        assert_eq!(
            ui_images::particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/preload".to_owned()]
        );
    }

    #[test]
    fn textured_particle_batches_use_render_mode_geometry() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
                "gravity":0.0,"size":10.0,"initial_burst":1,"texture":"fx/spark"}"#,
        )
        .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let renderer: voxy_gameplay::ParticleRenderer3D =
            serde_json::from_str(r#"{"render_mode":"stretched_billboard"}"#).unwrap();
        scene.insert_component(owner, renderer).unwrap();
        let system = voxy_gameplay::ParticleSystem::build(&scene, 8).unwrap();
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .expect("textured render-mode system has batches");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/spark"));
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for vertex in batches[0].mesh.vertices() {
            let x = (vertex.position[0] * 0.5 + 0.5) * 100.0;
            min = min.min(x);
            max = max.max(x);
        }
        // identity projection: 10 px wide * length_scale 2 * speed 1 = 20 px.
        assert!((max - min - 20.0).abs() < 1e-3, "{min}..{max}");
    }

    /// One-burst textured emitters at `(z, simulation_speed, texture,
    /// optional renderer JSON)`, optionally advanced one `step` second.
    /// Identity projection makes world `z` the `ndc.z` sort depth.
    fn textured_sort_system(
        emitters: &[(f32, f32, &str, Option<&str>)],
        step: f32,
    ) -> voxy_gameplay::ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(16);
        for (z, speed, texture, renderer_json) in emitters {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::new(0.0, 0.0, *z),
                        ..Default::default()
                    },
                )
                .unwrap();
            let emitter = voxy_gameplay::ParticleEmitter3D {
                initial_burst: 1,
                lifetime: 10.0,
                speed: 0.0,
                gravity: 0.0,
                size: 10.0,
                texture: Some((*texture).to_owned()),
                simulation_speed: *speed,
                ..voxy_gameplay::ParticleEmitter3D::default()
            };
            scene.insert_component(owner, emitter).unwrap();
            if let Some(json) = renderer_json {
                let renderer: voxy_gameplay::ParticleRenderer3D =
                    serde_json::from_str(json).unwrap();
                scene.insert_component(owner, renderer).unwrap();
            }
        }
        let mut system = voxy_gameplay::ParticleSystem::build(&scene, 16).unwrap();
        if step > 0.0 {
            system.step(&scene, step).unwrap();
        }
        system
    }

    fn batch_textures(system: &voxy_gameplay::ParticleSystem) -> Vec<Option<String>> {
        particle_quad_batches(system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .expect("textured system has particle batches")
            .into_iter()
            .map(|batch| batch.texture)
            .collect()
    }

    #[test]
    fn native_textured_particle_batches_follow_sort_modes_fudge_and_mixed_renderers() {
        let smoke = Some("fx/smoke".to_owned());
        let spark = Some("fx/spark".to_owned());

        // Near spark (z=0.2) + far smoke (z=0.8): legacy far-to-near order.
        let default = textured_sort_system(
            &[(0.2, 1.0, "fx/spark", None), (0.8, 1.0, "fx/smoke", None)],
            0.0,
        );
        assert_eq!(batch_textures(&default), vec![smoke.clone(), spark.clone()]);

        // Positive fudge pushes the near spark behind the far smoke.
        let fudged = textured_sort_system(
            &[
                (0.2, 1.0, "fx/spark", Some(r#"{"sorting_fudge":1.0}"#)),
                (0.8, 1.0, "fx/smoke", None),
            ],
            0.0,
        );
        assert_eq!(batch_textures(&fudged), vec![spark.clone(), smoke.clone()]);

        // none keeps emission order despite the depth order.
        let unsorted = textured_sort_system(
            &[
                (0.2, 1.0, "fx/spark", Some(r#"{"sort_mode":"none"}"#)),
                (0.8, 1.0, "fx/smoke", Some(r#"{"sort_mode":"none"}"#)),
            ],
            0.0,
        );
        assert_eq!(
            batch_textures(&unsorted),
            vec![spark.clone(), smoke.clone()]
        );

        // Mixed modes are one global order: the by_distance group (spark)
        // paints before the none group (smoke), even though spark is nearer.
        let mixed = textured_sort_system(
            &[
                (0.2, 1.0, "fx/spark", Some("{}")),
                (0.8, 1.0, "fx/smoke", Some(r#"{"sort_mode":"none"}"#)),
            ],
            0.0,
        );
        assert_eq!(batch_textures(&mixed), vec![spark.clone(), smoke.clone()]);
        let mixed_again = textured_sort_system(
            &[
                (0.2, 1.0, "fx/spark", Some("{}")),
                (0.8, 1.0, "fx/smoke", Some(r#"{"sort_mode":"none"}"#)),
            ],
            0.0,
        );
        assert_eq!(
            batch_textures(&mixed),
            batch_textures(&mixed_again),
            "mixed renderer order is deterministic"
        );
    }

    #[test]
    fn native_textured_particle_batches_order_age_sort_modes_globally() {
        // All at depth 0.5; ages after a 0.2 s step are index 0: 0.2 s,
        // index 1: 1.0 s, index 2: 0.1 s.
        let textures = |mode: &str| {
            let json = format!(r#"{{"sort_mode":"{mode}"}}"#);
            let system = textured_sort_system(
                &[
                    (0.5, 1.0, "fx/a", Some(json.as_str())),
                    (0.5, 5.0, "fx/b", Some(json.as_str())),
                    (0.5, 0.5, "fx/c", Some(json.as_str())),
                ],
                0.2,
            );
            batch_textures(&system)
                .into_iter()
                .map(|texture| texture.unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(textures("none"), vec!["fx/a", "fx/b", "fx/c"]);
        assert_eq!(textures("by_distance"), vec!["fx/a", "fx/b", "fx/c"]);
        assert_eq!(textures("oldest_in_front"), vec!["fx/c", "fx/a", "fx/b"]);
        assert_eq!(textures("youngest_in_front"), vec!["fx/b", "fx/a", "fx/c"]);
    }

    #[test]
    fn native_textured_particle_batches_apply_per_emitter_size_clamps() {
        let system = textured_sort_system(
            &[
                (0.5, 1.0, "fx/small", Some(r#"{"min_particle_size":24.0}"#)),
                (0.5, 1.0, "fx/large", Some(r#"{"max_particle_size":4.0}"#)),
            ],
            0.0,
        );
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(batches.len(), 2);
        // Equal depths keep index order: fx/small (24 px floor) then fx/large.
        assert_eq!(batches[0].texture.as_deref(), Some("fx/small"));
        let span = |batch: &ui_images::UiImageBatch| {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for vertex in batch.mesh.vertices() {
                let x = (vertex.position[0] * 0.5 + 0.5) * 100.0;
                min = min.min(x);
                max = max.max(x);
            }
            max - min
        };
        assert!((span(&batches[0]) - 24.0).abs() < 1.0e-3);
        assert!((span(&batches[1]) - 4.0).abs() < 1.0e-3);
    }

    #[test]
    fn native_mesh_only_system_renders_its_triangle_batch() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = mesh_system(&[(MESH_ONLY, [0.0, 0.0, 0.5], true)]);
        assert!(system.has_mesh_particles());
        assert!(!system.has_textured_particles());
        assert!(
            particle_sprites_for_system(&system, Mat4::IDENTITY, viewport).is_empty(),
            "mesh particles never become billboard quads"
        );
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("mesh-only system must produce a mesh batch");
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].texture, None,
            "mesh draws through the white fallback"
        );
        assert_eq!(batches[0].mesh.vertices().len(), 3);
        assert_eq!(batches[0].mesh.indices(), &[0, 1, 2]);
        let expected = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
        for (vertex, [x, y]) in batches[0].mesh.vertices().iter().zip(expected) {
            assert!((vertex.position[0] - x).abs() <= 1.0e-4, "{vertex:?}");
            assert!((vertex.position[1] - y).abs() <= 1.0e-4, "{vertex:?}");
            assert_eq!(vertex.position[2], 0.0);
            // No template uvs and no emitter texture: legacy [0, 0] kept.
            assert_eq!(vertex.uv, [0.0, 0.0]);
            assert_eq!(
                vertex.color,
                voxy_gameplay::ParticleEmitter3D::default().color
            );
        }
        let direct =
            super::super::particle_mesh::particle_mesh_batches(&system, Mat4::IDENTITY, viewport)
                .unwrap();
        assert_eq!(direct.len(), 1);
        assert_eq!(mesh_bits(&direct[0].mesh), mesh_bits(&batches[0].mesh));

        // A texture on a mesh-only emitter does not switch to the textured
        // billboard path: the same single `None` mesh batch is produced.
        let textured = mesh_system(&[(MESH_TEXTURED, [0.0, 0.0, 0.5], true)]);
        assert!(textured.has_mesh_particles());
        assert!(!textured.has_textured_particles());
        let textured_batches = particle_quad_batches(&textured, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("textured mesh emitter still produces a mesh batch");
        assert_eq!(textured_batches.len(), 1);
        assert_eq!(textured_batches[0].texture, None);
        assert_eq!(
            mesh_bits(&textured_batches[0].mesh),
            mesh_bits(&batches[0].mesh)
        );

        // Without the mesh component the same emitter is the old untextured
        // system: no batch path and exactly the legacy billboard quad.
        let plain = mesh_system(&[(MESH_ONLY, [0.0, 0.0, 0.5], false)]);
        assert!(!plain.has_mesh_particles());
        assert!(
            particle_quad_batches(&plain, Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none(),
            "no mesh particles -> the untouched legacy untextured path"
        );
        let legacy = particle_sprites(plain.particles(), Mat4::IDENTITY, viewport);
        assert_eq!(legacy.len(), 1);
        assert_eq!(
            particle_sprites_for_system(&plain, Mat4::IDENTITY, viewport),
            legacy
        );
        assert!(
            super::super::particle_mesh::particle_mesh_batches(&plain, Mat4::IDENTITY, viewport)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn native_mesh_batch_paints_after_billboards_and_keeps_legacy_bits() {
        let viewport = Vec2::new(100.0, 100.0);
        let billboard_only = mesh_system(&[(DUST, [-0.5, 0.0, 0.5], false)]);
        let mixed = mesh_system(&[
            (DUST, [-0.5, 0.0, 0.5], false),
            (MESH_ONLY, [0.5, 0.0, 0.5], true),
        ]);
        assert!(mixed.has_mesh_particles());
        assert_eq!(mixed.len(), 2);
        assert!(!mixed.particle_is_mesh(0));
        assert!(mixed.particle_is_mesh(1));

        // The billboard path still sees exactly the one billboard quad and
        // its bytes equal the legacy helper over the same particles.
        let legacy_quads = particle_sprites(billboard_only.particles(), Mat4::IDENTITY, viewport);
        assert_eq!(legacy_quads.len(), 1);
        assert_eq!(
            particle_sprites_for_system(&mixed, Mat4::IDENTITY, viewport),
            legacy_quads,
            "the mesh particle contributes no billboard quad"
        );
        let legacy_mesh = legacy_quad_mesh(&legacy_quads, viewport);

        let batches = particle_quad_batches(&mixed, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("mesh system takes the particle batch path");
        assert_eq!(batches.len(), 2, "billboard batch, then mesh batch");
        assert_eq!(batches[0].texture, None);
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[0].mesh.indices().len(), 6);
        assert_eq!(
            mesh_bits(&batches[0].mesh),
            mesh_bits(&legacy_mesh),
            "the untextured billboard batch keeps the legacy geometry bit-for-bit"
        );
        assert_eq!(batches[1].texture, None);
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
        // Mesh emitter at x = 0.5: template 0.2 at size 1 -> screen 75..85.
        let expected = [[75.0, 50.0], [85.0, 50.0], [75.0, 40.0]];
        for (vertex, [x, y]) in batches[1].mesh.vertices().iter().zip(expected) {
            assert!((vertex.position[0] - x).abs() <= 1.0e-4, "{vertex:?}");
            assert!((vertex.position[1] - y).abs() <= 1.0e-4, "{vertex:?}");
        }

        // No mesh particles -> the old untextured path is used unchanged.
        assert!(
            particle_quad_batches(&billboard_only, Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn native_mesh_batch_paints_after_trails_and_keeps_legacy_trail_bits() {
        let viewport = Vec2::new(100.0, 100.0);
        let mixed = stepped_mesh_system(&[(MESH_TRAIL, [0.0, 0.0, 0.0], true)], 3);
        assert!(mixed.has_mesh_particles());
        assert!(!mixed.has_textured_particles());
        assert!(!mixed.has_textured_trails());
        let trails = mixed.trail_strips();
        assert_eq!(trails.len(), 1);

        let legacy_trail_mesh = legacy_quad_mesh(
            &particle_trail_quads(&trails, Mat4::IDENTITY, viewport),
            viewport,
        );
        let batches = particle_quad_batches(&mixed, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("mesh+trail system takes the particle batch path");
        assert_eq!(batches.len(), 2, "trail batch, then mesh batch");
        assert_eq!(batches[0].texture, None);
        assert_eq!(batches[0].mesh.vertices().len(), 3 * 4);
        assert_eq!(batches[0].mesh.indices().len(), 3 * 6);
        assert_eq!(
            mesh_bits(&batches[0].mesh),
            mesh_bits(&legacy_trail_mesh),
            "untextured trail geometry is unchanged by the mesh template"
        );
        assert_eq!(batches[1].texture, None);
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);

        // The mesh-less twin keeps the legacy untextured path (`None` from
        // the batch builder) and produces the exact same trail bytes.
        let plain = stepped_mesh_system(&[(MESH_TRAIL, [0.0, 0.0, 0.0], false)], 3);
        assert!(!plain.has_mesh_particles());
        assert!(
            particle_quad_batches(&plain, Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
        let plain_trails = plain.trail_strips();
        assert_eq!(
            mesh_bits(&legacy_quad_mesh(
                &particle_trail_quads(&plain_trails, Mat4::IDENTITY, viewport),
                viewport
            )),
            mesh_bits(&batches[0].mesh)
        );
    }

    #[test]
    fn native_textured_mesh_system_keeps_billboards_and_appends_mesh_batch() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = mesh_system(&[
            (SPARK, [0.5, 0.0, 0.2], false),
            (MESH_TEXTURED, [0.0, 0.0, 0.5], true),
        ]);
        assert!(system.has_textured_particles());
        assert!(system.has_mesh_particles());
        let sprites = particle_sprites_for_system(&system, Mat4::IDENTITY, viewport);
        assert_eq!(sprites.len(), 1, "only the billboard particle is a quad");
        assert_eq!(sprites[0].rect[2], 10.0);

        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("billboard particle still takes the textured path");
        assert_eq!(batches.len(), 2, "textured billboard batch, then mesh");
        assert_eq!(batches[0].texture.as_deref(), Some("fx/spark"));
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[0].mesh.indices().len(), 6);
        assert_eq!(batches[1].texture, None, "mesh uses the white fallback");
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
        for vertex in batches[1].mesh.vertices() {
            assert_eq!(vertex.uv, [0.0, 0.0]);
        }
        let expected = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
        for (vertex, [x, y]) in batches[1].mesh.vertices().iter().zip(expected) {
            assert!((vertex.position[0] - x).abs() <= 1.0e-4, "{vertex:?}");
            assert!((vertex.position[1] - y).abs() <= 1.0e-4, "{vertex:?}");
        }
    }

    #[test]
    fn native_mesh_batch_paints_after_textured_trail_batches() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = stepped_mesh_system(&[(MESH_TEXTURED_TRAIL, [0.0, 0.0, 0.0], true)], 3);
        assert!(system.has_mesh_particles());
        assert!(system.has_textured_trails());
        assert!(!system.has_textured_particles());

        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("textured trail batches");
        assert_eq!(batches.len(), 2, "textured trail batch, then mesh");
        assert_eq!(batches[0].texture.as_deref(), Some("fx/trail"));
        assert_eq!(batches[0].mesh.vertices().len(), 3 * 4);
        assert_eq!(batches[1].texture, None);
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
        for vertex in batches[1].mesh.vertices() {
            assert_eq!(vertex.uv, [0.0, 0.0]);
        }
    }

    #[test]
    fn native_mesh_particles_only_reach_the_batch_path_not_legacy_overlay_rects() {
        let viewport = Vec2::new(960.0, 540.0);
        let mut runtime = sample();
        assert!(runtime.particles.is_empty());
        let baseline = overlay_rects(&runtime, viewport, None, false).unwrap();

        runtime.particles = stepped_mesh_system(&[(MESH_TRAIL, [0.0, 0.0, 0.0], true)], 3);
        assert!(runtime.particles.has_mesh_particles());
        // With the batch path active (`skip_particle_sprites = true`) neither
        // the mesh triangles nor the trails may be duplicated in ui_geometry.
        let skipped = overlay_rects(&runtime, viewport, None, true).unwrap();
        assert_eq!(skipped, baseline);
        // Without the batch path the legacy overlay still contributes only
        // the trail quads (mesh particles never become billboard quads).
        let vp = compute_view_projection_for(runtime.shaken_view().as_ref(), viewport).unwrap();
        let legacy_trails = particle_trail_quads(&runtime.particles.trail_strips(), vp, viewport);
        assert_eq!(legacy_trails.len(), 3);
        let legacy = overlay_rects(&runtime, viewport, None, false).unwrap();
        assert_eq!(legacy.len(), baseline.len() + legacy_trails.len());
    }

    /// One-burst mesh emitters with the standard 10 px triangle and non-trivial
    /// per-vertex template UVs.
    fn uv_mesh_system(emitters: &[(&str, [f32; 3])]) -> voxy_gameplay::ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (json, translation) in emitters {
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::from_array(*translation),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, emitter).unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::ParticleMeshRenderer3D {
                        vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
                        triangles: vec![[0, 1, 2]],
                        uvs: Some(vec![[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]]),
                    },
                )
                .unwrap();
        }
        voxy_gameplay::ParticleSystem::build(&scene, 16).unwrap()
    }

    #[test]
    fn native_textured_mesh_batches_coalesce_by_texture_and_retain_template_uvs() {
        let viewport = Vec2::new(100.0, 100.0);
        let fx_a = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,"size":1.0,
            "initial_burst":1,"texture":"fx/a"}"#;
        let fx_b = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,"size":1.0,
            "initial_burst":1,"texture":"fx/b"}"#;
        // Far -> near: fx/a (x = 0.5 -> 75 px), fx/b (x = 0 -> 50 px), fx/a
        // (x = -0.5 -> 25 px). The fx/a runs are not adjacent.
        let system = uv_mesh_system(&[
            (fx_a, [-0.5, 0.0, 0.2]),
            (fx_b, [0.0, 0.0, 0.5]),
            (fx_a, [0.5, 0.0, 0.8]),
        ]);
        assert!(system.has_mesh_particles());
        assert!(
            !system.has_textured_particles(),
            "textured mesh particles do not enter the billboard path"
        );
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .expect("textured mesh system produces batches");
        assert_eq!(batches.len(), 3);
        assert_eq!(
            batches
                .iter()
                .map(|batch| batch.texture.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("fx/a"), Some("fx/b"), Some("fx/a")]
        );
        for (batch, center_x) in batches.iter().zip([75.0, 50.0, 25.0]) {
            assert_eq!(batch.mesh.vertices().len(), 3);
            assert_eq!(batch.mesh.indices(), &[0, 1, 2]);
            assert!((batch.mesh.vertices()[0].position[0] - center_x).abs() < 1.0e-4);
            for (vertex, uv) in
                batch
                    .mesh
                    .vertices()
                    .iter()
                    .zip([[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]])
            {
                assert_eq!(vertex.uv, uv);
            }
        }
        assert_eq!(
            ui_images::particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/a".to_owned(), "fx/b".to_owned()]
        );
    }

    #[test]
    fn native_textured_mesh_ignores_sheet_and_missing_key_keeps_uvs_for_fallback() {
        let viewport = Vec2::new(100.0, 100.0);
        let sheeted = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,"size":1.0,
            "initial_burst":1,"texture":"fx/sheet",
            "texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4}}"#;
        let missing = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,"size":1.0,
            "initial_burst":1,"texture":"fx/missing"}"#;
        let system = uv_mesh_system(&[(sheeted, [0.0, 0.0, 0.5])]);
        assert_ne!(system.sprite_frame(0).unwrap(), [0.0, 0.0, 1.0, 1.0]);
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/sheet"));
        assert_eq!(
            uv_range(batches[0].mesh.vertices()),
            [0.25, 0.5, 0.75, 0.75],
            "a billboard sheet frame does not replace the template UVs"
        );
        assert_eq!(batches[0].mesh.vertices()[0].uv, [0.25, 0.5]);

        // Missing key: the batch keeps the key and template UVs; the shared
        // texture cache resolves an unknown key to the white fallback (see
        // `ui_images::tests::missing_particle_texture_keys_stay_on_the_white_fallback`).
        let system = uv_mesh_system(&[(missing, [0.0, 0.0, 0.5])]);
        assert!(ui_images::particle_texture_keys(&system).contains("fx/missing"));
        let batches = particle_quad_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/missing"));
        assert_eq!(batches[0].mesh.vertices()[0].uv, [0.25, 0.5]);
        assert_eq!(
            batches[0].mesh.vertices()[0].color,
            voxy_gameplay::ParticleEmitter3D::default().color
        );
    }
}
