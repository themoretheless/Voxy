//! Unity `Selectable` `ColorTint`-like button state transitions.
//!
//! [`UiButtonTransition`] is an optional component on the same node as a
//! [`super::UiElement`]. It never mutates the authored scene:
//! [`super::super::SceneUiRuntime`] stores per-owner visual state, resolves the
//! target state from pointer and keyboard input, advances time-based fades and
//! writes the blended colour into the accepted snapshot copy. Hosts that draw
//! `SceneUiRuntime::snapshot()` therefore see the transition without any extra
//! draw path.
//!
//! # Resolution
//!
//! One target state is chosen per transition owner, highest priority first:
//!
//! 1. [`UiButtonVisualState::Disabled`] when the snapshot element is not
//!    interactive: authored or inherited `enabled == false`, or an affecting
//!    [`super::UiCanvasGroup`] has `interactable == false`. A raycast-transparent
//!    (`blocks_raycasts == false`) group is not disabled.
//! 2. [`UiButtonVisualState::Pressed`] while the pointer router has captured
//!    this owner and the primary pointer is held (from `pointer_press` through
//!    `pointer_release`), or while a keyboard activation (`key_press` ...
//!    `key_release`) is held on the focused owner.
//! 3. [`UiButtonVisualState::Hovered`] while the pointer's topmost enabled hit
//!    region is this owner, or while keyboard/gamepad navigation mode is
//!    active and this owner is focused (`traverse`,
//!    `toggle_keyboard_navigation`). Focus created by a pointer press does not
//!    keep the hover colour after the pointer leaves.
//! 4. [`UiButtonVisualState::Normal`] otherwise.
//!
//! # Rendering rule
//!
//! The chosen state colour replaces the snapshot element's `descriptor.color`
//! (its own filled quad), with alpha multiplied by the effective
//! `UiCanvasGroup` alpha. Like Unity's `ColorTint` acting on `targetGraphic`,
//! same-owner `UiText` and `UiImage` colours are unchanged; author a label or
//! image as a child (or separate) element when it needs its own state
//! treatment. The authored `UiElement`, `UiText` and `UiImage` in the scene
//! stay untouched, and a scene without transitions extracts exactly as before.
//!
//! # Timing
//!
//! `fade_duration == 0` changes the colour immediately. Otherwise a state
//! change starts a linear fade from the currently rendered colour to the new
//! target over `fade_duration` seconds. Hosts that call
//! `SceneUiRuntime::update_hover(scene, dt)` each tick (native standalone
//! player, editor Play) advance the fade automatically; other hosts can call
//! `SceneUiRuntime::advance_transitions(dt)`. A state change mid-fade starts
//! from the current interpolated colour.
use super::color_valid;
use serde::{Deserialize, Serialize};

/// Scene schema name of the button state transition component.
pub const UI_BUTTON_TRANSITION_SCHEMA: &str = "game.ui-button-transition.v1";
/// Largest accepted `fade_duration`, in seconds.
pub const MAX_UI_BUTTON_TRANSITION_FADE_SECONDS: f32 = 10.0;

const fn default_normal_color() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}
const fn default_hover_color() -> [f32; 4] {
    [0.96, 0.96, 0.96, 1.0]
}
const fn default_pressed_color() -> [f32; 4] {
    [0.78, 0.78, 0.78, 1.0]
}
const fn default_disabled_color() -> [f32; 4] {
    [0.78, 0.78, 0.78, 0.5]
}
const fn default_fade_duration() -> f32 {
    0.1
}

/// Resolved visual state of a [`UiButtonTransition`] owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiButtonVisualState {
    /// Pointer is not over the owner and it is not keyboard-highlighted.
    Normal,
    /// Pointer hover or active keyboard/gamepad focus.
    Hovered,
    /// Primary pointer capture or keyboard activation is held on the owner.
    Pressed,
    /// The owner is not interactive (`enabled == false` or `CanvasGroup
    /// interactable == false`).
    Disabled,
}

/// Unity `ColorTint`-like button colour block on a same-owner [`super::UiElement`].
///
/// All fields have serde defaults, so `{}` is the neutral default block and
/// legacy scene JSON stays valid. Colours are straight `[r, g, b, a]` in
/// `0..=1`; `fade_duration` is in seconds. Both are validated when the scene is
/// extracted, before any runtime state is admitted.
///
/// The state colour replaces the snapshot fill colour (`descriptor.color`).
/// See the module documentation for state priority, keyboard focus and fade
/// rules.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiButtonTransition {
    /// Colour of the owner's fill while in [`UiButtonVisualState::Normal`].
    #[serde(default = "default_normal_color")]
    pub normal_color: [f32; 4],
    /// Colour while hovered or keyboard-highlighted.
    #[serde(default = "default_hover_color")]
    pub hover_color: [f32; 4],
    /// Colour while a pointer or keyboard press is held on the owner.
    #[serde(default = "default_pressed_color")]
    pub pressed_color: [f32; 4],
    /// Colour while the owner is disabled or its `CanvasGroup` is not interactable.
    #[serde(default = "default_disabled_color")]
    pub disabled_color: [f32; 4],
    /// Linear fade duration in seconds; `0` snaps to the chosen colour.
    #[serde(default = "default_fade_duration")]
    pub fade_duration: f32,
}

impl Default for UiButtonTransition {
    fn default() -> Self {
        Self {
            normal_color: default_normal_color(),
            hover_color: default_hover_color(),
            pressed_color: default_pressed_color(),
            disabled_color: default_disabled_color(),
            fade_duration: default_fade_duration(),
        }
    }
}

impl UiButtonTransition {
    /// Rejects non-finite/out-of-range colours and a fade duration outside
    /// `0..=10` seconds.
    #[must_use]
    pub fn valid(&self) -> bool {
        color_valid(self.normal_color)
            && color_valid(self.hover_color)
            && color_valid(self.pressed_color)
            && color_valid(self.disabled_color)
            && self.fade_duration.is_finite()
            && (0.0..=MAX_UI_BUTTON_TRANSITION_FADE_SECONDS).contains(&self.fade_duration)
    }

    /// Colour for `state`, before any `CanvasGroup` alpha is applied.
    #[must_use]
    pub fn color_for(&self, state: UiButtonVisualState) -> [f32; 4] {
        match state {
            UiButtonVisualState::Normal => self.normal_color,
            UiButtonVisualState::Hovered => self.hover_color,
            UiButtonVisualState::Pressed => self.pressed_color,
            UiButtonVisualState::Disabled => self.disabled_color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{UiElement, extract_scene_ui};
    use voxy_scene::{SceneGraph, Transform};

    fn transition() -> UiButtonTransition {
        UiButtonTransition {
            normal_color: [0.1, 0.2, 0.3, 1.0],
            hover_color: [0.2, 0.3, 0.4, 1.0],
            pressed_color: [0.3, 0.4, 0.5, 1.0],
            disabled_color: [0.4, 0.5, 0.6, 0.5],
            fade_duration: 0.25,
        }
    }

    #[test]
    fn defaults_match_unity_colour_tint_block() {
        let block = UiButtonTransition::default();
        assert_eq!(block.normal_color, [1.0; 4]);
        assert_eq!(block.hover_color, [0.96, 0.96, 0.96, 1.0]);
        assert_eq!(block.pressed_color, [0.78, 0.78, 0.78, 1.0]);
        assert_eq!(block.disabled_color, [0.78, 0.78, 0.78, 0.5]);
        assert_eq!(block.fade_duration, 0.1);
        assert!(block.valid());
        assert_eq!(
            block.color_for(UiButtonVisualState::Hovered),
            block.hover_color
        );
        assert_eq!(
            block.color_for(UiButtonVisualState::Disabled),
            block.disabled_color
        );
    }

    #[test]
    fn validation_rejects_nonfinite_out_of_range_colours_and_fades() {
        let valid = transition();
        assert!(valid.valid());
        for index in 0..4 {
            let mut low = valid;
            low.normal_color[index] = -0.01;
            assert!(!low.valid());
            let mut high = valid;
            high.disabled_color[index] = 1.01;
            assert!(!high.valid());
            let mut nan = valid;
            nan.hover_color[index] = f32::NAN;
            assert!(!nan.valid());
            let mut infinite = valid;
            infinite.pressed_color[index] = f32::INFINITY;
            assert!(!infinite.valid());
        }
        for fade in [-0.001, 10.001, f32::NAN, f32::INFINITY] {
            let mut block = valid;
            block.fade_duration = fade;
            assert!(!block.valid(), "fade {fade} should be rejected");
        }
        for fade in [0.0, 10.0] {
            let mut block = valid;
            block.fade_duration = fade;
            assert!(block.valid(), "fade {fade} should be accepted");
        }
    }

    #[test]
    fn serde_is_strict_and_defaults_every_field() {
        let defaults: UiButtonTransition = serde_json::from_str("{}").unwrap();
        assert_eq!(defaults, UiButtonTransition::default());
        assert_eq!(
            serde_json::to_value(transition()).unwrap()["fade_duration"],
            serde_json::json!(0.25)
        );
        let mut value = serde_json::to_value(transition()).unwrap();
        value["unknown"] = true.into();
        assert!(serde_json::from_value::<UiButtonTransition>(value).is_err());
        let mut negative = serde_json::to_value(transition()).unwrap();
        negative["normal_color"][0] = serde_json::json!(-1.0);
        assert!(
            !serde_json::from_value::<UiButtonTransition>(negative)
                .unwrap()
                .valid()
        );
    }

    #[test]
    fn extraction_requires_same_owner_element_and_validates_inactive_owners() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut button = element(Some("play"));
        button.enabled = false;
        scene.insert_component(owner, button).unwrap();
        scene.insert_component(owner, transition()).unwrap();
        // Validation covers inactive/disabled elements too.
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        scene
            .component_mut::<UiButtonTransition>(owner)
            .unwrap()
            .unwrap()
            .fade_duration = 11.0;
        assert!(extract_scene_ui(&scene, [100.0; 2], 2).is_err());

        let mut orphan = SceneGraph::new(1);
        let node = orphan.spawn(None, Transform::default()).unwrap();
        orphan.insert_component(node, transition()).unwrap();
        assert!(extract_scene_ui(&orphan, [100.0; 2], 1).is_err());

        // Extraction itself never applies state colours: the snapshot copy is
        // still the authored colour.
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let authored: UiElement = element(Some("play"));
        scene.insert_component(owner, authored.clone()).unwrap();
        scene.insert_component(owner, transition()).unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        assert_eq!(snapshot.elements[0].descriptor.color, authored.color);
        assert_eq!(
            scene.component::<UiElement>(owner).unwrap(),
            Some(&authored)
        );
    }

    #[test]
    fn registered_schema_roundtrips_on_a_same_owner_ui_element() {
        use std::collections::BTreeMap;
        use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneObject};

        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let mut components = BTreeMap::new();
        components.insert(
            "game.ui-element.v1".to_owned(),
            serde_json::to_value(element(Some("play"))).unwrap(),
        );
        components.insert(
            UI_BUTTON_TRANSITION_SCHEMA.to_owned(),
            serde_json::to_value(transition()).unwrap(),
        );
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components,
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        assert_eq!(
            snapshot.elements[0].descriptor.action.as_deref(),
            Some("play")
        );
        let captured = loaded.capture(&registry).unwrap();
        assert_eq!(captured, doc);
        voxy_scene::SceneDocument::from_json(&doc.to_json().unwrap())
            .unwrap()
            .load(&registry, 8)
            .unwrap();
    }
}
