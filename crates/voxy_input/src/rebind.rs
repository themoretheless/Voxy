//! Capture-next-control rebinding with conflict detection and rollback.
use crate::{Binding, Control, InputError, InputMap};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RebindError {
    Input(InputError),
    UnknownAction,
    NoCapture,
    Conflict(String),
}
impl std::fmt::Display for RebindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Input(error) => write!(f, "rebind input error: {error:?}"),
            Self::UnknownAction => f.write_str("rebind unknown action"),
            Self::NoCapture => f.write_str("rebind has no captured control"),
            Self::Conflict(action) => write!(f, "rebind conflicts with {action}"),
        }
    }
}
impl std::error::Error for RebindError {}
impl From<InputError> for RebindError {
    fn from(error: InputError) -> Self {
        Self::Input(error)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RebindOutcome {
    Captured,
    Conflict { action: String },
}

/// One action's capture flow. Rolling back restores the bindings observed at
/// `begin`, including every non-captured binding on the same action.
#[derive(Clone, Debug)]
pub struct RebindSession {
    action: String,
    previous: Vec<Binding>,
    captured: Option<Binding>,
    /// Bindings changed by conflict replacement, restored by `cancel`.
    replaced: Vec<(String, Vec<Binding>)>,
}

impl RebindSession {
    /// # Errors
    /// Rejects unknown/empty actions.
    pub fn begin(input: &InputMap, action: &str) -> Result<Self, RebindError> {
        let previous = input
            .bindings(action)
            .ok_or(RebindError::UnknownAction)?
            .to_vec();
        Ok(Self {
            action: action.to_owned(),
            previous,
            captured: None,
            replaced: Vec::new(),
        })
    }

    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    #[must_use]
    pub fn captured(&self) -> Option<Binding> {
        self.captured
    }

    /// Captures the next control. A control already bound elsewhere is reported
    /// as a conflict but still stored so `apply(..., true)` can replace it.
    /// # Errors
    /// Rejects nonfinite scales and unknown actions.
    pub fn capture(
        &mut self,
        input: &InputMap,
        control: Control,
    ) -> Result<RebindOutcome, RebindError> {
        self.capture_scaled(input, control, 1.)
    }

    /// Capture one side of a signed axis while retaining conflict detection.
    /// # Errors
    /// Rejects an invalid direction and actions removed after capture began.
    pub fn capture_scaled(
        &mut self,
        input: &InputMap,
        control: Control,
        scale: f32,
    ) -> Result<RebindOutcome, RebindError> {
        if input.action_id(&self.action).is_none() {
            return Err(RebindError::UnknownAction);
        }
        if !scale.is_finite() || scale.abs() > 1. || scale == 0. {
            return Err(InputError::InvalidBinding.into());
        }
        self.captured = Some(Binding { control, scale });
        for name in input.action_names() {
            if name == self.action {
                continue;
            }
            if input
                .bindings(name)
                .is_some_and(|bindings| bindings.iter().any(|binding| binding.control == control))
            {
                return Ok(RebindOutcome::Conflict {
                    action: name.to_owned(),
                });
            }
        }
        Ok(RebindOutcome::Captured)
    }

    /// Applies the captured control to the session action. With `replace`, the
    /// same control is removed from conflicting actions first; otherwise the
    /// conflict is rejected without modifying the map.
    /// # Errors
    /// Rejects missing captures, unresolved conflicts and binding limits.
    pub fn apply(&mut self, input: &mut InputMap, replace: bool) -> Result<(), RebindError> {
        let captured = self.captured.ok_or(RebindError::NoCapture)?;
        let mut conflicts = Vec::new();
        for name in input.action_names() {
            if name == self.action {
                continue;
            }
            if input.bindings(name).is_some_and(|bindings| {
                bindings
                    .iter()
                    .any(|binding| binding.control == captured.control)
            }) {
                conflicts.push(name.to_owned());
            }
        }
        if let Some(conflict) = conflicts.first()
            && !replace
        {
            return Err(RebindError::Conflict(conflict.clone()));
        }
        for name in conflicts {
            let previous = input
                .bindings(&name)
                .ok_or(RebindError::UnknownAction)?
                .to_vec();
            let filtered: Vec<_> = previous
                .iter()
                .copied()
                .filter(|binding| binding.control != captured.control)
                .collect();
            input.bind(&name, filtered)?;
            self.replaced.push((name, previous));
        }
        let mut bindings = self.previous.clone();
        bindings.retain(|binding| binding.control != captured.control);
        bindings.push(captured);
        input.bind(&self.action, bindings)?;
        Ok(())
    }

    /// Restores the exact binding set observed at `begin`.
    /// # Errors
    /// Propagates binding limits while restoring.
    pub fn cancel(self, input: &mut InputMap) -> Result<(), RebindError> {
        input.bind(&self.action, self.previous)?;
        for (action, bindings) in self.replaced {
            input.bind(&action, bindings)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(code: u32) -> Control {
        Control { device: 0, code }
    }

    #[test]
    fn capture_conflict_replace_and_rollback() {
        let mut input = InputMap::new(8, 8);
        input
            .bind(
                "jump",
                vec![Binding {
                    control: control(1),
                    scale: 1.0,
                }],
            )
            .unwrap();
        input
            .bind(
                "fire",
                vec![Binding {
                    control: control(2),
                    scale: 1.0,
                }],
            )
            .unwrap();
        let mut session = RebindSession::begin(&input, "jump").unwrap();
        assert_eq!(
            session.capture(&input, control(2)).unwrap(),
            RebindOutcome::Conflict {
                action: "fire".into()
            }
        );
        assert!(matches!(
            session.apply(&mut input, false),
            Err(RebindError::Conflict(_))
        ));
        session.apply(&mut input, true).unwrap();
        assert!(
            input
                .bindings("jump")
                .unwrap()
                .iter()
                .any(|binding| binding.control == control(2))
        );
        assert!(input.bindings("fire").unwrap().is_empty());
        let mut rollback = RebindSession::begin(&input, "jump").unwrap();
        rollback.capture(&input, control(3)).unwrap();
        rollback.apply(&mut input, true).unwrap();
        assert!(
            input
                .bindings("jump")
                .unwrap()
                .iter()
                .any(|binding| binding.control == control(3))
        );
        rollback.cancel(&mut input).unwrap();
        assert!(
            input
                .bindings("jump")
                .unwrap()
                .iter()
                .any(|b| b.control == control(2))
        );
    }
}
