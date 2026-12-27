//! Reading clips, blending them and passing their events.

mod common;

use common::*;
use v2_animation::{
    Animator, Clip, ClipEvent, CrossFade, Joint, NO_CLIP, Player, Playing, Rig, Skeleton, Trs,
};
use v2_assets::{Interpolation, ModelData, Property};
use v2_math::{Affine, Mat4, Quat, Vec3};

fn turned(q: Quat) -> [f32; 4] {
    q.to_array()
}

fn two_joints(channels: Vec<v2_assets::Channel>) -> ModelData {
    let nodes = vec![
        node("root", None, [1.0, 2.0, 3.0]),
        node("tip", Some(0), [0.0, 1.0, 0.0]),
    ];
    skeleton(nodes, vec![clip("move", 2.0, channels)])
}

fn pose_at(rig: &Rig, phase: f32) -> Vec<Trs> {
    let mut out = Vec::new();
    rig.sample(Some(0), phase, &mut out);
    out
}

#[test]
fn clip_holds_ends_and_uses_bind_for_missing_channels() {
    let (a, b) = (Quat::from_rotation_x(0.4), Quat::from_rotation_x(1.2));
    let model = two_joints(vec![
        channel(0, Property::Translation, &[0.5, 1.5], &[[1.0; 4], [3.0; 4]]),
        channel(
            1,
            Property::Rotation,
            &[0.5, 1.5, 2.0],
            &[turned(a), turned(b), turned(a)],
        ),
    ]);
    let rig = rig(&model);
    for phase in [0.0, 0.1, 0.25] {
        let pose = pose_at(&rig, phase);
        assert_eq!(pose[0].translation, Vec3::splat(1.0));
        assert_eq!(pose[1].rotation, a);
        // Nobody moves the tip or turns the root.
        assert_eq!(pose[1].translation, Vec3::Y);
        assert_eq!(pose[0].rotation, Quat::IDENTITY);
    }
    assert_eq!(pose_at(&rig, 0.5)[0].translation, Vec3::splat(2.0));
    let half = pose_at(&rig, 0.5)[1].rotation;
    assert!(half.dot(Quat::from_rotation_x(0.8)) > 1.0 - 1e-6);
    assert_eq!(pose_at(&rig, 0.9)[0].translation, Vec3::splat(3.0));
    assert_eq!(pose_at(&rig, 1.0)[0].translation, Vec3::splat(3.0));
}

/// The usual formula in its other form: a polynomial of the share.
fn hermite(p0: f32, m0: f32, p1: f32, m1: f32, gap: f32, t: f32) -> f32 {
    let (m0, m1) = (m0 * gap, m1 * gap);
    let a = 2.0 * p0 - 2.0 * p1 + m0 + m1;
    let b = 3.0 * p1 - 3.0 * p0 - 2.0 * m0 - m1;
    ((a * t + b) * t + m0) * t + p0
}

#[test]
fn step_and_cubic_match_hand_values() {
    let mut steps = channel(
        0,
        Property::Translation,
        &[0.0, 1.0, 2.0],
        &[[0.0; 4], [1.0; 4], [2.0; 4]],
    );
    steps.interpolation = Interpolation::Step;
    let rig_of = |c: v2_assets::Channel| rig(&two_joints(vec![c]));
    let stepped = rig_of(steps.clone());
    for (phase, x) in [(0.0, 0.0), (0.49, 0.0), (0.5, 1.0), (0.99, 1.0), (1.0, 2.0)] {
        assert_eq!(pose_at(&stepped, phase)[0].translation.x, x);
    }
    let mut cubic = steps;
    cubic.interpolation = Interpolation::Cubic;
    cubic.times = vec![0.5, 2.0];
    // Tangent before, value, tangent after.
    let keys = [9.0, 1.0, -2.0, 4.0, 3.0, 9.0];
    cubic.values = keys.map(|v| [v, 0.0, 0.0, 0.0]).to_vec();
    let rig = rig_of(cubic.clone());
    assert_eq!(pose_at(&rig, 0.0)[0].translation.x, 1.0);
    assert_eq!(pose_at(&rig, 1.0)[0].translation.x, 3.0);
    for i in 0..=20 {
        let time = 0.5 + 1.5 * i as f32 / 20.0;
        let x = pose_at(&rig, time / 2.0)[0].translation.x;
        let wanted = hermite(1.0, -2.0, 3.0, 4.0, 1.5, i as f32 / 20.0);
        assert!((x - wanted).abs() < 1e-5, "{time}: {x} {wanted}");
    }
    cubic.property = Property::Rotation;
    let (a, b) = (
        Quat::from_rotation_y(0.3).to_array(),
        Quat::from_rotation_y(1.0).to_array(),
    );
    cubic.values = vec![
        [0.0; 4],
        a,
        [0.3, 0.0, 0.1, 0.0],
        [0.0, 0.2, 0.0, 0.0],
        b,
        [0.0; 4],
    ];
    let turned = pose_at(&rig_of(cubic), 0.6)[0].rotation;
    assert!((turned.length() - 1.0).abs() < 1e-6);
    let y = hermite(a[1], 0.0, b[1], 0.2, 1.5, 0.7 / 1.5);
    let x = hermite(0.0, 0.3, 0.0, 0.0, 1.5, 0.7 / 1.5);
    assert!((turned.x / turned.y - x / y).abs() < 1e-4);
}

#[test]
fn loop_wraps_and_phase_one_is_the_last_pose() {
    let rig = rig(&skeleton(
        vec![node("root", None, [0.0; 3])],
        vec![walk("go", 0.5, [2.0, 0.0, 0.0])],
    ));
    assert_eq!(pose_at(&rig, 1.0)[0].translation.x, 2.0);
    assert_eq!(pose_at(&rig, 0.0)[0].translation.x, 0.0);
    let mut player = Player {
        now: Playing {
            clip: Some(0),
            phase: 1.0,
            once: false,
        },
        fade: None,
    };
    let moved = player.run(&rig, 0.125, 1.0);
    assert_eq!((moved.now.start, moved.now.end), (1.0, 1.25));
    assert_eq!(player.now.phase, 0.25);
    player.run(&rig, 0.125, 8.0);
    assert_eq!(player.now.phase, 0.25);
    player.now.once = true;
    player.run(&rig, 1.0, 1.0);
    assert_eq!(player.now.phase, 1.0);
    let moved = player.run(&rig, 1.0, 1.0);
    assert_eq!((player.now.phase, moved.now.end), (1.0, 1.0));
    // Rounding of a phase never puts it past the end.
    let mut rng = Rng(7);
    player.now = Playing {
        clip: Some(0),
        ..Playing::default()
    };
    for _ in 0..20_000 {
        let end = player
            .run(&rig, rng.within(0.0, 0.1), rng.within(0.0, 8.0))
            .now
            .end;
        assert!((0.0..1.0).contains(&player.now.phase));
        assert_eq!(end - end.floor(), f64::from(player.now.phase));
    }
}

#[test]
fn bind_pose_palette_is_identity() {
    let mut rng = Rng(3);
    let mut nodes = vec![node("0", None, [0.0; 3])];
    for i in 1..60 {
        let parent = (rng.next() * i as f32) as usize;
        let mut next = node(&i.to_string(), Some(parent), rng.vec(1.0).to_array());
        next.rotation = rng.turn();
        next.scale = Vec3::splat(rng.within(0.8, 1.2));
        nodes.push(next);
    }
    // Children may come before their parents in a file.
    nodes.reverse();
    for node in &mut nodes {
        node.parent = node.parent.map(|p| 59 - p);
    }
    let mut model = skeleton(nodes, Vec::new());
    let mesh = v2_assets::MeshData {
        positions: vec![[0.0; 3]; 3],
        indices: vec![0, 1, 2],
        joints: vec![[0; 4]; 3],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
        ..Default::default()
    };
    model.parts.push(v2_assets::ModelPart { mesh, material: 0 });
    model.nodes[5].parts = 0..1;
    model.nodes[5].skin = Some(0);
    let rig = rig(&model);
    let (mut globals, mut palette) = (Vec::new(), Vec::new());
    rig.skeleton.globals(rig.skeleton.bind(), &mut globals);
    rig.palette(&globals, Affine::IDENTITY, &mut palette);
    assert_eq!(palette.len(), 60);
    for bone in palette {
        let off = bone
            .rows
            .iter()
            .flatten()
            .zip(Affine::IDENTITY.rows.iter().flatten());
        assert!(
            off.into_iter().all(|(a, b)| (a - b).abs() < 1e-5),
            "{bone:?}"
        );
    }
}

fn joint(name: &str, parent: Option<usize>) -> Joint {
    Joint {
        name: name.into(),
        parent,
        bind: Trs::default(),
    }
}

#[test]
fn bad_skeletons_and_clips_are_refused() {
    let good = vec![joint("a", None), joint("b", Some(0))];
    assert!(Skeleton::new(good.clone()).is_ok());
    let refused = |change: fn(&mut Vec<Joint>), wanted: &str| {
        let mut joints = good.clone();
        change(&mut joints);
        let e = Skeleton::new(joints).unwrap_err();
        assert!(e.contains(wanted), "{e}");
    };
    refused(|j| j.clear(), "1 to 256");
    refused(
        |j| j.extend((0..255).map(|i| joint(&i.to_string(), None))),
        "257",
    );
    refused(|j| j[1].name.clear(), "no name");
    refused(|j| j[1].name = "a".into(), "two joints");
    refused(|j| j[0].parent = Some(1), "before its parent");
    refused(|j| j[0].bind.translation.x = f32::NAN, "finite");
    refused(|j| j[0].bind.scale.y = 0.0, "scale is 0");
    refused(|j| j[0].bind.rotation.w = 2.0, "rotation");
    let mut mirrored = good.clone();
    mirrored[0].bind.scale.x = -1.0;
    assert!(Skeleton::new(mirrored).is_ok());

    let skeleton = Skeleton::new(good).unwrap();
    let base = channel(0, Property::Scale, &[0.0, 1.0], &[[1.0; 4]; 2]);
    let refused = |change: &dyn Fn(&mut v2_assets::Animation), wanted: &str| {
        let mut from = clip("c", 1.0, vec![base.clone()]);
        change(&mut from);
        let e = Clip::new(&from, &skeleton, |n| (n < 2).then_some(n)).unwrap_err();
        assert!(e.contains(wanted), "{e}");
    };
    refused(&|c| c.channels[0].times[1] = 0.0, "times");
    refused(&|c| c.channels[0].times[1] = 1.5, "times");
    refused(&|c| c.channels[0].times[0] = -0.5, "times");
    refused(&|c| c.channels[0].values[1][2] = 0.0, "scale is 0");
    refused(&|c| c.channels[0].values[1][2] = f32::INFINITY, "finite");
    refused(&|c| c.channels[0].values.truncate(1), "one value per key");
    refused(&|c| c.channels[0].property = Property::Rotation, "rotation");
    refused(&|c| c.channels.push(c.channels[0].clone()), "two channels");
    refused(&|c| c.channels[0].node = 7, "no joint");
    let one_cubic = |c: &mut v2_assets::Animation| {
        c.channels[0].interpolation = Interpolation::Cubic;
        c.channels[0].times.truncate(1);
        c.channels[0].values = vec![[1.0; 4]; 3];
    };
    refused(&one_cubic, "two keys");
    refused(&|c| c.duration = f32::NAN, "length");

    let mut model = two_joints(Vec::new());
    model.nodes[1].name = "root".into();
    assert!(Rig::new(&model).unwrap_err().contains("two joints"));
    // One pose is a clip as well.
    let still = clip(
        "c",
        0.0,
        vec![channel(0, Property::Scale, &[0.0], &[[2.0; 4]])],
    );
    let still = Clip::new(&still, &skeleton, Some).unwrap();
    assert_eq!(still.duration, f32::EPSILON);
}

#[test]
fn an_unusable_bind_matrix_is_refused() {
    let part = |joints: Vec<[u16; 4]>| v2_assets::ModelPart {
        mesh: v2_assets::MeshData {
            positions: vec![[0.0; 3]; 3],
            indices: vec![0, 1, 2],
            joints,
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
            ..Default::default()
        },
        material: 0,
    };
    let mut model = two_joints(Vec::new());
    model.parts.push(part(vec![[0; 4]; 3]));
    model.nodes[1].parts = 0..1;
    model.nodes[1].skin = Some(0);
    assert!(Rig::new(&model).is_ok());
    for bad in [
        Mat4::from_scale(Vec3::new(1.0, 0.0, 1.0)),
        Mat4 {
            cols: [[1.0; 4]; 4],
        },
    ] {
        model.skins[0].inverse_binds[0] = bad;
        assert!(Rig::new(&model).unwrap_err().contains("bind matrix"));
    }
}

#[test]
fn clip_names_mean_exactly_one_clip() {
    let clips = ["a", "b", "b"].map(|n| walk(n, 1.0, [1.0; 3]));
    let rig = rig(&skeleton(
        vec![node("root", None, [0.0; 3])],
        clips.to_vec(),
    ));
    assert_eq!(rig.clip(""), Ok(Some(0)));
    assert_eq!(rig.clip("a"), Ok(Some(0)));
    assert_eq!(rig.clip(NO_CLIP), Ok(None));
    assert!(rig.clip("b").unwrap_err().contains("several"));
    assert!(rig.clip("c").unwrap_err().contains("no clip"));
}

fn runner() -> ModelData {
    let nodes = vec![
        node("root", None, [0.0; 3]),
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
    skeleton(
        nodes,
        vec![
            turning("a", 1.0, Vec3::X),
            turning("b", 0.7, Vec3::Y),
            turning("c", 1.6, Vec3::Z),
        ],
    )
}

#[test]
fn a_model_without_an_animator_plays_its_first_clip() {
    let mut stage = Stage::new(&rig(&runner()));
    for _ in 0..30 {
        stage.step();
    }
    assert_eq!(stage.state().clip(), Some("a"));
    let up = stage.state().globals()[1].axis(1);
    let phase: f32 = (0..30).map(|_| DT).sum();
    let angle = 1.5 - 1.5 * (phase - 0.4) / 0.6;
    assert!((up - Quat::from_rotation_x(angle).rotate_vec3(Vec3::Y)).length() < 1e-4);
}

#[test]
fn fade_of_quarter_second_ends_after_fifteen_steps() {
    for (seconds, steps) in [
        (0.25, 15),
        (0.05, 3),
        (0.1, 6),
        (0.15, 9),
        (1.0, 60),
        (0.2, 12),
    ] {
        let mut stage = Stage::new(&rig(&runner()));
        let speed = 0.5;
        let fade = Animator {
            fade: seconds,
            speed,
            ..Animator::new("a")
        };
        stage.world.insert(stage.hero, fade);
        for _ in 0..7 {
            stage.step();
        }
        let old = stage.world.get::<Animator>(stage.hero).unwrap().phase;
        assert!((old - 7.0 * DT * speed).abs() < 1e-6);
        stage.world.get_mut::<Animator>(stage.hero).unwrap().clip = "b".into();
        for i in 1..steps {
            stage.step();
            let fade = stage.world.get::<CrossFade>(stage.hero).expect("it fades");
            // The fade goes by the clock on the wall, the clips by theirs.
            assert!((fade.left - (seconds - i as f32 * DT)).abs() < 1e-5);
            assert!((fade.phase - (old + i as f32 * DT * speed)).abs() < 1e-5);
            let now = stage.world.get::<Animator>(stage.hero).unwrap().phase;
            assert!((now - i as f32 * DT * speed / 0.7).abs() < 1e-5);
        }
        stage.step();
        assert!(!stage.world.has::<CrossFade>(stage.hero), "{seconds} s");
    }
}

/// Largest difference between the directions of the arm in two poses.
fn arm(stage: &Stage) -> [Vec3; 2] {
    let arm = stage.state().globals()[1];
    [arm.axis(0), arm.axis(1)]
}

#[test]
fn interrupted_fade_does_not_jump() {
    let mut rng = Rng(11);
    let mut stage = Stage::new(&rig(&runner()));
    let animator = Animator {
        fade: 0.3,
        ..Animator::new("a")
    };
    stage.world.insert(stage.hero, animator);
    stage.step();
    let (mut last, mut cuts, mut wait) = (arm(&stage), 0, 5);
    for _ in 0..3000 {
        wait -= 1;
        if wait == 0 {
            wait = 1 + (rng.next() * 40.0) as i32;
            let wanted = ["a", "b", "c", NO_CLIP][(rng.next() * 4.0) as usize];
            let was = stage.world.get::<CrossFade>(stage.hero).is_some();
            let animator = stage.world.get_mut::<Animator>(stage.hero).unwrap();
            cuts += i32::from(was && animator.clip != wanted);
            animator.clip = wanted.into();
        }
        stage.step();
        let now = arm(&stage);
        let step = (now[0] - last[0]).length().max((now[1] - last[1]).length());
        // The clips turn by up to 5.4 rad/s, and a fade over 18 steps adds up to 3 / 18.
        assert!(step < 0.27, "{step}");
        last = now;
    }
    assert!(cuts > 30, "{cuts}");
}

#[test]
fn a_cut_fade_starts_from_the_pose_on_the_screen() {
    let still = |name: &str, angle: f32| {
        let q = Quat::from_rotation_x(angle).to_array();
        clip(
            name,
            1.0,
            vec![channel(1, Property::Rotation, &[0.0], &[q])],
        )
    };
    let nodes = vec![
        node("root", None, [0.0; 3]),
        node("arm", Some(0), [0.0, 1.0, 0.0]),
    ];
    let clips = vec![still("a", 0.0), still("b", 1.0), still("c", 2.0)];
    let mut stage = Stage::new(&rig(&skeleton(nodes, clips)));
    let animator = Animator {
        fade: 0.5,
        ..Animator::new("a")
    };
    stage.world.insert(stage.hero, animator);
    let angle = |stage: &Stage| {
        let up = stage.state().globals()[1].axis(1);
        up.z.atan2(up.y)
    };
    stage.step();
    let mut last = 0.0;
    for (clip, steps) in [("b", 10), ("c", 10), ("a", 10), ("b", 45)] {
        stage.world.get_mut::<Animator>(stage.hero).unwrap().clip = clip.into();
        for _ in 0..steps {
            stage.step();
            let now = angle(&stage);
            assert!((now - last).abs() < 2.0 / 30.0 + 1e-3, "{last} {now}");
            last = now;
        }
    }
    assert!((last - 1.0).abs() < 1e-5);
}

fn with_events(clip: &str, events: &[(&str, &str, f32)], speed: f32) -> Animator {
    let event = |&(name, clip, phase): &(&str, &str, f32)| ClipEvent {
        name: name.into(),
        clip: clip.into(),
        phase,
    };
    Animator {
        speed,
        events: events.iter().map(event).collect(),
        ..Animator::new(clip)
    }
}

#[test]
fn events_cross_the_seam_in_order() {
    let clips = vec![walk("short", 0.1, [1.0; 3]), walk("long", 2.0, [1.0; 3])];
    let rig = rig(&skeleton(vec![node("root", None, [0.0; 3])], clips));
    let events = [
        ("start", "short", 0.0),
        ("late", "short", 0.9),
        ("also late", "short", 0.9),
        ("end", "short", 1.0),
        ("early", "short", 0.1),
        ("other", "long", 0.0),
        ("other", "long", 0.001),
    ];
    let fired = |stage: &Stage| {
        let animator = stage.world.get::<Animator>(stage.hero).unwrap();
        animator.fired.join(",")
    };
    let cycle = ["early", "late", "also late", "end", "start"];
    // 6 steps make a cycle, at full speed a step is 4/3 of one.
    for speed in [1.0, 8.0] {
        let mut stage = Stage::new(&rig);
        stage
            .world
            .insert(stage.hero, with_events("short", &events, speed));
        let (mut all, mut most) = (Vec::new(), 0);
        for _ in 0..90 {
            stage.step();
            let now = fired(&stage);
            let now: Vec<_> = now.split(',').filter(|e| !e.is_empty()).collect();
            most = most.max(now.len());
            all.extend(now.iter().map(|e| e.to_string()));
        }
        let wanted = cycle.iter().cycle().take(all.len());
        assert!(all.iter().eq(wanted), "{all:?}");
        let cycles = (90.0 * speed / 6.0).round() as usize;
        assert!(
            all.len().abs_diff(cycles * 5) <= 5,
            "{} {cycles}",
            all.len()
        );
        assert_eq!(most > 5, speed > 1.0);
    }
    let mut stage = Stage::new(&rig);
    stage
        .world
        .insert(stage.hero, with_events("short", &events, 0.0));
    stage.step();
    assert_eq!(fired(&stage), "");
    // An event belongs to the step that reaches its phase, and to that one only.
    let exact = with_events("long", &[("half", "long", 0.5)], 1.0);
    stage.world.insert(stage.hero, exact);
    let mut seen = 0;
    for _ in 0..239 {
        stage.step();
        seen += usize::from(!fired(&stage).is_empty());
    }
    assert_eq!(seen, 2);
    // Only the new clip is heard while they fade.
    let mut both = with_events("short", &events, 1.0);
    both.fade = 1.0;
    stage.world.insert(stage.hero, both);
    let mut all = String::new();
    for _ in 0..12 {
        stage.step();
        all += &fired(&stage);
    }
    assert!(all.contains("late") && !all.contains("other"), "{all}");
}

#[test]
fn a_failed_step_changes_nothing() {
    let mut stage = Stage::new(&rig(&runner()));
    let mut animator = with_events("a", &[("hit", "a", 0.2)], 1.0);
    animator.fade = 0.5;
    stage.world.insert(stage.hero, animator);
    for _ in 0..5 {
        stage.step();
    }
    let pose = stage.state().globals().to_vec();
    let animator = |stage: &mut Stage| stage.world.get_mut::<Animator>(stage.hero).unwrap().clone();
    let before = animator(&mut stage);
    for broken in 0..3 {
        let own = stage.world.get_mut::<Animator>(stage.hero).unwrap();
        match broken {
            0 => own.clip = "gone".into(),
            1 => own.events[0].clip = "gone".into(),
            _ => (own.root_joint, own.root_x) = ("gone".into(), true),
        }
        let changed = own.clone();
        let problems = stage.try_step();
        assert!(problems[0].contains("gone"), "{problems:?}");
        assert_eq!(animator(&mut stage), changed);
        assert_eq!(stage.state().globals(), pose);
        assert!(!stage.world.has::<CrossFade>(stage.hero));
        stage.world.insert(stage.hero, before.clone());
    }
    stage.step();
    assert!((animator(&mut stage).phase - before.phase - DT).abs() < 1e-6);
    // An event is told once, also when the next step fails.
    let own = stage.world.get_mut::<Animator>(stage.hero).unwrap();
    own.events[0].phase = own.phase + 1e-3;
    stage.step();
    assert_eq!(animator(&mut stage).fired, ["hit"]);
    let own = stage.world.get_mut::<Animator>(stage.hero).unwrap();
    own.clip = "gone".into();
    stage.try_step();
    assert!(animator(&mut stage).fired.is_empty());
}

#[test]
fn nodes_above_the_joints_keep_names_that_are_free() {
    let nodes = vec![
        node("Armature", None, [0.0; 3]),
        node("hips", Some(0), [0.0, 1.0, 0.0]),
        node("head", Some(1), [0.0, 0.5, 0.0]),
    ];
    let mut model = skeleton(nodes, Vec::new());
    model.skins[0].joints.remove(0);
    model.skins[0].inverse_binds.remove(0);
    let names = |model: &ModelData| {
        let rig = Rig::new(model).unwrap();
        let joints = rig.skeleton.joints.iter();
        joints.map(|j| j.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&model), ["Armature", "hips", "head"]);
    model.nodes[0].name = "head".into();
    assert_eq!(names(&model), ["node 0", "hips", "head"]);
}
