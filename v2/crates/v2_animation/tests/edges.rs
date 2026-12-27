//! What goes wrong at the edges: ends of clips, files that change, objects that come and go.

mod common;

use common::*;
use std::time::Instant;
use v2_animation::{
    AnimState, AnimationGraph, Animator, Clip, ContactKey, CrossFade, Foot, FootPlacement, Graph,
    Locomotion, Player, Playing, Root, Skin, check_object, refresh,
};
use v2_assets::{Animation, Interpolation, ModelData, Property};
use v2_ecs::{Entity, Inactive, TransformComponent};
use v2_math::{DVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CharacterController, Layers};

fn still(name: &str, x: f32) -> Animation {
    let at = channel(0, Property::Translation, &[0.0], &[[x, 0.0, 0.0, 0.0]]);
    clip(name, 1.0, vec![at])
}

fn hips(clips: Vec<Animation>) -> ModelData {
    skeleton(vec![node("hips", None, [0.0; 3])], clips)
}

fn x(stage: &Stage) -> f32 {
    stage.state().globals()[0].origin().x
}

/// A picture is drawn between two steps, and the file may have changed since the last one.
#[test]
fn a_picture_right_after_a_reload_shows_the_same_clip() {
    let old = rig(&hips(vec![
        still("a", 1.0),
        still("b", 2.0),
        still("c", 3.0),
    ]));
    let fewer = rig(&hips(vec![still("c", 5.0)]));
    let moved = rig(&hips(vec![
        still("c", 5.0),
        still("a", 1.0),
        still("b", 2.0),
    ]));
    for new in [fewer, moved] {
        let mut stage = Stage::new(&old);
        stage.world.insert(stage.hero, Animator::new("c"));
        stage.step();
        assert_eq!(x(&stage), 3.0);
        stage.world.insert(stage.hero, Skin::new(new));
        refresh(&mut stage.world);
        assert_eq!(x(&stage), 5.0);
        stage.step();
        assert_eq!(x(&stage), 5.0);
    }
}

#[test]
fn a_clip_that_takes_the_place_of_a_lost_one_starts_from_its_beginning() {
    let mut stage = Stage::new(&rig(&hips(vec![still("a", 1.0)])));
    stage.world.insert(stage.hero, Animator::default());
    for _ in 0..20 {
        stage.step();
    }
    let new = rig(&hips(vec![still("b", 2.0)]));
    stage.world.insert(stage.hero, Skin::new(new));
    stage.step();
    assert_eq!(stage.state().clip(), Some("b"));
    let phase = stage.world.get::<Animator>(stage.hero).unwrap().phase;
    assert!((phase - DT).abs() < 1e-6, "{phase}");
}

/// The same without an `Animator`, whose clock would tell.
#[test]
fn the_first_clip_of_a_changed_file_starts_from_its_beginning() {
    let mut stage = Stage::new(&rig(&hips(vec![still("a", 1.0)])));
    stage.world.insert(stage.hero, FootPlacement::default());
    for _ in 0..20 {
        stage.step();
    }
    stage.world.insert(
        stage.hero,
        Skin::new(rig(&hips(vec![walk("b", 1.0, [1.0, 0.0, 0.0])]))),
    );
    stage.step();
    assert!((x(&stage) - DT).abs() < 1e-5, "{}", x(&stage));
}

/// The end of a clip that stops is not the beginning of its next round.
#[test]
fn a_clip_that_stops_does_not_begin_again() {
    let mut stage = Stage::new(&rig(&hips(vec![still("a", 1.0)])));
    let event = |name: &str, phase: f32| v2_animation::ClipEvent {
        name: name.into(),
        clip: "a".into(),
        phase,
    };
    let animator = Animator {
        once: true,
        phase: 0.9,
        events: vec![event("start", 0.0), event("end", 1.0)],
        ..Animator::new("a")
    };
    stage.world.insert(stage.hero, animator);
    let mut heard = Vec::new();
    for _ in 0..30 {
        stage.step();
        let animator = stage.world.get::<Animator>(stage.hero).unwrap();
        heard.extend(animator.fired.clone());
    }
    assert_eq!(heard, ["end"]);
}

fn leg() -> ModelData {
    let nodes = vec![
        node("hip", None, [0.0, 0.05, 0.0]),
        node("knee", Some(0), [0.0, -0.4, 0.2]),
        node("ankle", Some(1), [0.0, -0.4, -0.2]),
    ];
    let at = channel(0, Property::Scale, &[0.0], &[[1.0; 4]]);
    let clips = ["stand", "other"].map(|name| clip(name, 1.0, vec![at.clone()]));
    skeleton(nodes, clips.to_vec())
}

fn foot(contacts: &[(&str, f32, f32)]) -> Foot {
    let key = |&(clip, phase, weight): &(&str, f32, f32)| ContactKey {
        clip: clip.into(),
        phase,
        weight,
    };
    Foot {
        hip: "hip".into(),
        knee: "knee".into(),
        ankle: "ankle".into(),
        sole: Vec3::new(0.0, -0.1, 0.0),
        pole: Vec3::new(0.0, -0.4, 5.0),
        contacts: contacts.iter().map(key).collect(),
        ..Foot::default()
    }
}

fn standing(foot: Foot) -> Stage {
    let mut stage = Stage::new(&rig(&leg()));
    stage.world.insert(stage.hero, Animator::new("stand"));
    let feet = vec![foot];
    stage.world.insert(stage.hero, FootPlacement { feet });
    stage
}

fn is_planted(stage: &Stage) -> bool {
    stage.state().feet()[0].is_planted()
}

fn sole(stage: &Stage) -> DVec3 {
    let at = stage.state().globals()[2].point(Vec3::new(0.0, -0.1, 0.0));
    stage.place() + at.as_dvec3()
}

/// It begins in the air and ends on the ground, where it stays with the clip.
#[test]
fn the_end_of_a_clip_that_stops_is_no_swing() {
    let mut stage = standing(foot(&[
        ("stand", 0.0, 0.0),
        ("stand", 0.5, 1.0),
        ("stand", 1.0, 1.0),
    ]));
    let animator = stage.world.get_mut::<Animator>(stage.hero).unwrap();
    (animator.once, animator.phase) = (true, 0.9);
    stage.step();
    let first = sole(&stage);
    let mut place = stage.place();
    place.x += 0.05;
    let own = stage.world.get_mut::<TransformComponent>(stage.hero);
    own.unwrap().position = place;
    for _ in 0..12 {
        stage.step();
        assert!((sole(&stage) - first).length() < 1e-3);
    }
}

/// Steps that fail leave a planted foot alone, whatever the clip was doing.
#[test]
fn a_failed_step_does_not_lift_a_foot() {
    let keys = [
        ("stand", 0.0, 0.0),
        ("stand", 0.5, 1.0),
        ("stand", 1.0, 1.0),
        ("other", 0.0, 0.0),
        ("other", 1.0, 0.0),
    ];
    for fades in [false, true] {
        let mut stage = standing(foot(&keys));
        let hero = stage.hero;
        let animator = stage.world.get_mut::<Animator>(hero).unwrap();
        (animator.once, animator.phase, animator.fade) = (true, 0.9, 1.0);
        for _ in 0..10 {
            stage.step();
        }
        if fades {
            stage.world.get_mut::<Animator>(hero).unwrap().clip = "other".into();
            stage.step();
        }
        assert!(is_planted(&stage));
        let before = stage.state().globals().to_vec();
        let good = stage.world.get::<Animator>(hero).unwrap().clone();
        stage.world.get_mut::<Animator>(hero).unwrap().clip = "gone".into();
        for _ in 0..3 {
            assert_eq!(stage.try_step().len(), 1);
            assert!(is_planted(&stage), "fades: {fades}");
            for (a, b) in before.iter().zip(stage.state().globals()) {
                assert!((a.origin() - b.origin()).length() < 1e-3, "fades: {fades}");
            }
        }
        stage.world.insert(hero, good);
        stage.step();
        assert!(is_planted(&stage));
    }
}

/// The feet of a figure that hangs a little above the ground reach down as far as they weigh.
#[test]
fn a_failed_step_keeps_the_weight_of_both_clips() {
    let mut stage = standing(foot(&[("stand", 0.0, 0.4), ("other", 0.0, 0.0)]));
    let hero = stage.hero;
    let animator = stage.world.get_mut::<Animator>(hero).unwrap();
    (animator.fade, animator.offset.y) = (1.0, 0.05);
    for _ in 0..30 {
        stage.step();
    }
    let animator = stage.world.get_mut::<Animator>(hero).unwrap();
    animator.clip = "other".into();
    for _ in 0..10 {
        stage.step();
    }
    let before = sole(&stage);
    stage.world.get_mut::<Animator>(hero).unwrap().clip = "gone".into();
    for _ in 0..3 {
        stage.try_step();
        assert!(
            (sole(&stage) - before).length() < 1e-4,
            "{before:?} {:?}",
            sole(&stage)
        );
    }
}

/// The last good step had a swing in it, and steps that fail do not repeat it.
#[test]
fn a_failed_step_does_not_swing_again() {
    let keys = [
        ("stand", 0.0, 1.0),
        ("stand", 0.5, 0.0),
        ("stand", 0.5001, 1.0),
        ("stand", 1.0, 1.0),
    ];
    let mut stage = standing(foot(&keys));
    let hero = stage.hero;
    stage.world.get_mut::<Animator>(hero).unwrap().phase = 0.49;
    stage.step();
    assert!(is_planted(&stage));
    let first = sole(&stage);
    stage.world.get_mut::<Animator>(hero).unwrap().clip = "gone".into();
    for _ in 0..4 {
        let own = stage.world.get_mut::<TransformComponent>(hero).unwrap();
        own.position.x += 0.02;
        stage.try_step();
        assert!(
            (sole(&stage) - first).length() < 1e-3,
            "{first:?} {:?}",
            sole(&stage)
        );
    }
}

/// The clip that a standing figure plays is taken out of its file.
#[test]
fn feet_survive_the_loss_of_their_clip() {
    let mut stage = standing(foot(&[("", 0.0, 1.0), ("", 1.0, 1.0)]));
    stage.world.get_mut::<Animator>(stage.hero).unwrap().clip = "other".into();
    stage.step();
    let mut less = leg();
    less.animations.pop();
    stage.world.insert(stage.hero, Skin::new(rig(&less)));
    refresh(&mut stage.world);
    assert!(stage.try_step()[0].contains("no clip `other`"));
    assert!(is_planted(&stage));
}

/// The clip gets another number in the very step that fails.
#[test]
fn feet_survive_a_changed_file_in_a_failed_step() {
    let keys = [("stand", 0.0, 1.0)];
    let mut only = leg();
    only.animations.pop();
    let mut turned = leg();
    turned.animations.reverse();
    let mut stage = standing(foot(&keys));
    stage.world.insert(stage.hero, Skin::new(rig(&only)));
    stage.step();
    assert!(is_planted(&stage));
    stage.world.insert(stage.hero, Skin::new(rig(&turned)));
    stage.world.get_mut::<Animator>(stage.hero).unwrap().clip = "gone".into();
    for _ in 0..3 {
        assert_eq!(stage.try_step().len(), 1);
        assert!(is_planted(&stage));
    }
}

/// Something that lets the character through does not hold its feet either.
#[test]
fn feet_only_stand_on_what_holds_the_character() {
    for (is_solid, high) in [(true, 1.05), (false, 1.0)] {
        let mut stage = standing(foot(&[]));
        let slab = stage.world.spawn();
        let place = TransformComponent::from_position(DVec3::new(0.5, 1.0, 0.5));
        stage.world.insert(slab, place);
        let shape = BoxCollider {
            // The body stands beside it with its edge, so that only the sole is above.
            half_extents: Vec3::new(0.1, 0.05, 0.1),
            is_static: true,
        };
        stage.world.insert(slab, shape);
        let layers = Layers {
            membership: 2,
            mask: if is_solid { u32::MAX } else { 2 },
        };
        stage.world.insert(slab, layers);
        let layers = Layers {
            membership: 1,
            mask: if is_solid { u32::MAX } else { 1 },
        };
        stage.world.insert(stage.hero, layers);
        for _ in 0..5 {
            v2_animation::animate(&mut stage.world, DT);
            v2_animation::plant_feet(&mut stage.world, &stage.voxels);
        }
        assert!(is_planted(&stage));
        assert!((sole(&stage).y - high).abs() < 1e-3, "{}", sole(&stage).y);
        // It also lets go of what stops to hold.
        if is_solid {
            stage.world.get_mut::<Layers>(slab).unwrap().mask = 0;
            v2_animation::plant_feet(&mut stage.world, &stage.voxels);
            assert!(!is_planted(&stage));
        }
    }
}

#[test]
fn feet_without_a_character_are_found_before_the_game_runs() {
    let mut stage = standing(foot(&[]));
    let skin = stage.world.get::<Skin>(stage.hero).unwrap().clone();
    check_object(&stage.world, stage.hero, &skin).unwrap();
    stage.world.remove::<CharacterController>(stage.hero);
    let e = check_object(&stage.world, stage.hero, &skin).unwrap_err();
    assert!(e.contains("feet need a character"), "{e}");
}

/// Whoever listens to a figure that is switched off or has lost its files hears nothing.
#[test]
fn events_of_what_stands_still_are_over() {
    let ready = || {
        let mut stage = Stage::new(&rig(&hips(vec![still("a", 1.0)])));
        let hit = v2_animation::ClipEvent {
            name: "hit".into(),
            phase: 0.01,
            ..Default::default()
        };
        let animator = Animator {
            events: vec![hit],
            ..Animator::default()
        };
        stage.world.insert(stage.hero, animator);
        stage.step();
        stage
    };
    let fired = |stage: &Stage| {
        let animator = stage.world.get::<Animator>(stage.hero).unwrap();
        animator.fired.len()
    };
    let mut off = ready();
    assert_eq!(fired(&off), 1);
    off.world.insert(off.hero, Inactive);
    off.step();
    assert_eq!(fired(&off), 0);
    let mut broken = ready();
    broken.world.get_mut::<Skin>(broken.hero).unwrap().is_broken = true;
    broken.step();
    assert_eq!(fired(&broken), 0);
    let mut lost = ready();
    lost.world.remove::<Skin>(lost.hero);
    lost.step();
    assert_eq!(fired(&lost), 0);
}

#[test]
fn a_graph_may_have_no_transitions() {
    let text = r#"{"entry": 0, "states": [{"name": "A", "clip": "a"}]}"#;
    assert!(Graph::parse(text).unwrap().transitions.is_empty());
    for (place, is_good) in [
        ("[1, -2.5]", true),
        ("\"left\"", false),
        ("[1]", false),
        ("[0, 2e6]", false),
    ] {
        let text = r#"{"entry": 0, "states": [{"name": "A", "clip": "a", "position": AT}]}"#;
        let graph = Graph::parse(&text.replace("AT", place));
        assert_eq!(graph.is_ok(), is_good, "{place}");
        assert!(graph.err().is_none_or(|e| e.contains("position")));
    }
}

/// The way of one cycle after the other.
fn sum_of(step: v2_animation::Step, cycles: u32) -> (Vec3, f32) {
    let (mut by, mut turn) = (Vec3::ZERO, 0.0);
    for _ in 0..cycles {
        by += Quat::from_rotation_y(turn).rotate_vec3(step.by);
        turn += step.turn;
    }
    (by, turn)
}

/// A clip of a single pose goes round a million times in a step.
#[test]
fn many_rounds_in_a_step_cost_no_time() {
    let turns = [0.0, 0.02].map(|a| Quat::from_rotation_y(a).to_array());
    let tiny = 1.0 / 60.0 / 1000.0;
    let channels = vec![
        channel(
            0,
            Property::Translation,
            &[0.0, tiny],
            &[[0.0; 4], [0.01, 0.0, 0.02, 0.0]],
        ),
        channel(0, Property::Rotation, &[0.0, tiny], &turns),
    ];
    let model = hips(vec![clip("spin", tiny, channels), still("pose", 1.0)]);
    let mut single = model.clone();
    single.animations[1].duration = 0.0;
    let rig = rig(&single);
    let root = Root {
        joint: 0,
        axes: [true; 3],
        turn: Some(Vec3::Y),
    };
    let start = |clip: usize| Player {
        now: Playing {
            clip: Some(clip),
            ..Playing::default()
        },
        fade: None,
    };
    let one = root.motion(&rig, &start(0).run(&rig, tiny * 0.999_9, 1.0));
    let many = root.motion(&rig, &start(0).run(&rig, tiny * 777.0, 1.0));
    let (by, turn) = sum_of(one, 777);
    assert!((many.by - by).length() < 0.02, "{:?} {by:?}", many.by);
    assert!((many.turn - turn).abs() < 0.02, "{} {turn}", many.turn);

    let begun = Instant::now();
    let mut player = start(1);
    for _ in 0..300 {
        let moved = player.run(&rig, DT, 8.0);
        assert_eq!(root.motion(&rig, &moved).by, Vec3::ZERO);
    }
    assert!(begun.elapsed().as_secs_f32() < 1.0, "{:?}", begun.elapsed());
}

fn chain(clips: Vec<Animation>) -> ModelData {
    let nodes = vec![node("top", None, [0.0; 3]), node("root", Some(0), [0.0; 3])];
    skeleton(nodes, clips)
}

fn go(name: &str) -> Animation {
    let ends = [[0.0; 4], [1.0, 0.0, 0.0, 0.0]];
    clip(
        name,
        1.0,
        vec![channel(1, Property::Translation, &[0.0, 1.0], &ends)],
    )
}

fn led_by_root(clip: &str) -> Animator {
    Animator {
        root_joint: "root".into(),
        root_x: true,
        ..Animator::new(clip)
    }
}

/// Curves are written for joints that stand still as well.
#[test]
fn a_flat_curve_moves_nothing() {
    let mut go = go("go");
    let mut flat = channel(0, Property::Rotation, &[0.0, 1.0], &[[0.0; 4]; 6]);
    flat.interpolation = Interpolation::Cubic;
    (flat.values[1], flat.values[4]) = ([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]);
    go.channels.push(flat);
    let mut stage = Stage::new(&rig(&chain(vec![go.clone()])));
    stage.world.insert(stage.hero, led_by_root("go"));
    stage.step();
    // One that swings between the same ends does.
    go.channels[1].values[2] = [1.0, 0.0, 0.0, 0.0];
    stage
        .world
        .insert(stage.hero, Skin::new(rig(&chain(vec![go.clone()]))));
    assert!(stage.try_step()[0].contains("above the root joint moves"));
    // One that stands still somewhere else is not where the joint belongs either.
    let turned = [0.0, 1.0, 0.0, 0.0];
    go.channels[1].values = [[0.0; 4], turned, [0.0; 4]].repeat(2);
    stage
        .world
        .insert(stage.hero, Skin::new(rig(&chain(vec![go]))));
    assert!(stage.try_step()[0].contains("above the root joint moves"));
}

/// A clip that is not played has no say in it.
#[test]
fn only_clips_that_play_have_to_keep_the_joints_above_the_root() {
    let ends = [[0.0; 4], [0.0, 1.0, 0.0, 0.0]];
    let lift = clip(
        "lift",
        1.0,
        vec![channel(0, Property::Translation, &[0.0, 1.0], &ends)],
    );
    let mut stage = Stage::new(&rig(&chain(vec![go("go"), lift])));
    stage.world.insert(stage.hero, led_by_root("go"));
    stage.step();
    let animator = stage.world.get_mut::<Animator>(stage.hero).unwrap();
    (animator.clip, animator.fade) = ("lift".into(), 0.1);
    assert!(stage.try_step()[0].contains("`top` above the root joint moves"));
    // The check before the game runs also sees the clips that wait for their turn.
    let ways = Locomotion {
        idle: "go".into(),
        moving: "go".into(),
        rising: "lift".into(),
        falling: "go".into(),
        ..Locomotion::default()
    };
    stage.world.insert(stage.hero, led_by_root("go"));
    stage.world.insert(stage.hero, ways);
    let skin = stage.world.get::<Skin>(stage.hero).unwrap().clone();
    let e = check_object(&stage.world, stage.hero, &skin).unwrap_err();
    assert!(e.contains("`top` above the root joint moves"), "{e}");
}

fn hostile(rng: &mut Rng) -> f32 {
    let odd = [
        0.0,
        1.0,
        -1.0,
        f32::NAN,
        f32::INFINITY,
        1e30,
        -1e30,
        1e-30,
        8.0,
        0.5,
    ];
    odd[(rng.next() * odd.len() as f32) as usize]
}

/// Anything may happen to a figure between two steps, and it may be written by a careless game.
#[test]
fn whatever_a_game_does_the_pose_stays_usable() {
    let graph = r#"{"entry": 0, "states": [{"name": "A", "clip": "stand"},
        {"name": "B", "clip": "other", "once": true}], "transitions": [
        {"to": 1, "condition": {"type": "trigger", "param": "t"}, "duration": 0.1, "interruptible": true},
        {"from": 1, "to": 0, "condition": {"type": "phase_at_least", "phase": 0.3}, "duration": 0.2}]}"#;
    let graph = std::sync::Arc::new(Graph::parse(graph).unwrap());
    let mut rng = Rng(77);
    let whole = rig(&leg());
    let mut less = leg();
    less.animations.pop();
    let rigs = [whole.clone(), rig(&less), whole];
    for round in 0..200 {
        let mut stage = standing(foot(&[("", 0.0, 1.0), ("", 0.5, 0.0), ("", 1.0, 1.0)]));
        let hero = stage.hero;
        for _ in 0..80 {
            let at = |rng: &mut Rng, count: usize| (rng.next() * count as f32) as usize;
            let world = &mut stage.world;
            match at(&mut rng, 14) {
                0 => drop(world.insert(hero, Skin::new(rigs[at(&mut rng, 3)].clone()))),
                1 => {
                    world.get_mut::<Animator>(hero).unwrap().clip =
                        ["", "none", "stand", "other", "gone"][at(&mut rng, 5)].into();
                }
                2 => world.get_mut::<Animator>(hero).unwrap().speed = hostile(&mut rng),
                3 => world.get_mut::<Animator>(hero).unwrap().phase = hostile(&mut rng),
                4 => world.get_mut::<Animator>(hero).unwrap().fade = hostile(&mut rng),
                5 => drop(world.insert(hero, Inactive)),
                6 => drop(world.remove::<Inactive>(hero)),
                7 => world.get_mut::<Skin>(hero).unwrap().graph = Some(graph.clone()),
                8 => {
                    let mut own = AnimationGraph::default();
                    own.trigger("t");
                    world.insert(hero, own);
                }
                9 => drop(world.remove::<AnimationGraph>(hero)),
                10 => {
                    let fade = CrossFade {
                        from: ["", "stand", "gone"][at(&mut rng, 3)].into(),
                        phase: hostile(&mut rng),
                        left: hostile(&mut rng),
                        length: hostile(&mut rng),
                        ..CrossFade::default()
                    };
                    world.insert(hero, fade);
                }
                11 => drop(world.insert(hero, led_by_hip())),
                12 => {
                    let place = world.get_mut::<TransformComponent>(hero).unwrap();
                    place.scale = Vec3::splat([1.0, 0.0, -2.0][at(&mut rng, 3)]);
                }
                _ => {
                    let place = world.get_mut::<TransformComponent>(hero).unwrap();
                    place.position.x += 1e5;
                }
            }
            if rng.next() < 0.5 {
                refresh(&mut stage.world);
            }
            stage.try_step();
            check_usable(&stage, hero, round);
        }
    }
}

fn led_by_hip() -> Animator {
    Animator {
        root_joint: "hip".into(),
        root_x: true,
        root_y: true,
        root_turn: true,
        ..Animator::new("other")
    }
}

fn check_usable(stage: &Stage, hero: Entity, round: usize) {
    if let Some(state) = stage.world.get::<AnimState>(hero) {
        let globals = state.globals();
        assert!([0, 3].contains(&globals.len()), "round {round}");
        assert!(globals.iter().all(|b| b.is_finite()), "round {round}");
    }
    let place = stage.world.get::<TransformComponent>(hero).unwrap();
    assert!(place.position.length().is_finite(), "round {round}");
    let animator = stage.world.get::<Animator>(hero).unwrap();
    assert!(animator.fired.len() < 100, "round {round}");
}

#[test]
fn clips_that_make_no_sense_are_refused() {
    let skeleton = rig(&leg()).skeleton.clone();
    let try_clip = |change: &dyn Fn(&mut Animation)| {
        let ends = [[0.0; 4], [1.0, 0.0, 0.0, 0.0]];
        let mut from = clip(
            "a",
            1.0,
            vec![channel(0, Property::Translation, &[0.0, 1.0], &ends)],
        );
        change(&mut from);
        Clip::new(&from, &skeleton, |n| (n < 3).then_some(n))
    };
    assert!(try_clip(&|_| {}).is_ok());
    let changes: [&dyn Fn(&mut Animation); 7] = [
        &|c| c.duration = f32::NAN,
        &|c| c.duration = 0.5,
        &|c| c.channels[0].times[1] = f32::NAN,
        &|c| c.channels[0].values[1][0] = f32::INFINITY,
        &|c| c.channels[0].times.clear(),
        &|c| c.channels[0].values.truncate(1),
        &|c| c.channels[0].node = 9,
    ];
    for (i, change) in changes.iter().enumerate() {
        assert!(try_clip(change).is_err(), "{i}");
    }
}
