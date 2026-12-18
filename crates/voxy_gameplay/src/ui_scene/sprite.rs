//! Unity Sprite/atlas-like named UI sprites.
//!
//! A [`UiSpriteElement`] is a named sprite asset definition: a texture key and
//! a normalized UV rectangle inside that texture, plus optional 9-slice
//! `borders`, pixel `source_size` and `pixels_per_unit`. The component may be
//! attached to any node, with or without a `UiElement`, so a wrapper object can
//! own a sprite table without drawing. Multiple sprites sharing one texture
//! atlas simply select different UV rectangles.
//!
//! Definitions are validated on every extraction, including definitions whose
//! node is inactive. Names are unique across the whole scene (active or
//! inactive) and follow the `NavGroupElement` rules: 1..=64 ASCII letters,
//! digits, `_`, `-` or `.`. At most [`MAX_UI_SPRITES`] definitions are
//! accepted. A [`UiSpriteImage`] may only reference a definition that is
//! active in the hierarchy; unknown and inactive names are extraction errors,
//! never a silent fallback to an authored `UiImage`.
//!
//! [`UiSpriteImage`] is attached to the same owner as a `UiElement`. During
//! [`super::extract_scene_ui`] the sprite is materialized into the snapshot
//! `UiImage`:
//!
//! - the sprite supplies `texture`, `uv_min`, `uv_max`, `borders` and
//!   `source_size` (including clearing `source_size` when the sprite has none);
//! - a same-owner authored `UiImage` is optional. When present it supplies the
//!   presentation fields (`tint`, `mode`, `preserve_aspect`, fill/tile options,
//!   `tile_size` and `pixels_per_unit_multiplier`); when absent,
//!   [`UiImage::default`] is used (opaque white tint, `Auto` mode);
//! - an authored `UiImage::pixels_per_unit_multiplier` is preserved unless the
//!   sprite declares `pixels_per_unit`, in which case that value is copied
//!   into the snapshot multiplier (and therefore divides borders/tile pitch);
//! - localization is applied last: a resolved `UiLocalizedImage` texture wins
//!   for `texture` only, while the sprite's UV rectangle, borders and source
//!   size remain in effect.
//!
//! Only snapshot copies are changed; authored scene components are never
//! mutated. Sprites are resolved during UI extraction, so existing `UiImage`
//! snapshot consumers (native, editor, web) need no schema change.
use super::UiImage;
use super::{MAX_UI_IMAGE_BORDER, MAX_UI_IMAGE_SOURCE_DIMENSION, MAX_UI_IMAGE_TEXTURE_KEY_BYTES};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::SceneGraph;

/// Codec/schema name for a named UI sprite asset definition.
#[allow(dead_code)]
pub const UI_SPRITE_SCHEMA: &str = "game.ui-sprite.v1";
/// Codec/schema name for a same-owner sprite-image attachment.
#[allow(dead_code)]
pub const UI_SPRITE_IMAGE_SCHEMA: &str = "game.ui-sprite-image.v1";
/// Maximum number of [`UiSpriteElement`] definitions accepted in one scene.
pub const MAX_UI_SPRITES: usize = 256;
/// Maximum byte length of a sprite name.
pub const MAX_UI_SPRITE_NAME_BYTES: usize = 64;
/// Largest accepted sprite `pixels_per_unit` scale.
pub const MAX_UI_SPRITE_PIXELS_PER_UNIT: f32 = 16384.0;

const fn default_uv_min() -> [f32; 2] {
    [0.0, 0.0]
}
const fn default_uv_max() -> [f32; 2] {
    [1.0, 1.0]
}

/// Named sprite asset definition cut from a UI texture atlas.
///
/// `uv_min`/`uv_max` select a normalized rectangle of `texture`; several
/// definitions may share one texture key with disjoint UV rectangles.
/// `borders` uses the same `[left, top, right, bottom]` logical-pixel 9-slice
/// convention as [`UiImage::borders`]. `source_size` is the source pixel size
/// used for aspect preservation and tiling. `pixels_per_unit`, when present,
/// overrides the resolved snapshot `UiImage::pixels_per_unit_multiplier`.
///
/// All optional fields have serde defaults, so `{"name":"x","texture":"t"}`
/// is a full-texture sprite.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSpriteElement {
    /// Unique sprite name: 1..=64 ASCII letters, digits, `_`, `-` or `.`.
    pub name: String,
    /// Texture asset key shared by every sprite cut from the same atlas.
    pub texture: String,
    /// Top-left corner of the normalized UV rectangle (both axes in 0..=1).
    #[serde(default = "default_uv_min")]
    pub uv_min: [f32; 2],
    /// Bottom-right corner of the normalized UV rectangle (both axes in 0..=1).
    #[serde(default = "default_uv_max")]
    pub uv_max: [f32; 2],
    /// `[left, top, right, bottom]` 9-slice borders in logical target pixels.
    #[serde(default)]
    pub borders: [f32; 4],
    /// Optional source sprite pixel dimensions (each axis 1..=16384).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_size: Option<[f32; 2]>,
    /// Optional sprite pixels-per-unit scale, finite and in `(0, 16384]`, copied
    /// into the resolved snapshot `UiImage::pixels_per_unit_multiplier`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels_per_unit: Option<f32>,
}

impl UiSpriteElement {
    /// Returns whether `name` is a non-empty, bounded, canonical sprite name.
    ///
    /// The accepted alphabet is the `NavGroupElement` name alphabet: ASCII
    /// letters, digits, `_`, `-` and `.`, at most [`MAX_UI_SPRITE_NAME_BYTES`].
    #[must_use]
    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= MAX_UI_SPRITE_NAME_BYTES
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
            })
    }

    /// Rejects malformed sprite definitions outside the runtime codec bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        let texture_valid = !self.texture.is_empty()
            && self.texture.len() <= MAX_UI_IMAGE_TEXTURE_KEY_BYTES
            && !self.texture.chars().any(char::is_control);
        let uv_finite_and_normalized = self
            .uv_min
            .iter()
            .chain(self.uv_max.iter())
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value));
        let uv_ordered = self.uv_min[0] < self.uv_max[0] && self.uv_min[1] < self.uv_max[1];
        let borders_valid = self
            .borders
            .iter()
            .all(|value| value.is_finite() && (0.0..=MAX_UI_IMAGE_BORDER).contains(value));
        let source_valid = self.source_size.is_none_or(|[width, height]| {
            width.is_finite()
                && height.is_finite()
                && (1.0..=MAX_UI_IMAGE_SOURCE_DIMENSION).contains(&width)
                && (1.0..=MAX_UI_IMAGE_SOURCE_DIMENSION).contains(&height)
        });
        let scale_valid = self.pixels_per_unit.is_none_or(|value| {
            value.is_finite() && value > 0.0 && value <= MAX_UI_SPRITE_PIXELS_PER_UNIT
        });
        Self::valid_name(&self.name)
            && texture_valid
            && uv_finite_and_normalized
            && uv_ordered
            && borders_valid
            && source_valid
            && scale_valid
    }

    /// Materializes this sprite as a snapshot [`UiImage`].
    ///
    /// `authored` is the optional same-owner `UiImage`; its presentation
    /// fields are preserved, while the sprite overrides `texture`, `uv_min`,
    /// `uv_max`, `borders` and `source_size`. `pixels_per_unit`, when present,
    /// overrides `pixels_per_unit_multiplier`. Without an authored image,
    /// [`UiImage::default`] supplies the presentation fields.
    #[must_use]
    pub fn resolve_image(&self, authored: Option<&UiImage>) -> UiImage {
        let mut image = authored.cloned().unwrap_or_default();
        image.texture.clone_from(&self.texture);
        image.uv_min = self.uv_min;
        image.uv_max = self.uv_max;
        image.borders = self.borders;
        image.source_size = self.source_size;
        if let Some(pixels_per_unit) = self.pixels_per_unit {
            image.pixels_per_unit_multiplier = pixels_per_unit;
        }
        image
    }
}

/// Attaches a named [`UiSpriteElement`] to a same-owner `UiElement`.
///
/// The referenced sprite must exist on a node active in the hierarchy;
/// unknown, malformed or inactive names reject UI extraction. A same-owner
/// `UiImage` is optional: the sprite resolves into a snapshot `UiImage` and an
/// authored `UiImage` only contributes its presentation fields. See the module
/// documentation for the exact precedence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSpriteImage {
    /// Name of the active same-scene [`UiSpriteElement`] to draw.
    pub sprite: String,
}

impl UiSpriteImage {
    /// Rejects a malformed sprite name before it is looked up.
    #[must_use]
    pub fn valid(&self) -> bool {
        UiSpriteElement::valid_name(&self.sprite)
    }
}

/// Validated sprite definitions for one extraction.
pub(crate) struct SpriteCatalog {
    definitions: HashMap<String, (UiSpriteElement, bool)>,
}

impl SpriteCatalog {
    /// Returns the definition only while its node is active in the hierarchy.
    pub(crate) fn active(&self, name: &str) -> Option<&UiSpriteElement> {
        self.definitions
            .get(name)
            .filter(|(_, active)| *active)
            .map(|(sprite, _)| sprite)
    }
}

/// Validates every authored sprite definition (including inactive nodes) and
/// records whether each definition is active in the hierarchy.
///
/// Rejects malformed descriptors, nonfinite/out-of-range fields, invalid or
/// duplicate names and scenes with more than [`MAX_UI_SPRITES`] definitions.
pub(crate) fn collect_sprites(scene: &SceneGraph) -> Result<SpriteCatalog, GameplayError> {
    let mut definitions = HashMap::new();
    let mut count = 0_usize;
    for (owner, sprite) in scene.components::<UiSpriteElement>() {
        count = count.saturating_add(1);
        if count > MAX_UI_SPRITES {
            return Err("scene UI sprite capacity".into());
        }
        if !sprite.valid() {
            return Err("invalid game.ui-sprite.v1 descriptor".into());
        }
        if definitions.contains_key(&sprite.name) {
            return Err("duplicate game.ui-sprite.v1 name".into());
        }
        let active = scene.active_in_hierarchy(owner)?;
        definitions.insert(sprite.name.clone(), (sprite.clone(), active));
    }
    Ok(SpriteCatalog { definitions })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::{LocalizationAssetEntry, LocalizationAssetTable, UiLocalizedImage};
    use crate::ui_scene::tests::element as ui_element;
    use crate::ui_scene::{UiImageAspectFit, UiImageFillMethod, UiImageMode};
    use voxy_scene::{ComponentRegistry, SceneDocument, SceneGraph, Transform};

    fn sprite(name: &str) -> UiSpriteElement {
        UiSpriteElement {
            name: name.into(),
            texture: "ui/atlas".into(),
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            borders: [0.0; 4],
            source_size: None,
            pixels_per_unit: None,
        }
    }

    fn spawn_element(scene: &mut SceneGraph) -> voxy_scene::NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, ui_element(None)).unwrap();
        owner
    }

    fn extract(scene: &SceneGraph) -> crate::SceneUiSnapshot {
        crate::extract_scene_ui(scene, [100.0; 2], 8).unwrap()
    }

    fn image_of(snapshot: &crate::SceneUiSnapshot, owner: voxy_scene::NodeId) -> &UiImage {
        snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap()
            .image
            .as_ref()
            .unwrap()
    }

    #[test]
    fn sprite_definition_defaults_and_bounds_are_strict() {
        let defaulted: UiSpriteElement =
            serde_json::from_str(r#"{"name":"panel","texture":"ui/atlas"}"#).unwrap();
        assert_eq!(defaulted.uv_min, [0.0, 0.0]);
        assert_eq!(defaulted.uv_max, [1.0, 1.0]);
        assert_eq!(defaulted.borders, [0.0; 4]);
        assert_eq!(defaulted.source_size, None);
        assert_eq!(defaulted.pixels_per_unit, None);
        assert!(defaulted.valid());

        assert!(UiSpriteElement::valid_name("panel_9slice"));
        assert!(UiSpriteElement::valid_name("a.b-c_D9"));
        assert!(UiSpriteElement::valid_name(
            &"a".repeat(MAX_UI_SPRITE_NAME_BYTES)
        ));
        assert!(!UiSpriteElement::valid_name(""));
        assert!(!UiSpriteElement::valid_name(
            &"a".repeat(MAX_UI_SPRITE_NAME_BYTES + 1)
        ));
        assert!(!UiSpriteElement::valid_name("bad name"));
        assert!(!UiSpriteElement::valid_name("bad/name"));
        assert!(!UiSpriteElement::valid_name("caf\u{e9}"));

        let base = sprite("panel");
        assert!(base.valid());
        for mutate in [
            (|value: &mut UiSpriteElement| value.name = "bad name".into())
                as fn(&mut UiSpriteElement),
            |value| value.name = String::new(),
            |value| value.texture.clear(),
            |value| value.texture = "x".repeat(MAX_UI_IMAGE_TEXTURE_KEY_BYTES + 1),
            |value| value.texture = "bad\nkey".into(),
            |value| value.uv_min = [-0.01, 0.0],
            |value| value.uv_max = [1.0, 1.01],
            |value| value.uv_min[0] = f32::NAN,
            |value| value.uv_max = [0.0, 1.0],
            |value| {
                value.uv_min = [0.6, 0.0];
                value.uv_max = [0.5, 1.0];
            },
            |value| value.borders[0] = -1.0,
            |value| value.borders[1] = MAX_UI_IMAGE_BORDER + 1.0,
            |value| value.borders[2] = f32::INFINITY,
            |value| value.source_size = Some([0.0, 16.0]),
            |value| value.source_size = Some([16.0, f32::NAN]),
            |value| value.source_size = Some([MAX_UI_IMAGE_SOURCE_DIMENSION + 1.0, 16.0]),
            |value| value.pixels_per_unit = Some(0.0),
            |value| value.pixels_per_unit = Some(-2.0),
            |value| value.pixels_per_unit = Some(f32::NAN),
            |value| value.pixels_per_unit = Some(MAX_UI_SPRITE_PIXELS_PER_UNIT + 1.0),
        ] {
            let mut bad = base.clone();
            mutate(&mut bad);
            assert!(!bad.valid(), "{bad:?}");
        }
        let mut extreme = base.clone();
        extreme.source_size = Some([16.0, 16.0]);
        extreme.pixels_per_unit = Some(0.5);
        extreme.borders = [MAX_UI_IMAGE_BORDER; 4];
        assert!(extreme.valid());

        let mut value = serde_json::to_value(&base).unwrap();
        value["unknown"] = true.into();
        assert!(serde_json::from_value::<UiSpriteElement>(value).is_err());
        let round = serde_json::to_string(&extreme).unwrap();
        assert_eq!(
            serde_json::from_str::<UiSpriteElement>(&round).unwrap(),
            extreme
        );
    }

    #[test]
    fn sprite_catalog_rejects_duplicates_inactive_definitions_and_capacity() {
        let mut scene = SceneGraph::new(4);
        let first = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(first, sprite("panel")).unwrap();
        let second = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(second, sprite("panel")).unwrap();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 4).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("duplicate game.ui-sprite.v1 name"),
            "{error}"
        );
        // Duplicates are rejected even when one of the definitions is inactive.
        scene.set_active(second, false).unwrap();
        assert!(crate::extract_scene_ui(&scene, [100.0; 2], 4).is_err());
        scene.remove_component::<UiSpriteElement>(second).unwrap();

        // Malformed definitions stay invalid while their node is inactive.
        let inactive = scene.spawn(None, Transform::default()).unwrap();
        let mut malformed = sprite("broken");
        malformed.uv_min = [0.75, 0.0];
        malformed.uv_max = [0.25, 1.0];
        scene.insert_component(inactive, malformed).unwrap();
        scene.set_active(inactive, false).unwrap();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 4).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("invalid game.ui-sprite.v1 descriptor"),
            "{error}"
        );

        // At most 256 definitions are admitted; the 257th overflows.
        let mut scene = SceneGraph::new(258);
        for index in 0..MAX_UI_SPRITES {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(node, sprite(&format!("sprite_{index}")))
                .unwrap();
        }
        crate::extract_scene_ui(&scene, [100.0; 2], 4).unwrap();
        let extra = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(extra, sprite("overflow")).unwrap();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 4).unwrap_err();
        assert!(
            error.to_string().contains("scene UI sprite capacity"),
            "{error}"
        );
    }

    #[test]
    fn sprite_image_requires_an_active_definition_and_same_owner_element() {
        let mut scene = SceneGraph::new(6);
        let definition = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(definition, sprite("panel")).unwrap();
        let owner = spawn_element(&mut scene);
        scene
            .insert_component(
                owner,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        assert_eq!(image_of(&extract(&scene), owner).texture, "ui/atlas");

        // Unknown name.
        scene
            .component_mut::<UiSpriteImage>(owner)
            .unwrap()
            .unwrap()
            .sprite = "missing".into();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unknown or inactive game.ui-sprite.v1 sprite"),
            "{error}"
        );

        // A malformed name is an invalid descriptor, not a lookup miss.
        scene
            .component_mut::<UiSpriteImage>(owner)
            .unwrap()
            .unwrap()
            .sprite = "bad name".into();
        assert_eq!(
            crate::extract_scene_ui(&scene, [100.0; 2], 8)
                .unwrap_err()
                .to_string(),
            "invalid game.ui-sprite-image.v1 descriptor"
        );

        // An inactive definition cannot be referenced.
        scene
            .component_mut::<UiSpriteImage>(owner)
            .unwrap()
            .unwrap()
            .sprite = "panel".into();
        scene.set_active(definition, false).unwrap();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unknown or inactive game.ui-sprite.v1 sprite"),
            "{error}"
        );
        scene.set_active(definition, true).unwrap();

        // Missing same-owner UiElement.
        let orphan = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                orphan,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("requires a same-owner game.ui-element.v1"),
            "{error}"
        );
        scene.remove_component::<UiSpriteImage>(orphan).unwrap();

        // An inactive sprite-image owner is still validated but not extracted.
        scene.set_active(owner, false).unwrap();
        assert!(extract(&scene).elements.is_empty());
        scene
            .component_mut::<UiSpriteImage>(owner)
            .unwrap()
            .unwrap()
            .sprite = "missing".into();
        assert!(crate::extract_scene_ui(&scene, [100.0; 2], 8).is_err());
    }

    #[test]
    fn atlas_sprites_share_texture_and_resolve_distinct_uv_and_nine_slice() {
        let mut scene = SceneGraph::new(6);
        let panel_definition = scene.spawn(None, Transform::default()).unwrap();
        let mut panel = sprite("panel");
        panel.uv_min = [0.0, 0.0];
        panel.uv_max = [0.5, 0.5];
        panel.borders = [8.0; 4];
        panel.source_size = Some([64.0, 64.0]);
        scene
            .insert_component(panel_definition, panel.clone())
            .unwrap();
        let gem_definition = scene.spawn(None, Transform::default()).unwrap();
        let mut gem = sprite("gem");
        gem.uv_min = [0.5, 0.5];
        gem.uv_max = [1.0, 1.0];
        gem.source_size = Some([32.0, 32.0]);
        scene.insert_component(gem_definition, gem.clone()).unwrap();

        let panel_owner = spawn_element(&mut scene);
        scene
            .insert_component(
                panel_owner,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        let gem_owner = spawn_element(&mut scene);
        scene
            .insert_component(
                gem_owner,
                UiSpriteImage {
                    sprite: "gem".into(),
                },
            )
            .unwrap();

        let snapshot = extract(&scene);
        let panel_image = image_of(&snapshot, panel_owner);
        let gem_image = image_of(&snapshot, gem_owner);
        assert_eq!(panel_image.texture, "ui/atlas");
        assert_eq!(gem_image.texture, "ui/atlas");
        assert_eq!(panel_image.uv_min, [0.0, 0.0]);
        assert_eq!(panel_image.uv_max, [0.5, 0.5]);
        assert_eq!(gem_image.uv_min, [0.5, 0.5]);
        assert_eq!(gem_image.uv_max, [1.0, 1.0]);
        assert_eq!(panel_image.borders, [8.0; 4]);
        assert_eq!(gem_image.borders, [0.0; 4]);
        assert_eq!(panel_image.source_size, Some([64.0, 64.0]));
        assert_eq!(gem_image.source_size, Some([32.0, 32.0]));
        assert_eq!(panel_image.tint, [1.0; 4]);

        let patches = panel_image.patches([0.0, 0.0, 100.0, 100.0], [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(patches.len(), 9);
        assert_eq!(patches[0].uv_min, [0.0, 0.0]);
        assert!((patches[0].uv_max[0] - 0.04).abs() < 1e-5);
        assert!((patches[8].uv_max[0] - 0.5).abs() < 1e-5);
        assert!((patches[8].uv_max[1] - 0.5).abs() < 1e-5);
        let gem_patches = gem_image.patches([0.0, 0.0, 40.0, 40.0], [0.0, 0.0, 40.0, 40.0]);
        assert_eq!(gem_patches.len(), 1);
        assert_eq!(gem_patches[0].uv_min, [0.5, 0.5]);
        assert_eq!(gem_patches[0].uv_max, [1.0, 1.0]);
    }

    #[test]
    fn sprite_resolution_keeps_authored_presentation_and_materializes_defaults() {
        let mut scene = SceneGraph::new(6);
        let definition = scene.spawn(None, Transform::default()).unwrap();
        let mut panel = sprite("panel");
        panel.uv_min = [0.25, 0.25];
        panel.uv_max = [0.75, 0.75];
        panel.borders = [6.0; 4];
        panel.source_size = Some([48.0, 48.0]);
        scene.insert_component(definition, panel.clone()).unwrap();

        let plain_owner = spawn_element(&mut scene);
        scene
            .insert_component(
                plain_owner,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        let authored_owner = spawn_element(&mut scene);
        let authored = UiImage {
            texture: "ui/authored".into(),
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            borders: [2.0; 4],
            tint: [0.1, 0.2, 0.3, 0.4],
            mode: UiImageMode::Filled,
            preserve_aspect: true,
            aspect_fit: Some(UiImageAspectFit::FitHorizontally),
            aspect_ratio: Some(1.25),
            pixels_per_unit_multiplier: 2.0,
            fill_center: false,
            fill_method: UiImageFillMethod::Radial360,
            fill_origin: 2,
            fill_amount: 0.5,
            fill_clockwise: false,
            tile_size: Some([12.0, 16.0]),
            source_size: Some([100.0, 100.0]),
        };
        scene
            .insert_component(authored_owner, authored.clone())
            .unwrap();
        scene
            .insert_component(
                authored_owner,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();

        let snapshot = extract(&scene);
        let plain = image_of(&snapshot, plain_owner);
        let authored_image = image_of(&snapshot, authored_owner);
        assert_eq!(plain.texture, "ui/atlas");
        assert_eq!(plain.uv_min, [0.25, 0.25]);
        assert_eq!(plain.uv_max, [0.75, 0.75]);
        assert_eq!(plain.borders, [6.0; 4]);
        assert_eq!(plain.source_size, Some([48.0, 48.0]));
        assert_eq!(plain.tint, [1.0; 4]);
        assert_eq!(plain.mode, UiImageMode::Auto);
        assert_eq!(plain.pixels_per_unit_multiplier, 1.0);

        assert_eq!(authored_image.texture, "ui/atlas");
        assert_eq!(authored_image.uv_min, [0.25, 0.25]);
        assert_eq!(authored_image.uv_max, [0.75, 0.75]);
        assert_eq!(authored_image.borders, [6.0; 4]);
        assert_eq!(authored_image.source_size, Some([48.0, 48.0]));
        assert_eq!(authored_image.tint, [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(authored_image.mode, UiImageMode::Filled);
        assert_eq!(authored_image.pixels_per_unit_multiplier, 2.0);
        assert!(authored_image.preserve_aspect);
        assert_eq!(
            authored_image.aspect_fit,
            Some(UiImageAspectFit::FitHorizontally)
        );
        assert_eq!(authored_image.aspect_ratio, Some(1.25));
        assert!(!authored_image.fill_center);
        assert_eq!(authored_image.fill_method, UiImageFillMethod::Radial360);
        assert_eq!(authored_image.fill_origin, 2);
        assert_eq!(authored_image.fill_amount, 0.5);
        assert!(!authored_image.fill_clockwise);
        assert_eq!(authored_image.tile_size, Some([12.0, 16.0]));

        // Authored scene data and the absent image descriptor are untouched.
        assert_eq!(
            scene.component::<UiImage>(authored_owner).unwrap(),
            Some(&authored)
        );
        assert!(scene.component::<UiImage>(plain_owner).unwrap().is_none());

        // A sprite-level pixels_per_unit overrides the authored multiplier.
        scene
            .component_mut::<UiSpriteElement>(definition)
            .unwrap()
            .unwrap()
            .pixels_per_unit = Some(4.0);
        let snapshot = extract(&scene);
        assert_eq!(
            image_of(&snapshot, authored_owner).pixels_per_unit_multiplier,
            4.0
        );
        assert_eq!(
            image_of(&snapshot, plain_owner).pixels_per_unit_multiplier,
            4.0
        );
    }

    #[test]
    fn localization_texture_wins_after_sprite_resolution() {
        let mut scene = SceneGraph::new(8);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                table_owner,
                LocalizationAssetTable {
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into()],
                    entries: vec![LocalizationAssetEntry {
                        key: "hero".into(),
                        translations: std::collections::BTreeMap::from([(
                            "en".into(),
                            "ui/hero-en".into(),
                        )]),
                    }],
                },
            )
            .unwrap();
        let definition = scene.spawn(None, Transform::default()).unwrap();
        let mut panel = sprite("panel");
        panel.uv_max = [0.5, 0.5];
        panel.borders = [4.0; 4];
        scene.insert_component(definition, panel.clone()).unwrap();

        let owner = spawn_element(&mut scene);
        let authored = UiImage {
            texture: "ui/authored".into(),
            tint: [0.2, 0.4, 0.6, 0.8],
            ..UiImage::default()
        };
        scene.insert_component(owner, authored.clone()).unwrap();
        scene
            .insert_component(
                owner,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(owner, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        let snapshot = extract(&scene);
        let image = image_of(&snapshot, owner);
        assert_eq!(image.texture, "ui/hero-en");
        assert_eq!(image.uv_min, [0.0, 0.0]);
        assert_eq!(image.uv_max, [0.5, 0.5]);
        assert_eq!(image.borders, [4.0; 4]);
        assert_eq!(image.tint, [0.2, 0.4, 0.6, 0.8]);
        assert_eq!(scene.component::<UiImage>(owner).unwrap(), Some(&authored));

        // A sprite-only owner may also resolve a localized texture: the sprite
        // materializes the snapshot image, and localization overrides its texture.
        let sprite_only = spawn_element(&mut scene);
        scene
            .insert_component(
                sprite_only,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(sprite_only, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        let snapshot = extract(&scene);
        let image = image_of(&snapshot, sprite_only);
        assert_eq!(image.texture, "ui/hero-en");
        assert_eq!(image.uv_max, [0.5, 0.5]);
        assert_eq!(image.borders, [4.0; 4]);
        assert_eq!(image.tint, [1.0; 4]);

        // Missing localization keys keep the sprite texture.
        scene
            .component_mut::<UiLocalizedImage>(sprite_only)
            .unwrap()
            .unwrap()
            .key = "missing".into();
        let snapshot = extract(&scene);
        assert_eq!(image_of(&snapshot, sprite_only).texture, "ui/atlas");

        // UiLocalizedImage still requires an image source: UiImage or UiSpriteImage.
        let bare = spawn_element(&mut scene);
        scene
            .insert_component(bare, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        let error = crate::extract_scene_ui(&scene, [100.0; 2], 8).unwrap_err();
        assert!(
            error.to_string().contains("same-owner game.ui-image.v1"),
            "{error}"
        );
    }

    #[test]
    fn snapshots_without_sprite_images_are_unchanged_by_sprite_definitions() {
        let mut scene = SceneGraph::new(4);
        let owner = spawn_element(&mut scene);
        let image = UiImage {
            texture: "ui/frame".into(),
            borders: [8.0; 4],
            tint: [0.5, 0.4, 0.3, 0.2],
            ..UiImage::default()
        };
        scene.insert_component(owner, image.clone()).unwrap();
        let baseline = extract(&scene);
        assert_eq!(baseline.elements.len(), 1);
        assert_eq!(baseline.elements[0].image, Some(image));

        let definition = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(definition, sprite("unused"))
            .unwrap();
        assert_eq!(extract(&scene), baseline);
        assert_eq!(baseline.elements[0].descriptor, ui_element(None));
    }

    #[test]
    fn sprite_documents_round_trip_through_the_registry() {
        assert_eq!(UI_SPRITE_SCHEMA, "game.ui-sprite.v1");
        assert_eq!(UI_SPRITE_IMAGE_SCHEMA, "game.ui-sprite-image.v1");
        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let json = r#"{"version":1,"objects":[{"id":"atlas","parent":null,"name":"Atlas","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-sprite.v1":{"name":"panel","texture":"ui/atlas","uv_min":[0.0,0.0],"uv_max":[0.5,0.5],"borders":[8.0,8.0,8.0,8.0],"source_size":[64.0,64.0],"pixels_per_unit":2.0}}},{"id":"ui","parent":null,"name":"UI","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-element.v1":{"origin":[0.25,0.5],"size":[0.5,0.5],"color":[0.25,0.5,0.75,1.0],"layer":0,"enabled":true},"game.ui-sprite-image.v1":{"sprite":"panel"}}}]}"#;
        let doc = SceneDocument::from_json(json).unwrap();
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = crate::extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        let image = snapshot
            .elements
            .iter()
            .find(|element| element.image.is_some())
            .unwrap()
            .image
            .as_ref()
            .unwrap();
        assert_eq!(image.texture, "ui/atlas");
        assert_eq!(image.uv_max, [0.5, 0.5]);
        assert_eq!(image.borders, [8.0; 4]);
        assert_eq!(image.source_size, Some([64.0, 64.0]));
        assert_eq!(image.pixels_per_unit_multiplier, 2.0);
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
        crate::validate_game_descriptors(&loaded.graph, 8).unwrap();

        assert!(serde_json::from_str::<UiSpriteImage>(r#"{"sprite":"panel"}"#).is_ok());
        assert!(serde_json::from_str::<UiSpriteImage>(r#"{"sprite":"panel","extra":1}"#).is_err());
        assert!(serde_json::from_str::<UiSpriteImage>("{}").is_err());
        assert!(serde_json::from_str::<UiSpriteElement>(r#"{"name":"panel"}"#).is_err());
    }
}
