//! One graph compiler for the visual preview, Play and packaged games.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use voxy_animation::{
    AnimGraph, AnimationClip, ConditionDocument as Condition, FloatInput, GraphDesc, GraphNode,
    GraphPlayer, NodeId, ParamId, ParamValue as Value, Skeleton, StateMachineDocument as Document,
};

pub const MAX_MODEL_GRAPH_TRANSITIONS: usize = 256;

type Params = BTreeMap<String, Value>;

fn infer(condition: &Condition, params: &mut Params) -> Result<(), String> {
    let (name, value) = match condition {
        Condition::Always | Condition::PhaseAtLeast { .. } => return Ok(()),
        Condition::FloatGt { param, .. } | Condition::FloatLt { param, .. } => {
            (param, Value::Float(0.))
        }
        Condition::IntEq { param, .. } => (param, Value::Int(0)),
        Condition::Bool { param, .. } | Condition::Trigger { param } => (param, Value::Bool(false)),
        Condition::Any { conditions } | Condition::All { conditions } => {
            return conditions.iter().try_for_each(|c| infer(c, params));
        }
    };
    if name.trim().is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        return Err("Give each parameter a name of 1 to 128 bytes.".into());
    }
    if params
        .insert(name.clone(), value)
        .is_some_and(|old| old != value)
    {
        return Err(format!("Use one type for parameter {name}."));
    }
    Ok(())
}

pub(super) fn parameters(doc: &Document) -> Result<Params, String> {
    if doc.transitions.len() > MAX_MODEL_GRAPH_TRANSITIONS {
        return Err("A model graph supports up to 256 transitions.".into());
    }
    let mut names = BTreeSet::new();
    let mut nodes = BTreeSet::new();
    for state in &doc.states {
        if state.name.trim().is_empty()
            || state.name.len() > 128
            || state.name.chars().any(char::is_control)
        {
            return Err("Give each state a name of 1 to 128 bytes.".into());
        }
        if !names.insert(&state.name) {
            return Err(format!("Duplicate state name: {}", state.name));
        }
        if !nodes.insert(state.node) {
            return Err(format!("Node {} is already used.", state.node));
        }
        if usize::from(state.node) >= voxy_animation::MAX_GRAPH_NODES {
            return Err(format!(
                "Node {} exceeds the runtime graph limit.",
                state.node
            ));
        }
    }
    if doc.entry.is_none() {
        return Err("Select a state and choose Make entry.".into());
    }
    let mut params = Params::new();
    for (i, t) in doc.transitions.iter().enumerate() {
        if t.from == Some(t.to) && t.condition == Condition::Always {
            return Err(format!("Transition {} needs a condition to loop.", i + 1));
        }
        if !(0.0..=60.).contains(&t.duration) {
            return Err(format!(
                "Set duration for transition {} between 0 and 60 s.",
                i + 1
            ));
        }
        infer(&t.condition, &mut params)?;
    }
    doc.validate().map_err(|e| e.to_string())?;
    Ok(params)
}

/// A private clip leaf for each state. The document retains its original model clip indices.
#[derive(Clone, Debug)]
pub struct CompiledClipGraph {
    pub player: GraphPlayer,
    pub machine: NodeId,
    pub params: Vec<(String, ParamId)>,
}

pub fn compile_clip_graph(
    doc: &Document,
    rig: &Skeleton,
    resolve: impl Fn(&str, usize) -> Result<Arc<AnimationClip>, String>,
) -> Result<CompiledClipGraph, String> {
    let mut graph = GraphDesc::default();
    let mut params = vec![];
    for (name, initial) in parameters(doc)? {
        let id = graph.add_param(&name, initial).map_err(|e| e.to_string())?;
        params.push((name, id));
    }
    let mut desc = doc.compile(&graph.params).map_err(|e| e.to_string())?;
    // Build a dense private graph. The editable document keeps its original
    // node references even when it selects clips 2 and 85 in that order.
    for (name, node) in &mut desc.states {
        let clip = resolve(name, usize::from(node.0))?;
        *node = graph
            .add_node(GraphNode::Clip {
                clip,
                speed: FloatInput::Const(1.),
            })
            .map_err(|e| e.to_string())?;
    }
    let machine = graph
        .add_node(GraphNode::StateMachine(desc))
        .map_err(|e| e.to_string())?;
    graph.root = Some(machine);
    let compiled = AnimGraph::compile(graph, rig).map_err(|e| e.to_string())?;
    let player = GraphPlayer::new(Arc::new(compiled)).map_err(|e| e.to_string())?;
    Ok(CompiledClipGraph {
        player,
        machine,
        params,
    })
}

impl super::ModelAsset {
    /// The document's node numbers index the model's imported clips.
    pub fn compile_clip_graph(&self, doc: &Document) -> Result<CompiledClipGraph, String> {
        compile_clip_graph(doc, &self.skeleton, |name, node| {
            self.animations.get(node).cloned().ok_or_else(|| {
                format!(
                    "{name} uses node {node}. Select a clip between 0 and {}.",
                    self.animations.len().saturating_sub(1)
                )
            })
        })
    }
}
