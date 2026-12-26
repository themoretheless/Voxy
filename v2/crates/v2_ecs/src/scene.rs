use crate::json::{JsonError, JsonValue, parse_json, to_json_pretty};
use crate::reflect::{
    DynamicValue, ReflectError, TypeRegistry, dynamic_from_json, dynamic_to_json,
};
use crate::{Entity, World};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq)]
pub struct EntitySnapshot {
    pub saved_id: u32,
    pub components: BTreeMap<String, DynamicValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorldSnapshot {
    pub version: u32,
    pub entities: Vec<EntitySnapshot>,
}

fn capture_filtered(world: &World, types: &TypeRegistry, persist_only: bool) -> WorldSnapshot {
    let mut entities = Vec::new();
    for entity in world.entities() {
        let mut components = BTreeMap::new();
        for info in types.all_infos() {
            if persist_only && !info.persist {
                continue;
            }
            if let Some(val) = world.get_reflected(types, entity, info.id) {
                components.insert(info.id.to_string(), val);
            }
        }
        entities.push(EntitySnapshot {
            saved_id: entity.index,
            components,
        });
    }
    WorldSnapshot {
        version: 1,
        entities,
    }
}

/// Captures all registered components (for Play-in-Editor and scene authoring).
pub fn capture_scene_snapshot(world: &World, types: &TypeRegistry) -> WorldSnapshot {
    capture_filtered(world, types, false)
}

/// Captures ONLY components marked `#[reflect(persist)]` (for game Save/Load).
pub fn capture_persist_snapshot(world: &World, types: &TypeRegistry) -> WorldSnapshot {
    capture_filtered(world, types, true)
}

/// Spawns entities from a snapshot and remaps all `#[reflect(entity)]` fields automatically.
pub fn restore_snapshot(
    snapshot: &WorldSnapshot,
    world: &mut World,
    types: &TypeRegistry,
) -> Result<Vec<Entity>, ReflectError> {
    let mut id_map = HashMap::new();
    let mut spawned = Vec::with_capacity(snapshot.entities.len());

    for ent_snap in &snapshot.entities {
        let entity = world.spawn();
        id_map.insert(ent_snap.saved_id, entity);
        spawned.push(entity);
        for (comp_id, val) in &ent_snap.components {
            world.insert_reflected(types, entity, comp_id, val)?;
        }
    }

    // Automatic entity reference remapping via Reflect::visit_entities.
    for &entity in &spawned {
        for info in types.all_infos() {
            if let Some(ops) = types.ops(info.id) {
                (ops.visit_entities)(world, entity, &mut |target| {
                    if target.is_valid()
                        && let Some(&mapped) = id_map.get(&target.index)
                    {
                        *target = mapped;
                    }
                });
            }
        }
    }

    Ok(spawned)
}

pub fn snapshot_to_json(snapshot: &WorldSnapshot) -> String {
    let mut root = BTreeMap::new();
    root.insert("version".into(), JsonValue::Number(snapshot.version as f64));
    let mut list = Vec::with_capacity(snapshot.entities.len());
    for ent in &snapshot.entities {
        let mut obj = BTreeMap::new();
        obj.insert("id".into(), JsonValue::Number(ent.saved_id as f64));
        let mut comps = BTreeMap::new();
        for (k, v) in &ent.components {
            comps.insert(k.clone(), dynamic_to_json(v));
        }
        obj.insert("components".into(), JsonValue::Object(comps));
        list.push(JsonValue::Object(obj));
    }
    root.insert("entities".into(), JsonValue::Array(list));
    to_json_pretty(&JsonValue::Object(root))
}

pub fn snapshot_from_json(text: &str) -> Result<WorldSnapshot, JsonError> {
    let root = parse_json(text)?;
    let obj = root.as_object().ok_or_else(|| JsonError {
        message: "expected snapshot object".into(),
        offset: 0,
    })?;
    let version = obj
        .get("version")
        .and_then(JsonValue::as_f64)
        .unwrap_or(1.0) as u32;
    let ent_arr = obj
        .get("entities")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| JsonError {
            message: "missing entities array".into(),
            offset: 0,
        })?;
    let mut entities = Vec::with_capacity(ent_arr.len());
    for item in ent_arr {
        let eo = item.as_object().ok_or_else(|| JsonError {
            message: "expected entity object".into(),
            offset: 0,
        })?;
        let saved_id = eo.get("id").and_then(JsonValue::as_f64).unwrap_or(0.0) as u32;
        let mut components = BTreeMap::new();
        if let Some(co) = eo.get("components").and_then(JsonValue::as_object) {
            for (k, v) in co {
                components.insert(k.clone(), dynamic_from_json(v));
            }
        }
        entities.push(EntitySnapshot {
            saved_id,
            components,
        });
    }
    Ok(WorldSnapshot { version, entities })
}
