//! Clips that move their character, and characters that choose their clips.

mod common;

use common::*;
use v2_animation::{Animator, CrossFade, Locomotion, Moved, Player, Playing, Rig, Root, Step};
use v2_assets::{ModelData, Property};
use v2_ecs::{Inactive, Parent, TransformComponent};
use v2_math::{IVec3, Quat, Vec3};
use v2_physics::CharacterController;
use v2_world::BlockId;

fn walker(clips: Vec<v2_assets::Animation>) -> ModelData {
    let nodes = vec![
        node("hips", None, [0.0, 1.0, 0.0]),
        node("head", Some(0), [0.0, 0.7, 0.0]),
    ];
    skeleton(nodes, clips)
}

fn moving(rng: &mut Rng, name: &str) -> v2_assets::Animation {
    let seconds = rng.within(0.6, 1.5);
    let times = [0.0, seconds * 0.3, seconds * 0.8, seconds];
    let keys = [0; 4].map(|_| rng.vec(2.0).extend(0.0).to_array());
    clip(
        name,
        seconds,
        vec![channel(0, Property::Translation, &times, &keys)],
    )
}

/// Runs clips that change at some steps, each of which is cut into `parts`.
fn travel(rig: &Rig, root: &Root, changes: &[(u32, usize, f32)], speed: f32, parts: u32) -> Vec3 {
    let mut player = Player {
        now: Playing {
            clip: Some(0),
            ..Playing::default()
        },
        fade: None,
    };
    let mut sum = Vec3::ZERO;
    for step in 0..240 {
        if let Some(&(_, clip, fade)) = changes.iter().find(|c| c.0 == step) {
            let clip = Some(clip);
            player.change(Playing { clip, ..player.now }, fade, false);
            player.now.phase = 0.0;
        }
        for _ in 0..parts {
            let moved = player.run(rig, DT / parts as f32, speed);
            sum += root.motion(rig, &moved).by;
        }
    }
    sum
}

#[test]
fn root_motion_sums_to_clip_displacement() {
    let mut rng = Rng(5);
    for _ in 0..100 {
        let clips = ["a", "b", "c"].map(|n| moving(&mut rng, n)).to_vec();
        let rig = rig(&walker(clips));
        let root = Root {
            joint: 0,
            axes: [true, false, true],
            turn: None,
        };
        let speed = rng.within(0.0, 3.0);
        // One clip alone gives exactly the way between its phases.
        let way = travel(&rig, &root, &[], speed, 1);
        let mut player = Player {
            now: Playing {
                clip: Some(0),
                ..Playing::default()
            },
            fade: None,
        };
        for _ in 0..240 {
            player.run(&rig, DT, speed);
        }
        let at = |phase| rig.clips[0].joint(&rig.skeleton, 0, phase).translation;
        let cycles = (240.0 * DT * speed / rig.clips[0].duration - player.now.phase).round();
        let wanted = (at(1.0) - at(0.0)) * cycles + at(player.now.phase) - at(0.0);
        let error = way - Vec3::new(wanted.x, 0.0, wanted.z);
        assert!(error.length() < 2e-3, "{error:?}");

        // With fades it is what much shorter steps come to.
        let mut changes = Vec::new();
        for at in [20, 55, 63, 120, 170] {
            let clip = (rng.next() * 3.0) as usize;
            changes.push((at + (rng.next() * 8.0) as u32, clip, rng.within(0.2, 0.8)));
        }
        let coarse = travel(&rig, &root, &changes, speed, 1);
        let fine = travel(&rig, &root, &changes, speed, 50);
        let error = (coarse - fine).length();
        assert!(error < 0.05, "{error} {coarse:?} {fine:?} {changes:?}");
        assert_eq!(coarse.y, 0.0);
    }
}

#[test]
fn a_step_of_several_cycles_counts_them_all() {
    let rig = rig(&walker(vec![walk("a", 0.01, [1.0, 0.0, 0.0])]));
    let root = Root {
        joint: 0,
        axes: [true; 3],
        turn: None,
    };
    let mut player = Player {
        now: Playing {
            clip: Some(0),
            ..Playing::default()
        },
        fade: None,
    };
    for cycles in [0.5, 1.4, 4.7, 9.1] {
        let moved = player.run(&rig, 0.01, cycles);
        let way = root.motion(&rig, &moved).by.x;
        assert!((way - cycles).abs() < 1e-4, "{way} {cycles}");
    }
}

#[test]
fn a_fade_weighs_the_ways_of_both_clips() {
    let rig = rig(&walker(vec![
        walk("a", 1.0, [1.0, 0.0, 0.0]),
        walk("b", 1.0, [0.0, 0.0, 2.0]),
    ]));
    let root = Root {
        joint: 0,
        axes: [true; 3],
        turn: None,
    };
    let playing = |clip| Playing {
        clip: Some(clip),
        ..Playing::default()
    };
    let mut player = Player {
        now: playing(0),
        fade: None,
    };
    player.change(playing(1), 0.5, false);
    // The fade takes the first half of a step of a second.
    let moved = player.run(&rig, 1.0, 1.0);
    assert_eq!((moved.faded, moved.weights), (0.5, [0.0, 1.0]));
    let by = root.motion(&rig, &moved).by;
    assert!(
        (by - Vec3::new(0.25, 0.0, 0.5 + 1.0)).length() < 1e-5,
        "{by:?}"
    );
    // A kept pose does not go anywhere.
    player.change(playing(0), 0.5, false);
    player.run(&rig, 0.1, 1.0);
    assert!(player.change(playing(1), 0.5, false));
    let by = root.motion(&rig, &player.run(&rig, 0.25, 1.0)).by;
    assert!(
        (by - Vec3::new(0.0, 0.0, 0.5 * 0.25)).length() < 1e-5,
        "{by:?}"
    );
    assert_eq!(root.motion(&rig, &Moved::default()), Step::default());
}

fn root_animator(clip: &str) -> Animator {
    Animator {
        root_joint: "hips".into(),
        root_x: true,
        root_z: true,
        ..Animator::new(clip)
    }
}

#[test]
fn root_motion_moves_the_character_and_not_the_model() {
    let model = walker(vec![walk("go", 1.0, [3.0, 0.5, 0.0])]);
    let mut stage = Stage::new(&rig(&model));
    stage.world.insert(stage.hero, root_animator("go"));
    // The object is turned and twice as large.
    let place = stage
        .world
        .get_mut::<TransformComponent>(stage.hero)
        .unwrap();
    place.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    place.scale = Vec3::splat(2.0);
    let from = stage.place();
    for _ in 0..90 {
        stage.step();
        let hips = stage.state().globals()[0].origin();
        assert_eq!((hips.x, hips.z), (0.0, 0.0));
        let phase = stage.world.get::<Animator>(stage.hero).unwrap().phase;
        // The clip starts in the middle of the model, only x and z are held at the bind place.
        assert!((hips.y - 0.5 * phase).abs() < 1e-5);
    }
    let way = (stage.place() - from).as_vec3();
    assert!((way - Vec3::new(0.0, 0.0, -9.0)).length() < 1e-2, "{way:?}");
}

#[test]
fn root_motion_is_stopped_by_a_wall() {
    let mut stage = Stage::new(&rig(&walker(vec![walk("go", 1.0, [3.0, 0.0, 0.0])])));
    for z in -3..=3 {
        for y in 1..4 {
            stage.voxels.set_block(IVec3::new(3, y, z), BlockId::BRICK);
        }
    }
    stage.world.insert(stage.hero, root_animator("go"));
    for _ in 0..180 {
        stage.step();
    }
    let x = stage.place().x;
    assert!((x - (3.0 - 0.32)).abs() < 0.02, "{x}");
    assert!(stage.body().grounded);
}

#[test]
fn a_root_joint_can_lift_the_character() {
    let up = walk("up", 1.0, [0.0, 2.0, 0.0]);
    let mut stage = Stage::new(&rig(&walker(vec![up])));
    let animator = Animator {
        root_joint: "hips".into(),
        root_y: true,
        ..Animator::new("up")
    };
    stage.world.insert(stage.hero, animator);
    let from = stage.place();
    stage.body().velocity.x = 1.0;
    for _ in 0..60 {
        stage.step();
    }
    let way = (stage.place() - from).as_vec3();
    // What the game wants sideways stays.
    assert!((way - Vec3::new(1.0, 2.0, 0.0)).length() < 0.03, "{way:?}");
}

#[test]
fn a_turning_root_leads_the_character_along_a_curve() {
    // Eight steps ahead and to the left, always in the direction of the look.
    let turn = |i: usize| i as f32 * std::f32::consts::FRAC_PI_4 / 8.0;
    let mut at = Vec3::ZERO;
    let (mut places, mut turns) = (Vec::new(), Vec::new());
    for i in 0..=8 {
        places.push(at.extend(0.0).to_array());
        turns.push(Quat::from_rotation_y(turn(i)).to_array());
        at += Quat::from_rotation_y(turn(i)).rotate_vec3(Vec3::Z) * 0.25;
    }
    let times: Vec<_> = (0..=8).map(|i| i as f32 / 8.0).collect();
    let channels = vec![
        channel(0, Property::Translation, &times, &places),
        channel(0, Property::Rotation, &times, &turns),
    ];
    let model = walker(vec![clip("curve", 1.0, channels)]);
    let mut stage = Stage::new(&rig(&model));
    let animator = Animator {
        root_turn: true,
        ..root_animator("curve")
    };
    stage.world.insert(stage.hero, animator);
    let from = stage.place();
    // Eight times 45 degrees come round to where it began.
    for i in 1..=480 {
        stage.step();
        let hips = stage.state().globals()[0];
        assert!(
            (hips.axis(2) - Vec3::Z).length() < 1e-4,
            "the model turns as well"
        );
        if i == 60 {
            let way = (stage.place() - from).as_vec3();
            assert!((way - Vec3::from([places[8][0], 0.0, places[8][2]])).length() < 0.02);
            let yaw = stage.body().yaw;
            assert!((yaw - turn(8)).abs() < 1e-3, "{yaw}");
        }
    }
    let way = (stage.place() - from).as_vec3();
    assert!(way.length() < 0.05, "{way:?}");
    let look = stage
        .world
        .get::<TransformComponent>(stage.hero)
        .unwrap()
        .rotation;
    assert!(look.rotate_vec3(Vec3::Z).z > 0.999);
}

#[test]
fn root_motion_that_cannot_work_is_reported() {
    let model = walker(vec![walk("go", 1.0, [3.0, 0.0, 0.0])]);
    let mut stage = Stage::new(&rig(&model));
    let mut animator = root_animator("go");
    animator.root_joint = "head".into();
    stage.world.insert(stage.hero, animator);
    assert!(stage.try_step()[0].contains("above the root joint moves"));
    stage.world.insert(stage.hero, root_animator("go"));
    stage.step();
    stage.world.remove::<CharacterController>(stage.hero);
    assert!(stage.try_step()[0].contains("needs a character"));
}

/// The table of behaviour 20: grounded, velocity and what is played.
#[test]
fn locomotion_picks_the_clip() {
    let still = |name: &str| {
        clip(
            name,
            1.0,
            vec![channel(0, Property::Scale, &[0.0], &[[1.0; 4]])],
        )
    };
    let clips = ["idle", "walk", "jump", "fall"].map(still).to_vec();
    let mut stage = Stage::new(&rig(&walker(clips)));
    let ways = Locomotion {
        idle: "idle".into(),
        moving: "walk".into(),
        rising: "jump".into(),
        falling: "fall".into(),
        speed_threshold: 0.5,
        fade: 0.2,
    };
    stage.world.insert(stage.hero, ways);
    stage.world.insert(stage.hero, Animator::default());
    let hero = stage.hero;
    let mut pick = |grounded: bool, v: [f32; 3], jump_speed: f32| {
        let cc = stage.body();
        (cc.grounded, cc.velocity, cc.jump_speed) = (grounded, v.into(), jump_speed);
        let problems = v2_animation::animate(&mut stage.world, DT);
        assert!(problems.is_empty(), "{problems:?}");
        stage.world.get::<Animator>(hero).unwrap().clip.clone()
    };
    for (grounded, v, clip) in [
        (true, [0.0, 0.0, 0.0], "idle"),
        (true, [0.5, 0.0, 0.0], "idle"),
        (true, [0.4, 0.0, 0.4], "walk"),
        (true, [0.0, -3.0, 0.0], "idle"),
        (true, [3.0, 8.2, 0.0], "jump"),
        (false, [3.0, 8.0, 0.0], "jump"),
        (false, [3.0, 0.1, 0.0], "jump"),
        (false, [3.0, 0.0, 0.0], "fall"),
        (false, [0.0, -1.0, 0.0], "fall"),
        (true, [0.0, 0.0, -0.6], "walk"),
    ] {
        assert_eq!(pick(grounded, v, 8.2), clip, "{grounded} {v:?}");
    }
    // Who cannot jump is lifted by something else.
    assert_eq!(pick(true, [0.0, 3.0, 0.0], 0.0), "idle");
    assert_eq!(stage.world.get::<CrossFade>(hero).unwrap().length, 0.2);

    // The body may be above the model.
    let model = stage.world.spawn();
    let ways = stage.world.remove::<Locomotion>(hero).unwrap();
    stage.world.insert(model, ways);
    let animator = stage.world.remove::<Animator>(hero).unwrap();
    let skin = stage.world.remove::<v2_animation::Skin>(hero).unwrap();
    stage.world.insert(model, animator);
    stage.world.insert(model, skin);
    stage.world.insert(model, TransformComponent::default());
    let middle = stage.world.spawn();
    stage.world.insert(model, Parent { entity: middle });
    let now = |stage: &mut Stage| {
        v2_animation::animate(&mut stage.world, DT);
        stage.world.get::<Animator>(model).unwrap().clip.clone()
    };
    stage.body().velocity = Vec3::new(2.0, 0.0, 0.0);
    assert_eq!(now(&mut stage), "idle", "it hangs on nothing yet");
    stage.world.insert(middle, Parent { entity: hero });
    assert_eq!(now(&mut stage), "walk");
    // Every clip of it has to be there, also before it is needed.
    stage.world.get_mut::<Locomotion>(model).unwrap().falling = "gone".into();
    assert!(v2_animation::animate(&mut stage.world, DT)[0].contains("gone"));
}

#[test]
fn what_is_switched_off_stands_still() {
    let mut stage = Stage::new(&rig(&walker(vec![walk("go", 1.0, [3.0, 0.0, 0.0])])));
    stage.world.insert(stage.hero, root_animator("go"));
    stage.world.insert(stage.hero, Inactive);
    let from = stage.place();
    for _ in 0..10 {
        stage.step();
    }
    assert_eq!(stage.world.get::<Animator>(stage.hero).unwrap().phase, 0.0);
    assert_eq!(stage.place(), from);
    stage.world.remove::<Inactive>(stage.hero);
    stage.step();
    assert!(stage.world.get::<Animator>(stage.hero).unwrap().phase > 0.0);
}

/// A jump from rest, seen from the step in which the game gives the speed for it.
#[test]
fn a_jump_is_seen_from_its_first_step() {
    let clips = ["idle", "walk", "jump", "fall"]
        .map(|n| walk(n, 1.0, [0.0; 3]))
        .to_vec();
    let mut stage = Stage::new(&rig(&walker(clips)));
    let ways = Locomotion {
        idle: "idle".into(),
        moving: "walk".into(),
        rising: "jump".into(),
        falling: "fall".into(),
        ..Locomotion::default()
    };
    stage.world.insert(stage.hero, ways);
    stage.world.insert(stage.hero, Animator::default());
    for _ in 0..5 {
        stage.step();
        assert_eq!(stage.state().clip(), Some("idle"));
    }
    stage.body().velocity.y = 8.2;
    let mut seen = Vec::new();
    for _ in 0..90 {
        stage.step();
        let now = stage.state().clip().unwrap().to_string();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert_eq!(seen, ["jump", "fall", "idle"]);
}
