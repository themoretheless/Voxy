//! Authored JSON state machine compiled into the runtime descriptor.
use std::sync::Arc;
use voxy_animation::{AnimationError, ParamValue, StateMachineDocument};

fn main() -> Result<(), AnimationError> {
    let json = r#"
    {
      "states": [
        {"name": "idle", "node": 0},
        {"name": "run", "node": 1}
      ],
      "transitions": [
        {
          "from": 0,
          "to": 1,
          "condition": {"type": "float_gt", "param": "speed", "value": 1.0},
          "duration": 0.2,
          "curve": "smooth_step",
          "sync": {"mode": "preserve"},
          "priority": 3
        },
        {
          "from": 1,
          "to": 0,
          "condition": {"type": "float_lt", "param": "speed", "value": 0.2},
          "duration": 0.25
        }
      ],
      "entry": 0
    }
    "#;
    let document = StateMachineDocument::from_json(json)?;
    let params: Vec<(Arc<str>, ParamValue)> = vec![
        ("speed".into(), ParamValue::Float(0.0)),
        ("grounded".into(), ParamValue::Bool(true)),
    ];
    let compiled = document.compile(&params)?;
    assert_eq!(compiled.states.len(), 2);
    assert_eq!(compiled.transitions.len(), 2);
    println!(
        "state machine: states={} transitions={} entry={:?}",
        compiled.states.len(),
        compiled.transitions.len(),
        compiled.entry
    );
    println!("json bytes={}", document.to_json()?.len());
    Ok(())
}
