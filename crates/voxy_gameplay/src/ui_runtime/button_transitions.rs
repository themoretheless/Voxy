//! Runtime button color-transition state applied to snapshot copies.

use super::*;
use crate::ui_scene::{UiButtonTransition, UiButtonVisualState};

/// Pointer/focus snapshot shared by button-colour and sprite transitions so
/// both derive exactly the same visual state.
struct VisualTargetContext {
    pointer_captured: Option<WidgetId>,
    pointer_hovered: Option<WidgetId>,
    focus_pressed: Option<WidgetId>,
    focus_hovered: Option<WidgetId>,
}

impl VisualTargetContext {
    fn capture(runtime: &SceneUiRuntime) -> Self {
        let focus = runtime.focus.checkpoint();
        Self {
            pointer_captured: runtime
                .pointer
                .captured()
                .filter(|_| runtime.pointer.held()),
            pointer_hovered: runtime.pointer.hovered(),
            focus_pressed: focus.pressed,
            focus_hovered: if runtime.keyboard_navigation {
                focus.focus
            } else {
                None
            },
        }
    }

    fn target(&self, element: &crate::UiElementSnapshot, id: WidgetId) -> UiButtonVisualState {
        if !element.interactive() {
            UiButtonVisualState::Disabled
        } else if self.pointer_captured == Some(id) || self.focus_pressed == Some(id) {
            UiButtonVisualState::Pressed
        } else if self.pointer_hovered == Some(id) || self.focus_hovered == Some(id) {
            UiButtonVisualState::Hovered
        } else {
            UiButtonVisualState::Normal
        }
    }
}

/// Runtime-only state for one [`UiButtonTransition`] owner. `current` is the
/// colour blended into the accepted snapshot (before CanvasGroup alpha);
/// `from`/`to`/`elapsed` describe the active linear fade.
#[derive(Clone, Copy, Debug)]
pub(super) struct ButtonTransitionState {
    pub(super) style: UiButtonTransition,
    pub(super) target: UiButtonVisualState,
    pub(super) current: [f32; 4],
    pub(super) from: [f32; 4],
    pub(super) to: [f32; 4],
    pub(super) elapsed: f32,
    pub(super) duration: f32,
}

impl ButtonTransitionState {
    fn new(style: UiButtonTransition) -> Self {
        let normal = style.normal_color;
        Self {
            style,
            target: UiButtonVisualState::Normal,
            current: normal,
            from: normal,
            to: normal,
            elapsed: 0.0,
            duration: style.fade_duration,
        }
    }

    /// Jumps to `state` without a fade, used on first admission.
    fn snap_to(&mut self, state: UiButtonVisualState) {
        let color = self.style.color_for(state);
        self.target = state;
        self.current = color;
        self.from = color;
        self.to = color;
        self.elapsed = 0.0;
        self.duration = self.style.fade_duration;
    }

    /// Adopts an edited style while retaining the current blended colour.
    fn adopt_style(&mut self, style: UiButtonTransition) {
        if self.style == style {
            return;
        }
        self.style = style;
        self.duration = style.fade_duration;
        if self.elapsed >= self.duration {
            self.elapsed = self.duration;
            self.current = self.to;
        }
    }

    /// Retargets the fade. Returns whether the rendered colour changed
    /// immediately (true when the new target equals the current colour or the
    /// fade duration is zero).
    fn retarget(&mut self, target: UiButtonVisualState) -> bool {
        let color = self.style.color_for(target);
        if self.target == target && self.to == color {
            return false;
        }
        self.target = target;
        let duration = self.style.fade_duration;
        if duration <= 0.0 || self.current == color {
            self.current = color;
            self.from = color;
            self.to = color;
            self.elapsed = 0.0;
            self.duration = duration;
            true
        } else {
            self.from = self.current;
            self.to = color;
            self.elapsed = 0.0;
            self.duration = duration;
            false
        }
    }

    /// Advances the active linear fade by `dt` seconds and returns whether the
    /// rendered colour changed.
    fn advance(&mut self, dt: f32) -> bool {
        if self.elapsed >= self.duration {
            return false;
        }
        self.elapsed = (self.elapsed + dt).min(self.duration);
        let t = if self.duration > 0.0 {
            (self.elapsed / self.duration).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let next = if self.elapsed >= self.duration {
            self.to
        } else {
            std::array::from_fn(|channel| {
                self.from[channel] + (self.to[channel] - self.from[channel]) * t
            })
        };
        let changed = next != self.current;
        self.current = next;
        changed
    }
}

impl SceneUiRuntime {
    /// Current snapshot fill colour applied to a [`UiButtonTransition`] owner.
    /// This is `descriptor.color` of the accepted snapshot element, including
    /// any effective `UiCanvasGroup` alpha, or `None` when the owner has no
    /// admitted transition. Hosts that merge runtime state into an authored
    /// layout (instead of drawing `snapshot()` directly) can copy this colour.
    #[must_use]
    pub fn button_color(&self, owner: NodeId) -> Option<[f32; 4]> {
        let snapshot = self.snapshot.as_ref()?;
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)?;
        self.button_transitions
            .contains_key(&owner)
            .then_some(element.descriptor.color)
    }
    /// Target [`UiButtonVisualState`] of a `UiButtonTransition` owner, or
    /// `None` when the owner has no admitted transition. During a fade this is
    /// the state being faded towards; the rendered colour is
    /// [`Self::button_color`].
    #[must_use]
    pub fn button_visual_state(&self, owner: NodeId) -> Option<UiButtonVisualState> {
        self.button_transitions
            .get(&owner)
            .map(|state| state.target)
    }
    /// Whether any admitted owner carries a `UiButtonTransition`. Lets an
    /// authored-layout host cheaply skip building a runtime overlay frame when
    /// there is no transition state to merge.
    #[must_use]
    pub fn has_button_transitions(&self) -> bool {
        !self.button_transitions.is_empty()
    }
    /// Whether the accepted snapshot still matches an authored-layout snapshot
    /// such as one from `extract_scene_ui`, ignoring runtime-mutated control
    /// state, the fill colours driven by `UiButtonTransition` and the sprite
    /// fields driven by `UiSpriteTransition`, plus the `UiImage` fields a
    /// running video player writes (current texture, sheet cell UVs and aspect
    /// metadata). Hosts that compare a runtime snapshot with an eagerly
    /// extracted layout should use this so hover/pressed colours, sprite swaps
    /// and video playback do not invalidate input admission. The `rect` and
    /// `clip` an aspect-ratio-fitted owner derives at extraction are likewise
    /// treated as runtime-derived; the fitted owner's authored descriptor
    /// (aspect ratio, mode, origin and size) still detects real edits.
    #[must_use]
    pub fn snapshot_matches_layout(&self, admitted: &SceneUiSnapshot) -> bool {
        let Some(live) = self.snapshot.as_ref() else {
            return false;
        };
        if live == admitted {
            return true;
        }
        let mut normalized = live.clone();
        for element in &mut normalized.elements {
            element.control_state = element
                .control
                .map(|control| (control.value, control.checked));
            let Some(authored) = admitted
                .elements
                .iter()
                .find(|authored| authored.owner == element.owner)
            else {
                continue;
            };
            if self.button_transitions.contains_key(&element.owner) {
                element.descriptor.color = authored.descriptor.color;
            }
            if self.sprite_transitions.contains_key(&element.owner) {
                element.image.clone_from(&authored.image);
            }
            if element.aspect_ratio_fitter.is_some() || authored.aspect_ratio_fitter.is_some() {
                // Extraction resolves the fitted rect (and its clip) from the
                // descriptor and parent chain. Ignore that derived geometry
                // here: `aspect_ratio_fitter` and `descriptor` above still
                // compare every authored aspect/mode/origin/size edit.
                element.rect = authored.rect;
                element.clip = authored.clip;
            }
            self.normalize_video_layout_image(
                element.owner,
                &mut element.image,
                authored.image.as_ref(),
            );
        }
        &normalized == admitted
    }
    /// Rebuilds runtime-only colour and sprite transition state after a
    /// snapshot extraction. Existing button owners keep their blended colour
    /// and fade progress; newly visible owners snap to their resolved target
    /// (never fading in from normal); removed owners drop their state. Sprite
    /// state is re-resolved from the fresh base snapshot and applied at once.
    pub(super) fn reconcile_transitions(
        &mut self,
        scene: &SceneGraph,
    ) -> Result<(), GameplayError> {
        let fresh = self.reconcile_button_styles(scene);
        self.reconcile_sprite_styles(scene)?;
        self.resolve_transition_targets();
        for owner in fresh {
            if let Some(state) = self.button_transitions.get_mut(&owner) {
                let target = state.target;
                state.snap_to(target);
            }
        }
        self.apply_button_colors();
        self.apply_sprite_images();
        Ok(())
    }

    /// Rebuilds button-transition state and returns the newly admitted owners
    /// that must snap to their target instead of fading in from normal.
    fn reconcile_button_styles(&mut self, scene: &SceneGraph) -> Vec<NodeId> {
        let owners: Vec<NodeId> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .elements
                    .iter()
                    .map(|element| element.owner)
                    .collect()
            })
            .unwrap_or_default();
        let styles: BTreeMap<NodeId, UiButtonTransition> = scene
            .components::<UiButtonTransition>()
            .map(|(owner, style)| (owner, *style))
            .collect();
        let mut previous = std::mem::take(&mut self.button_transitions);
        let mut fresh = Vec::new();
        let mut next = BTreeMap::new();
        for owner in owners {
            let Some(style) = styles.get(&owner).copied() else {
                continue;
            };
            if let Some(mut state) = previous.remove(&owner) {
                state.adopt_style(style);
                next.insert(owner, state);
            } else {
                fresh.push(owner);
                next.insert(owner, ButtonTransitionState::new(style));
            }
        }
        self.button_transitions = next;
        fresh
    }

    /// Resolves the target state of every colour and sprite transition owner
    /// from the accepted snapshot and the current pointer/focus routers;
    /// starts fades when a colour target changes and swaps sprite images
    /// immediately. Returns whether any rendered snapshot transition field
    /// changed.
    pub(super) fn resolve_transition_targets(&mut self) -> bool {
        if self.button_transitions.is_empty() && self.sprite_transitions.is_empty() {
            return false;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return false;
        };
        let context = VisualTargetContext::capture(self);
        let mut targets = Vec::new();
        for element in &snapshot.elements {
            if !self.button_transitions.contains_key(&element.owner)
                && !self.sprite_transitions.contains_key(&element.owner)
            {
                continue;
            }
            let Some(id) = self.identities.get(&element.owner).copied() else {
                continue;
            };
            targets.push((element.owner, context.target(element, id)));
        }
        let mut colors_changed = false;
        let mut sprites_changed = false;
        for (owner, target) in targets {
            if let Some(state) = self.button_transitions.get_mut(&owner) {
                colors_changed |= state.retarget(target);
            }
            if let Some(state) = self.sprite_transitions.get_mut(&owner)
                && state.target != target
            {
                state.target = target;
                sprites_changed = true;
            }
        }
        if colors_changed {
            self.apply_button_colors();
        }
        if sprites_changed {
            self.apply_sprite_images();
        }
        colors_changed || sprites_changed
    }

    /// Writes each transition owner's blended colour into its snapshot copy.
    /// Alpha is multiplied by the effective CanvasGroup alpha, matching the
    /// extraction rule; authored scene descriptors are never touched.
    pub(super) fn apply_button_colors(&mut self) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        for element in &mut snapshot.elements {
            let Some(state) = self.button_transitions.get(&element.owner) else {
                continue;
            };
            let mut color = state.current;
            color[3] *= element.group_alpha;
            element.descriptor.color = color;
        }
    }

    /// Advances every active button transition fade by `dt` seconds, resolving
    /// the current pointer/focus target first and reapplying the blend to the
    /// accepted snapshot. Sprite transitions are immediate: the same target
    /// resolution swaps their snapshot image without any fade. Returns whether
    /// any snapshot transition field changed.
    ///
    /// [`Self::update_hover`] calls this automatically. Hosts that do not use
    /// hover/tooltip updates (for example a browser host that only calls
    /// `refresh`) can call it once per frame with their elapsed time. Negative
    /// or non-finite deltas are ignored.
    pub fn advance_transitions(&mut self, dt: f32) -> bool {
        if !dt.is_finite() || dt < 0.0 {
            return false;
        }
        let mut changed = self.resolve_transition_targets();
        for state in self.button_transitions.values_mut() {
            changed |= state.advance(dt);
        }
        if changed {
            self.apply_button_colors();
        }
        changed
    }
}
