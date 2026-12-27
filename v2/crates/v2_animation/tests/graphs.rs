//! State machines: what is refused, which transition is taken, and going on after a save.

mod common;

use common::*;
use std::sync::Arc;
use v2_animation::{
    AnimationGraph, Animator, ClipEvent, CrossFade, Graph, Rig, Skin, register_animation_types,
};
use v2_assets::Property;
use v2_ecs::{
    TypeRegistry, World, capture_scene_snapshot, register_core_types, restore_snapshot,
    snapshot_from_json, snapshot_to_json,
};
use v2_math::{Quat, Vec3};
use v2_physics::register_physics_types;

fn model() -> Arc<Rig> {
    let nodes = vec![
        node("hips", None, [0.0; 3]),
        node("arm", Some(0), [0.0, 1.0, 0.0]),
    ];
    let turning = |name: &str, seconds: f32, axis: Vec3| {
        let keys = [0.0, 1.5, 0.0].map(|a| Quat::from_axis_angle(axis, a).to_array());
        let times = [0.0, seconds * 0.4, seconds];
        clip(
            name,
            seconds,
            vec![channel(1, Property::Rotation, &times, &keys)],
        )
    };
    let clips = vec![
        turning("idle", 1.0, Vec3::X),
        turning("walk", 0.7, Vec3::Y),
        turning("wave", 0.5, Vec3::Z),
    ];
    rig(&skeleton(nodes, clips))
}

const STATES: &str = r#""entry": 0, "states": [
    {"name": "Idle", "clip": "idle", "position": [10, 20]},
    {"name": "Walk", "clip": "walk"},
    {"name": "Wave", "clip": "wave", "once": true}]"#;

fn graph(transitions: &str) -> Arc<Graph> {
    let text = format!("{{{STATES}, \"transitions\": [{transitions}]}}");
    Arc::new(Graph::parse(&text).expect("a good graph"))
}

fn on_stage(transitions: &str) -> Stage {
    let mut stage = Stage::new(&model());
    let skin = Skin {
        graph: Some(graph(transitions)),
        ..Skin::new(model())
    };
    stage.world.insert(stage.hero, skin);
    stage.world.insert(stage.hero, AnimationGraph::default());
    stage
}

fn own(stage: &mut Stage) -> &mut AnimationGraph {
    stage.world.get_mut(stage.hero).unwrap()
}

fn state(stage: &mut Stage) -> String {
    stage.step();
    own(stage).state.clone()
}

const ALWAYS: &str = r#""condition": {"type": "always"}"#;

#[test]
fn bad_graphs_are_refused() {
    let refused = |text: &str, wanted: &str| {
        let e = Graph::parse(text).expect_err(text);
        assert!(e.contains(wanted), "{text}: {e}");
    };
    let states = |list: &str| format!(r#"{{"entry": 0, "transitions": [], "states": [{list}]}}"#);
    let named = |name: &str| format!(r#"{{"name": "{name}", "clip": "a"}}"#);
    assert!(Graph::parse(&states(&named("A"))).is_ok());
    refused("{", "JSON");
    refused(&states(""), "`entry` is no state");
    refused(
        &states(&named("A")).replace("\"entry\": 0", "\"entry\": 1"),
        "`entry` is no state",
    );
    refused(
        &states(&named("A")).replace("\"entry\": 0,", ""),
        "`entry` is no state",
    );
    refused(
        &states(&named("A")).replace("entry", "entri"),
        "unknown field `entri`",
    );
    refused(&states(r#"{"name": "A"}"#), "`clip` is missing");
    refused(
        &states(r#"{"name": "A", "clip": "a", "node": 1}"#),
        "unknown field `node`",
    );
    refused(&states(&named(" ")), "visible");
    refused(&states(&named("a\\u0007")), "visible");
    refused(&states(&named(&"x".repeat(129))), "visible");
    assert!(Graph::parse(&states(&named(&"x".repeat(128)))).is_ok());
    refused(&states(&[named("A"), named("A")].join(",")), "two states");
    let many = |n: usize| {
        (0..n)
            .map(|i| named(&i.to_string()))
            .collect::<Vec<_>>()
            .join(",")
    };
    assert!(Graph::parse(&states(&many(64))).is_ok());
    refused(&states(&many(65)), "more than 64 states");
    let big = format!("{}{}", states(&named("A")), " ".repeat(256 * 1024));
    refused(&big, "bytes");

    let edges = |list: &str| format!("{{{STATES}, \"transitions\": [{list}]}}");
    let refused = |list: &str, wanted: &str| refused(&edges(list), wanted);
    let edge = |rest: &str| format!(r#"{{"from": 0, "to": 1, {ALWAYS}{rest}}}"#);
    assert!(Graph::parse(&edges(&vec![edge(""); 256].join(","))).is_ok());
    refused(&vec![edge(""); 257].join(","), "more than 256 transitions");
    refused(&edge(r#", "duration": 61"#), "from 0 to 60");
    refused(&edge(r#", "duration": -1"#), "from 0 to 60");
    refused(&edge(r#", "curve": "bezier""#), "`curve`");
    refused(&edge(r#", "sync": {"mode": "at"}"#), "`sync`");
    refused(&edge(r#", "sync": {"mode": "at", "phase": 2}"#), "`sync`");
    refused(
        &edge(r#", "sync": {"mode": "restart", "phase": 1}"#),
        "`sync`",
    );
    refused(&edge(r#", "priority": 0.5"#), "`priority`");
    refused(&edge(r#", "speed": 1"#), "unknown field `speed`");
    refused(
        &edge("").replace("\"to\": 1", "\"to\": 3"),
        "`to` is no state",
    );
    refused(&edge("").replace("\"to\": 1,", ""), "`to` is no state");
    refused(
        &edge("").replace("\"from\": 0", "\"from\": 9"),
        "`from` is no state",
    );
    refused(
        &edge("").replace("\"from\": 0", "\"from\": 1"),
        "always follow itself",
    );
    refused(r#"{"from": 0, "to": 1}"#, "`condition` is missing");
    let when = |condition: &str| format!(r#"{{"from": 0, "to": 0, "condition": {condition}}}"#);
    assert!(Graph::parse(&edges(&when(r#"{"type": "trigger", "param": "x"}"#))).is_ok());
    refused(
        &when(r#"{"type": "all", "conditions": []}"#),
        "no conditions",
    );
    refused(
        &when(r#"{"type": "any", "conditions": []}"#),
        "no conditions",
    );
    refused(&when(r#"{"type": "maybe"}"#), "unknown condition `maybe`");
    refused(
        &when(r#"{"type": "always", "param": "x"}"#),
        "unknown field `param`",
    );
    refused(&when(r#"{"type": "trigger", "param": ""}"#), "visible");
    refused(
        &when(r#"{"type": "float_gt", "param": "x"}"#),
        "`value` is missing",
    );
    refused(
        &when(r#"{"type": "int_eq", "param": "x", "value": 1.5}"#),
        "`value`",
    );
    refused(
        &when(r#"{"type": "phase_at_least", "phase": 1.5}"#),
        "from 0 to 1",
    );
    let both = r#"{"type": "any", "conditions": [
        {"type": "float_gt", "param": "x", "value": 1},
        {"type": "bool", "param": "x", "value": true}]}"#;
    refused(&when(both), "`x` has two types");
    // A trigger is a bool.
    let same = both
        .replace("float_gt", "trigger")
        .replace(", \"value\": 1}", "}");
    assert!(Graph::parse(&edges(&when(&same))).is_ok());
}

#[test]
fn every_condition_reads_its_value() {
    let of = |condition: &str| format!(r#"{{"from": 0, "to": 1, "condition": {condition}}}"#);
    let table = [
        (
            r#"{"type": "float_gt", "param": "x", "value": 2}"#,
            &[1.0, 2.0][..],
            &[2.5][..],
        ),
        (
            r#"{"type": "float_lt", "param": "x", "value": -1}"#,
            &[-1.0, 0.0],
            &[-1.5],
        ),
        (
            r#"{"type": "bool", "param": "x", "value": true}"#,
            &[0.0],
            &[1.0],
        ),
        (
            r#"{"type": "int_eq", "param": "x", "value": 3}"#,
            &[0.0, 2.0, 4.0],
            &[3.0],
        ),
        (
            r#"{"type": "all", "conditions": [{"type": "float_gt", "param": "x", "value": 1},
                {"type": "float_lt", "param": "x", "value": 2}]}"#,
            &[1.0, 2.0],
            &[1.5],
        ),
        (
            r#"{"type": "any", "conditions": [{"type": "float_lt", "param": "x", "value": -1},
                {"type": "float_gt", "param": "x", "value": 1}]}"#,
            &[-1.0, 1.0],
            &[1.5],
        ),
    ];
    for (condition, stays, goes) in table {
        let mut stage = on_stage(&of(condition));
        for (values, wanted) in [(stays, "Idle"), (goes, "Walk")] {
            for &value in values {
                own(&mut stage).set("x", value);
                assert_eq!(state(&mut stage), wanted, "{condition} {value}");
            }
        }
    }
    // A phase counts from the very moment on.
    let graph = graph(&of(r#"{"type": "phase_at_least", "phase": 0.5}"#));
    let goes = |phase| graph.choose(0, phase, false, &|_| 0.0).is_some();
    assert!(goes(0.5) && goes(1.0) && !goes(0.499));
    // Without a value it is 0 or false.
    let mut stage = on_stage(&of(r#"{"type": "bool", "param": "x", "value": false}"#));
    assert_eq!(state(&mut stage), "Walk");
    // The phase is the one before the step: 0.5 is reached with the 30th.
    let mut stage = on_stage(&of(r#"{"type": "phase_at_least", "phase": 0.49}"#));
    for _ in 0..30 {
        assert_eq!(state(&mut stage), "Idle");
    }
    assert_eq!(state(&mut stage), "Walk");
}

#[test]
fn values_the_graph_does_not_know_stop_it() {
    let edge = r#"{"from": 0, "to": 1, "condition": {"type": "all", "conditions": [
        {"type": "bool", "param": "on", "value": true}, {"type": "int_eq", "param": "n", "value": 9}]}}"#;
    for (name, value) in [("speed", 1.0), ("on", 0.5), ("n", 1.5)] {
        let mut stage = on_stage(edge);
        stage.step();
        let phase = own(&mut stage).phase;
        own(&mut stage).set(name, value);
        let problems = stage.try_step();
        assert!(problems[0].contains(&format!("`{name}`")), "{problems:?}");
        assert_eq!(own(&mut stage).phase, phase);
    }
}

#[test]
fn last_equal_priority_wins() {
    let edge = |to: usize, priority: i32| {
        format!(r#"{{"from": 0, "to": {to}, {ALWAYS}, "priority": {priority}}}"#)
    };
    for (edges, wanted) in [
        ([edge(1, 0), edge(2, 0)], "Wave"),
        ([edge(2, 0), edge(1, 0)], "Walk"),
        ([edge(1, 1), edge(2, 0)], "Walk"),
        ([edge(1, -2), edge(2, -1)], "Wave"),
    ] {
        let mut stage = on_stage(&edges.join(","));
        assert_eq!(state(&mut stage), wanted);
    }
    // An edge of another state and one that leads back do not count.
    let mut stage = on_stage(
        r#"{"to": 1, "condition": {"type": "float_gt", "param": "x", "value": 0}},
        {"from": 1, "to": 2, "condition": {"type": "always"}, "priority": 9},
        {"to": 0, "condition": {"type": "trigger", "param": "back"}, "priority": 5}"#,
    );
    own(&mut stage).set("x", 1.0);
    own(&mut stage).trigger("back");
    assert_eq!(state(&mut stage), "Walk");
    assert_eq!(own(&mut stage).get("back"), 1.0);
}

#[test]
fn trigger_survives_until_taken() {
    let mut stage = on_stage(
        r#"{"from": 0, "to": 1, "duration": 0.1, "condition": {"type": "trigger", "param": "go"}},
        {"from": 1, "to": 2, "condition": {"type": "all", "conditions": [
            {"type": "trigger", "param": "greet"}, {"type": "trigger", "param": "seen"}]}}"#,
    );
    own(&mut stage).trigger("greet");
    for _ in 0..5 {
        assert_eq!(state(&mut stage), "Idle");
    }
    own(&mut stage).trigger("go");
    assert_eq!(state(&mut stage), "Walk");
    assert_eq!(
        (own(&mut stage).get("go"), own(&mut stage).get("greet")),
        (0.0, 1.0)
    );
    own(&mut stage).trigger("seen");
    // The fade takes 6 steps, the first of which has passed. Nothing may cut it short.
    for _ in 0..5 {
        assert_eq!(state(&mut stage), "Walk");
    }
    assert_eq!(state(&mut stage), "Wave");
    assert_eq!(
        (own(&mut stage).get("seen"), own(&mut stage).get("greet")),
        (0.0, 0.0)
    );
}

#[test]
fn one_transition_per_step() {
    let ring = [(0, 1), (1, 2), (2, 0)]
        .map(|(from, to)| format!(r#"{{"from": {from}, "to": {to}, {ALWAYS}}}"#));
    let mut stage = on_stage(&ring.join(","));
    for wanted in ["Walk", "Wave", "Idle", "Walk"] {
        assert_eq!(state(&mut stage), wanted);
    }
}

#[test]
fn a_transition_sets_phase_curve_and_fade() {
    let go = |rest: &str| {
        format!(
            r#"{{"from": 0, "to": 1, "duration": 0.5, {rest},
            "condition": {{"type": "trigger", "param": "go"}}}},
            {{"from": 1, "to": 2, "duration": 0.5, "interruptible": true,
            "condition": {{"type": "trigger", "param": "cut"}}}}"#
        )
    };
    let step = DT / 0.7;
    for (rest, phase, smooth) in [
        (
            r#""sync": {"mode": "restart"}, "curve": "linear""#,
            step,
            false,
        ),
        (
            r#""sync": {"mode": "preserve"}, "curve": "smooth_step""#,
            10.0 * DT + step,
            true,
        ),
        (
            r#""sync": {"mode": "at", "phase": 0.25}"#,
            0.25 + step,
            false,
        ),
    ] {
        let mut stage = on_stage(&go(rest));
        for _ in 0..10 {
            stage.step();
        }
        own(&mut stage).trigger("go");
        assert_eq!(state(&mut stage), "Walk");
        assert!((own(&mut stage).phase - phase).abs() < 1e-5, "{rest}");
        let fade = stage.world.get::<CrossFade>(stage.hero).unwrap().clone();
        assert_eq!(
            (fade.smooth, &fade.from[..], fade.length),
            (smooth, "idle", 0.5)
        );
        // Only an interruptible edge cuts a fade, and then the pose on the screen stays.
        for _ in 0..8 {
            stage.step();
        }
        let before = stage.state().globals()[1];
        own(&mut stage).trigger("cut");
        assert_eq!(state(&mut stage), "Wave");
        let fade = stage.world.get::<CrossFade>(stage.hero).unwrap();
        assert_eq!(fade.from, "");
        let after = stage.state().globals()[1];
        assert!((after.axis(1) - before.axis(1)).length() < 0.06);
        // It plays once.
        for _ in 0..60 {
            stage.step();
        }
        assert_eq!(own(&mut stage).phase, 1.0);
    }
}

#[test]
fn half_of_a_smooth_fade_is_half() {
    let edge = |curve: &str| {
        format!(r#"{{"from": 0, "to": 1, "duration": 0.4, "curve": "{curve}", {ALWAYS}}}"#)
    };
    let still = |name: &str, angle: f32| {
        let q = Quat::from_rotation_x(angle).to_array();
        clip(
            name,
            1.0,
            vec![channel(0, Property::Rotation, &[0.0], &[q])],
        )
    };
    let clips = vec![still("idle", 0.0), still("walk", 1.0), still("wave", 0.0)];
    let rig = rig(&skeleton(vec![node("hips", None, [0.0; 3])], clips));
    for (curve, at) in [("linear", [0.25, 0.5]), ("smooth_step", [0.15625, 0.5])] {
        let mut stage = Stage::new(&rig);
        let graph = Some(graph(&edge(curve)));
        stage.world.insert(
            stage.hero,
            Skin {
                graph,
                ..Skin::new(rig.clone())
            },
        );
        stage.world.insert(stage.hero, AnimationGraph::default());
        for i in 1..=24 {
            stage.step();
            let up = stage.state().globals()[0].axis(1);
            let angle = up.z.atan2(up.y);
            match i {
                6 => assert!((angle - at[0]).abs() < 1e-4, "{angle}"),
                12 => assert!((angle - at[1]).abs() < 1e-4, "{angle}"),
                24 => assert!((angle - 1.0).abs() < 1e-5, "{angle}"),
                _ => {}
            }
        }
    }
}

const BUSY: &str = r#"
    {"from": 0, "to": 1, "duration": 0.3, "curve": "smooth_step", "sync": {"mode": "preserve"},
        "condition": {"type": "phase_at_least", "phase": 0.4}},
    {"from": 1, "to": 2, "duration": 0.2, "condition": {"type": "trigger", "param": "wave"}},
    {"from": 2, "to": 0, "duration": 0.25, "sync": {"mode": "at", "phase": 0.1},
        "condition": {"type": "phase_at_least", "phase": 0.8}},
    {"from": 1, "to": 0, "condition": {"type": "phase_at_least", "phase": 0.95}}"#;

/// Saves the world in every state of a run and lets both go on side by side.
#[test]
fn saved_graph_continues_exactly() {
    let mut types = TypeRegistry::new();
    register_core_types(&mut types);
    register_physics_types(&mut types);
    register_animation_types(&mut types);
    let skin = Skin {
        graph: Some(graph(BUSY)),
        ..Skin::new(model())
    };
    let mut stage = on_stage("");
    stage.world.insert(stage.hero, skin.clone());
    let play = |stage: &mut Stage, i: usize| {
        if i % 50 == 20 {
            own(stage).trigger("wave");
        }
        stage.step();
    };
    let mut run = Vec::new();
    for i in 0..260 {
        play(&mut stage, i);
        let scene = capture_scene_snapshot(&stage.world, &types);
        let is_fading = stage.world.has::<CrossFade>(stage.hero);
        let globals = stage.state().globals().to_vec();
        run.push((
            snapshot_to_json(&scene),
            globals,
            own(&mut stage).clone(),
            is_fading,
        ));
    }
    let seen: std::collections::BTreeSet<_> = run.iter().map(|r| (&r.2.state, r.3)).collect();
    assert!(seen.len() >= 5, "{seen:?}");
    for i in 0..200 {
        let mut copy = Stage::new(&model());
        copy.world = World::new();
        let scene = snapshot_from_json(&run[i].0).unwrap();
        restore_snapshot(&scene, &mut copy.world, &types).unwrap();
        copy.hero = copy.world.iter::<AnimationGraph>().next().unwrap().0;
        copy.world.insert(copy.hero, skin.clone());
        // The pose is there before anything has happened. Whether somebody has looked at it makes
        // no difference.
        if i % 2 == 0 {
            v2_animation::refresh(&mut copy.world);
            assert_eq!(copy.state().globals(), run[i].1);
        }
        for (step, (_, globals, graph, _)) in run.iter().enumerate().skip(i + 1).take(60) {
            play(&mut copy, step);
            assert_eq!(copy.state().globals(), globals);
            assert_eq!(own(&mut copy), graph);
        }
    }
}

#[test]
fn a_fade_from_a_kept_pose_is_not_saved() {
    let mut stage = on_stage(
        r#"{"from": 0, "to": 1, "duration": 0.5, "condition": {"type": "trigger", "param": "a"}},
        {"from": 1, "to": 2, "duration": 0.5, "interruptible": true,
            "condition": {"type": "trigger", "param": "b"}}"#,
    );
    for name in ["a", "b"] {
        own(&mut stage).trigger(name);
        for _ in 0..5 {
            stage.step();
        }
    }
    let fade = stage.world.get::<CrossFade>(stage.hero).unwrap().clone();
    let graph = own(&mut stage).clone();
    let mut copy = on_stage("");
    let skin = stage.world.get::<Skin>(stage.hero).unwrap().clone();
    copy.world.insert(copy.hero, skin);
    copy.world.insert(copy.hero, fade);
    copy.world.insert(copy.hero, graph);
    copy.step();
    assert!(!copy.world.has::<CrossFade>(copy.hero));
    assert_eq!(own(&mut copy).state, "Wave");
}

/// The first engine refused these together. Here they share one clock.
#[test]
fn a_graph_works_with_events_and_root_motion() {
    let clips = vec![
        walk("idle", 1.0, [0.0; 3]),
        walk("walk", 1.0, [2.0, 0.0, 0.0]),
        walk("wave", 1.0, [0.0; 3]),
    ];
    let rig = rig(&skeleton(vec![node("hips", None, [0.0; 3])], clips));
    let mut stage = Stage::new(&rig);
    let go = r#"{"from": 0, "to": 1, "condition": {"type": "trigger", "param": "go"}}"#;
    let graph = Some(graph(go));
    stage.world.insert(
        stage.hero,
        Skin {
            graph,
            ..Skin::new(rig)
        },
    );
    stage.world.insert(stage.hero, AnimationGraph::default());
    let event = |clip: &str| ClipEvent {
        name: format!("{clip}!"),
        clip: clip.into(),
        phase: 0.5,
    };
    // Clip, fade, phase and speed of the animator do not matter.
    let animator = Animator {
        clip: "wave".into(),
        speed: 0.0,
        phase: 0.7,
        root_joint: "hips".into(),
        root_x: true,
        events: vec![event("idle"), event("walk"), event("wave")],
        ..Animator::default()
    };
    stage.world.insert(stage.hero, animator);
    let from = stage.place().x;
    let mut heard = Vec::new();
    for i in 0..120 {
        if i == 60 {
            assert!((stage.place().x - from).abs() < 1e-6);
            own(&mut stage).trigger("go");
        }
        stage.step();
        heard.extend(
            stage
                .world
                .get::<Animator>(stage.hero)
                .unwrap()
                .fired
                .clone(),
        );
    }
    assert_eq!(heard, ["idle!", "walk!"]);
    assert!((stage.place().x - from - 2.0).abs() < 1e-2);
    assert_eq!(stage.world.get::<Animator>(stage.hero).unwrap().phase, 0.7);
    // Two that choose the clip are one too many.
    stage
        .world
        .insert(stage.hero, v2_animation::Locomotion::default());
    assert!(stage.try_step()[0].contains("both choose"));
}
