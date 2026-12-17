//! Keep only the last successful HUD submission. A full comparison also covers
//! font choice, live edits, clipping, alignment, colors, focus and tooltip state.
//! Scene changes discard both entries before any new fonts or owners are used.
use super::*;

use voxy_gameplay::{SceneUiSnapshot, UiTooltipView};
use voxy_render::{UiQuad, upload_ui_quads, upload_ui_rects};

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
            cursor: runtime.ui.focused_text_cursor(),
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
        let batch = (
            viewport,
            overlay_rects(runtime, viewport, self.ui_cache.caret.as_ref())?,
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
        let Some(snapshot) = snapshot else {
            self.ui_image_textures = ui_images::UiImageTextures::default();
            self.ui_cache.images = None;
            return Ok(());
        };
        self.ui_image_textures.refresh(
            &self.renderer,
            device,
            queue,
            &runtime.project,
            snapshot,
        )?;
        if self
            .ui_cache
            .images
            .as_ref()
            .is_some_and(|(cached_viewport, cached, _)| {
                *cached_viewport == viewport && cached == snapshot
            })
        {
            return Ok(());
        }
        let images = ui_images::upload_ui_images(&self.renderer, device, snapshot, viewport)?;
        self.ui_cache.images = Some((viewport, snapshot.clone(), images));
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
        let mut draws = Vec::new();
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
                if let Some(draw) =
                    build_ui_text_draw(&self.renderer, device, queue, label, element, viewport)?
                {
                    draws.push(draw);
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
        let trails = runtime.particles.trail_strips();
        // Trails use the same logical-pixel overlay and painter order as the
        // particle sprites; drawing them first keeps them behind the heads.
        rects.extend(particle_trail_quads(&trails, vp, viewport));
        rects.extend(particle_sprites(
            runtime.particles.particles(),
            vp,
            viewport,
        ));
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
                ui.focused_text_cursor(),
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
            (
                Arc::clone(&gfx.ui_geometry.as_ref().unwrap().vertices),
                Arc::clone(&gfx.ui_text_draws[0].geometry.vertices),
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
}
