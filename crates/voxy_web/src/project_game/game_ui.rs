//! Bounded UI and scene-switch state. GPU resources are rebuilt after device loss.
use super::{Gpu, error};
use glam::{Mat4, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use voxy_assets::{AssetId, AssetLocations, ResourcePackage};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES, MAX_DECAL_TEXTURES, SceneFonts,
    SceneUiRuntime, TextCaretLayout, UiActionEvent, UiActionHandlers, UiCaretOverlay,
    UiTooltipView, element_overlay_rects, hud_focus_rects, load_scene_fonts,
    prepare_ui_text_at_cursor, resolve_all_scene_ui_localized_image_keys,
};
use voxy_player::{
    parse_scene_load_action, register_builtin_ui_handlers, replay::Key, scene_input,
};
use voxy_presentation::{
    Cached, HudImages, HudText, TextLayer, TexturedMesh, label_glyph_draws, label_layers,
    ui_image_batches,
};
use voxy_render::{
    ImageAsset, SceneCamera, SceneDraw, SceneGeometry, SceneTexture, SceneTransform,
    upload_ui_rects,
};
use voxy_scene::{SceneGraph, SceneSimulation};
use wasm_bindgen::JsValue;

mod keyboard;

const UI_IMAGE_SCHEMA: &str = "game.ui-image.v1";
const UI_SPRITE_SCHEMA: &str = "game.ui-sprite.v1";
const VIDEO_PLAYER_SCHEMA: &str = "game.video-player.v1";

/// Collect every authored UI image key (and every named sprite-atlas texture
/// key), including elements that are hidden by active state, closed dropdowns
/// or inactive tab pages, plus every frame key of an authored image-sequence
/// video player and the texture of an authored sprite-sheet video player, by
/// encoding registered components through the same codec registry used to load
/// the scene.
fn ui_texture_keys(graph: &SceneGraph) -> Result<(BTreeSet<String>, BTreeSet<String>), JsValue> {
    let registry = super::project_registry()?;
    let mut images = BTreeSet::new();
    let mut frames = BTreeSet::new();
    for (node, _, _) in graph.nodes() {
        let components = registry
            .capture_registered_components(graph, node)
            .map_err(super::document_error)?;
        if let Some(component) = components.get(UI_IMAGE_SCHEMA)
            && let Some(texture) = component.get("texture").and_then(serde_json::Value::as_str)
        {
            images.insert(texture.to_owned());
        }
        if let Some(component) = components.get(UI_SPRITE_SCHEMA)
            && let Some(texture) = component.get("texture").and_then(serde_json::Value::as_str)
        {
            images.insert(texture.to_owned());
        }
        if let Some(component) = components.get(VIDEO_PLAYER_SCHEMA) {
            // A sheet takes precedence over the legacy frame list: preload its
            // atlas key and ignore any stale retained `frames` entries.
            if let Some(texture) = component
                .get("sheet")
                .and_then(|sheet| sheet.get("texture"))
                .and_then(serde_json::Value::as_str)
            {
                frames.insert(texture.to_owned());
            } else if let Some(frame_keys) = component
                .get("frames")
                .and_then(serde_json::Value::as_array)
            {
                for frame in frame_keys.iter().filter_map(serde_json::Value::as_str) {
                    frames.insert(frame.to_owned());
                }
            }
        }
    }
    // Localized UI image textures come from the active asset table and
    // selected locale; include them even for hidden elements because the
    // snapshot only carries visible owners.
    images.extend(resolve_all_scene_ui_localized_image_keys(graph).map_err(error)?);
    Ok((images, frames))
}

/// Decode the project UI image assets and particle billboard/trail texture keys
/// once for a loaded scene. Particle keys share the UI image asset table,
/// decode limits and budgets: authored emitter and trail textures are preloaded
/// before their first spawn (including hidden emitters), and the live system
/// adds retired emitters that still own particles. The packaged project is
/// immutable, so
/// this follows the web decal table: missing, undecodable or over-limit images
/// stay absent and draw with the white fallback, while count and RGBA8
/// mip-chain byte budgets are enforced across UI images, video frames and
/// particle textures.
fn load_ui_image_assets(
    package: &ResourcePackage,
    assets: &AssetLocations,
    graph: &SceneGraph,
    particles: &voxy_gameplay::ParticleSystem,
) -> Result<BTreeMap<String, ImageAsset>, JsValue> {
    let (mut keys, frames) = ui_texture_keys(graph)?;
    keys.extend(voxy_presentation::particle_preload_keys(graph, particles));
    if keys.len() > MAX_DECAL_TEXTURES {
        return Err(error("UI image texture count budget exceeded"));
    }
    // A video frame sequence shows one game.ui-image.v1 texture at a time, so
    // its preloaded frame keys are not limited by the simultaneous static UI
    // image count. They still share the decoded RGBA8 byte budget below.
    keys.extend(frames);
    let mut images = BTreeMap::new();
    let mut decoded_bytes = 0_u64;
    for key in keys {
        let Some(source) = assets.source(&AssetId(key.clone())) else {
            continue;
        };
        let Ok(raw) = package.read(&source.observation_id(), MAX_DECAL_TEXTURE_SOURCE_BYTES) else {
            continue;
        };
        let Ok(image) = ImageAsset::decode(&raw, voxy_presentation::overlay_image_limits()) else {
            continue;
        };
        decoded_bytes = voxy_presentation::charge_image_bytes(
            decoded_bytes,
            voxy_presentation::image_mip_chain_bytes(image.width(), image.height()),
            MAX_DECAL_TEXTURE_PIXEL_BYTES,
        )
        .map_err(error)?;
        images.insert(key, image);
    }
    Ok(images)
}

/// One uploaded particle overlay batch: logical texture key plus geometry.
///
/// `texture: None` covers trails, untextured billboards, the legacy untextured
/// mesh and untextured mesh-particle runs; it paints through the white
/// fallback. `Some(key)` resolves through the shared UI image texture cache in
/// [`Display::append`]; missing or undecodable keys also fall back to white
/// with the quad's or template UVs and tint retained.
#[derive(Debug)]
pub(super) struct ParticleDraw {
    pub(super) texture: Option<String>,
    pub(super) geometry: SceneGeometry,
}

/// Builds and uploads the screen-space particle overlay for one frame: trail
/// ribbons first, then texture-coalesced billboards in the shared per-particle
/// painter order (`by_distance` far-to-near by default; `sort_mode` and
/// `sorting_fudge` come from each emitter's `ParticleRenderer3D`), then the
/// projected mesh-particle triangles as texture-coalesced batches last (a
/// contiguous same-key run per mesh texture; untextured runs keep
/// `texture: None` and `uv = [0, 0]`), or the legacy single untextured mesh
/// when no live particle is textured and no mesh template is authored. Mesh
/// particles never become billboards; a textured mesh particle carries its
/// per-vertex template UVs (emitter `texture` key, template UVs take precedence
/// over any `texture_sheet` frame) and a missing key falls back to white with
/// those UVs and tint retained.
/// Uses the resolved scene camera before the opaque-depth fit (matching the
/// native/editor billboard and mesh path) and the same logical-pixel viewport
/// as the HUD. An empty or fully culled system returns no draws so
/// particle-free scenes never upload overlay geometry or add a draw.
pub(super) fn particle_overlay(
    gpu: Gpu<'_>,
    particles: &voxy_gameplay::ParticleSystem,
    camera: Option<SceneCamera>,
    viewport: Vec2,
) -> Result<Vec<ParticleDraw>, JsValue> {
    if particles.is_empty() {
        return Ok(Vec::new());
    }
    let Some(view_projection) = camera
        .map(SceneCamera::view_projection)
        .transpose()
        .map_err(error)?
    else {
        return Ok(Vec::new());
    };
    let trails = particles.trail_strips();
    let batches =
        voxy_presentation::particle_batches(particles, &trails, view_projection, viewport)
            .map_err(error)?;
    let mut draws = Vec::with_capacity(batches.len());
    for batch in batches {
        let geometry = gpu
            .renderer
            .upload_mesh(gpu.device, &batch.mesh)
            .map_err(error)?;
        draws.push(ParticleDraw {
            texture: batch.texture,
            geometry,
        });
    }
    Ok(draws)
}

/// Publish exact glyph caret boundaries for a pointer press on an editable
/// web UI field, using the same `snapshot_with_text` and focused-cursor
/// prepared text/font path as the renderer, so clicks and the displayed
/// scrolled window agree. Returns `None` for non-text targets or fields whose
/// text cannot be prepared, in which case the runtime keeps its bidi-aware
/// logical fallback.
fn click_caret_layout(
    ui: &SceneUiRuntime,
    fonts: &SceneFonts,
    position: [f32; 2],
) -> Option<(voxy_scene::NodeId, TextCaretLayout)> {
    let (owner, enabled) = ui.pointer_target(position)?;
    if !enabled {
        return None;
    }
    let snapshot = ui.snapshot_with_text()?;
    let element = snapshot
        .elements
        .iter()
        .find(|element| element.owner == owner)?;
    element.text_input.as_ref()?;
    let runs = prepare_ui_text_at_cursor(
        &snapshot,
        |id| fonts.get(id),
        ui.focused_text_display_cursor(),
    )
    .ok()?;
    scene_input::caret_layout_from_prepared(ui, position, &runs)
}

#[derive(Debug)]
pub(super) struct Interface {
    pub(super) ui: SceneUiRuntime,
    handlers: UiActionHandlers,
    pub(super) activation: u8,
    pub(super) pending: Option<String>,
    fonts: SceneFonts,
    image_assets: BTreeMap<String, ImageAsset>,
    pub(super) viewport: [f32; 2],
    pub(super) touch_buttons: bool,
}

impl Interface {
    pub(super) fn new(
        package: &ResourcePackage,
        assets: &AssetLocations,
        graph: &SceneGraph,
        particles: &voxy_gameplay::ParticleSystem,
    ) -> Result<Self, JsValue> {
        let fonts =
            load_scene_fonts(assets, graph, |id, limit| package.read(id, limit)).map_err(error)?;
        let mut handlers = UiActionHandlers::new(graph, 128, 128, 128);
        register_builtin_ui_handlers(&mut handlers).map_err(error)?;
        let viewport = [1280., 720.];
        let mut ui = SceneUiRuntime::new(128);
        ui.refresh(graph, viewport).map_err(error)?;
        let image_assets = load_ui_image_assets(package, assets, graph, particles)?;
        Ok(Self {
            ui,
            handlers,
            activation: 0,
            pending: None,
            fonts,
            image_assets,
            viewport,
            touch_buttons: false,
        })
    }

    fn action(&mut self, graph: &SceneGraph, event: Option<UiActionEvent>) -> Result<(), JsValue> {
        if let Some(event) = event {
            if let Some(target) = parse_scene_load_action(&event.action) {
                self.pending = Some(target.to_owned());
            } else {
                self.handlers.enqueue(graph, event).map_err(error)?;
            }
        }
        Ok(())
    }

    pub(super) fn click(
        &mut self,
        graph: &mut SceneGraph,
        position: [f32; 2],
    ) -> Result<bool, JsValue> {
        self.ui.refresh(graph, self.viewport).map_err(error)?;
        let caret = click_caret_layout(&self.ui, &self.fonts, position);
        let (consumed, action) =
            scene_input::click_with_caret(&mut self.ui, graph, position, self.viewport, caret)
                .map_err(error)?;
        self.action(graph, action)?;
        Ok(consumed)
    }

    /// Updates pointer hover (or an active slider/scrollbar drag) from a
    /// viewport-local position without activating a control.
    ///
    /// While a primary press is outstanding this also applies the pointer delta
    /// to an active `UiScroll` drag (and a dragged scrollbar thumb), mirroring
    /// the native player's `ui_drag_at` path. Plain hover moves keep the cheap
    /// router-only path; the accepted layout is refreshed each presented frame
    /// and button hover targets resolve against it.
    pub(super) fn pointer_move(
        &mut self,
        graph: &mut SceneGraph,
        position: [f32; 2],
    ) -> Result<bool, JsValue> {
        if self.ui.scrollbar_dragging() {
            self.ui.refresh(graph, self.viewport).map_err(error)?;
            return self.ui.drag_scrollbar(graph, position).map_err(error);
        }
        if !self.ui.pointer_held() {
            return Ok(self.ui.pointer_move(Some(position)));
        }
        self.ui.refresh(graph, self.viewport).map_err(error)?;
        self.ui.pointer_move(Some(position));
        self.ui.drag_scroll(graph).map_err(error)
    }

    /// Drops pointer hover after the pointer leaves the canvas. An outstanding
    /// press is cancelled separately by [`Self::pointer_cancel`].
    pub(super) fn pointer_leave(&mut self) {
        self.ui.pointer_move(None);
    }

    /// Begins a primary pointer press at a viewport-local position without
    /// activating a control yet.
    ///
    /// Mirrors the press half of [`Self::click`]: refresh the accepted layout,
    /// publish exact text caret metrics, move the runtime pointer and press.
    /// The matching [`Self::pointer_up`] completes release and activation;
    /// pointer leave or focus loss uses [`Self::pointer_cancel`] instead.
    pub(super) fn pointer_down(
        &mut self,
        graph: &mut SceneGraph,
        position: [f32; 2],
        shift: bool,
    ) -> Result<bool, JsValue> {
        self.ui.refresh(graph, self.viewport).map_err(error)?;
        if self.ui.begin_scrollbar_drag(graph, position) {
            return Ok(true);
        }
        if self
            .ui
            .scrollbar_track_click(graph, position)
            .map_err(error)?
        {
            return Ok(true);
        }
        if let Some((owner, layout)) = click_caret_layout(&self.ui, &self.fonts, position) {
            self.ui.set_text_caret_layout(owner, layout);
        }
        self.ui.pointer_move(Some(position));
        self.ui.pointer_press_with_shift(shift).map_err(error)
    }

    /// Completes the primary pointer press started by [`Self::pointer_down`].
    ///
    /// Mirrors the release half of [`Self::click`]: refresh the accepted
    /// layout, move the pointer to the release position and release it (a
    /// release over a different target is not a click). Dropdown selection and
    /// the pending control/action event are then resolved exactly like a
    /// synchronous click. A release without an outstanding press is a no-op so
    /// duplicate or stale browser events cannot activate a control.
    pub(super) fn pointer_up(
        &mut self,
        graph: &mut SceneGraph,
        position: [f32; 2],
    ) -> Result<bool, JsValue> {
        self.ui.refresh(graph, self.viewport).map_err(error)?;
        // End a scrollbar thumb drag before releasing; the native player's
        // release path does the same, and the press was consumed by the
        // scrollbar (not by a clickable control).
        self.ui.end_scrollbar_drag();
        self.ui.pointer_move(Some(position));
        if !self.ui.pointer_held() {
            return Ok(false);
        }
        let (mut consumed, mut action) = self.ui.pointer_release();
        if self
            .ui
            .click_dropdown(graph, self.viewport, position)
            .map_err(error)?
        {
            consumed = true;
        }
        if action.is_none()
            && let Some(control) = self.ui.take_control_event()
            && let Some(value) = control.action
        {
            action = Some(UiActionEvent {
                owner: control.owner,
                action: value,
            });
        }
        self.action(graph, action)?;
        Ok(consumed)
    }

    /// Scrolls the topmost `UiScroll` container under `position` by `delta`
    /// viewport (backing-store) pixels, positive revealing content right/down,
    /// and cancels scroll inertia. Mirrors the native player's `scroll_ui_at`:
    /// refresh the accepted hit-test layout first, then `scroll_at`.
    pub(super) fn wheel(
        &mut self,
        graph: &mut SceneGraph,
        position: [f32; 2],
        delta: [f32; 2],
    ) -> Result<bool, JsValue> {
        self.ui.refresh(graph, self.viewport).map_err(error)?;
        self.ui.scroll_at(graph, position, delta).map_err(error)
    }

    /// Cancels an outstanding press without activating or changing a control
    /// value, and drops hover/pointer capture (native focus-loss and
    /// pointer-leave cancellation path).
    pub(super) fn pointer_cancel(&mut self) {
        self.ui.cancel();
    }

    pub(super) fn key(
        &mut self,
        graph: &SceneGraph,
        code: &str,
        pressed: bool,
        reverse: bool,
    ) -> Result<bool, JsValue> {
        let code = match code {
            "Enter" => Key::Enter,
            "Space" => Key::Space,
            "Tab" => Key::Tab,
            "ArrowLeft" => Key::ArrowLeft,
            "ArrowRight" => Key::ArrowRight,
            "ArrowUp" => Key::ArrowUp,
            "ArrowDown" => Key::ArrowDown,
            _ => return Ok(false),
        };
        let (consumed, action) = scene_input::key(
            &mut self.ui,
            &mut self.activation,
            graph,
            self.viewport,
            scene_input::KeyEdge {
                code,
                pressed,
                reverse,
                repeat: false,
            },
        )
        .map_err(error)?;
        self.action(graph, action)?;
        Ok(consumed)
    }

    pub(super) fn blur(&mut self) {
        self.activation = 0;
        // Match the native host's focus loss: release pointer/keyboard presses
        // without activating, clear captures and drop hover.
        self.ui.cancel();
    }

    pub(super) fn dispatch(
        &mut self,
        graph: &SceneGraph,
        simulation: &mut SceneSimulation,
    ) -> Result<(), JsValue> {
        for result in self
            .handlers
            .dispatch(graph, simulation.commands())
            .map_err(error)?
        {
            result.map_err(error)?;
        }
        Ok(())
    }
}

#[derive(Debug)]
struct UiImageDraw {
    texture: Option<String>,
    geometry: SceneGeometry,
}

/// Logical size and painter-ordered solid rectangles of the uploaded panels.
type PanelRects = (Vec2, Vec<([f32; 4], [f32; 4])>);

/// Labels and the caret geometry shaped together with them.
#[derive(Debug)]
struct Labels {
    layers: Vec<TextLayer>,
    caret: Option<UiCaretOverlay>,
}

/// The uploaded HUD. Each part has its own key, so a moving slider replaces
/// only the panels and a video frame only the images.
#[derive(Debug)]
pub(super) struct Display {
    transform: SceneTransform,
    panels: Cached<PanelRects, Option<SceneGeometry>>,
    images: Cached<HudImages, Vec<UiImageDraw>>,
    image_textures: BTreeMap<String, Rc<SceneTexture>>,
    labels: Cached<HudText, Labels>,
    tooltip: Cached<(Vec2, UiTooltipView), Vec<TextLayer>>,
    last_transition_time: Option<f64>,
}

impl Display {
    pub(super) fn new(gpu: Gpu<'_>) -> Result<Self, JsValue> {
        Ok(Self {
            transform: gpu
                .renderer
                .create_transform(gpu.device, Mat4::IDENTITY)
                .map_err(error)?,
            panels: Cached::default(),
            images: Cached::default(),
            image_textures: BTreeMap::new(),
            labels: Cached::default(),
            tooltip: Cached::default(),
            last_transition_time: None,
        })
    }

    /// Clamped elapsed browser-clock seconds since the previous presented
    /// frame (0 on the first frame, at most 0.25 s after a stalled tab). The
    /// same delta feeds scroll inertia, hover/tooltip timers and button
    /// transition fades.
    fn frame_dt(&mut self) -> f32 {
        let now = js_sys::Date::now();
        let dt = self
            .last_transition_time
            .map_or(0.0, |last| ((now - last) / 1000.0).clamp(0.0, 0.25));
        self.last_transition_time = Some(now);
        dt as f32
    }

    /// Uploads one decoded UI/particle image asset the first time its logical
    /// key is drawn into the shared texture cache. Missing or undecodable
    /// assets stay absent, so callers select the white fallback instead of
    /// retrying the decode every frame.
    fn ensure_image_texture(
        &mut self,
        gpu: Gpu<'_>,
        interface: &Interface,
        key: &str,
    ) -> Result<(), JsValue> {
        if self.image_textures.contains_key(key) {
            return Ok(());
        }
        let Some(asset) = interface.image_assets.get(key) else {
            return Ok(());
        };
        let texture = gpu
            .renderer
            .upload_image_mips(
                gpu.device,
                gpu.queue,
                &asset.mip_chain(),
                voxy_presentation::overlay_image_sampling(),
            )
            .map_err(error)?;
        self.image_textures.insert(key.to_owned(), Rc::new(texture));
        Ok(())
    }

    pub(super) fn update(
        &mut self,
        gpu: Gpu<'_>,
        interface: &mut Interface,
        graph: &mut SceneGraph,
        viewport: Vec2,
        particles: &voxy_gameplay::ParticleSystem,
    ) -> Result<(), JsValue> {
        interface.viewport = viewport.to_array();
        let dt = self.frame_dt();
        interface
            .ui
            .advance_scroll_inertia(graph, dt)
            .map_err(error)?;
        interface
            .ui
            .refresh(graph, interface.viewport)
            .map_err(error)?;
        // Advance hover time and button-transition fades against the freshly
        // accepted layout, then resolve a delayed tooltip. `update_hover`
        // calls `advance_transitions` internally, so transitions are advanced
        // exactly once per presented frame.
        interface.ui.update_hover(graph, dt).map_err(error)?;
        // Particle billboard textures share the UI image asset table and lazily
        // populate the same GPU texture cache as visible UI images. Upload them
        // before the no-snapshot early return: particle-only scenes have no HUD
        // snapshot but still need their atlas textures.
        for key in particles.particle_texture_keys() {
            self.ensure_image_texture(gpu, interface, key)?;
        }
        let (Some(snapshot), Some(with_text)) =
            (interface.ui.snapshot(), interface.ui.snapshot_with_text())
        else {
            self.panels.clear();
            self.images.clear();
            self.labels.clear();
            self.tooltip.clear();
            return Ok(());
        };
        let cursor = interface.ui.focused_text_display_cursor();
        let mut text = HudText::new(with_text, cursor, viewport);
        if interface.touch_buttons {
            text.snapshot.apply_input_hints_with_extras(
                graph,
                interface.ui.localized_extras(),
                voxy_gameplay::UiHintSource::TouchButtons,
            );
        }
        self.labels
            .update(text, |text| upload_ui_text_labels(gpu, interface, text))?;
        let mut rects = Vec::new();
        for element in &snapshot.elements {
            let control = element.control.zip(element.control_state);
            rects.extend(element_overlay_rects(element, control));
        }
        let caret = self.labels.get().and_then(|labels| labels.caret.as_ref());
        rects.extend(hud_focus_rects(snapshot, &interface.ui, caret, graph));
        self.panels.update((viewport, rects), |(viewport, rects)| {
            upload_ui_rects(gpu.renderer, gpu.device, *viewport, rects).map_err(error)
        })?;
        for element in &snapshot.elements {
            if let Some(image) = &element.image {
                self.ensure_image_texture(gpu, interface, &image.texture)?;
            }
        }
        self.images
            .update(HudImages::new(snapshot, viewport), |_| {
                ui_image_batches(snapshot, viewport)
                    .map_err(error)?
                    .into_iter()
                    .map(|TexturedMesh { texture, mesh }| {
                        let geometry =
                            gpu.renderer.upload_mesh(gpu.device, &mesh).map_err(error)?;
                        Ok::<_, JsValue>(UiImageDraw { texture, geometry })
                    })
                    .collect()
            })?;
        match interface.ui.tooltip() {
            Some(tooltip) => self
                .tooltip
                .update((viewport, tooltip.clone()), |(viewport, tooltip)| {
                    upload_ui_tooltip(gpu, interface, tooltip, *viewport)
                }),
            None => {
                self.tooltip.clear();
                Ok(())
            }
        }
    }

    /// Appends this HUD layer in painter order. `particles` are the
    /// screen-space particle batches (trail ribbons first, then billboards,
    /// then texture-coalesced mesh-particle triangle batches last), painted
    /// after panels and before UI images/text to match the native overlay
    /// ordering. Each batch's logical key resolves through the shared UI image
    /// texture cache; `None` (trails, untextured billboards, untextured mesh
    /// runs, legacy mesh) and missing/undecodable keys use the white fallback
    /// texture with the batch UVs and tint retained.
    pub(super) fn append<'a>(
        &'a self,
        white: &'a SceneTexture,
        particles: &'a [ParticleDraw],
        draws: &mut Vec<SceneDraw<'a>>,
    ) {
        if let Some(Some(panels)) = self.panels.get() {
            draws.push(SceneDraw {
                geometry: panels,
                texture: white,
                transform: &self.transform,
                overlay: true,
            });
        }
        for particle in particles {
            let texture = particle
                .texture
                .as_deref()
                .and_then(|key| self.image_textures.get(key))
                .map_or(white, Rc::as_ref);
            draws.push(SceneDraw {
                geometry: &particle.geometry,
                texture,
                transform: &self.transform,
                overlay: true,
            });
        }
        for image in self.images.get().into_iter().flatten() {
            let texture = image
                .texture
                .as_deref()
                .and_then(|key| self.image_textures.get(key))
                .map_or(white, Rc::as_ref);
            draws.push(SceneDraw {
                geometry: &image.geometry,
                texture,
                transform: &self.transform,
                overlay: true,
            });
        }
        // The hover tooltip is a separate overlay painted above the HUD text,
        // matching the native player's tooltip ordering.
        let labels = self.labels.get().map(|labels| &labels.layers);
        for layer in labels.into_iter().chain(self.tooltip.get()).flatten() {
            match layer {
                TextLayer::Glyphs(label) => draws.push(SceneDraw {
                    geometry: &label.geometry,
                    texture: &label.texture,
                    transform: &self.transform,
                    overlay: true,
                }),
                TextLayer::Quads(geometry) => draws.push(SceneDraw {
                    geometry,
                    texture: white,
                    transform: &self.transform,
                    overlay: true,
                }),
            }
        }
    }
}

/// Shapes and uploads every visible label pass: shadow, four outline neighbours, then the main glyphs
/// (main-pass rich-text colour + faux-bold copies), clipped and coloured like
/// the main text. Underline/strikethrough quads follow their label's main pass,
/// before the next label.
fn upload_ui_text_labels(
    gpu: Gpu<'_>,
    interface: &Interface,
    text: &HudText,
) -> Result<Labels, JsValue> {
    let prepared =
        prepare_ui_text_at_cursor(&text.snapshot, |id| interface.fonts.get(id), text.cursor)
            .map_err(error)?;
    let mut layers = Vec::new();
    let mut bytes = 32 * 1024 * 1024_usize;
    for label in &prepared {
        let element = text
            .snapshot
            .elements
            .iter()
            .find(|element| element.owner == label.owner)
            .ok_or_else(|| error("stale UI text owner"))?;
        // The whole atlas is uploaded once per shadow, outline and main pass.
        let label_bytes = label.run.atlas().alpha().len() * 4 * element.text_effect_passes().len();
        bytes = bytes
            .checked_sub(label_bytes)
            .ok_or_else(|| error("browser UI texture budget exceeded"))?;
        layers.extend(
            label_layers(
                gpu.renderer,
                gpu.device,
                gpu.queue,
                label,
                element,
                text.viewport,
            )
            .map_err(error)?,
        );
    }
    let caret = text
        .cursor
        .and_then(|(owner, _)| prepared.iter().find(|label| label.owner == owner))
        .map(UiCaretOverlay::new);
    Ok(Labels { layers, caret })
}

/// Shapes and uploads the hover tooltip as a painter-top overlay: its
/// high-contrast plate first, then the text passes prepared by
/// [`UiTooltipView::prepare`]. The tooltip view comes from
/// `SceneUiRuntime::update_hover` and is not part of the accepted snapshot, so
/// it is uploaded and cached separately and appears, changes and disappears
/// with the hover timer.
fn upload_ui_tooltip(
    gpu: Gpu<'_>,
    interface: &Interface,
    tooltip: &UiTooltipView,
    viewport: Vec2,
) -> Result<Vec<TextLayer>, JsValue> {
    let Some(font) = interface.fonts.get(&tooltip.font) else {
        return Ok(Vec::new());
    };
    let Some((snapshot, label)) = tooltip.prepare(viewport.to_array(), font).map_err(error)? else {
        return Ok(Vec::new());
    };
    let Some(element) = snapshot.elements.first() else {
        return Ok(Vec::new());
    };
    let mut layers = Vec::new();
    if let Some(plate) = upload_ui_rects(
        gpu.renderer,
        gpu.device,
        viewport,
        &[(element.rect, element.descriptor.color)],
    )
    .map_err(error)?
    {
        layers.push(TextLayer::Quads(plate));
    }
    layers.extend(
        label_glyph_draws(
            gpu.renderer,
            gpu.device,
            gpu.queue,
            &label,
            element,
            viewport,
        )
        .map_err(error)?
        .into_iter()
        .map(TextLayer::Glyphs),
    );
    Ok(layers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{UiElement, extract_scene_ui};
    use voxy_scene::{SceneGraph, Transform};

    #[test]
    fn browser_video_preload_collects_sheet_texture_even_when_authored_image_differs()
    -> Result<(), String> {
        let mut scene = SceneGraph::new(3);
        let sheet_owner = scene
            .spawn(None, Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                sheet_owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                sheet_owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .map_err(|error| error.to_string())?;
        let sheet_video: voxy_gameplay::VideoPlayerElement =
            serde_json::from_value(serde_json::json!({
                "frames_per_second": 12.0,
                "frames": ["ui/stale-frame"],
                "sheet": {"texture": "ui/atlas", "columns": 4, "rows": 2, "frame_count": 7}
            }))
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(sheet_owner, sheet_video)
            .map_err(|error| error.to_string())?;

        let frames_owner = scene
            .spawn(None, Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                frames_owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                frames_owner,
                voxy_gameplay::UiImage {
                    texture: "ui/legacy-base".into(),
                    ..Default::default()
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                frames_owner,
                voxy_gameplay::VideoPlayerElement {
                    frames: vec!["ui/legacy0".into(), "ui/legacy1".into()],
                    frames_per_second: 8.0,
                    playback_speed: 1.0,
                    time_update_mode: voxy_gameplay::VideoTimeUpdateMode::GameTime,
                    render_mode: voxy_gameplay::VideoRenderMode::ApiOnly,
                    time_reference: voxy_gameplay::VideoTimeReference::Freerun,
                    wait_for_first_frame: false,
                    skip_on_drop: true,
                    audio_output_mode: voxy_gameplay::VideoAudioOutputMode::None,
                    audio_track_count: 0,
                    controlled_audio_track_count: 0,
                    controlled_audio_tracks: Vec::new(),
                    mute: false,
                    volume: 1.0,
                    looping: true,
                    autoplay: false,
                    start_frame: 0,
                    aspect_ratio: voxy_gameplay::VideoAspectRatio::NoScaling,
                    source_size: None,
                    name: None,
                    sheet: None,
                },
            )
            .map_err(|error| error.to_string())?;

        let (images, frames) =
            ui_texture_keys(&scene).map_err(|_| "ui_texture_keys failed".to_owned())?;
        assert!(images.contains("ui/authored"));
        assert!(images.contains("ui/legacy-base"));
        assert!(!images.contains("ui/atlas"));
        assert!(frames.contains("ui/atlas"));
        assert!(frames.contains("ui/legacy0"));
        assert!(frames.contains("ui/legacy1"));
        assert!(!frames.contains("ui/stale-frame"));
        assert!(!frames.contains("ui/authored"));
        assert!(!frames.contains("ui/legacy-base"));
        Ok(())
    }

    /// 3-frame 2x2 GIF: solid red, green, blue, 5 cs per frame. Its auto grid
    /// is columns = ceil(sqrt(3)) = 2, rows = ceil(3 / 2) = 2 -> 4x4 atlas.
    fn gif_clip() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &[]).unwrap();
            for color in [[255_u8, 0, 0], [0, 255, 0], [0, 0, 255]] {
                let mut pixels = [color[0], color[1], color[2], 255].repeat(4);
                let mut frame = gif::Frame::from_rgba(2, 2, &mut pixels);
                frame.delay = 5;
                encoder.write_frame(&frame).unwrap();
            }
        }
        bytes
    }

    #[test]
    fn browser_video_sheet_samples_a_decoded_gif_atlas() -> Result<(), String> {
        let atlas = ImageAsset::decode(&gif_clip(), voxy_presentation::overlay_image_limits())
            .map_err(|error| error.to_string())?;
        let info = atlas.gif().expect("GIF atlas metadata").clone();
        assert_eq!((atlas.width(), atlas.height()), (4, 4));
        assert_eq!((info.frame_count, info.columns, info.rows), (3, 2, 2));
        assert_eq!((info.frame_width, info.frame_height), (2, 2));
        assert_eq!(info.delays_cs, vec![5, 5, 5]);
        assert_eq!(info.average_frames_per_second(), Some(20.0));

        let mut scene = SceneGraph::new(2);
        let owner = scene
            .spawn(None, Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.5; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .map_err(|error| error.to_string())?;
        let video: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames_per_second": 20.0,
            "autoplay": true,
            "aspect_ratio": "fit_inside",
            "source_size": [info.frame_width as f32, info.frame_height as f32],
            "sheet": {
                "texture": "ui/clip.gif",
                "columns": info.columns,
                "rows": info.rows,
                "frame_count": info.frame_count,
            }
        }))
        .map_err(|error| error.to_string())?;
        scene
            .insert_component(owner, video)
            .map_err(|error| error.to_string())?;
        // The sheet texture is preloaded through the video frame-key set, not
        // the static UI image set.
        let (images, frames) =
            ui_texture_keys(&scene).map_err(|_| "ui_texture_keys failed".to_owned())?;
        assert!(images.contains("ui/authored"));
        assert!(!images.contains("ui/clip.gif"));
        assert!(frames.contains("ui/clip.gif"));
        let mut video =
            voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4).map_err(|e| e.to_string())?;
        video
            .step(&mut scene, 0.05)
            .map_err(|error| error.to_string())?;
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2])
            .map_err(|error| error.to_string())?;
        let snapshot = ui.snapshot().unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/clip.gif");
        assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
        assert_eq!(image.source_size, Some([2.0, 2.0]));
        // Sampling the atlas at the centre of the UV-selected cell picks
        // frame 1, which is solid green.
        let x = (((image.uv_min[0] + image.uv_max[0]) * 0.5 * atlas.width() as f32) as u32)
            .min(atlas.width() - 1);
        let y = (((image.uv_min[1] + image.uv_max[1]) * 0.5 * atlas.height() as f32) as u32)
            .min(atlas.height() - 1);
        let offset = ((y * atlas.width() + x) * 4) as usize;
        assert_eq!(&atlas.rgba()[offset..offset + 4], &[0, 255, 0, 255]);
        Ok(())
    }
}
