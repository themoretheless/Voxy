//! Shared, filesystem-independent model import rules for Play and standalone.
use glam::Vec3;
use std::fmt;
use voxy_render::{SceneMesh, TextureFilter, TextureSampling, TextureWrap};

/// Stable material key used for primitives and nodes whose source declares no material.
pub const DEFAULT_MATERIAL_KEY: &str = "material#default";
/// Maximum length in bytes of a canonical material key.
pub const MAX_MATERIAL_KEY_BYTES: usize = 64;
/// Maximum number of per-material override entries in one import config.
pub const MAX_MATERIAL_OVERRIDES: usize = 32;
/// Maximum serialized size of a model import sidecar (`<source>.import.json`).
pub const MAX_IMPORT_CONFIG_BYTES: usize = 4096;

/// Normal source for a statically imported mesh.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NormalImportMode {
    #[default]
    Import,
    Calculate,
}

/// Returns whether `key` is a canonical material key: 1 to [`MAX_MATERIAL_KEY_BYTES`]
/// ASCII letters, digits, spaces, `_`, `-`, `.` or `#`, with no leading, trailing or
/// repeated spaces.
#[must_use]
pub fn is_valid_material_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_MATERIAL_KEY_BYTES {
        return false;
    }
    let mut after_space = true;
    for &byte in bytes {
        if byte == b' ' {
            if after_space {
                return false;
            }
            after_space = true;
        } else {
            if !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'#')) {
                return false;
            }
            after_space = false;
        }
    }
    !after_space
}

/// Derives a stable material key from a glTF material name and document index.
///
/// Names are normalized by trimming and collapsing whitespace runs; names that
/// become empty, exceed the key bound, contain characters outside the canonical set,
/// or start with the reserved `material#` fallback prefix are replaced. Materials
/// without a usable name use `material#<index>`, and the implicit default material
/// (or a source without material records, such as OBJ) uses [`DEFAULT_MATERIAL_KEY`].
/// Two materials that normalize to the same name intentionally share one key.
#[must_use]
pub fn material_key(name: Option<&str>, index: Option<usize>) -> String {
    if let Some(normalized) = name.and_then(normalize_material_name) {
        return normalized;
    }
    index.map_or_else(
        || DEFAULT_MATERIAL_KEY.to_owned(),
        |index| format!("material#{index}"),
    )
}

fn normalize_material_name(name: &str) -> Option<String> {
    let collapsed = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.starts_with("material#") || !is_valid_material_key(&collapsed) {
        return None;
    }
    Some(collapsed)
}

/// Optional per-material texture overrides with field-by-field fallback.
///
/// Every field is optional and independent: an unset field inherits the model-wide
/// value from [`ModelImportConfig`], while a set field replaces it for that material
/// only. An entry that sets no fields resolves to model-wide values but is rejected
/// by [`ModelImportConfig::validate`] (and removed by the editor when its last field
/// is cleared) so saved sidecars stay canonical.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialTextureSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_linear: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_mips: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_wrap: Option<TextureWrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_anisotropy: Option<u16>,
}

impl MaterialTextureSettings {
    /// Whether this entry sets no overrides and resolves entirely to model-wide values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.texture_linear.is_none()
            && self.texture_mips.is_none()
            && self.texture_wrap.is_none()
            && self.texture_anisotropy.is_none()
    }
}

/// Fully resolved texture settings for one material after fallback to model-wide values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveTextureSettings {
    pub texture_linear: bool,
    pub texture_mips: bool,
    pub texture_wrap: TextureWrap,
    pub texture_anisotropy: u16,
}

impl EffectiveTextureSettings {
    #[must_use]
    pub fn sampling(self) -> TextureSampling {
        let filter = if self.texture_linear {
            TextureFilter::Linear
        } else {
            TextureFilter::Nearest
        };
        TextureSampling {
            wrap_u: self.texture_wrap,
            wrap_v: self.texture_wrap,
            anisotropy: self.texture_anisotropy,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: Some(filter),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MaterialKey {
    len: u8,
    bytes: [u8; MAX_MATERIAL_KEY_BYTES],
}

impl Default for MaterialKey {
    fn default() -> Self {
        Self {
            len: 0,
            bytes: [0; MAX_MATERIAL_KEY_BYTES],
        }
    }
}

impl fmt::Debug for MaterialKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("MaterialKey")
            .field(&self.as_str())
            .finish()
    }
}

impl MaterialKey {
    fn new(key: &str) -> Result<Self, String> {
        if !is_valid_material_key(key) {
            return Err(format!(
                "model import material key {key:?} must be 1..={MAX_MATERIAL_KEY_BYTES} canonical ASCII characters"
            ));
        }
        let mut bytes = [0; MAX_MATERIAL_KEY_BYTES];
        bytes[..key.len()].copy_from_slice(key.as_bytes());
        Ok(Self {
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct MaterialOverride {
    key: MaterialKey,
    settings: MaterialTextureSettings,
}

/// Bounded, deterministic, fixed-capacity map of per-material overrides.
///
/// A fixed-capacity representation keeps [`ModelImportConfig`] `Copy` so every
/// existing sidecar consumer (Play, standalone and browser) stays source-compatible.
/// Entries are kept in ascending key order, so iteration and JSON serialization are
/// deterministic. On the wire it is a plain JSON object (`{"<key>": {...}}`) that is
/// omitted entirely when empty, leaving sidecars without overrides unchanged.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MaterialOverrides {
    len: u8,
    entries: [MaterialOverride; MAX_MATERIAL_OVERRIDES],
}

impl Default for MaterialOverrides {
    fn default() -> Self {
        Self {
            len: 0,
            entries: [MaterialOverride::default(); MAX_MATERIAL_OVERRIDES],
        }
    }
}

impl fmt::Debug for MaterialOverrides {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

impl MaterialOverrides {
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Entries in ascending key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &MaterialTextureSettings)> {
        self.entries[..self.len()]
            .iter()
            .map(|entry| (entry.key.as_str(), &entry.settings))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries[..self.len()]
            .iter()
            .map(|entry| entry.key.as_str())
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&MaterialTextureSettings> {
        self.position(key)
            .map(|index| &self.entries[index].settings)
    }

    #[must_use]
    pub fn get_mut(&mut self, key: &str) -> Option<&mut MaterialTextureSettings> {
        let index = self.position(key)?;
        Some(&mut self.entries[index].settings)
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.entries[..self.len()]
            .binary_search_by(|entry| entry.key.as_str().cmp(key))
            .ok()
    }

    /// Inserts or replaces one material override, keeping keys sorted and bounded.
    ///
    /// # Errors
    /// Rejects non-canonical keys and entries beyond [`MAX_MATERIAL_OVERRIDES`].
    pub fn insert(&mut self, key: &str, settings: MaterialTextureSettings) -> Result<(), String> {
        let key = MaterialKey::new(key)?;
        let count = self.len();
        match self.entries[..count].binary_search_by(|entry| entry.key.as_str().cmp(key.as_str())) {
            Ok(index) => {
                self.entries[index].settings = settings;
                Ok(())
            }
            Err(index) => {
                if count >= MAX_MATERIAL_OVERRIDES {
                    return Err(format!(
                        "model import materials exceed {MAX_MATERIAL_OVERRIDES} entries"
                    ));
                }
                self.entries.copy_within(index..count, index + 1);
                self.entries[index] = MaterialOverride { key, settings };
                self.len = self.len.saturating_add(1);
                Ok(())
            }
        }
    }

    /// Removes one override, returning whether it was present.
    pub fn remove(&mut self, key: &str) -> bool {
        let count = self.len();
        let Ok(index) = self.entries[..count].binary_search_by(|entry| entry.key.as_str().cmp(key))
        else {
            return false;
        };
        self.entries.copy_within(index + 1..count, index);
        // Clear the vacated tail so `Eq`/`PartialEq` stay value-canonical and a
        // serde roundtrip of the shortened map compares equal to the original.
        self.entries[count - 1] = MaterialOverride::default();
        self.len = self.len.saturating_sub(1);
        true
    }

    /// Builds a bounded map from key/settings pairs in deterministic order.
    ///
    /// # Errors
    /// Rejects non-canonical keys and more than [`MAX_MATERIAL_OVERRIDES`] entries.
    pub fn try_from_entries<I>(entries: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = (String, MaterialTextureSettings)>,
    {
        let mut overrides = Self::default();
        for (key, settings) in entries {
            overrides.insert(&key, settings)?;
        }
        Ok(overrides)
    }
}

impl serde::Serialize for MaterialOverrides {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for (key, settings) in self.iter() {
            map.serialize_entry(key, settings)?;
        }
        map.end()
    }
}

impl<'de> serde::Deserialize<'de> for MaterialOverrides {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OverridesVisitor;
        impl<'de> serde::de::Visitor<'de> for OverridesVisitor {
            type Value = MaterialOverrides;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a bounded map of material keys to texture overrides")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<Self::Value, A::Error> {
                let mut overrides = MaterialOverrides::default();
                while let Some((key, settings)) =
                    access.next_entry::<String, MaterialTextureSettings>()?
                {
                    overrides
                        .insert(&key, settings)
                        .map_err(serde::de::Error::custom)?;
                }
                Ok(overrides)
            }
        }
        deserializer.deserialize_map(OverridesVisitor)
    }
}

/// Persistent sidecar settings (`<source>.import.json`) for 3D models and embedded textures.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelImportConfig {
    pub version: u32,
    pub uniform_scale: f32,
    pub swap_yz: bool,
    pub flip_v: bool,
    pub texture_linear: bool,
    pub texture_mips: bool,
    #[serde(default)]
    pub texture_wrap: TextureWrap,
    #[serde(default = "default_texture_anisotropy")]
    pub texture_anisotropy: u16,
    #[serde(default)]
    pub normals: NormalImportMode,
    /// Bounded per-material texture overrides; omitted from JSON when empty.
    ///
    /// Resolution is field-by-field: each set field replaces the model-wide value
    /// for that material key, and unset fields inherit model-wide values. Materials
    /// without an entry use the model-wide settings unchanged.
    #[serde(default, skip_serializing_if = "MaterialOverrides::is_empty")]
    pub materials: MaterialOverrides,
}

fn default_texture_anisotropy() -> u16 {
    1
}

impl Default for ModelImportConfig {
    fn default() -> Self {
        Self {
            version: 1,
            uniform_scale: 1.0,
            swap_yz: false,
            flip_v: false,
            texture_linear: true,
            texture_mips: true,
            texture_wrap: TextureWrap::Clamp,
            texture_anisotropy: default_texture_anisotropy(),
            normals: NormalImportMode::Import,
            materials: MaterialOverrides::default(),
        }
    }
}

impl ModelImportConfig {
    /// # Errors
    /// Rejects unsupported versions, scales, material overrides or anisotropy settings.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("unsupported model import settings version".into());
        }
        if !self.uniform_scale.is_finite() || !(0.001..=1000.0).contains(&self.uniform_scale) {
            return Err("model import uniform_scale must be in 0.001..=1000".into());
        }
        if !(1..=16).contains(&self.texture_anisotropy)
            || (self.texture_anisotropy > 1 && (!self.texture_linear || !self.texture_mips))
        {
            return Err(
                "model import anisotropy requires 1..=16 with linear mipmapped filtering".into(),
            );
        }
        if self.materials.len() > MAX_MATERIAL_OVERRIDES {
            return Err(format!(
                "model import materials exceed {MAX_MATERIAL_OVERRIDES} entries"
            ));
        }
        for (key, settings) in self.materials.iter() {
            if !is_valid_material_key(key) {
                return Err(format!(
                    "model import material key {key:?} must be 1..={MAX_MATERIAL_KEY_BYTES} canonical ASCII characters"
                ));
            }
            if settings.is_empty() {
                return Err(format!(
                    "model import material {key:?} must set at least one override or be removed"
                ));
            }
            if let Some(anisotropy) = settings.texture_anisotropy
                && !(1..=16).contains(&anisotropy)
            {
                return Err(format!(
                    "model import material {key:?} anisotropy must be in 1..=16"
                ));
            }
            let effective = self.resolve_material(key);
            if effective.texture_anisotropy > 1
                && (!effective.texture_linear || !effective.texture_mips)
            {
                return Err(format!(
                    "model import material {key:?} requires 1..=16 anisotropy with linear mipmapped filtering"
                ));
            }
        }
        // Editor and MCP sidecars are written pretty-printed; require the canonical
        // persisted form to fit the same 4096-byte budget admitted by `from_json`.
        if serde_json::to_vec_pretty(self)
            .map_err(|e| e.to_string())?
            .len()
            > MAX_IMPORT_CONFIG_BYTES
        {
            return Err(format!(
                "model import settings exceed {MAX_IMPORT_CONFIG_BYTES} bytes"
            ));
        }
        Ok(())
    }

    /// # Errors
    /// Rejects oversized, malformed or invalid settings.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_IMPORT_CONFIG_BYTES {
            return Err(format!(
                "model import settings exceed {MAX_IMPORT_CONFIG_BYTES} bytes"
            ));
        }
        let cfg: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        cfg.validate()?;
        Ok(cfg)
    }

    #[must_use]
    pub fn sampling(self) -> TextureSampling {
        EffectiveTextureSettings {
            texture_linear: self.texture_linear,
            texture_mips: self.texture_mips,
            texture_wrap: self.texture_wrap,
            texture_anisotropy: self.texture_anisotropy,
        }
        .sampling()
    }

    /// Resolves one material key with field-by-field fallback to model-wide values.
    #[must_use]
    pub fn resolve_material(&self, key: &str) -> EffectiveTextureSettings {
        let model = EffectiveTextureSettings {
            texture_linear: self.texture_linear,
            texture_mips: self.texture_mips,
            texture_wrap: self.texture_wrap,
            texture_anisotropy: self.texture_anisotropy,
        };
        let Some(override_settings) = self.materials.get(key) else {
            return model;
        };
        EffectiveTextureSettings {
            texture_linear: override_settings
                .texture_linear
                .unwrap_or(model.texture_linear),
            texture_mips: override_settings.texture_mips.unwrap_or(model.texture_mips),
            texture_wrap: override_settings.texture_wrap.unwrap_or(model.texture_wrap),
            texture_anisotropy: override_settings
                .texture_anisotropy
                .unwrap_or(model.texture_anisotropy),
        }
    }

    /// Effective sampling for one material, including overrides.
    #[must_use]
    pub fn material_sampling(&self, key: &str) -> TextureSampling {
        self.resolve_material(key).sampling()
    }

    /// Effective mipmap usage for one material, including overrides.
    #[must_use]
    pub fn material_use_mips(&self, key: &str) -> bool {
        self.resolve_material(key).texture_mips
    }

    /// Applies resolved per-material sampling and mipmap usage to one texture binding.
    pub fn apply_material_texture(&self, material: &str, texture: &mut crate::ModelTexture) {
        let effective = self.resolve_material(material);
        texture.sampling = effective.sampling();
        texture.use_mips = effective.texture_mips;
    }

    /// Returns a copy of `texture` with resolved per-material sampling/mips applied.
    #[must_use]
    pub fn resolve_texture(
        &self,
        material: &str,
        mut texture: crate::ModelTexture,
    ) -> crate::ModelTexture {
        self.apply_material_texture(material, &mut texture);
        texture
    }

    /// Applies resolved per-material texture settings to animated model primitives.
    ///
    /// Geometry and color are untouched; primitives without a base-color texture
    /// keep no binding, and materials without an override inherit model-wide values.
    pub fn apply_to_primitives(&self, primitives: &mut [crate::ModelPrimitive]) {
        for primitive in primitives {
            if let Some(texture) = &mut primitive.base_color_texture {
                self.apply_material_texture(&primitive.material, texture);
            }
        }
    }

    /// Applies resolved per-material texture settings to static glTF nodes.
    ///
    /// Node transforms and geometry are untouched; materials without an override
    /// inherit model-wide values.
    pub fn apply_to_nodes(&self, nodes: &mut [crate::ImportedNode]) {
        for node in nodes {
            let effective = self.resolve_material(&node.material);
            node.sampling = effective.sampling();
            node.use_mips = effective.texture_mips;
        }
    }

    fn transforms_geometry(self) -> bool {
        (self.uniform_scale - 1.0).abs() > f32::EPSILON || self.swap_yz || self.flip_v
    }

    #[must_use]
    pub fn changes_static_mesh(self) -> bool {
        self.transforms_geometry() || self.normals == NormalImportMode::Calculate
    }

    #[must_use]
    pub fn translation(self, offset: Vec3) -> Vec3 {
        if !self.transforms_geometry() {
            return offset;
        }
        let t = offset * self.uniform_scale;
        if self.swap_yz {
            Vec3::new(t.x, t.z, -t.y)
        } else {
            t
        }
    }

    /// Apply validated import settings to a static mesh before upload.
    /// # Errors
    /// Rejects invalid transformed geometry or normals.
    pub fn static_mesh(self, mesh: &SceneMesh) -> Result<SceneMesh, voxy_render::SceneError> {
        let transformed = if self.transforms_geometry() {
            transform_scene_mesh(mesh, self)?
        } else {
            mesh.clone()
        };
        if self.normals == NormalImportMode::Calculate {
            let normals = voxy_render::smooth_normals(&transformed);
            transformed.with_normals(normals)
        } else {
            Ok(transformed)
        }
    }
}

fn transform_scene_mesh(
    mesh: &SceneMesh,
    cfg: ModelImportConfig,
) -> Result<SceneMesh, voxy_render::SceneError> {
    let s = cfg.uniform_scale;
    let map_pos = |p: [f32; 3]| -> [f32; 3] {
        let base = if cfg.swap_yz { [p[0], p[2], -p[1]] } else { p };
        [base[0] * s, base[1] * s, base[2] * s]
    };
    let map_nrm = |n: [f32; 3]| -> [f32; 3] { if cfg.swap_yz { [n[0], n[2], -n[1]] } else { n } };
    let vertices: Vec<_> = mesh
        .vertices()
        .iter()
        .map(|v| {
            let mut out = *v;
            out.position = map_pos(v.position);
            if cfg.flip_v {
                out.uv[1] = 1.0 - v.uv[1];
            }
            out
        })
        .collect();
    let mut rebuilt = SceneMesh::new(vertices, mesh.indices().to_vec())?;
    if let Some(normals) = mesh.authored_normals() {
        rebuilt = rebuilt.with_normals(normals.iter().copied().map(map_nrm).collect())?;
    }
    Ok(rebuilt.with_prepared_upload_streams())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    fn settings(wrap: TextureWrap) -> MaterialTextureSettings {
        MaterialTextureSettings {
            texture_linear: Some(true),
            texture_mips: Some(true),
            texture_wrap: Some(wrap),
            texture_anisotropy: None,
        }
    }

    #[test]
    fn material_keys_normalize_names_and_fall_back_deterministically() {
        assert_eq!(
            material_key(Some("  Bark   Material "), Some(4)),
            "Bark Material"
        );
        assert_eq!(material_key(Some("Material #1"), Some(1)), "Material #1");
        assert_eq!(material_key(Some("wood/bark"), Some(2)), "material#2");
        assert_eq!(material_key(Some(""), Some(3)), "material#3");
        assert_eq!(material_key(None, Some(5)), "material#5");
        assert_eq!(material_key(None, None), DEFAULT_MATERIAL_KEY);
        assert_eq!(material_key(Some("material#0"), Some(0)), "material#0");
        let long = "a".repeat(MAX_MATERIAL_KEY_BYTES + 1);
        assert_eq!(material_key(Some(&long), Some(7)), "material#7");
        assert!(is_valid_material_key(DEFAULT_MATERIAL_KEY));
        assert!(is_valid_material_key("material#31"));
        assert!(!is_valid_material_key(""));
        assert!(!is_valid_material_key(" leading"));
        assert!(!is_valid_material_key("trailing "));
        assert!(!is_valid_material_key("two  spaces"));
        assert!(!is_valid_material_key("semi;colon"));
        assert!(!is_valid_material_key(
            &"b".repeat(MAX_MATERIAL_KEY_BYTES + 1)
        ));
    }

    #[test]
    fn overrides_are_bounded_sorted_and_roundtrip_as_json_map() {
        let mut overrides = MaterialOverrides::default();
        overrides
            .insert("trunk", settings(TextureWrap::Repeat))
            .unwrap();
        overrides
            .insert("bark", settings(TextureWrap::Mirror))
            .unwrap();
        assert_eq!(
            overrides.iter().map(|(key, _)| key).collect::<Vec<_>>(),
            ["bark", "trunk"]
        );
        assert_eq!(
            overrides.get("bark").copied(),
            Some(settings(TextureWrap::Mirror))
        );
        overrides.get_mut("bark").unwrap().texture_anisotropy = Some(4);
        assert_eq!(overrides.len(), 2);
        assert!(
            overrides
                .insert("bad/key", settings(TextureWrap::Clamp))
                .is_err()
        );
        let mut full = MaterialOverrides::default();
        for index in 0..MAX_MATERIAL_OVERRIDES {
            full.insert(&format!("material#{index}"), settings(TextureWrap::Repeat))
                .unwrap();
        }
        assert_eq!(full.len(), MAX_MATERIAL_OVERRIDES);
        assert!(
            full.insert("overflow", settings(TextureWrap::Repeat))
                .is_err()
        );
        assert!(full.remove("material#0"));
        assert!(!full.remove("material#0"));
        assert_eq!(full.len(), MAX_MATERIAL_OVERRIDES - 1);
        let json = serde_json::to_string(&overrides).unwrap();
        assert_eq!(
            json,
            r#"{"bark":{"texture_linear":true,"texture_mips":true,"texture_wrap":"mirror","texture_anisotropy":4},"trunk":{"texture_linear":true,"texture_mips":true,"texture_wrap":"repeat"}}"#
        );
        let parsed: MaterialOverrides = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, overrides);
        let mut too_many = String::from("{");
        for index in 0..=MAX_MATERIAL_OVERRIDES {
            if index > 0 {
                too_many.push(',');
            }
            write!(too_many, r#""m{index}":{{}}"#).unwrap();
        }
        too_many.push('}');
        assert!(serde_json::from_str::<MaterialOverrides>(&too_many).is_err());
    }

    #[test]
    fn overrides_remove_clears_tail_for_equality_and_roundtrip() {
        let mut overrides = MaterialOverrides::default();
        overrides
            .insert("alpha", settings(TextureWrap::Repeat))
            .unwrap();
        overrides
            .insert("beta", settings(TextureWrap::Mirror))
            .unwrap();
        overrides
            .insert("gamma", settings(TextureWrap::Clamp))
            .unwrap();
        assert!(overrides.remove("beta"));
        let mut expected = MaterialOverrides::default();
        expected
            .insert("alpha", settings(TextureWrap::Repeat))
            .unwrap();
        expected
            .insert("gamma", settings(TextureWrap::Clamp))
            .unwrap();
        assert_eq!(overrides, expected);
        let json = serde_json::to_string(&overrides).unwrap();
        let parsed: MaterialOverrides = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, overrides);
        assert_eq!(parsed, expected);
        // Re-inserting into the freed slot keeps sorted order and canonical equality.
        overrides
            .insert("beta", settings(TextureWrap::Mirror))
            .unwrap();
        assert_eq!(
            overrides.keys().collect::<Vec<_>>(),
            ["alpha", "beta", "gamma"]
        );
        assert!(overrides.remove("gamma"));
        assert!(overrides.remove("beta"));
        let mut only_alpha = MaterialOverrides::default();
        only_alpha
            .insert("alpha", settings(TextureWrap::Repeat))
            .unwrap();
        assert_eq!(overrides, only_alpha);
        let json = serde_json::to_string(&overrides).unwrap();
        assert_eq!(
            serde_json::from_str::<MaterialOverrides>(&json).unwrap(),
            only_alpha
        );
        assert!(!overrides.remove("missing"));
        assert_eq!(overrides, only_alpha);
        assert!(overrides.remove("alpha"));
        assert_eq!(overrides, MaterialOverrides::default());
        assert_eq!(serde_json::to_string(&overrides).unwrap(), "{}");
    }

    #[test]
    fn field_by_field_resolution_falls_back_to_model_wide_values() {
        let mut cfg = ModelImportConfig {
            texture_linear: false,
            texture_mips: true,
            texture_wrap: TextureWrap::Repeat,
            texture_anisotropy: 1,
            ..Default::default()
        };
        cfg.materials
            .insert(
                "bark",
                MaterialTextureSettings {
                    texture_wrap: Some(TextureWrap::Mirror),
                    texture_anisotropy: Some(8),
                    ..Default::default()
                },
            )
            .unwrap();
        // Effective linear is still false, so anisotropy 8 is rejected.
        assert!(cfg.validate().is_err());
        cfg.materials.get_mut("bark").unwrap().texture_linear = Some(true);
        cfg.validate().unwrap();
        let effective = cfg.resolve_material("bark");
        assert!(effective.texture_linear);
        assert!(effective.texture_mips);
        assert_eq!(effective.texture_wrap, TextureWrap::Mirror);
        assert_eq!(effective.texture_anisotropy, 8);
        assert_eq!(effective.sampling(), cfg.material_sampling("bark"));
        assert!(cfg.material_use_mips("bark"));
        let unlisted = cfg.resolve_material("unlisted");
        assert!(!unlisted.texture_linear);
        assert_eq!(unlisted.texture_wrap, TextureWrap::Repeat);
        assert_eq!(unlisted.texture_anisotropy, 1);
        // Clearing every override resolves to model-wide values again.
        cfg.materials.get_mut("bark").unwrap().texture_linear = None;
        cfg.materials.get_mut("bark").unwrap().texture_anisotropy = None;
        let effective = cfg.resolve_material("bark");
        assert!(!effective.texture_linear);
        assert_eq!(effective.texture_wrap, TextureWrap::Mirror);
    }

    #[test]
    fn validation_rejects_invalid_material_overrides_and_legacy_sidecars_load_unchanged() {
        let legacy = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"texture_wrap":"repeat","texture_anisotropy":4}"#;
        let cfg = ModelImportConfig::from_json(legacy).unwrap();
        assert!(cfg.materials.is_empty());
        assert_eq!(cfg.texture_wrap, TextureWrap::Repeat);
        // Empty overrides are omitted, so a legacy config serializes without `materials`.
        assert!(!serde_json::to_string(&cfg).unwrap().contains("materials"));

        let bad_key = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"bad/key":{"texture_wrap":"repeat"}}}"#;
        assert!(ModelImportConfig::from_json(bad_key).is_err());
        let non_canonical = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{" spaced ":{"texture_wrap":"repeat"}}}"#;
        assert!(ModelImportConfig::from_json(non_canonical).is_err());
        let unknown_field = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"bark":{"texture_swizzle":true}}}"#;
        assert!(ModelImportConfig::from_json(unknown_field).is_err());
        let zero_anisotropy = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"bark":{"texture_anisotropy":0}}}"#;
        assert!(ModelImportConfig::from_json(zero_anisotropy).is_err());
        let too_high_anisotropy = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"bark":{"texture_anisotropy":17}}}"#;
        assert!(ModelImportConfig::from_json(too_high_anisotropy).is_err());
        let inherited_anisotropy = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":false,"texture_mips":true,"materials":{"bark":{"texture_anisotropy":8}}}"#;
        assert!(ModelImportConfig::from_json(inherited_anisotropy).is_err());
        let material_linear = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":false,"texture_mips":true,"materials":{"bark":{"texture_linear":true,"texture_anisotropy":8}}}"#;
        let cfg = ModelImportConfig::from_json(material_linear).unwrap();
        assert_eq!(cfg.resolve_material("bark").texture_anisotropy, 8);
        assert!(!cfg.resolve_material("other").texture_linear);
        let empty_override = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"bark":{}}}"#;
        assert!(ModelImportConfig::from_json(empty_override).is_err());
        let oversized = format!(
            r#"{{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{{"{}":{{}}}}}}"#,
            "k".repeat(MAX_IMPORT_CONFIG_BYTES)
        );
        assert!(ModelImportConfig::from_json(oversized.as_bytes()).is_err());
    }

    #[test]
    fn sidecar_roundtrip_with_overrides_is_deterministic_and_bounded() {
        let mut cfg = ModelImportConfig {
            texture_wrap: TextureWrap::Repeat,
            texture_anisotropy: 4,
            ..Default::default()
        };
        cfg.materials
            .insert("trunk", settings(TextureWrap::Clamp))
            .unwrap();
        cfg.materials
            .insert(
                "bark",
                MaterialTextureSettings {
                    texture_linear: None,
                    texture_mips: None,
                    texture_wrap: Some(TextureWrap::Mirror),
                    texture_anisotropy: Some(2),
                },
            )
            .unwrap();
        cfg.validate().unwrap();
        let bytes = serde_json::to_vec_pretty(&cfg).unwrap();
        assert!(bytes.len() <= MAX_IMPORT_CONFIG_BYTES);
        let parsed = ModelImportConfig::from_json(&bytes).unwrap();
        assert_eq!(parsed, cfg);
        assert_eq!(
            serde_json::to_vec(&parsed).unwrap(),
            serde_json::to_vec(&cfg).unwrap()
        );
        // Long material keys are rejected once the pretty-printed sidecar exceeds 4096 bytes.
        let mut big = ModelImportConfig::default();
        let long_key = "m".repeat(MAX_MATERIAL_KEY_BYTES - 2);
        let mut count = 0;
        for index in 0..MAX_MATERIAL_OVERRIDES {
            let key = format!("{long_key}{index:02}");
            big.materials
                .insert(
                    &key,
                    MaterialTextureSettings {
                        texture_linear: Some(true),
                        texture_mips: Some(true),
                        texture_wrap: Some(TextureWrap::Repeat),
                        texture_anisotropy: Some(16),
                    },
                )
                .unwrap();
            count += 1;
            if serde_json::to_vec_pretty(&big).unwrap().len() > MAX_IMPORT_CONFIG_BYTES {
                break;
            }
        }
        assert!(count > 1);
        if serde_json::to_vec_pretty(&big).unwrap().len() > MAX_IMPORT_CONFIG_BYTES {
            assert!(big.validate().is_err());
        } else {
            big.validate().unwrap();
            let bytes = serde_json::to_vec_pretty(&big).unwrap();
            assert!(bytes.len() <= MAX_IMPORT_CONFIG_BYTES);
            let parsed = ModelImportConfig::from_json(&bytes).unwrap();
            assert_eq!(parsed, big);
        }
    }

    #[test]
    fn shared_texture_application_resolves_per_material_for_nodes_and_primitives() {
        use crate::{ImportedNode, ModelGeometry, ModelPrimitive, ModelTexture};
        use voxy_render::{SceneMesh, SceneVertex};
        let mut cfg = ModelImportConfig {
            texture_linear: true,
            texture_mips: true,
            texture_wrap: TextureWrap::Repeat,
            texture_anisotropy: 1,
            ..Default::default()
        };
        cfg.materials
            .insert(
                "bark",
                MaterialTextureSettings {
                    texture_linear: Some(true),
                    texture_mips: Some(true),
                    texture_wrap: Some(TextureWrap::Mirror),
                    texture_anisotropy: Some(4),
                },
            )
            .unwrap();
        let default_texture = ModelTexture {
            image: 0,
            sampling: TextureSampling::default(),
            use_mips: false,
        };
        let mut texture = default_texture;
        cfg.apply_material_texture("bark", &mut texture);
        assert_eq!(texture.sampling, cfg.material_sampling("bark"));
        assert!(texture.use_mips);
        cfg.apply_material_texture("unlisted", &mut texture);
        assert_eq!(texture.sampling, cfg.sampling());
        assert!(texture.use_mips);
        let resolved = cfg.resolve_texture("bark", default_texture);
        assert_eq!(resolved.sampling, cfg.material_sampling("bark"));
        assert!(resolved.use_mips);
        let resolved = cfg.resolve_texture("unlisted", default_texture);
        assert_eq!(resolved.sampling, cfg.sampling());
        assert!(resolved.use_mips);

        let node = |material: &str| ImportedNode {
            name: material.into(),
            parent: None,
            local: Default::default(),
            mesh: None,
            image: Some(0),
            sampling: TextureSampling::default(),
            use_mips: false,
            geometry_key: None,
            material: material.into(),
        };
        let mut nodes = vec![node("bark"), node("unlisted")];
        cfg.apply_to_nodes(&mut nodes);
        assert_eq!(nodes[0].sampling, cfg.material_sampling("bark"));
        assert_eq!(nodes[0].sampling.anisotropy, 4);
        assert!(nodes[0].use_mips);
        assert_eq!(nodes[1].sampling, cfg.sampling());
        assert!(nodes[1].use_mips);

        let mesh = SceneMesh::new(
            [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
                .into_iter()
                .map(|position| SceneVertex {
                    position,
                    uv: [0.; 2],
                    color: [1.; 4],
                })
                .collect(),
            vec![0, 1, 2],
        )
        .unwrap();
        let primitive = |material: &str, textured: bool| ModelPrimitive {
            geometry: ModelGeometry::Static(mesh.clone()),
            color: [1.; 4],
            base_color_texture: textured.then_some(default_texture),
            material: material.into(),
        };
        let mut primitives = vec![
            primitive("bark", true),
            primitive("unlisted", true),
            primitive("bark", false),
        ];
        cfg.apply_to_primitives(&mut primitives);
        let bark = primitives[0].base_color_texture.unwrap();
        assert_eq!(bark.sampling, cfg.material_sampling("bark"));
        assert!(bark.use_mips);
        let unlisted = primitives[1].base_color_texture.unwrap();
        assert_eq!(unlisted.sampling, cfg.sampling());
        assert!(unlisted.use_mips);
        assert!(primitives[2].base_color_texture.is_none());
    }
}
