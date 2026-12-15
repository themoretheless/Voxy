use serde_json::{Value, json};
use voxy_mcp::{ToolAnnotations, ToolDef};

fn inspect(name: &str, description: &str, schema: Value) -> ToolDef {
    ToolDef::new(name, description, schema).with_annotations(ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    })
}

pub(super) fn numbers(n: usize) -> Value {
    json!({"type":"array","items":{"type":"number"},"minItems":n,"maxItems":n})
}

fn query() -> Value {
    json!({
        "type":"object","additionalProperties":false,
        "properties":{
            "node_id":{"type":"string","description":"Exact object ID. Hit testing includes other objects even when filtered."},
            "point":numbers(2),
            "offset":{"type":"integer","minimum":0,"maximum":65536},
            "limit":{"type":"integer","minimum":1,"maximum":64,"default":32},
            "measure_text":{"type":"boolean","default":true}
        }
    })
}

fn edit() -> ToolDef {
    let text = json!({"type":"string"});
    let item = json!({"type":"object","required":["node_id"],"additionalProperties":false,
        "properties":{
            "node_id":text,"create":{"type":"string","enum":["label","button","panel"]},
            "name":text,"parent_id":text,
            "origin":numbers(2),"size":numbers(2),
            "layer":{"type":"integer"},"color":numbers(4),"enabled":{"type":"boolean"},
            "label":text,"text_size":{"type":"number"},"text_color":numbers(4),
            "font":text,"action":text,"tooltip":text,
            "align":{"type":"string","enum":["start","center","end"]},
            "vertical":{"type":"string","enum":["top","center","bottom"]}
        }
    });
    ToolDef::new(
        "scene_ui_edit",
        "Create or patch game UI objects as one undoable revision in the active project. Origin and size are fractions relative to the parent. Empty action or tooltip removes it. Use scene_save to persist before play_start.",
        json!({"type":"object","additionalProperties":false,"required":["expected_revision","edits"],
            "properties":{"expected_revision":{"type":"integer","minimum":0},
            "edits":{"type":"array","minItems":1,"maxItems":128,"items":item}}}),
    )
}

pub(in crate::mcp) fn tool_defs() -> Vec<ToolDef> {
    let viewport = json!({"type":"array","items":{"type":"integer","minimum":1,"maximum":16384},"minItems":2,"maxItems":2});
    let layout = json!({"type":"object","additionalProperties":false,
        "properties":{"viewport":viewport,"query":query()}});
    let version = json!({"type":"integer","minimum":0});
    let mut defs = vec![
        inspect(
            "scene_ui_inspect",
            "Inspect game UI including unsaved scene edits without a window. Returns revision, bounds in viewport pixels, hit target, exposedFraction, clickPoint, accessibility, text clipping and nextOffset. Defaults to 1280x720.",
            layout.clone(),
        ),
        edit(),
        inspect(
            "play_ui_inspect",
            "Inspect the running headless Play UI, current text, focus and hit target without changing input, time or viewport. Returns layoutId, revision and fixedTicks for play_ui_click.",
            layout,
        ),
        ToolDef::new(
            "play_ui_click",
            "Click a reachable Play element through both real pointer edges. Copy viewport, layoutId, fixedTicks and revision from play_ui_inspect. Omit point for an exposed location. Use play_step to advance.",
            json!({"type":"object","additionalProperties":false,
                "required":["node_id","expected_layout_id","expected_tick","expected_revision"],
                "properties":{"node_id":{"type":"string"},"expected_layout_id":{"type":"string"},
                "expected_tick":version,"expected_revision":version,"point":numbers(2),"viewport":viewport}
            }),
        ),
    ];
    defs.extend(live_tools());
    defs.into_iter().map(super::output::attach).collect()
}

fn live_tools() -> [ToolDef; 2] {
    let dir = json!({"type":"string","description":"Active editor bridge folder, defaults to the open project."});
    let timeout = json!({"type":"integer","minimum":100,"maximum":15000,"default":3000});
    let text = json!({"type":"string"});
    let action = json!({"type":"object","additionalProperties":false,"required":["kind"],
        "properties":{
            "kind":{"type":"string","enum":["press","replace_draft","commit_draft","cancel_draft","drag","game_click"]},
            "id":text,"text":text,"node_id":text,"expected_layout_id":text,
            "from":numbers(2),"to":numbers(2),"point":numbers(2)
        }
    });
    [
        inspect(
            "editor_ui_inspect",
            "Read the live editor without images or input. Select panels (semantic controls in logical window points), labels (rendered captions), game (HUD-local pixels), or performance. Inspect ready, revision, draft and nextOffset.",
            json!({"type":"object","additionalProperties":false,
            "properties":{"live_dir":dir,"timeout_ms":timeout,"query":query(),
                "surface":{"type":"string","enum":["panels","labels","game","performance"],"default":"panels"}}}),
        ),
        ToolDef::new(
            "editor_ui_action",
            "Operate a live editor revision. press needs a visible canInvoke id. replace_draft needs text. Commit or cancel a draft. drag uses node_id and from/to in logical window points. game_click needs node_id and expected_layout_id from surface game. Inspect again after a presented frame.",
            json!({"type":"object","additionalProperties":false,"required":["expected_revision","operation"],
            "properties":{"live_dir":dir,"timeout_ms":timeout,"expected_revision":text,"operation":action}}),
        ),
    ]
}
