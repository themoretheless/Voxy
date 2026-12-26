//! Code Mode renders the same response descriptions in its TypeScript SDK.
//! Include inactive nodes, absent placements, and reports without a display clock.
use super::*;
use voxy_mcp::ToolDef;

fn maybe(schema: Value) -> Value {
    json!({"anyOf":[schema,{"type":"null"}]})
}

fn node_schema(editor: bool) -> Value {
    let text = json!({"type":"string"});
    let number = json!({"type":"number"});
    let yes = json!({"type":"boolean"});
    let point = super::schema::numbers(2);
    let rect = super::schema::numbers(4);
    let mut fields = json!({
        "id":text,"name":text,"parent":maybe(text.clone()),"role":maybe(text.clone()),
        "active":yes,"enabled":yes,"visible":yes,"acceptsPress":yes,"action":maybe(text.clone()),
        "rect":rect,"clip":maybe(rect.clone()),"layer":number,"centerTarget":maybe(text.clone()),
        "clickPoint":maybe(point),"exposedFraction":number,"focused":yes,
        "label":text,"description":text,"selected":maybe(yes.clone()),"hiddenReason":text,
        "value":maybe(number.clone()),"checked":maybe(yes.clone()),
        "textCursorByte":maybe(number.clone()),"selectionBytes":maybe(super::schema::numbers(2)),
        "textMetrics":maybe(json!({"type":"object","properties":{
            "glyphs":number,"partlyClipped":number,"fullyClipped":number,"visibleBounds":maybe(rect.clone()),"editable":yes
        }})),
        "issues":{"type":"array","items":text}
    });
    if editor {
        fields.as_object_mut().unwrap().extend(json!({
            "physicalRect":rect,"caption":maybe(text.clone()),"objectId":maybe(text.clone()),
            "hovered":yes,"canInvoke":yes,"value":{"type":["string","null","number"]},
            "text":{"type":["object","string","null"]},"baseline":super::schema::numbers(2),
            "width":number,"maxWidth":number,"clipped":yes,"ellipsis":yes,"fallbackCharacters":text,
        }).as_object().unwrap().clone());
    }
    json!({"type":"object","required":["id"],"properties":fields})
}

fn report(editor: bool, play: bool) -> Value {
    let text = json!({"type":"string"});
    let n = json!({"type":"integer"});
    let yes = json!({"type":"boolean"});
    let mut fields = json!({
        "source":text,"revision":n, "scenePath":maybe(text.clone()),"activeScenePath":maybe(text.clone()),
        "offset":n,"nextOffset":maybe(n.clone()),"total":n,
        "nodes":{"type":"array","items":node_schema(editor)},
        "layoutId":text,"viewport":super::schema::numbers(2),"coordinates":text,
        "pointerHeld":yes,"focusedId":maybe(text.clone()),"textMeasured":yes,
        "hit":maybe(json!({"type":"object","properties":{"id":text,"acceptsPress":yes,
            "point":super::schema::numbers(2),"scrollbar":yes}}))
    });
    let mut required = vec!["source", "revision"];
    if editor {
        required.extend(["surface", "ready", "frames", "playing", "windowPx", "scale"]);
        fields.as_object_mut().unwrap().extend(json!({
            "surface":text,"ready":yes,"visible":yes,"revision":text,"frames":n,
            "scale":{"type":"number"},"windowPx":super::schema::numbers(2),"hudPx":super::schema::numbers(4),
            "playing":yes,"paused":yes,"simulationTicks":n,"editorMode":text,
            "hitId":maybe(text.clone()),"selectedId":maybe(text.clone()),"hoveredId":maybe(text.clone()),
            "draft":maybe(json!({"type":"object","properties":{"index":n,"field":maybe(text.clone()),"text":text,
                "caretByte":maybe(n.clone()),"selectionBytes":maybe(super::schema::numbers(2)),"editable":yes}})),
            "profiler":{"type":"object","properties":{"presentation":{"type":"object","properties":{
                "displayClock":yes,"displayFpsX10":maybe(n.clone()),"displayP99Us":maybe(n.clone()),
                "submittedFpsX10":maybe(n.clone()),"submissionP99Us":maybe(n.clone()),"intervals":n
            }}}},
            "frameAttribution":{"type":"object","properties":{"dominantDomain":text,"p99":{"type":"object"}}}
        }).as_object().unwrap().clone());
    } else {
        required.extend([
            "layoutId",
            "nodes",
            "offset",
            "nextOffset",
            "total",
            "viewport",
        ]);
        if play {
            fields["fixedTicks"] = n;
            required.push("fixedTicks");
        } else {
            fields["dirty"] = yes;
            required.push("dirty");
        }
    }
    json!({"type":"object","properties":fields,"required":required})
}

pub(super) fn attach(tool: ToolDef) -> ToolDef {
    let n = json!({"type":"integer"});
    let s = json!({"type":"string"});
    let b = json!({"type":"boolean"});
    let schema = match tool.name.as_str() {
        "scene_ui_inspect" => report(false, false),
        "play_ui_inspect" => report(false, true),
        "editor_ui_inspect" => report(true, false),
        "scene_ui_edit" => {
            json!({"type":"object","required":["revision","dirty","sceneHash","nodeIds"],
            "properties":{"revision":n,"dirty":b,"sceneHash":s,"nodeIds":{"type":"array","items":s}}})
        }
        "play_ui_click" => {
            json!({"type":"object","required":["revision","clicked","point","fixedTicks","viewport"],
            "properties":{"revision":n,"clicked":s,"point":super::schema::numbers(2),"fixedTicks":n,
                "viewport":super::schema::numbers(2),"activeScenePath":maybe(s.clone())}})
        }
        "editor_ui_action" => {
            json!({"type":"object","required":["frames","playing","simulationTicks","ok","data"],
            "properties":{"frames":n,"playing":b,"simulationTicks":n,"ok":b,"requestId":s,
              "data":{"type":"object","properties":{"applied":b,"selectedId":maybe(s.clone())}}}})
        }
        _ => unreachable!("missing UI output schema"),
    };
    tool.with_output_schema(schema)
}
