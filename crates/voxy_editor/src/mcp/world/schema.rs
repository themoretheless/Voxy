use serde_json::{Value, json};
use voxy_mcp::{ToolAnnotations, ToolDef};
use voxy_runtime::{MAX_BOOTSTRAP_RADIUS, terrain_session::MAX_CENTER};

fn coords(n: usize) -> Value {
    json!({"type":"array","minItems":n,"maxItems":n,"items":{"type":"integer"}})
}

fn summary() -> Value {
    let n = json!({"type":"integer"});
    json!({"type":"object","required":["revision","dirty","file","seed","radius","center","commits",
        "editedChunks","residentChunks","residentVoxels","visibleChunks","quads","lightBytes"],
        "properties":{"revision":{"type":"string"},"dirty":{"type":"boolean"},"file":{"type":["string","null"]},
            "seed":n,"radius":n,"center":coords(2),"commits":n,"editedChunks":n,
            "residentChunks":n,"residentVoxels":n,"visibleChunks":n,"quads":n,"lightBytes":n}})
}

fn report() -> Value {
    let mut result = summary();
    let n = json!({"type":"integer"});
    let cells = json!({"type":"array","items":{"type":"object","required":["pos","block","sky","light","chunkRevision"],
        "properties":{"pos":coords(3),"block":{"type":"string"},"sky":n,"light":n,"chunkRevision":n}}});
    let columns = json!({"type":"array","items":{"type":"object","required":["column","ray","contact","feetY","ticks","sameBlock"],
        "properties":{"column":coords(2),"ray":coords(3),"contact":coords(3),"feetY":{"type":"number"},"ticks":n,
            "sameBlock":{"type":"boolean"}}}});
    result["properties"]["cells"] = cells;
    result["properties"]["columns"] = columns;
    result["properties"]["verifiedChunks"] = n;
    result["properties"]["geometryLightHash"] = json!({"type":"string"});
    result["required"]
        .as_array_mut()
        .unwrap()
        .extend([json!("cells"), json!("columns")]);
    result
}

fn tool(
    name: &str,
    description: &str,
    properties: Value,
    required: &[&str],
    out: Value,
) -> ToolDef {
    let read = matches!(name, "world_inspect" | "world_profile");
    ToolDef::new(
        name,
        description,
        json!({"type":"object","properties":properties,
        "required":required,"additionalProperties":false}),
    )
    .with_annotations(ToolAnnotations {
        read_only_hint: Some(read),
        idempotent_hint: Some(read),
        destructive_hint: Some(name == "world_close"),
        open_world_hint: Some(false),
    })
    .with_output_schema(out)
}

fn change(fields: &[&str]) -> Value {
    let mut out = summary();
    let props: serde_json::Map<_, _> = fields
        .iter()
        .map(|&name| (name.to_owned(), json!({"type":"integer"})))
        .collect();
    out["properties"]["change"] = json!({"type":"object","required":fields,"properties":props});
    out["required"]
        .as_array_mut()
        .unwrap()
        .push(json!("change"));
    out
}

fn profile() -> ToolDef {
    let mut out = summary();
    let n = json!({"type":"number"});
    let b = json!({"type":"boolean"});
    let s = json!({"type":"string"});
    let metrics = json!({"anyOf":[{"type":"null"},{"type":"object","required":["count","p50","p95","p99","max","over833"],
        "properties":{"count":n,"p50":n,"p95":n,"p99":n,"max":n,"over833":n}}]});
    out["properties"]["profile"] = json!({"type":"object","required":["frames","warmup","adapter","backend","viewport","displayClock","presented","presentedFps","gpuComplete","voxelGpuMs","submitAndWaitMs","geometryLightHash"],
      "properties":{"adapter":s,"backend":s,"deviceType":s,"frames":n,"warmup":n,"viewport":coords(2),"displayClock":b,"serial":b,
      "presented":n,"presentedFps":{"type":"null"},"gpuComplete":b,"initializationMs":n,"uploadCpuMs":n,
      "uploadBytes":n,"chunkBufferBytes":n,"voxelGpuMs":metrics,"submitAndWaitMs":metrics,"geometryLightHash":s}});
    out["required"]
        .as_array_mut()
        .unwrap()
        .push(json!("profile"));
    tool(
        "world_profile",
        "Measure resident voxels on the GPU without opening a window or copying color data. Serial submit and wait. Check gpuComplete before using voxelGpuMs. No display FPS. Maximum viewport 1920x1080.",
        json!({"frames":{"type":"integer","minimum":1,"maximum":3600,"default":120},
              "warmup":{"type":"integer","minimum":0,"maximum":240,"default":30},"viewport":coords(2)}),
        &[],
        out,
    )
}

pub(in crate::mcp) fn tool_defs() -> Vec<ToolDef> {
    let revision = json!({"type":"string"});
    let file = json!({"type":"string","pattern":r"^[A-Za-z0-9_-]{1,80}\.vxt$"});
    let mut center = coords(2);
    center["items"] = json!({"type":"integer","minimum":-MAX_CENTER,"maximum":MAX_CENTER});
    let mut saved = summary();
    saved["properties"]["bytes"] = json!({"type":"integer"});
    saved["properties"]["checksum"] = json!({"type":"string"});
    saved["required"]
        .as_array_mut()
        .unwrap()
        .extend([json!("bytes"), json!("checksum")]);
    vec![
        profile(),
        tool(
            "world_create",
            "Start a separate streaming terrain document in the current project. Radius is in 32-voxel chunks. Seed 19 and radius 8 reproduce the full terrain route. No window or scene changes.",
            json!({"seed":{"type":"integer","minimum":0,"maximum":u32::MAX},"radius":{"type":"integer","minimum":0,"maximum":MAX_BOOTSTRAP_RADIUS}}),
            &["seed", "radius"],
            summary(),
        ),
        tool(
            "world_open",
            "Load a project-root .vxt terrain checkpoint. Close the current terrain first.",
            json!({"file":file}),
            &["file"],
            summary(),
        ),
        tool(
            "world_inspect",
            "Inspect visible XYZ cells, local light and XZ columns. Each column runs a ray and a 60 Hz character drop. Set verify for independent full mesh/light rebuild, fingerprint for a digest only. Does not simulate or advance the document.",
            json!({"cells":{"type":"array","maxItems":128,"items":coords(3)},"columns":{"type":"array","maxItems":16,"items":coords(2)},
                "verify":{"type":"boolean"},"fingerprint":{"type":"boolean"}}),
            &[],
            report(),
        ),
        tool(
            "world_edit",
            "Fill one inclusive XYZ box in the visible area (up to 4096 voxels, 128 edited chunks). Use voxy:air to dig or voxy:stone to build. Publishes collision, mesh and light together.",
            json!({"expected_revision":revision,"min":coords(3),"max":coords(3),"block":{"type":"string"}}),
            &["expected_revision", "min", "max", "block"],
            change(&["commit", "changedChunks", "changedVoxels", "rebuilt"]),
        ),
        tool(
            "world_travel",
            "Stream to a new [chunkX, chunkZ] center. Retains unloaded edits. Change counters count edited evictions and restorations, and reused visible chunks.",
            json!({"expected_revision":revision,"center":center}),
            &["expected_revision", "center"],
            change(&["evicted", "restored", "reused"]),
        ),
        tool(
            "world_save",
            "Save all modified terrain, including evicted chunks, to a NEW .vxt file in the project root. Never overwrites.",
            json!({"expected_revision":revision,"file":file}),
            &["expected_revision", "file"],
            saved,
        ),
        tool(
            "world_close",
            "Close the terrain. Unsaved changes require an explicit discard flag.",
            json!({"expected_revision":revision,"discard":{"type":"boolean","default":false}}),
            &["expected_revision"],
            json!({"type":"object","required":["closed"],"properties":{"closed":{"type":"boolean"}}}),
        ),
    ]
}
