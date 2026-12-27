//! Reverb zones: which one is heard and how it sounds.

mod common;
use common::*;
use v2_audio::{AudioMixer, ReverbZone, Room, register_audio_types, room_at};
use v2_ecs::{Active, Entity, Reflect, TransformComponent, TypeRegistry, World};
use v2_math::{DVec3, Quat, Vec3};

fn zone(world: &mut World, at: DVec3, zone: ReverbZone) -> Entity {
    let e = world.spawn();
    world.insert(e, TransformComponent::from_position(at));
    world.insert(e, zone);
    e
}

fn cube(size: f32, wet: f32) -> ReverbZone {
    ReverbZone {
        size: Vec3::splat(size),
        wet,
        ..ReverbZone::default()
    }
}

/// The echo of a click, without the click.
fn echo(rate: u32, room: Room, seconds: f32) -> Vec<f32> {
    let mut mixer = AudioMixer::new(rate);
    mixer.master_gain = 1.0;
    let mut click = vec![0.0; 100];
    click[0] = 1.0;
    let clip = v2_assets::AudioClip {
        sample_rate: rate,
        channels: 1,
        samples: click,
    };
    mixer.register_clip("click", clip);
    mixer.set_room(Some(room));
    mixer.play_one_shot("click", 1.0, 1.0, None, v2_audio::AudioBus::Sfx);
    let mut out = vec![0.0; 2 * (rate as f32 * seconds) as usize];
    mixer.render_stereo(&mut out);
    out.iter().step_by(2).skip(1).copied().collect()
}

#[test]
fn reverb_decays_in_rt60() {
    for rate in [44_100, 48_000] {
        for rt60 in [0.3, 1.0, 3.0] {
            let room = Room {
                rt60,
                wet: 0.5,
                damping: 0.0,
                pre_delay: 0.0,
            };
            let echo = echo(rate, room, rt60 * 0.9);
            // What is still to come at a time (Schroeder), and the line through it.
            let mut left = 0.0f64;
            let mut curve: Vec<f64> = echo
                .iter()
                .rev()
                .map(|&x| {
                    left += x as f64 * x as f64;
                    10.0 * left.log10()
                })
                .collect();
            curve.reverse();
            let time = |down: f64| {
                let level = curve[0] - down;
                curve.iter().position(|&x| x < level).unwrap() as f64 / rate as f64
            };
            let measured = (time(35.0) - time(5.0)) * 2.0;
            let off = measured / rt60 as f64 - 1.0;
            assert!(off.abs() < 0.1, "{rate} {rt60}: {measured}");
        }
    }
}

#[test]
fn damping_and_pre_delay_shape_the_echo() {
    let room = |damping, pre_delay| Room {
        rt60: 1.0,
        wet: 0.5,
        damping,
        pre_delay,
    };
    // Differences between samples are what high tones are made of.
    let highs = |echo: &[f32]| {
        let late = &echo[24_000..40_000];
        let steps: Vec<f32> = late.windows(2).map(|w| w[1] - w[0]).collect();
        power(&steps) / power(late)
    };
    let (open, soft) = (
        echo(48_000, room(0.0, 0.0), 1.0),
        echo(48_000, room(1.0, 0.0), 1.0),
    );
    assert!(highs(&soft) < highs(&open) * 0.3);
    let first = |echo: &[f32]| echo.iter().position(|x| x.abs() > 1e-6).unwrap();
    let late = echo(48_000, room(0.0, 0.1), 1.0);
    assert_eq!(first(&late) - first(&open), 4800);
}

#[test]
fn a_crowd_does_not_make_the_echo_endlessly_loud() {
    let echo = |sounds: usize| {
        let mut mixer = AudioMixer::new(RATE);
        mixer.register_clip("click", mono(vec![1.0, 0.0]));
        mixer.set_room(Some(ReverbZone::default().room()));
        for _ in 0..sounds {
            mixer.play_one_shot("click", 2.0, 1.0, None, v2_audio::AudioBus::Sfx);
        }
        let mut out = vec![0.0; 9_600];
        mixer.render_stereo(&mut out);
        out[4..].to_vec()
    };
    assert!(power(&echo(1)) > 0.0 && echo(1) == echo(9));
}

#[test]
fn another_pre_delay_does_not_click() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("tone", tone(300.0));
    stage.source("tone", DVec3::new(0.0, 0.0, -0.5));
    let room = |pre_delay| ReverbZone {
        pre_delay,
        ..cube(5.0, 1.0)
    };
    let e = zone(&mut stage.world, DVec3::ZERO, room(0.0));
    let largest = |ears: [Vec<f32>; 2]| {
        let steps = ears[0].windows(2).map(|w| (w[1] - w[0]).abs());
        steps.fold(0.0, f32::max)
    };
    stage.hear(24_000);
    // It ends near the top of a wave, and the new delay is half a wave longer.
    let before = largest(stage.hear(4_800 + 128));
    *stage.world.get_mut::<ReverbZone>(e).unwrap() = room(0.105);
    let after = largest(stage.hear(9_600));
    assert!(after < before * 4.0, "{before} {after}");
}

#[test]
fn a_room_has_the_time_of_its_size() {
    let room = ReverbZone::default().room();
    assert!((room.rt60 - 0.404).abs() < 0.01, "{}", room.rt60);
    let tiny = ReverbZone {
        absorption: 0.9,
        ..cube(1.0, 1.0)
    };
    assert!((tiny.room().rt60 - 0.0117).abs() < 1e-3);
    let out_of_range = ReverbZone {
        size: Vec3::new(0.0, 50.0, 4.0),
        absorption: 1.0,
        wet: 2.0,
        damping: -1.0,
        pre_delay: 9.0,
        falloff: -3.0,
    };
    let (mut world, mut types) = (World::new(), TypeRegistry::new());
    register_audio_types(&mut types);
    let e = world.spawn();
    let value = out_of_range.to_dynamic();
    world
        .insert_reflected(&types, e, "audio.reverb_zone", &value)
        .unwrap();
    let expected = ReverbZone {
        size: Vec3::new(1.0, 20.0, 4.0),
        absorption: 0.9,
        wet: 1.0,
        damping: 0.0,
        pre_delay: 0.25,
        falloff: 0.0,
    };
    assert_eq!(world.get(e), Some(&expected));
}

#[test]
fn smallest_zone_wins() {
    let mut world = World::new();
    let wet = |world: &World, x: f64| room_at(world, DVec3::new(x, 0.0, 0.0)).map(|r| r.wet);
    assert_eq!(wet(&world, 0.0), None);
    zone(&mut world, DVec3::ZERO, cube(10.0, 0.1));
    zone(&mut world, DVec3::new(1.0, 0.0, 0.0), cube(4.0, 0.2));
    zone(&mut world, DVec3::ZERO, cube(20.0, 0.3));
    assert_eq!(wet(&world, 0.0), Some(0.2));
    assert_eq!(wet(&world, -2.0), Some(0.1), "only near the small one");
    assert_eq!(wet(&world, 9.0), Some(0.3));
}

#[test]
fn falloff_reaches_zero() {
    let mut world = World::new();
    zone(&mut world, DVec3::ZERO, cube(4.0, 0.8));
    let wet = |world: &World, x: f64| {
        let room = room_at(world, DVec3::new(x, 0.0, 0.0));
        room.map_or(0.0, |r| r.wet)
    };
    assert_eq!(wet(&world, 2.0), 0.8);
    assert!((wet(&world, 3.0) - 0.4).abs() < 1e-6);
    assert!(wet(&world, 3.99) < 0.001);
    assert_eq!(wet(&world, 4.0), 0.0);
    // Between two of them the one counts that is nearer in terms of its own falloff.
    let wide = ReverbZone {
        falloff: 20.0,
        ..cube(4.0, 0.6)
    };
    zone(&mut world, DVec3::new(8.0, 0.0, 0.0), wide);
    assert!(wet(&world, 3.2) > 0.5);
    assert!(wet(&world, 2.1) > 0.75);
}

#[test]
fn turned_zone_contains_by_its_axes() {
    let mut world = World::new();
    let long = ReverbZone {
        size: Vec3::new(2.0, 2.0, 12.0),
        falloff: 0.0,
        ..ReverbZone::default()
    };
    let e = zone(&mut world, DVec3::ZERO, long);
    let (x, z) = (DVec3::new(5.0, 0.0, 0.0), DVec3::new(0.0, 0.0, 5.0));
    assert!(room_at(&world, z).is_some() && room_at(&world, x).is_none());
    let tr = world.get_mut::<TransformComponent>(e).unwrap();
    tr.rotation = Quat::from_euler_yxz(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
    tr.scale = Vec3::splat(9.0);
    assert!(room_at(&world, x).is_some() && room_at(&world, z).is_none());
}

#[test]
fn zone_change_keeps_voices() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("on", mono(vec![0.1; 480]));
    let e = stage.source("on", DVec3::new(0.0, 0.0, -0.5));
    zone(&mut stage.world, DVec3::ZERO, cube(6.0, 0.5));
    let small = zone(&mut stage.world, DVec3::new(20.0, 0.0, 0.0), cube(5.0, 0.4));
    stage.hear(24_000);
    let with_echo = stage.hear(100)[0][99];
    stage.put(small, DVec3::ZERO);
    let [left, _] = stage.hear(4800);
    let steps = left.windows(2).map(|w| (w[1] - w[0]).abs());
    assert!(steps.fold(0.0, f32::max) < 0.02, "neither stops");
    assert_eq!(stage.mixer.active_voice_count(), 1);
    // The echo goes on when its sound has ended, and with the zone it is over.
    stage.set(e, |s| s.playing = false);
    let [tail, _] = stage.hear(2000);
    assert!(power(&tail[500..]) > with_echo * 0.01);
    let zones: Vec<_> = stage.world.iter::<ReverbZone>().map(|(e, _)| e).collect();
    for zone in zones {
        stage.world.despawn(zone);
    }
    let [end, _] = stage.hear(1000);
    assert_eq!(power(&end[128..]), 0.0);
    // Nothing of it comes back.
    zone(&mut stage.world, DVec3::ZERO, cube(6.0, 1.0));
    assert_eq!(power(&stage.hear(9600)[0]), 0.0);
}

#[test]
fn wet_zero_equals_dry_bits() {
    let play = |wet: Option<f32>, send: f32| {
        let mut stage = Stage::new();
        stage.mixer.register_clip("tone", tone(700.0));
        let e = stage.source("tone", DVec3::new(1.0, 0.0, 1.0));
        stage.set(e, |s| s.reverb = send);
        if let Some(wet) = wet {
            zone(&mut stage.world, DVec3::ZERO, cube(6.0, wet));
        }
        stage.hear(9600)
    };
    let dry = play(None, 1.0);
    assert!(dry == play(Some(0.0), 1.0));
    assert!(dry == play(Some(0.5), 0.0), "it keeps out of the room");
    assert!(dry != play(Some(0.5), 1.0));
}

#[test]
fn reverb_stays_finite_after_full_scale_noise() {
    let mut stage = Stage::new();
    let mut seed = 1u32;
    let noise = (0..RATE).map(|_| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    });
    stage.mixer.register_clip("noise", mono(noise.collect()));
    for x in [-1.0, 0.0, 1.0] {
        let e = stage.source("noise", DVec3::new(x, 0.0, 0.0));
        stage.set(e, |s| s.gain = 2.0);
    }
    let loud = ReverbZone {
        absorption: 0.1,
        damping: 0.0,
        ..cube(20.0, 1.0)
    };
    zone(&mut stage.world, DVec3::ZERO, loud);
    for second in 0..60 {
        let [left, right] = stage.hear(RATE as usize);
        let is_good = |x: &f32| x.is_finite() && x.abs() <= 1.0;
        assert!(left.iter().chain(&right).all(is_good));
        assert!(power(&left) > 0.1, "{second}");
    }
}

/// Switches an object off or on like the engine does before every sync.
fn switch(stage: &mut Stage, e: Entity, on: bool) {
    stage.world.insert(e, Active { on });
    stage.world.sync_active();
}

#[test]
fn what_is_switched_off_is_not_heard() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("tone", tone(440.0));
    let source = stage.source("tone", v2_math::DVec3::new(0.0, 0.0, -2.0));
    let level = |stage: &mut Stage| {
        stage.hear(4_800);
        power(&stage.hear(4_800)[0])
    };
    let loud = level(&mut stage);
    assert!(loud > 1e-3);
    switch(&mut stage, source, false);
    assert_eq!(level(&mut stage), 0.0);
    assert!(stage.is_playing(source), "it goes on when it is on again");
    switch(&mut stage, source, true);
    assert!(level(&mut stage) > 0.5 * loud);

    // Ears that are off leave the place to others.
    let other = stage.world.spawn();
    stage.put(other, v2_math::DVec3::new(0.0, 0.0, 100.0));
    stage
        .world
        .insert(other, v2_audio::AudioListener::default());
    let ears = |stage: &Stage| v2_audio::active_listener(&stage.world).map(|l| l.0);
    let (first, listener) = (ears(&stage), stage.listener);
    assert_eq!(first, Some(listener));
    switch(&mut stage, listener, false);
    assert_eq!(ears(&stage), Some(other));
}

#[test]
fn a_room_that_is_switched_off_has_no_echo() {
    let mut stage = Stage::new();
    let hall = zone(&mut stage.world, DVec3::ZERO, cube(20.0, 0.5));
    assert!(room_at(&stage.world, DVec3::ZERO).is_some());
    switch(&mut stage, hall, false);
    assert!(room_at(&stage.world, DVec3::ZERO).is_none());
}

#[test]
fn a_new_world_begins_without_the_echo_of_the_last_one() {
    let mut mixer = AudioMixer::new(RATE);
    mixer.register_clip("tone", tone(440.0));
    let room = Room {
        rt60: 3.0,
        wet: 0.5,
        damping: 0.0,
        pre_delay: 0.0,
    };
    mixer.set_room(Some(room));
    mixer.bus_gains = [1.0; 3];
    mixer.play_one_shot("tone", 1.0, 1.0, None, v2_audio::AudioBus::Sfx);
    let mut out = vec![0.0; 2 * 4_801];
    mixer.render_stereo(&mut out);
    assert!(power(&out) > 1e-3);
    mixer.start_over();
    mixer.set_room(Some(room));
    mixer.render_stereo(&mut out);
    assert_eq!(power(&out), 0.0);
    assert_eq!(mixer.bus_gains, AudioMixer::new(RATE).bus_gains);
    assert!(mixer.has_clip("tone"));
}
