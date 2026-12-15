//! MCP validation for authored animation state-machine documents.
use super::state::ToolOutcome;
use crate::motion_file::{self, MachineFile};
use serde_json::{Value, json};
use std::sync::Arc;
use voxy_animation::{ParamValue, StateMachineDocument};
use voxy_mcp::{ToolAnnotations, ToolDef};

#[expect(
    clippy::too_many_lines,
    reason = "MCP tool schemas are declarative and audited as one catalog"
)]
pub(crate) fn tool_defs() -> Vec<ToolDef> {
    let mut defs = vec![ToolDef::new(
        "animation_state_machine_validate",
        "Validate and compile an authored JSON animation state machine against named parameters.",
        json!({
            "type": "object",
            "properties": {
                "document": {
                    "type": "string",
                    "description": "StateMachineDocument JSON text"
                },
                "parameters": {
                    "type": "object",
                    "description": "Parameter name -> {type: float|bool|int, value: number|bool}",
                    "additionalProperties": {
                        "type": "object",
                        "properties": {
                            "type": {"type": "string", "enum": ["float", "bool", "int"]},
                            "value": {"type": ["number", "boolean", "integer"]}
                        },
                        "required": ["type", "value"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["document"],
            "additionalProperties": false
        }),
    )
    .with_annotations(ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    })];
    defs.push(ToolDef::new(
        "animation_state_machine_layout",
        "Assign stable editor graph positions to states that have none and return the updated document JSON.",
        json!({
            "type": "object",
            "properties": {
                "document": {
                    "type": "string",
                    "description": "StateMachineDocument JSON text"
                },
                "mode": {"type": "string", "enum": ["grid", "layered"]}
            },
            "required": ["document"],
            "additionalProperties": false
        }),
    )
    .with_annotations(ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    }));
    defs.push(ToolDef::new(
        "animation_state_machine_save",
        "Validate and atomically save an authored JSON state machine into the open project.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "document": {"type": "string"},
                "parameters": {"type": "object"}
            },
            "required": ["path", "document"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_set_position",
        "Set one state's editor position in a saved state-machine asset and atomically persist it.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "state": {"type": "string"},
                "x": {"type": "number"},
                "y": {"type": "number"}
            },
            "required": ["path", "state", "x", "y"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_add_state",
        "Add one state to a saved state-machine asset, auto-place it, validate and persist atomically.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "name": {"type": "string"},
                "node": {"type": "integer", "minimum": 0, "maximum": 65535}
            },
            "required": ["path", "name", "node"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_add_transition",
        "Append one authored transition to a saved state-machine asset, validate and persist atomically.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "transition": {"type": "object"}
            },
            "required": ["path", "transition"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_remove_state",
        "Remove an unreferenced state from a saved state-machine asset and persist atomically.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "state": {"type": "string"}
            },
            "required": ["path", "state"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_set_entry",
        "Set the entry state by name in a saved state-machine asset and persist atomically.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "state": {"type": "string"}
            },
            "required": ["path", "state"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_remove_transition",
        "Remove a transition by zero-based index from a saved state-machine asset.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "index": {"type": "integer", "minimum": 0}
            },
            "required": ["path", "index"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_rename_state",
        "Rename a state in a saved state-machine asset while keeping transition indices valid.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "state": {"type": "string"},
                "name": {"type": "string"}
            },
            "required": ["path", "state", "name"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_update_transition",
        "Replace a transition by zero-based index and persist the validated state-machine asset.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "index": {"type": "integer", "minimum": 0},
                "transition": {"type": "object"}
            },
            "required": ["path", "index", "transition"],
            "additionalProperties": false
        }),
    ));
    defs.push(ToolDef::new(
        "animation_state_machine_graph_svg",
        "Render a saved state-machine graph (states, positions and directed transitions) as SVG for preview.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "out": {"type": "string"}
            },
            "required": ["path"],
            "additionalProperties": false
        }),
    )
    .with_annotations(ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    }));
    defs.push(ToolDef::new(
        "animation_state_machine_load",
        "Load and validate a state-machine JSON asset from the open project.",
        json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "parameters": {"type": "object"}
            },
            "required": ["path"],
            "additionalProperties": false
        }),
    ));
    defs
}

pub(crate) fn run(arguments: &Value) -> Result<ToolOutcome, String> {
    let (text, summary) = validate(arguments)?;
    let mut structured = summary;
    structured["json_bytes"] = json!(text.len());
    Ok(ToolOutcome::ok(structured))
}

pub(crate) fn layout(arguments: &Value) -> Result<ToolOutcome, String> {
    let text = arguments
        .get("document")
        .and_then(Value::as_str)
        .ok_or("document is required")?;
    if text.len() > motion_file::LIMIT {
        return Err("state machine document exceeds 256 KiB".into());
    }
    let mut document = StateMachineDocument::from_json(text).map_err(|error| error.to_string())?;
    let mode = arguments
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("grid");
    let changed = if mode == "layered" {
        document.auto_layout_layered()
    } else if mode == "grid" {
        document.auto_layout()
    } else {
        return Err("layout mode must be grid or layered".into());
    };
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    let states: Vec<_> = document
        .states
        .iter()
        .map(|state| {
            json!({
                "name": state.name,
                "node": state.node,
                "position": state.position
            })
        })
        .collect();
    Ok(ToolOutcome::ok(json!({
        "valid": true,
        "changed": changed,
        "states": states,
        "document": updated
    })))
}

fn validate(arguments: &Value) -> Result<(String, Value), String> {
    let text = arguments
        .get("document")
        .and_then(Value::as_str)
        .ok_or("document is required")?
        .to_owned();
    if text.len() > motion_file::LIMIT {
        return Err("state machine document exceeds 256 KiB".into());
    }
    let parameters = parse_parameters(arguments.get("parameters"))?;
    let document = StateMachineDocument::from_json(&text).map_err(|error| error.to_string())?;
    let compiled = document
        .compile(&parameters)
        .map_err(|error| error.to_string())?;
    let states: Vec<_> = compiled
        .states
        .iter()
        .map(|(name, node)| json!({"name": name.as_ref(), "node": node.0}))
        .collect();
    let summary = json!({
        "valid": true,
        "states": states,
        "transition_count": compiled.transitions.len(),
        "entry": compiled.entry.map(|entry| entry.0),
        "parameter_count": parameters.len()
    });
    Ok((text, summary))
}

fn machine_file(root: &std::path::Path, arguments: &Value) -> Result<MachineFile, String> {
    MachineFile::open(
        root,
        arguments
            .get("path")
            .and_then(Value::as_str)
            .ok_or("path is required")?,
    )
}

pub(crate) fn save(arguments: &Value, root: &std::path::Path) -> Result<ToolOutcome, String> {
    let (text, summary) = validate(arguments)?;
    let mut file = machine_file(root, arguments)?;
    file.save(text)?;
    let mut structured = summary;
    structured["saved"] = json!(true);
    structured["path"] = json!(file.name());
    Ok(ToolOutcome::ok(structured))
}

pub(crate) fn load(arguments: &Value, root: &std::path::Path) -> Result<ToolOutcome, String> {
    let file = machine_file(root, arguments)?;
    let text = file.text().ok_or("State machine file missing")?;
    let mut with_document = arguments.clone();
    with_document["document"] = json!(text);
    let (_, summary) = validate(&with_document)?;
    let mut structured = summary;
    structured["loaded"] = json!(true);
    structured["path"] = json!(file.name());
    Ok(ToolOutcome::ok(structured))
}

pub(crate) fn set_position(
    arguments: &Value,
    root: &std::path::Path,
) -> Result<ToolOutcome, String> {
    let mut file = machine_file(root, arguments)?;
    let state = arguments
        .get("state")
        .and_then(Value::as_str)
        .ok_or("state is required")?;
    let x = arguments
        .get("x")
        .and_then(Value::as_f64)
        .ok_or("x is required")? as f32;
    let y = arguments
        .get("y")
        .and_then(Value::as_f64)
        .ok_or("y is required")? as f32;
    if !x.is_finite() || !y.is_finite() || x.abs() > 1_000_000.0 || y.abs() > 1_000_000.0 {
        return Err("invalid state position".into());
    }
    let mut document = file.document()?;
    let Some(saved) = document.states.iter_mut().find(|saved| saved.name == state) else {
        return Err("state not found".into());
    };
    saved.position = Some([x, y]);
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    file.save(updated)?;
    Ok(ToolOutcome::ok(json!({
        "saved": true,
        "state": state,
        "position": [x, y],
        "path": file.name()
    })))
}

pub(crate) fn add_state(arguments: &Value, root: &std::path::Path) -> Result<ToolOutcome, String> {
    let mut file = machine_file(root, arguments)?;
    let name = arguments
        .get("name")
        .and_then(Value::as_str)
        .ok_or("name is required")?;
    let node = u16::try_from(
        arguments
            .get("node")
            .and_then(Value::as_u64)
            .ok_or("node is required")?,
    )
    .map_err(|_| "node is out of range")?;
    let mut document = file.document()?;
    if document.states.len() >= 64 {
        return Err("state count exceeds 64".into());
    }
    document.states.push(voxy_animation::StateDocument {
        name: name.to_owned(),
        node,
        position: None,
    });
    document.auto_layout();
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    file.save(updated)?;
    Ok(ToolOutcome::ok(json!({
        "saved": true,
        "state": name,
        "node": node,
        "state_count": document.states.len(),
        "path": file.name()
    })))
}

pub(crate) fn add_transition(
    arguments: &Value,
    root: &std::path::Path,
) -> Result<ToolOutcome, String> {
    let mut file = machine_file(root, arguments)?;
    let transition: voxy_animation::TransitionDocument = serde_json::from_value(
        arguments
            .get("transition")
            .cloned()
            .ok_or("transition is required")?,
    )
    .map_err(|error| error.to_string())?;
    let mut document = file.document()?;
    if document.transitions.len() >= 256 {
        return Err("transition count exceeds 256".into());
    }
    document.transitions.push(transition);
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    file.save(updated)?;
    Ok(ToolOutcome::ok(json!({
        "saved": true,
        "transition_count": document.transitions.len(),
        "path": file.name()
    })))
}

pub(crate) fn remove_state(
    arguments: &Value,
    root: &std::path::Path,
) -> Result<ToolOutcome, String> {
    edit_document(arguments, root, |document, state| {
        let index = document
            .states
            .iter()
            .position(|saved| saved.name == state)
            .ok_or("state not found")?;
        motion_file::remove_unlinked(document, index)?;
        Ok(json!({"removed": state}))
    })
}

pub(crate) fn set_entry(arguments: &Value, root: &std::path::Path) -> Result<ToolOutcome, String> {
    edit_document(arguments, root, |document, state| {
        let index = document
            .states
            .iter()
            .position(|saved| saved.name == state)
            .ok_or("state not found")?;
        document.entry = Some(index);
        Ok(json!({"entry": state}))
    })
}

pub(crate) fn update_transition(
    arguments: &Value,
    root: &std::path::Path,
) -> Result<ToolOutcome, String> {
    let mut file = machine_file(root, arguments)?;
    let index = usize::try_from(
        arguments
            .get("index")
            .and_then(Value::as_u64)
            .ok_or("index is required")?,
    )
    .map_err(|_| "index is out of range")?;
    let transition: voxy_animation::TransitionDocument = serde_json::from_value(
        arguments
            .get("transition")
            .cloned()
            .ok_or("transition is required")?,
    )
    .map_err(|error| error.to_string())?;
    let mut document = file.document()?;
    let Some(saved) = document.transitions.get_mut(index) else {
        return Err("transition index is out of range".into());
    };
    *saved = transition;
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    file.save(updated)?;
    Ok(ToolOutcome::ok(json!({
        "saved": true,
        "index": index,
        "transition_count": document.transitions.len(),
        "path": file.name()
    })))
}

pub(crate) fn remove_transition(
    arguments: &Value,
    root: &std::path::Path,
) -> Result<ToolOutcome, String> {
    let mut file = machine_file(root, arguments)?;
    let index = usize::try_from(
        arguments
            .get("index")
            .and_then(Value::as_u64)
            .ok_or("index is required")?,
    )
    .map_err(|_| "index is out of range")?;
    let mut document = file.document()?;
    if index >= document.transitions.len() {
        return Err("transition index is out of range".into());
    }
    document.transitions.remove(index);
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    file.save(updated)?;
    Ok(ToolOutcome::ok(json!({
        "saved": true,
        "removed_index": index,
        "transition_count": document.transitions.len(),
        "path": file.name()
    })))
}

pub(crate) fn rename_state(
    arguments: &Value,
    root: &std::path::Path,
) -> Result<ToolOutcome, String> {
    let name = arguments
        .get("name")
        .and_then(Value::as_str)
        .ok_or("name is required")?;
    edit_document(arguments, root, |document, state| {
        let index = document
            .states
            .iter()
            .position(|saved| saved.name == state)
            .ok_or("state not found")?;
        if document.states.iter().any(|saved| saved.name == name) {
            return Err("state name already exists".into());
        }
        name.clone_into(&mut document.states[index].name);
        Ok(json!({"renamed": state, "name": name}))
    })
}

fn edit_document(
    arguments: &Value,
    root: &std::path::Path,
    edit: impl FnOnce(&mut StateMachineDocument, &str) -> Result<Value, String>,
) -> Result<ToolOutcome, String> {
    let mut file = machine_file(root, arguments)?;
    let state = arguments
        .get("state")
        .and_then(Value::as_str)
        .ok_or("state is required")?;
    let mut document = file.document()?;
    let mut summary = edit(&mut document, state)?;
    document.validate().map_err(|error| error.to_string())?;
    let updated = document.to_json().map_err(|error| error.to_string())?;
    file.save(updated)?;
    summary["saved"] = json!(true);
    summary["path"] = json!(file.name());
    Ok(ToolOutcome::ok(summary))
}

#[expect(
    clippy::too_many_lines,
    reason = "SVG graph preview is one deterministic serializer"
)]
pub(crate) fn graph_svg(arguments: &Value, root: &std::path::Path) -> Result<ToolOutcome, String> {
    let file = machine_file(root, arguments)?;
    let mut document = file.document()?;
    document.auto_layout();
    document.validate().map_err(|error| error.to_string())?;
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for state in &document.states {
        let [x, y] = state.position.unwrap_or([0.0; 2]);
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + 180.0);
        max_y = max_y.max(y + 64.0);
    }
    let width = (max_x - min_x + 40.0).max(220.0);
    let height = (max_y - min_y + 40.0).max(120.0);
    let offset_x = 20.0 - min_x;
    let offset_y = 20.0 - min_y;
    use std::fmt::Write as _;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"#11151c\"/><defs><marker id=\"arrow\" markerWidth=\"8\" markerHeight=\"8\" refX=\"6\" refY=\"3\" orient=\"auto\"><path d=\"M0,0 L6,3 L0,6 z\" fill=\"#8fa1b3\"/></marker></defs>"
    );
    for transition in &document.transitions {
        let Some(from_index) = transition.from else {
            continue;
        };
        let (Some(from), Some(to)) = (
            document.states.get(from_index),
            document.states.get(transition.to),
        ) else {
            continue;
        };
        let [fx, fy] = from.position.unwrap_or([0.0; 2]);
        let [tx, ty] = to.position.unwrap_or([0.0; 2]);
        let from_x = fx + offset_x + 90.0;
        let from_y = fy + offset_y + 32.0;
        let to_x = tx + offset_x + 90.0;
        let to_y = ty + offset_y + 32.0;
        let _ = write!(
            svg,
            "<line x1=\"{from_x:.1}\" y1=\"{from_y:.1}\" x2=\"{to_x:.1}\" y2=\"{to_y:.1}\" stroke=\"#8fa1b3\" stroke-width=\"2\" marker-end=\"url(#arrow)\"/>"
        );
        let label = format!("{:?}", transition.condition);
        let _ = write!(
            svg,
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#aab6c2\" font-family=\"monospace\" font-size=\"11\">{}</text>",
            (from_x + to_x) * 0.5 + 4.0,
            (from_y + to_y) * 0.5 - 4.0,
            xml_escape(&label)
        );
    }
    for state in &document.states {
        let [x, y] = state.position.unwrap_or([0.0; 2]);
        let x = x + offset_x;
        let y = y + offset_y;
        let entry = document.entry.and_then(|index| document.states.get(index));
        let stroke = if entry.is_some_and(|entry| entry.name == state.name) {
            "#e0b24c"
        } else {
            "#4f7cac"
        };
        let _ = write!(
            svg,
            "<g><rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"180\" height=\"64\" rx=\"10\" fill=\"#1e2936\" stroke=\"{stroke}\" stroke-width=\"2\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"#f2f5f8\" font-family=\"sans-serif\" font-size=\"18\">{}</text></g>",
            x + 16.0,
            y + 38.0,
            xml_escape(&state.name)
        );
    }
    svg.push_str("</svg>");
    if svg.len() > 512 * 1024 {
        return Err("state-machine SVG exceeds 512 KiB".into());
    }
    let states: Vec<_> = document
        .states
        .iter()
        .map(|state| {
            json!({
                "name": state.name,
                "node": state.node,
                "position": state.position
            })
        })
        .collect();
    let transitions: Vec<_> = document
        .transitions
        .iter()
        .map(|transition| {
            json!({
                "from": transition
                    .from
                    .and_then(|from| document.states.get(from))
                    .map(|state| state.name.as_str()),
                "to": document
                    .states
                    .get(transition.to)
                    .map_or("", |state| state.name.as_str()),
                "condition": format!("{:?}", transition.condition),
                "duration": transition.duration
            })
        })
        .collect();
    let mut structured = json!({
        "svg": svg,
        "states": states,
        "transitions": transitions,
        "state_count": document.states.len(),
        "transition_count": document.transitions.len(),
        "path": file.name()
    });
    if let Some(out) = arguments.get("out").and_then(Value::as_str) {
        motion_file::export_svg(
            root,
            out,
            structured["svg"].as_str().ok_or("Missing preview")?,
        )?;
        structured["out"] = json!(out);
    }
    Ok(ToolOutcome::ok(structured))
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn parse_parameters(value: Option<&Value>) -> Result<Vec<(Arc<str>, ParamValue)>, String> {
    let Some(object) = value else {
        return Ok(Vec::new());
    };
    let Some(object) = object.as_object() else {
        return Err("parameters must be an object".into());
    };
    if object.len() > 128 {
        return Err("parameter count exceeds 128".into());
    }
    let mut parameters = Vec::with_capacity(object.len());
    for (name, descriptor) in object {
        if name.is_empty() || name.len() > 128 {
            return Err("parameter name bounds".into());
        }
        let kind = descriptor
            .get("type")
            .and_then(Value::as_str)
            .ok_or("parameter type is required")?;
        let value = descriptor
            .get("value")
            .ok_or("parameter value is required")?;
        let parameter = match kind {
            "float" => {
                ParamValue::Float(value.as_f64().ok_or("float parameter requires a number")? as f32)
            }
            "bool" => ParamValue::Bool(value.as_bool().ok_or("bool parameter requires a boolean")?),
            "int" => ParamValue::Int(
                i32::try_from(value.as_i64().ok_or("int parameter requires an integer")?)
                    .map_err(|_| "int parameter out of range")?,
            ),
            _ => return Err("parameter type must be float, bool or int".into()),
        };
        parameters.push((Arc::<str>::from(name.as_str()), parameter));
    }
    Ok(parameters)
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn saves_and_loads_state_machine_assets() {
        let root = std::env::temp_dir().join(format!(
            "voxy-vxsm-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        std::fs::create_dir_all(&root).unwrap();
        let document = r#"{
            "states": [{"name":"idle","node":0},{"name":"run","node":1}],
            "transitions": [{
                "from":0,"to":1,
                "condition":{"type":"float_gt","param":"speed","value":1.0}
            }],
            "entry":0
        }"#;
        let arguments = json!({
            "path": "animations/player.vxsm.json",
            "document": document,
            "parameters": {"speed": {"type":"float","value":0.0}}
        });
        let saved = save(&arguments, &root).unwrap();
        assert_eq!(saved.structured["saved"], true);
        let loaded = load(
            &json!({
                "path": "animations/player.vxsm.json",
                "parameters": {"speed": {"type":"float","value":0.0}}
            }),
            &root,
        )
        .unwrap();
        assert_eq!(loaded.structured["loaded"], true);
        assert_eq!(loaded.structured["transition_count"], 1);
        assert!(load(&json!({"path": "../escape.json"}), &root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validates_authored_state_machine_with_named_parameters() {
        let document = r#"{
            "states": [{"name":"idle","node":0},{"name":"run","node":1}],
            "transitions": [{
                "from":0,"to":1,
                "condition":{"type":"float_gt","param":"speed","value":1.0},
                "duration":0.2
            }],
            "entry":0
        }"#;
        let outcome = run(&json!({
            "document": document,
            "parameters": {"speed": {"type":"float","value":0.0}}
        }))
        .unwrap();
        assert_eq!(outcome.structured["valid"], true);
        assert_eq!(outcome.structured["transition_count"], 1);
        assert_eq!(outcome.structured["states"][1]["name"], "run");
        assert!(run(&json!({"document": document})).is_err());
        assert!(
            run(&json!({
                "document": document,
                "parameters": {"speed": {"type":"bool","value":true}}
            }))
            .is_err()
        );
        assert!(run(&json!({"document":"{}"})).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_tool_supports_layered_mode() {
        let document = json!({
            "states": [
                {"name": "idle", "node": 0},
                {"name": "run", "node": 1}
            ],
            "transitions": [
                {"from": 0, "to": 1, "condition": {"type": "always"}}
            ],
            "entry": 0
        })
        .to_string();
        let outcome = layout(&json!({"document": document, "mode": "layered"})).unwrap();
        assert_eq!(
            outcome.structured["states"][1]["position"],
            json!([280.0, 40.0])
        );
        assert!(layout(&json!({"document": "{}", "mode": "bad"})).is_err());
    }

    #[test]
    fn layout_tool_assigns_editor_positions() {
        let document = json!({
            "states": [
                {"name": "idle", "node": 0},
                {"name": "run", "node": 1}
            ]
        })
        .to_string();
        let outcome = layout(&json!({"document": document})).unwrap();
        assert_eq!(outcome.structured["changed"], true);
        assert_eq!(
            outcome.structured["states"][1]["position"],
            json!([260.0, 40.0])
        );
        let updated = outcome.structured["document"].as_str().unwrap();
        assert!(updated.contains("\"position\""));
    }
    #[test]
    fn set_position_persists_editor_layout_atomically() {
        let root = std::env::temp_dir().join(format!(
            "voxy-vxsm-pos-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        let path = root.join("animations").join("player.vxsm.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"states":[{"name":"idle","node":0},{"name":"run","node":1}]}"#,
        )
        .unwrap();
        let outcome = set_position(
            &json!({
                "path": "animations/player.vxsm.json",
                "state": "run",
                "x": 320.0,
                "y": 50.0
            }),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["saved"], true);
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.states[1].position, Some([320.0, 50.0]));
        assert!(
            set_position(
                &json!({
                    "path": "animations/player.vxsm.json",
                    "state": "missing",
                    "x": 0.0,
                    "y": 0.0
                }),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn add_state_validates_uniqueness_and_persists_layout() {
        let root = std::env::temp_dir().join(format!(
            "voxy-vxsm-add-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        let path = root.join("animations").join("player.vxsm.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"states":[{"name":"idle","node":0},{"name":"run","node":1}]}"#,
        )
        .unwrap();
        let outcome = add_state(
            &json!({
                "path": "animations/player.vxsm.json",
                "name": "jump",
                "node": 2
            }),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["state_count"], 3);
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.states[2].name, "jump");
        assert!(saved.states[2].position.is_some());
        assert!(
            add_state(
                &json!({
                    "path": "animations/player.vxsm.json",
                    "name": "jump",
                    "node": 3
                }),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn add_transition_validates_and_persists() {
        let root = std::env::temp_dir().join(format!(
            "voxy-vxsm-transition-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        let path = root.join("animations").join("player.vxsm.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"states":[{"name":"idle","node":0},{"name":"run","node":1}]}"#,
        )
        .unwrap();
        let outcome = add_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "transition": {
                    "from": 0,
                    "to": 1,
                    "condition": {"type": "always"},
                    "duration": 0.2
                }
            }),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["transition_count"], 1);
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.transitions[0].to, 1);
        assert!(
            add_transition(
                &json!({
                    "path": "animations/player.vxsm.json",
                    "transition": {
                        "from": 0,
                        "to": 5,
                        "condition": {"type": "always"}
                    }
                }),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    fn temp_document(prefix: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "voxy-vxsm-{prefix}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        let path = root.join("animations").join("player.vxsm.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"states":[{"name":"idle","node":0},{"name":"run","node":1}]}"#,
        )
        .unwrap();
        (root, path)
    }

    #[test]
    fn remove_state_rejects_referenced_states_and_persists() {
        let (root, path) = temp_document("remove");
        set_entry(
            &json!({"path": "animations/player.vxsm.json", "state": "run"}),
            &root,
        )
        .unwrap();
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.entry, Some(1));
        add_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "transition": {"from": 0, "to": 1, "condition": {"type": "always"}}
            }),
            &root,
        )
        .unwrap();
        assert!(
            remove_state(
                &json!({"path": "animations/player.vxsm.json", "state": "run"}),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn set_entry_selects_an_existing_state() {
        let (root, path) = temp_document("entry");
        let outcome = set_entry(
            &json!({"path": "animations/player.vxsm.json", "state": "run"}),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["entry"], "run");
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.entry, Some(1));
        assert!(
            set_entry(
                &json!({"path": "animations/player.vxsm.json", "state": "missing"}),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn remove_transition_bounds_and_persists() {
        let (root, path) = temp_document("removetransition");
        add_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "transition": {"from": 0, "to": 1, "condition": {"type": "always"}}
            }),
            &root,
        )
        .unwrap();
        let outcome = remove_transition(
            &json!({"path": "animations/player.vxsm.json", "index": 0}),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["transition_count"], 0);
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.transitions.is_empty());
        assert!(
            remove_transition(
                &json!({"path": "animations/player.vxsm.json", "index": 3}),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_state_updates_name_and_rejects_duplicates() {
        let (root, path) = temp_document("rename");
        let outcome = rename_state(
            &json!({
                "path": "animations/player.vxsm.json",
                "state": "run",
                "name": "sprint"
            }),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["name"], "sprint");
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.states[1].name, "sprint");
        assert!(
            rename_state(
                &json!({
                    "path": "animations/player.vxsm.json",
                    "state": "sprint",
                    "name": "idle"
                }),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn update_transition_replaces_and_validates() {
        let (root, path) = temp_document("updatetransition");
        add_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "transition": {"from": 0, "to": 1, "condition": {"type": "always"}}
            }),
            &root,
        )
        .unwrap();
        let outcome = update_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "index": 0,
                "transition": {
                    "from": 0,
                    "to": 1,
                    "condition": {"type": "bool", "param": "ready", "value": true},
                    "duration": 0.4
                }
            }),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["transition_count"], 1);
        let saved =
            StateMachineDocument::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.transitions[0].duration, 0.4);
        assert!(
            update_transition(
                &json!({
                    "path": "animations/player.vxsm.json",
                    "index": 4,
                    "transition": {"from": 0, "to": 1, "condition": {"type": "always"}}
                }),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn graph_svg_renders_states_and_transitions() {
        let (root, _) = temp_document("svg");
        add_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "transition": {"from": 0, "to": 1, "condition": {"type": "always"}}
            }),
            &root,
        )
        .unwrap();
        let outcome = graph_svg(&json!({"path": "animations/player.vxsm.json"}), &root).unwrap();
        let svg = outcome.structured["svg"].as_str().unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("idle"));
        assert!(svg.contains("run"));
        assert!(svg.contains("<line"));
        assert!(svg.contains("viewBox"));
        assert_eq!(outcome.structured["transition_count"], 1);
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn graph_svg_can_be_written_to_the_project() {
        let (root, _) = temp_document("svgout");
        let outcome = graph_svg(
            &json!({
                "path": "animations/player.vxsm.json",
                "out": "previews/graph.svg"
            }),
            &root,
        )
        .unwrap();
        assert_eq!(outcome.structured["out"], "previews/graph.svg");
        let written = std::fs::read_to_string(root.join("previews/graph.svg")).unwrap();
        assert!(written.starts_with("<svg"));
        assert!(written.contains("idle"));
        assert!(
            graph_svg(
                &json!({
                    "path": "animations/player.vxsm.json",
                    "out": "../escape.svg"
                }),
                &root
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn graph_svg_marks_entry_and_condition_labels() {
        let (root, _) = temp_document("svglabel");
        set_entry(
            &json!({"path": "animations/player.vxsm.json", "state": "run"}),
            &root,
        )
        .unwrap();
        add_transition(
            &json!({
                "path": "animations/player.vxsm.json",
                "transition": {"from": 0, "to": 1, "condition": {"type": "always"}}
            }),
            &root,
        )
        .unwrap();
        let outcome = graph_svg(&json!({"path": "animations/player.vxsm.json"}), &root).unwrap();
        let svg = outcome.structured["svg"].as_str().unwrap();
        assert!(svg.contains("#e0b24c"));
        assert!(svg.contains("Always"));
        assert_eq!(outcome.structured["states"][1]["name"], "run");
        assert!(outcome.structured["states"][1]["position"].is_array());
        assert_eq!(outcome.structured["transitions"][0]["from"], "idle");
        assert_eq!(outcome.structured["transitions"][0]["to"], "run");
        assert!(
            outcome.structured["transitions"][0]["condition"]
                .as_str()
                .unwrap()
                .contains("Always")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
