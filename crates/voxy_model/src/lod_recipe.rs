//! Explicit versioned `.vmodel` recipe: base model, whole certificate, optional
//! whole-model texture binding and optional per-part static certificates.
use serde::{Deserialize, Serialize};
use crate::{DEFAULT_MATERIAL_KEY, ImportedNode, ModelImportConfig, ModelTexture};

/// Maximum accepted `.vmodel` recipe bytes.
pub const MAX_LOD_RECIPE_BYTES: usize = 4096;
/// Maximum per-part certificates in one recipe.
pub const MAX_LOD_RECIPE_PARTS: usize = 512;

/// One per-part static certificate; `node` indexes the base glTF node array.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LodModelPartRecipe {
    pub node: u32,
    pub certificate: String,
    /// Optional texture path relative to the recipe source overriding the
    /// node's base material texture for this part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
}

/// Version 1 `.vmodel` recipe. `texture` binds one image to every whole-model
/// certified level (base and coarse) and its static fallback; `parts` binds
/// certified static LOD archives to concrete glTF nodes for
/// `editor.model-part.v1` selections.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LodModelRecipe {
    pub version: u32,
    pub base: String,
    pub certificate: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<LodModelPartRecipe>,
}

impl LodModelRecipe {
    /// Parses and validates a recipe from bounded JSON bytes.
    /// # Errors
    /// Rejects oversized/invalid JSON, unsupported versions and invalid
    /// base/certificate/texture paths or duplicate/out-of-domain part nodes.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_LOD_RECIPE_BYTES {
            return Err("model recipe byte budget exceeded".into());
        }
        let recipe: Self =
            serde_json::from_slice(bytes).map_err(|error| format!("model recipe: {error}"))?;
        if recipe.version != 1 {
            return Err("unsupported model recipe version".into());
        }
        recipe.validate()?;
        Ok(recipe)
    }

    /// Validates recipe path fields and part entries independently of parsing.
    /// # Errors
    /// Rejects empty names, `u32::MAX` part nodes, duplicate part nodes, too
    /// many parts and empty part certificate/texture paths.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("unsupported model recipe version".into());
        }
        if self.base.is_empty() || self.certificate.is_empty() {
            return Err("model recipe requires non-empty base and certificate paths".into());
        }
        if self.texture.as_deref().is_some_and(str::is_empty) {
            return Err("model recipe texture path must not be empty".into());
        }
        if self.parts.len() > MAX_LOD_RECIPE_PARTS {
            return Err(format!(
                "model recipe parts exceed {MAX_LOD_RECIPE_PARTS} entries"
            ));
        }
        let mut nodes = std::collections::BTreeSet::new();
        for part in &self.parts {
            if part.node == u32::MAX {
                return Err("model recipe part node must be a concrete glTF node".into());
            }
            if !nodes.insert(part.node) {
                return Err(format!("duplicate model recipe part node {}", part.node));
            }
            if part.certificate.is_empty() {
                return Err(format!(
                    "model recipe part {} requires a certificate path",
                    part.node
                ));
            }
            if part.texture.as_deref().is_some_and(str::is_empty) {
                return Err(format!(
                    "model recipe part {} texture path must not be empty",
                    part.node
                ));
            }
        }
        Ok(())
    }
}

/// Whole-model texture binding class for a static glTF/GLB base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StaticTextureBinding {
    /// No mesh-bearing node has a texture: the certified model renders white.
    None,
    /// Every mesh-bearing node resolves to the same `(image, sampling, use_mips)`
    /// binding; one certified LOD bundle can carry it for all levels.
    Single(ModelTexture),
    /// Mixed or multiple texture bindings. A single certified LOD bundle
    /// cannot represent them; whole renders fall back to grouped per-node base
    /// draws (no LOD) unless the recipe provides one explicit `texture`.
    Multiple,
}

/// Classifies the whole-model texture binding of a static glTF/GLB base.
#[must_use]
pub fn static_texture_binding(nodes: &[ImportedNode]) -> StaticTextureBinding {
    let mut binding: Option<ModelTexture> = None;
    let mut mixed = false;
    let mut mesh_nodes = 0_usize;
    for node in nodes {
        if node.mesh.is_none() {
            continue;
        }
        mesh_nodes += 1;
        let texture = node.image.map(|image| ModelTexture {
            image,
            sampling: node.sampling,
            use_mips: node.use_mips,
        });
        match (&binding, texture) {
            (None, None) => {}
            (None, Some(texture)) => binding = Some(texture),
            (Some(existing), Some(texture))
                if existing.image == texture.image
                    && existing.sampling == texture.sampling
                    && existing.use_mips == texture.use_mips => {}
            _ => mixed = true,
        }
    }
    if mesh_nodes == 0 {
        return StaticTextureBinding::None;
    }
    if mixed {
        return StaticTextureBinding::Multiple;
    }
    match binding {
        Some(binding) => StaticTextureBinding::Single(binding),
        None => StaticTextureBinding::None,
    }
}

/// Resolves a recipe/part texture override at `image` with optional sidecar
/// sampling settings (model-wide defaults at `DEFAULT_MATERIAL_KEY`).
#[must_use]
pub fn recipe_texture_binding(
    sidecar: Option<&ModelImportConfig>,
    image: usize,
) -> ModelTexture {
    let default = ModelTexture {
        image,
        sampling: voxy_render::TextureSampling::default(),
        use_mips: true,
    };
    sidecar.map_or(default, |config| {
        config.resolve_texture(DEFAULT_MATERIAL_KEY, default)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipe_parses_legacy_and_extended_forms() {
        let legacy =
            LodModelRecipe::parse(br#"{"version":1,"base":"base.glb","certificate":"p.lod"}"#)
                .unwrap();
        assert!(legacy.texture.is_none());
        assert!(legacy.parts.is_empty());
        let extended = LodModelRecipe::parse(
            br#"{"version":1,"base":"base.glb","certificate":"p.lod","texture":"bark.png",
                 "parts":[{"node":1,"certificate":"left.lod","texture":"left.png"},
                          {"node":2,"certificate":"right.lod"}]}"#,
        )
        .unwrap();
        assert_eq!(extended.texture.as_deref(), Some("bark.png"));
        assert_eq!(extended.parts.len(), 2);
        assert_eq!(extended.parts[1].texture, None);
    }

    #[test]
    fn recipe_rejects_invalid_versions_paths_and_parts() {
        for (json, expected) in [
            (
                br#"{"version":2,"base":"a","certificate":"b"}"#.as_slice(),
                "unsupported model recipe version",
            ),
            (
                br#"{"version":1,"base":"","certificate":"b"}"#.as_slice(),
                "non-empty base and certificate",
            ),
            (
                br#"{"version":1,"base":"a","certificate":"b","texture":""}"#.as_slice(),
                "texture path must not be empty",
            ),
            (
                br#"{"version":1,"base":"a","certificate":"b","parts":[{"node":4294967295,"certificate":"p"}]}"#.as_slice(),
                "concrete glTF node",
            ),
            (
                br#"{"version":1,"base":"a","certificate":"b","parts":[{"node":1,"certificate":"p"},{"node":1,"certificate":"q"}]}"#.as_slice(),
                "duplicate model recipe part node 1",
            ),
            (
                br#"{"version":1,"base":"a","certificate":"b","parts":[{"node":1,"certificate":""}]}"#.as_slice(),
                "requires a certificate path",
            ),
            (
                br#"{"version":1,"base":"a"}"#.as_slice(),
                "model recipe",
            ),
        ] {
            let error = LodModelRecipe::parse(json).unwrap_err();
            assert!(error.contains(expected), "{error:?} should contain {expected:?}");
        }
    }
}
