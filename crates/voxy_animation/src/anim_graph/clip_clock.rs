//! A compact clock for the project editor's flat machine. The graph and
//! named parameters are owned by its scene component. Ordinary blends can
//! be resampled. Only an interrupted blend needs a frozen pose.
use super::{
    ActiveFade, AnimationError, CompiledNode, GraphNode, GraphPlayer, MachineState, NodeState,
    Pose, Skeleton, StateId, StateMachine,
};
use crate::{FadeCurve, PoseCheckpoint};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fade {
    source: u16,
    elapsed: u64,
    duration: u64,
    smooth: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frozen: Option<PoseCheckpoint>,
}

/// Exact clocks for one root state machine with a private clip leaf per state.
/// The enclosing scene supplies the same graph, parameter values and rig revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipMachineClock {
    clocks: Vec<u64>,
    current: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fade: Option<Fade>,
}

impl Fade {
    fn prepare(
        &self,
        current: StateId,
        machine: &StateMachine,
        skeleton: &Skeleton,
    ) -> Result<ActiveFade, AnimationError> {
        let source = StateId(self.source);
        let duration = f64::from_bits(self.duration);
        let elapsed = f64::from_bits(self.elapsed);
        let curve = if self.smooth {
            FadeCurve::SmoothStep
        } else {
            FadeCurve::Linear
        };
        if current == source
            || machine.state_node(source).is_none()
            || !duration.is_finite()
            || !(0.0..duration).contains(&elapsed)
            || !machine.transitions.iter().any(|edge| {
                edge.to == current
                    && edge.from.is_none_or(|from| from == source)
                    && f64::from(edge.duration) == duration
                    && edge.curve == curve
                    && (self.frozen.is_none() || edge.interruptible)
            })
        {
            return Err(AnimationError::InvalidStateMachine);
        }
        let frozen = self
            .frozen
            .as_ref()
            .map(|pose| pose.prepare(skeleton).map(Arc::new))
            .transpose()?;
        Ok(ActiveFade {
            source,
            frozen,
            elapsed,
            duration,
            curve,
        })
    }
}

impl GraphPlayer {
    fn clip_machine(&self) -> Result<&StateMachine, AnimationError> {
        let machine = self
            .graph
            .state_machine(self.graph.root)
            .ok_or(AnimationError::InvalidStateMachine)?;
        let count = machine.states.len();
        if usize::from(self.graph.root.0) != count
            || self.states.len() != count + 1
            || !machine.states.iter().enumerate().all(|(i, state)| {
                usize::from(state.node.0) == i
                    && matches!(
                        self.graph.nodes[i],
                        CompiledNode::Plain(GraphNode::Clip { .. })
                    )
            })
        {
            return Err(AnimationError::InvalidStateMachine);
        }
        Ok(machine)
    }

    /// Captures playback without advancing clocks, evaluating edges or consuming triggers.
    pub fn clip_machine_clock(&self) -> Result<ClipMachineClock, AnimationError> {
        let machine = self.clip_machine()?;
        let NodeState::Machine(state) = &self.states[machine.states.len()] else {
            return Err(AnimationError::InvalidStateMachine);
        };
        let mut clocks = Vec::with_capacity(machine.states.len());
        for leaf in machine.states.iter() {
            let t = self
                .clock(leaf.node)
                .ok_or(AnimationError::InvalidStateMachine)?;
            clocks.push(t.to_bits());
        }
        Ok(ClipMachineClock {
            clocks,
            current: state.current.0,
            fade: state.fade.as_ref().map(|fade| Fade {
                source: fade.source.0,
                elapsed: fade.elapsed.to_bits(),
                duration: fade.duration.to_bits(),
                smooth: fade.curve == FadeCurve::SmoothStep,
                frozen: fade.frozen.as_ref().map(|pose| pose.checkpoint()),
            }),
        })
    }

    /// Recover the displayed pose before publishing any clock. Advancing with
    /// zero dt here would consume pending triggers and change the active state.
    pub fn restore_clip_machine_clock(
        &mut self,
        saved: &ClipMachineClock,
    ) -> Result<Pose, AnimationError> {
        let machine = self.clip_machine()?;
        let current = StateId(saved.current);
        if saved.clocks.len() != machine.states.len() || machine.state_node(current).is_none() {
            return Err(AnimationError::InvalidStateMachine);
        }
        let skeleton = Skeleton {
            joints: self.graph.joints.clone(),
        };
        let mut states = Vec::with_capacity(self.states.len());
        for (&bits, node) in saved.clocks.iter().zip(self.graph.nodes.iter()) {
            let CompiledNode::Plain(GraphNode::Clip { clip, .. }) = node else {
                return Err(AnimationError::InvalidStateMachine);
            };
            let time = f64::from_bits(bits);
            if !time.is_finite() || clip.phase(time) != time {
                return Err(AnimationError::InvalidAnimationPhase);
            }
            states.push(NodeState::Clock(time));
        }
        let sample = |id: StateId| {
            let index = usize::from(id.0);
            let CompiledNode::Plain(GraphNode::Clip { clip, .. }) = &self.graph.nodes[index] else {
                return Err(AnimationError::InvalidStateMachine);
            };
            clip.try_sample_clock(&skeleton, f64::from_bits(saved.clocks[index]))
        };
        let fade = saved
            .fade
            .as_ref()
            .map(|f| f.prepare(current, machine, &skeleton))
            .transpose()?;
        let mut pose = sample(current)?;
        if let Some(f) = &fade {
            let source = match &f.frozen {
                Some(frozen) => Arc::clone(frozen),
                None => Arc::new(sample(f.source)?),
            };
            pose = Pose::blend(
                &source,
                &pose,
                f.curve.weight(f.elapsed / f.duration) as f32,
            )?;
        }
        pose.skin_matrices(&skeleton)?;
        states.push(NodeState::Machine(MachineState {
            current,
            fade,
            displayed: Some(Arc::new(pose.clone())),
        }));
        self.states = states;
        Ok(pose)
    }
}
