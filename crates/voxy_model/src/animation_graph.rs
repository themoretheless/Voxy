//! A scene owns the document, parameter values and exact machine clocks.
//! Both native hosts replace the component only after a successful fixed step.
//! The live graph and palette are reconstructed from the project's model.
mod batch;
pub use batch::ModelGraphBatch;
mod compile;
pub use compile::{CompiledClipGraph, MAX_MODEL_GRAPH_TRANSITIONS, compile_clip_graph};

use crate::{ModelAnimation, ModelAsset};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    collections::BTreeMap,
    sync::{Arc, Weak},
};
use voxy_animation::{
    AnimatorFrame, ClipMachineClock, GraphPlayer, MachineStatus, NodeId, ParamValue,
    StateMachineDocument,
};

type Result<T> = std::result::Result<T, String>;

/// Types inferred from transition conditions. A trigger is a consumed bool.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum GraphParameter {
    Bool(bool),
    Float(f32),
    Int(i32),
}
impl GraphParameter {
    fn value(self) -> ParamValue {
        match self {
            Self::Bool(x) => ParamValue::Bool(x),
            Self::Float(x) => ParamValue::Float(x),
            Self::Int(x) => ParamValue::Int(x),
        }
    }
    fn from_value(value: ParamValue) -> Result<Self> {
        match value {
            ParamValue::Bool(x) => Ok(Self::Bool(x)),
            ParamValue::Float(x) if x.is_finite() => Ok(Self::Float(x)),
            ParamValue::Int(x) => Ok(Self::Int(x)),
            _ => Err("Invalid model graph parameter.".into()),
        }
    }
}

#[derive(Clone, Debug)]
struct Active {
    model: Weak<ModelAsset>,
    machine: NodeId,
    player: GraphPlayer,
    frame: Arc<AnimatorFrame>,
}

#[derive(Clone, Debug)]
enum Playback {
    Saved(ClipMachineClock),
    Active(Arc<Active>),
}
impl Serialize for Playback {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Saved(clock) => clock.serialize(serializer),
            Self::Active(state) => state
                .player
                .clip_machine_clock()
                .map_err(serde::ser::Error::custom)?
                .serialize(serializer),
        }
    }
}
impl<'de> Deserialize<'de> for Playback {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        Ok(Self::Saved(ClipMachineClock::deserialize(deserializer)?))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelAnimationGraph {
    #[serde(
        serialize_with = "serialize_document",
        deserialize_with = "read_document"
    )]
    document: Arc<StateMachineDocument>,
    parameters: BTreeMap<String, GraphParameter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clock: Option<Playback>,
    #[serde(skip)]
    revision: u64,
}

fn serialize_document<S: Serializer>(
    document: &StateMachineDocument,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    document.serialize(serializer)
}
fn read_document<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Arc<StateMachineDocument>, D::Error> {
    let doc = StateMachineDocument::deserialize(deserializer)?;
    compile::parameters(&doc).map_err(serde::de::Error::custom)?;
    Ok(Arc::new(doc))
}

impl ModelAnimationGraph {
    pub const CODEC: &'static str = "editor.model-animation-graph.v1";

    pub fn new(document: StateMachineDocument) -> Result<Self> {
        let parameters = compile::parameters(&document)?
            .into_iter()
            .map(|(name, initial)| Ok((name, GraphParameter::from_value(initial)?)))
            .collect::<Result<_>>()?;
        Ok(Self {
            document: Arc::new(document),
            parameters,
            clock: None,
            revision: 0,
        })
    }

    pub fn document(&self) -> &StateMachineDocument {
        &self.document
    }
    pub fn parameters(&self) -> &BTreeMap<String, GraphParameter> {
        &self.parameters
    }
    /// Set the input for the next accepted tick. Consumed triggers return to false.
    pub fn set(&mut self, name: &str, value: GraphParameter) -> Result<()> {
        let old = self
            .parameters
            .get_mut(name)
            .ok_or_else(|| format!("Unknown graph parameter {name}."))?;
        if std::mem::discriminant(old) != std::mem::discriminant(&value) {
            return Err(format!("Wrong type for graph parameter {name}."));
        }
        let value = GraphParameter::from_value(value.value())?;
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Graph revision overflow.")?;
        *old = value;
        Ok(())
    }

    fn active(&self) -> Option<&Active> {
        match self.clock.as_ref()? {
            Playback::Active(state) => Some(state),
            Playback::Saved(_) => None,
        }
    }

    pub fn status(&self) -> Option<MachineStatus> {
        let state = self.active()?;
        state.player.machine_status(state.machine)
    }

    pub fn state_name(&self) -> Option<&str> {
        let index = usize::from(self.status()?.current.0);
        Some(&self.document.states.get(index)?.name)
    }

    pub fn frame(&self) -> Option<&Arc<AnimatorFrame>> {
        self.active().map(|state| &state.frame)
    }

    /// The clip and normalized target phase at the most recent publication.
    pub fn target(&self) -> Option<(usize, f64)> {
        let state = self.active()?;
        let status = self.status()?;
        let node = state
            .player
            .graph()
            .state_machine(state.machine)?
            .state_node(status.current)?;
        let clip = usize::from(
            self.document
                .states
                .get(usize::from(status.current.0))?
                .node,
        );
        let model = state.model.upgrade()?;
        let duration = f64::from(model.animations.get(clip)?.duration());
        Some((clip, state.player.clock(node)? / duration))
    }

    pub fn frame_for(&self, model: &Arc<ModelAsset>) -> Option<Arc<AnimatorFrame>> {
        let active = self.active()?;
        std::ptr::eq(active.model.as_ptr(), model.as_ref()).then(|| active.frame.clone())
    }

    /// Validate the rig and reconstitute a displayed frame without crossing an edge.
    /// The first advanced frame may then take any eligible transition.
    pub fn bind(&mut self, model: &Arc<ModelAsset>) -> Result<()> {
        if self
            .active()
            .is_some_and(|s| std::ptr::eq(s.model.as_ptr(), model.as_ref()))
        {
            return Ok(());
        }
        if model.has_morph() {
            return Err(
                "Model graphs currently require a skeletal model without morph targets.".into(),
            );
        }
        let CompiledClipGraph {
            mut player,
            machine,
            params,
        } = model.compile_clip_graph(&self.document)?;
        if params.len() != self.parameters.len() {
            return Err("Incorrect graph parameter count.".into());
        }
        self.apply_inputs(&mut player)?;
        let clock = match &self.clock {
            None => player.clip_machine_clock(),
            Some(Playback::Saved(saved)) => Ok(saved.clone()),
            Some(Playback::Active(live)) => live.player.clip_machine_clock(),
        }
        .map_err(|e| e.to_string())?;
        let pose = player
            .restore_clip_machine_clock(&clock)
            .map_err(|e| e.to_string())?;
        let palette = pose
            .skin_matrices(&model.skeleton)
            .map_err(|e| e.to_string())?;
        self.publish(model, machine, player, pose, palette)?;
        Ok(())
    }

    fn apply_inputs(&self, player: &mut GraphPlayer) -> Result<()> {
        for (name, value) in &self.parameters {
            let id = player
                .graph()
                .param(name)
                .ok_or_else(|| format!("Unknown graph parameter {name}."))?;
            player
                .set_param(id, value.value())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn publish(
        &mut self,
        model: &Arc<ModelAsset>,
        machine: NodeId,
        player: GraphPlayer,
        pose: voxy_animation::Pose,
        skin_matrices: Vec<glam::Mat4>,
    ) -> Result<()> {
        let status = player
            .machine_status(machine)
            .ok_or("Missing root state machine.")?;
        // Translation stays on the authored skeleton. No physics root is extracted.
        let frame = Arc::new(AnimatorFrame {
            pose,
            skin_matrices,
            properties: Default::default(),
            root_motion: glam::Vec3::ZERO,
            root_motion_joint: 0,
            transition_weight: status.weight,
        });
        model
            .validate_morph_frame(&frame)
            .map_err(|e| e.to_string())?;
        self.clock = Some(Playback::Active(Arc::new(Active {
            model: Arc::downgrade(model),
            machine,
            player,
            frame,
        })));
        Ok(())
    }

    /// Stage on a private copy. An invalid clip or timestep cannot consume live triggers.
    pub fn step(&self, model: &Arc<ModelAsset>, seconds: f64) -> Result<Self> {
        if !seconds.is_finite() || !(0.0..=1.0).contains(&seconds) {
            return Err("Invalid graph time step.".into());
        }
        let mut next = self.clone();
        next.revision = self
            .revision
            .checked_add(1)
            .ok_or("Graph revision overflow.")?;
        next.bind(model)?;
        if seconds == 0. {
            return Ok(next);
        }
        let active = next.active().ok_or("Graph is not bound.")?;
        let machine = active.machine;
        let mut player = active.player.clone();
        next.apply_inputs(&mut player)?;
        let frame = player.advance(seconds).map_err(|e| e.to_string())?;
        for (name, value) in &mut next.parameters {
            let parameter = player
                .graph()
                .param(name)
                .and_then(|id| player.param(id))
                .ok_or("Missing graph parameter.")?;
            *value = GraphParameter::from_value(parameter)?;
        }
        next.publish(model, machine, player, frame.pose, frame.skin_matrices)?;
        Ok(next)
    }

    /// A bound machine supplies the clip and edge fades. Other playback
    /// systems must never interpret events or extract root motion in parallel.
    pub fn speed(settings: Option<&ModelAnimation>) -> Result<f64> {
        let Some(settings) = settings else {
            return Ok(1.);
        };
        settings.validate(None, None)?;
        if settings.root_motion_rotation
            || settings.root_motion_axes.contains(&true)
            || !settings.events.is_empty()
            || !settings.morph_weights.is_empty()
        {
            return Err(
                "Remove root motion, morph overrides and clip markers before binding a graph."
                    .into(),
            );
        }
        Ok(f64::from(settings.speed))
    }
}

#[cfg(test)]
mod tests;
