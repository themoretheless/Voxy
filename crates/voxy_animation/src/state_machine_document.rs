//! Serializable state-machine authoring document.
//!
//! Persistent files reference graph nodes by index and parameters by name. The
//! document is compiled against a graph's parameter table into the runtime
//! [`StateMachineDesc`](crate::StateMachineDesc), so authored JSON never embeds
//! volatile `NodeId`/`ParamId` values.
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::anim_graph::{NodeId, ParamId};
use crate::{
    AnimationError, Condition, FadeCurve, ParamValue, PhaseSync, StateId, StateMachineDesc,
    StateTransition,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateDocument {
    pub name: String,
    /// Index into the graph's `nodes` array.
    pub node: u16,
    /// Optional editor graph position in document pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveDocument {
    #[default]
    Linear,
    SmoothStep,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum SyncDocument {
    #[default]
    Restart,
    Preserve,
    At {
        phase: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConditionDocument {
    Always,
    FloatGt { param: String, value: f32 },
    FloatLt { param: String, value: f32 },
    Bool { param: String, value: bool },
    IntEq { param: String, value: i32 },
    Trigger { param: String },
    PhaseAtLeast { phase: f64 },
    All { conditions: Vec<ConditionDocument> },
    Any { conditions: Vec<ConditionDocument> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionDocument {
    #[serde(default)]
    pub from: Option<usize>,
    pub to: usize,
    pub condition: ConditionDocument,
    #[serde(default)]
    pub duration: f32,
    #[serde(default)]
    pub curve: CurveDocument,
    #[serde(default)]
    pub sync: SyncDocument,
    #[serde(default)]
    pub interruptible: bool,
    #[serde(default)]
    pub priority: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateMachineDocument {
    pub states: Vec<StateDocument>,
    #[serde(default)]
    pub transitions: Vec<TransitionDocument>,
    #[serde(default)]
    pub entry: Option<usize>,
}

impl StateMachineDocument {
    /// Parses and structurally validates a document.
    /// # Errors
    /// Rejects malformed JSON, empty/duplicate names, out-of-range node/state
    /// indices and invalid transition parameters.
    pub fn from_json(text: &str) -> Result<Self, AnimationError> {
        let document: Self =
            serde_json::from_str(text).map_err(|_| AnimationError::InvalidStateMachine)?;
        document.validate()?;
        Ok(document)
    }

    /// # Errors
    /// Rejects malformed JSON serialization.
    pub fn to_json(&self) -> Result<String, AnimationError> {
        serde_json::to_string_pretty(self).map_err(|_| AnimationError::InvalidStateMachine)
    }

    /// # Errors
    /// Rejects empty/duplicate states, bad entry/transition indices, nonfinite
    /// durations/phases and empty state node lists.
    pub fn validate(&self) -> Result<(), AnimationError> {
        if self.states.is_empty() || self.states.len() > 64 {
            return Err(AnimationError::InvalidStateMachine);
        }
        let mut names = std::collections::BTreeSet::new();
        let mut nodes = std::collections::BTreeSet::new();
        for state in &self.states {
            if state.name.is_empty()
                || state.name.len() > 128
                || !names.insert(state.name.as_str())
                || !nodes.insert(state.node)
                || state.position.is_some_and(|point| {
                    !point
                        .iter()
                        .all(|value| value.is_finite() && value.abs() <= 1_000_000.0)
                })
            {
                return Err(AnimationError::InvalidStateMachine);
            }
        }
        if let Some(entry) = self.entry
            && entry >= self.states.len()
        {
            return Err(AnimationError::InvalidStateMachine);
        }
        for transition in &self.transitions {
            if transition.to >= self.states.len()
                || transition
                    .from
                    .is_some_and(|from| from >= self.states.len())
                || !transition.duration.is_finite()
                || transition.duration < 0.0
                || (transition.from == Some(transition.to)
                    && transition.condition == ConditionDocument::Always)
            {
                return Err(AnimationError::InvalidStateMachine);
            }
            transition.condition.validate_shape()?;
            if let SyncDocument::At { phase } = transition.sync
                && (!phase.is_finite() || !(0.0..=1.0).contains(&phase))
            {
                return Err(AnimationError::InvalidAnimationPhase);
            }
        }
        Ok(())
    }

    /// Assigns stable grid positions to states without explicit positions.
    /// Existing explicit positions are kept. Returns whether the document changed.
    pub fn auto_layout(&mut self) -> bool {
        let mut changed = false;
        for (index, state) in self.states.iter_mut().enumerate() {
            if state.position.is_some() {
                continue;
            }
            let column = index % 4;
            let row = index / 4;
            state.position = Some([40.0 + column as f32 * 220.0, 40.0 + row as f32 * 140.0]);
            changed = true;
        }
        changed
    }

    /// Assigns positions by BFS layers from the entry state (or state zero).
    /// Existing explicit positions are kept. Returns whether the document changed.
    pub fn auto_layout_layered(&mut self) -> bool {
        let mut changed = false;
        let mut levels = vec![usize::MAX; self.states.len()];
        let mut queue = std::collections::VecDeque::new();
        let start = self
            .entry
            .unwrap_or(0)
            .min(self.states.len().saturating_sub(1));
        if !self.states.is_empty() {
            levels[start] = 0;
            queue.push_back(start);
        }
        while let Some(index) = queue.pop_front() {
            let next = levels[index] + 1;
            for transition in &self.transitions {
                if transition.from == Some(index)
                    && transition.to < levels.len()
                    && levels[transition.to] == usize::MAX
                {
                    levels[transition.to] = next;
                    queue.push_back(transition.to);
                }
            }
        }
        let mut rows = vec![0usize; 64];
        for (index, state) in self.states.iter_mut().enumerate() {
            if state.position.is_some() {
                continue;
            }
            let level = if levels[index] == usize::MAX {
                0
            } else {
                levels[index]
            };
            let row = &mut rows[level.min(63)];
            state.position = Some([40.0 + level as f32 * 240.0, 40.0 + *row as f32 * 100.0]);
            *row += 1;
            changed = true;
        }
        changed
    }

    /// Compiles against the graph parameter names. State `node` values become
    /// graph `NodeId`s; condition parameter names resolve through `params`.
    /// # Errors
    /// Rejects unknown/duplicate parameter names, incompatible condition types
    /// and structural validation failures.
    pub fn compile(
        &self,
        params: &[(Arc<str>, ParamValue)],
    ) -> Result<StateMachineDesc, AnimationError> {
        self.validate()?;
        let mut seen = std::collections::BTreeSet::new();
        for (name, _) in params {
            if !seen.insert(name.as_ref()) {
                return Err(AnimationError::InvalidGraphParam);
            }
        }
        let mut description = StateMachineDesc::default();
        for state in &self.states {
            description.add_state(&state.name, NodeId(state.node))?;
        }
        description.entry = self.entry.map(|entry| StateId(entry as u16));
        for transition in &self.transitions {
            let condition = transition.condition.compile(params, &seen)?;
            description.transitions.push(StateTransition {
                from: transition.from.map(|from| StateId(from as u16)),
                to: StateId(transition.to as u16),
                condition,
                duration: transition.duration,
                curve: match transition.curve {
                    CurveDocument::Linear => FadeCurve::Linear,
                    CurveDocument::SmoothStep => FadeCurve::SmoothStep,
                },
                sync: match transition.sync {
                    SyncDocument::Restart => PhaseSync::Restart,
                    SyncDocument::Preserve => PhaseSync::Preserve,
                    SyncDocument::At { phase } => PhaseSync::At(phase),
                },
                interruptible: transition.interruptible,
                priority: transition.priority,
            });
        }
        Ok(description)
    }
}

impl ConditionDocument {
    fn validate_shape(&self) -> Result<(), AnimationError> {
        match self {
            Self::Always => Ok(()),
            Self::FloatGt { value, .. } | Self::FloatLt { value, .. } => value
                .is_finite()
                .then_some(())
                .ok_or(AnimationError::InvalidGraphParam),
            Self::Bool { .. } | Self::IntEq { .. } | Self::Trigger { .. } => Ok(()),
            Self::PhaseAtLeast { phase } => {
                if phase.is_finite() && (0.0..=1.0).contains(phase) {
                    Ok(())
                } else {
                    Err(AnimationError::InvalidAnimationPhase)
                }
            }
            Self::All { conditions } | Self::Any { conditions } => {
                if conditions.is_empty() {
                    return Err(AnimationError::InvalidStateMachine);
                }
                conditions.iter().try_for_each(Self::validate_shape)
            }
        }
    }

    fn compile(
        &self,
        params: &[(Arc<str>, ParamValue)],
        seen: &std::collections::BTreeSet<&str>,
    ) -> Result<Condition, AnimationError> {
        let resolve = |name: &str| -> Result<ParamId, AnimationError> {
            if !seen.contains(name) {
                return Err(AnimationError::InvalidGraphParam);
            }
            let index = params
                .iter()
                .position(|(param, _)| param.as_ref() == name)
                .ok_or(AnimationError::InvalidGraphParam)?;
            u16::try_from(index)
                .map(ParamId)
                .map_err(|_| AnimationError::InvalidGraphParam)
        };
        Ok(match self {
            Self::Always => Condition::Always,
            Self::FloatGt { param, value } => {
                let id = resolve(param)?;
                if !matches!(
                    params.get(usize::from(id.0)).map(|(_, value)| value),
                    Some(ParamValue::Float(_))
                ) {
                    return Err(AnimationError::InvalidGraphParam);
                }
                Condition::FloatGt(id, *value)
            }
            Self::FloatLt { param, value } => {
                let id = resolve(param)?;
                if !matches!(
                    params.get(usize::from(id.0)).map(|(_, value)| value),
                    Some(ParamValue::Float(_))
                ) {
                    return Err(AnimationError::InvalidGraphParam);
                }
                Condition::FloatLt(id, *value)
            }
            Self::Bool { param, value } => {
                let id = resolve(param)?;
                if !matches!(
                    params.get(usize::from(id.0)).map(|(_, value)| value),
                    Some(ParamValue::Bool(_))
                ) {
                    return Err(AnimationError::InvalidGraphParam);
                }
                Condition::Bool(id, *value)
            }
            Self::IntEq { param, value } => {
                let id = resolve(param)?;
                if !matches!(
                    params.get(usize::from(id.0)).map(|(_, value)| value),
                    Some(ParamValue::Int(_))
                ) {
                    return Err(AnimationError::InvalidGraphParam);
                }
                Condition::IntEq(id, *value)
            }
            Self::Trigger { param } => {
                let id = resolve(param)?;
                if !matches!(
                    params.get(usize::from(id.0)).map(|(_, value)| value),
                    Some(ParamValue::Bool(_))
                ) {
                    return Err(AnimationError::InvalidGraphParam);
                }
                Condition::Trigger(id)
            }
            Self::PhaseAtLeast { phase } => Condition::PhaseAtLeast(*phase),
            Self::All { conditions } => Condition::All(
                conditions
                    .iter()
                    .map(|condition| condition.compile(params, seen))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Any { conditions } => Condition::Any(
                conditions
                    .iter()
                    .map(|condition| condition.compile(params, seen))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_document() -> StateMachineDocument {
        StateMachineDocument {
            states: vec![
                StateDocument {
                    name: "idle".into(),
                    node: 0,
                    position: None,
                },
                StateDocument {
                    name: "run".into(),
                    node: 1,
                    position: None,
                },
            ],
            transitions: vec![TransitionDocument {
                from: Some(0),
                to: 1,
                condition: ConditionDocument::FloatGt {
                    param: "speed".into(),
                    value: 1.0,
                },
                duration: 0.2,
                curve: CurveDocument::SmoothStep,
                sync: SyncDocument::Preserve,
                interruptible: true,
                priority: 3,
            }],
            entry: Some(0),
        }
    }

    #[test]
    fn json_round_trip_compiles_named_parameters() {
        let document = sample_document();
        document.validate().unwrap();
        let json = document.to_json().unwrap();
        let parsed = StateMachineDocument::from_json(&json).unwrap();
        assert_eq!(parsed, document);
        let params = vec![
            ("speed".into(), ParamValue::Float(0.0)),
            ("alive".into(), ParamValue::Bool(true)),
        ];
        let compiled = parsed.compile(&params).unwrap();
        assert_eq!(compiled.states.len(), 2);
        assert_eq!(compiled.transitions.len(), 1);
        assert_eq!(
            compiled.transitions[0].condition,
            Condition::FloatGt(ParamId(0), 1.0)
        );
        assert_eq!(compiled.transitions[0].duration, 0.2);
    }

    #[test]
    fn invalid_documents_and_unknown_parameters_are_rejected() {
        let mut document = sample_document();
        document.states[1].name = "idle".into();
        assert_eq!(
            document.validate(),
            Err(AnimationError::InvalidStateMachine)
        );
        let mut document = sample_document();
        document.transitions[0].condition = ConditionDocument::FloatGt {
            param: "missing".into(),
            value: 1.0,
        };
        let params = vec![("speed".into(), ParamValue::Float(0.0))];
        assert_eq!(
            document.compile(&params).unwrap_err(),
            AnimationError::InvalidGraphParam
        );
        let mut document = sample_document();
        document.transitions[0].condition = ConditionDocument::Bool {
            param: "speed".into(),
            value: true,
        };
        assert_eq!(
            document.compile(&params).unwrap_err(),
            AnimationError::InvalidGraphParam
        );
        let mut document = sample_document();
        document.transitions[0].duration = f32::NAN;
        assert_eq!(
            document.validate(),
            Err(AnimationError::InvalidStateMachine)
        );
    }
    #[test]
    fn layered_layout_uses_transition_levels() {
        let mut document = sample_document();
        assert!(document.auto_layout_layered());
        assert_eq!(document.states[0].position, Some([40.0, 40.0]));
        assert_eq!(document.states[1].position, Some([280.0, 40.0]));
        assert!(!document.auto_layout_layered());
    }

    #[test]
    fn auto_layout_assigns_and_validates_editor_positions() {
        let mut document = sample_document();
        assert!(document.auto_layout());
        assert_eq!(document.states[0].position, Some([40.0, 40.0]));
        assert_eq!(document.states[1].position, Some([260.0, 40.0]));
        assert!(!document.auto_layout());
        document.states[0].position = Some([f32::NAN, 0.0]);
        assert_eq!(
            document.validate(),
            Err(AnimationError::InvalidStateMachine)
        );
        document.states[0].position = Some([0.0, 0.0]);
        document.validate().unwrap();
    }
}
