//! Runtime `UiSpriteTransition` state applied to snapshot copies.
//!
//! The state target is shared with button colour transitions (disabled >
//! pressed > hovered > normal) and is derived from the pointer/focus routers.
//! Sprite changes are immediate (no fade), so only the target state and the
//! four resolved state images are retained; after a checkpoint restore the
//! target is re-derived from the restored routers and the state images are
//! rebuilt from the extracted base image and the scene's sprite catalog.

use super::*;
use crate::GameplayError;
use crate::ui_scene::sprite::collect_sprites;
use crate::ui_scene::{
    UI_SPRITE_TRANSITION_SCHEMA, UiButtonVisualState, UiImage, UiSpriteTransition,
};
use voxy_scene::SceneGraph;

/// Runtime-only state for one admitted [`UiSpriteTransition`] owner.
#[derive(Clone, Debug)]
pub(super) struct SpriteTransitionState {
    pub(super) style: UiSpriteTransition,
    pub(super) target: UiButtonVisualState,
    /// Snapshot image as extracted before any runtime sprite swap. Checkpoint
    /// capture stores this so restoring can re-derive every state image.
    pub(super) base: UiImage,
    images: SpriteStateImages,
}

impl SpriteTransitionState {
    fn image_for(&self, state: UiButtonVisualState) -> &UiImage {
        self.images.for_state(state)
    }

    fn image_for_target(&self) -> &UiImage {
        self.image_for(self.target)
    }
}

#[derive(Clone, Debug)]
struct SpriteStateImages {
    normal: UiImage,
    hover: UiImage,
    pressed: UiImage,
    disabled: UiImage,
}

impl SpriteStateImages {
    fn for_state(&self, state: UiButtonVisualState) -> &UiImage {
        match state {
            UiButtonVisualState::Normal => &self.normal,
            UiButtonVisualState::Hovered => &self.hover,
            UiButtonVisualState::Pressed => &self.pressed,
            UiButtonVisualState::Disabled => &self.disabled,
        }
    }
}

impl SceneUiRuntime {
    /// Current snapshot image applied to a [`UiSpriteTransition`] owner, or
    /// `None` when the owner has no admitted sprite transition. The authored
    /// scene and the extracted base snapshot are never mutated.
    #[must_use]
    pub fn sprite_transition_image(&self, owner: NodeId) -> Option<&UiImage> {
        let snapshot = self.snapshot.as_ref()?;
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)?;
        self.sprite_transitions
            .contains_key(&owner)
            .then_some(element.image.as_ref())
            .flatten()
    }

    /// Target [`UiButtonVisualState`] of a `UiSpriteTransition` owner (the same
    /// four-state enum used by [`Self::button_visual_state`]), or `None` when
    /// the owner has no admitted transition.
    #[must_use]
    pub fn sprite_transition_state(&self, owner: NodeId) -> Option<UiButtonVisualState> {
        self.sprite_transitions
            .get(&owner)
            .map(|state| state.target)
    }

    /// Name of the sprite selected for the owner's current target state, or
    /// `None` when the owner has no admitted sprite transition.
    #[must_use]
    pub fn sprite_transition_sprite(&self, owner: NodeId) -> Option<&str> {
        let state = self.sprite_transitions.get(&owner)?;
        Some(state.style.sprite_for(state.target))
    }

    /// Whether any admitted owner carries a `UiSpriteTransition`. Lets an
    /// authored-layout host cheaply skip building a runtime overlay frame when
    /// there is no sprite state to merge.
    #[must_use]
    pub fn has_sprite_transitions(&self) -> bool {
        !self.sprite_transitions.is_empty()
    }

    /// Rebuilds runtime sprite-transition state from the freshly extracted
    /// snapshot. The snapshot image is the authored/localized base before any
    /// state swap; each state image is resolved from the scene's active sprite
    /// catalog, the same-owner authored `UiImage` presentation fields, the
    /// effective `UiCanvasGroup` alpha and any active localized texture key
    /// (which keeps winning for `texture`). Existing targets are kept briefly
    /// and re-derived by `resolve_transition_targets`.
    pub(super) fn reconcile_sprite_styles(
        &mut self,
        scene: &SceneGraph,
    ) -> Result<(), GameplayError> {
        let styles: BTreeMap<NodeId, UiSpriteTransition> = scene
            .components::<UiSpriteTransition>()
            .map(|(owner, style)| (owner, style.clone()))
            .collect();
        let mut previous = std::mem::take(&mut self.sprite_transitions);
        let mut next = BTreeMap::new();
        if styles.is_empty() {
            self.sprite_transitions = next;
            return Ok(());
        }
        let sprites = collect_sprites(scene)?;
        crate::ui_scene::sprite_transition::validate_scene(scene, &sprites)?;
        let localized = crate::ui_scene::localization::runtime_ui_image_textures(scene);
        let owners: Vec<(NodeId, UiImage)> = match self.snapshot.as_ref() {
            Some(snapshot) => snapshot
                .elements
                .iter()
                .filter_map(|element| Some((element.owner, element.image.clone()?)))
                .collect(),
            None => Vec::new(),
        };
        for (owner, base) in owners {
            let Some(style) = styles.get(&owner).cloned() else {
                continue;
            };
            let authored = scene.component::<UiImage>(owner)?.cloned();
            let build = |state: UiButtonVisualState| -> Result<UiImage, GameplayError> {
                let name = style.sprite_for(state);
                let sprite = sprites.active(name).ok_or_else(|| {
                    GameplayError::from(format!(
                        "{UI_SPRITE_TRANSITION_SCHEMA} references an unknown or inactive game.ui-sprite.v1 sprite"
                    ))
                })?;
                let mut image = sprite.resolve_image(authored.as_ref());
                image.tint = base.tint;
                if let Some(texture) = localized.get(&owner) {
                    image.texture.clone_from(texture);
                }
                Ok(image)
            };
            let images = SpriteStateImages {
                normal: build(UiButtonVisualState::Normal)?,
                hover: build(UiButtonVisualState::Hovered)?,
                pressed: build(UiButtonVisualState::Pressed)?,
                disabled: build(UiButtonVisualState::Disabled)?,
            };
            let target = previous
                .remove(&owner)
                .map_or(UiButtonVisualState::Normal, |state| state.target);
            next.insert(
                owner,
                SpriteTransitionState {
                    style,
                    target,
                    base,
                    images,
                },
            );
        }
        self.sprite_transitions = next;
        Ok(())
    }

    /// Writes the image selected by each sprite-transition owner's target state
    /// into its snapshot copy. Authored scene descriptors are never touched.
    pub(super) fn apply_sprite_images(&mut self) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        for element in &mut snapshot.elements {
            let Some(state) = self.sprite_transitions.get(&element.owner) else {
                continue;
            };
            element.image = Some(state.image_for_target().clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::{UiButtonTransition, UiElement, UiSpriteElement, UiSpriteImage};
    use crate::{UiImage, UiImageFillMethod, UiImageMode, extract_scene_ui};
    use voxy_scene::Transform;

    fn sprite(name: &str, texture: &str, uv: [f32; 2], borders: [f32; 4]) -> UiSpriteElement {
        UiSpriteElement {
            name: name.into(),
            texture: texture.into(),
            uv_min: [uv[0], 0.0],
            uv_max: [uv[1], 1.0],
            borders,
            source_size: Some([32.0, 64.0]),
            pixels_per_unit: Some(2.0),
        }
    }

    fn add_sprites(scene: &mut SceneGraph) {
        for (name, texture, uv, borders) in [
            ("normal", "ui/atlas", [0.0, 0.25], [0.0; 4]),
            ("hover", "ui/atlas", [0.25, 0.5], [4.0; 4]),
            ("pressed", "ui/atlas", [0.5, 0.75], [8.0; 4]),
            ("disabled", "ui/atlas", [0.75, 1.0], [12.0; 4]),
        ] {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(node, sprite(name, texture, uv, borders))
                .unwrap();
        }
    }

    fn button() -> UiElement {
        UiElement {
            origin: [0.0, 0.0],
            size: [1.0, 1.0],
            color: [0.7, 0.7, 0.7, 1.0],
            layer: 0,
            enabled: true,
            action: Some("play".into()),
            text: None,
        }
    }

    fn transition() -> UiSpriteTransition {
        UiSpriteTransition {
            normal: "normal".into(),
            hover: Some("hover".into()),
            pressed: Some("pressed".into()),
            disabled: Some("disabled".into()),
        }
    }

    fn spawn_button(scene: &mut SceneGraph) -> NodeId {
        let node = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(node, button()).unwrap();
        scene
            .insert_component(
                node,
                UiImage {
                    texture: "ui/authored".into(),
                    tint: [0.2, 0.4, 0.6, 0.8],
                    mode: UiImageMode::Filled,
                    fill_method: UiImageFillMethod::Radial360,
                    fill_amount: 0.5,
                    ..UiImage::default()
                },
            )
            .unwrap();
        scene.insert_component(node, transition()).unwrap();
        node
    }

    fn image(ui: &SceneUiRuntime, owner: NodeId) -> &UiImage {
        ui.snapshot()
            .unwrap()
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap()
            .image
            .as_ref()
            .unwrap()
    }

    #[test]
    fn pointer_hover_press_release_and_leave_select_sprites() {
        let mut scene = SceneGraph::new(6);
        add_sprites(&mut scene);
        let owner = spawn_button(&mut scene);
        let mut ui = SceneUiRuntime::new(6);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(image(&ui, owner).uv_max, [0.25, 1.0]);
        assert_eq!(
            ui.sprite_transition_state(owner),
            Some(UiButtonVisualState::Normal)
        );
        assert_eq!(ui.sprite_transition_sprite(owner), Some("normal"));
        assert_eq!(ui.sprite_transition_image(owner), Some(image(&ui, owner)));

        ui.pointer_move(Some([50.0; 2]));
        assert_eq!(image(&ui, owner).uv_max, [0.5, 1.0]);
        assert_eq!(image(&ui, owner).borders, [4.0; 4]);
        assert_eq!(
            ui.sprite_transition_state(owner),
            Some(UiButtonVisualState::Hovered)
        );
        assert_eq!(ui.sprite_transition_sprite(owner), Some("hover"));
        assert!(ui.pointer_press().unwrap());
        assert_eq!(image(&ui, owner).uv_max, [0.75, 1.0]);
        assert_eq!(
            ui.sprite_transition_state(owner),
            Some(UiButtonVisualState::Pressed)
        );
        assert_eq!(ui.sprite_transition_sprite(owner), Some("pressed"));
        let (consumed, event) = ui.pointer_release();
        assert!(consumed);
        assert_eq!(event.unwrap().action, "play");
        assert_eq!(image(&ui, owner).uv_max, [0.5, 1.0]);
        ui.pointer_move(None);
        assert_eq!(image(&ui, owner).uv_max, [0.25, 1.0]);
        assert_eq!(
            ui.sprite_transition_state(owner),
            Some(UiButtonVisualState::Normal)
        );
    }

    #[test]
    fn optional_states_fall_back_to_normal_without_affecting_present_states() {
        let mut scene = SceneGraph::new(6);
        add_sprites(&mut scene);
        let node = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(node, button()).unwrap();
        scene
            .insert_component(
                node,
                UiImage {
                    texture: "ui/authored".into(),
                    ..UiImage::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                node,
                UiSpriteTransition {
                    normal: "normal".into(),
                    hover: Some("hover".into()),
                    pressed: None,
                    disabled: None,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(6);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        assert_eq!(image(&ui, node).uv_max, [0.5, 1.0]);
        assert!(ui.pointer_press().unwrap());
        assert_eq!(
            image(&ui, node).uv_max,
            [0.25, 1.0],
            "pressed falls back to normal"
        );
        assert_eq!(ui.sprite_transition_sprite(node), Some("normal"));
        let _ = ui.pointer_release();
        scene
            .component_mut::<UiElement>(node)
            .unwrap()
            .unwrap()
            .enabled = false;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.sprite_transition_state(node),
            Some(UiButtonVisualState::Disabled)
        );
        assert_eq!(
            image(&ui, node).uv_max,
            [0.25, 1.0],
            "disabled falls back to normal"
        );
    }

    #[test]
    fn state_sprite_replaces_geometry_but_keeps_authored_presentation_and_alpha() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let mut root_element = button();
        root_element.color = [0.0; 4];
        scene.insert_component(root, root_element).unwrap();
        let owner = scene.spawn(Some(root), Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        let authored = UiImage {
            texture: "ui/authored".into(),
            tint: [0.2, 0.4, 0.6, 0.8],
            mode: UiImageMode::Tiled,
            fill_method: UiImageFillMethod::Radial360,
            fill_amount: 0.25,
            fill_center: false,
            fill_clockwise: false,
            preserve_aspect: true,
            aspect_ratio: Some(2.0),
            tile_size: Some([10.0, 12.0]),
            source_size: Some([100.0, 50.0]),
            pixels_per_unit_multiplier: 3.0,
            ..UiImage::default()
        };
        scene.insert_component(owner, authored.clone()).unwrap();
        scene.insert_component(owner, transition()).unwrap();
        scene
            .insert_component(
                root,
                crate::UiCanvasGroup {
                    alpha: 0.5,
                    interactable: true,
                    blocks_raycasts: true,
                    ignore_parent_groups: false,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let hovered = image(&ui, owner).clone();
        assert_eq!(hovered.uv_max, [0.25, 1.0]);
        assert_eq!(hovered.source_size, Some([32.0, 64.0]));
        assert_eq!(hovered.borders, [0.0; 4]);
        assert_eq!(hovered.pixels_per_unit_multiplier, 2.0);
        assert_eq!(hovered.tint, [0.2, 0.4, 0.6, 0.4]);
        assert_eq!(hovered.mode, UiImageMode::Tiled);
        assert_eq!(hovered.fill_method, UiImageFillMethod::Radial360);
        assert_eq!(hovered.fill_amount, 0.25);
        assert!(hovered.preserve_aspect);
        assert_eq!(hovered.aspect_ratio, Some(2.0));
        assert_eq!(hovered.tile_size, Some([10.0, 12.0]));

        ui.pointer_move(Some([50.0; 2]));
        let hover = image(&ui, owner).clone();
        assert_eq!(hover.uv_max, [0.5, 1.0]);
        assert_eq!(hover.borders, [4.0; 4]);
        assert_eq!(hover.tint, [0.2, 0.4, 0.6, 0.4]);
        assert_eq!(hover.mode, UiImageMode::Tiled);
        assert_eq!(hover.fill_amount, 0.25);
        assert_eq!(hover.source_size, Some([32.0, 64.0]));
        assert_eq!(hover.pixels_per_unit_multiplier, 2.0);
        // Authored scene and fresh extraction stay untouched.
        assert_eq!(scene.component::<UiImage>(owner).unwrap(), Some(&authored));
        assert_eq!(
            scene.component::<UiElement>(owner).unwrap().unwrap().color,
            [0.7, 0.7, 0.7, 1.0]
        );
        let extracted = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let extracted_image = extracted.elements[1].image.as_ref().unwrap();
        assert_eq!(extracted_image.texture, "ui/authored");
        assert_eq!(extracted_image.uv_max, [1.0, 1.0]);
    }

    #[test]
    fn canvas_group_interactable_and_button_owner_enabled_select_disabled() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let mut root_element = button();
        root_element.color = [0.0; 4];
        scene.insert_component(root, root_element).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        scene.insert_component(child, button()).unwrap();
        scene
            .insert_component(
                child,
                UiImage {
                    texture: "ui/authored".into(),
                    ..UiImage::default()
                },
            )
            .unwrap();
        scene.insert_component(child, transition()).unwrap();
        scene
            .insert_component(
                root,
                crate::UiCanvasGroup {
                    alpha: 1.0,
                    interactable: false,
                    blocks_raycasts: true,
                    ignore_parent_groups: false,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(image(&ui, child).uv_max, [1.0, 1.0]);
        assert_eq!(
            ui.sprite_transition_state(child),
            Some(UiButtonVisualState::Disabled)
        );
        ui.pointer_move(Some([25.0, 25.0]));
        assert_eq!(image(&ui, child).uv_max, [1.0, 1.0]);
        assert_eq!(ui.sprite_transition_sprite(child), Some("disabled"));
        scene
            .component_mut::<crate::UiCanvasGroup>(root)
            .unwrap()
            .unwrap()
            .interactable = true;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.sprite_transition_state(child),
            Some(UiButtonVisualState::Hovered)
        );
        assert_eq!(image(&ui, child).uv_max, [0.5, 1.0]);
        scene
            .component_mut::<UiElement>(child)
            .unwrap()
            .unwrap()
            .enabled = false;
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(
            ui.sprite_transition_state(child),
            Some(UiButtonVisualState::Disabled)
        );
    }

    #[test]
    fn keyboard_navigation_and_activation_select_hover_and_pressed_sprites() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let first = spawn_button(&mut scene);
        let second = {
            let node = scene.spawn(None, Transform::default()).unwrap();
            let mut value = button();
            value.origin = [0.5, 0.0];
            value.size = [0.5, 1.0];
            value.action = Some("second".into());
            scene.insert_component(node, value).unwrap();
            scene
                .insert_component(
                    node,
                    UiImage {
                        texture: "ui/authored".into(),
                        ..UiImage::default()
                    },
                )
                .unwrap();
            scene.insert_component(node, transition()).unwrap();
            node
        };
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.traverse(false);
        assert_eq!(ui.focused_owner(), Some(first));
        assert_eq!(image(&ui, first).uv_max, [0.5, 1.0]);
        ui.key_press();
        assert_eq!(image(&ui, first).uv_max, [0.75, 1.0]);
        assert_eq!(
            ui.sprite_transition_state(first),
            Some(UiButtonVisualState::Pressed)
        );
        ui.cancel_key_press();
        assert_eq!(image(&ui, first).uv_max, [0.5, 1.0]);
        ui.key_press();
        let event = ui.key_release();
        assert_eq!(event.unwrap().action, "play");
        assert_eq!(image(&ui, first).uv_max, [0.5, 1.0]);
        ui.traverse(false);
        assert_eq!(ui.focused_owner(), Some(second));
        assert_eq!(image(&ui, first).uv_max, [0.25, 1.0]);
        assert_eq!(image(&ui, second).uv_max, [0.5, 1.0]);
        ui.cancel();
        assert_eq!(image(&ui, second).uv_max, [0.25, 1.0]);
    }

    #[test]
    fn multiple_buttons_are_independent() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let first = spawn_button(&mut scene);
        let second = {
            let node = scene.spawn(None, Transform::default()).unwrap();
            let mut value = button();
            value.origin = [0.5, 0.0];
            value.size = [0.5, 1.0];
            value.action = Some("second".into());
            scene.insert_component(node, value).unwrap();
            scene
                .insert_component(
                    node,
                    UiImage {
                        texture: "ui/authored".into(),
                        ..UiImage::default()
                    },
                )
                .unwrap();
            scene.insert_component(node, transition()).unwrap();
            node
        };
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([25.0, 50.0]));
        assert_eq!(image(&ui, first).uv_max, [0.5, 1.0]);
        assert_eq!(image(&ui, second).uv_max, [0.25, 1.0]);
        ui.pointer_move(Some([75.0, 50.0]));
        assert_eq!(image(&ui, first).uv_max, [0.25, 1.0]);
        assert_eq!(image(&ui, second).uv_max, [0.5, 1.0]);
    }

    #[test]
    fn sprite_and_colour_transitions_apply_together() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let owner = spawn_button(&mut scene);
        scene
            .insert_component(
                owner,
                UiButtonTransition {
                    normal_color: [0.1, 0.2, 0.3, 1.0],
                    hover_color: [0.9, 0.1, 0.1, 1.0],
                    pressed_color: [0.1, 0.9, 0.1, 1.0],
                    disabled_color: [0.5, 0.5, 0.5, 0.5],
                    fade_duration: 0.0,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let normal = ui.snapshot().unwrap().elements[0].clone();
        assert_eq!(normal.descriptor.color, [0.1, 0.2, 0.3, 1.0]);
        assert_eq!(normal.image.as_ref().unwrap().uv_max, [0.25, 1.0]);
        ui.pointer_move(Some([50.0; 2]));
        let hovered = ui.snapshot().unwrap().elements[0].clone();
        assert_eq!(hovered.descriptor.color, [0.9, 0.1, 0.1, 1.0]);
        assert_eq!(hovered.image.as_ref().unwrap().uv_max, [0.5, 1.0]);
        assert_eq!(
            ui.button_visual_state(owner),
            ui.sprite_transition_state(owner)
        );
        assert!(ui.pointer_press().unwrap());
        let pressed = ui.snapshot().unwrap().elements[0].clone();
        assert_eq!(pressed.descriptor.color, [0.1, 0.9, 0.1, 1.0]);
        assert_eq!(pressed.image.as_ref().unwrap().uv_max, [0.75, 1.0]);
        let _ = ui.pointer_release();
    }

    #[test]
    fn sprite_image_owner_base_sprite_is_replaced_by_state_sprites() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, button()).unwrap();
        scene
            .insert_component(
                owner,
                UiSpriteImage {
                    sprite: "disabled".into(),
                },
            )
            .unwrap();
        scene.insert_component(owner, transition()).unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(image(&ui, owner).uv_max, [0.25, 1.0]);
        assert_eq!(image(&ui, owner).borders, [0.0; 4]);
        ui.pointer_move(Some([50.0; 2]));
        assert_eq!(image(&ui, owner).uv_max, [0.5, 1.0]);
        assert_eq!(image(&ui, owner).borders, [4.0; 4]);
        assert_eq!(image(&ui, owner).source_size, Some([32.0, 64.0]));
    }

    #[test]
    fn snapshot_matches_layout_ignores_swapped_sprite_fields() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let owner = spawn_button(&mut scene);
        let authored = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_ne!(ui.snapshot().unwrap(), &authored);
        assert!(ui.snapshot_matches_layout(&authored));
        ui.pointer_move(Some([50.0; 2]));
        assert_ne!(ui.snapshot().unwrap(), &authored);
        assert!(ui.snapshot_matches_layout(&authored));
        let mut changed = authored.clone();
        changed.elements[0].descriptor.action = Some("different".into());
        assert!(!ui.snapshot_matches_layout(&changed));
        let mut changed = authored.clone();
        changed.elements[0].rect[0] += 1.0;
        assert!(!ui.snapshot_matches_layout(&changed));
        assert_eq!(owner, ui.snapshot().unwrap().elements[0].owner);
    }

    #[test]
    fn refresh_reconciles_edited_styles_and_removal_restores_base_image() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let owner = spawn_button(&mut scene);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        ui.pointer_move(Some([50.0; 2]));
        assert_eq!(image(&ui, owner).uv_max, [0.5, 1.0]);

        scene
            .component_mut::<UiSpriteTransition>(owner)
            .unwrap()
            .unwrap()
            .hover = Some("pressed".into());
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(image(&ui, owner).uv_max, [0.75, 1.0]);
        assert_eq!(ui.sprite_transition_sprite(owner), Some("pressed"));

        scene.remove_component::<UiSpriteTransition>(owner).unwrap();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert!(ui.sprite_transition_state(owner).is_none());
        assert!(ui.sprite_transition_image(owner).is_none());
        assert!(!ui.has_sprite_transitions());
        let base = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        assert_eq!(ui.snapshot().unwrap(), &base);
    }

    #[test]
    fn localization_texture_wins_for_every_state_while_sprite_geometry_stays() {
        let mut scene = SceneGraph::new(8);
        add_sprites(&mut scene);
        let table = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                table,
                crate::localization::LocalizationAssetTable {
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into()],
                    entries: vec![crate::localization::LocalizationAssetEntry {
                        key: "hero".into(),
                        translations: std::collections::BTreeMap::from([(
                            "en".into(),
                            "ui/hero-en".into(),
                        )]),
                    }],
                },
            )
            .unwrap();
        let owner = spawn_button(&mut scene);
        scene
            .insert_component(
                owner,
                crate::localization::UiLocalizedImage { key: "hero".into() },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let normal = image(&ui, owner).clone();
        assert_eq!(normal.texture, "ui/hero-en");
        assert_eq!(normal.uv_max, [0.25, 1.0]);
        ui.pointer_move(Some([50.0; 2]));
        let hover = image(&ui, owner).clone();
        assert_eq!(hover.texture, "ui/hero-en");
        assert_eq!(hover.uv_max, [0.5, 1.0]);
        assert_eq!(hover.borders, [4.0; 4]);
        // Missing localization keys keep the state sprite texture.
        scene
            .component_mut::<crate::localization::UiLocalizedImage>(owner)
            .unwrap()
            .unwrap()
            .key = "missing".into();
        ui.refresh(&scene, [100.0; 2]).unwrap();
        assert_eq!(image(&ui, owner).texture, "ui/atlas");
        assert_eq!(image(&ui, owner).uv_max, [0.5, 1.0]);
    }
}
