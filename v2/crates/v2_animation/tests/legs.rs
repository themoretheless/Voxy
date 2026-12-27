//! Bones that reach for a point, feet that stay on the ground, and clips of another skeleton.

mod common;

use common::*;
use std::sync::Arc;
use v2_animation::{
    Animator, ContactKey, CrossFade, Foot, FootPlacement, Reach, RetargetMap, Rig, Skeleton, Skin,
    Trs, solve_two_bone,
};
use v2_assets::{ModelData, Property};
use v2_ecs::{Entity, TransformComponent};
use v2_math::{Affine, DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CharacterController, Mover};
use v2_world::BlockId;

fn globals(skeleton: &Skeleton, pose: &[Trs]) -> Vec<Affine> {
    let mut out = Vec::new();
    skeleton.globals(pose, &mut out);
    out
}

/// Pelvis, hip, knee, ankle and toe in any position.
fn leg(rng: &mut Rng) -> Arc<Rig> {
    let mut nodes = vec![node("pelvis", None, rng.vec(1.0).to_array())];
    for (i, name) in ["hip", "knee", "ankle", "toe"].into_iter().enumerate() {
        let way = rng.vec(1.0).normalize_or_zero() * rng.within(0.2, 1.0);
        nodes.push(node(name, Some(i), way.to_array()));
    }
    for node in &mut nodes {
        node.rotation = rng.turn();
        node.scale = Vec3::splat(rng.within(0.7, 1.4));
    }
    if rng.next() < 0.3 {
        nodes[0].scale.x *= -1.0;
    }
    rig(&skeleton(nodes, Vec::new()))
}

#[test]
fn two_bone_reaches_or_stretches() {
    let mut rng = Rng(17);
    let chain = [1, 2, 3];
    let (mut reached, mut stretched) = (0, 0);
    for _ in 0..1000 {
        let rig = leg(&mut rng);
        let skeleton = &rig.skeleton;
        let mut pose = skeleton.bind().to_vec();
        let before = globals(skeleton, &pose);
        let [hip, knee, ankle] = chain.map(|i| before[i].origin());
        let lengths = [(knee - hip).length(), (ankle - knee).length()];
        let reach = Reach {
            target: hip + rng.vec(1.2),
            pole: hip + rng.vec(2.0),
            turn: Some(rng.turn()),
            weight: 1.0,
        };
        let clamped = solve_two_bone(skeleton, &mut pose, &before, chain, &reach).unwrap();
        let after = globals(skeleton, &pose);
        let [new_hip, new_knee, new_ankle] = chain.map(|i| after[i].origin());
        assert!((new_hip - hip).length() < 1e-5);
        let size = lengths[0] + lengths[1];
        assert!(((new_knee - hip).length() - lengths[0]).abs() < 1e-4 * size);
        assert!(((new_ankle - new_knee).length() - lengths[1]).abs() < 1e-4 * size);
        let away = reach.target - hip;
        let dir = away.normalize();
        let farthest = away.length().clamp((lengths[0] - lengths[1]).abs(), size);
        assert!((new_ankle - (hip + dir * farthest)).length() < 1e-3 * size);
        let is_out = (away.length() - farthest).abs() > 1e-4 * size;
        assert_eq!(clamped, is_out);
        reached += u32::from(!clamped);
        stretched += u32::from(clamped);
        // The knee bends to the side of the pole.
        let side = |p: Vec3| (p - hip) - dir * dir.dot(p - hip);
        let bend = side(new_knee);
        if bend.length() > 0.02 * size {
            let cos = bend.normalize().dot(side(reach.pole).normalize());
            assert!(cos > 0.99, "{cos}");
        }
        // The end is turned from how the pose had it, and what hangs on it comes along.
        for axis in 0..3 {
            let wanted = reach.turn.unwrap().rotate_vec3(before[3].axis(axis));
            assert!((after[3].axis(axis) - wanted).length() < 1e-3);
        }
        for (new, old) in pose.iter().zip(skeleton.bind()) {
            assert_eq!((new.translation, new.scale), (old.translation, old.scale));
        }
    }
    assert!(reached > 200 && stretched > 200, "{reached} {stretched}");
}

#[test]
fn a_reach_can_be_partial_and_has_fallbacks() {
    let nodes = vec![
        node("hip", None, [0.0; 3]),
        node("knee", Some(0), [0.0, -1.0, 0.1]),
        node("ankle", Some(1), [0.0, -1.0, -0.1]),
    ];
    let rig = rig(&skeleton(nodes, Vec::new()));
    let skeleton = &rig.skeleton;
    let bind = skeleton.bind().to_vec();
    let before = globals(skeleton, &bind);
    let solve = |reach: Reach| {
        let mut pose = bind.clone();
        solve_two_bone(skeleton, &mut pose, &before, [0, 1, 2], &reach).unwrap();
        globals(skeleton, &pose)
    };
    let reach = Reach {
        target: Vec3::new(0.0, -1.5, 0.0),
        // Right below the hip: the knee keeps to the side on which it is.
        pole: Vec3::new(0.0, -3.0, 0.0),
        turn: None,
        weight: 1.0,
    };
    let bent = solve(reach);
    assert!(bent[1].origin().z > 0.6, "{:?}", bent[1]);
    assert_eq!(
        solve(Reach {
            weight: 0.0,
            ..reach
        }),
        before
    );
    let half = solve(Reach {
        weight: 0.5,
        ..reach
    })[1]
        .origin()
        .z;
    assert!(half > before[1].origin().z + 0.1 && half < bent[1].origin().z - 0.1);
    // A target in the hip itself.
    let folded = solve(Reach {
        target: Vec3::ZERO,
        ..reach
    });
    assert!(folded[2].origin().length() < 1e-3);

    let mut squeezed = bind.clone();
    squeezed[0].scale.x = 2.0;
    let e = solve_two_bone(skeleton, &mut squeezed, &before, [0, 1, 2], &reach).unwrap_err();
    assert!(e.contains("squeezed"), "{e}");
    let e = solve_two_bone(skeleton, &mut bind.clone(), &before, [0, 2, 1], &reach).unwrap_err();
    assert!(e.contains("does not hang"), "{e}");
    let bad = Reach {
        pole: Vec3::splat(f32::NAN),
        ..reach
    };
    assert!(solve_two_bone(skeleton, &mut bind.clone(), &before, [0, 1, 2], &bad).is_err());
}

const HIP: f32 = 0.1;

/// Two slightly bent legs whose soles touch the ground. The clip `lift` bends the left one further
/// and lets it down again.
fn biped() -> ModelData {
    let mut nodes = vec![node("pelvis", None, [0.0, 0.05, 0.0])];
    for (side, x) in [("l", HIP), ("r", -HIP)] {
        let top = nodes.len();
        nodes.push(node(&format!("hip_{side}"), Some(0), [x, 0.0, 0.0]));
        nodes.push(node(&format!("knee_{side}"), Some(top), [0.0, -0.4, 0.2]));
        nodes.push(node(
            &format!("ankle_{side}"),
            Some(top + 1),
            [0.0, -0.4, -0.2],
        ));
    }
    let bend = |joint: usize, angle: f32| {
        let turns = [0.0, angle, 0.0].map(|a| Quat::from_rotation_x(a).to_array());
        channel(joint, Property::Rotation, &[0.0, 0.5, 1.0], &turns)
    };
    let lift = vec![bend(1, -0.5), bend(2, 1.0), bend(3, -0.5)];
    let still = channel(0, Property::Scale, &[0.0], &[[1.0; 4]]);
    skeleton(
        nodes,
        vec![clip("stand", 1.0, vec![still]), clip("lift", 1.0, lift)],
    )
}

fn foot(side: &str) -> Foot {
    Foot {
        hip: format!("hip_{side}"),
        knee: format!("knee_{side}"),
        ankle: format!("ankle_{side}"),
        sole: Vec3::new(0.0, -0.1, 0.0),
        pole: Vec3::new(0.0, -0.4, 5.0),
        ..Foot::default()
    }
}

fn key(clip: &str, phase: f32, weight: f32) -> ContactKey {
    ContactKey {
        clip: clip.into(),
        phase,
        weight,
    }
}

fn standing(feet: Vec<Foot>) -> Stage {
    let mut stage = Stage::new(&rig(&biped()));
    stage.world.insert(stage.hero, Animator::new("stand"));
    stage.world.insert(stage.hero, FootPlacement { feet });
    stage
}

/// Where the sole of a foot is.
fn sole(stage: &Stage, ankle: usize) -> DVec3 {
    let place = stage.world.get::<TransformComponent>(stage.hero).unwrap();
    let p = stage.state().globals()[ankle].point(Vec3::new(0.0, -0.1, 0.0));
    place.position + place.rotation.rotate_vec3(p * place.scale).as_dvec3()
}

const LEFT: usize = 3;
const RIGHT: usize = 6;

fn platform(stage: &mut Stage, top: f64, mover: Mover) -> Entity {
    let e = stage.world.spawn();
    let place = DVec3::new(0.5, top - 0.25, 0.5);
    stage
        .world
        .insert(e, TransformComponent::from_position(place));
    let half_extents = Vec3::new(2.0, 0.25, 2.0);
    stage.world.insert(
        e,
        BoxCollider {
            half_extents,
            is_static: true,
        },
    );
    stage.world.insert(e, mover);
    let hero = stage.hero;
    let place = stage.world.get_mut::<TransformComponent>(hero).unwrap();
    place.position.y = top + 0.85;
    e
}

#[test]
fn planted_foot_stays_on_a_moving_platform() {
    let mut stage = standing(vec![foot("l"), foot("r")]);
    let mover = Mover {
        velocity: Vec3::new(0.6, 0.0, -0.3),
        turn: 0.0,
    };
    let platform = platform(&mut stage, 3.0, mover);
    for _ in 0..3 {
        stage.step();
    }
    assert!(stage.state().feet().iter().all(|f| f.is_planted()));
    let at = |stage: &Stage| {
        stage
            .world
            .get::<TransformComponent>(platform)
            .unwrap()
            .position
    };
    let on_it = |stage: &Stage, ankle| (sole(stage, ankle) - at(stage)).as_vec3();
    let before = [LEFT, RIGHT].map(|a| on_it(&stage, a));
    // The body wanders a little on the platform, the feet do not.
    for i in 0..90 {
        stage.body().velocity.x = if i % 30 < 15 { 0.2 } else { -0.2 };
        stage.step();
        for (ankle, before) in [LEFT, RIGHT].into_iter().zip(before) {
            let off = on_it(&stage, ankle) - before;
            assert!(off.length() < 1e-3, "{i}: {off:?}");
        }
    }
    let gone = at(&stage) - DVec3::new(0.5, 2.75, 0.5);
    assert!(gone.length() > 0.9, "it has moved");
    // On a turning one they go round.
    stage.world.insert(
        platform,
        Mover {
            velocity: Vec3::ZERO,
            turn: 20.0,
        },
    );
    stage.step();
    let from = on_it(&stage, LEFT);
    for _ in 0..30 {
        stage.step();
    }
    let turned = Quat::from_rotation_y(10f32.to_radians()).rotate_vec3(from);
    let off = on_it(&stage, LEFT) - turned;
    assert!(off.length() < 2e-3, "{off:?}");
}

#[test]
fn foot_releases_and_waits_for_a_swing() {
    let mut left = foot("l");
    left.contacts = vec![
        key("lift", 0.0, 1.0),
        key("lift", 0.3, 1.0),
        key("lift", 0.4, 0.0),
        key("lift", 0.6, 0.0),
        key("lift", 0.7, 1.0),
        key("lift", 1.0, 1.0),
    ];
    let mut stage = standing(vec![left, foot("r")]);
    stage.step();
    let lock = |stage: &Stage, i: usize| stage.state().feet()[i];
    let here = sole(&stage, LEFT);
    assert!(lock(&stage, 0).is_planted() && lock(&stage, 1).is_planted());
    // Too far away it lets go, and does not take hold again where it is now.
    let hero = stage.hero;
    let shift = |stage: &mut Stage, x: f64| {
        stage
            .world
            .get_mut::<TransformComponent>(hero)
            .unwrap()
            .position
            .x += x;
        stage.step();
    };
    shift(&mut stage, 0.2);
    assert!((sole(&stage, LEFT) - here).as_vec3().length() < 2e-3);
    shift(&mut stage, 0.2);
    for _ in 0..30 {
        stage.step();
        assert!(!lock(&stage, 0).is_planted() && lock(&stage, 0).waits());
        assert!(!lock(&stage, 1).is_planted() && lock(&stage, 1).waits());
    }
    // A clip in which it is lifted sets it free. The other foot has no such clip.
    stage.world.get_mut::<Animator>(hero).unwrap().clip = "lift".into();
    let mut planted = Vec::new();
    for _ in 0..60 {
        stage.step();
        planted.push(lock(&stage, 0).is_planted());
        assert!(lock(&stage, 1).waits());
    }
    let first = planted.iter().position(|p| *p).unwrap();
    assert!(
        planted[..first].len() > 36 && planted[first..].iter().all(|p| *p),
        "{first}"
    );
    // Landing sets everybody free.
    stage.world.get_mut::<Animator>(hero).unwrap().clip = "stand".into();
    stage.body().velocity.y = 3.0;
    stage.step();
    stage.step();
    assert!(!stage.body().grounded);
    assert!(!lock(&stage, 0).is_planted() && !lock(&stage, 1).waits());
    for _ in 0..40 {
        stage.step();
    }
    assert!(stage.body().grounded && lock(&stage, 0).is_planted() && lock(&stage, 1).is_planted());
}

#[test]
fn a_foot_loses_its_support() {
    for case in 0..4 {
        let mut stage = standing(vec![foot("l")]);
        // Something to stand on that is not what holds the character.
        let hero = stage.hero;
        let slab = stage.world.spawn();
        let at = stage.place();
        let place = DVec3::new(at.x + f64::from(HIP) + 0.3, 1.0 - 0.21, at.z);
        stage
            .world
            .insert(slab, TransformComponent::from_position(place));
        let half_extents = Vec3::new(0.31, 0.25, 0.3);
        stage.world.insert(
            slab,
            BoxCollider {
                half_extents,
                is_static: true,
            },
        );
        let body = stage.world.get_mut::<CharacterController>(hero).unwrap();
        body.half_extents.x = 0.05;
        stage.step();
        assert!(stage.state().feet()[0].is_planted(), "case {case}");
        assert!(
            (sole(&stage, LEFT).y - 1.04).abs() < 2e-3,
            "{:?}",
            sole(&stage, LEFT)
        );
        match case {
            0 => drop(stage.world.despawn(slab)),
            1 => drop(stage.world.remove::<BoxCollider>(slab)),
            2 => drop(stage.world.insert(slab, v2_ecs::Inactive)),
            _ => {
                let place = stage.world.get_mut::<TransformComponent>(slab).unwrap();
                place.rotation = Quat::from_rotation_x(1.0);
            }
        }
        stage.step();
        let lock = stage.state().feet()[0];
        assert!(!lock.is_planted() && lock.waits(), "case {case}");
    }
    // The same for a block.
    let mut stage = standing(vec![foot("l")]);
    stage.step();
    assert!(stage.state().feet()[0].is_planted());
    stage.voxels.set_block(IVec3::new(0, 0, 0), BlockId::AIR);
    for (x, z) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        assert!(stage.voxels.is_solid(IVec3::new(x, 0, z)));
    }
    stage.step();
    assert!(!stage.state().feet()[0].is_planted());
}

#[test]
fn a_foot_only_takes_hold_of_near_and_level_ground() {
    let hold = |change: &dyn Fn(&mut Stage, Entity, &mut Foot)| {
        let mut stage = standing(Vec::new());
        let slab = stage.world.spawn();
        let at = stage.place();
        let place = DVec3::new(at.x + f64::from(HIP) + 0.3, 1.0 - 0.2, at.z);
        stage
            .world
            .insert(slab, TransformComponent::from_position(place));
        let half_extents = Vec3::new(0.31, 0.25, 0.3);
        stage.world.insert(
            slab,
            BoxCollider {
                half_extents,
                is_static: true,
            },
        );
        stage.body().half_extents.x = 0.05;
        let mut foot = foot("l");
        change(&mut stage, slab, &mut foot);
        stage
            .world
            .insert(stage.hero, FootPlacement { feet: vec![foot] });
        stage.step();
        stage.state().feet()[0].is_planted()
    };
    let tilt = |stage: &mut Stage, slab, angle: f32| {
        let place = stage.world.get_mut::<TransformComponent>(slab).unwrap();
        place.rotation = Quat::from_rotation_x(angle);
    };
    let raise = |stage: &mut Stage, slab, by: f64| {
        stage
            .world
            .get_mut::<TransformComponent>(slab)
            .unwrap()
            .position
            .y += by;
    };
    assert!(hold(&|_, _, _| {}));
    assert!(hold(&|stage, slab, _| tilt(stage, slab, 0.4)));
    assert!(!hold(&|stage, slab, foot| {
        tilt(stage, slab, 0.4);
        foot.min_up_dot = 0.95;
    }));
    assert!(!hold(&|stage, slab, _| raise(stage, slab, 0.05)));
    assert!(hold(&|stage, slab, foot| {
        raise(stage, slab, 0.05);
        foot.plant_distance = 0.15;
    }));
    assert!(!hold(&|_, _, foot| foot.weight = 0.0));
    // A collider that belongs to the character is no ground.
    for is_own in [false, true] {
        let mut stage = standing(vec![foot("l")]);
        let shoe = stage.world.spawn();
        let at = stage.place() + DVec3::new(f64::from(HIP) + 0.3, 0.0, 0.0);
        let place = DVec3::new(at.x, 0.8, at.z);
        stage
            .world
            .insert(shoe, TransformComponent::from_position(place));
        let collider = BoxCollider {
            half_extents: Vec3::new(0.31, 0.25, 0.3),
            is_static: true,
        };
        stage.world.insert(shoe, collider);
        stage.body().half_extents.x = 0.05;
        if is_own {
            let entity = stage.hero;
            stage.world.insert(shoe, v2_ecs::Parent { entity });
        }
        stage.step();
        let wanted = if is_own { 1.0 } else { 1.05 };
        assert!((sole(&stage, LEFT).y - wanted).abs() < 2e-3, "{is_own}");
    }
}

#[test]
fn a_sole_follows_the_slope() {
    for align in [true, false] {
        let mut stage = standing(vec![Foot { align, ..foot("l") }]);
        let slab = stage.world.spawn();
        let at = stage.place();
        let tilt = Quat::from_rotation_x(0.3);
        let place = TransformComponent {
            position: DVec3::new(at.x + f64::from(HIP) + 0.3, 0.8, at.z),
            rotation: tilt,
            ..TransformComponent::default()
        };
        stage.world.insert(slab, place);
        let half_extents = Vec3::new(0.31, 0.25, 0.3);
        stage.world.insert(
            slab,
            BoxCollider {
                half_extents,
                is_static: true,
            },
        );
        stage.body().half_extents.x = 0.05;
        stage.step();
        assert!(stage.state().feet()[0].is_planted());
        let up = stage.state().globals()[LEFT].axis(1);
        let wanted = if align {
            tilt.rotate_vec3(Vec3::Y)
        } else {
            Vec3::Y
        };
        assert!((up - wanted).length() < 1e-3, "{up:?}");
        // Either way the sole is on the surface.
        let on = tilt
            .conjugate()
            .rotate_vec3((sole(&stage, LEFT) - place.position).as_vec3());
        assert!((on.y - 0.25).abs() < 2e-3, "{on:?}");
    }
}

#[test]
fn a_foot_that_cannot_reach_lets_go() {
    let mut far = foot("l");
    // The leg is not long enough for it.
    far.plant_distance = 0.3;
    let mut stage = standing(vec![far]);
    let hero = stage.hero;
    let animator = stage.world.get_mut::<Animator>(hero).unwrap();
    animator.offset.y = 0.15;
    stage.step();
    let lock = stage.state().feet()[0];
    assert!(!lock.is_planted() && lock.waits());
    let legs = stage.state().globals()[LEFT].origin();
    assert!(
        (legs - Vec3::new(HIP, -0.75, 0.0)).length() < 1e-5,
        "it hangs as in the clip"
    );
}

#[test]
fn contact_weights_follow_the_clip_and_its_fade() {
    let mut left = foot("l");
    left.contacts = vec![
        key("lift", 0.0, 1.0),
        key("lift", 0.5, 0.2),
        key("lift", 1.0, 1.0),
    ];
    let mut stage = standing(vec![left]);
    let hero = stage.hero;
    let height = |stage: &Stage| sole(stage, LEFT).y - 1.0;
    let animator = stage.world.get_mut::<Animator>(hero).unwrap();
    (animator.clip, animator.speed, animator.phase) = ("lift".into(), 0.0, 0.25);
    // Half of the way from 1 to 0.2 is 0.6.
    stage.world.get_mut::<FootPlacement>(hero).unwrap().feet[0].plant_distance = 0.2;
    stage.step();
    assert!(stage.state().feet()[0].is_planted());
    let partial = height(&stage);
    assert!(partial > 0.02 && partial < 0.12, "{partial}");
    // In a fade the weights of both clips are mixed: `stand` has none of its own and stands.
    let animator = stage.world.get_mut::<Animator>(hero).unwrap();
    (animator.clip, animator.fade) = ("stand".into(), 1.0);
    let mut last = partial;
    for _ in 0..59 {
        stage.step();
        let now = height(&stage);
        assert!(now < last + 1e-4 && last - now < 0.02, "{last} {now}");
        last = now;
    }
    assert!(stage.world.has::<CrossFade>(hero) && last < 0.005);
}

#[test]
fn bad_feet_are_refused() {
    let refused = |feet: Vec<Foot>, wanted: &str| {
        let mut stage = standing(feet);
        let problems = stage.try_step();
        assert!(problems[0].contains(wanted), "{problems:?}");
    };
    let bones = |hip: &str, knee: &str, ankle: &str| Foot {
        hip: hip.into(),
        knee: knee.into(),
        ankle: ankle.into(),
        ..foot("l")
    };
    refused(vec![bones("hip_l", "knee_l", "gone")], "no joint `gone`");
    refused(vec![bones("pelvis", "knee_l", "ankle_l")], "does not hang");
    refused(vec![foot("l"), foot("l")], "two feet");
    refused(
        vec![foot("l"), bones("pelvis", "hip_l", "knee_l")],
        "two feet",
    );
    refused(
        vec![bones("pelvis", "hip_r", "knee_r"), foot("l")],
        "two feet",
    );
    let mut left = foot("l");
    left.contacts = vec![key("gone", 0.0, 1.0), key("gone", 1.0, 1.0)];
    refused(vec![left], "no clip `gone`");
    let mut stage = standing(vec![foot("l")]);
    stage.world.remove::<CharacterController>(stage.hero);
    assert!(stage.try_step()[0].contains("need a character"));

    let mut types = v2_ecs::TypeRegistry::new();
    v2_animation::register_animation_types(&mut types);
    let accepts = |feet: Vec<Foot>| {
        let mut world = v2_ecs::World::new();
        let e = world.spawn();
        let value = v2_ecs::Reflect::to_dynamic(&FootPlacement { feet });
        world
            .insert_reflected(&types, e, "anim.feet", &value)
            .is_ok()
    };
    let with = |change: fn(&mut Foot)| {
        let mut foot = foot("l");
        change(&mut foot);
        vec![foot]
    };
    assert!(accepts(vec![foot("l"); 8]) && !accepts(vec![foot("l"); 9]));
    assert!(!accepts(with(|f| f.release_distance = 0.05)));
    assert!(!accepts(with(|f| f.probe_lift = -0.1)));
    assert!(!accepts(with(|f| f.min_up_dot = 1.5)));
    assert!(!accepts(with(|f| f.weight = 2.0)));
    assert!(!accepts(with(|f| f.sole_up = Vec3::ZERO)));
    assert!(!accepts(with(|f| f.contacts = vec![key("a", 0.0, 1.0)])));
    assert!(!accepts(with(
        |f| f.contacts = vec![key("a", 0.1, 1.0), key("a", 1.0, 1.0)]
    )));
    assert!(!accepts(with(
        |f| f.contacts = vec![key("a", 0.0, 1.0), key("a", 0.9, 1.0)]
    )));
    assert!(!accepts(with(|f| {
        f.contacts = [0.0, 0.5, 0.5, 1.0].map(|p| key("a", p, 1.0)).to_vec();
    })));
    assert!(accepts(with(|f| {
        let keys = [("a", 0.0), ("b", 0.0), ("a", 1.0), ("b", 1.0)];
        f.contacts = keys.map(|(c, p)| key(c, p, 1.0)).to_vec();
    })));
}

fn map(rig: &Rig, scale: f32) -> RetargetMap {
    let pair = |j: &v2_animation::Joint| {
        let name = &j.name;
        format!(r#"{{"source": "{name}", "target": "{name}", "translation_scale": {scale}}}"#)
    };
    let pairs: Vec<_> = rig.skeleton.joints.iter().map(pair).collect();
    RetargetMap::parse(&format!(r#"{{"joints": [{}]}}"#, pairs.join(","))).unwrap()
}

#[test]
fn retarget_to_itself_is_identity() {
    let mut rng = Rng(23);
    let source = leg(&mut rng);
    let map = map(&source, 1.0)
        .bind(&source.skeleton, &source.skeleton)
        .unwrap();
    for _ in 0..100 {
        let mut pose = source.skeleton.bind().to_vec();
        for joint in &mut pose {
            joint.translation += rng.vec(1.0);
            joint.rotation = rng.turn();
            joint.scale *= rng.within(0.5, 2.0);
        }
        let mut out = Vec::new();
        map.apply(&source.skeleton, &pose, &source.skeleton, &mut out);
        for (out, pose) in out.iter().zip(&pose) {
            assert!((out.translation - pose.translation).length() < 1e-5);
            assert!((out.scale - pose.scale).length() < 1e-5);
            assert!(out.rotation.dot(pose.rotation).abs() > 1.0 - 1e-5);
        }
    }
}

#[test]
fn retarget_changes_basis_and_scale() {
    // The target has its axes turned by a quarter and is half as large.
    let quarter = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let source = rig(&skeleton(
        vec![node("a", None, [0.0, 2.0, 0.0])],
        Vec::new(),
    ));
    let mut nodes = vec![
        node("b", None, [1.0, 0.0, 0.0]),
        node("rest", Some(0), [0.0, 0.5, 0.0]),
    ];
    nodes[0].rotation = Quat::from_rotation_x(0.5);
    let target = rig(&skeleton(nodes, Vec::new()));
    let [x, y, z, w] = quarter.to_array();
    let map = RetargetMap::parse(&format!(
        r#"{{"joints": [{{"source": "a", "target": "b", "rotation_basis": [{x}, {y}, {z}, {w}],
        "translation_basis": [{x}, {y}, {z}, {w}], "translation_scale": 0.5}}]}}"#
    ));
    let map = map
        .unwrap()
        .bind(&source.skeleton, &target.skeleton)
        .unwrap();
    let pose = [Trs {
        translation: Vec3::new(2.0, 2.0, 0.0),
        rotation: Quat::from_rotation_x(0.8),
        scale: Vec3::splat(3.0),
    }];
    let mut out = Vec::new();
    map.apply(&source.skeleton, &pose, &target.skeleton, &mut out);
    assert!((out[0].translation - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-5);
    // A turn about x of the source is one about y of the target.
    let wanted = Quat::from_rotation_x(0.5) * Quat::from_rotation_y(0.8);
    assert!(out[0].rotation.dot(wanted).abs() > 1.0 - 1e-6);
    assert_eq!(out[0].scale, Vec3::splat(3.0));
    assert_eq!(out[1], target.skeleton.bind()[1]);
}

#[test]
fn retarget_scales_root_motion() {
    let clips = vec![walk("go", 1.0, [2.0, 0.0, 0.0])];
    let source = rig(&skeleton(vec![node("hips", None, [0.0; 3])], clips));
    let nodes = vec![
        node("base", None, [0.0; 3]),
        node("hips", Some(0), [0.0, 1.0, 0.0]),
    ];
    let target = rig(&skeleton(nodes, Vec::new()));
    let quarter = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2).to_array();
    let map = RetargetMap::parse(&format!(
        r#"{{"joints": [{{"source": "hips", "target": "hips", "translation_scale": 0.25,
        "translation_basis": {quarter:?}}}]}}"#
    ));
    let map = Arc::new(
        map.unwrap()
            .bind(&source.skeleton, &target.skeleton)
            .unwrap(),
    );
    let mut stage = Stage::new(&target);
    let skin = Skin {
        source: Some((source, map)),
        ..Skin::new(target)
    };
    stage.world.insert(stage.hero, skin);
    let animator = Animator {
        root_joint: "hips".into(),
        root_x: true,
        ..Animator::new("go")
    };
    stage.world.insert(stage.hero, animator);
    let from = stage.place();
    for _ in 0..60 {
        stage.step();
        assert_eq!(stage.state().globals()[1].origin(), Vec3::Y);
    }
    let way = (stage.place() - from).as_vec3();
    assert!((way - Vec3::new(0.0, 0.0, 0.5)).length() < 1e-2, "{way:?}");
}

#[test]
fn bad_retarget_maps_are_refused() {
    let refused = |text: &str, wanted: &str| {
        let e = RetargetMap::parse(text).expect_err(text);
        assert!(e.contains(wanted), "{text}: {e}");
    };
    let one = |rest: &str| format!(r#"{{"joints": [{{"source": "a", "target": "b"{rest}}}]}}"#);
    assert!(RetargetMap::parse(&one("")).is_ok());
    refused(r#"{"joints": []}"#, "1 to 256");
    refused(r#"{"joints": [], "name": 1}"#, "nothing else");
    refused(&one(r#", "scale": 1"#), "unknown field `scale`");
    refused(&one(r#", "translation_scale": -1"#), "translation_scale");
    refused(
        &one(r#", "translation_scale": 2000000"#),
        "translation_scale",
    );
    refused(&one(r#", "rotation_basis": [0, 0, 1]"#), "four numbers");
    refused(&one(r#", "rotation_basis": [0, 0, 1, 1]"#), "no rotation");
    refused(r#"{"joints": [{"source": "a"}]}"#, "`target` is missing");
    let twice = |a: &str, b: &str| {
        format!(
            r#"{{"joints": [{{"source": "a", "target": "b"}}, {{"source": "{a}", "target": "{b}"}}]}}"#
        )
    };
    refused(&twice("a", "c"), "`a` is there twice");
    refused(&twice("c", "b"), "`b` is there twice");
    let rig = rig(&skeleton(vec![node("a", None, [0.0; 3])], Vec::new()));
    let map = RetargetMap::parse(&one("")).unwrap();
    assert!(
        map.bind(&rig.skeleton, &rig.skeleton)
            .unwrap_err()
            .contains("no joint `b`")
    );
}

/// A new version of the file: the same clip goes on, in the new shape.
#[test]
fn reloaded_model_keeps_its_phase() {
    let still = |name: &str, x: f32| {
        clip(
            name,
            1.0,
            vec![channel(
                0,
                Property::Translation,
                &[0.0],
                &[[x, 0.0, 0.0, 0.0]],
            )],
        )
    };
    let nodes = || vec![node("hips", None, [0.0; 3])];
    let old = rig(&skeleton(nodes(), vec![still("a", 1.0), still("b", 2.0)]));
    let new = rig(&skeleton(nodes(), vec![still("b", 5.0), still("a", 1.0)]));
    let x = |stage: &Stage| stage.state().globals()[0].origin().x;
    for fade in [0.0, 0.5] {
        let mut stage = Stage::new(&old);
        let animator = Animator {
            fade,
            ..Animator::new("b")
        };
        stage.world.insert(stage.hero, animator);
        for _ in 0..20 {
            stage.step();
        }
        assert_eq!(x(&stage), 2.0);
        stage.world.insert(stage.hero, Skin::new(new.clone()));
        stage.step();
        let phase = stage.world.get::<Animator>(stage.hero).unwrap().phase;
        assert!((phase - 21.0 * DT).abs() < 1e-5);
        assert_eq!(stage.state().clip(), Some("b"));
        let wanted = if fade > 0.0 { 2.0 + 3.0 / 30.0 } else { 5.0 };
        assert!((x(&stage) - wanted).abs() < 1e-3, "{}", x(&stage));
        for _ in 0..30 {
            stage.step();
        }
        assert_eq!(x(&stage), 5.0);
        // Another skeleton has nothing to fade from, and a clip may be gone.
        let more = vec![
            node("root", None, [0.0; 3]),
            node("hips", Some(0), [0.0; 3]),
        ];
        let other = rig(&skeleton(more, vec![still("c", 9.0)]));
        stage.world.insert(stage.hero, Skin::new(other));
        assert!(stage.try_step()[0].contains("no clip `b`"));
        stage.world.get_mut::<Animator>(stage.hero).unwrap().clip = "c".into();
        stage.step();
        assert_eq!(x(&stage), 9.0);
        assert!(!stage.world.has::<CrossFade>(stage.hero));
    }
}

#[test]
fn weights_between_keys_start_and_end_gently() {
    let height = |contacts: Vec<ContactKey>, weight: f32| {
        let mut left = foot("l");
        (left.contacts, left.weight, left.plant_distance) = (contacts, weight, 0.2);
        let mut stage = standing(vec![left]);
        let animator = stage.world.get_mut::<Animator>(stage.hero).unwrap();
        (animator.clip, animator.speed, animator.phase) = ("lift".into(), 0.0, 0.25);
        stage.step();
        sole(&stage, LEFT).y
    };
    // A quarter of the way.
    let keys = vec![key("lift", 0.0, 0.0), key("lift", 1.0, 1.0)];
    let gentle = 0.25f32 * 0.25 * (3.0 - 0.5);
    assert!((height(keys, 1.0) - height(Vec::new(), gentle)).abs() < 1e-5);
}

#[test]
fn a_held_foot_lets_go_of_what_gets_far_or_steep() {
    let shifted = |release_distance: f32| {
        let mut left = foot("l");
        left.release_distance = release_distance;
        let mut stage = standing(vec![left]);
        stage.step();
        let place = stage.world.get_mut::<TransformComponent>(stage.hero);
        place.unwrap().position.x += 0.12;
        stage.step();
        stage.state().feet()[0].is_planted()
    };
    assert!(shifted(0.15) && !shifted(0.1));

    let tilted = |min_up_dot: f32| {
        let mut left = foot("l");
        left.min_up_dot = min_up_dot;
        let mut stage = standing(vec![left]);
        let slab = platform(&mut stage, 3.0, Mover::default());
        stage.step();
        assert!(stage.state().feet()[0].is_planted());
        stage.world.remove::<Mover>(slab);
        let place = stage.world.get_mut::<TransformComponent>(slab).unwrap();
        place.rotation = Quat::from_rotation_x(0.1);
        stage.step();
        stage.state().feet()[0].is_planted()
    };
    assert!(tilted(0.98) && !tilted(0.999));
}

#[test]
fn a_swing_within_a_single_step_moves_the_foot_on() {
    let mut left = foot("l");
    let keys = [(0.0, 1.0), (0.49, 1.0), (0.5, 0.0), (0.51, 1.0), (1.0, 1.0)];
    left.contacts = keys.map(|(p, w)| key("stand", p, w)).to_vec();
    let mut stage = standing(vec![left]);
    let animator = stage.world.get_mut::<Animator>(stage.hero).unwrap();
    // 0.05 of the clip each step, and never at the key itself.
    (animator.speed, animator.phase) = (3.0, 0.325);
    stage.step();
    let first = sole(&stage, LEFT);
    let place = stage.world.get_mut::<TransformComponent>(stage.hero);
    place.unwrap().position.x += 0.05;
    for _ in 0..2 {
        stage.step();
        assert!((sole(&stage, LEFT) - first).as_vec3().length() < 1e-3);
    }
    stage.step();
    let moved = (sole(&stage, LEFT) - first).as_vec3();
    assert!(
        (moved - Vec3::new(0.05, 0.0, 0.0)).length() < 1e-3,
        "{moved:?}"
    );
    assert!(stage.state().feet()[0].is_planted());
}

#[test]
fn feet_hold_nothing_in_the_air() {
    let mut stage = standing(vec![foot("l")]);
    stage.step();
    assert!(stage.state().feet()[0].is_planted());
    stage.body().velocity.y = 1.5;
    stage.step();
    assert!(!stage.body().grounded && stage.place().y < 1.95);
    assert!(!stage.state().feet()[0].is_planted());
}

#[test]
fn a_cut_fade_remembers_which_feet_were_up() {
    let mut left = foot("l");
    let up = |clip: &str| [key(clip, 0.0, 0.0), key(clip, 1.0, 0.0)];
    left.contacts = [up("stand"), up("lift")].concat();
    let mut stage = standing(vec![left]);
    let hero = stage.hero;
    stage.world.get_mut::<Animator>(hero).unwrap().fade = 0.5;
    for clip in ["stand", "lift", "stand"] {
        stage.world.get_mut::<Animator>(hero).unwrap().clip = clip.into();
        for _ in 0..4 {
            stage.step();
            assert!(!stage.state().feet()[0].is_planted(), "{clip}");
        }
    }
    let fade = stage.world.get::<CrossFade>(hero).unwrap();
    assert_eq!(fade.from, "", "it starts from a kept pose");
}
