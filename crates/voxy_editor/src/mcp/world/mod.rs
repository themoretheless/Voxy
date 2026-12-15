//! Terrain authoring shares the runtime's transaction, physics and derived data.
//! A terrain document has its own revision. The scene and Play stay untouched.
mod files;
mod profile;
mod schema;

use super::state::{EngineState, ToolOutcome};
pub(super) use schema::tool_defs;
use serde::Deserialize;
use serde_json::{Value, json};
use voxy_runtime::terrain_session::TerrainSession;

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Debug)]
pub(crate) struct Document {
    terrain: TerrainSession,
    id: String,
    serial: u64,
    file: Option<String>,
    dirty: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    seed: u32,
    radius: i32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    file: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    expected_revision: String,
    min: [i64; 3],
    max: [i64; 3],
    block: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Travel {
    expected_revision: String,
    center: [i64; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    expected_revision: String,
    file: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Close {
    expected_revision: String,
    #[serde(default)]
    discard: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
#[derive(Default)]
struct Inspect {
    cells: Vec<[i64; 3]>,
    columns: Vec<[i64; 2]>,
    verify: bool,
    fingerprint: bool,
}

impl Document {
    fn new(terrain: TerrainSession, file: Option<String>) -> ResultOf<Self> {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).map_err(|_| "terrain session could not get a unique ID")?;
        Ok(Self {
            terrain,
            id: format!("{:032x}", u128::from_le_bytes(nonce)),
            serial: 0,
            dirty: file.is_none(),
            file,
        })
    }
    fn revision(&self) -> String {
        format!("{}-{}", self.id, self.serial)
    }
    fn check(&self, expected: &str) -> ResultOf<()> {
        if self.revision() != expected {
            return Err("stale terrain revision, call world_inspect".into());
        }
        if self.serial == u64::MAX {
            return Err("terrain revision overflow".into());
        }
        Ok(())
    }
    fn summary(&self) -> Value {
        let t = &self.terrain;
        let resident = t.world().resident_chunk_positions().count();
        json!({"revision":self.revision(),"dirty":self.dirty,"file":self.file,
            "seed":t.seed(),"radius":t.radius(),"center":t.center(),
            "commits":t.commits(),"editedChunks":t.edited_chunks(),
            "residentChunks":resident,"residentVoxels":resident*32*32*32,
            "visibleChunks":t.chunks().len(),"quads":t.chunks().map(|c|c.mesh.quad_count()).sum::<usize>(),
            "lightBytes":t.chunks().map(|c|c.light.bytes().len()).sum::<usize>()})
    }
    fn updated(&mut self, info: Value) -> Value {
        self.serial += 1;
        self.dirty = true;
        let mut data = self.summary();
        data["change"] = info;
        data
    }
    fn inspect(&self, args: Inspect) -> ResultOf<Value> {
        if args.cells.len() > 128 || args.columns.len() > 16 {
            return Err("at most 128 cells and 16 character probes".into());
        }
        let t = &self.terrain;
        let mut data = self.summary();
        let mut cells = Vec::new();
        for pos in args.cells {
            let c = t.cell(pos)?;
            cells.push(json!({"pos":pos,"block":c.key,"sky":c.sky,"light":c.light,"chunkRevision":c.revision}));
        }
        let mut columns = Vec::new();
        for column in args.columns {
            let g = t.ground(column)?;
            columns.push(
                json!({"column":column,"ray":g.ray,"contact":g.contact,"feetY":g.feet_y,
                "ticks":g.ticks,"sameBlock":g.ray==g.contact}),
            );
        }
        data["cells"] = Value::Array(cells);
        data["columns"] = Value::Array(columns);
        if args.fingerprint || args.verify {
            data["geometryLightHash"] = json!(t.fingerprint());
        }
        if args.verify {
            data["verifiedChunks"] = json!(t.verify()?);
        }
        Ok(data)
    }
}

fn run(
    state: &mut EngineState,
    ctx: &voxy_mcp::RequestContext,
    name: &str,
    value: Value,
) -> ResultOf<Value> {
    let root = state.require_project()?.project.root.clone();
    if matches!(name, "world_create" | "world_open") {
        if state.terrain.is_some() {
            return Err("close the current terrain with world_close first".into());
        }
        let doc = if name == "world_create" {
            let args: Create = serde_json::from_value(value)?;
            Document::new(
                TerrainSession::new(u64::from(args.seed), args.radius)?,
                None,
            )?
        } else {
            let args: Open = serde_json::from_value(value)?;
            Document::new(files::open(&root, &args.file)?, Some(args.file))?
        };
        let reply = doc.summary();
        state.terrain = Some(doc);
        return Ok(reply);
    }
    let doc = state
        .terrain
        .as_mut()
        .ok_or("no open terrain, call world_create or world_open")?;
    match name {
        "world_profile" => profile::measure(doc, ctx, value),
        "world_inspect" => doc.inspect(serde_json::from_value(value)?),
        "world_edit" => {
            let args: Edit = serde_json::from_value(value)?;
            doc.check(&args.expected_revision)?;
            let edit = doc.terrain.fill(args.min, args.max, &args.block)?;
            Ok(doc.updated(
                json!({"commit":edit.commit,"changedVoxels":edit.changed_voxels,
                "changedChunks":edit.changed_chunks,"rebuilt":edit.rebuilt}),
            ))
        }
        "world_travel" => {
            let args: Travel = serde_json::from_value(value)?;
            doc.check(&args.expected_revision)?;
            if args.center == doc.terrain.center() {
                return Err("terrain already centered here".into());
            }
            let travel = doc.terrain.travel(args.center)?;
            Ok(doc.updated(
                json!({"evicted":travel.evicted,"restored":travel.restored,"reused":travel.reused}),
            ))
        }
        "world_save" => {
            let args: Save = serde_json::from_value(value)?;
            doc.check(&args.expected_revision)?;
            let bytes = doc.terrain.checkpoint()?;
            files::save(&root, &args.file, &bytes, &doc.id)?;
            doc.file = Some(args.file);
            doc.dirty = false;
            doc.serial += 1;
            let mut summary = doc.summary();
            summary["bytes"] = json!(bytes.len());
            summary["checksum"] = json!(blake3::hash(&bytes).to_hex().to_string());
            Ok(summary)
        }
        "world_close" => {
            let args: Close = serde_json::from_value(value)?;
            doc.check(&args.expected_revision)?;
            if doc.dirty && !args.discard {
                return Err("save the terrain or explicitly discard changes".into());
            }
            state.terrain = None;
            Ok(json!({"closed":true}))
        }
        _ => Err("unknown terrain tool".into()),
    }
}

pub(super) fn dispatch(
    state: &mut EngineState,
    ctx: &voxy_mcp::RequestContext,
    name: &str,
    value: Value,
) -> Result<ToolOutcome, String> {
    run(state, ctx, name, value)
        .map(ToolOutcome::ok)
        .map_err(|e| format!("{name}: {e}"))
}
