//! What the two ears hear of sources around them.

mod common;
use common::*;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};
use v2_audio::{
    AudioBus, AudioBuses, AudioListener, AudioMixer, AudioSource, Occlusion, Rolloff, occlusion,
};
use v2_ecs::Reflect;
use v2_math::DVec3;

/// Loudness of a constant signal ahead at a distance, without any filter in the way.
fn level(distance: f64, change: impl Fn(&mut AudioSource)) -> f32 {
    let mut stage = Stage::new();
    stage.mixer.register_clip("on", mono(vec![0.01; 480]));
    let e = stage.source("on", DVec3::new(0.0, 0.0, -distance));
    stage.set(e, change);
    let [left, right] = stage.hear(4800);
    assert!((left[4799] - right[4799]).abs() < 1e-7);
    left[4799] / 0.01 / FRAC_1_SQRT_2
}

#[test]
fn default_source_sounds_as_before() {
    // A component that was saved before there were more fields.
    let mut old = AudioSource {
        clip: "hum".into(),
        gain: 0.7,
        ..AudioSource::default()
    };
    let v2_ecs::DynamicValue::Map(mut fields) = old.to_dynamic() else {
        panic!("not a map");
    };
    fields.retain(|name, _| {
        ["clip", "gain", "pitch", "looping", "spatial"].contains(&name.as_str())
            || ["max_distance", "playing"].contains(&name.as_str())
    });
    assert_eq!(fields.len(), 7);
    let mut loaded = AudioSource::default();
    let fields = v2_ecs::DynamicValue::Map(fields);
    loaded.apply_dynamic(&fields).unwrap();
    assert_eq!(loaded, old);
    assert_eq!(loaded.bus, AudioBus::Ambience);

    for distance in [0.5, 3.0, 10.0, 22.0] {
        let heard = level(distance, |s| s.max_distance = 28.0);
        let expected = 1.0 / (1.0 + (distance as f32 / 4.0).powi(2));
        assert!((heard - expected).abs() < 1e-3, "{distance}: {heard}");
    }
    old.gain = 5.0;
}

#[test]
fn linear_and_inverse_match_formulas() {
    for (rolloff, distance, expected) in [
        (Rolloff::Linear, 1.0, 1.0),
        (Rolloff::Linear, 2.0, 1.0),
        (Rolloff::Linear, 6.0, 0.75),
        (Rolloff::Linear, 16.0, 0.125),
        (Rolloff::Linear, 19.0, 0.0),
        (Rolloff::Inverse, 1.5, 1.0),
        (Rolloff::Inverse, 4.0, 0.5),
        (Rolloff::Inverse, 14.0, 2.0 / 14.0),
    ] {
        let heard = level(distance, |s| {
            (s.rolloff, s.min_distance, s.max_distance) = (rolloff, 2.0, 18.0);
        });
        let why = format!("{rolloff:?} {distance}: {heard}");
        assert!((heard - expected).abs() < 1e-3, "{why}");
    }
}

#[test]
fn rolloff_is_continuous_at_max_distance() {
    for rolloff in [Rolloff::Natural, Rolloff::Linear, Rolloff::Inverse] {
        let heard = |distance| {
            level(distance, |s| {
                (s.rolloff, s.max_distance) = (rolloff, 10.0);
            })
        };
        assert!(heard(9.95) < 0.01, "{rolloff:?}");
        assert_eq!(heard(10.0), 0.0);
        let mut last = heard(7.5);
        for i in 1..25 {
            let next = heard(7.5 + 0.1 * i as f64);
            assert!(next <= last && last - next < 0.1, "{rolloff:?} {i}");
            last = next;
        }
    }
}

#[test]
fn moving_source_has_no_clicks() {
    let largest_step = |speed: f64| {
        let mut stage = Stage::new();
        stage.mixer.register_clip("tone", tone(440.0));
        let e = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
        stage.ears().doppler = 0.0;
        let mut out: [Vec<f32>; 2] = Default::default();
        for tick in -60..60 {
            stage.put(e, DVec3::new(tick as f64 / 60.0 * speed, 0.0, -0.5));
            let ears = stage.hear(800);
            out.iter_mut()
                .zip(ears)
                .for_each(|(all, new)| all.extend(new));
        }
        let steps = |ear: &Vec<f32>| {
            let steps = ear.windows(2).map(|w| (w[1] - w[0]).abs());
            steps.fold(0.0, f32::max)
        };
        steps(&out[0]).max(steps(&out[1]))
    };
    // Right at one ear it is louder by up to 3 dB than in the middle.
    let still = largest_step(0.0) * 2.0f32.sqrt();
    for speed in [2.0, 6.0, 15.0] {
        let moving = largest_step(speed);
        assert!(moving < still * 1.15, "{speed}: {moving} {still}");
    }
}

#[test]
fn starting_and_stopping_late_in_a_sound_does_not_click() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("on", mono(vec![0.5; 480]));
    let e = stage.source("on", DVec3::new(0.0, 0.0, -1.0));
    stage.hear(1000);
    stage.set(e, |s| s.playing = false);
    let [left, _] = stage.hear(1000);
    assert_eq!(stage.mixer.active_voice_count(), 0);
    let steps = left.windows(2).map(|w| (w[1] - w[0]).abs());
    assert!(steps.fold(0.0, f32::max) < 0.01);
    assert!(left[0] > 0.2 && left[999] == 0.0);
}

#[test]
fn render_does_not_depend_on_block_size() {
    let render = |sizes: &mut dyn FnMut() -> usize| {
        let mut stage = Stage::new();
        stage.mixer.register_clip("tone", tone(331.0));
        stage.mixer.register_clip("short", mono(vec![0.3; 777]));
        let e = stage.source("tone", DVec3::new(3.0, 1.0, 2.0));
        let once = stage.source("short", DVec3::new(-3.0, 0.0, 2.0));
        stage.set(once, |s| (s.looping, s.pitch) = (false, 0.77));
        let zone = stage.world.spawn();
        stage.put(zone, DVec3::ZERO);
        stage.world.insert(zone, v2_audio::ReverbZone::default());
        let mut out = Vec::new();
        for tick in 0..20 {
            stage.put(e, DVec3::new(3.0 - tick as f64 * 0.2, 1.0, 2.0));
            stage.set(e, |s| s.pitch = 1.0 + tick as f32 * 0.03);
            stage.sync();
            let mut left = 735;
            while left > 0 {
                let n = sizes().clamp(1, left);
                let start = out.len();
                out.resize(start + 2 * n, 0.0);
                stage.mixer.render_stereo(&mut out[start..]);
                left -= n;
            }
        }
        assert!(!stage.is_playing(once));
        out
    };
    let whole = render(&mut || 735);
    assert!(power(&whole) > 1e-3);
    let mut seed = 5u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as usize % 150
    };
    assert!(whole == render(&mut random));
    assert!(whole == render(&mut || 1));
}

/// First frame at which each ear hears a click from that direction.
fn arrivals(at: DVec3, yaw: f32) -> [usize; 2] {
    let mut stage = Stage::new();
    let mut click = vec![0.0; 4800];
    click[100] = 1.0;
    stage.mixer.register_clip("click", mono(click));
    stage.turn(yaw);
    let e = stage.source("click", at);
    stage.set(e, |s| s.min_distance = 200.0);
    let ears = stage.hear(4800);
    ears.map(|ear| {
        let peak = (0..ear.len()).max_by(|&a, &b| ear[a].abs().total_cmp(&ear[b].abs()));
        peak.unwrap()
    })
}

#[test]
fn far_ear_hears_later() {
    let late = (0.0875 / 343.0 * (FRAC_PI_2 + 1.0) * RATE as f32) as usize;
    assert_eq!(late, 31);
    // At exactly 90 degrees nothing reaches the far ear, so a little less.
    let slightly = DVec3::new(2.0, 0.0, -0.2);
    let [left, right] = arrivals(slightly, 0.0);
    assert_eq!(right, 100);
    assert!((left - right).abs_diff(late) <= 3, "{left}");
    let [left, right] = arrivals(DVec3::new(-2.0, 0.0, -0.2), 0.0);
    assert_eq!(left, 100);
    assert!((right - left).abs_diff(late) <= 3, "{right}");
    assert_eq!(arrivals(DVec3::new(0.0, 0.0, -2.0), 0.0), [100, 100]);
    // And it is quieter there, while from below the near one loses something.
    let levels = |y: f64| heard(200.0, DVec3::new(1.0, y, 0.0), |_| {}).map(|x| x / FRAC_1_SQRT_2);
    let ([far_above, near_above], [far_below, near_below]) = (levels(1.0), levels(-1.0));
    let height = std::f32::consts::FRAC_1_SQRT_2 * 1.5;
    assert!((decibels(far_below / far_above) - height).abs() < 0.15);
    assert!((decibels(near_above / near_below) - height).abs() < 0.15);
    // From above it takes longer still.
    let above = arrivals(DVec3::new(1.0, 1.0, 0.0), 0.0)[0];
    let below = arrivals(DVec3::new(1.0, -1.0, 0.0), 0.0)[0];
    assert!(above > below + 6, "{above} {below}");
}

/// Loudness of a tone at both ears.
fn heard(hertz: f32, at: DVec3, change: impl Fn(&mut Stage)) -> [f32; 2] {
    let mut stage = Stage::new();
    stage.mixer.register_clip("tone", tone(hertz));
    let e = stage.source("tone", at);
    // Without air.
    stage.set(e, |s| s.min_distance = 200.0);
    change(&mut stage);
    stage.hear(9600).map(|ear| power(&ear[4800..]))
}

#[test]
fn far_ear_loses_highs() {
    let at = DVec3::new(2.0, 0.0, -1.0);
    let ratio = |hertz| {
        let [left, right] = heard(hertz, at, |_| {});
        decibels(left / right)
    };
    let (low, high) = (ratio(200.0), ratio(6000.0));
    assert!(high < low - 2.5, "{low} {high}");
    let plain = |hertz| {
        let [left, right] = heard(hertz, at, |s| s.ears().binaural = false);
        decibels(left / right)
    };
    assert!((plain(200.0) - plain(6000.0)).abs() < 0.01);
}

#[test]
fn behind_is_duller_than_front() {
    let loss = |hertz, at: DVec3| {
        let [front, _] = heard(hertz, DVec3::new(0.0, 0.0, -2.0), |_| {});
        let [other, _] = heard(hertz, at, |_| {});
        decibels(other / front)
    };
    let behind = DVec3::new(0.0, 0.0, 2.0);
    assert!(loss(200.0, behind) > -0.2);
    assert!(loss(9000.0, behind) < -4.0);
    // The notch at 4.8 kHz takes more than the low-pass below and above it.
    assert!(loss(4800.0, behind) < loss(9000.0, behind) - 5.0);
    let (above, below) = (DVec3::new(0.0, 2.0, 0.0), DVec3::new(0.0, -2.0, 0.0));
    assert!(loss(9000.0, above) < -1.0);
    assert!(loss(9000.0, below) < loss(9000.0, above) - 1.0);
}

#[test]
fn front_has_equal_ears() {
    let play = |binaural| {
        let mut stage = Stage::new();
        stage.mixer.register_clip("tone", tone(3000.0));
        stage.source("tone", DVec3::new(0.0, 0.0, -0.9));
        stage.ears().binaural = binaural;
        stage.hear(4800)
    };
    let [left, right] = play(true);
    assert!(left == right && power(&left) > 1e-3);
    assert!(play(false) == [left, right], "nothing is done to it");
}

#[test]
fn listener_turn_swaps_ears() {
    let at = DVec3::new(2.0, 0.0, 0.0);
    let right = heard(1000.0, at, |_| {});
    let left = heard(1000.0, at, |s| s.turn(PI));
    assert!(right[1] > right[0] * 3.0);
    assert!((right[0] - left[1]).abs() < 1e-4 && (right[1] - left[0]).abs() < 1e-4);
    // Facing it.
    let [l, r] = heard(1000.0, at, |s| s.turn(-FRAC_PI_2));
    assert!((l - r).abs() < 1e-4);
}

#[test]
fn stereo_clips_and_music_keep_their_sides() {
    let mut stage = Stage::new();
    let both = (0..480).flat_map(|_| [0.01, 0.03]).collect();
    let clip = v2_assets::AudioClip {
        sample_rate: RATE,
        channels: 2,
        samples: both,
    };
    stage.mixer.register_clip("both", clip);
    let e = stage.source("both", DVec3::new(50.0, 0.0, 0.0));
    stage.set(e, |s| s.spatial = false);
    let [left, right] = stage.hear(100).map(|e| e[99] / FRAC_1_SQRT_2);
    assert!((left - 0.01).abs() < 1e-5 && (right - 0.03).abs() < 2e-5);
}

/// Frequency that is heard, from the times of the zero crossings.
fn pitch(samples: &[f32]) -> f32 {
    let up = |i: &usize| samples[*i] <= 0.0 && samples[i + 1] > 0.0;
    let crossings: Vec<usize> = (0..samples.len() - 1).filter(up).collect();
    let waves = crossings.len() - 1;
    waves as f32 * RATE as f32 / (crossings[waves] - crossings[0]) as f32
}

#[test]
fn doppler_approach_up_recede_down() {
    let ride = |source: f64, listener: f64, level: f32| {
        let mut stage = Stage::new();
        stage.mixer.register_clip("tone", tone(1000.0));
        stage.ears().doppler = level;
        let e = stage.source("tone", DVec3::ZERO);
        let mut heard = Vec::new();
        for tick in 0..30 {
            let time = tick as f64 / 60.0;
            stage.put(e, DVec3::new(0.0, 0.0, -30.0 + source * time));
            stage.put(stage.listener, DVec3::new(0.0, 0.0, listener * time));
            heard.extend(stage.hear(800).into_iter().next().unwrap());
        }
        pitch(&heard[4800..])
    };
    for (source, listener, level, expected) in [
        (0.0, 0.0, 1.0, 1000.0),
        (30.0, 0.0, 1.0, 1000.0 * 343.0 / 313.0),
        (-30.0, 0.0, 1.0, 1000.0 * 343.0 / 373.0),
        (0.0, -30.0, 1.0, 1000.0 * 373.0 / 343.0),
        (20.0, 20.0, 1.0, 1000.0),
        (30.0, 0.0, 0.0, 1000.0),
        (30.0, 0.0, 0.5, 1000.0 * (1.0 + 0.5 * 30.0 / 313.0)),
    ] {
        let heard = ride(source, listener, level);
        assert!((heard - expected).abs() < 4.0, "{heard} {expected}");
    }
}

#[test]
fn teleport_does_not_chirp() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("tone", tone(1000.0));
    let e = stage.source("tone", DVec3::new(0.0, 0.0, -3.0));
    stage.hear(800);
    stage.put(e, DVec3::new(0.0, 0.0, -9.0));
    assert!((pitch(&stage.hear(800)[0]) - 1000.0).abs() < 5.0);
    stage.put(stage.listener, DVec3::new(0.0, 0.0, 9.0));
    assert!((pitch(&stage.hear(800)[0]) - 1000.0).abs() < 5.0);
}

#[test]
fn what_is_in_the_way_mutes_and_muffles() {
    assert_eq!(occlusion(0, 0), Occlusion(1.0));
    assert_eq!(occlusion(2, 0), Occlusion(0.25));
    assert_eq!(occlusion(9, 0), Occlusion(0.0625));
    assert!((decibels(occlusion(0, 1).0) + 18.0).abs() < 1e-3);
    assert!((decibels(occlusion(1, 2).0) + 36.0).abs() < 1e-3);

    let at = DVec3::new(0.0, 0.0, -2.0);
    let loss = |hertz: f32, gain: f32, is_on: bool| {
        let [open, _] = heard(hertz, at, |_| {});
        let [behind, _] = heard(hertz, at, |s| {
            let sources: Vec<_> = s.world.iter::<AudioSource>().map(|(e, _)| e).collect();
            s.world.insert(sources[0], Occlusion(gain));
            s.ears().occlusion = is_on;
        });
        decibels(behind / open)
    };
    assert!((loss(200.0, 0.5, true) + 6.0).abs() < 0.2);
    assert!((loss(2400.0, 0.5, true) + 9.0).abs() < 0.3, "the cutoff");
    assert!((loss(1200.0, 0.25, true) + 15.0).abs() < 0.3);
    assert!((loss(600.0, 0.0625, true) + 27.0).abs() < 0.3);
    assert!(loss(2400.0, 0.5, false).abs() < 0.01);
}

#[test]
fn air_takes_the_highs_away() {
    let at = |distance: f64, hertz| {
        let mut stage = Stage::new();
        stage.mixer.register_clip("tone", tone(hertz));
        let e = stage.source("tone", DVec3::new(0.0, 0.0, -distance));
        stage.set(e, |s| s.rolloff = Rolloff::Linear);
        decibels(power(&stage.hear(9600)[0][4800..]))
    };
    for distance in [20.0, 60.0] {
        let loss = at(distance, 200.0) - at(distance, 4000.0);
        let expected = 0.0297 * distance as f32;
        assert!((loss - expected).abs() < 0.15, "{distance}: {loss}");
    }
    assert!((at(0.9, 200.0) - at(0.9, 15_000.0)).abs() < 0.01);
}

#[test]
fn buses_scale_what_belongs_to_them() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("on", mono(vec![0.01; 480]));
    let e = stage.source("on", DVec3::ZERO);
    stage.set(e, |s| s.spatial = false);
    let owner = stage.world.spawn();
    let buses = AudioBuses {
        sfx: 0.25,
        music: 0.5,
        ambience: 1.5,
    };
    stage.world.insert(owner, buses);
    for (bus, gain) in [
        (AudioBus::Sfx, 0.25),
        (AudioBus::Music, 0.5),
        (AudioBus::Ambience, 1.5),
    ] {
        stage.set(e, |s| s.bus = bus);
        let heard = stage.hear(500)[0][499] / 0.01 / FRAC_1_SQRT_2;
        assert!((heard - gain).abs() < 1e-3, "{bus:?} {heard}");
    }
}

/// 64 sources that are heard, from quiet to loud.
fn crowd(stage: &mut Stage) -> Vec<v2_ecs::Entity> {
    stage.mixer.register_clip("tone", tone(440.0));
    let all = (0..64).map(|i| {
        let e = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
        stage.set(e, |s| s.gain = 0.1 + i as f32 * 0.01);
        e
    });
    let all = all.collect();
    stage.hear(64);
    assert_eq!(stage.mixer.active_voice_count(), 64);
    all
}

/// Whether a source has a voice: one that plays once ends only then.
fn has_voice(stage: &mut Stage, e: v2_ecs::Entity) -> bool {
    stage.set(e, |s| s.looping = false);
    stage.hear(RATE as usize + 200);
    stage.sync();
    !stage.is_playing(e)
}

#[test]
fn important_voice_replaces_quiet_one() {
    let mut stage = Stage::new();
    let all = crowd(&mut stage);
    // One that is quieter than all has to wait.
    let quiet = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
    stage.set(quiet, |s| s.gain = 0.05);
    assert!(!has_voice(&mut stage, quiet));
    // It matters more now, and the quietest one loses its place.
    stage.set(quiet, |s| s.priority = 1);
    assert!(has_voice(&mut stage, quiet));

    let mut stage2 = Stage::new();
    let all2 = crowd(&mut stage2);
    let loud = stage2.source("tone", DVec3::new(0.0, 0.0, -1.0));
    stage2.sync();
    assert_eq!(stage2.mixer.active_voice_count(), 64);
    assert!(!has_voice(&mut stage2, all2[0]), "the quietest one");
    assert!(has_voice(&mut stage2, loud));
    // One that is not heard at all goes before them, whatever it is worth.
    stage.set(all[40], |s| s.priority = 9);
    stage.put(all[40], DVec3::new(0.0, 0.0, -900.0));
    stage.set(all[0], |s| s.gain = 0.01);
    let fresh = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
    let more = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
    stage.set(more, |s| s.gain = 0.9);
    stage.sync();
    assert!(has_voice(&mut stage, fresh) && has_voice(&mut stage, more));
}

#[test]
fn what_nobody_hears_goes_first() {
    let mut stage = Stage::new();
    let all = crowd(&mut stage);
    for &e in &all {
        stage.set(e, |s| s.priority = 1);
    }
    stage.set(all[40], |s| s.priority = 9);
    stage.put(all[40], DVec3::new(0.0, 0.0, -900.0));
    let fresh = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
    stage.sync();
    assert!(!has_voice(&mut stage, all[40]));
    assert!(has_voice(&mut stage, fresh));
}

#[test]
fn a_loop_has_no_seam() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("two", mono(vec![0.01, 0.03]));
    let e = stage.source("two", DVec3::ZERO);
    stage.set(e, |s| (s.spatial, s.pitch) = (false, 0.5));
    let [left, _] = stage.hear(8);
    for (x, expected) in left.iter().zip([0.01, 0.02, 0.03, 0.02].iter().cycle()) {
        assert!((x / FRAC_1_SQRT_2 - expected).abs() < 1e-5, "{left:?}");
    }
}

#[test]
fn nothing_old_is_heard_after_a_silence() {
    let mut stage = Stage::new();
    let samples = (0..RATE).map(|i| if i < 9_600 { 0.5 } else { 0.0 });
    stage.mixer.register_clip("half", mono(samples.collect()));
    let near = DVec3::new(2.0, 0.0, 1.0);
    let e = stage.source("half", near);
    assert!(power(&stage.hear(4_800)[0]) > 0.01);
    stage.put(e, DVec3::new(900.0, 0.0, 0.0));
    stage.hear(9_600);
    // Now the sound itself is silent.
    stage.put(e, near);
    let ears = stage.hear(4_800);
    assert_eq!(ears.map(|ear| power(&ear)), [0.0; 2]);
}

#[test]
fn the_far_ear_hears_the_end_as_well() {
    let mut stage = Stage::new();
    let mut click = vec![0.0; 100];
    click[99] = 0.5;
    stage.mixer.register_clip("end", mono(click));
    let e = stage.source("end", DVec3::new(2.0, 0.0, -0.2));
    stage.set(e, |s| (s.looping, s.min_distance) = (false, 200.0));
    let [left, right] = stage.hear(400);
    assert!(right[99] > 0.1 && right[100..].iter().all(|&x| x == 0.0));
    assert!(left[..115].iter().all(|&x| x == 0.0) && power(&left[115..]) > 1e-4);
    stage.sync();
    assert!(!stage.is_playing(e));
}

#[test]
fn passing_sounds_do_not_displace_equal_sources() {
    let mut stage = Stage::new();
    let all = crowd(&mut stage);
    stage
        .mixer
        .play_one_shot("tone", 2.0, 1.0, None, AudioBus::Sfx);
    stage.hear(64);
    assert!(has_voice(&mut stage, all[0]));

    let mut stage = Stage::new();
    let all = crowd(&mut stage);
    stage.set(all[7], |s| s.priority = -1);
    stage.hear(64);
    stage
        .mixer
        .play_one_shot("tone", 2.0, 1.0, None, AudioBus::Sfx);
    stage.hear(64);
    assert!(!has_voice(&mut stage, all[7]));
}

#[test]
fn waiting_source_starts_when_a_voice_frees() {
    let mut stage = Stage::new();
    let all = crowd(&mut stage);
    let quiet = stage.source("tone", DVec3::new(0.0, 0.0, -1.0));
    stage.set(quiet, |s| s.gain = 0.05);
    assert!(!has_voice(&mut stage, quiet));
    stage.set(all[3], |s| s.playing = false);
    assert!(has_voice(&mut stage, quiet));
}

#[test]
fn a_mixer_that_nobody_hears_does_not_grow() {
    let mut mixer = AudioMixer::new(RATE);
    let mut stage = Stage::new();
    let e = stage.source("chime", DVec3::ZERO);
    std::mem::swap(&mut mixer, &mut stage.mixer);
    for i in 0..500 {
        stage.set(e, |s| s.playing = i % 2 == 0);
        stage
            .mixer
            .play_one_shot("dig", 1.0, 1.0, None, AudioBus::Sfx);
        stage.sync();
    }
    assert!(stage.mixer.active_voice_count() <= 64);
    stage.hear(64);
    // Numbers that are none silence only their own source.
    let bad = stage.source("chime", DVec3::new(f64::NAN, 0.0, 0.0));
    stage.set(bad, |s| (s.gain, s.pitch) = (f32::NAN, f32::NAN));
    stage.set(e, |s| s.playing = true);
    let [left, _] = stage.hear(4800);
    assert!(left.iter().all(|x| x.is_finite()) && power(&left) > 1e-3);
    let ears = AudioListener::default();
    assert!(ears.binaural && ears.occlusion && ears.doppler == 1.0);
}

#[test]
fn the_next_sound_starts_when_the_last_one_has_just_ended() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("one", mono(vec![0.1; 100]));
    stage.mixer.register_clip("two", mono(vec![0.1; 4_800]));
    let e = stage.source("one", DVec3::new(0.0, 0.0, -1.0));
    stage.set(e, |s| s.looping = false);
    stage.hear(800);
    // Nobody has told the game yet that the first one is over.
    stage.set(e, |s| s.clip = "two".into());
    let [left, _] = stage.hear(800);
    assert!(stage.is_playing(e) && power(&left) > 0.01);
    stage.hear(4_800);
    stage.sync();
    assert!(!stage.is_playing(e));
}

#[test]
fn leaving_the_middle_does_not_click() {
    let mut stage = Stage::new();
    stage.mixer.register_clip("on", mono(vec![0.1; 4_800]));
    let e = stage.source("on", DVec3::new(0.0, 0.0, -1.0));
    stage.set(e, |s| s.min_distance = 200.0);
    let mut out: [Vec<f32>; 2] = Default::default();
    for x in [0.0, -1.0, 0.0, 1.0, 0.0] {
        stage.put(e, DVec3::new(x, 0.0, -1.0));
        let ears = stage.hear(800);
        for (all, new) in out.iter_mut().zip(ears) {
            all.extend(new);
        }
    }
    for ear in &out {
        let steps = ear[800..].windows(2).map(|w| (w[1] - w[0]).abs());
        let largest = steps.fold(0.0, f32::max);
        assert!(largest < 0.1 * 0.7 / 64.0, "{largest}");
    }
}
