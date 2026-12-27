//! Thin MCP JSON-RPC 2.0 server backed directly by `TypeRegistry` and `CommandBus`.
//! Zero manual component schemas — every schema is generated from `#[derive(Reflect)]`.

use crate::{EditorMode, EditorState};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use v2_ecs::{
    DynamicValue, EditorCommand, Entity, EntitySnapshot, FieldInfo, JsonValue, Reflect, ValueKind,
    clear_dead_refs, dynamic_from_json, dynamic_to_json, parse_json, to_json_string,
};
use v2_math::{DVec3, IVec3, Vec3};
use v2_physics::JointKind;
use v2_runtime::{EngineContext, GamePlugin, Observation, Tape};
use v2_ui::game::UiElement;
use v2_world::{BlockId, CHUNK_SIZE, ChunkPos, VoxelWorld};

#[derive(Default)]
pub struct McpServer;

impl McpServer {
    pub fn handle_line(
        &mut self,
        state: &mut EditorState,
        plugin: &mut dyn GamePlugin,
        line: &str,
    ) -> Option<String> {
        let req = match parse_json(line) {
            Ok(v) => v,
            Err(e) => return Some(error_reply(JsonValue::Null, -32700, &e.to_string())),
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(JsonValue::as_str).unwrap_or("");
        let params = req.get("params");

        // Notifications have no `id` and expect no reply.
        let id = id?;

        let result = match method {
            "initialize" => Ok(json_obj([
                ("protocolVersion", JsonValue::String("2024-11-05".into())),
                (
                    "serverInfo",
                    json_obj([
                        ("name", JsonValue::String("voxy-v2-mcp".into())),
                        ("version", JsonValue::String("0.1.0".into())),
                    ]),
                ),
                ("capabilities", json_obj([("tools", json_obj([]))])),
            ])),
            "tools/list" => Ok(json_obj([("tools", JsonValue::Array(tool_defs()))])),
            "tools/call" => {
                let name = params
                    .and_then(|p| p.get("name"))
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                let args = params.and_then(|p| p.get("arguments"));
                // The window looks for files while it draws, which nobody does here.
                state.ctx.poll_assets();
                let done = self.call_tool(state, plugin, name, args);
                let runtime = state.play_runtime.as_mut();
                let runtime = runtime.unwrap_or(&mut state.edit_runtime);
                runtime.sync_assets(&mut state.ctx);
                let problem = state.play_runtime.as_ref().and_then(|p| p.problem());
                done.map(|mut payload| {
                    let text = |s: &str| s.to_string();
                    let problems = [
                        ("asset_error", state.ctx.asset_error().map(text)),
                        ("input_error", state.input_problem()),
                        ("problem", problem.map(text)),
                    ];
                    for (key, problem) in problems {
                        if let (JsonValue::Object(map), Some(problem)) = (&mut payload, problem) {
                            map.insert(key.into(), JsonValue::String(problem));
                        }
                    }
                    json_obj([(
                        "content",
                        JsonValue::Array(vec![json_obj([
                            ("type", JsonValue::String("text".into())),
                            ("text", JsonValue::String(to_json_string(&payload))),
                        ])]),
                    )])
                })
            }
            _ => return Some(error_reply(id, -32601, "method not found")),
        };

        Some(match result {
            Ok(res) => to_json_string(&json_obj([
                ("jsonrpc", JsonValue::String("2.0".into())),
                ("id", id),
                ("result", res),
            ])),
            Err(msg) => error_reply(id, -32000, &msg),
        })
    }

    fn call_tool(
        &mut self,
        state: &mut EditorState,
        plugin: &mut dyn GamePlugin,
        name: &str,
        args: Option<&JsonValue>,
    ) -> Result<JsonValue, String> {
        // Reads show the running copy while it plays, where the same index can be another object.
        let edits = matches!(
            name,
            "entity.patch"
                | "entity.spawn"
                | "entity.despawn"
                | "entity.join"
                | "entity.attach"
                | "model.expand"
                | "animation.pose"
                | "component.add"
                | "component.remove"
                | "voxel.set"
                | "voxel.fill"
                | "editor.undo"
                | "editor.redo"
                | "scene.load"
                | "prefab.create"
                | "prefab.place"
                | "prefab.revert"
                | "prefab.apply"
        );
        if edits && state.mode != EditorMode::Edit {
            return Err(format!("`{name}` edits the scene: call editor.stop first"));
        }
        check_arguments(name, args)?;
        if name.starts_with("voxel.") {
            state.stream_terrain(true);
        }
        match name {
            "schema.list" => {
                let ids: Vec<JsonValue> = state
                    .ctx
                    .types
                    .all_infos()
                    .map(|i| {
                        json_obj([
                            ("id", JsonValue::String(i.id.into())),
                            ("category", JsonValue::String(i.category.into())),
                            ("persist", JsonValue::Bool(i.persist)),
                        ])
                    })
                    .collect();
                Ok(json_obj([("schemas", JsonValue::Array(ids))]))
            }
            "schema.describe" => {
                let id = req_str(args, "id")?;
                state
                    .ctx
                    .types
                    .json_schema(id)
                    .ok_or_else(|| format!("unknown schema `{id}`"))
            }
            "world.query" => {
                let ents: Vec<JsonValue> = state
                    .active_runtime()
                    .world
                    .entities()
                    .into_iter()
                    .map(|e| {
                        let comps = state
                            .active_runtime()
                            .world
                            .component_ids_for(&state.ctx.types, e)
                            .into_iter()
                            .map(|c| JsonValue::String(c.into()))
                            .collect();
                        json_obj([
                            ("entity", JsonValue::Number(e.index as f64)),
                            ("components", JsonValue::Array(comps)),
                        ])
                    })
                    .collect();
                Ok(json_obj([("entities", JsonValue::Array(ents))]))
            }
            "entity.inspect" => {
                let e = req_entity(&state.active_runtime().world, args, "entity")?;
                let mut comps = BTreeMap::new();
                for cid in state
                    .active_runtime()
                    .world
                    .component_ids_for(&state.ctx.types, e)
                {
                    let world = &state.active_runtime().world;
                    if let Some(mut v) = world.get_reflected(&state.ctx.types, e, cid) {
                        clear_dead_refs(world, &mut v);
                        comps.insert(cid.to_string(), dynamic_to_json(&v));
                    }
                }
                Ok(json_obj([
                    ("entity", JsonValue::Number(e.index as f64)),
                    ("components", JsonValue::Object(comps)),
                ]))
            }
            "entity.patch" => {
                let e = req_entity(&state.edit_runtime.world, args, "entity")?;
                let comp = req_str(args, "component")?.to_string();
                let field = req_str(args, "field")?.to_string();
                let val_json = args
                    .and_then(|a| a.get("value"))
                    .ok_or_else(|| "missing `value`".to_string())?;
                let info = state.ctx.types.info(&comp);
                let kind = info.and_then(|i| i.fields.iter().find(|f| f.name == field));
                let mut new_value = value_from_json(&state.edit_runtime.world, val_json)?;
                if let Some(kind) = kind {
                    check_references(kind, &mut new_value)?;
                }
                state.apply(EditorCommand::SetField {
                    entity: e,
                    component_id: comp,
                    field,
                    new_value,
                    merge_key: None,
                })?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "entity.spawn" => {
                let mut components = BTreeMap::new();
                if let Some(obj) = args
                    .and_then(|a| a.get("components"))
                    .and_then(JsonValue::as_object)
                {
                    for (k, v) in obj {
                        let value = component_from_json(state, k, v)?;
                        components.insert(k.clone(), value);
                    }
                }
                let spawned = state.apply(EditorCommand::Spawn {
                    snapshot: EntitySnapshot {
                        saved_id: 0,
                        components,
                    },
                })?;
                Ok(json_obj([(
                    "entity",
                    JsonValue::Number(spawned.map(|e| e.index).unwrap_or(0) as f64),
                )]))
            }
            "entity.despawn" => {
                let e = req_entity(&state.edit_runtime.world, args, "entity")?;
                state.apply(EditorCommand::Despawn { entity: e })?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "entity.join" => {
                let world = &state.edit_runtime.world;
                let find = |key: &str| req_entity(world, args, key);
                let given = |key: &str| {
                    let value = args.and_then(|a| a.get(key));
                    value.filter(|v| !matches!(v, JsonValue::Null))
                };
                let target = given("target").map(|_| find("target")).transpose()?;
                let owner = find("entity")?;
                let mut kind = JointKind::default();
                let name = JsonValue::String(req_str(args, "kind")?.into());
                kind.apply_dynamic(&dynamic_from_json(&name))
                    .map_err(|e| e.to_string())?;
                let pivot = DVec3::new(
                    req_num(args, "x")?,
                    req_num(args, "y")?,
                    req_num(args, "z")?,
                );
                let mut axis = Vec3::Y;
                if let Some(v) = given("axis") {
                    axis.apply_dynamic(&dynamic_from_json(v))
                        .map_err(|e| format!("`axis`: {e}"))?;
                }
                state.join(owner, target, kind, pivot, axis)?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "entity.attach" => {
                let world = &state.edit_runtime.world;
                let entity = req_entity(world, args, "entity")?;
                let to = req_entity(world, args, "to")?;
                state.attach(entity, to)?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "asset.list" => {
                let files = state.ctx.list_assets()?.into_iter();
                let files = files.map(JsonValue::String).collect();
                Ok(json_obj([("assets", JsonValue::Array(files))]))
            }
            "animation.describe" => match args.is_some_and(|a| a.get("entity").is_some()) {
                true => {
                    let entity = req_entity(&state.active_runtime().world, args, "entity")?;
                    state.describe_object(entity)
                }
                false => state.describe_model(args),
            },
            "animation.graph_check" => state.check_graph(args),
            "animation.graph_save" => state.save_graph(args),
            "animation.pose" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                state.pose_reply(entity, args)
            }
            "model.expand" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                let count = state.expand_model(entity)?;
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("objects", JsonValue::Number(count as f64)),
                ]))
            }
            "component.add" | "component.remove" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                let component_id = req_str(args, "component")?.to_string();
                state.apply(if name == "component.remove" {
                    EditorCommand::RemoveComponent {
                        entity,
                        component_id,
                    }
                } else {
                    let value = args.and_then(|a| a.get("value"));
                    let default = JsonValue::Object(BTreeMap::new());
                    let value =
                        component_from_json(state, &component_id, value.unwrap_or(&default))?;
                    EditorCommand::InsertComponent {
                        entity,
                        component_id,
                        value,
                    }
                })?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "voxel.get" => {
                let id = state.active_runtime().voxels.get_block(req_cell(args)?);
                Ok(json_obj([("block", JsonValue::Number(id.0 as f64))]))
            }
            "voxel.set" => {
                let (p, id) = (req_cell(args)?, req_block(state, args)?);
                let prev = state.edit_runtime.voxels.get_block(p);
                state.fill(p, p, id)?;
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("previous", JsonValue::Number(prev.0 as f64)),
                ]))
            }
            "voxel.fill" => {
                let corner = |key: &str| {
                    let mut p = DVec3::ZERO;
                    let value = args.and_then(|a| a.get(key));
                    let value = value.ok_or_else(|| format!("missing arg `{key}`"))?;
                    p.apply_dynamic(&dynamic_from_json(value))
                        .map_err(|e| format!("`{key}`: {e}"))?;
                    Ok::<_, String>(p.floor())
                };
                let (min, max) = (corner("min")?, corner("max")?);
                let count = state.fill(min, max, req_block(state, args)?)?;
                Ok(json_obj([("changed", JsonValue::Number(count as f64))]))
            }
            "voxel.inspect" => {
                let (x, z) = (req_num(args, "x")? as i32, req_num(args, "z")? as i32);
                inspect_column(&state.active_runtime().voxels, x, z)
            }
            "editor.look" => {
                let to = [
                    req_num(args, "x")?,
                    req_num(args, "y")?,
                    req_num(args, "z")?,
                ];
                state.camera.target = DVec3::new(to[0], to[1], to[2]);
                if let Some(JsonValue::Bool(flat)) = args.and_then(|a| a.get("flat")) {
                    state.camera.flat = *flat;
                }
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "editor.undo" => {
                let ok = state.undo()?;
                Ok(json_obj([("undone", JsonValue::Bool(ok))]))
            }
            "editor.redo" => {
                let ok = state.redo()?;
                Ok(json_obj([("redone", JsonValue::Bool(ok))]))
            }
            "editor.play" => {
                state.enter_play(plugin)?;
                Ok(json_obj([("mode", JsonValue::String("play".into()))]))
            }
            "editor.stop" => {
                state.stop_play();
                Ok(json_obj([("mode", JsonValue::String("edit".into()))]))
            }
            "editor.step" if state.play_runtime.is_none() => Err("call editor.play first".into()),
            "editor.step" => {
                let ticks = args
                    .and_then(|a| a.get("ticks"))
                    .and_then(JsonValue::as_f64)
                    .unwrap_or(1.0)
                    .clamp(1.0, 240.0) as u32;
                for _ in 0..ticks {
                    state.step_once(plugin);
                }
                Ok(json_obj([("stepped", JsonValue::Number(ticks as f64))]))
            }
            "input.press" => {
                let play = state
                    .play_runtime
                    .as_mut()
                    .ok_or("call editor.play first")?;
                let number = |key: &str| args.and_then(|a| a.get(key))?.as_f64();
                let value = number("value").unwrap_or(1.0) as f32;
                let steps = number("steps").unwrap_or(1.0).clamp(1.0, 100_000.0) as u32;
                play.input
                    .press_action(req_str(args, "action")?, value, steps)?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "ui.click" => {
                let play = state
                    .play_runtime
                    .as_mut()
                    .ok_or("call editor.play first")?;
                let Some(action) = args.and_then(|a| a.get("action")?.as_str()) else {
                    let entity = req_entity(&play.world, args, "entity")?;
                    play.click(entity)?;
                    return Ok(entity_reply(entity));
                };
                let all = play.world.iter::<UiElement>();
                let all = all.filter(|(_, e)| e.action == action);
                let all: Vec<_> = all.map(|(entity, _)| entity).collect();
                // A closed menu may have the same action as the one that is open.
                let mut problem = format!("no element has the action `{action}`");
                for entity in all {
                    match play.click(entity) {
                        Ok(()) => return Ok(entity_reply(entity)),
                        Err(e) => problem = e,
                    }
                }
                Err(problem)
            }
            "game.replay" => {
                let tape = match (path_arg(args), args.and_then(|a| a.get("tape"))) {
                    (Some(path), None) => {
                        let text = std::fs::read_to_string(&path);
                        let text = text.map_err(|e| format!("`{}`: {e}", path.display()))?;
                        Tape::from_json(&text)?
                    }
                    (None, Some(tape)) => Tape::from_value(tape)?,
                    _ => return Err("give either `path` or `tape`".into()),
                };
                let samples = args.and_then(|a| a.get("samples"));
                let seen = state.replay(plugin, tape, samples)?;
                Ok(Observation::report(&seen))
            }
            "game.save" => {
                let play = state.play_runtime.as_ref();
                let slot = req_str(args, "slot")?;
                play.ok_or("call editor.play first")?
                    .save_slot(&state.ctx, slot)?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "game.load" => {
                state.load_game(req_str(args, "slot")?)?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "scene.list" => {
                let texts = |names: Vec<String>| {
                    JsonValue::Array(names.into_iter().map(JsonValue::String).collect())
                };
                Ok(json_obj([
                    ("scenes", texts(state.scene_names())),
                    ("prefabs", texts(state.prefab_keys())),
                    ("open", JsonValue::String(state.scene.clone())),
                    ("unsaved", JsonValue::Bool(state.dirty)),
                    (
                        "running",
                        JsonValue::String(state.shown_scene().to_string()),
                    ),
                ]))
            }
            "scene.save" | "scene.load" => {
                let scene = args.and_then(|a| a.get("scene")?.as_str());
                let path = path_arg(args);
                if scene.is_some() && path.is_some() {
                    return Err("give either `scene` or `path`".into());
                }
                let path = path.unwrap_or_else(|| state.scene_path());
                let path = match (scene, name) {
                    (Some(scene), "scene.save") => state.save_scene_as(scene)?,
                    (Some(scene), _) => {
                        state.open_scene(plugin, scene)?;
                        state.scene_path()
                    }
                    (None, "scene.save") => state.save_scene(&path).map(|()| path)?,
                    (None, _) => state.load_scene(&path).map(|()| path)?,
                };
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("path", JsonValue::String(path.display().to_string())),
                ]))
            }
            "prefab.place" => {
                let mut position = None;
                let given = args.and_then(|a| a.get("position"));
                if let Some(v) = given.filter(|v| !matches!(v, JsonValue::Null)) {
                    let mut at = DVec3::ZERO;
                    at.apply_dynamic(&dynamic_from_json(v))
                        .map_err(|e| format!("`position`: {e}"))?;
                    position = Some(at);
                }
                let root = state.place_prefab(req_str(args, "path")?, position)?;
                Ok(entity_reply(root))
            }
            "prefab.create" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                let root = state.make_prefab(entity, req_str(args, "path")?)?;
                Ok(entity_reply(root))
            }
            "prefab.apply" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                Ok(entity_reply(state.apply_prefab(entity)?))
            }
            "prefab.revert" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                state.revert_prefab(entity)?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "prefab.overrides" => {
                let entity = req_entity(&state.edit_runtime.world, args, "entity")?;
                let changes = state.overrides(entity)?.into_iter();
                let changes = changes.map(|(path, change)| (path, change.to_value()));
                Ok(json_obj([(
                    "overrides",
                    JsonValue::Object(changes.collect()),
                )]))
            }
            "project.pack" => {
                let path = path_arg(args).unwrap_or_else(|| state.pak_path());
                let count = state.export_pak(&path)?;
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("path", JsonValue::String(path.display().to_string())),
                    ("entries", JsonValue::Number(count as f64)),
                ]))
            }
            _ => Err(format!("unknown MCP tool `{name}`")),
        }
    }
}

pub fn run_mcp_stdio<G: GamePlugin>(mut plugin: G, project_dir: &Path) -> Result<(), String> {
    let ctx = EngineContext::new_headless()?;
    let mut state = EditorState::open(ctx, &mut plugin, project_dir)?;
    let mut server = McpServer;
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = server.handle_line(&mut state, &mut plugin, &line) {
            writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The live entity in slot `index`.
fn find_entity(world: &v2_ecs::World, index: f64) -> Result<Entity, String> {
    let mut all = world.entities().into_iter();
    all.find(|e| e.index as f64 == index)
        .ok_or_else(|| format!("entity #{index} not found"))
}

fn req_entity(
    world: &v2_ecs::World,
    args: Option<&JsonValue>,
    key: &str,
) -> Result<Entity, String> {
    find_entity(world, req_num(args, key)?)
}

/// `{"entity": index}` anywhere in the value means the live entity in that slot.
fn value_from_json(world: &v2_ecs::World, json: &JsonValue) -> Result<DynamicValue, String> {
    Ok(match json {
        JsonValue::Array(items) => {
            let items = items.iter().map(|v| value_from_json(world, v));
            DynamicValue::List(items.collect::<Result<_, _>>()?)
        }
        JsonValue::Object(map) => {
            if let (1, Some(JsonValue::Number(index))) = (map.len(), map.get("entity")) {
                return Ok(DynamicValue::Entity(Some(find_entity(world, *index)?)));
            }
            let fields = map
                .iter()
                .map(|(k, v)| Ok((k.clone(), value_from_json(world, v)?)));
            DynamicValue::Map(fields.collect::<Result<_, String>>()?)
        }
        _ => dynamic_from_json(json),
    })
}

/// A bare number would be stored without checking what it points to.
fn check_references(field: &FieldInfo, value: &mut DynamicValue) -> Result<(), String> {
    match value {
        _ if field.kind != ValueKind::Entity && !field.meta.entity_ref => Ok(()),
        DynamicValue::List(items) if field.kind == ValueKind::List => items
            .iter_mut()
            .try_for_each(|item| check_references(field, item)),
        DynamicValue::Entity(_) => Ok(()),
        DynamicValue::Null => {
            *value = DynamicValue::Entity(None);
            Ok(())
        }
        _ => Err(format!(
            "`{}` refers to an object: use {{\"entity\": index}} or null",
            field.name
        )),
    }
}

fn component_from_json(
    state: &EditorState,
    id: &str,
    json: &JsonValue,
) -> Result<DynamicValue, String> {
    let info = state.ctx.types.info(id);
    let info = info.ok_or_else(|| format!("unknown component `{id}`"))?;
    if info.kind != ValueKind::Struct {
        return Err(format!("`{id}` is a field type, not a component"));
    }
    let mut value = value_from_json(&state.edit_runtime.world, json)?;
    if let DynamicValue::Map(map) = &mut value {
        for (name, v) in map {
            let field = info.fields.iter().find(|f| f.name == name.as_str());
            let field = field.ok_or_else(|| format!("`{id}` has no field `{name}`"))?;
            check_references(field, v)?;
        }
    }
    Ok(value)
}

pub(crate) fn req_str<'a>(args: Option<&'a JsonValue>, key: &str) -> Result<&'a str, String> {
    args.and_then(|a| a.get(key))
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing string arg `{key}`"))
}

fn path_arg(args: Option<&JsonValue>) -> Option<PathBuf> {
    args?.get("path")?.as_str().map(PathBuf::from)
}

fn req_num(args: Option<&JsonValue>, key: &str) -> Result<f64, String> {
    args.and_then(|a| a.get(key))
        .and_then(JsonValue::as_f64)
        .ok_or_else(|| format!("missing numeric arg `{key}`"))
}

fn req_cell(args: Option<&JsonValue>) -> Result<IVec3, String> {
    let [x, y, z] = ["x", "y", "z"].map(|key| req_num(args, key));
    Ok(IVec3::new(x? as i32, y? as i32, z? as i32))
}

fn req_block(state: &EditorState, args: Option<&JsonValue>) -> Result<BlockId, String> {
    let block = req_num(args, "block")?;
    let id = BlockId(block as u16);
    match id.0 as f64 == block && state.edit_runtime.voxels.blocks.contains(id) {
        true => Ok(id),
        false => Err(format!("unknown block id {block}")),
    }
}

/// The highest solid block of a column, and what generated terrain knows about it.
fn inspect_column(voxels: &VoxelWorld, x: i32, z: i32) -> Result<JsonValue, String> {
    let at = |y| IVec3::new(x, y, z);
    if !voxels.is_loaded_between(at(0), at(0)) {
        return Err("terrain is not loaded there: move the view with editor.look".into());
    }
    let (column, _, _, _) = ChunkPos::from_block(at(0));
    let chunks = voxels.chunk_positions();
    let layers = chunks.filter(|p| (p.x, p.z) == (column.x, column.z));
    let blocks = layers.flat_map(|p| {
        let bottom = p.origin_world().y;
        bottom..bottom + CHUNK_SIZE as i32
    });
    let top = blocks.filter(|&y| voxels.is_solid(at(y))).max();
    let number = |n: f64| JsonValue::Number(n);
    let mut reply = BTreeMap::new();
    if let Some(y) = top {
        reply.insert("height".to_string(), number(y as f64));
        reply.insert("block".into(), number(voxels.get_block(at(y)).0 as f64));
    }
    if let Some(window) = voxels.window() {
        let ground = window.generator.column(x as i64, z as i64);
        reply.insert("ground".into(), number(ground.height as f64));
        reply.insert(
            "biome".into(),
            JsonValue::String(format!("{:?}", ground.biome)),
        );
        let [sky, glow] = voxels.light_at(at(top.map_or(0, |y| y + 1)));
        reply.insert("sky_light".into(), number(sky as f64));
        reply.insert("block_light".into(), number(glow as f64));
    }
    Ok(JsonValue::Object(reply))
}

pub(crate) fn json_obj<const N: usize>(pairs: [(&str, JsonValue); N]) -> JsonValue {
    let mut map = BTreeMap::new();
    for (k, v) in pairs {
        map.insert(k.to_string(), v);
    }
    JsonValue::Object(map)
}

fn entity_reply(entity: Entity) -> JsonValue {
    json_obj([("entity", JsonValue::Number(entity.index as f64))])
}

fn error_reply(id: JsonValue, code: i32, msg: &str) -> String {
    to_json_string(&json_obj([
        ("jsonrpc", JsonValue::String("2.0".into())),
        ("id", id),
        (
            "error",
            json_obj([
                ("code", JsonValue::Number(code as f64)),
                ("message", JsonValue::String(msg.into())),
            ]),
        ),
    ]))
}

/// Name, description and arguments. A `?` marks an argument that may be left out.
const TOOLS: [(&str, &str, &str); 41] = [
    ("schema.list", "List all reflected component IDs.", ""),
    (
        "schema.describe",
        "Return generated JSON Schema for a component ID.",
        "id:string",
    ),
    (
        "world.query",
        "List alive entities and their reflected components.",
        "",
    ),
    (
        "entity.inspect",
        "Read all reflected component values on an entity.",
        "entity:integer",
    ),
    (
        "entity.patch",
        "Mutate one component field via CommandBus (undoable).",
        "entity:integer component:string field:string value:any",
    ),
    (
        "entity.spawn",
        "Spawn an entity via CommandBus (undoable).",
        "components?:object",
    ),
    (
        "entity.despawn",
        "Despawn an entity and everything below it via CommandBus (undoable).",
        "entity:integer",
    ),
    (
        "entity.join",
        "Join `entity` to `target` (or to the world) at x, y, z as a Weld, Point, Hinge, Distance or Spring; optional hinge `axis` (undoable).",
        "entity:integer target?:integer kind:string x:number y:number z:number axis?:any",
    ),
    (
        "entity.attach",
        "Make `entity` a part of the rigid body `to`: they move and collide as one (undoable).",
        "entity:integer to:integer",
    ),
    (
        "asset.list",
        "List the files that components can name: models, pictures and sounds.",
        "",
    ),
    (
        "animation.describe",
        "Clips with their seconds and joints of a `model` file, or of an `entity` with what it plays now, its state machine and what is wrong with it.",
        "entity?:integer model?:string",
    ),
    (
        "animation.graph_check",
        "Check a state machine, a file at `path` or a `graph` as JSON, and list what is in it. With a `model` its clips have to be there.",
        "path?:string graph?:object model?:string",
    ),
    (
        "animation.graph_save",
        "Check a state machine and write it to a file like animations/guard.graph.json. Returns what the file was before; Undo does not cover files.",
        "path:string graph:object model?:string",
    ),
    (
        "animation.pose",
        "Show an object at a phase (0..1) of a clip without Play and return where its joints are in the model. The scene does not change; without a clip it ends.",
        "entity:integer clip?:string phase?:number",
    ),
    (
        "model.expand",
        "Turn an object that shows a model file into a tree with one object for each node (undoable).",
        "entity:integer",
    ),
    (
        "component.add",
        "Add or replace a component; omitted fields take defaults (undoable).",
        "entity:integer component:string value?:any",
    ),
    (
        "component.remove",
        "Remove a component (undoable).",
        "entity:integer component:string",
    ),
    (
        "voxel.get",
        "Read block ID at integer voxel coordinate.",
        "x:integer y:integer z:integer",
    ),
    (
        "voxel.set",
        "Set block ID at integer voxel coordinate (undoable).",
        "x:integer y:integer z:integer block:integer",
    ),
    (
        "voxel.fill",
        "Fill the box between two blocks, corners included, with a block ID, 0 for air: up to 4096 blocks as one undoable step.",
        "min:any max:any block:integer",
    ),
    (
        "voxel.inspect",
        "Highest solid block of a column. With a Terrain also the generated ground, its biome and the light above.",
        "x:integer z:integer",
    ),
    (
        "editor.look",
        "Move the middle of the edited view, around which terrain is loaded. `flat` looks along -Z without perspective.",
        "x:number y:number z:number flat?:boolean",
    ),
    ("editor.undo", "Undo last CommandBus action.", ""),
    ("editor.redo", "Redo last undone CommandBus action.", ""),
    ("editor.play", "Start isolated Play-in-Editor runtime.", ""),
    (
        "editor.stop",
        "Stop Play-in-Editor and restore Edit world.",
        "",
    ),
    (
        "editor.step",
        "Advance Play simulation by N fixed ticks.",
        "ticks?:integer",
    ),
    (
        "input.press",
        "Hold an input action of the running game at `value` (-1..1, default 1) for the next `steps` ticks (default 1). Advance them with editor.step.",
        "action:string value?:number steps?:integer",
    ),
    (
        "ui.click",
        "Click an element of the running game's user interface, by its `action` or its `entity`. The next editor.step carries it out.",
        "action?:string entity?:integer",
    ),
    (
        "game.replay",
        "Start the open scene anew and play a tape of recorded input: a file, or the tape itself like {\"version\":1,\"viewport\":[960,540],\"ticks\":60,\"events\":[{\"tick\":0,\"press\":\"W\"}],\"watch\":[\"Player\"]}. Returns what is seen after the steps in `samples` and at the end. The game stays in Play.",
        "path?:string tape?:object samples?:any",
    ),
    (
        "game.save",
        "Save the running game into a slot of the project's saves folder.",
        "slot:string",
    ),
    (
        "game.load",
        "Let the running game go on from a slot. The edited scene stays as it is.",
        "slot:string",
    ),
    (
        "scene.list",
        "List the scenes and prefabs of the project, and which scene is open.",
        "",
    ),
    (
        "scene.save",
        "Save the Edit scene (entities and voxels) to its file, to `path`, or as a new `scene` of the project, which then is the open one.",
        "path?:string scene?:string",
    ),
    (
        "scene.load",
        "Load the file of the open scene again, another file into it, or open another `scene` of the project. Unsaved changes are lost.",
        "path?:string scene?:string",
    ),
    (
        "prefab.create",
        "Write an entity and everything below it to a new prefab file like prefabs/chair.prefab.json and make it an instance of that (undoable).",
        "entity:integer path:string",
    ),
    (
        "prefab.place",
        "Add an instance of a prefab at a position, or in the middle of the view (undoable).",
        "path:string position?:any",
    ),
    (
        "prefab.overrides",
        "Show how the instance that an entity belongs to differs from its prefab, by paths of its parts.",
        "entity:integer",
    ),
    (
        "prefab.revert",
        "Make the instance that an entity belongs to equal to its prefab again (undoable).",
        "entity:integer",
    ),
    (
        "prefab.apply",
        "Write what differs in an instance into its prefab, for all scenes. Entities get new indices and Undo starts afresh.",
        "entity:integer",
    ),
    (
        "project.pack",
        "Pack all scenes and the assets folder into a playable .pak. Default: project pak file.",
        "path?:string",
    ),
];

/// The arguments of a tool: name, type and whether it is needed.
fn arguments(spec: &str) -> impl Iterator<Item = (&str, &str, bool)> {
    spec.split_whitespace().filter_map(|arg| {
        let (name, kind) = arg.split_once(':')?;
        let needed = !name.ends_with('?');
        Some((name.trim_end_matches('?'), kind, needed))
    })
}

/// A misspelled argument must not turn into the default one: that could be the project's own scene.
fn check_arguments(tool: &str, args: Option<&JsonValue>) -> Result<(), String> {
    let Some((_, _, spec)) = TOOLS.iter().find(|t| t.0 == tool) else {
        return Err(format!("unknown MCP tool `{tool}`"));
    };
    let none = BTreeMap::new();
    let given = match args {
        None | Some(JsonValue::Null) => &none,
        Some(args) => args.as_object().ok_or("arguments must be an object")?,
    };
    if let Some(name) = given.keys().find(|k| arguments(spec).all(|a| a.0 != **k)) {
        let known: Vec<_> = arguments(spec).map(|a| a.0).collect();
        let known = known.join(", ");
        return Err(format!(
            "`{tool}` has no argument `{name}`, it takes: {known}"
        ));
    }
    for (name, kind, needed) in arguments(spec) {
        let fits = match given.get(name) {
            None => !needed,
            Some(JsonValue::Null) => !needed || kind == "any",
            Some(value) => match kind {
                "string" => value.as_str().is_some(),
                "number" => value.as_f64().is_some(),
                "integer" => value
                    .as_f64()
                    .is_some_and(|n| n.fract() == 0.0 && n.abs() <= i32::MAX as f64),
                "object" => value.as_object().is_some(),
                _ => true,
            },
        };
        if !fits {
            return Err(format!("`{tool}` needs `{name}` of type {kind}"));
        }
    }
    Ok(())
}

fn tool_defs() -> Vec<JsonValue> {
    let text = |s: &str| JsonValue::String(s.into());
    let tool = |&(name, desc, spec): &(&str, &str, &str)| {
        let schema = |(name, kind, _): (&str, &str, bool)| {
            let kind = match kind {
                "any" => json_obj([]),
                _ => json_obj([("type", text(kind))]),
            };
            (name.to_string(), kind)
        };
        let needed = arguments(spec).filter(|a| a.2).map(|a| text(a.0));
        let input = json_obj([
            ("type", text("object")),
            (
                "properties",
                JsonValue::Object(arguments(spec).map(schema).collect()),
            ),
            ("required", JsonValue::Array(needed.collect())),
            ("additionalProperties", JsonValue::Bool(false)),
        ]);
        json_obj([
            ("name", text(name)),
            ("description", text(desc)),
            ("inputSchema", input),
        ])
    };
    TOOLS.iter().map(tool).collect()
}
