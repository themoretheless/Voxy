//! Unity `Selectable` `SpriteSwap`-like sprite state transitions.
//!
//! [`UiSpriteTransition`] is an optional component on the same node as a
//! [`super::UiElement`] and a `UiImage` or `UiSpriteImage` image source. It
//! names up to four active [`super::UiSpriteElement`] definitions for the
//! Unity Selectable visual states and lets [`super::super::SceneUiRuntime`]
//! replace the snapshot image's sprite (texture, UV rectangle, borders, source
//! size and pixels-per-unit) as pointer/keyboard state changes. Authored
//! components are never mutated and no fade is applied: sprite changes are
//! immediate on every accepted snapshot.
//!
//! State priority is shared with [`super::UiButtonTransition`], highest first:
//! disabled (authored/inherited `enabled == false` or a `UiCanvasGroup` with
//! `interactable == false`), pressed (pointer capture with the primary button
//! held or a focused keyboard activation), hovered (pointer hit or keyboard
//! navigation focus) and normal. Missing optional names fall back to `normal`.
//!
//! # Precedence
//!
//! A state sprite supplies the snapshot image's `texture`, `uv_min`, `uv_max`,
//! `borders`, `source_size` and optional `pixels_per_unit` override, exactly
//! like [`super::UiSpriteImage`]. A same-owner authored `UiImage` still supplies
//! its presentation fields (tint, mode, fill/tile options, aspect settings and
//! its `pixels_per_unit_multiplier` unless the state sprite declares one);
//! `UiCanvasGroup` alpha continues to multiply the tint alpha. The state
//! sprite applies before localized-image texture resolution: a resolved
//! `UiLocalizedImage` texture key wins for `texture` for every state while the
//! state sprite's UV rectangle, borders and source size remain in effect.
//!
//! `UiSpriteImage` owners are accepted as well: their base sprite is replaced
//! by the state sprite (the transition `normal` sprite when no optional state
//! is selected). Both `UiSpriteTransition` and `UiButtonTransition` may live on
//! one owner; colour tint and sprite swaps then apply together.
//!
//! Only snapshot copies change. Hosts that draw `SceneUiRuntime::snapshot()` or
//! merge its image into an authored-layout frame see the transition without a
//! host-side draw path. Scenes without a `UiSpriteTransition` extract exactly
//! as before and checkpoint JSON keeps its existing shape (sprite state is
//! derived from the restored routers and re-applied during checkpoint prepare).
use super::UiImage;
use super::sprite::SpriteCatalog;
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, SceneGraph};

/// Codec/schema name for a Unity Selectable SpriteSwap-like transition.
pub const UI_SPRITE_TRANSITION_SCHEMA: &str = "game.ui-sprite-transition.v1";

/// Sprite state names on a same-owner [`super::UiElement`].
///
/// `normal` is required and every optional name falls back to it when absent.
/// All names must be valid [`super::UiSpriteElement`] names and reference
/// active sprite definitions in the same scene; malformed names, unknown
/// references and inactive definitions reject extraction even when the owning
/// node is inactive, matching `UiSpriteImage` validation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSpriteTransition {
    /// Sprite shown in the normal state and the fallback for absent states.
    pub normal: String,
    /// Sprite shown while hovered or keyboard-navigation focused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<String>,
    /// Sprite shown while a pointer or keyboard press is held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<String>,
    /// Sprite shown while disabled or its `UiCanvasGroup` is not interactable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<String>,
}

impl UiSpriteTransition {
    /// Rejects malformed or empty sprite names in every authored slot.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.names().all(super::UiSpriteElement::valid_name)
    }

    /// Every present sprite name in state order: normal, hover, pressed,
    /// disabled.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        [
            Some(self.normal.as_str()),
            self.hover.as_deref(),
            self.pressed.as_deref(),
            self.disabled.as_deref(),
        ]
        .into_iter()
        .flatten()
    }

    /// Sprite name for `state`, falling back to `normal` when the optional
    /// state slot is absent.
    #[must_use]
    pub fn sprite_for(&self, state: super::UiButtonVisualState) -> &str {
        match state {
            super::UiButtonVisualState::Normal => &self.normal,
            super::UiButtonVisualState::Hovered => self.hover.as_deref().unwrap_or(&self.normal),
            super::UiButtonVisualState::Pressed => self.pressed.as_deref().unwrap_or(&self.normal),
            super::UiButtonVisualState::Disabled => {
                self.disabled.as_deref().unwrap_or(&self.normal)
            }
        }
    }
}

/// Validates every `UiSpriteTransition` in `scene`, including owners on
/// inactive nodes: names must be canonical, each owner needs a same-owner
/// `UiElement` plus a `UiImage` or `UiSpriteImage` image source, and every
/// state name must reference an active same-scene sprite definition.
pub(crate) fn validate_scene(
    scene: &SceneGraph,
    sprites: &SpriteCatalog,
) -> Result<(), GameplayError> {
    for (owner, transition) in scene.components::<UiSpriteTransition>() {
        validate_owner(scene, owner, transition, sprites)?;
    }
    Ok(())
}

fn validate_owner(
    scene: &SceneGraph,
    owner: NodeId,
    transition: &UiSpriteTransition,
    sprites: &SpriteCatalog,
) -> Result<(), GameplayError> {
    if !transition.valid() {
        return Err(format!("invalid {UI_SPRITE_TRANSITION_SCHEMA} descriptor").into());
    }
    if scene.component::<super::UiElement>(owner)?.is_none() {
        return Err(format!(
            "{UI_SPRITE_TRANSITION_SCHEMA} requires a same-owner game.ui-element.v1"
        )
        .into());
    }
    let has_image = scene.component::<UiImage>(owner)?.is_some();
    let sprite_image = scene.component::<super::UiSpriteImage>(owner)?;
    if !has_image && sprite_image.is_none() {
        return Err(format!(
            "{UI_SPRITE_TRANSITION_SCHEMA} requires a same-owner game.ui-image.v1 or game.ui-sprite-image.v1"
        )
        .into());
    }
    if let Some(sprite_image) = sprite_image
        && sprites.active(&sprite_image.sprite).is_none()
    {
        return Err(
            "game.ui-sprite-image.v1 references an unknown or inactive game.ui-sprite.v1 sprite"
                .into(),
        );
    }
    for name in transition.names() {
        if sprites.active(name).is_none() {
            return Err(format!(
                "{UI_SPRITE_TRANSITION_SCHEMA} references an unknown or inactive game.ui-sprite.v1 sprite"
            )
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element as ui_element;
    use crate::ui_scene::{
        UiButtonTransition, UiButtonVisualState, UiImage, UiSpriteElement, UiSpriteImage,
    };
    use crate::{extract_scene_ui, register_components};
    use voxy_scene::{ComponentRegistry, SceneDocument, SceneGraph, Transform};

    fn sprite(name: &str, texture: &str) -> UiSpriteElement {
        UiSpriteElement {
            name: name.into(),
            texture: texture.into(),
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            borders: [0.0; 4],
            source_size: None,
            pixels_per_unit: None,
        }
    }

    fn transition(normal: &str) -> UiSpriteTransition {
        UiSpriteTransition {
            normal: normal.into(),
            hover: Some("hover".into()),
            pressed: Some("pressed".into()),
            disabled: Some("disabled".into()),
        }
    }

    fn spawn_sprite(scene: &mut SceneGraph, value: UiSpriteElement) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        owner
    }

    fn spawn_owner(scene: &mut SceneGraph) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, ui_element(Some("play")))
            .unwrap();
        owner
    }

    fn valid_image() -> UiImage {
        UiImage {
            texture: "ui/authored".into(),
            ..UiImage::default()
        }
    }

    fn scene_with_sprites() -> SceneGraph {
        let mut scene = SceneGraph::new(8);
        spawn_sprite(&mut scene, sprite("normal", "ui/atlas"));
        spawn_sprite(&mut scene, sprite("hover", "ui/atlas"));
        spawn_sprite(&mut scene, sprite("pressed", "ui/atlas"));
        spawn_sprite(&mut scene, sprite("disabled", "ui/atlas"));
        scene
    }

    #[test]
    fn serde_requires_normal_and_defaults_optional_states_to_fallbacks() {
        let minimal: UiSpriteTransition = serde_json::from_str(r#"{"normal":"normal"}"#).unwrap();
        assert!(minimal.valid());
        assert_eq!(minimal.hover, None);
        assert_eq!(minimal.pressed, None);
        assert_eq!(minimal.disabled, None);
        for state in [
            UiButtonVisualState::Normal,
            UiButtonVisualState::Hovered,
            UiButtonVisualState::Pressed,
            UiButtonVisualState::Disabled,
        ] {
            assert_eq!(minimal.sprite_for(state), "normal");
        }
        let full = transition("normal");
        assert_eq!(full.sprite_for(UiButtonVisualState::Hovered), "hover");
        assert_eq!(full.sprite_for(UiButtonVisualState::Pressed), "pressed");
        assert_eq!(full.sprite_for(UiButtonVisualState::Disabled), "disabled");
        let round = serde_json::to_value(&full).unwrap();
        assert_eq!(round["normal"], "normal");
        assert_eq!(round["hover"], "hover");
        assert_eq!(round["pressed"], "pressed");
        assert_eq!(round["disabled"], "disabled");
        let value = serde_json::to_value(minimal).unwrap();
        assert!(value.get("hover").is_none());
        assert!(serde_json::from_str::<UiSpriteTransition>(r#"{"hover":"hover"}"#).is_err());
        assert!(
            serde_json::from_str::<UiSpriteTransition>(r#"{"normal":"normal","extra":1}"#).is_err()
        );
        assert!(serde_json::from_str::<UiSpriteTransition>("{}").is_err());
    }

    #[test]
    fn validation_rejects_malformed_and_inactive_references_for_every_owner() {
        let mut scene = scene_with_sprites();
        let owner = spawn_owner(&mut scene);
        scene.insert_component(owner, valid_image()).unwrap();
        scene.insert_component(owner, transition("normal")).unwrap();
        assert!(extract_scene_ui(&scene, [100.0; 2], 8).is_ok());

        for bad in ["", "bad name", "missing", "caf\u{e9}"] {
            scene
                .component_mut::<UiSpriteTransition>(owner)
                .unwrap()
                .unwrap()
                .hover = Some(bad.into());
            let error = extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
            let expected = if bad == "missing" {
                "references an unknown or inactive game.ui-sprite.v1 sprite"
            } else {
                "invalid game.ui-sprite-transition.v1 descriptor"
            };
            assert!(error.to_string().contains(expected), "{bad:?}: {error}");
        }
        scene
            .component_mut::<UiSpriteTransition>(owner)
            .unwrap()
            .unwrap()
            .hover = Some("hover".into());
        // Inactive sprite definitions are not valid references.
        let definition = scene
            .components::<UiSpriteElement>()
            .find_map(|(node, sprite)| (sprite.name == "hover").then_some(node))
            .unwrap();
        scene.set_active(definition, false).unwrap();
        let error = extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("references an unknown or inactive game.ui-sprite.v1 sprite"),
            "{error}"
        );
        scene.set_active(definition, true).unwrap();

        // Inactive transition owners are still validated.
        scene.set_active(owner, false).unwrap();
        assert!(
            extract_scene_ui(&scene, [100.0; 2], 8)
                .unwrap()
                .elements
                .is_empty()
        );
        scene
            .component_mut::<UiSpriteTransition>(owner)
            .unwrap()
            .unwrap()
            .normal = "missing".into();
        let error = extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("references an unknown or inactive game.ui-sprite.v1 sprite"),
            "{error}"
        );
        scene
            .component_mut::<UiSpriteTransition>(owner)
            .unwrap()
            .unwrap()
            .normal = "normal".into();
        scene
            .component_mut::<UiSpriteTransition>(owner)
            .unwrap()
            .unwrap()
            .normal = "bad name".into();
        assert!(extract_scene_ui(&scene, [100.0; 2], 8).is_err());
    }

    #[test]
    fn transition_requires_same_owner_element_and_image_source() {
        let mut scene = scene_with_sprites();
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(orphan, transition("normal"))
            .unwrap();
        let error = extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("requires a same-owner game.ui-element.v1"),
            "{error}"
        );
        scene
            .remove_component::<UiSpriteTransition>(orphan)
            .unwrap();

        let bare = spawn_owner(&mut scene);
        scene.insert_component(bare, transition("normal")).unwrap();
        let error = extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("requires a same-owner game.ui-image.v1 or game.ui-sprite-image.v1"),
            "{error}"
        );

        // Either image source is accepted.
        scene.insert_component(bare, valid_image()).unwrap();
        assert_eq!(
            extract_scene_ui(&scene, [100.0; 2], 8)
                .unwrap()
                .elements
                .len(),
            1
        );
        scene.remove_component::<UiImage>(bare).unwrap();
        scene
            .insert_component(
                bare,
                UiSpriteImage {
                    sprite: "normal".into(),
                },
            )
            .unwrap();
        assert_eq!(
            extract_scene_ui(&scene, [100.0; 2], 8)
                .unwrap()
                .elements
                .len(),
            1
        );
    }

    #[test]
    fn extraction_without_transition_is_unchanged_and_never_swaps_the_base_sprite() {
        let mut scene = scene_with_sprites();
        let owner = spawn_owner(&mut scene);
        scene
            .insert_component(
                owner,
                UiSpriteImage {
                    sprite: "normal".into(),
                },
            )
            .unwrap();
        let baseline = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        assert_eq!(
            baseline.elements[0].image.as_ref().unwrap().uv_max,
            [1.0, 1.0]
        );

        scene.insert_component(owner, transition("normal")).unwrap();
        let with_transition = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        // Extraction resolves only the authored base sprite; state selection is
        // runtime-only, so an extracted snapshot is identical to the baseline.
        assert_eq!(with_transition, baseline);
        assert_eq!(
            scene.component::<UiSpriteTransition>(owner).unwrap(),
            Some(&transition("normal"))
        );
    }

    #[test]
    fn transition_and_button_colour_transition_can_share_one_owner() {
        let mut scene = scene_with_sprites();
        let owner = spawn_owner(&mut scene);
        let image = UiImage {
            texture: "ui/authored".into(),
            tint: [0.2, 0.3, 0.4, 0.8],
            ..UiImage::default()
        };
        scene.insert_component(owner, image.clone()).unwrap();
        scene.insert_component(owner, transition("normal")).unwrap();
        scene
            .insert_component(owner, UiButtonTransition::default())
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.image.as_ref().unwrap().texture, "ui/authored");
        assert_eq!(element.image.as_ref().unwrap().tint, image.tint);
        assert_eq!(element.descriptor.color, ui_element(Some("play")).color);
        assert_eq!(scene.component::<UiImage>(owner).unwrap(), Some(&image));
    }

    #[test]
    fn registered_schema_roundtrips_with_the_sprite_catalog() {
        assert_eq!(UI_SPRITE_TRANSITION_SCHEMA, "game.ui-sprite-transition.v1");
        let mut registry = ComponentRegistry::default();
        register_components(&mut registry).unwrap();
        let json = r#"{"version":1,"objects":[{"id":"hover_sprites","parent":null,"name":"HoverSprites","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-sprite.v1":{"name":"hover","texture":"ui/atlas","uv_min":[0.5,0.0],"uv_max":[1.0,0.5],"borders":[0.0,0.0,0.0,0.0]}}},{"id":"play","parent":null,"name":"Play","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-element.v1":{"origin":[0.0,0.0],"size":[0.5,0.5],"color":[0.25,0.5,0.75,1.0],"layer":0,"enabled":true},"game.ui-image.v1":{"texture":"ui/authored","tint":[0.25,0.5,0.75,1.0],"mode":"simple","uv_min":[0.0,0.0],"uv_max":[1.0,1.0],"borders":[0.0,0.0,0.0,0.0]},"game.ui-sprite-image.v1":{"sprite":"normal"},"game.ui-sprite-transition.v1":{"normal":"normal","hover":"hover"}}},{"id":"sprites","parent":null,"name":"Sprites","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-sprite.v1":{"name":"normal","texture":"ui/atlas","uv_min":[0.0,0.0],"uv_max":[0.5,0.5],"borders":[8.0,8.0,8.0,8.0],"source_size":[64.0,64.0],"pixels_per_unit":2.0}}}]}"#;
        let doc = SceneDocument::from_json(json).unwrap();
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/atlas");
        assert_eq!(image.uv_max, [0.5, 0.5]);
        assert_eq!(image.borders, [8.0; 4]);
        assert_eq!(image.tint, [0.25, 0.5, 0.75, 1.0]);
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
        crate::validate_game_descriptors(&loaded.graph, 8).unwrap();
        assert!(serde_json::from_str::<UiSpriteImage>(r#"{"sprite":"normal"}"#).is_ok());
    }
}
