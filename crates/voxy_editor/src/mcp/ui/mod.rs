//! UI tools have separate read and write schemas for Code Mode. An inspection
//! request can never carry a generic live command.
mod edit;
mod output;
mod schema;
use super::state::{EngineState, SCENE_CAPACITY, ToolOutcome};
use crate::ui_probe::{Layout, Query};
pub(super) use schema::tool_defs;
use serde::Deserialize;
use serde_json::{Value, json};

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inspect {
    viewport: Option<[u32; 2]>,
    #[serde(default)]
    query: Query,
}

impl Inspect {
    fn size(&self, current: [f32; 2]) -> [f32; 2] {
        self.viewport.map_or(current, |v| v.map(|n| n as f32))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Click {
    node_id: String,
    expected_layout_id: String,
    expected_tick: u64,
    expected_revision: u64,
    viewport: Option<[u32; 2]>,
    point: Option<[f32; 2]>,
}

#[derive(Debug)]
pub(super) enum PlayUiRequest {
    Inspect(Inspect),
    Click(Click),
}

impl PlayUiRequest {
    pub(super) fn service(
        self,
        game: &mut crate::HeadlessGame,
        viewport: &mut [f32; 2],
        revision: &mut u64,
    ) -> ResultOf<Value> {
        let mut output = match self {
            Self::Inspect(args) => {
                let app = &game.app;
                let layout = Layout::application(app, args.size(*viewport))?;
                layout.inspect(&args.query, &app.authoring.authoring_project, None)?
            }
            Self::Click(args) => {
                if args.expected_tick != game.fixed_ticks() || args.expected_revision != *revision {
                    return Err(
                        "Stale Play tick or input revision. Inspect again before clicking.".into(),
                    );
                }
                let size = args.viewport.map_or(*viewport, |v| v.map(|n| n as f32));
                let point = Layout::application(&game.app, size)?.click_point(
                    &args.node_id,
                    &args.expected_layout_id,
                    args.point,
                )?;
                // Use both normal input edges. Never dispatch an arbitrary scene
                // action by string or let a second request interleave the edges.
                *revision = revision.saturating_add(1);
                *viewport = size;
                game.pointer(point, size, true)?;
                game.pointer(point, size, false)?;
                json!({"clicked":args.node_id,"point":point,"viewport":size.map(|n|n as u32)})
            }
        };
        output["source"] = json!("play");
        output["revision"] = json!(*revision);
        output["fixedTicks"] = json!(game.fixed_ticks());
        output["activeScenePath"] = json!(game.active_scene_path());
        Ok(output)
    }
}

fn inspect_scene(state: &EngineState, args: Inspect) -> ResultOf<Value> {
    let session = state.require_project()?;
    let doc = session.current_scene();
    let loaded = doc.load(&state.registry, SCENE_CAPACITY)?;
    let size = args.size([1280., 720.]);
    let ids = doc
        .objects
        .iter()
        .filter_map(|object| Some((loaded.resolve(&object.id)?, &object.id)));
    let layout = Layout::new(&loaded.graph, ids, None, size)?;
    let mut output = layout.inspect(&args.query, &session.authoring, None)?;
    output["source"] = json!("scene");
    output["revision"] = json!(session.revision);
    output["dirty"] = json!(session.dirty());
    output["scenePath"] = json!(session.scene_rel);
    Ok(output)
}

pub(super) fn dispatch(
    state: &mut EngineState,
    name: &str,
    args: Value,
) -> Result<ToolOutcome, String> {
    let run = || -> ResultOf<ToolOutcome> {
        Ok(match name {
            "scene_ui_inspect" => {
                ToolOutcome::ok(inspect_scene(state, serde_json::from_value(args)?)?)
            }
            "scene_ui_edit" => ToolOutcome::ok(edit::apply(state, serde_json::from_value(args)?)?)
                .with_updates(&["voxy://project/scene"]),
            "play_ui_inspect" => ToolOutcome::ok(
                state
                    .require_play()?
                    .ui(PlayUiRequest::Inspect(serde_json::from_value(args)?))?,
            ),
            "play_ui_click" => ToolOutcome::ok(
                state
                    .require_play()?
                    .ui(PlayUiRequest::Click(serde_json::from_value(args)?))?,
            )
            .with_updates(&["voxy://play/state"]),
            _ => return Err("unknown UI tool".into()),
        })
    };
    run().map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveInspect {
    live_dir: Option<String>,
    timeout_ms: Option<u64>,
    #[serde(default)]
    surface: crate::ui_probe::Surface,
    #[serde(default)]
    query: Query,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveAction {
    live_dir: Option<String>,
    timeout_ms: Option<u64>,
    expected_revision: String,
    operation: crate::ui_probe::Operation,
}

pub(super) fn dispatch_live(
    state: &EngineState,
    ctx: &voxy_mcp::RequestContext,
    name: &str,
    value: Value,
) -> Result<ToolOutcome, String> {
    use crate::live_bridge::LiveCommandPayload;
    let (dir, command, timeout) = match name {
        "editor_ui_inspect" => {
            let args: LiveInspect = serde_json::from_value(value).map_err(|e| e.to_string())?;
            args.query.validate().map_err(|e| e.to_string())?;
            (
                args.live_dir,
                LiveCommandPayload::UiInspect {
                    surface: args.surface,
                    query: args.query,
                },
                args.timeout_ms,
            )
        }
        "editor_ui_action" => {
            let args: LiveAction = serde_json::from_value(value).map_err(|e| e.to_string())?;
            (
                args.live_dir,
                LiveCommandPayload::UiAction {
                    expected_revision: args.expected_revision,
                    operation: args.operation,
                },
                args.timeout_ms,
            )
        }
        _ => return Err("unknown live UI tool".into()),
    };
    super::render::send_live_command(state, ctx, dir.as_deref(), command, timeout.unwrap_or(3000))
}
