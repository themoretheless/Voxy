//! Thin MCP JSON-RPC 2.0 server backed directly by `TypeRegistry` and `CommandBus`.
//! Zero manual component schemas — every schema is generated from `#[derive(Reflect)]`.

use crate::EditorState;
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use v2_ecs::{
    DynamicValue, EditorCommand, Entity, EntitySnapshot, JsonValue, dynamic_from_json,
    dynamic_to_json, parse_json, to_json_string,
};
use v2_math::IVec3;
use v2_runtime::{EngineContext, GamePlugin};
use v2_world::BlockId;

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
                self.call_tool(state, plugin, name, args).map(|payload| {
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
                let idx = req_num(args, "entity")? as u32;
                let e = find_entity(&state.active_runtime().world, idx)
                    .ok_or_else(|| format!("entity #{idx} not found"))?;
                let mut comps = BTreeMap::new();
                for cid in state
                    .active_runtime()
                    .world
                    .component_ids_for(&state.ctx.types, e)
                {
                    if let Some(v) =
                        state
                            .active_runtime()
                            .world
                            .get_reflected(&state.ctx.types, e, cid)
                    {
                        comps.insert(cid.to_string(), dynamic_to_json(&v));
                    }
                }
                Ok(json_obj([
                    ("entity", JsonValue::Number(idx as f64)),
                    ("components", JsonValue::Object(comps)),
                ]))
            }
            "entity.patch" => {
                let idx = req_num(args, "entity")? as u32;
                let comp = req_str(args, "component")?.to_string();
                let field = req_str(args, "field")?.to_string();
                let val_json = args
                    .and_then(|a| a.get("value"))
                    .ok_or_else(|| "missing `value`".to_string())?;
                let e = find_entity(&state.edit_runtime.world, idx)
                    .ok_or_else(|| format!("entity #{idx} not found"))?;
                state
                    .bus
                    .apply(
                        &mut state.edit_runtime.world,
                        &state.ctx.types,
                        EditorCommand::SetField {
                            entity: e,
                            component_id: comp,
                            field,
                            new_value: dynamic_from_json(val_json),
                            merge_key: None,
                        },
                    )
                    .map_err(|err| err.to_string())?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "entity.spawn" => {
                let mut components = BTreeMap::new();
                if let Some(obj) = args
                    .and_then(|a| a.get("components"))
                    .and_then(JsonValue::as_object)
                {
                    for (k, v) in obj {
                        components.insert(k.clone(), dynamic_from_json(v));
                    }
                }
                let spawned = state
                    .bus
                    .apply(
                        &mut state.edit_runtime.world,
                        &state.ctx.types,
                        EditorCommand::Spawn {
                            snapshot: EntitySnapshot {
                                saved_id: 0,
                                components,
                            },
                        },
                    )
                    .map_err(|err| err.to_string())?;
                Ok(json_obj([(
                    "entity",
                    JsonValue::Number(spawned.map(|e| e.index).unwrap_or(0) as f64),
                )]))
            }
            "entity.despawn" => {
                let idx = req_num(args, "entity")? as u32;
                let e = find_entity(&state.edit_runtime.world, idx)
                    .ok_or_else(|| format!("entity #{idx} not found"))?;
                state
                    .bus
                    .apply(
                        &mut state.edit_runtime.world,
                        &state.ctx.types,
                        EditorCommand::Despawn { entity: e },
                    )
                    .map_err(|err| err.to_string())?;
                Ok(json_obj([("status", JsonValue::String("ok".into()))]))
            }
            "voxel.get" => {
                let p = IVec3::new(
                    req_num(args, "x")? as i32,
                    req_num(args, "y")? as i32,
                    req_num(args, "z")? as i32,
                );
                let id = state.active_runtime().voxels.get_block(p);
                Ok(json_obj([("block", JsonValue::Number(id.0 as f64))]))
            }
            "voxel.set" => {
                let p = IVec3::new(
                    req_num(args, "x")? as i32,
                    req_num(args, "y")? as i32,
                    req_num(args, "z")? as i32,
                );
                let id = BlockId(req_num(args, "block")? as u16);
                let prev = state.edit_runtime.voxels.set_block(p, id);
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("previous", JsonValue::Number(prev.0 as f64)),
                ]))
            }
            "editor.undo" => {
                let ok = state
                    .bus
                    .undo(&mut state.edit_runtime.world, &state.ctx.types)
                    .map_err(|e| e.to_string())?;
                Ok(json_obj([("undone", JsonValue::Bool(ok))]))
            }
            "editor.redo" => {
                let ok = state
                    .bus
                    .redo(&mut state.edit_runtime.world, &state.ctx.types)
                    .map_err(|e| e.to_string())?;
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
            "scene.save" => {
                let path = args
                    .and_then(|a| a.get("path"))
                    .and_then(JsonValue::as_str)
                    .unwrap_or("scene.v2.json");
                state.save_scene(std::path::Path::new(path))?;
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("path", JsonValue::String(path.into())),
                ]))
            }
            "scene.load" => {
                let path = args
                    .and_then(|a| a.get("path"))
                    .and_then(JsonValue::as_str)
                    .unwrap_or("scene.v2.json");
                state.load_scene(std::path::Path::new(path))?;
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("path", JsonValue::String(path.into())),
                ]))
            }
            "project.pack" => {
                let path = args
                    .and_then(|a| a.get("path"))
                    .and_then(JsonValue::as_str)
                    .unwrap_or("game.v2.pak");
                let count = state.export_pak(std::path::Path::new(path))?;
                Ok(json_obj([
                    ("status", JsonValue::String("ok".into())),
                    ("path", JsonValue::String(path.into())),
                    ("entries", JsonValue::Number(count as f64)),
                ]))
            }
            _ => Err(format!("unknown MCP tool `{name}`")),
        }
    }
}

pub fn run_mcp_stdio<G: GamePlugin>(mut plugin: G) -> Result<(), String> {
    let ctx = EngineContext::new_headless()?;
    let mut state = EditorState::new(ctx, &mut plugin)?;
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

fn find_entity(world: &v2_ecs::World, index: u32) -> Option<Entity> {
    world.entities().into_iter().find(|e| e.index == index)
}

fn req_str<'a>(args: Option<&'a JsonValue>, key: &str) -> Result<&'a str, String> {
    args.and_then(|a| a.get(key))
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing string arg `{key}`"))
}

fn req_num(args: Option<&JsonValue>, key: &str) -> Result<f64, String> {
    args.and_then(|a| a.get(key))
        .and_then(JsonValue::as_f64)
        .ok_or_else(|| format!("missing numeric arg `{key}`"))
}

fn json_obj<const N: usize>(pairs: [(&str, JsonValue); N]) -> JsonValue {
    let mut map = BTreeMap::new();
    for (k, v) in pairs {
        map.insert(k.to_string(), v);
    }
    JsonValue::Object(map)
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

fn tool_defs() -> Vec<JsonValue> {
    const TOOLS: [(&str, &str); 17] = [
        ("schema.list", "List all reflected component IDs."),
        (
            "schema.describe",
            "Return generated JSON Schema for a component ID.",
        ),
        (
            "world.query",
            "List alive entities and their reflected components.",
        ),
        (
            "entity.inspect",
            "Read all reflected component values on an entity.",
        ),
        (
            "entity.patch",
            "Mutate one component field via CommandBus (undoable).",
        ),
        ("entity.spawn", "Spawn an entity via CommandBus (undoable)."),
        (
            "entity.despawn",
            "Despawn an entity via CommandBus (undoable).",
        ),
        ("voxel.get", "Read block ID at integer voxel coordinate."),
        ("voxel.set", "Set block ID at integer voxel coordinate."),
        ("editor.undo", "Undo last CommandBus action."),
        ("editor.redo", "Redo last undone CommandBus action."),
        ("editor.play", "Start isolated Play-in-Editor runtime."),
        ("editor.stop", "Stop Play-in-Editor and restore Edit world."),
        ("editor.step", "Advance Play simulation by N fixed ticks."),
        ("scene.save", "Save Edit world snapshot to JSON."),
        ("scene.load", "Load JSON scene snapshot into Edit world."),
        ("project.pack", "Export CRC-verified V2PK archive."),
    ];
    TOOLS
        .iter()
        .map(|(name, desc)| {
            json_obj([
                ("name", JsonValue::String((*name).into())),
                ("description", JsonValue::String((*desc).into())),
                (
                    "inputSchema",
                    json_obj([("type", JsonValue::String("object".into()))]),
                ),
            ])
        })
        .collect()
}

// Keep unused imports clean if needed.
#[allow(dead_code)]
fn _use_dyn(_: DynamicValue) {}
