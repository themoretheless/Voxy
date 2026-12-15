//! Shared bounded input policy for scene fonts, audio and liquid materials on each game host.
use std::collections::{BTreeMap, BTreeSet};
use voxy_assets::{AssetId, AssetLocations};
use voxy_scene::SceneGraph;
use voxy_text::TextFont;

/// Fonts indexed by the scene's logical asset names.
pub type SceneFonts = BTreeMap<String, TextFont>;
/// Decoded clips indexed by the scene's logical asset names.
pub type SceneClips = BTreeMap<String, voxy_audio::Clip>;

/// Includes inactive elements and tooltip-only fonts so editor, package and
/// player observe the same complete dependency set before a hover occurs.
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
    let snapshot = crate::extract_scene_audio(scene, 128).map_err(|e| e.to_string())?;
    let mut clips = BTreeMap::new();
    let mut remaining = crate::SceneAudioSnapshot::MAX_CLIP_FRAMES;
    for (id, recipe) in snapshot.import_recipes().map_err(|e| e.to_string())? {
        let path = assets
            .source(&id)
            .ok_or_else(|| format!("missing audio asset {}", id.0))?;
        let settings = if let Some(cfg_asset) = &recipe {
            let cfg_path = assets
                .source(&AssetId(cfg_asset.clone()))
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
        remaining = remaining
            .checked_sub(imported.value().frame_count())
            .ok_or("play audio PCM budget exceeded")?;
        clips.insert(id.0, imported.value().clone());
    }
    Ok(clips)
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
