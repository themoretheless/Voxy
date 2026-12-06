//! CPU-only capture-next-control rebinding with conflict replacement.
use voxy_input::rebind::{RebindOutcome, RebindSession};
use voxy_input::{Binding, Control, InputMap};

fn binding(code: u32) -> Binding {
    Binding {
        control: Control { device: 0, code },
        scale: 1.0,
    }
}

fn main() {
    let mut input = InputMap::new(8, 8);
    input.bind("jump", vec![binding(1)]).unwrap();
    input.bind("fire", vec![binding(2)]).unwrap();
    let mut session = RebindSession::begin(&input, "jump").unwrap();
    let outcome = session
        .capture(&input, Control { device: 0, code: 2 })
        .unwrap();
    assert_eq!(
        outcome,
        RebindOutcome::Conflict {
            action: "fire".into()
        }
    );
    session.apply(&mut input, true).unwrap();
    let jump: Vec<u32> = input
        .bindings("jump")
        .unwrap()
        .iter()
        .map(|binding| binding.control.code)
        .collect();
    println!(
        "rebind: jump={jump:?} fire_len={}",
        input.bindings("fire").unwrap().len()
    );
}
