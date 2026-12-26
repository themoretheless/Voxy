//! Shared bounded input policy for scene fonts, audio and liquid materials on each game host.
use std::collections::{BTreeMap, BTreeSet};
use voxy_assets::{AssetId, AssetLocations};
use voxy_scene::SceneGraph;
use voxy_text::TextFont;

/// Fonts indexed by the scene's logical asset names.
pub type SceneFonts = BTreeMap<String, TextFont>;
/// Decoded clips indexed by the scene's logical asset names.
pub type SceneClips = BTreeMap<String, voxy_audio::Clip>;

/// Includes inactive elements, tooltip-only fonts and resolved
/// `UiLocalizedFont` names for the active locale so editor, package and player
/// observe the same complete dependency set before a hover occurs. The
/// scene-wide asset table supplies font keys (never pseudo-localized); the
/// selected text table only affects shared localization validation.
///
/// # Errors
/// Rejects the UI font count budget and malformed localization metadata.
pub fn scene_font_ids(scene: &SceneGraph) -> Result<BTreeSet<AssetId>, String> {
    let mut ids = BTreeSet::new();
    let labels = scene
        .components::<crate::UiElement>()
        .filter_map(|(_, ui)| ui.text.as_ref().map(|text| &text.font));
    let tips = scene
        .components::<crate::UiTooltip>()
        .map(|(_, tip)| &tip.font);
    for id in labels.chain(tips) {
        ids.insert(AssetId(id.clone()));
        if ids.len() > 8 {
            return Err("game UI font count budget".into());
        }
    }
    let localized = crate::ui_scene::resolve_all_scene_ui_localized_font_keys(scene)
        .map_err(|error| error.to_string())?;
    for font in localized {
        ids.insert(AssetId(font));
        if ids.len() > 8 {
            return Err("game UI font count budget".into());
        }
    }
    Ok(ids)
}

/// Load each referenced font once, including fonts on inactive elements.
/// # Errors
/// Rejects missing or invalid fonts and count or input budget overflow.
pub fn load_scene_fonts(
    assets: &AssetLocations,
    scene: &SceneGraph,
    mut read: impl FnMut(&AssetId, usize) -> Result<Vec<u8>, String>,
) -> Result<SceneFonts, String> {
    let mut fonts = BTreeMap::new();
    let ids = scene_font_ids(scene)?;
    let mut inputs = voxy_assets::ImportInputs::new(8, 16 * 1024 * 1024);
    for id in ids {
        let path = assets
            .source(&id)
            .ok_or_else(|| format!("unresolved UI font asset {}", id.0))?;
        let font = crate::decode_ui_font_observed(&mut inputs, path.observation_id(), &mut read)
            .map_err(|e| format!("UI font {} ({}): {e}", id.0, path.as_str()))?;
        fonts.insert(id.0, font);
    }
    Ok(fonts)
}

/// Decode the scene's active audio recipes at the host's output rate.
/// # Errors
/// Rejects invalid audio descriptors, unresolved sources and excess PCM.
pub fn load_scene_clips(
    assets: &AssetLocations,
    scene: &SceneGraph,
    rate: u32,
    mut read: impl FnMut(&AssetId, usize) -> Result<Vec<u8>, String>,
) -> Result<SceneClips, String> {
    load_scene_clips_with(scene, |id, recipe| {
        load_clip(assets, id, recipe, rate, &mut read)
    })
}

/// Resolve the scene's active audio recipes through a host-owned clip source.
/// The PCM budget covers the scene whether a clip was decoded now or earlier.
/// # Errors
/// Rejects invalid audio descriptors, failed clips and excess PCM.
pub fn load_scene_clips_with(
    scene: &SceneGraph,
    mut load: impl FnMut(&AssetId, Option<&str>) -> Result<voxy_audio::Clip, String>,
) -> Result<SceneClips, String> {
    let snapshot = crate::extract_scene_audio(scene, 128).map_err(|e| e.to_string())?;
    let mut clips = BTreeMap::new();
    let mut remaining = crate::SceneAudioSnapshot::MAX_CLIP_FRAMES;
    for (id, recipe) in snapshot.import_recipes().map_err(|e| e.to_string())? {
        let clip = load(&id, recipe.as_deref())?;
        remaining = remaining
            .checked_sub(clip.frame_count())
            .ok_or("play audio PCM budget exceeded")?;
        clips.insert(id.0, clip);
    }
    Ok(clips)
}

/// Decode one audio asset with its optional import recipe.
/// # Errors
/// Rejects unresolved sources, invalid recipes and undecodable audio.
pub fn load_clip(
    assets: &AssetLocations,
    id: &AssetId,
    recipe: Option<&str>,
    rate: u32,
    mut read: impl FnMut(&AssetId, usize) -> Result<Vec<u8>, String>,
) -> Result<voxy_audio::Clip, String> {
    let path = assets
        .source(id)
        .ok_or_else(|| format!("missing audio asset {}", id.0))?;
    let settings = if let Some(cfg_asset) = recipe {
        let cfg_path = assets
            .source(&AssetId(cfg_asset.to_owned()))
            .ok_or_else(|| format!("missing audio settings {cfg_asset}"))?;
        let raw = read(&cfg_path.observation_id(), 4096)?;
        crate::AudioImportConfig::from_json(&raw)
            .and_then(|cfg| cfg.settings(rate))
            .map_err(|e| e.to_string())?
    } else {
        crate::AudioImportSettings {
            target_rate: rate,
            max_input_bytes: 8 * 1024 * 1024,
            max_frames: 480_000,
            max_filter_evaluations: 480_000 * 65,
        }
    };
    let imported = crate::import_wav_asset(path.observation_id(), settings, &mut read)
        .map_err(|e| e.to_string())?;
    Ok(imported.value().clone())
}

/// Resolve all authored liquid sources and attach body-only scenes to the same solver.
/// # Errors
/// Reports unavailable or malformed material inputs and incompatible scene bindings.
pub fn load_scene_liquid(
    assets: &AssetLocations,
    scene: &SceneGraph,
    mut read: impl FnMut(&AssetId, usize) -> Result<Vec<u8>, String>,
) -> Result<Option<crate::SceneLiquidRuntime>, String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct MaterialFile {
        rest_density: f64,
        sound_speed: f64,
        viscosity: f64,
        #[serde(default)]
        optics: Option<[f32; 4]>,
    }
    let names: BTreeSet<String> = scene
        .components::<crate::LiquidSource>()
        .map(|(_, s)| s.material_asset.clone())
        .collect();
    if names.is_empty() && scene.components::<crate::LiquidBody>().next().is_none() {
        return Ok(None);
    }
    let mut materials = Vec::new();
    for name in names {
        let src = assets
            .source(&AssetId(name.clone()))
            .ok_or_else(|| format!("missing liquid material {name}"))?;
        let raw = read(&src.observation_id(), 65_536)?;
        let parsed: MaterialFile =
            serde_json::from_slice(&raw).map_err(|e| format!("liquid material {name}: {e}"))?;
        let _ = parsed.optics;
        materials.push((
            name,
            physics::liquid::Material {
                rest_density: parsed.rest_density,
                sound_speed: parsed.sound_speed,
                viscosity: parsed.viscosity,
            },
        ));
    }
    if materials.is_empty() {
        materials.push((
            "__empty-fluid-reference".into(),
            physics::liquid::Material::WATER,
        ));
    }
    crate::SceneLiquidRuntime::new(scene, materials, physics::liquid::Config::default(), 128)
        .map(Some)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::{
        LocalizationAssetEntry, LocalizationAssetTable, LocalizationLocale, UiLocalizedFont,
    };
    use crate::{UiElement, UiText};
    use voxy_scene::Transform;

    fn label(font: &str) -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [0.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: Some(UiText {
                font: font.into(),
                content: "Label".into(),
                size: 18.0,
                color: [1.0; 4],
            }),
        }
    }

    fn font_table(default_locale: &str) -> LocalizationAssetTable {
        LocalizationAssetTable {
            default_locale: default_locale.into(),
            fallback_locale: Some("fr".into()),
            locales: vec!["en".into(), "fr".into(), "de".into()],
            entries: vec![LocalizationAssetEntry {
                key: "font.hero".into(),
                translations: [
                    ("en", "fonts/hero-en.ttf"),
                    ("fr", "fonts/hero-fr.ttf"),
                    ("de", "fonts/hero-de.ttf"),
                ]
                .into_iter()
                .map(|(locale, font)| (locale.to_owned(), font.to_owned()))
                .collect(),
            }],
        }
    }

    fn font_ids(scene: &SceneGraph) -> BTreeSet<String> {
        scene_font_ids(scene)
            .unwrap()
            .into_iter()
            .map(|id| id.0)
            .collect()
    }

    #[test]
    fn scene_font_ids_include_resolved_localized_fonts_and_follow_active_locale() {
        let mut scene = SceneGraph::new(8);
        let authored = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(authored, label("fonts/body.ttf"))
            .unwrap();
        let localized = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(localized, label("fonts/body.ttf"))
            .unwrap();
        scene
            .insert_component(
                localized,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned()])
        );

        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(table_owner, font_table("en"))
            .unwrap();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned(), "fonts/hero-en.ttf".to_owned()])
        );

        // Inactive owners are still part of the font dependency set.
        scene.set_active(localized, false).unwrap();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned(), "fonts/hero-en.ttf".to_owned()])
        );

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned(), "fonts/hero-de.ttf".to_owned()])
        );

        // An inactive asset table or a missing key contributes no font name.
        scene.set_active(table_owner, false).unwrap();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned()])
        );
        scene.set_active(table_owner, true).unwrap();
        scene
            .component_mut::<UiLocalizedFont>(localized)
            .unwrap()
            .unwrap()
            .key = "font.missing".into();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned()])
        );
    }

    #[test]
    fn scene_font_ids_follow_selector_fallback_locales_before_legacy_fallback() {
        let mut scene = SceneGraph::new(8);
        let localized = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(localized, label("fonts/body.ttf"))
            .unwrap();
        scene
            .insert_component(
                localized,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();
        let mut table = font_table("en");
        table.locales.push("ru".into());
        table.entries[0]
            .translations
            .insert("ru".into(), "fonts/hero-ru.ttf".into());
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(table_owner, table).unwrap();
        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "es".into(),
                    fallback_locales: vec!["ru".into()],
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned(), "fonts/hero-ru.ttf".to_owned()])
        );

        // Authored fallback order beats the legacy table fallback.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["de".into(), "ru".into()];
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned(), "fonts/hero-de.ttf".to_owned()])
        );

        // A missing fallback tag is skipped; legacy French applies afterwards.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["xx".into()];
        assert_eq!(
            font_ids(&scene),
            BTreeSet::from(["fonts/body.ttf".to_owned(), "fonts/hero-fr.ttf".to_owned()])
        );
    }

    #[test]
    fn scene_font_ids_count_resolved_fonts_against_the_budget_and_validate_metadata() {
        let mut scene = SceneGraph::new(24);
        for index in 0..8 {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(owner, label(&format!("fonts/body-{index}.ttf")))
                .unwrap();
        }
        assert_eq!(scene_font_ids(&scene).unwrap().len(), 8);
        let localized = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(localized, label("fonts/body-0.ttf"))
            .unwrap();
        scene
            .insert_component(
                localized,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(table_owner, font_table("en"))
            .unwrap();
        assert!(scene_font_ids(&scene).is_err());
        // A resolved name already present in the authored set fits the budget.
        scene
            .component_mut::<UiLocalizedFont>(localized)
            .unwrap()
            .unwrap()
            .key = "font.hero".into();
        scene
            .component_mut::<LocalizationAssetTable>(table_owner)
            .unwrap()
            .unwrap()
            .entries[0]
            .translations
            .insert("en".into(), "fonts/body-0.ttf".into());
        assert_eq!(scene_font_ids(&scene).unwrap().len(), 8);
        // Malformed localization metadata still rejects through the shared check.
        scene
            .component_mut::<UiLocalizedFont>(localized)
            .unwrap()
            .unwrap()
            .key = String::new();
        assert!(scene_font_ids(&scene).is_err());
    }
}

#[cfg(test)]
mod random_container_resource_tests {
    use super::*;
    use crate::AudioSource;
    use crate::audio_scene::{AudioRandomContainerElement, AudioRandomPlaybackMode};
    use voxy_assets::SourcePath;
    use voxy_scene::Transform;

    fn wav(sample: i16) -> Vec<u8> {
        let mut bytes = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&48_000_u32.to_le_bytes());
        bytes.extend_from_slice(&96_000_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data\x02\0\0\0");
        bytes.extend_from_slice(&sample.to_le_bytes());
        bytes
    }

    #[test]
    fn load_scene_clips_decodes_every_random_container_variant() {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AudioSource {
                    asset: "authored".into(),
                    looping: true,
                    spatial: false,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioRandomContainerElement {
                    assets: vec!["clip-a".into(), "clip-b".into()],
                    playback_mode: AudioRandomPlaybackMode::Sequential,
                    avoid_repeating: false,
                    start_index: 0,
                    seed: 0,
                },
            )
            .unwrap();
        let mut assets = AssetLocations::new(2, 128);
        for key in ["clip-a", "clip-b"] {
            assets
                .bind(
                    AssetId(key.into()),
                    SourcePath::new(format!("{key}.wav")).unwrap(),
                )
                .unwrap();
        }
        let mut reads = 0;
        let clips = load_scene_clips(&assets, &scene, 48_000, |id, limit| {
            reads += 1;
            let sample = if id.0.contains("clip-a") {
                8_192_i16
            } else {
                16_384_i16
            };
            let bytes = wav(sample);
            if bytes.len() > limit {
                Err("audio input budget".into())
            } else {
                Ok(bytes)
            }
        })
        .unwrap();
        assert!(reads >= 2);
        assert_eq!(clips.len(), 2);
        assert!(clips.contains_key("clip-a"));
        assert!(clips.contains_key("clip-b"));
        let first_sample = |key: &str| {
            let bytes = clips[key].to_pcm_bytes().unwrap();
            f32::from_le_bytes(bytes[16..20].try_into().unwrap())
        };
        assert!((first_sample("clip-a") - 0.25).abs() < 1e-4);
        assert!((first_sample("clip-b") - 0.5).abs() < 1e-4);
    }
}
