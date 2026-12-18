//! Durable scene UI participant. Retains the accepted snapshot even when authoring
//! descriptors changed after the last refresh; the next refresh reconciles normally.
use super::*;
use serde::{Deserialize, Serialize};
use voxy_scene::ObjectId;
use voxy_ui::{FocusCheckpoint, PointerCheckpoint};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneUiCheckpoint {
    version: u32,
    capacity: usize,
    next: u64,
    viewport: Option<[u32; 2]>,
    elements: Vec<Element>,
    pointer: Pointer,
    focus: Focus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_focus: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    keyboard_navigation: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Element {
    id: u64,
    owner: ObjectId,
    descriptor: crate::UiElement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<crate::ui_scene::UiImage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    control: Option<crate::UiControl>,
    #[serde(default, skip_serializing_if = "is_zero_bits")]
    value: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    checked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accessibility: Option<crate::UiAccessibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_input: Option<crate::UiTextInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_shadow: Option<crate::UiTextShadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_outline: Option<crate::UiTextOutline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rich_text: Option<Box<[crate::UiRichTextSpan]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<Layout>,
    rect: [u32; 4],
    clip: Option<[u32; 4]>,
    enabled: bool,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    interactable: bool,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    blocks_raycasts: bool,
    #[serde(
        default = "canvas_one_bits",
        skip_serializing_if = "is_canvas_one_bits"
    )]
    group_alpha: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    button: Option<ButtonState>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    alignment: crate::UiTextAlignment,
    scroll: Option<crate::UiScroll>,
    selected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_spacing: Option<crate::UiTextSpacing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_best_fit: Option<crate::UiTextBestFit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_overflow: Option<crate::UiTextOverflow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    aspect_ratio_fitter: Option<crate::UiAspectRatioFitter>,
}
impl Layout {
    fn capture(element: &crate::UiElementSnapshot) -> Option<Self> {
        let layout = Self {
            alignment: crate::UiTextAlignment {
                align: element.text_align,
                vertical: element.text_valign,
            },
            // Only offset/zoom are persisted state: scroll inertia flags live
            // on the authored component and coasting velocity is transient.
            scroll: element.scrollable.then_some(crate::UiScroll {
                offset: element.scroll,
                zoom: element.zoom,
                ..Default::default()
            }),
            selected: element.selected,
            text_spacing: element.text_spacing,
            text_best_fit: element.text_best_fit,
            text_overflow: element.text_overflow,
            aspect_ratio_fitter: element.aspect_ratio_fitter,
        };
        (layout != Self::default()).then_some(layout)
    }
}
/// Optional persisted `UiButtonTransition` render state. Omitted for owners
/// without a transition so legacy checkpoints stay byte-identical.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ButtonState {
    state: UiButtonVisualState,
    current: [u32; 4],
    from: [u32; 4],
    to: [u32; 4],
    elapsed: u32,
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_bits(value: &u32) -> bool {
    *value == 0
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}
fn default_true() -> bool {
    true
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(value: &bool) -> bool {
    *value
}
const CANVAS_ONE_BITS: u32 = 0x3F80_0000;
fn canvas_one_bits() -> u32 {
    CANVAS_ONE_BITS
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_canvas_one_bits(value: &u32) -> bool {
    *value == CANVAS_ONE_BITS
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pointer {
    position: Option<[u32; 2]>,
    captured: Option<u64>,
    held: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Focus {
    focused: Option<u64>,
    pressed: Option<u64>,
    held: bool,
}
impl SceneUiRuntime {
    /// # Errors
    /// Rejects unidentified owners, inconsistent state and byte-budget overflow.
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        max_bytes: usize,
    ) -> Result<SceneUiCheckpoint, GameplayError> {
        let mut elements = Vec::new();
        for element in self.snapshot.iter().flat_map(|s| &s.elements) {
            let id = self
                .identities
                .get(&element.owner)
                .ok_or("missing UI identity")?;
            let owner = identify(element.owner).ok_or("unidentified UI owner")?;
            let control = self.controls.get(id);
            let value = self.control_state.get(&element.owner);
            elements.push(Element {
                id: id.0,
                owner,
                descriptor: element.descriptor.clone(),
                // Sprite transitions mutate the accepted snapshot image at
                // runtime. Persist the base snapshot image so restore can
                // re-derive the state image from the restored routers.
                image: self
                    .sprite_transitions
                    .get(&element.owner)
                    .map_or_else(|| element.image.clone(), |state| Some(state.base.clone())),
                control: control.map(|binding| binding.descriptor),
                value: value.map_or(0, |state| state.value.to_bits()),
                checked: value.is_some_and(|state| state.checked),
                accessibility: element.accessibility.clone(),
                text_input: element.text_input.clone(),
                text_shadow: element.text_shadow,
                text_outline: element.text_outline,
                rich_text: element.rich_text.clone(),
                layout: Layout::capture(element),
                text: self
                    .text_inputs
                    .get(&element.owner)
                    .map(|input| input.text().to_owned()),
                rect: element.rect.map(f32::to_bits),
                clip: element.clip.map(|c| c.map(f32::to_bits)),
                enabled: element.enabled,
                interactable: element.interactable,
                blocks_raycasts: element.blocks_raycasts,
                group_alpha: element.group_alpha.to_bits(),
                button: self
                    .button_transitions
                    .get(&element.owner)
                    .map(|state| ButtonState {
                        state: state.target,
                        current: state.current.map(f32::to_bits),
                        from: state.from.map(f32::to_bits),
                        to: state.to.map(f32::to_bits),
                        elapsed: state.elapsed.to_bits(),
                    }),
            });
        }
        let pointer = self.pointer.checkpoint();
        let focus = self.focus.checkpoint();
        let text_focus = self
            .text_focus
            .and_then(|owner| self.identities.get(&owner).map(|id| id.0));
        let saved = SceneUiCheckpoint {
            version: 1,
            capacity: self.capacity,
            next: self.next,
            viewport: self.snapshot.as_ref().map(|s| s.viewport.map(f32::to_bits)),
            elements,
            pointer: Pointer {
                position: pointer.position.map(|p| p.map(f32::to_bits)),
                captured: pointer.captured.map(|id| id.0),
                held: pointer.held,
            },
            focus: Focus {
                focused: focus.focus.map(|id| id.0),
                pressed: focus.pressed.map(|id| id.0),
                held: focus.held,
            },
            text_focus,
            keyboard_navigation: self.keyboard_navigation,
        };
        saved.to_json(max_bytes)?;
        Ok(saved)
    }
}
impl SceneUiCheckpoint {
    /// # Errors
    /// Rejects oversized output.
    pub fn to_json(&self, max_bytes: usize) -> Result<String, GameplayError> {
        let json = serde_json::to_string(self)?;
        if json.len() > max_bytes {
            return Err("UI checkpoint byte budget".into());
        }
        Ok(json)
    }
    /// # Errors
    /// Rejects oversized input and malformed records; prepare validates semantics.
    pub fn from_json(json: &str, max_bytes: usize) -> Result<Self, GameplayError> {
        if json.len() > max_bytes {
            return Err("UI checkpoint byte budget".into());
        }
        Ok(serde_json::from_str(json)?)
    }
    /// Rebinds accepted UI state to a staged scene without emitting actions.
    /// # Errors
    /// Rejects versions, limits, missing owners and inconsistent interaction state.
    pub fn prepare(
        &self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        max_elements: usize,
        max_bytes: usize,
    ) -> Result<SceneUiRuntime, GameplayError> {
        self.prepare_inner(scene, resolve, max_elements, max_bytes, false)
    }
    /// Restore accepted visual/input history through the scene's reserved identity
    /// index. Non-live tokens stay invalid to every gameplay lookup and next refresh.
    pub fn prepare_historical(
        &self,
        view: &voxy_scene::SceneCheckpointView<'_>,
        max_elements: usize,
        max_bytes: usize,
    ) -> Result<SceneUiRuntime, GameplayError> {
        self.prepare_inner(
            view.graph,
            |id: &ObjectId| view.reserved_node(id),
            max_elements,
            max_bytes,
            true,
        )
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn prepare_inner(
        &self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        max_elements: usize,
        max_bytes: usize,
        history: bool,
    ) -> Result<SceneUiRuntime, GameplayError> {
        self.to_json(max_bytes)?;
        if self.version != 1
            || self.capacity > max_elements
            || self.elements.len() > self.capacity
            || self.next == 0
            || (self.viewport.is_none() && !self.elements.is_empty())
        {
            return Err("invalid UI checkpoint header or capacity".into());
        }
        let viewport = self.viewport.map(|v| v.map(f32::from_bits));
        if viewport.is_some_and(|v| v.iter().any(|x| !x.is_finite() || *x <= 0. || *x > 16384.)) {
            return Err("invalid UI checkpoint viewport".into());
        }
        let mut runtime = SceneUiRuntime::new(self.capacity);
        let mut elements = Vec::new();
        let mut regions = Vec::new();
        let mut order = Vec::new();
        let mut ids = std::collections::HashSet::new();
        let mut owners = std::collections::HashSet::new();
        let mut last_layer = None;
        let mut text_bytes = 0_usize;
        for saved in &self.elements {
            let element_line_type = saved
                .text_input
                .as_ref()
                .map_or(crate::UiTextInputLineType::SingleLine, |input| {
                    input.line_type
                });
            if saved.id == 0
                || saved.id >= self.next
                || !ids.insert(saved.id)
                || saved.owner.0.is_empty()
                || !owners.insert(saved.owner.clone())
                || !saved.descriptor.valid_for_text_input(element_line_type)
                || last_layer.is_some_and(|layer| layer > saved.descriptor.layer)
            {
                return Err("invalid UI checkpoint element".into());
            }
            text_bytes = text_bytes
                .checked_add(
                    saved
                        .descriptor
                        .text
                        .as_ref()
                        .map_or(0, |t| t.content.len()),
                )
                .ok_or("UI checkpoint text budget")?;
            if text_bytes > 65536 {
                return Err("UI checkpoint text budget".into());
            }
            last_layer = Some(saved.descriptor.layer);
            let owner = resolve(&saved.owner).ok_or("missing UI checkpoint owner")?;
            if history {
                if !scene.owns_handle(owner) {
                    return Err("foreign historical UI owner".into());
                }
            } else {
                scene.local(owner)?;
            }
            if runtime.identities.contains_key(&owner) {
                return Err("aliased UI checkpoint owner".into());
            }
            let id = WidgetId(saved.id);
            runtime.identities.insert(owner, id);
            runtime
                .bindings
                .insert(id, (owner, saved.descriptor.action.clone()));
            if let Some(semantics) = &saved.accessibility
                && !semantics.valid()
            {
                return Err("invalid UI checkpoint accessibility".into());
            }
            if let Some(descriptor) = &saved.text_input {
                if !descriptor.valid() {
                    return Err("invalid UI checkpoint text input".into());
                }
                if let Some(placeholder) = &descriptor.placeholder {
                    text_bytes = text_bytes
                        .checked_add(placeholder.len())
                        .ok_or("UI checkpoint text budget")?;
                    if text_bytes > 65536 {
                        return Err("UI checkpoint text budget".into());
                    }
                }
                let mut input = voxy_ui::TextInput::new(descriptor.max_bytes);
                input
                    .set_character_limit(descriptor.character_limit.map(|limit| limit as usize))
                    .map_err(|error| error.to_string())?;
                input
                    .set_text(
                        saved
                            .text
                            .clone()
                            .unwrap_or_else(|| descriptor.text.clone()),
                    )
                    .map_err(|error| error.to_string())?;
                runtime.text_inputs.insert(owner, input);
            }
            if let Some(control) = saved.control {
                if !control.valid() {
                    return Err("invalid UI checkpoint control".into());
                }
                let value = f32::from_bits(saved.value);
                if !value.is_finite()
                    || (control.kind == crate::UiControlKind::Slider
                        && !(control.min..=control.max).contains(&value))
                {
                    return Err("invalid UI checkpoint control value".into());
                }
                runtime.controls.insert(
                    id,
                    ControlBinding {
                        owner,
                        descriptor: control,
                        action: saved.descriptor.action.clone(),
                    },
                );
                runtime.control_state.insert(
                    owner,
                    ControlValue {
                        value,
                        checked: saved.checked,
                    },
                );
            }
            let rect = saved.rect.map(f32::from_bits);
            let clip = saved.clip.map(|c| c.map(f32::from_bits));
            if rect.iter().any(|x| !x.is_finite())
                || rect[2] <= 0.
                || rect[3] <= 0.
                || !(rect[0] + rect[2]).is_finite()
                || !(rect[1] + rect[3]).is_finite()
            {
                return Err("invalid UI checkpoint rectangle".into());
            }
            let group_alpha = f32::from_bits(saved.group_alpha);
            if !group_alpha.is_finite() || !(0.0..=1.0).contains(&group_alpha) {
                return Err("invalid UI checkpoint canvas group state".into());
            }
            if let Some(c) = clip {
                let interactive = saved.enabled
                    && saved.interactable
                    && (saved.descriptor.action.is_some()
                        || saved.control.is_some()
                        || saved.text_input.is_some());
                runtime.geometry.insert(id, c);
                if saved.blocks_raycasts {
                    regions.push(HitRegion {
                        id,
                        origin: [c[0], c[1]],
                        size: [c[2], c[3]],
                        enabled: interactive,
                    });
                }
                if interactive {
                    order.push(id);
                }
            }
            if let Some(input) = runtime.text_inputs.get_mut(&owner) {
                input.set_enabled(saved.enabled && saved.interactable && clip.is_some());
            }
            let layout = saved.layout.unwrap_or_default();
            if layout.scroll.is_some_and(|scroll| !scroll.valid()) {
                return Err("invalid UI checkpoint scroll".into());
            }
            if layout.text_spacing.is_some_and(|spacing| !spacing.valid()) {
                return Err("invalid UI checkpoint text spacing".into());
            }
            if layout
                .text_best_fit
                .is_some_and(|best_fit| !best_fit.valid())
            {
                return Err("invalid UI checkpoint text best fit".into());
            }
            if layout
                .text_overflow
                .is_some_and(|overflow| !overflow.valid())
            {
                return Err("invalid UI checkpoint text overflow".into());
            }
            if layout
                .aspect_ratio_fitter
                .is_some_and(|fitter| !fitter.valid())
            {
                return Err("invalid UI checkpoint aspect ratio fitter".into());
            }
            if saved.image.as_ref().is_some_and(|image| !image.valid()) {
                return Err("invalid UI checkpoint image".into());
            }
            if saved.text_shadow.as_ref().is_some_and(|s| !s.valid())
                || saved.text_outline.as_ref().is_some_and(|o| !o.valid())
            {
                return Err("invalid UI checkpoint text effect".into());
            }
            if saved.text_input.is_some() && saved.rich_text.is_some() {
                return Err("invalid UI checkpoint rich text".into());
            }
            if let Some(spans) = &saved.rich_text
                && !saved
                    .descriptor
                    .text
                    .as_ref()
                    .is_some_and(|text| crate::rich_text_spans_valid(spans, &text.content))
            {
                return Err("invalid UI checkpoint rich text".into());
            }
            if let Some(state) = button_state_from_checkpoint(scene, owner, saved.button)? {
                runtime.button_transitions.insert(owner, state);
            }
            elements.push(crate::UiElementSnapshot {
                owner,
                descriptor: saved.descriptor.clone(),
                image: saved.image.clone(),
                control: saved.control,
                control_state: saved
                    .control
                    .map(|_| (f32::from_bits(saved.value), saved.checked)),
                accessibility: saved.accessibility.clone(),
                text_input: saved.text_input.clone(),
                text_input_placeholder_active: false,
                text_shadow: saved.text_shadow,
                text_outline: saved.text_outline,
                text_spacing: layout.text_spacing,
                text_best_fit: layout.text_best_fit,
                text_overflow: layout.text_overflow,
                aspect_ratio_fitter: layout.aspect_ratio_fitter,
                rich_text: saved.rich_text.clone(),
                text_align: layout.alignment.align,
                text_valign: layout.alignment.vertical,
                rect,
                clip,
                scroll: layout.scroll.map_or([0.0; 2], |s| s.offset),
                zoom: layout.scroll.map_or(1.0, |s| s.zoom),
                scrollable: layout.scroll.is_some(),
                enabled: saved.enabled,
                group_alpha,
                interactable: saved.interactable,
                blocks_raycasts: saved.blocks_raycasts,
                selected: layout.selected,
            });
        }
        runtime.text_focus = self.text_focus.and_then(|id| {
            runtime
                .identities
                .iter()
                .find_map(|(owner, other)| (*other == WidgetId(id)).then_some(*owner))
        });
        runtime.pointer = PointerCheckpoint {
            regions,
            position: self.pointer.position.map(|p| p.map(f32::from_bits)),
            captured: self.pointer.captured.map(WidgetId),
            held: self.pointer.held,
        }
        .prepare(self.capacity)?;
        runtime.focus = FocusCheckpoint {
            order,
            focus: self.focus.focused.map(WidgetId),
            pressed: self.focus.pressed.map(WidgetId),
            held: self.focus.held,
        }
        .prepare(self.capacity)?;
        runtime.next = self.next;
        runtime.snapshot = viewport.map(|viewport| SceneUiSnapshot { viewport, elements });
        runtime.keyboard_navigation = self.keyboard_navigation;
        runtime.reconcile_sprite_styles(scene)?;
        runtime.resolve_transition_targets();
        runtime.apply_button_colors();
        runtime.apply_sprite_images();
        runtime.remember_video_layout(scene);
        Ok(runtime)
    }
}

/// Validates one optional persisted `UiButtonTransition` state against the
/// restored scene's style component and converts it back to runtime state.
fn button_state_from_checkpoint(
    scene: &SceneGraph,
    owner: NodeId,
    saved: Option<ButtonState>,
) -> Result<Option<ButtonTransitionState>, GameplayError> {
    let Some(saved) = saved else {
        return Ok(None);
    };
    let style = scene
        .component::<UiButtonTransition>(owner)?
        .copied()
        .ok_or("invalid UI checkpoint button transition")?;
    let current = saved.current.map(f32::from_bits);
    let from = saved.from.map(f32::from_bits);
    let to = saved.to.map(f32::from_bits);
    let elapsed = f32::from_bits(saved.elapsed);
    let valid_color = |color: [f32; 4]| {
        color
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    };
    if !style.valid()
        || !valid_color(current)
        || !valid_color(from)
        || !valid_color(to)
        || !elapsed.is_finite()
        || elapsed < 0.0
        || elapsed > style.fade_duration
        || to != style.color_for(saved.state)
    {
        return Err("invalid UI checkpoint button transition".into());
    }
    Ok(Some(ButtonTransitionState {
        style,
        target: saved.state,
        current,
        from,
        to,
        elapsed,
        duration: style.fade_duration,
    }))
}

/// Immutable accepted layout, distinct from a live router's current snapshot.
/// Uses the same checked geometry/binding codec without carrying interaction state.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneUiSnapshotCheckpoint {
    layout: SceneUiCheckpoint,
}
impl SceneUiSnapshot {
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        max_bytes: usize,
    ) -> Result<SceneUiSnapshotCheckpoint, GameplayError> {
        let elements = self
            .elements
            .iter()
            .enumerate()
            .map(|(index, element)| {
                Ok(Element {
                    id: u64::try_from(index)
                        .map_err(|_| "UI snapshot identity overflow")?
                        .checked_add(1)
                        .ok_or("UI snapshot identity overflow")?,
                    owner: identify(element.owner).ok_or("unidentified accepted UI owner")?,
                    descriptor: element.descriptor.clone(),
                    image: element.image.clone(),
                    control: element.control,
                    value: element
                        .control_state
                        .map_or(0, |(value, _)| value.to_bits()),
                    checked: element.control_state.is_some_and(|(_, checked)| checked),
                    accessibility: element.accessibility.clone(),
                    text_input: element.text_input.clone(),
                    text_shadow: element.text_shadow,
                    text_outline: element.text_outline,
                    rich_text: element.rich_text.clone(),
                    layout: Layout::capture(element),
                    text: None,
                    rect: element.rect.map(f32::to_bits),
                    clip: element.clip.map(|c| c.map(f32::to_bits)),
                    enabled: element.enabled,
                    interactable: element.interactable,
                    blocks_raycasts: element.blocks_raycasts,
                    group_alpha: element.group_alpha.to_bits(),
                    button: None,
                })
            })
            .collect::<Result<Vec<_>, GameplayError>>()?;
        let saved = SceneUiSnapshotCheckpoint {
            layout: SceneUiCheckpoint {
                version: 1,
                capacity: elements.len(),
                next: u64::try_from(elements.len())
                    .map_err(|_| "UI snapshot identity overflow")?
                    .checked_add(1)
                    .ok_or("UI snapshot identity overflow")?,
                viewport: Some(self.viewport.map(f32::to_bits)),
                elements,
                text_focus: None,
                keyboard_navigation: false,
                pointer: Pointer {
                    position: None,
                    captured: None,
                    held: false,
                },
                focus: Focus {
                    focused: None,
                    pressed: None,
                    held: false,
                },
            },
        };
        saved.to_json(max_bytes)?;
        Ok(saved)
    }
}
impl SceneUiSnapshotCheckpoint {
    pub fn to_json(&self, max_bytes: usize) -> Result<String, GameplayError> {
        let json = serde_json::to_string(self)?;
        if json.len() > max_bytes {
            return Err("accepted UI snapshot byte budget".into());
        }
        Ok(json)
    }
    pub fn from_json(json: &str, max_bytes: usize) -> Result<Self, GameplayError> {
        if json.len() > max_bytes {
            return Err("accepted UI snapshot byte budget".into());
        }
        Ok(serde_json::from_str(json)?)
    }
    /// Restores the accepted layout without consulting current descriptors or
    /// claiming a GPU frame was presented. Caller owns its presentation barrier.
    pub fn prepare(
        &self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        max_elements: usize,
        max_bytes: usize,
    ) -> Result<SceneUiSnapshot, GameplayError> {
        self.prepare_inner(scene, resolve, max_elements, max_bytes, false)
    }
    /// Restore accepted visual/input history through the scene's reserved identity
    /// index. Non-live tokens stay invalid to every gameplay lookup and next refresh.
    pub fn prepare_historical(
        &self,
        view: &voxy_scene::SceneCheckpointView<'_>,
        max_elements: usize,
        max_bytes: usize,
    ) -> Result<SceneUiSnapshot, GameplayError> {
        self.prepare_inner(
            view.graph,
            |id: &ObjectId| view.reserved_node(id),
            max_elements,
            max_bytes,
            true,
        )
    }
    fn prepare_inner(
        &self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        max_elements: usize,
        max_bytes: usize,
        history: bool,
    ) -> Result<SceneUiSnapshot, GameplayError> {
        self.to_json(max_bytes)?;
        let layout = &self.layout;
        if layout.viewport.is_none()
            || layout.capacity != layout.elements.len()
            || layout.next
                != u64::try_from(layout.elements.len())
                    .map_err(|_| "UI snapshot identity overflow")?
                    .checked_add(1)
                    .ok_or("UI snapshot identity overflow")?
            || layout
                .elements
                .iter()
                .enumerate()
                .any(|(i, element)| element.id != i as u64 + 1)
            || layout.pointer.position.is_some()
            || layout.pointer.captured.is_some()
            || layout.pointer.held
            || layout.focus.focused.is_some()
            || layout.focus.pressed.is_some()
            || layout.focus.held
        {
            return Err("invalid immutable UI snapshot state".into());
        }
        layout
            .prepare_inner(scene, resolve, max_elements, max_bytes, history)?
            .snapshot
            .ok_or_else(|| "missing accepted UI snapshot".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use voxy_scene::Transform;

    #[test]
    fn historical_layout_preserves_controls_alignment_selection_and_scroll() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        graph
            .insert_component(owner, element(Some("next")))
            .unwrap();
        graph
            .insert_component(
                owner,
                crate::UiTextAlignment {
                    align: crate::UiTextAlign::Center,
                    vertical: crate::UiTextVAlign::Bottom,
                },
            )
            .unwrap();
        graph
            .insert_component(
                owner,
                crate::UiScroll {
                    offset: [1.5, 2.5],
                    zoom: 1.5,
                    ..Default::default()
                },
            )
            .unwrap();
        graph
            .insert_component(owner, crate::UiControl::checkbox(true))
            .unwrap();
        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&graph, [960., 540.]).unwrap();
        let identify = |_| Some(ObjectId("button".into()));
        let resolve = |_: &ObjectId| Some(owner);
        let mut snapshot = runtime.snapshot().unwrap().clone();
        let saved = runtime.checkpoint(identify, 65536).unwrap();
        let json = saved.to_json(65536).unwrap();
        let mut loaded = SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        graph
            .remove_component::<crate::UiTextAlignment>(owner)
            .unwrap();
        graph.remove_component::<crate::UiScroll>(owner).unwrap();
        graph.remove_component::<crate::UiControl>(owner).unwrap();
        let restored = loaded.prepare(&graph, resolve, 4, 65536).unwrap();
        assert_eq!(restored.snapshot(), Some(&snapshot));
        loaded.elements[0]
            .layout
            .as_mut()
            .unwrap()
            .scroll
            .as_mut()
            .unwrap()
            .zoom = 0.;
        assert!(loaded.prepare(&graph, resolve, 4, 65536).is_err());
        snapshot.elements[0].selected = Some(false);
        let saved = snapshot.checkpoint(identify, 65536).unwrap();
        assert_eq!(saved.prepare(&graph, resolve, 4, 65536).unwrap(), snapshot);
    }

    #[test]
    fn immutable_layout_keeps_painter_order_text_and_old_descriptors_with_fresh_handles() {
        let mut source = SceneGraph::new(4);
        let mut originals = Vec::new();
        for name in ["first", "second"] {
            let node = source.spawn(None, Transform::default()).unwrap();
            let mut descriptor = element(Some(name));
            descriptor.text = Some(crate::UiText {
                font: "font.logical".into(),
                content: format!("Текст {name}"),
                size: 14.,
                color: [1.; 4],
            });
            source.insert_component(node, descriptor).unwrap();
            originals.push(node);
        }
        let snapshot = crate::extract_scene_ui(&source, [100.; 2], 4).unwrap();
        let identify = |node| {
            originals
                .iter()
                .position(|old| *old == node)
                .map(|i| ObjectId(format!("owner-{i}")))
        };
        let saved = snapshot.checkpoint(identify, 100000).unwrap();
        let json = saved.to_json(100000).unwrap();
        let saved = SceneUiSnapshotCheckpoint::from_json(&json, 100000).unwrap();
        let mut target = SceneGraph::new(4);
        let second = target.spawn(None, Transform::default()).unwrap();
        let first = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(first, element(Some("changed")))
            .unwrap();
        target
            .insert_component(second, element(Some("changed")))
            .unwrap();
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "owner-0" => Some(first),
            "owner-1" => Some(second),
            _ => None,
        };
        let restored = saved.prepare(&target, resolve, 4, 100000).unwrap();
        assert_eq!(restored.elements[0].owner, first);
        assert_eq!(restored.elements[1].owner, second);
        assert_eq!(
            restored.elements[0].descriptor.action.as_deref(),
            Some("first")
        );
        assert_eq!(
            restored
                .checkpoint(
                    |node| if node == first {
                        Some(ObjectId("owner-0".into()))
                    } else if node == second {
                        Some(ObjectId("owner-1".into()))
                    } else {
                        None
                    },
                    100000
                )
                .unwrap()
                .to_json(100000)
                .unwrap(),
            json
        );
        assert!(saved.prepare(&target, |_| None, 4, 100000).is_err());
        assert!(saved.prepare(&target, |_| Some(first), 4, 100000).is_err());
        assert!(saved.prepare(&target, resolve, 1, 100000).is_err());
        assert!(SceneUiSnapshotCheckpoint::from_json(&json, json.len() - 1).is_err());
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["id"] = serde_json::json!(9);
        let bad = SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).unwrap();
        assert!(bad.prepare(&target, resolve, 4, 100000).is_err());
    }

    #[test]
    fn checkpoints_preserve_text_effects_and_legacy_json_omits_the_new_fields() {
        let mut graph = SceneGraph::new(2);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("next"));
        value.text = Some(crate::UiText {
            font: "font.logical".into(),
            content: "Текст".into(),
            size: 14.,
            color: [1.0, 0.5, 0.25, 1.0],
        });
        graph.insert_component(owner, value).unwrap();
        graph
            .insert_component(
                owner,
                crate::UiTextShadow {
                    offset: [2.0, -3.0],
                    color: [0.25, 0.5, 0.75, 0.5],
                },
            )
            .unwrap();
        graph
            .insert_component(
                owner,
                crate::UiTextOutline {
                    color: [0.0, 0.0, 0.0, 0.75],
                    distance: 2.0,
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&graph, [100.0; 2], 4).unwrap();
        let id = ObjectId("text".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let json = saved.to_json(100000).unwrap();
        assert!(json.contains("\"text_shadow\""));
        assert!(json.contains("\"text_outline\""));
        let restored = saved.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(
            restored.elements[0].text_shadow,
            snapshot.elements[0].text_shadow
        );
        assert_eq!(
            restored.elements[0].text_outline,
            snapshot.elements[0].text_outline
        );

        // Runtime checkpoints capture and validate the same accepted effects.
        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&graph, [100.0; 2]).unwrap();
        let checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let runtime_json = checkpoint.to_json(100000).unwrap();
        assert!(runtime_json.contains("\"text_shadow\""));
        let loaded = SceneUiCheckpoint::from_json(&runtime_json, 100000).unwrap();
        let restored_runtime = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());

        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["text_shadow"]["offset"][0] = serde_json::json!(2048.0);
        let bad = SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).unwrap();
        assert!(bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err());
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["text_outline"]["distance"] = serde_json::json!(0.25);
        let bad = SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).unwrap();
        assert!(bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err());

        // A legacy scene carries no new JSON keys and roundtrips unchanged.
        let mut legacy_graph = SceneGraph::new(1);
        let legacy_owner = legacy_graph.spawn(None, Transform::default()).unwrap();
        legacy_graph
            .insert_component(legacy_owner, element(Some("legacy")))
            .unwrap();
        let legacy = crate::extract_scene_ui(&legacy_graph, [100.0; 2], 4).unwrap();
        assert!(legacy.elements[0].text_shadow.is_none());
        assert!(legacy.elements[0].text_outline.is_none());
        let saved = legacy
            .checkpoint(|_| Some(ObjectId("legacy".into())), 100000)
            .unwrap();
        let json = saved.to_json(100000).unwrap();
        assert!(!json.contains("text_shadow"));
        assert!(!json.contains("text_outline"));
        let restored = saved
            .prepare(&legacy_graph, |_| Some(legacy_owner), 4, 100000)
            .unwrap();
        assert_eq!(restored, legacy);
    }

    #[test]
    fn checkpoints_preserve_text_spacing_and_reject_invalid_values() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("next"));
        value.text = Some(crate::UiText {
            font: "font.logical".into(),
            content: "Текст".into(),
            size: 14.,
            color: [1.; 4],
        });
        graph.insert_component(owner, value).unwrap();
        let spacing = crate::UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 1.5,
            character_spacing: 2.5,
        };
        graph.insert_component(owner, spacing).unwrap();
        let snapshot = crate::extract_scene_ui(&graph, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements[0].text_spacing, Some(spacing));
        let id = ObjectId("text".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let json = saved.to_json(100000).unwrap();
        assert!(json.contains("\"text_spacing\""));
        assert!(
            !json.contains("word_spacing"),
            "zero word spacing keeps legacy text_spacing wire exact"
        );
        let loaded = SceneUiSnapshotCheckpoint::from_json(&json, 100000).unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(restored.elements[0].text_spacing, Some(spacing));

        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&graph, [100.0; 2]).unwrap();
        let runtime_checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let runtime_json = runtime_checkpoint.to_json(100000).unwrap();
        assert!(runtime_json.contains("\"text_spacing\""));
        let loaded_runtime = SceneUiCheckpoint::from_json(&runtime_json, 100000).unwrap();
        let restored_runtime = loaded_runtime
            .prepare(&graph, |_| Some(owner), 4, 100000)
            .unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());

        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["layout"]["text_spacing"]["line_spacing"] =
            serde_json::json!(9.0);
        let bad = SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).unwrap();
        assert!(bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err());
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["layout"]["text_spacing"]["character_spacing"] =
            serde_json::json!(-11.0);
        let bad = SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).unwrap();
        assert!(bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err());

        // Non-zero word spacing is serialized, validated and restored.
        let worded = crate::UiTextSpacing {
            word_spacing: 4.0,
            ..spacing
        };
        graph.insert_component(owner, worded).unwrap();
        let worded_snapshot = crate::extract_scene_ui(&graph, [100.0; 2], 4).unwrap();
        assert_eq!(worded_snapshot.elements[0].text_spacing, Some(worded));
        let worded_saved = worded_snapshot
            .checkpoint(|_| Some(id.clone()), 100000)
            .unwrap();
        let worded_json = worded_saved.to_json(100000).unwrap();
        assert!(worded_json.contains("\"word_spacing\""));
        let restored = SceneUiSnapshotCheckpoint::from_json(&worded_json, 100000)
            .unwrap()
            .prepare(&graph, |_| Some(owner), 4, 100000)
            .unwrap();
        assert_eq!(restored, worded_snapshot);
        assert_eq!(restored.elements[0].text_spacing, Some(worded));
        let mut bad: serde_json::Value = serde_json::from_str(&worded_json).unwrap();
        bad["layout"]["elements"][0]["layout"]["text_spacing"]["word_spacing"] =
            serde_json::json!(51.0);
        let bad = SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).unwrap();
        assert!(bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err());
        // A payload without word_spacing restores the zero default.
        let mut legacy_word: serde_json::Value = serde_json::from_str(&worded_json).unwrap();
        legacy_word["layout"]["elements"][0]["layout"]["text_spacing"]
            .as_object_mut()
            .unwrap()
            .remove("word_spacing");
        let restored = SceneUiSnapshotCheckpoint::from_json(&legacy_word.to_string(), 100000)
            .unwrap()
            .prepare(&graph, |_| Some(owner), 4, 100000)
            .unwrap();
        assert_eq!(restored.elements[0].text_spacing, Some(spacing));
        graph.insert_component(owner, spacing).unwrap();

        // A checkpoint keeps captured spacing even when the live component is
        // gone, and old payloads without the key still restore as legacy None.
        graph
            .remove_component::<crate::UiTextSpacing>(owner)
            .unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].text_spacing, Some(spacing));
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["layout"]["elements"][0]["layout"]
            .as_object_mut()
            .unwrap()
            .remove("text_spacing");
        let legacy = SceneUiSnapshotCheckpoint::from_json(&legacy.to_string(), 100000).unwrap();
        let restored = legacy.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].text_spacing, None);
    }

    #[test]
    fn checkpoints_preserve_text_best_fit_descriptor_only_and_reject_invalid_values() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("next"));
        value.text = Some(crate::UiText {
            font: "font.logical".into(),
            content: "Текст".into(),
            size: 14.,
            color: [1.; 4],
        });
        graph.insert_component(owner, value).unwrap();
        let best_fit = crate::UiTextBestFit {
            min_size: 10.,
            max_size: 24.,
        };
        graph.insert_component(owner, best_fit).unwrap();
        let snapshot = crate::extract_scene_ui(&graph, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements[0].text_best_fit, Some(best_fit));
        let id = ObjectId("text".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let json = saved.to_json(100000).unwrap();
        assert!(json.contains("\"text_best_fit\""));
        // Descriptor bounds only: no resolved font size is checkpointed.
        assert!(!json.contains("\"font_size\""));
        let loaded = SceneUiSnapshotCheckpoint::from_json(&json, 100000).unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(restored.elements[0].text_best_fit, Some(best_fit));

        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&graph, [100.0; 2]).unwrap();
        let runtime_checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let runtime_json = runtime_checkpoint.to_json(100000).unwrap();
        assert!(runtime_json.contains("\"text_best_fit\""));
        let loaded_runtime = SceneUiCheckpoint::from_json(&runtime_json, 100000).unwrap();
        let restored_runtime = loaded_runtime
            .prepare(&graph, |_| Some(owner), 4, 100000)
            .unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());
        assert_eq!(
            restored_runtime.snapshot().unwrap().elements[0].text_best_fit,
            Some(best_fit)
        );

        for (field, value) in [
            ("min_size", serde_json::json!(0.5)),
            ("max_size", serde_json::json!(129.0)),
            ("min_size", serde_json::json!(30.0)),
            ("max_size", serde_json::json!("NaN")),
        ] {
            let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
            bad["layout"]["elements"][0]["layout"]["text_best_fit"][field] = value;
            let rejected = match SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000) {
                Ok(bad) => bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err(),
                Err(_) => true,
            };
            assert!(rejected, "invalid {field} must reject");
        }
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["layout"]["text_best_fit"]["enabled"] =
            serde_json::json!(true);
        assert!(SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).is_err());

        // A checkpoint keeps the captured descriptor even when the live
        // component is gone, and old payloads without the key stay legacy None.
        graph
            .remove_component::<crate::UiTextBestFit>(owner)
            .unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].text_best_fit, Some(best_fit));
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["layout"]["elements"][0]["layout"]
            .as_object_mut()
            .unwrap()
            .remove("text_best_fit");
        let legacy = SceneUiSnapshotCheckpoint::from_json(&legacy.to_string(), 100000).unwrap();
        let restored = legacy.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].text_best_fit, None);
    }

    #[test]
    fn checkpoints_preserve_text_overflow_descriptor_only_and_reject_invalid_values() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("next"));
        value.text = Some(crate::UiText {
            font: "font.logical".into(),
            content: "Текст".into(),
            size: 14.,
            color: [1.; 4],
        });
        graph.insert_component(owner, value).unwrap();
        let overflow = crate::UiTextOverflow {
            max_lines: 2,
            ellipsis: false,
        };
        graph.insert_component(owner, overflow).unwrap();
        let snapshot = crate::extract_scene_ui(&graph, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements[0].text_overflow, Some(overflow));
        let id = ObjectId("text".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let json = saved.to_json(100000).unwrap();
        assert!(json.contains("\"text_overflow\""));
        assert!(json.contains("\"max_lines\":2"));
        // Only the descriptor is checkpointed; visible text, line count and
        // truncation are re-derived by `prepare_ui_text*`.
        assert!(!json.contains("visible_text"));
        assert!(!json.contains("line_count"));
        assert!(!json.contains("truncated"));
        let loaded = SceneUiSnapshotCheckpoint::from_json(&json, 100000).unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(restored.elements[0].text_overflow, Some(overflow));

        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&graph, [100.0; 2]).unwrap();
        let runtime_checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let runtime_json = runtime_checkpoint.to_json(100000).unwrap();
        assert!(runtime_json.contains("\"text_overflow\""));
        let loaded_runtime = SceneUiCheckpoint::from_json(&runtime_json, 100000).unwrap();
        let restored_runtime = loaded_runtime
            .prepare(&graph, |_| Some(owner), 4, 100000)
            .unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());
        assert_eq!(
            restored_runtime.snapshot().unwrap().elements[0].text_overflow,
            Some(overflow)
        );

        for (field, value) in [
            ("max_lines", serde_json::json!(0)),
            ("max_lines", serde_json::json!(17)),
            ("max_lines", serde_json::json!(255)),
            ("max_lines", serde_json::json!("NaN")),
            ("ellipsis", serde_json::json!(3)),
        ] {
            let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
            bad["layout"]["elements"][0]["layout"]["text_overflow"][field] = value;
            let rejected = match SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000) {
                Ok(bad) => bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err(),
                Err(_) => true,
            };
            assert!(rejected, "invalid {field} must reject");
        }
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["layout"]["text_overflow"]["enabled"] =
            serde_json::json!(true);
        assert!(SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).is_err());

        // A checkpoint keeps the captured descriptor even when the live
        // component is gone, and old payloads without the key stay legacy None.
        graph
            .remove_component::<crate::UiTextOverflow>(owner)
            .unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].text_overflow, Some(overflow));
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["layout"]["elements"][0]["layout"]
            .as_object_mut()
            .unwrap()
            .remove("text_overflow");
        let legacy = SceneUiSnapshotCheckpoint::from_json(&legacy.to_string(), 100000).unwrap();
        let restored = legacy.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].text_overflow, None);

        // A scene without the component writes no key and roundtrips exactly.
        let mut plain = SceneGraph::new(1);
        let plain_owner = plain.spawn(None, Transform::default()).unwrap();
        plain
            .insert_component(plain_owner, element(Some("legacy")))
            .unwrap();
        let legacy_snapshot = crate::extract_scene_ui(&plain, [100.0; 2], 4).unwrap();
        assert!(legacy_snapshot.elements[0].text_overflow.is_none());
        let plain_saved = legacy_snapshot
            .checkpoint(|_| Some(ObjectId("legacy".into())), 100000)
            .unwrap();
        let plain_json = plain_saved.to_json(100000).unwrap();
        assert!(!plain_json.contains("text_overflow"));
        let restored = plain_saved
            .prepare(&plain, |_| Some(plain_owner), 4, 100000)
            .unwrap();
        assert_eq!(restored, legacy_snapshot);
    }

    #[test]
    fn checkpoints_preserve_aspect_ratio_fitter_descriptor_and_restore_fitted_rect() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("fit"));
        value.origin = [0.0, 0.0];
        value.size = [0.25, 0.5];
        graph.insert_component(owner, value).unwrap();
        let fitter = crate::UiAspectRatioFitter {
            aspect_ratio: 2.0,
            mode: crate::UiAspectMode::FitInParent,
        };
        graph.insert_component(owner, fitter).unwrap();
        let viewport = [1000.0, 800.0];
        let snapshot = crate::extract_scene_ui(&graph, viewport, 4).unwrap();
        assert_eq!(snapshot.elements[0].rect, [0.0, 150.0, 1000.0, 500.0]);
        assert_eq!(snapshot.elements[0].aspect_ratio_fitter, Some(fitter));

        let id = ObjectId("aspect".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let json = saved.to_json(100000).unwrap();
        assert!(json.contains("\"aspect_ratio_fitter\""));
        assert!(json.contains("\"aspect_ratio\":2.0"));
        assert!(json.contains("\"mode\":\"fit_in_parent\""));
        // Only the descriptor is stored; the resolved fitted rect remains the
        // regular snapshot rect/clip derived at extraction (no extra key).
        assert!(!json.contains("fitted_rect"));
        let loaded = SceneUiSnapshotCheckpoint::from_json(&json, 100000).unwrap();
        let restored = loaded.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(restored.elements[0].rect, [0.0, 150.0, 1000.0, 500.0]);
        assert_eq!(restored.elements[0].clip, snapshot.elements[0].clip);
        assert_eq!(restored.elements[0].aspect_ratio_fitter, Some(fitter));

        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&graph, viewport).unwrap();
        let runtime_checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100000).unwrap();
        let runtime_json = runtime_checkpoint.to_json(100000).unwrap();
        assert!(runtime_json.contains("\"aspect_ratio_fitter\""));
        let loaded_runtime = SceneUiCheckpoint::from_json(&runtime_json, 100000).unwrap();
        let restored_runtime = loaded_runtime
            .prepare(&graph, |_| Some(owner), 4, 100000)
            .unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());
        let admitted = crate::extract_scene_ui(&graph, viewport, 4).unwrap();
        assert!(restored_runtime.snapshot_matches_layout(&admitted));

        for (field, value) in [
            ("aspect_ratio", serde_json::json!(0.0)),
            ("aspect_ratio", serde_json::json!(0.009)),
            ("aspect_ratio", serde_json::json!(10000.1)),
            ("aspect_ratio", serde_json::json!("NaN")),
            ("mode", serde_json::json!("stretch")),
        ] {
            let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
            bad["layout"]["elements"][0]["layout"]["aspect_ratio_fitter"][field] = value;
            let rejected = match SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000) {
                Ok(bad) => bad.prepare(&graph, |_| Some(owner), 4, 100000).is_err(),
                Err(_) => true,
            };
            assert!(rejected, "invalid {field} must reject");
        }
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["layout"]["aspect_ratio_fitter"]["enabled"] =
            serde_json::json!(true);
        assert!(SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100000).is_err());
    }

    #[test]
    fn legacy_checkpoints_without_aspect_ratio_fitter_keep_none_and_plain_wire_exact() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("fit"));
        value.size = [0.25, 0.5];
        graph.insert_component(owner, value).unwrap();
        graph
            .insert_component(
                owner,
                crate::UiAspectRatioFitter {
                    aspect_ratio: 2.0,
                    mode: crate::UiAspectMode::FitInParent,
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&graph, [1000.0, 800.0], 4).unwrap();
        let saved = snapshot
            .checkpoint(|_| Some(ObjectId("aspect".into())), 100000)
            .unwrap();
        let json = saved.to_json(100000).unwrap();
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["layout"]["elements"][0]["layout"]
            .as_object_mut()
            .unwrap()
            .remove("aspect_ratio_fitter");
        let legacy = SceneUiSnapshotCheckpoint::from_json(&legacy.to_string(), 100000).unwrap();
        let restored = legacy.prepare(&graph, |_| Some(owner), 4, 100000).unwrap();
        assert_eq!(restored.elements[0].aspect_ratio_fitter, None);
        // A legacy payload keeps its saved extracted geometry untouched.
        assert_eq!(restored.elements[0].rect, [0.0, 150.0, 1000.0, 500.0]);

        let mut plain = SceneGraph::new(1);
        let plain_owner = plain.spawn(None, Transform::default()).unwrap();
        plain
            .insert_component(plain_owner, element(Some("plain")))
            .unwrap();
        let plain_snapshot = crate::extract_scene_ui(&plain, [1000.0, 800.0], 4).unwrap();
        let plain_json = plain_snapshot
            .checkpoint(|_| Some(ObjectId("plain".into())), 100000)
            .unwrap()
            .to_json(100000)
            .unwrap();
        assert!(!plain_json.contains("aspect_ratio_fitter"));
        let plain_restored = SceneUiSnapshotCheckpoint::from_json(&plain_json, 100000)
            .unwrap()
            .prepare(&plain, |_| Some(plain_owner), 4, 100000)
            .unwrap();
        assert_eq!(plain_restored, plain_snapshot);
    }

    #[test]
    fn checkpoint_preserves_navigation_mode() {
        let mut source = SceneGraph::new(1);
        let owner = source.spawn(None, Transform::default()).unwrap();
        source
            .insert_component(owner, element(Some("button")))
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&source, [100.0; 2]).unwrap();
        assert!(ui.focus_owner(owner));
        ui.toggle_keyboard_navigation();
        assert!(ui.keyboard_navigation_active());
        let id = ObjectId("button".into());
        let saved = ui
            .checkpoint(|node| (node == owner).then(|| id.clone()), 65536)
            .unwrap();
        let mut target = SceneGraph::new(2);
        let fresh = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(fresh, element(Some("button")))
            .unwrap();
        let restored = saved
            .prepare(&target, |key| (key == &id).then_some(fresh), 1, 65536)
            .unwrap();
        assert!(restored.keyboard_navigation_active());
    }

    #[test]
    fn fresh_scene_restores_pointer_and_key_hold_and_reconciles_pending_action_change() {
        let mut source = SceneGraph::new(2);
        let owner = source.spawn(None, Transform::default()).unwrap();
        source
            .insert_component(owner, element(Some("old")))
            .unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&source, [100.; 2]).unwrap();
        ui.pointer_move(Some([50.; 2]));
        ui.pointer_press().unwrap();
        ui.key_press();
        // Pending authoring revision must not overwrite the accepted input snapshot.
        source
            .component_mut::<crate::UiElement>(owner)
            .unwrap()
            .unwrap()
            .action = Some("new".into());
        let id = ObjectId("button".into());
        let saved = ui
            .checkpoint(|n| (n == owner).then(|| id.clone()), 65536)
            .unwrap();
        let json = saved.to_json(65536).unwrap();
        let saved = SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        let mut target = SceneGraph::new(3);
        let _padding = target.spawn(None, Transform::default()).unwrap();
        let fresh = target.spawn(None, Transform::default()).unwrap();
        target
            .insert_component(fresh, element(Some("new")))
            .unwrap();
        let mut restored = saved
            .prepare(&target, |key| (key == &id).then_some(fresh), 2, 65536)
            .unwrap();
        assert_eq!(
            restored
                .checkpoint(|_| Some(id.clone()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            json
        );
        assert_eq!(
            ui.pointer_press().unwrap(),
            restored.pointer_press().unwrap()
        );
        assert_eq!(
            ui.key_release().unwrap().action,
            restored.key_release().unwrap().action
        );
        assert_eq!(ui.pointer_release().1.unwrap().action, "old");
        let event = restored.pointer_release().1.unwrap();
        assert_eq!(event.owner, fresh);
        assert_eq!(event.action, "old");
        ui.pointer_press().unwrap();
        restored.pointer_press().unwrap();
        ui.key_press();
        restored.key_press();
        ui.refresh(&source, [200.; 2]).unwrap();
        restored.refresh(&target, [200.; 2]).unwrap();
        assert!(ui.pointer_release().1.is_none());
        assert!(restored.pointer_release().1.is_none());
        assert!(ui.key_release().is_none());
        assert!(restored.key_release().is_none());
        assert_eq!(
            ui.checkpoint(|_| Some(id.clone()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            restored
                .checkpoint(|_| Some(id.clone()), 65536)
                .unwrap()
                .to_json(65536)
                .unwrap()
        );
        assert!(saved.prepare(&target, |_| None, 2, 65536).is_err());
        assert!(saved.prepare(&target, |_| Some(fresh), 0, 65536).is_err());
        assert!(SceneUiCheckpoint::from_json(&json, 1).is_err());
        let mut bad = saved.clone();
        bad.pointer.held = false;
        assert!(bad.prepare(&target, |_| Some(fresh), 2, 65536).is_err());
        let mut bad = saved;
        bad.next = 1;
        assert!(bad.prepare(&target, |_| Some(fresh), 2, 65536).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one round trip covers live state, immutable layout, tamper and legacy JSON"
    )]
    fn canvas_group_effect_survives_checkpoint_round_trip() {
        let mut source = SceneGraph::new(4);
        let root = source.spawn(None, Transform::default()).unwrap();
        source.insert_component(root, element(None)).unwrap();
        let child = source.spawn(Some(root), Transform::default()).unwrap();
        source
            .insert_component(child, element(Some("child")))
            .unwrap();
        source
            .insert_component(
                root,
                crate::ui_scene::UiCanvasGroup {
                    alpha: 0.5,
                    interactable: false,
                    blocks_raycasts: false,
                    ignore_parent_groups: false,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(4);
        ui.refresh(&source, [100., 100.]).unwrap();
        let snapshot = ui.snapshot().unwrap().clone();
        assert_eq!(snapshot.elements.len(), 2);
        assert_eq!(snapshot.elements[0].owner, root);
        assert_eq!(snapshot.elements[0].group_alpha, 0.5);
        assert_eq!(snapshot.elements[0].descriptor.color[3], 0.5);
        assert!(!snapshot.elements[0].interactable);
        assert!(!snapshot.elements[0].blocks_raycasts);
        assert_eq!(snapshot.elements[1].owner, child);
        assert_eq!(snapshot.elements[1].descriptor.color[3], 0.5);
        assert!(!snapshot.elements[1].interactable);
        assert!(!snapshot.elements[1].blocks_raycasts);

        let identify = |node: NodeId| match node {
            node if node == root => Some(ObjectId("root".into())),
            node if node == child => Some(ObjectId("child".into())),
            _ => None,
        };
        let saved = ui.checkpoint(identify, 65536).unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"interactable\":false"));
        assert!(json.contains("\"blocks_raycasts\":false"));
        assert!(json.contains(&format!("\"group_alpha\":{}", 0.5_f32.to_bits())));
        let saved = SceneUiCheckpoint::from_json(&json, 65536).unwrap();
        let mut target = SceneGraph::new(4);
        let fresh_root = target.spawn(None, Transform::default()).unwrap();
        let fresh_child = target
            .spawn(Some(fresh_root), Transform::default())
            .unwrap();
        target.insert_component(fresh_root, element(None)).unwrap();
        target
            .insert_component(fresh_child, element(Some("child")))
            .unwrap();
        let resolve = |key: &ObjectId| match key.0.as_str() {
            "root" => Some(fresh_root),
            "child" => Some(fresh_child),
            _ => None,
        };
        let restored = saved.prepare(&target, resolve, 4, 65536).unwrap();
        let mut expected = snapshot.clone();
        expected.elements[0].owner = fresh_root;
        expected.elements[1].owner = fresh_child;
        assert_eq!(restored.snapshot(), Some(&expected));
        assert_eq!(restored.pointer_target([50., 50.]), None);
        assert!(restored.pointer_regions().next().is_none());
        let fresh_identify = |node: NodeId| {
            if node == fresh_root {
                Some(ObjectId("root".into()))
            } else if node == fresh_child {
                Some(ObjectId("child".into()))
            } else {
                None
            }
        };
        assert_eq!(
            restored
                .checkpoint(fresh_identify, 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            json
        );

        // The immutable accepted snapshot keeps the group fields as well.
        let accepted = snapshot.checkpoint(identify, 100000).unwrap();
        let accepted_json = accepted.to_json(100000).unwrap();
        let accepted = SceneUiSnapshotCheckpoint::from_json(&accepted_json, 100000).unwrap();
        assert_eq!(
            accepted.prepare(&target, resolve, 4, 100000).unwrap(),
            expected
        );

        // A malformed persisted alpha is rejected before acceptance.
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["elements"][0]["group_alpha"] = serde_json::json!(1.5_f32.to_bits());
        let bad = SceneUiCheckpoint::from_json(&bad.to_string(), 65536).unwrap();
        assert!(bad.prepare(&target, resolve, 4, 65536).is_err());

        // Legacy checkpoints with no canvas groups keep the old JSON shape:
        // default interaction flags and alpha are skipped.
        let mut legacy = SceneGraph::new(2);
        let legacy_root = legacy.spawn(None, Transform::default()).unwrap();
        legacy.insert_component(legacy_root, element(None)).unwrap();
        let mut legacy_ui = SceneUiRuntime::new(2);
        legacy_ui.refresh(&legacy, [100., 100.]).unwrap();
        let legacy_saved = legacy_ui
            .checkpoint(|_| Some(ObjectId("root".into())), 65536)
            .unwrap();
        let legacy_json = legacy_saved.to_json(65536).unwrap();
        assert!(!legacy_json.contains("interactable"));
        assert!(!legacy_json.contains("blocks_raycasts"));
        assert!(!legacy_json.contains("group_alpha"));
        let legacy_saved = SceneUiCheckpoint::from_json(&legacy_json, 65536).unwrap();
        let restored_legacy = legacy_saved
            .prepare(&target, |_| Some(fresh_root), 4, 65536)
            .unwrap();
        let restored_snapshot = restored_legacy.snapshot().unwrap();
        assert_eq!(restored_snapshot.elements[0].group_alpha, 1.0);
        assert!(restored_snapshot.elements[0].interactable);
        assert!(restored_snapshot.elements[0].blocks_raycasts);
    }

    #[test]
    fn button_transition_state_roundtrips_and_legacy_checkpoints_default_it() {
        use crate::ui_scene::{UiButtonTransition, UiButtonVisualState};

        let style = UiButtonTransition {
            normal_color: [0.0, 0.0, 0.0, 1.0],
            hover_color: [1.0, 0.0, 0.0, 1.0],
            pressed_color: [0.0, 1.0, 0.0, 1.0],
            disabled_color: [0.0, 0.0, 1.0, 0.5],
            fade_duration: 1.0,
        };
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        graph
            .insert_component(owner, element(Some("play")))
            .unwrap();
        graph.insert_component(owner, style).unwrap();
        let mut ui = SceneUiRuntime::new(2);
        ui.refresh(&graph, [100.; 2]).unwrap();
        ui.pointer_move(Some([50.; 2]));
        ui.update_hover(&graph, 0.25).unwrap();
        assert!((ui.button_color(owner).unwrap()[0] - 0.25).abs() < 1e-6);

        let id = ObjectId("play".into());
        let identify = |node: NodeId| (node == owner).then(|| id.clone());
        let resolve = |key: &ObjectId| (key == &id).then_some(owner);
        let saved = ui.checkpoint(identify, 65536).unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("\"button\":"));
        assert!(json.contains("\"state\":\"hovered\""));

        let mut restored = SceneUiCheckpoint::from_json(&json, 65536)
            .unwrap()
            .prepare(&graph, resolve, 2, 65536)
            .unwrap();
        assert_eq!(restored.snapshot(), ui.snapshot());
        assert_eq!(
            restored.button_visual_state(owner),
            Some(UiButtonVisualState::Hovered)
        );
        assert_eq!(restored.button_color(owner), ui.button_color(owner));
        assert_eq!(
            restored
                .checkpoint(identify, 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            json
        );
        // Fade progress survives restore and keeps advancing.
        assert!(restored.advance_transitions(0.25));
        assert!((restored.button_color(owner).unwrap()[0] - 0.5).abs() < 1e-6);

        // Legacy checkpoint JSON without the optional button block still
        // prepares and keeps the already-blended descriptor colour.
        let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy["elements"][0]
            .as_object_mut()
            .unwrap()
            .remove("button");
        let legacy_saved = SceneUiCheckpoint::from_json(&legacy.to_string(), 65536).unwrap();
        let legacy_restored = legacy_saved.prepare(&graph, resolve, 2, 65536).unwrap();
        assert_eq!(legacy_restored.snapshot(), ui.snapshot());
        assert!(legacy_restored.button_visual_state(owner).is_none());
        assert!(legacy_restored.button_color(owner).is_none());
        let legacy_snapshot = legacy_restored.snapshot().unwrap().clone();
        assert_eq!(
            legacy_snapshot.elements[0].descriptor.color,
            ui.snapshot().unwrap().elements[0].descriptor.color
        );

        // Malformed persisted button state is rejected before acceptance.
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["elements"][0]["button"]["elapsed"] = serde_json::json!(5.0_f32.to_bits());
        let bad = SceneUiCheckpoint::from_json(&bad.to_string(), 65536).unwrap();
        assert!(bad.prepare(&graph, resolve, 2, 65536).is_err());
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["elements"][0]["button"]["current"][0] = serde_json::json!((-0.5_f32).to_bits());
        let bad = SceneUiCheckpoint::from_json(&bad.to_string(), 65536).unwrap();
        assert!(bad.prepare(&graph, resolve, 2, 65536).is_err());
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["elements"][0]["button"]["state"] = serde_json::json!("missing");
        assert!(SceneUiCheckpoint::from_json(&bad.to_string(), 65536).is_err());
        // A persisted state needs its style component in the restored scene.
        graph.remove_component::<UiButtonTransition>(owner).unwrap();
        assert!(saved.prepare(&graph, resolve, 2, 65536).is_err());
        graph.insert_component(owner, style).unwrap();

        // The immutable snapshot checkpoint and transition-free checkpoints
        // keep the legacy JSON shape (no optional button block).
        let accepted = ui.snapshot().unwrap().checkpoint(identify, 100000).unwrap();
        let accepted_json = accepted.to_json(100000).unwrap();
        assert!(!accepted_json.contains("\"button\":"));
        let accepted = SceneUiSnapshotCheckpoint::from_json(&accepted_json, 100000).unwrap();
        assert_eq!(
            accepted.prepare(&graph, resolve, 2, 100000).unwrap(),
            *ui.snapshot().unwrap()
        );
        let mut plain_graph = SceneGraph::new(1);
        let plain = plain_graph.spawn(None, Transform::default()).unwrap();
        plain_graph
            .insert_component(plain, element(Some("plain")))
            .unwrap();
        let mut plain_ui = SceneUiRuntime::new(1);
        plain_ui.refresh(&plain_graph, [100.; 2]).unwrap();
        let plain_json = plain_ui
            .checkpoint(|_| Some(ObjectId("plain".into())), 65536)
            .unwrap()
            .to_json(65536)
            .unwrap();
        assert!(!plain_json.contains("\"button\""));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one checkpoint round trip covers base image, restore and pointer leave"
    )]
    fn sprite_transition_checkpoint_stores_base_image_and_restores_state() {
        let mut graph = SceneGraph::new(5);
        for (name, uv_min, uv_max) in [
            ("normal", [0.0, 0.0], [0.5, 1.0]),
            ("hover", [0.5, 0.0], [1.0, 1.0]),
            ("pressed", [0.0, 0.0], [0.25, 1.0]),
        ] {
            let node = graph.spawn(None, Transform::default()).unwrap();
            graph
                .insert_component(
                    node,
                    crate::UiSpriteElement {
                        name: name.into(),
                        texture: "ui/atlas".into(),
                        uv_min,
                        uv_max,
                        borders: [0.0; 4],
                        source_size: None,
                        pixels_per_unit: None,
                    },
                )
                .unwrap();
        }
        let owner = graph.spawn(None, Transform::default()).unwrap();
        graph
            .insert_component(owner, element(Some("play")))
            .unwrap();
        graph
            .insert_component(
                owner,
                crate::UiImage {
                    texture: "ui/authored".into(),
                    tint: [0.5, 0.4, 0.3, 0.8],
                    ..Default::default()
                },
            )
            .unwrap();
        graph
            .insert_component(
                owner,
                crate::UiSpriteImage {
                    sprite: "normal".into(),
                },
            )
            .unwrap();
        graph
            .insert_component(
                owner,
                crate::UiSpriteTransition {
                    normal: "normal".into(),
                    hover: Some("hover".into()),
                    pressed: Some("pressed".into()),
                    disabled: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(5);
        ui.refresh(&graph, [100.; 2]).unwrap();
        ui.pointer_move(Some([50.; 2]));
        let hovered = ui.snapshot().unwrap().clone();
        assert_eq!(
            hovered.elements[0].image.as_ref().unwrap().uv_max,
            [1.0, 1.0]
        );
        assert_eq!(
            ui.sprite_transition_state(owner),
            Some(crate::UiButtonVisualState::Hovered)
        );

        let id = ObjectId("play".into());
        let identify = |node: NodeId| (node == owner).then(|| id.clone());
        let resolve = |key: &ObjectId| (key == &id).then_some(owner);
        let saved = ui.checkpoint(identify, 65536).unwrap();
        assert_eq!(
            saved.elements[0].image.as_ref().unwrap().uv_max,
            [0.5, 1.0],
            "checkpoint persists the base image, not the swapped state"
        );
        let json = saved.to_json(65536).unwrap();
        let mut restored = SceneUiCheckpoint::from_json(&json, 65536)
            .unwrap()
            .prepare(&graph, resolve, 5, 65536)
            .unwrap();
        assert_eq!(restored.snapshot(), Some(&hovered));
        assert_eq!(
            restored.sprite_transition_state(owner),
            Some(crate::UiButtonVisualState::Hovered)
        );
        assert_eq!(restored.sprite_transition_sprite(owner), Some("hover"));
        assert_eq!(
            restored.sprite_transition_image(owner),
            hovered.elements[0].image.as_ref()
        );
        assert_eq!(
            restored
                .checkpoint(identify, 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            json
        );
        // Restored state is live: pointer leave selects normal again.
        restored.pointer_move(None);
        assert_eq!(
            restored.sprite_transition_state(owner),
            Some(crate::UiButtonVisualState::Normal)
        );
        assert_eq!(
            restored.snapshot().unwrap().elements[0]
                .image
                .as_ref()
                .unwrap()
                .uv_max,
            [0.5, 1.0]
        );
    }
}
