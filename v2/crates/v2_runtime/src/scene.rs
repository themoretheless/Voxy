use crate::Terrain;
use crate::prefab::{LINKED_VERSION, Library, Linked, ReadText};
use std::collections::BTreeMap;
use v2_ecs::{
    JsonValue, Reflect, TypeRegistry, World, WorldSnapshot, capture_scene_snapshot, parse_json,
    snapshot_from_value, snapshot_to_value, to_json_pretty,
};
use v2_world::{BlockId, BlockRegistry, CHUNK_SIZE, Chunk, ChunkPos, VoxelWorld};

const SCENE_VERSION: u32 = 2;

/// Everything an authored level consists of: ECS entities plus voxel terrain.
#[derive(Clone, Debug)]
pub struct SceneDocument {
    pub entities: WorldSnapshot,
    /// `None` only for version 1 files, which were written before scenes stored voxels.
    pub voxels: Option<VoxelWorld>,
}

impl SceneDocument {
    pub fn capture(world: &World, voxels: &VoxelWorld, types: &TypeRegistry) -> Self {
        Self {
            entities: capture_scene_snapshot(world, types),
            voxels: Some(voxels.clone()),
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        let JsonValue::Object(mut root) = snapshot_to_value(&self.entities) else {
            return Err("scene snapshot is not a JSON object".into());
        };
        if let Some(voxels) = &self.voxels {
            root.insert("version".into(), JsonValue::Number(SCENE_VERSION as f64));
            root.insert("voxels".into(), self.voxels_to_value(voxels)?);
        }
        Ok(to_json_pretty(&JsonValue::Object(root)))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let root = parse_json(text).map_err(|e| e.to_string())?;
        let entities = snapshot_from_value(&root).map_err(|e| e.to_string())?;
        let voxels = match (entities.version, root.get("voxels")) {
            (1, None) => None,
            (SCENE_VERSION, Some(v)) => Some(voxels_from_value(v)?),
            (SCENE_VERSION, None) => return Err("scene is missing its `voxels` section".into()),
            (v, _) => return Err(format!("unsupported scene version {v}")),
        };
        Ok(Self { entities, voxels })
    }

    /// Reads a scene that may have links to prefabs. Those are looked up in `library` first.
    pub fn open(
        text: &str,
        library: &mut Library,
        types: &TypeRegistry,
        read: ReadText,
    ) -> Result<Self, String> {
        let root = parse_json(text).map_err(|e| e.to_string())?;
        let version = root.get("version").and_then(JsonValue::as_f64);
        if version != Some(LINKED_VERSION as f64) {
            return Self::from_json(text);
        }
        let voxels = root.get("voxels");
        let voxels = voxels.ok_or("scene is missing its `voxels` section")?;
        Ok(Self {
            voxels: Some(voxels_from_value(voxels)?),
            entities: library.expand(&Linked::from_value(&root)?, types, read)?,
        })
    }

    /// Text of the scene with links to its prefabs.
    pub fn save(
        &self,
        library: &mut Library,
        types: &TypeRegistry,
        read: ReadText,
    ) -> Result<String, String> {
        let linked = library.collapse(&self.entities, &BTreeMap::new(), types, read)?;
        self.save_linked(linked)
    }

    fn voxels_to_value(&self, voxels: &VoxelWorld) -> Result<JsonValue, String> {
        // A Terrain that is switched off loads nothing, but it can be switched on again.
        let id = Terrain::type_info().id;
        let mut entities = self.entities.entities.iter();
        let has_terrain = entities.any(|e| e.components.contains_key(id));
        voxels_to_value(voxels, has_terrain || voxels.window().is_some())
    }

    /// The same with links that are known already.
    pub fn save_linked(&self, linked: Linked) -> Result<String, String> {
        let voxels = self.voxels.as_ref().ok_or("a scene needs voxels")?;
        if linked.instances.is_empty() {
            let version = self.entities.version;
            let entities = linked.entities;
            let entities = WorldSnapshot { version, entities };
            return Self {
                entities,
                voxels: Some(voxels.clone()),
            }
            .to_json();
        }
        let mut root = linked.to_value();
        root.insert("voxels".into(), self.voxels_to_value(voxels)?);
        Ok(to_json_pretty(&JsonValue::Object(root)))
    }
}

/// Chunks are stored as `<palette index>*<count>` runs; the palette holds block names so
/// renumbering block ids does not break saved scenes. Of generated terrain only edited chunks are
/// there, and what is missing is not air.
fn voxels_to_value(voxels: &VoxelWorld, is_generated: bool) -> Result<JsonValue, String> {
    let mut palette: Vec<BlockId> = Vec::new();
    let mut chunks = Vec::new();
    // Terrain makes everything else again, but not a place that was cleared.
    for (pos, blocks) in voxels.edited_chunks() {
        if !is_generated && blocks.iter().all(|run| run.0 == BlockId::AIR) {
            continue;
        }
        let mut runs = Vec::new();
        for (id, count) in blocks {
            if !voxels.blocks.contains(id) {
                return Err(format!("chunk {pos:?} contains unknown block id {}", id.0));
            }
            let slot = palette.iter().position(|&p| p == id).unwrap_or_else(|| {
                palette.push(id);
                palette.len() - 1
            });
            runs.push(format!("{slot}*{count}"));
        }
        chunks.push(JsonValue::Object(BTreeMap::from([
            (
                "pos".into(),
                JsonValue::String(format!("{} {} {}", pos.x, pos.y, pos.z)),
            ),
            ("blocks".into(), JsonValue::String(runs.join(" "))),
        ])));
    }
    let names = palette
        .iter()
        .map(|&id| JsonValue::String(voxels.blocks.get(id).name.into()))
        .collect();
    let mut value = BTreeMap::from([
        ("palette".into(), JsonValue::Array(names)),
        ("chunks".into(), JsonValue::Array(chunks)),
    ]);
    if is_generated {
        value.insert("generated".into(), JsonValue::Bool(true));
    }
    Ok(JsonValue::Object(value))
}

fn voxels_from_value(value: &JsonValue) -> Result<VoxelWorld, String> {
    let array = |key: &str| {
        value
            .get(key)
            .and_then(JsonValue::as_array)
            .ok_or_else(|| format!("scene voxels are missing `{key}`"))
    };
    let registry = BlockRegistry::with_defaults();
    let palette = array("palette")?
        .iter()
        .map(|v| {
            let name = v.as_str().ok_or("block palette entries must be strings")?;
            registry
                .find(name)
                .ok_or_else(|| format!("unknown block `{name}`"))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut chunks = BTreeMap::new();
    for item in array("chunks")? {
        let text = |key: &str| {
            item.get(key)
                .and_then(JsonValue::as_str)
                .ok_or_else(|| format!("voxel chunk is missing `{key}`"))
        };
        let pos_text = text("pos")?;
        let bad_pos = || format!("invalid chunk position `{pos_text}`");
        let coords = pos_text
            .split_whitespace()
            .map(|c| c.parse::<i32>().map_err(|_| bad_pos()))
            .collect::<Result<Vec<_>, _>>()?;
        let [x, y, z] = coords[..] else {
            return Err(bad_pos());
        };
        // Its blocks and those around them need coordinates of their own.
        let far = i32::MAX / CHUNK_SIZE as i32 - 1;
        if [x, y, z].into_iter().any(|c| !(-far..=far).contains(&c)) {
            return Err(bad_pos());
        }

        let runs = text("blocks")?
            .split_whitespace()
            .map(|run| {
                let parsed = run.split_once('*').and_then(|(slot, count)| {
                    let id = *palette.get(slot.parse::<usize>().ok()?)?;
                    Some((id, count.parse::<u32>().ok()?))
                });
                parsed.ok_or_else(|| format!("invalid block run `{run}` in chunk {pos_text}"))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let chunk = Chunk::from_runs(&runs).map_err(|e| format!("chunk {pos_text}: {e}"))?;
        if chunks.insert(ChunkPos::new(x, y, z), chunk).is_some() {
            return Err(format!("duplicate voxel chunk {pos_text}"));
        }
    }
    match value.get("generated") {
        None | Some(JsonValue::Bool(false)) => Ok(VoxelWorld::from_chunks(chunks)),
        Some(JsonValue::Bool(true)) => Ok(VoxelWorld::unmade(chunks)),
        Some(_) => Err("`generated` must be true or false".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2_math::IVec3;

    fn roundtrip(voxels: &VoxelWorld) -> VoxelWorld {
        let types = TypeRegistry::new();
        let text = SceneDocument::capture(&World::new(), voxels, &types)
            .to_json()
            .unwrap();
        SceneDocument::from_json(&text).unwrap().voxels.unwrap()
    }

    #[test]
    fn voxels_survive_json_roundtrip() {
        let mut src = VoxelWorld::generate_sandbox_island();
        src.set_block(IVec3::new(-33, -17, 40), BlockId::GLOW_AMBER);
        let out = roundtrip(&src);
        for pos in src.chunk_positions() {
            let want = src.chunk(pos).unwrap();
            if !want.is_empty() {
                assert_eq!(want.runs(), out.chunk(pos).unwrap().runs(), "{pos:?}");
            }
        }
        assert_eq!(out.get_block(IVec3::new(-33, -17, 40)), BlockId::GLOW_AMBER);
        assert_eq!(roundtrip(&VoxelWorld::new()).chunk_count(), 0);
    }

    #[test]
    fn damaged_or_future_scenes_are_rejected() {
        let v2 = |voxels: &str| format!(r#"{{"version":2,"entities":[],"voxels":{voxels}}}"#);
        let chunk = |blocks: &str| {
            v2(&format!(
                r#"{{"palette":["Air","Stone"],"chunks":[{{"pos":"0 0 0","blocks":"{blocks}"}}]}}"#
            ))
        };
        assert!(SceneDocument::from_json(&chunk("1*4096")).is_ok());
        for bad in [
            chunk("1*4095"),
            chunk("1*4097"),
            chunk("2*4096"),
            chunk("junk"),
            v2(r#"{"palette":["Unobtainium"],"chunks":[]}"#),
            r#"{"version":2,"entities":[]}"#.to_string(),
            r#"{"version":3,"entities":[]}"#.to_string(),
        ] {
            assert!(SceneDocument::from_json(&bad).is_err(), "accepted {bad}");
        }
        let v1 = SceneDocument::from_json(r#"{"version":1,"entities":[]}"#).unwrap();
        assert!(v1.voxels.is_none());
    }
}
