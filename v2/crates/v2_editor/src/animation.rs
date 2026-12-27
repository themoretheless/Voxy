//! Tools for animated objects: what their files hold, poses without Play, and state machines.

use crate::mcp::{json_obj, req_str};
use crate::{EditorMode, EditorState};
use std::collections::BTreeMap;
use std::sync::Arc;
use v2_animation::{
    AnimState, AnimationGraph, Animator, Graph, Preview, Rig, Skin, Sync, Transition,
};
use v2_assets::replace_file;
use v2_ecs::{Entity, JsonValue, MeshRenderer, World, to_json_string};
use v2_math::Color;
use v2_runtime::ASSET_DIR;
use v2_ui::UiContext;

const GRAPH_SUFFIX: &str = ".graph.json";
const GREY: u32 = 0x8B949E;

fn text(s: &str) -> JsonValue {
    JsonValue::String(s.into())
}

fn number(n: impl Into<f64>) -> JsonValue {
    JsonValue::Number(n.into())
}

/// Clip and phase that an object shows.
fn shown(world: &World, entity: Entity) -> Option<(String, f32)> {
    if let Some(preview) = world.get::<Preview>(entity) {
        return Some((preview.clip.clone(), preview.phase));
    }
    let skin = world.get::<Skin>(entity)?;
    let animator = world.get::<Animator>(entity);
    if let Some((own, graph)) = world.get::<AnimationGraph>(entity).zip(skin.graph.as_ref()) {
        let state = &graph.states[graph.state(&own.state).unwrap_or(graph.entry)];
        return Some((state.clip.clone(), own.phase));
    }
    let playing = world.get::<AnimState>(entity).and_then(|s| s.clip());
    let name = playing.or(animator.map(|a| &a.clip[..])).unwrap_or("");
    let clips = skin.clips();
    let name = clips.clip_name(clips.clip(name).ok()?).to_string();
    Some((name, animator.map_or(0.0, |a| a.phase)))
}

fn describe_rig(rig: &Rig) -> [(&'static str, JsonValue); 2] {
    let clip = |c: &v2_animation::Clip| {
        json_obj([("name", text(&c.name)), ("seconds", number(c.duration))])
    };
    let joint = |j: &v2_animation::Joint| {
        let parent = j.parent.map(|p| text(&rig.skeleton.joints[p].name));
        json_obj([
            ("name", text(&j.name)),
            ("parent", parent.unwrap_or(JsonValue::Null)),
        ])
    };
    let joints = rig.skeleton.joints.iter().map(joint).collect();
    let clips = rig.clips.iter().map(clip).collect();
    [
        ("clips", JsonValue::Array(clips)),
        ("joints", JsonValue::Array(joints)),
    ]
}

fn describe_way(graph: &Graph, way: &Transition) -> String {
    let name = |i: usize| &graph.states[i].name[..];
    let mut line = format!("{} -> {}", way.from.map_or("*", name), name(way.to));
    if way.duration > 0.0 {
        line += &format!(" {:.2}s", way.duration);
    }
    line += match way.sync {
        Sync::Restart => "",
        Sync::Preserve => " keeps phase",
        Sync::At(_) => " at phase",
    };
    line
}

fn describe_graph(graph: &Graph) -> JsonValue {
    let states = graph.states.iter();
    let states = states.map(|s| json_obj([("name", text(&s.name)), ("clip", text(&s.clip))]));
    let ways = graph
        .transitions
        .iter()
        .map(|t| text(&describe_way(graph, t)));
    let values = graph.values.iter();
    let values = values.map(|(name, kind)| (name.clone(), text(&format!("{kind:?}"))));
    json_obj([
        ("status", text("ok")),
        ("entry", text(&graph.states[graph.entry].name)),
        ("states", JsonValue::Array(states.collect())),
        ("transitions", JsonValue::Array(ways.collect())),
        ("values", JsonValue::Object(values.collect())),
    ])
}

fn check_key(key: &str) -> Result<(), String> {
    let is_plain = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.contains('\\');
    let is_good = key.ends_with(GRAPH_SUFFIX) && key.split('/').all(is_plain);
    is_good.then_some(()).ok_or_else(|| {
        format!("`{key}` is no path of a graph like `animations/guard{GRAPH_SUFFIX}`")
    })
}

impl EditorState {
    /// Shows a clip at a phase in the edited scene. The scene itself does not change.
    pub fn pose(&mut self, entity: Entity, clip: &str, phase: f32) -> Result<(), String> {
        if self.mode != EditorMode::Edit {
            return Err("the game poses its objects itself: call editor.stop first".into());
        }
        let runtime = &mut self.edit_runtime;
        runtime.sync_assets(&mut self.ctx);
        let skin = runtime.world.get::<Skin>(entity);
        let skin = skin.ok_or("the object has no model with a skeleton")?;
        skin.clips().clip(clip)?;
        if !(0.0..=1.0).contains(&phase) {
            return Err("a phase is from 0 to 1".into());
        }
        let clip = clip.to_string();
        runtime.world.insert(entity, Preview { clip, phase });
        Ok(())
    }

    /// Goes back to what the components of the object say.
    pub fn stop_pose(&mut self, entity: Entity) {
        self.edit_runtime.world.remove::<Preview>(entity);
    }

    /// Below the components of an object: its clips, and its state machine.
    pub(crate) fn draw_animation(&mut self, ui: &mut UiContext, selected: Entity) {
        if self.text_state.adding_component {
            return;
        }
        let world = &self.active_runtime().world;
        let Some(skin) = world.get::<Skin>(selected).cloned() else {
            return;
        };
        let now = shown(world, selected);
        let (now, phase) = now.unwrap_or_else(|| (String::new(), 0.0));
        let is_posed = world.has::<Preview>(selected);
        let own = world.get::<AnimationGraph>(selected);
        let state = own.map(|own| own.state.clone()).unwrap_or_default();
        let mut wanted = None;
        ui.section_header("Clips");
        for clip in &skin.clips().clips {
            let label = format!("{}  {:.2}s", clip.name, clip.duration);
            if ui.selectable_row(&label, clip.name == now) {
                wanted = Some((clip.name.clone(), 0.0));
            }
        }
        if let Some(phase) = ui.slider_row("phase", phase) {
            wanted = Some((now, phase));
        }
        if self.mode == EditorMode::Edit {
            if let Some((clip, phase)) = wanted {
                let result = self.pose(selected, &clip, phase);
                self.report(result);
            }
            if is_posed && ui.button("Stop preview", Color::hex(0x212832)) {
                self.stop_pose(selected);
            }
        }
        if let Some(graph) = &skin.graph {
            draw_graph(ui, graph, &state);
        }
    }

    fn rig_of(&mut self, args: Option<&JsonValue>) -> Result<Arc<Rig>, String> {
        let file = req_str(args, "model")?;
        let rig = self.ctx.rig(file);
        rig.ok_or_else(|| match self.ctx.asset_error() {
            Some(e) => e.to_string(),
            None => format!("model `{file}` has no skeleton"),
        })
    }

    pub(crate) fn describe_model(&mut self, args: Option<&JsonValue>) -> Result<JsonValue, String> {
        Ok(json_obj(describe_rig(&*self.rig_of(args)?)))
    }

    /// Files of an object and what it is doing.
    pub(crate) fn describe_object(&mut self, entity: Entity) -> Result<JsonValue, String> {
        let runtime = self.play_runtime.as_mut().unwrap_or(&mut self.edit_runtime);
        runtime.sync_assets(&mut self.ctx);
        let world = &runtime.world;
        let skin = world.get::<Skin>(entity);
        let skin = skin.ok_or("the object has no model with a skeleton")?;
        let model = world.get::<MeshRenderer>(entity).map_or("", |r| &r.mesh);
        let (clip, phase) = shown(world, entity).unwrap_or_default();
        let mut reply = BTreeMap::from([
            ("model".to_string(), text(model)),
            ("clip".into(), text(&clip)),
            ("phase".into(), number(phase)),
        ]);
        let [(_, clips), _] = describe_rig(skin.clips());
        let [_, joints] = describe_rig(&skin.rig);
        reply.insert("clips".into(), clips);
        reply.insert(joints.0.into(), joints.1);
        if let Some((own, graph)) = world.get::<AnimationGraph>(entity).zip(skin.graph.as_ref()) {
            let state = graph.state(&own.state).unwrap_or(graph.entry);
            reply.insert("state".into(), text(&graph.states[state].name));
            reply.insert("graph".into(), describe_graph(graph));
        }
        let problem = v2_animation::check_object(world, entity, skin).err();
        if let Some(problem) = problem {
            reply.insert("animation_error".into(), text(&problem));
        }
        Ok(JsonValue::Object(reply))
    }

    /// Reads a graph from a file or out of the arguments. With a `model` it has to have the clips.
    pub(crate) fn check_graph(&mut self, args: Option<&JsonValue>) -> Result<JsonValue, String> {
        let given = args.and_then(|a| a.get("graph"));
        let graph = match (given, req_str(args, "path")) {
            (Some(graph), _) => Graph::parse(&to_json_string(graph))?,
            (None, Ok(path)) => Graph::parse(&self.ctx.read_text(path)?)?,
            (None, Err(_)) => return Err("give either `path` or `graph`".into()),
        };
        if args.is_some_and(|a| a.get("model").is_some()) {
            let rig = self.rig_of(args)?;
            for state in &graph.states {
                let clip = rig.clip(&state.clip);
                clip.map_err(|e| format!("state `{}`: {e}", state.name))?;
            }
        }
        Ok(describe_graph(&graph))
    }

    /// Writes a graph that has been checked and returns what the file was before.
    pub(crate) fn save_graph(&mut self, args: Option<&JsonValue>) -> Result<JsonValue, String> {
        let key = req_str(args, "path")?;
        check_key(key)?;
        let graph = args.and_then(|a| a.get("graph")).ok_or("missing `graph`")?;
        self.check_graph(args)?;
        let previous = self.ctx.read_text(key).ok();
        let previous = previous.and_then(|t| v2_ecs::parse_json(&t).ok());
        let path = self.project_dir.join(ASSET_DIR).join(key);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        let bytes = to_json_string(graph);
        replace_file(&path, bytes.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        self.last_status = format!("Saved {key}");
        Ok(json_obj([
            ("status", text("ok")),
            ("previous", previous.unwrap_or(JsonValue::Null)),
        ]))
    }

    /// Poses an object and returns where its joints are, in the space of the model.
    pub(crate) fn pose_reply(
        &mut self,
        entity: Entity,
        args: Option<&JsonValue>,
    ) -> Result<JsonValue, String> {
        match req_str(args, "clip") {
            Ok(clip) => {
                let phase = args.and_then(|a| a.get("phase"));
                let phase = phase.and_then(JsonValue::as_f64).unwrap_or(0.0);
                self.pose(entity, clip, phase as f32)?;
            }
            Err(_) => self.stop_pose(entity),
        }
        self.edit_runtime.sync_assets(&mut self.ctx);
        let world = &self.edit_runtime.world;
        let skin = world
            .get::<Skin>(entity)
            .zip(world.get::<AnimState>(entity));
        let (skin, state) = skin.ok_or("the object has no model with a skeleton")?;
        let places = skin.rig.skeleton.joints.iter().zip(state.globals());
        let places = places.map(|(joint, place)| {
            let at = place.origin().to_array().map(number);
            (joint.name.clone(), JsonValue::Array(at.to_vec()))
        });
        Ok(json_obj([
            ("status", text("ok")),
            ("joints", JsonValue::Object(places.collect())),
        ]))
    }
}

/// States with the running one marked, and all ways between them.
fn draw_graph(ui: &mut UiContext, graph: &Graph, state: &str) {
    ui.section_header("States");
    let now = graph.state(state).unwrap_or(graph.entry);
    for (i, state) in graph.states.iter().enumerate() {
        ui.selectable_row(&format!("{}  ({})", state.name, state.clip), i == now);
    }
    for way in &graph.transitions {
        let leads = way.from.is_none_or(|from| from == now) && way.to != now;
        let color = if leads { 0xE6EDF3 } else { GREY };
        ui.label(&describe_way(graph, way), Color::hex(color));
    }
}
