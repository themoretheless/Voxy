//! Import-setting drafts share the scene undo store; files change only on Save.
use super::{App, EditorError, InspectorMode};
use std::collections::BTreeMap;
use voxy_gameplay::AudioImportConfig;
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct AudioSettingsDraft {
    pub(super) config: AudioImportConfig,
    pub(super) source: String,
    pub(super) observations: Vec<(String, [u8; 32])>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct ModelSettingsDraft {
    pub(super) config: super::import::ModelImportConfig,
    pub(super) source: String,
    pub(super) sidecar_existed: bool,
    pub(super) observations: Vec<(String, [u8; 32])>,
    /// Material selector: 0 edits model-wide values, 1..=N edits one material's overrides.
    #[serde(default)]
    pub(super) selected_material: usize,
}

// Drafts stay inline so synchronized panel updates never allocate per frame.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub(super) enum ImportSettingsDraft {
    Audio(AudioSettingsDraft),
    Model(ModelSettingsDraft),
    Part(PartSizesDraft),
}

/// The wanted sizes of a part. See `app::part_sizes`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PartSizesDraft {
    pub(super) part_sizes: BTreeMap<String, f64>,
    /// Sizes before the first edit, for when undo goes past it.
    pub(super) sizes_before: BTreeMap<String, f64>,
}

// Fixed-capacity import state keeps every draft and panel-revision consumer `Copy`.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ActiveImportConfig {
    Audio(AudioImportConfig),
    Model(super::import::ModelImportConfig, ModelFields),
}

type Drafts = BTreeMap<String, ImportSettingsDraft>;

const MAX_MODEL_MATERIALS: usize = voxy_model::MAX_MATERIAL_OVERRIDES;

#[derive(Clone, Copy, PartialEq, Eq)]
struct MaterialKeySlot {
    len: u8,
    bytes: [u8; voxy_model::MAX_MATERIAL_KEY_BYTES],
}

impl MaterialKeySlot {
    const EMPTY: Self = Self {
        len: 0,
        bytes: [0; voxy_model::MAX_MATERIAL_KEY_BYTES],
    };

    fn new(key: &str) -> Option<Self> {
        if !voxy_model::is_valid_material_key(key) {
            return None;
        }
        let mut bytes = [0; voxy_model::MAX_MATERIAL_KEY_BYTES];
        bytes[..key.len()].copy_from_slice(key.as_bytes());
        Some(Self {
            len: key.len() as u8,
            bytes,
        })
    }

    fn as_str(&self) -> &str {
        self.bytes
            .get(..self.len as usize)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or_default()
    }
}

impl std::fmt::Debug for MaterialKeySlot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("MaterialKeySlot")
            .field(&self.as_str())
            .finish()
    }
}

/// Only expose controls whose values are consumed by both model import paths.
///
/// The bounded fixed key list keeps `ModelFields` `Copy` so panel revisions carry
/// the material selector and available keys without changing the panel cache types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelFields {
    kind: ModelFieldKind,
    material_count: u8,
    selected_material: u8,
    material_keys: [MaterialKeySlot; MAX_MODEL_MATERIALS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModelFieldKind {
    Geometry,
    Texture,
    Both,
}

impl ModelFields {
    const fn new(kind: ModelFieldKind) -> Self {
        Self {
            kind,
            material_count: 0,
            selected_material: 0,
            material_keys: [MaterialKeySlot::EMPTY; MAX_MODEL_MATERIALS],
        }
    }

    #[allow(non_upper_case_globals)]
    pub(crate) const Geometry: Self = Self::new(ModelFieldKind::Geometry);
    #[allow(non_upper_case_globals)]
    pub(crate) const Texture: Self = Self::new(ModelFieldKind::Texture);
    #[allow(non_upper_case_globals)]
    pub(crate) const Both: Self = Self::new(ModelFieldKind::Both);

    pub(crate) fn material_count(&self) -> usize {
        self.material_count as usize
    }

    pub(crate) fn material_keys(&self) -> impl Iterator<Item = &str> {
        self.material_keys[..self.material_count()]
            .iter()
            .map(MaterialKeySlot::as_str)
    }

    pub(crate) fn selected_index(&self) -> usize {
        self.selected_material as usize
    }

    /// Selects a material index (`0` = model-wide), resetting to model-wide when
    /// the saved index is out of range for the current asset.
    pub(crate) fn with_selected(mut self, selected: usize) -> Self {
        self.selected_material = if selected <= self.material_count() {
            selected as u8
        } else {
            0
        };
        self
    }

    /// `(1-based selector value, key)` for the selected material, if any.
    pub(crate) fn selected_material(&self) -> Option<(usize, &str)> {
        let index = self.selected_index();
        if index == 0 || index > self.material_count() {
            return None;
        }
        Some((index, self.material_keys[index - 1].as_str()))
    }
}
/// A first edit should preserve a glTF sampler when the sidecar can express it.
/// Mixed samplers instead start from explicit model-wide defaults and keep each
/// representable material's authored sampler as a per-material override. Inferred
/// overrides only write fields that differ from model-wide values and stop before
/// the canonical pretty sidecar leaves no headroom for edits, so `model_defaults`
/// always returns a config that [`crate::import::ModelImportConfig::validate`] accepts.
pub(crate) fn model_defaults(
    asset: &crate::import::EditorAsset,
) -> crate::import::ModelImportConfig {
    let mut by_material: BTreeMap<&str, Vec<(voxy_render::TextureSampling, bool)>> =
        BTreeMap::new();
    if let Some(model) = &asset.animated {
        for primitive in &model.primitives {
            if let Some(texture) = primitive.base_color_texture {
                by_material
                    .entry(primitive.material.as_str())
                    .or_default()
                    .push((texture.sampling, texture.use_mips));
            }
        }
    }
    for node in &asset.nodes {
        if node.image.is_some() {
            by_material
                .entry(node.material.as_str())
                .or_default()
                .push((node.sampling, node.use_mips));
        }
    }
    let bindings: Vec<_> = by_material
        .values()
        .flat_map(|bindings| bindings.iter().copied())
        .collect();
    let Some(&(sampler, mips)) = bindings.first() else {
        return Default::default();
    };
    let uniform = bindings.iter().all(|binding| *binding == (sampler, mips));
    if uniform && let Some(settings) = representable_sampler(sampler, mips) {
        return crate::import::ModelImportConfig {
            texture_linear: settings.texture_linear.unwrap_or(true),
            texture_wrap: settings.texture_wrap.unwrap_or_default(),
            texture_anisotropy: settings.texture_anisotropy.unwrap_or(1),
            texture_mips: settings.texture_mips.unwrap_or(true),
            ..Default::default()
        };
    }
    let mut config = crate::import::ModelImportConfig::default();
    for (material, bindings) in &by_material {
        let Some(&first) = bindings.first() else {
            continue;
        };
        if bindings.iter().any(|binding| *binding != first) {
            continue;
        }
        let Some(settings) = representable_sampler(first.0, first.1) else {
            continue;
        };
        let relative = differing_fields(settings, &config);
        if relative.is_empty() {
            continue;
        }
        let mut candidate = config;
        if candidate.materials.insert(material, relative).is_err() {
            break;
        }
        let fits = serde_json::to_vec_pretty(&candidate).is_ok_and(|bytes| {
            bytes.len() <= voxy_model::MAX_IMPORT_CONFIG_BYTES - MODEL_DEFAULTS_HEADROOM
        });
        if !fits || candidate.validate().is_err() {
            break;
        }
        config = candidate;
    }
    config
}

/// Bytes left below the 4096-byte sidecar limit so a model-wide edit or one new
/// material override still validates after opening inferred mixed-sampler defaults.
pub(crate) const MODEL_DEFAULTS_HEADROOM: usize = 256;

/// Keeps only fields whose resolved value differs from the model-wide setting.
fn differing_fields(
    settings: voxy_model::MaterialTextureSettings,
    config: &crate::import::ModelImportConfig,
) -> voxy_model::MaterialTextureSettings {
    let linear = settings.texture_linear.unwrap_or(config.texture_linear);
    let mips = settings.texture_mips.unwrap_or(config.texture_mips);
    let wrap = settings.texture_wrap.unwrap_or(config.texture_wrap);
    let anisotropy = settings
        .texture_anisotropy
        .unwrap_or(config.texture_anisotropy);
    voxy_model::MaterialTextureSettings {
        texture_linear: (linear != config.texture_linear).then_some(linear),
        texture_mips: (mips != config.texture_mips).then_some(mips),
        texture_wrap: (wrap != config.texture_wrap).then_some(wrap),
        texture_anisotropy: (anisotropy != config.texture_anisotropy).then_some(anisotropy),
    }
}

fn representable_sampler(
    sampler: voxy_render::TextureSampling,
    mips: bool,
) -> Option<voxy_model::MaterialTextureSettings> {
    let linear = sampler.min_filter == voxy_render::TextureFilter::Linear;
    if sampler.wrap_u != sampler.wrap_v
        || sampler.min_filter != sampler.mag_filter
        || (mips
            && sampler
                .mipmap_filter
                .is_some_and(|m| m != sampler.min_filter))
        || !(1..=16).contains(&sampler.anisotropy)
        || (sampler.anisotropy > 1 && (!linear || !mips))
    {
        return None;
    }
    Some(voxy_model::MaterialTextureSettings {
        texture_linear: Some(linear),
        texture_mips: Some(mips),
        texture_wrap: Some(sampler.wrap_u),
        texture_anisotropy: Some(sampler.anisotropy),
    })
}
impl ModelFields {
    pub(crate) fn for_asset(asset: &crate::import::EditorAsset) -> Result<Self, String> {
        if asset.lod.is_some() || asset.skinned_lod.is_some() {
            return Err("certified-LOD model import settings are unsupported".into());
        }
        let kind = if let Some(model) = &asset.animated {
            if model
                .primitives
                .iter()
                .any(|p| p.base_color_texture.is_some())
            {
                ModelFieldKind::Texture
            } else {
                return Err(
                    "animated or skinned models without a base color texture have no import controls"
                        .into(),
                );
            }
        } else if asset.nodes.iter().any(|n| n.image.is_some()) {
            ModelFieldKind::Both
        } else {
            ModelFieldKind::Geometry
        };
        let mut fields = match kind {
            ModelFieldKind::Geometry => Self::Geometry,
            ModelFieldKind::Texture => Self::Texture,
            ModelFieldKind::Both => Self::Both,
        };
        for key in asset.material_keys().iter().take(MAX_MODEL_MATERIALS) {
            if let Some(slot) = MaterialKeySlot::new(key) {
                fields.material_keys[fields.material_count()] = slot;
                fields.material_count += 1;
            }
        }
        Ok(fields)
    }
    pub(crate) fn allows(self, index: usize) -> bool {
        match index {
            0..=2 => self.kind != ModelFieldKind::Texture,
            3..=6 => self.kind != ModelFieldKind::Geometry,
            7 => self.kind != ModelFieldKind::Geometry && self.material_count > 0,
            _ => false,
        }
    }
    pub(crate) fn validate_change(
        self,
        before: &crate::import::ModelImportConfig,
        after: &crate::import::ModelImportConfig,
    ) -> Result<(), String> {
        after.validate()?;
        let geometry_changed = before.uniform_scale.to_bits() != after.uniform_scale.to_bits()
            || before.swap_yz != after.swap_yz
            || before.flip_v != after.flip_v
            || before.normals != after.normals;
        let texture_changed = before.sampling() != after.sampling()
            || before.texture_mips != after.texture_mips
            || material_overrides_differ(before, after);
        if self.kind == ModelFieldKind::Texture && geometry_changed {
            return Err("geometry changes are unsupported for animated or skinned models".into());
        }
        if self.kind == ModelFieldKind::Geometry && texture_changed {
            return Err("model has no base color texture".into());
        }
        if !texture_changed && !geometry_changed {
            return Err("no import settings changed".into());
        }
        Ok(())
    }
}

fn material_overrides_differ(
    before: &crate::import::ModelImportConfig,
    after: &crate::import::ModelImportConfig,
) -> bool {
    let mut left = before
        .materials
        .iter()
        .filter(|(_, settings)| !settings.is_empty());
    let mut right = after
        .materials
        .iter()
        .filter(|(_, settings)| !settings.is_empty());
    loop {
        match (left.next(), right.next()) {
            (None, None) => return false,
            (Some((left_key, left)), Some((right_key, right)))
                if left_key == right_key && left == right => {}
            _ => return true,
        }
    }
}
fn parse_toggle(value: &str) -> Result<bool, Box<dyn std::error::Error>> {
    match value.trim() {
        "0" | "false" => Ok(false),
        "1" | "true" => Ok(true),
        _ => Err("toggle setting expects 0 or 1".into()),
    }
}

fn parse_wrap(value: &str) -> Result<voxy_render::TextureWrap, Box<dyn std::error::Error>> {
    match value.trim() {
        "0" => Ok(voxy_render::TextureWrap::Clamp),
        "1" => Ok(voxy_render::TextureWrap::Repeat),
        "2" => Ok(voxy_render::TextureWrap::Mirror),
        _ => Err("wrap expects 0 clamp, 1 repeat or 2 mirror".into()),
    }
}

fn edit_material_override(
    draft: &mut ModelSettingsDraft,
    material: &str,
    index: usize,
    value: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let empty = value.trim().is_empty();
    let mut entry = draft
        .config
        .materials
        .get(material)
        .copied()
        .unwrap_or_default();
    match index {
        3 => {
            entry.texture_linear = if empty {
                None
            } else {
                Some(parse_toggle(value)?)
            }
        }
        4 => {
            entry.texture_mips = if empty {
                None
            } else {
                Some(parse_toggle(value)?)
            }
        }
        5 => {
            entry.texture_wrap = if empty {
                None
            } else {
                Some(parse_wrap(value)?)
            }
        }
        6 => {
            entry.texture_anisotropy = if empty {
                None
            } else {
                Some(
                    value
                        .trim()
                        .parse()
                        .map_err(|_| "anisotropy expects a whole number from 1 to 16")?,
                )
            };
        }
        _ => return Err("unknown material import setting".into()),
    }
    if entry.is_empty() {
        draft.config.materials.remove(material);
    } else {
        draft.config.materials.insert(material, entry)?;
    }
    draft.config.validate()?;
    Ok(())
}

impl App {
    fn model_fields(&self, key: &str) -> Result<ModelFields, String> {
        let asset = key.strip_prefix("model:").ok_or("missing model key")?;
        let snapshot = self
            .catalog
            .snapshot(&voxy_assets::AssetId(asset.to_owned()))
            .ok_or("wait for the model to load before editing import settings")?;
        ModelFields::for_asset(snapshot.value())
    }
    fn selected_import_target(&self) -> Result<(String, bool), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("no selected object")?;
        if let Some(id) = self
            .scene
            .component::<voxy_gameplay::AudioSource>(node)?
            .and_then(|source| source.import_settings.clone())
        {
            return Ok((id, true));
        }
        if let Some(model) = self.scene.component::<super::ModelInstance>(node)? {
            return Ok((format!("model:{}", model.asset.0), false));
        }
        Err("select an audio source with import_settings or a 3D model object".into())
    }
    fn settings_drafts(&self) -> Result<Drafts, Box<dyn std::error::Error>> {
        let value = self
            .authoring
            .history
            .as_ref()
            .ok_or("missing history")?
            .auxiliary();
        if value.is_null() {
            Ok(Drafts::new())
        } else {
            Ok(serde_json::from_value(value.clone())?)
        }
    }
    fn commit_draft(&mut self, key: String, draft: ImportSettingsDraft) -> Result<(), EditorError> {
        let mut drafts = self.settings_drafts().map_err(|e| e.to_string())?;
        if drafts.len() >= 128 && !drafts.contains_key(&key) {
            return Err("settings draft capacity exceeded".into());
        }
        drafts.insert(key, draft);
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit_auxiliary(
                serde_json::to_value(drafts)?,
                &self.authoring.authoring_project.registry,
            )?;
        Ok(())
    }
    pub(super) fn part_drafts(&self) -> BTreeMap<String, PartSizesDraft> {
        let drafts = self.settings_drafts().unwrap_or_default();
        let part = |(key, draft)| match draft {
            ImportSettingsDraft::Part(draft) => Some((key, draft)),
            _ => None,
        };
        drafts.into_iter().filter_map(part).collect()
    }
    pub(super) fn commit_part_draft(
        &mut self,
        key: String,
        draft: PartSizesDraft,
    ) -> Result<(), EditorError> {
        self.commit_draft(key, ImportSettingsDraft::Part(draft))
    }
    pub(crate) fn active_import_config(&self) -> Option<ActiveImportConfig> {
        let (key, _) = self.selected_import_target().ok()?;
        match self.settings_drafts().ok()?.get(&key)? {
            ImportSettingsDraft::Audio(d) => Some(ActiveImportConfig::Audio(d.config)),
            ImportSettingsDraft::Model(d) => Some(ActiveImportConfig::Model(
                d.config,
                self.model_fields(&key)
                    .ok()?
                    .with_selected(d.selected_material),
            )),
            ImportSettingsDraft::Part(_) => None,
        }
    }
    #[cfg(test)]
    pub(super) fn settings_config(&self) -> Option<AudioImportConfig> {
        match self.active_import_config()? {
            ActiveImportConfig::Audio(cfg) => Some(cfg),
            ActiveImportConfig::Model(..) => None,
        }
    }
    pub(super) fn open_audio_settings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let (key, is_audio) = self.selected_import_target()?;
        let (draft, source) = if is_audio {
            let d = self
                .authoring
                .authoring_project
                .audio_settings_draft(&key)?;
            let src = d.source.clone();
            (ImportSettingsDraft::Audio(d), src)
        } else {
            let asset = key.strip_prefix("model:").unwrap_or(&key);
            let snapshot = self
                .catalog
                .snapshot(&voxy_assets::AssetId(asset.into()))
                .ok_or("wait for model import")?;
            ModelFields::for_asset(snapshot.value())?;
            let mut d = self
                .authoring
                .authoring_project
                .model_settings_draft(asset)?;
            if !d.sidecar_existed {
                d.config = model_defaults(snapshot.value());
            }
            let src = d.source.clone();
            (ImportSettingsDraft::Model(d), src)
        };
        self.commit_draft(key, draft)?;
        self.authoring.settings_written.remove(&source);
        self.inspector = InspectorMode::ImportSettings;
        Ok(())
    }
    pub(super) fn edit_audio_settings(
        &mut self,
        index: usize,
        value: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (key, _) = self.selected_import_target()?;
        let mut drafts = self.settings_drafts()?;
        let draft = drafts
            .get_mut(&key)
            .ok_or("reopen import settings after undo/load")?;
        match draft {
            ImportSettingsDraft::Audio(audio) => {
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "import limits require whole nonnegative numbers")?;
                match index {
                    0 => audio.config.max_input_bytes = parsed,
                    1 => audio.config.max_frames = parsed,
                    2 => audio.config.max_filter_evaluations = parsed,
                    _ => return Err("unknown import setting".into()),
                }
                audio.config.settings(48000)?;
            }
            ImportSettingsDraft::Model(model) => {
                let fields = self
                    .model_fields(&key)?
                    .with_selected(model.selected_material);
                if !fields.allows(index) {
                    return Err("setting does not apply to this model".into());
                }
                let selected_material = fields.selected_material().map(|(_, key)| key.to_owned());
                match (index, selected_material) {
                    (7, _) => {
                        let raw = value.trim();
                        let selected: usize = if raw.is_empty() {
                            0
                        } else {
                            raw.parse().map_err(|_| {
                                "material selector expects 0 for all materials or a material index"
                            })?
                        };
                        if selected > fields.material_count() {
                            return Err(format!(
                                "material selector expects 0..={}",
                                fields.material_count()
                            )
                            .into());
                        }
                        model.selected_material = selected;
                    }
                    (3..=6, Some(material)) => {
                        edit_material_override(model, &material, index, value)?;
                    }
                    (0, _) => {
                        model.config.uniform_scale = value.parse::<f32>()?;
                        model.config.validate()?;
                    }
                    (1, _) => {
                        model.config.swap_yz = parse_toggle(value)?;
                        model.config.validate()?;
                    }
                    (2, _) => {
                        model.config.flip_v = parse_toggle(value)?;
                        model.config.validate()?;
                    }
                    (3, _) => {
                        model.config.texture_linear = parse_toggle(value)?;
                        model.config.validate()?;
                    }
                    (4, _) => {
                        model.config.texture_mips = parse_toggle(value)?;
                        model.config.validate()?;
                    }
                    (5, _) => {
                        model.config.texture_wrap = parse_wrap(value)?;
                        model.config.validate()?;
                    }
                    (6, _) => {
                        model.config.texture_anisotropy = value
                            .trim()
                            .parse()
                            .map_err(|_| "anisotropy expects a whole number from 1 to 16")?;
                        model.config.validate()?;
                    }
                    _ => return Err("unknown import setting".into()),
                }
            }
            ImportSettingsDraft::Part(_) => return Err("these are part sizes".into()),
        }
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit_auxiliary(
                serde_json::to_value(drafts)?,
                &self.authoring.authoring_project.registry,
            )?;
        self.field = None;
        Ok(())
    }
    pub(super) fn save_audio_settings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let (key, _) = self.selected_import_target()?;
        let drafts = self.settings_drafts()?;
        let draft = drafts
            .get(&key)
            .ok_or("open import settings before saving")?;
        let (source, digest) = match draft {
            ImportSettingsDraft::Audio(audio) => {
                let d = self
                    .authoring
                    .authoring_project
                    .save_audio_settings(audio, &self.authoring.settings_written)?;
                (audio.source.clone(), d)
            }
            ImportSettingsDraft::Model(model) => {
                let asset = voxy_assets::AssetId(
                    key.strip_prefix("model:")
                        .ok_or("missing model key")?
                        .to_owned(),
                );
                let snapshot = self.catalog.snapshot(&asset).ok_or("model is not loaded")?;
                let d = self.authoring.authoring_project.save_model_settings(
                    &asset,
                    &snapshot,
                    model,
                    &self.authoring.settings_written,
                )?;
                self.reload.insert(asset);
                (model.source.clone(), d)
            }
            ImportSettingsDraft::Part(_) => return Err("these are part sizes".into()),
        };
        self.authoring.settings_written.insert(source, digest);
        if let Some(window) = &self.window {
            window.set_title("Voxy — import settings saved");
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use winit::keyboard::KeyCode;
    #[test]
    fn manifest_relocation_rejects_stale_settings_save_until_explicit_reload() {
        let root = std::env::temp_dir().join(format!(
            "voxy-settings-binding-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let a = root.join("a.json");
        let b = root.join("b.json");
        let config = AudioImportConfig {
            version: 1,
            max_input_bytes: 1024,
            max_frames: 10,
            max_filter_evaluations: 650,
        };
        config.save_file(&a).unwrap();
        config.save_file(&b).unwrap();
        let manifest = root.join("assets.json");
        let write_manifest = |source| {
            std::fs::write(
                &manifest,
                serde_json::to_vec(&serde_json::json!({
                    "version": 1, "assets": [{"asset": "settings", "source": source}]
                }))
                .unwrap(),
            )
            .unwrap();
        };
        write_manifest("a.json");
        let project = super::super::prefab_authoring::AuthoringProject::new(
            &root,
            &super::super::InputRecipe::Manifest(voxy_assets::AssetId("assets.json".into())),
        )
        .unwrap();
        let mut stale = project.audio_settings_draft("settings").unwrap();
        stale.config.max_frames = 9;
        write_manifest("b.json");
        assert!(
            project
                .save_audio_settings(&stale, &BTreeMap::new())
                .is_err()
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&a).unwrap()).unwrap(),
            config
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&b).unwrap()).unwrap(),
            config
        );
        let mut refreshed = project.audio_settings_draft("settings").unwrap();
        refreshed.config.max_frames = 9;
        project
            .save_audio_settings(&refreshed, &BTreeMap::new())
            .unwrap();
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&b).unwrap())
                .unwrap()
                .max_frames,
            9
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&a).unwrap()).unwrap(),
            config
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    pub(crate) fn verify_settings_editor(app: &mut App, path: &std::path::Path) {
        let scene = app.authoring_document().unwrap();
        let original = std::fs::read(path).unwrap();
        let composition = app.authoring.history.as_ref().unwrap().metadata().clone();
        app.panel_action(super::super::panels::Action::AudioSettingsLoad)
            .unwrap();
        assert_eq!(app.inspector, InspectorMode::ImportSettings);
        app.panel_action(super::super::panels::Action::Field(1))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("9")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 9);
        app.panel_action(super::super::panels::Action::Field(2))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("27000001")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        assert_eq!(
            app.settings_config().unwrap().max_filter_evaluations,
            27_000_001
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.settings_config().unwrap().max_filter_evaluations, 650);
        assert_eq!(std::fs::read(path).unwrap(), original);
        app.edit_key(KeyCode::F5).unwrap();
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(path).unwrap())
                .unwrap()
                .max_frames,
            9
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 10);
        app.panel_action(super::super::panels::Action::AudioSettingsSave)
            .unwrap();
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(path).unwrap())
                .unwrap()
                .max_frames,
            10
        );
        app.edit_key(KeyCode::KeyY).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 9);
        let outside = AudioImportConfig {
            max_frames: 8,
            ..app.settings_config().unwrap()
        };
        outside.save_file(path).unwrap();
        assert!(
            app.panel_action(super::super::panels::Action::AudioSettingsSave)
                .is_err()
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(path).unwrap()).unwrap(),
            outside
        );
        app.edit_key(KeyCode::F9).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 8);
        app.panel_action(super::super::panels::Action::Field(1))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("0")).unwrap();
        assert!(app.field_key(KeyCode::Enter, None).is_err());
        assert_eq!(app.settings_config().unwrap().max_frames, 8);
        app.panel_action(super::super::panels::Action::Field(1))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("10")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(super::super::panels::Action::AudioSettingsSave)
            .unwrap();
        assert_eq!(app.authoring_document().unwrap(), scene);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &composition
        );
        println!(
            "EDITOR IMPORT SETTINGS PASS: staged edits, undo/redo after save, external conflict and validated reload"
        );
    }

    fn assert_light_only_object_rejects_color_swatch(app: &mut App) {
        app.edit_key(KeyCode::KeyD).unwrap();
        let light_node = *app.instances.last().unwrap();
        app.scene
            .remove_component::<crate::SceneMaterial>(light_node)
            .unwrap();
        app.scene
            .insert_component(light_node, crate::DirectionalLight::default())
            .unwrap();
        app.commit_authoring().unwrap();
        app.selected = app.instances.len() - 1;
        let before = app.authoring_document().unwrap();
        assert!(
            app.panel_action(crate::panels::Action::ColorPreset(2))
                .is_err()
        );
        assert!(
            app.scene
                .component::<crate::SceneMaterial>(light_node)
                .unwrap()
                .is_none()
        );
        assert_eq!(app.authoring_document().unwrap(), before);
    }

    #[test]
    fn model_sidecar_import_settings_and_color_swatch_presets_work_end_to_end() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj_dir = temp.0.join("model_settings_proj");
        let proj = crate::project::create(&proj_dir, "ModelSettings").unwrap();
        std::fs::write(
            proj_dir.join("prop.obj"),
            "v 0 0 0\nv 1 0 0\nv 0 2 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n",
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"prop","source":"prop.obj"}]}"#,
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("main.scene.json"),
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [{
                    "id": "prop-node",
                    "parent": null,
                    "name": "Prop Node",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "editor.model.v1": "prop" }
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        let mut app = App::from_project(&proj).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app
            .catalog
            .snapshot(&voxy_assets::AssetId("prop".into()))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        // 1. Open model import settings via panel action, scale by 3.0, flip V, save sidecar.
        app.panel_action(crate::panels::Action::AudioSettingsLoad)
            .unwrap();
        assert_eq!(app.inspector, InspectorMode::ImportSettings);
        app.panel_action(crate::panels::Action::Field(0)).unwrap();
        app.field_key(KeyCode::Digit3, Some("3.0")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(crate::panels::Action::Field(2)).unwrap();
        app.field_key(KeyCode::Digit1, Some("1")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(crate::panels::Action::AudioSettingsSave)
            .unwrap();

        let sidecar_path = proj_dir.join("prop.obj.import.json");
        assert!(sidecar_path.is_file());
        let saved_cfg =
            crate::import::ModelImportConfig::from_json(&std::fs::read(&sidecar_path).unwrap())
                .unwrap();
        assert!((saved_cfg.uniform_scale - 3.0).abs() < 1e-6);
        assert!(saved_cfg.flip_v);

        // Wait for queued hot-reload of `prop` and verify vertices scaled by 3.0!
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            app.tick().unwrap();
            let snap = app
                .catalog
                .snapshot(&voxy_assets::AssetId("prop".into()))
                .unwrap();
            if (snap.value().mesh.vertices()[1].position[0] - 3.0).abs() < 1e-5 {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        // 2. Switch to Material inspector and click interactive color swatch preset #1.
        app.edit_key(KeyCode::KeyM).unwrap();
        assert_eq!(app.inspector, InspectorMode::Material);
        app.panel_action(crate::panels::Action::ColorPreset(1))
            .unwrap();
        let mat = app
            .scene
            .component::<crate::SceneMaterial>(app.instances[0])
            .unwrap()
            .unwrap();
        assert!((mat.tint[0] - 0.95).abs() < 1e-5);

        // 3. A light-only object has no color: the swatch must not add a stray material.
        assert_light_only_object_rejects_color_swatch(&mut app);
        app.stop_workers().unwrap();
    }

    #[test]
    fn skinned_model_import_settings_are_rejected_instead_of_saved_as_noops() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj_dir = temp.0.join("skinned_settings_proj");
        let proj = crate::project::create(&proj_dir, "SkinnedSettings").unwrap();
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/animated-triangle.glb");
        std::fs::copy(&fixture, proj_dir.join("hero.glb")).unwrap();
        std::fs::write(
            proj_dir.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"hero","source":"hero.glb"}]}"#,
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("main.scene.json"),
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [{
                    "id": "hero-node",
                    "parent": null,
                    "name": "Hero",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "editor.model.v1": "hero" }
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        let mut app = App::from_project(&proj).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while app
            .catalog
            .snapshot(&voxy_assets::AssetId("hero".into()))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline, "model did not import");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let error = app
            .panel_action(crate::panels::Action::AudioSettingsLoad)
            .expect_err("skinned model settings must be rejected");
        assert!(error.to_string().contains("skinned"), "{error}");
        assert_ne!(app.inspector, InspectorMode::ImportSettings);
        app.stop_workers().unwrap();
    }

    pub(crate) fn textured_project(root: &std::path::Path) -> std::path::PathBuf {
        let proj = crate::project::create(root, "Fox").unwrap();
        std::fs::write(
            root.join("fox.glb"),
            include_bytes!("../../voxy_render/examples/assets/fox/Fox.glb"),
        )
        .unwrap();
        std::fs::write(
            root.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"fox","source":"fox.glb"}]}"#,
        )
        .unwrap();
        std::fs::write(root.join("main.scene.json"),r#"{"version":1,"objects":[{"id":"hero","parent":null,"name":"Fox","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"fox"}}]}"#).unwrap();
        let cfg = crate::import::ModelImportConfig {
            uniform_scale: 3.,
            swap_yz: true,
            flip_v: true,
            ..Default::default()
        };
        crate::import::save_model_settings(&cfg, &root.join("fox.glb.import.json")).unwrap();
        proj
    }

    fn wait_for_texture(app: &mut App, wrap: voxy_render::TextureWrap) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            app.tick().unwrap();
            if let Some(asset) = app.catalog.snapshot(&voxy_assets::AssetId("fox".into())) {
                let texture = asset.value().animated.as_ref().unwrap().primitives[0]
                    .base_color_texture
                    .unwrap();
                if texture.sampling.wrap_u == wrap {
                    assert_eq!(texture.sampling.wrap_v, wrap);
                    if wrap == voxy_render::TextureWrap::Mirror {
                        assert_eq!(texture.sampling.anisotropy, 4);
                    }
                    return;
                }
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn animated_texture_controls_preserve_geometry_and_reopen_without_project() {
        use crate::panels::Action;
        use voxy_render::TextureWrap;
        let temp = crate::project_prefab_tests::Temp::new();
        let root = temp.0.join("game");
        let proj = textured_project(&root);
        let sidecar = root.join("fox.glb.import.json");
        let before = std::fs::read(&sidecar).unwrap();
        let mut app = App::from_project(&proj).unwrap();
        wait_for_texture(&mut app, TextureWrap::Clamp);
        app.panel_action(Action::AudioSettingsLoad).unwrap();
        assert!(matches!(
            app.active_import_config(),
            Some(ActiveImportConfig::Model(_, fields)) if fields.allows(3)
        ));
        assert!(app.panel_action(Action::AudioSettingsSave).is_err());
        for (index, value) in [(0, "2"), (1, "0"), (2, "0"), (5, "3"), (6, "17")] {
            assert!(app.edit_audio_settings(index, value).is_err());
        }
        assert_eq!(std::fs::read(&sidecar).unwrap(), before);
        for (index, value) in [(5, "2"), (6, "4")] {
            app.panel_action(Action::Field(index)).unwrap();
            app.field_key(KeyCode::Digit2, Some(value)).unwrap();
            app.field_key(KeyCode::Enter, None).unwrap();
        }
        assert!(app.edit_audio_settings(3, "0").is_err());
        app.panel_action(Action::AudioSettingsSave).unwrap();
        wait_for_texture(&mut app, TextureWrap::Mirror);
        app.stop_workers().unwrap();
        let cfg =
            crate::import::ModelImportConfig::from_json(&std::fs::read(&sidecar).unwrap()).unwrap();
        assert!(cfg.flip_v && cfg.swap_yz && (cfg.uniform_scale - 3.).abs() < f32::EPSILON);
        let mut reopened = App::from_project(&proj).unwrap();
        wait_for_texture(&mut reopened, TextureWrap::Mirror);
        reopened.stop_workers().unwrap();
        let output = temp.0.join("fox.vpak");
        crate::export_project_package(&proj, &output).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let archive = voxy_assets::ResourcePackage::from_bytes(
            &std::fs::read(&output).unwrap(),
            voxy_assets::PROJECT_PACKAGE_LIMITS,
        )
        .unwrap();
        let mut packaged = App::from_packaged_project(
            &output,
            crate::editor_component_registry().unwrap(),
            archive.into(),
        )
        .unwrap();
        wait_for_texture(&mut packaged, TextureWrap::Mirror);
        packaged.stop_workers().unwrap();
    }

    #[test]
    fn animated_texture_draft_cannot_overwrite_newer_sidecar() {
        let temp = crate::project_prefab_tests::Temp::new();
        let root = temp.0.join("game");
        let proj = textured_project(&root);
        let path = root.join("fox.glb.import.json");
        std::fs::remove_file(&path).unwrap();
        let mut app = App::from_project(&proj).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while app
            .catalog
            .snapshot(&voxy_assets::AssetId("fox".into()))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        app.open_audio_settings().unwrap();
        assert!(
            matches!(app.active_import_config(),Some(ActiveImportConfig::Model(cfg,fields)) if fields.allows(3) && cfg.texture_wrap==voxy_render::TextureWrap::Repeat)
        );
        assert!(app.save_audio_settings().is_err());
        assert!(!path.exists());
        app.edit_audio_settings(5, "2").unwrap();
        app.save_audio_settings().unwrap();
        app.edit_audio_settings(5, "1").unwrap();
        let external = crate::import::ModelImportConfig {
            uniform_scale: 7.,
            ..Default::default()
        };
        crate::import::save_model_settings(&external, &path).unwrap();
        let expected = std::fs::read(&path).unwrap();
        assert!(app.save_audio_settings().is_err());
        assert_eq!(std::fs::read(path).unwrap(), expected);
        app.stop_workers().unwrap();
    }

    fn model_state(app: &App) -> (crate::import::ModelImportConfig, ModelFields) {
        match app.active_import_config() {
            Some(ActiveImportConfig::Model(cfg, fields)) => (cfg, fields),
            _ => panic!("expected model import settings"),
        }
    }

    fn field_rect(panels: &crate::panels::Panels, index: usize) -> [f32; 4] {
        panels
            .regions
            .iter()
            .find(|(_, action)| *action == crate::panels::Action::Field(index))
            .map_or_else(|| panic!("missing import field {index}"), |(rect, _)| *rect)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one end-to-end scenario covers selector, overrides, sidecar save, reload and clearing"
    )]
    fn per_material_import_settings_editor_selector_rows_edit_and_save_sidecar() {
        use crate::panels::Action;
        use voxy_model::MaterialTextureSettings;
        let temp = crate::project_prefab_tests::Temp::new();
        let root = temp.0.join("game");
        let proj = textured_project(&root);
        let sidecar = root.join("fox.glb.import.json");
        let mut app = App::from_project(&proj).unwrap();
        wait_for_texture(&mut app, voxy_render::TextureWrap::Clamp);
        app.panel_action(Action::AudioSettingsLoad).unwrap();

        let (cfg, fields) = model_state(&app);
        assert_eq!(fields.material_count(), 1);
        assert_eq!(fields.material_keys().collect::<Vec<_>>(), ["fox_material"]);
        assert_eq!(fields.selected_material(), None);
        assert!(fields.allows(7));
        assert_eq!(cfg.texture_wrap, voxy_render::TextureWrap::Clamp);

        // The rendered ImportSettings inspector exposes the selector row and its material key.
        let document = app.authoring_document().unwrap();
        let mut panels = crate::panels::Panels::new().unwrap();
        panels.model_import_config = Some((cfg, fields));
        panels
            .build(
                &document,
                0,
                glam::Vec2::new(1180., 672.),
                false,
                None,
                0,
                false,
                InspectorMode::ImportSettings,
                "",
                "",
                None,
            )
            .unwrap();
        for index in [3, 4, 5, 6, 7] {
            let _ = field_rect(&panels, index);
        }
        let selector = panels
            .labels
            .borrow()
            .caption(field_rect(&panels, 7))
            .unwrap()
            .to_owned();
        assert!(selector.contains("fox_material"), "{selector}");

        // Selecting material 1 changes only the selector; rows 3..=6 edit its overrides.
        app.panel_action(Action::Field(7)).unwrap();
        app.field_key(KeyCode::Digit2, Some("1")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        let (cfg, fields) = model_state(&app);
        assert_eq!(fields.selected_material(), Some((1, "fox_material")));
        assert_eq!(cfg.texture_wrap, voxy_render::TextureWrap::Clamp);
        for (index, value) in [(5, "2"), (6, "4")] {
            app.panel_action(Action::Field(index)).unwrap();
            app.field_key(KeyCode::Digit2, Some(value)).unwrap();
            app.field_key(KeyCode::Enter, None).unwrap();
        }
        let (cfg, fields) = model_state(&app);
        assert_eq!(cfg.texture_wrap, voxy_render::TextureWrap::Clamp);
        let expected = MaterialTextureSettings {
            texture_linear: None,
            texture_mips: None,
            texture_wrap: Some(voxy_render::TextureWrap::Mirror),
            texture_anisotropy: Some(4),
        };
        assert_eq!(cfg.materials.get("fox_material"), Some(&expected));

        panels.model_import_config = Some((cfg, fields));
        panels
            .build(
                &document,
                0,
                glam::Vec2::new(1180., 672.),
                false,
                None,
                0,
                false,
                InspectorMode::ImportSettings,
                "",
                "",
                None,
            )
            .unwrap();
        let linear = panels
            .labels
            .borrow()
            .caption(field_rect(&panels, 3))
            .unwrap()
            .to_owned();
        assert!(linear.contains("Linear tex 0/1: 1"), "{linear}");
        let wrap = panels
            .labels
            .borrow()
            .caption(field_rect(&panels, 5))
            .unwrap()
            .to_owned();
        assert!(wrap.contains("Wrap Mirror*: 2"), "{wrap}");

        app.panel_action(Action::AudioSettingsSave).unwrap();
        wait_for_texture(&mut app, voxy_render::TextureWrap::Mirror);
        let saved =
            crate::import::ModelImportConfig::from_json(&std::fs::read(&sidecar).unwrap()).unwrap();
        assert_eq!(saved.texture_wrap, voxy_render::TextureWrap::Clamp);
        assert_eq!(saved.materials.get("fox_material"), Some(&expected));

        // Reopening preserves the override while a fresh draft starts at model-wide.
        let mut reopened = App::from_project(&proj).unwrap();
        wait_for_texture(&mut reopened, voxy_render::TextureWrap::Mirror);
        reopened.panel_action(Action::AudioSettingsLoad).unwrap();
        let (_, fields) = model_state(&reopened);
        assert_eq!(fields.selected_material(), None);

        // Model-wide edits leave the per-material override intact.
        reopened.edit_audio_settings(5, "1").unwrap();
        let (cfg, _) = model_state(&reopened);
        assert_eq!(cfg.texture_wrap, voxy_render::TextureWrap::Repeat);
        assert_eq!(cfg.materials.get("fox_material"), Some(&expected));

        // Selecting the material again allows clearing overrides back to inherit (blank input).
        reopened.panel_action(Action::Field(7)).unwrap();
        reopened.field_key(KeyCode::Digit2, Some("1")).unwrap();
        reopened.field_key(KeyCode::Enter, None).unwrap();
        assert_eq!(
            model_state(&reopened).1.selected_material(),
            Some((1, "fox_material"))
        );
        reopened.panel_action(Action::Field(5)).unwrap();
        reopened.field_key(KeyCode::Enter, None).unwrap();
        let (cfg, _) = model_state(&reopened);
        let entry = cfg.materials.get("fox_material").copied().unwrap();
        assert_eq!(entry.texture_wrap, None);
        assert_eq!(entry.texture_anisotropy, Some(4));
        reopened.panel_action(Action::Field(6)).unwrap();
        reopened.field_key(KeyCode::Enter, None).unwrap();
        let (cfg, _) = model_state(&reopened);
        assert!(cfg.materials.is_empty());

        // Invalid per-material values are rejected without changing the draft.
        reopened.panel_action(Action::Field(7)).unwrap();
        reopened.field_key(KeyCode::Digit2, Some("1")).unwrap();
        reopened.field_key(KeyCode::Enter, None).unwrap();
        for (index, value) in [(6, "17"), (3, "bogus"), (7, "2")] {
            assert!(reopened.edit_audio_settings(index, value).is_err());
        }
        let (cfg, _) = model_state(&reopened);
        assert!(cfg.materials.is_empty());
        assert_eq!(cfg.texture_wrap, voxy_render::TextureWrap::Repeat);
        reopened.panel_action(Action::AudioSettingsSave).unwrap();
        wait_for_texture(&mut reopened, voxy_render::TextureWrap::Repeat);
        let saved_text = std::fs::read_to_string(&sidecar).unwrap();
        assert!(!saved_text.contains("materials"), "{saved_text}");
        let saved = crate::import::ModelImportConfig::from_json(saved_text.as_bytes()).unwrap();
        assert_eq!(saved.texture_wrap, voxy_render::TextureWrap::Repeat);
        assert!(saved.materials.is_empty());

        reopened.stop_workers().unwrap();
        app.stop_workers().unwrap();
    }

    #[test]
    fn mixed_sampler_model_defaults_open_edit_clear_and_save_within_sidecar_budget() {
        use crate::panels::Action;
        let temp = crate::project_prefab_tests::Temp::new();
        let root = temp.0.join("mixed");
        let proj = crate::project::create(&root, "Mixed").unwrap();
        let names: Vec<String> = (0..40)
            .map(|i| format!("{}{i:02}", "k".repeat(62)))
            .collect();
        let (document, bin) =
            crate::import::mixed_material_gltf(&names, |i| if i == 39 { 3 } else { 2 });
        std::fs::write(
            root.join("plant.gltf"),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();
        std::fs::write(root.join("plant.bin"), bin).unwrap();
        std::fs::write(
            root.join("tint.png"),
            include_bytes!("../../voxy_render/examples/assets/tint.png"),
        )
        .unwrap();
        std::fs::write(
            root.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"plant","source":"plant.gltf"}]}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("main.scene.json"),
            r#"{"version":1,"objects":[{"id":"plant-node","parent":null,"name":"Plant","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"plant"}}]}"#,
        )
        .unwrap();
        let mut app = App::from_project(&proj).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while app
            .catalog
            .snapshot(&voxy_assets::AssetId("plant".into()))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline, "model did not import");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        app.panel_action(Action::AudioSettingsLoad).unwrap();
        let (cfg, fields) = model_state(&app);
        assert_eq!(fields.material_count(), 32);
        assert!(
            !cfg.materials.is_empty() && cfg.materials.len() < 32,
            "long mixed-sampler keys must be capped by the sidecar budget"
        );
        cfg.validate().unwrap();
        assert!(
            serde_json::to_vec_pretty(&cfg).unwrap().len()
                <= voxy_model::MAX_IMPORT_CONFIG_BYTES - MODEL_DEFAULTS_HEADROOM
        );
        // Model-wide edit and selecting/clearing one inferred override stay usable.
        app.panel_action(Action::Field(5)).unwrap();
        app.field_key(KeyCode::Digit2, Some("2")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        let (cfg, _) = model_state(&app);
        assert_eq!(cfg.texture_wrap, voxy_render::TextureWrap::Mirror);
        cfg.validate().unwrap();
        app.panel_action(Action::Field(7)).unwrap();
        app.field_key(KeyCode::Digit1, Some("1")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        assert_eq!(
            model_state(&app).1.selected_material(),
            Some((1, names[0].as_str()))
        );
        for index in [5, 3, 4] {
            app.panel_action(Action::Field(index)).unwrap();
            app.field_key(KeyCode::Enter, None).unwrap();
        }
        let (cfg, _) = model_state(&app);
        assert!(!cfg.materials.iter().any(|(key, _)| key == names[0]));
        assert!(cfg.materials.len() < 32);
        cfg.validate().unwrap();
        app.panel_action(Action::AudioSettingsSave).unwrap();
        let bytes = std::fs::read(root.join("plant.gltf.import.json")).unwrap();
        assert!(bytes.len() <= voxy_model::MAX_IMPORT_CONFIG_BYTES);
        let saved = crate::import::ModelImportConfig::from_json(&bytes).unwrap();
        saved.validate().unwrap();
        assert_eq!(saved.texture_wrap, voxy_render::TextureWrap::Mirror);
        assert!(!saved.materials.iter().any(|(key, _)| key == names[0]));
        app.stop_workers().unwrap();
    }
}
