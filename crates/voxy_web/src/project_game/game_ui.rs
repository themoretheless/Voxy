//! Bounded UI and scene-switch state. GPU resources are rebuilt after device loss.
use super::{Gpu, error};
use crate::text_overlay::CaretLayout;
use glam::{Mat4, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use voxy_assets::{AssetId, AssetLocations, ResourcePackage};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES,
    MAX_DECAL_TEXTURES, PreparedUiText, SceneFonts, SceneUiRuntime, SceneUiSnapshot,
    TextCaretLayout, UiActionEvent, UiActionHandlers, UiTooltipView, append_focus_ring,
    control_overlay_rects, load_scene_fonts, prepare_ui_text_at_cursor,
    resolve_all_scene_ui_localized_image_keys,
};
use voxy_player::{
    parse_scene_load_action, register_builtin_ui_handlers, replay::Key, scene_input,
};
use voxy_render::{
    ImageAsset, ImageLimits, LabelAtlas, LabelGlyph, SceneCamera, SceneDraw, SceneGeometry,
    SceneMesh, SceneTexture, SceneTransform, Sprite, SpriteBatch, TextureFilter, TextureSampling,
    UiTextDraw, upload_ui_label, upload_ui_rects,
};
use voxy_scene::{NodeId, SceneGraph, SceneSimulation};
use wasm_bindgen::JsValue;

mod keyboard;

const UI_IMAGE_SCHEMA: &str = "game.ui-image.v1";
const UI_SPRITE_SCHEMA: &str = "game.ui-sprite.v1";
const VIDEO_PLAYER_SCHEMA: &str = "game.video-player.v1";

fn ui_image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

/// The one UI image decode entry point, shared by the scene loader and tests.
fn decode_ui_image(raw: &[u8]) -> Result<ImageAsset, voxy_render::ImageAssetError> {
    ImageAsset::decode(raw, ui_image_limits())
}

fn ui_image_sampling() -> TextureSampling {
    TextureSampling {
        min_filter: TextureFilter::Linear,
        mag_filter: TextureFilter::Linear,
        mipmap_filter: Some(TextureFilter::Linear),
        ..Default::default()
    }
}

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
    keys.extend(crate::particle_cpu::preload_texture_keys(graph, particles));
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
        let Ok(image) = decode_ui_image(&raw) else {
            continue;
        };
        decoded_bytes = crate::decal_cpu::charge_decal_bytes(
            decoded_bytes,
            crate::decal_cpu::decal_mip_chain_bytes(image.width(), image.height()),
            MAX_DECAL_TEXTURE_PIXEL_BYTES,
        )
        .map_err(error)?;
        images.insert(key, image);
    }
    Ok(images)
}

/// Build one textured batch per visible UI image in snapshot painter order.
fn ui_image_meshes(
    snapshot: &SceneUiSnapshot,
    viewport: Vec2,
) -> Result<Vec<(Option<String>, SceneMesh)>, String> {
    let mut meshes = Vec::new();
    for element in &snapshot.elements {
        let Some(image) = element.image.as_ref() else {
            continue;
        };
        if !image.valid() {
            return Err("invalid game.ui-image.v1 descriptor".into());
        }
        let Some(clip) = element.clip else {
            continue;
        };
        let patches = image.patches(element.rect, clip);
        if patches.is_empty() {
            continue;
        }
        let mut batch = SpriteBatch::new(patches.len());
        for patch in patches {
            let mut sprite = Sprite::from_logical_rect(
                Vec2::new(patch.rect[0], patch.rect[1]),
                Vec2::new(patch.rect[2], patch.rect[3]),
                viewport,
                image.tint,
            )
            .map_err(|error| error.to_string())?;
            sprite.uv_min = Vec2::from_array(patch.uv_min);
            sprite.uv_max = Vec2::from_array(patch.uv_max);
            batch.push(sprite).map_err(|error| error.to_string())?;
        }
        meshes.push((
            Some(image.texture.clone()),
            batch.mesh().map_err(|error| error.to_string())?,
        ));
    }
    Ok(meshes)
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
        crate::particle_cpu::overlay_batches(particles, &trails, view_projection, viewport)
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

/// One painter-ordered UI text layer: an atlas-sampled glyph pass or a solid
/// rich-text underline/strikethrough quad batch painted through the white
/// fallback.
#[derive(Debug)]
enum UiTextLayer {
    Text(UiTextDraw),
    Quads(SceneGeometry),
}

/// Everything that determines the last uploaded HUD draw: the accepted
/// snapshot, focused caret state, display selection, touch legend mode and the
/// resolved hover tooltip (a separate overlay, not part of the snapshot).
type UploadKey = (
    SceneUiSnapshot,
    Option<NodeId>,
    Option<(NodeId, usize)>,
    Option<(usize, usize)>,
    bool,
    Option<UiTooltipView>,
);

#[derive(Debug)]
pub(super) struct Display {
    transform: SceneTransform,
    panels: Option<SceneGeometry>,
    images: Vec<UiImageDraw>,
    image_textures: BTreeMap<String, Rc<SceneTexture>>,
    labels: Vec<UiTextLayer>,
    tooltip: Vec<UiTextLayer>,
    last_transition_time: Option<f64>,
    last: Option<UploadKey>,
}

impl Display {
    pub(super) fn new(gpu: Gpu<'_>) -> Result<Self, JsValue> {
        Ok(Self {
            transform: gpu
                .renderer
                .create_transform(gpu.device, Mat4::IDENTITY)
                .map_err(error)?,
            panels: None,
            images: Vec::new(),
            image_textures: BTreeMap::new(),
            labels: Vec::new(),
            tooltip: Vec::new(),
            last_transition_time: None,
            last: None,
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
                ui_image_sampling(),
            )
            .map_err(error)?;
        self.image_textures.insert(key.to_owned(), Rc::new(texture));
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "HUD update keeps the cache key, overlay rects, image/text upload and state commit in one painter-ordered pass"
    )]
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
        let Some(snapshot) = interface.ui.snapshot_with_text() else {
            self.last = None;
            self.panels = None;
            self.images.clear();
            self.labels.clear();
            self.tooltip.clear();
            return Ok(());
        };
        let focus = interface.ui.focused_owner();
        // The focused caret selects the shaped window for an overflowing
        // editable field, so it is part of the display cache key: moving the
        // caret inside an already-focused field must re-prepare and re-upload
        // the label just like click layout preparation does. The display
        // selection is part of the key too: select-all or a word selection can
        // change the highlight without changing the caret byte.
        let cursor = interface.ui.focused_text_display_cursor();
        let selection =
            cursor.and_then(|(owner, _)| interface.ui.text_input_display_selection(owner));
        let tooltip = interface.ui.tooltip().cloned();
        if let Some((previous, owner, previous_cursor, previous_selection, touch, previous_tooltip)) =
            &self.last
            && *touch == interface.touch_buttons
            && previous == &snapshot
            && *owner == focus
            && *previous_cursor == cursor
            && *previous_selection == selection
            && *previous_tooltip == tooltip
        {
            return Ok(());
        }
        // Touch-button input hints rewrite labels; prepare the display snapshot
        // once so the caret metrics and the uploaded glyph runs agree.
        let mut display = std::borrow::Cow::Borrowed(&snapshot);
        if interface.touch_buttons {
            display.to_mut().apply_input_hints_with_extras(
                graph,
                interface.ui.localized_extras(),
                voxy_gameplay::UiHintSource::TouchButtons,
            );
        }
        let prepared = prepare_ui_text_at_cursor(&display, |id| interface.fonts.get(id), cursor)
            .map_err(error)?;
        let caret = cursor
            .and_then(|(owner, _)| prepared.iter().find(|label| label.owner == owner))
            .map(CaretLayout::new);
        let mut rects = Vec::new();
        for element in &snapshot.elements {
            if let Some(clip) = element.clip {
                if element.descriptor.color[3] > 0. {
                    rects.push((clip, element.descriptor.color));
                }
                // Checkbox/radio/slider/progress/dropdown/tab-bar indicators
                // follow their element's panel in native painter order.
                if let (Some(control), Some(state)) = (element.control, element.control_state) {
                    rects.extend(control_overlay_rects(
                        control,
                        state,
                        element.indicator_clip(clip),
                        element.enabled,
                    ));
                }
            }
        }
        if let Some(owner) = focus
            && let Some(item) = snapshot.elements.iter().find(|item| item.owner == owner)
            && let Some(clip) = item.clip
        {
            append_focus_ring(&mut rects, clip);
        }
        // The caret and selection highlight paint after the focus ring and
        // before the scrollbars, matching the native overlay rect order.
        if let Some(caret) = &caret {
            caret.append(&mut rects, &interface.ui);
        }
        // Overflowing scroll containers expose the runtime's scrollbar tracks
        // (and thumb positions) in the same top-of-HUD painter order as native.
        for (_, rect, color) in voxy_gameplay::scrollbar_rects(&snapshot, graph) {
            rects.push((rect, color));
        }
        let panels = upload_ui_rects(gpu.renderer, gpu.device, viewport, &rects).map_err(error)?;
        for element in &snapshot.elements {
            let Some(image) = element.image.as_ref() else {
                continue;
            };
            self.ensure_image_texture(gpu, interface, &image.texture)?;
        }
        let mut images = Vec::new();
        for (texture, mesh) in ui_image_meshes(&snapshot, viewport).map_err(error)? {
            let geometry = gpu.renderer.upload_mesh(gpu.device, &mesh).map_err(error)?;
            images.push(UiImageDraw { texture, geometry });
        }
        let labels = upload_ui_text_labels(gpu, &display, &prepared, viewport)?;
        let tooltip_layers = upload_ui_tooltip(gpu, interface, tooltip.as_ref(), viewport)?;
        self.last = Some((
            snapshot,
            focus,
            cursor,
            selection,
            interface.touch_buttons,
            tooltip,
        ));
        self.panels = panels;
        self.images = images;
        self.labels = labels;
        self.tooltip = tooltip_layers;
        Ok(())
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
        if let Some(panels) = &self.panels {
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
        for image in &self.images {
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
        for layer in self.labels.iter().chain(&self.tooltip) {
            match layer {
                UiTextLayer::Text(label) => draws.push(SceneDraw {
                    geometry: &label.geometry,
                    texture: &label.texture,
                    transform: &self.transform,
                    overlay: true,
                }),
                UiTextLayer::Quads(geometry) => draws.push(SceneDraw {
                    geometry,
                    texture: white,
                    transform: &self.transform,
                    overlay: true,
                }),
            }
        }
    }
}

/// Shapes and uploads every visible label pass from the already prepared
/// display snapshot: shadow, four outline neighbours, then the main glyphs
/// (main-pass rich-text colour + faux-bold copies), clipped and coloured like
/// the main text. Underline/strikethrough quads follow their label's main pass,
/// before the next label.
fn upload_ui_text_labels(
    gpu: Gpu<'_>,
    display: &SceneUiSnapshot,
    prepared: &[PreparedUiText],
    viewport: Vec2,
) -> Result<Vec<UiTextLayer>, JsValue> {
    let mut labels = Vec::new();
    let mut bytes = 32 * 1024 * 1024_usize;
    for label in prepared {
        let element = display
            .elements
            .iter()
            .find(|element| element.owner == label.owner)
            .ok_or_else(|| error("stale UI text owner"))?;
        let atlas = label.run.atlas();
        let passes = element.text_effect_passes();
        let pass_count = passes.len();
        for (pass_index, pass) in passes.into_iter().enumerate() {
            bytes = bytes
                .checked_sub(atlas.alpha().len() * 4)
                .ok_or_else(|| error("browser UI texture budget exceeded"))?;
            let layout = LabelAtlas {
                dimensions: atlas.dimensions(),
                alpha: atlas.alpha(),
                origin: [
                    label.origin[0] + pass.offset[0],
                    label.origin[1] + pass.offset[1],
                ],
                color: pass.color,
                clip: label.clip,
                viewport,
            };
            let glyphs = ui_text_pass_glyphs(label, element, pass_index, pass_count);
            if let Some(draw) = upload_ui_label(gpu.renderer, gpu.device, gpu.queue, layout, glyphs)
                .map_err(error)?
            {
                labels.push(UiTextLayer::Text(draw));
            }
        }
        let decorations = element.rich_text_decorations(label);
        if !decorations.is_empty() {
            let rects: Vec<([f32; 4], [f32; 4])> = decorations
                .iter()
                .map(|decoration| (decoration.rect, decoration.color))
                .collect();
            if let Some(geometry) =
                upload_ui_rects(gpu.renderer, gpu.device, viewport, &rects).map_err(error)?
            {
                labels.push(UiTextLayer::Quads(geometry));
            }
        }
    }
    Ok(labels)
}

/// Shapes and uploads the hover tooltip as a painter-top overlay: its
/// high-contrast plate first, then the text passes prepared by
/// [`UiTooltipView::prepare`]. The tooltip view comes from
/// `SceneUiRuntime::update_hover` and is not part of the accepted snapshot, so
/// it is uploaded and cached separately; the display cache key includes it so
/// it appears, changes and disappears with the hover timer.
fn upload_ui_tooltip(
    gpu: Gpu<'_>,
    interface: &Interface,
    tooltip: Option<&UiTooltipView>,
    viewport: Vec2,
) -> Result<Vec<UiTextLayer>, JsValue> {
    let Some(tooltip) = tooltip else {
        return Ok(Vec::new());
    };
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
        layers.push(UiTextLayer::Quads(plate));
    }
    let atlas = label.run.atlas();
    let passes = element.text_effect_passes();
    let pass_count = passes.len();
    for (pass_index, pass) in passes.into_iter().enumerate() {
        let layout = LabelAtlas {
            dimensions: atlas.dimensions(),
            alpha: atlas.alpha(),
            origin: [
                label.origin[0] + pass.offset[0],
                label.origin[1] + pass.offset[1],
            ],
            color: pass.color,
            clip: label.clip,
            viewport,
        };
        let glyphs = ui_text_pass_glyphs(&label, element, pass_index, pass_count);
        if let Some(draw) =
            upload_ui_label(gpu.renderer, gpu.device, gpu.queue, layout, glyphs).map_err(error)?
        {
            layers.push(UiTextLayer::Text(draw));
        }
    }
    Ok(layers)
}

/// Web glyphs for one `text_effect_passes()` pass: the final main pass reads
/// per-glyph rich-text colours and `<b>`/`<i>` flags keyed by
/// `PlacedGlyph.cluster` (a UTF-8 source byte offset), adds the synthetic
/// second glyph copy for bold and carries `UI_RICH_TEXT_ITALIC_SLANT` as the
/// shear slope for italic (bold copies are sheared too). Shadow/outline passes
/// keep their uniform pass colour, never add a bold copy and never shear.
/// Legacy glyphs carry `None` / `0.0`, keeping the upload path unchanged.
fn ui_text_pass_glyphs<'a>(
    label: &'a voxy_gameplay::PreparedUiText,
    element: &'a voxy_gameplay::UiElementSnapshot,
    pass_index: usize,
    pass_count: usize,
) -> impl Iterator<Item = LabelGlyph> + 'a {
    let main = pass_index + 1 == pass_count;
    label.run.glyphs().iter().flat_map(move |glyph| {
        let style = if main {
            element.main_text_glyph_style(glyph.cluster as usize)
        } else {
            voxy_gameplay::UiRichTextStyle::default()
        };
        let color = main
            .then(|| element.main_text_glyph_color(glyph.cluster as usize))
            .flatten();
        let shear = if main { style.italic_shear() } else { 0.0 };
        let base = LabelGlyph {
            origin: glyph.origin,
            offset: glyph.region.origin,
            size: glyph.region.size,
            color,
            shear,
        };
        let bold = (main && style.bold).then(|| LabelGlyph {
            origin: [
                glyph.origin[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
                glyph.origin[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
            ],
            offset: glyph.region.origin,
            size: glyph.region.size,
            color,
            shear,
        });
        [Some(base), bold].into_iter().flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{UiElement, extract_scene_ui};
    use voxy_scene::{SceneGraph, Transform};

    #[test]
    fn browser_ui_image_meshes_nine_slice_clip_and_fallback_key() -> Result<(), String> {
        let mut scene = SceneGraph::new(2);
        let owner = scene
            .spawn(None, Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        let mut snapshot =
            extract_scene_ui(&scene, [100.0, 100.0], 2).map_err(|error| error.to_string())?;
        snapshot.elements[0].clip = Some([5.0, 5.0, 90.0, 90.0]);
        let image = snapshot.elements[0].image.insert(Default::default());
        image.texture = "ui/frame".into();
        image.borders = [10.0; 4];
        image.tint = [1.0, 0.5, 0.25, 0.75];
        let meshes = ui_image_meshes(&snapshot, Vec2::new(100.0, 100.0))?;
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].0.as_deref(), Some("ui/frame"));
        let mesh = &meshes[0].1;
        assert_eq!(mesh.vertices().len(), 9 * 4);
        assert_eq!(mesh.indices().len(), 9 * 6);
        let mut min_uv = f32::INFINITY;
        let mut max_uv = f32::NEG_INFINITY;
        for vertex in mesh.vertices() {
            assert_eq!(vertex.color, [1.0, 0.5, 0.25, 0.75]);
            let x = (vertex.position[0] + 1.0) * 50.0;
            let y = (1.0 - vertex.position[1]) * 50.0;
            assert!((5.0 - 0.01..=95.0 + 0.01).contains(&x), "{x}");
            assert!((5.0 - 0.01..=95.0 + 0.01).contains(&y), "{y}");
            for uv in vertex.uv {
                min_uv = min_uv.min(uv);
                max_uv = max_uv.max(uv);
            }
        }
        assert!(min_uv > 0.0 && max_uv < 1.0, "{min_uv}..{max_uv}");
        snapshot.elements[0].image.as_mut().unwrap().texture.clear();
        assert!(ui_image_meshes(&snapshot, Vec2::new(100.0, 100.0)).is_err());
        Ok(())
    }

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

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers mixed-size shadow/main pass geometry, bold/italic and decorations"
    )]
    fn browser_mixed_size_glyphs_keep_per_glyph_geometry_and_sized_decorations()
    -> Result<(), String> {
        let font = voxy_text::TextFont::parse(
            include_bytes!("../../../../examples/reference-3d-action/fonts/axis.ttf"),
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .map_err(|error| error.to_string())?;
        let mut scene = SceneGraph::new(1);
        let owner = scene
            .spawn(None, Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(voxy_gameplay::UiText {
                        font: "interface".into(),
                        content: "<u><size=40><b><i>B</i></b></size></u><u>a</u>".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(owner, voxy_gameplay::UiRichText {})
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextShadow {
                    offset: [2.0, 3.0],
                    color: [0.25, 0.5, 0.75, 0.8],
                },
            )
            .map_err(|error| error.to_string())?;
        let snapshot =
            extract_scene_ui(&scene, [200.0; 2], 4).map_err(|error| error.to_string())?;
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font))
            .map_err(|error| error.to_string())?;
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Ba");
        assert_eq!(label.run.lines().len(), 1);
        assert_eq!(label.run.lines()[0].size.to_bits(), 40.0_f32.to_bits());
        let big = label.run.glyphs().iter().find(|g| g.cluster == 0).unwrap();
        let small = label.run.glyphs().iter().find(|g| g.cluster == 1).unwrap();
        assert!(big.region.size[1] > small.region.size[1]);
        let passes = element.text_effect_passes();
        assert_eq!(passes.len(), 2, "shadow + main");
        for pass_index in 0..passes.len() {
            let glyphs =
                ui_text_pass_glyphs(label, element, pass_index, passes.len()).collect::<Vec<_>>();
            if pass_index + 1 < passes.len() {
                assert_eq!(glyphs.len(), 2);
                assert!(glyphs[0].size[1] > glyphs[1].size[1]);
                assert!(
                    glyphs
                        .iter()
                        .all(|glyph| glyph.color.is_none() && glyph.shear == 0.0)
                );
            } else {
                assert_eq!(glyphs.len(), 3, "40 px B, its bold copy, then a");
                assert_eq!(glyphs[0].origin, big.origin);
                assert_eq!(glyphs[0].size, big.region.size);
                assert_eq!(glyphs[0].shear, voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT);
                assert_eq!(
                    glyphs[1].origin,
                    [
                        big.origin[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
                        big.origin[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
                    ]
                );
                assert_eq!(glyphs[1].size, big.region.size);
                assert_eq!(glyphs[1].shear, voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT);
                assert_eq!(glyphs[2].origin, small.origin);
                assert_eq!(glyphs[2].size, small.region.size);
                assert_eq!(glyphs[2].shear, 0.0);
            }
        }
        let decorations = element.rich_text_decorations(label);
        assert_eq!(decorations.len(), 2);
        assert!(
            decorations
                .iter()
                .all(|d| d.kind == voxy_gameplay::UiRichTextDecorationKind::Underline)
        );
        assert!(
            (decorations[0].rect[3] - voxy_gameplay::ui_rich_text_thickness(40.0)).abs() < 1e-2
        );
        assert!(
            (decorations[1].rect[3] - voxy_gameplay::ui_rich_text_thickness(20.0)).abs() < 1e-2
        );
        assert!(decorations[0].rect[1] > decorations[1].rect[1]);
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
        let atlas = decode_ui_image(&gif_clip()).map_err(|error| error.to_string())?;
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
