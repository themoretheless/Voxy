//! Self-written audio engine: reflected components, procedural SFX synthesis, a safe polyphonic
//! mixer with hearing in space, rooms and streamed clips, and optional `cpal` output with headless
//! fallback.

mod components;
mod device;
mod filter;
mod mixer;
mod reverb;
mod ring;
mod space;
mod stream;
mod synth;
mod voice;

pub use components::{
    AudioBus, AudioBuses, AudioListener, AudioSource, Occlusion, PlaySoundEvent, ReverbZone,
    Rolloff, register_audio_types, spawn_sfx,
};
pub use device::AudioEngine;
pub use mixer::{AudioMixer, Progress, active_listener, is_builtin_clip, sync_audio_world};
pub use reverb::Room;
pub use space::{occlusion, room_at};
pub use stream::Sound;
pub use synth::{synth_chime, synth_dig, synth_jump, synth_place};

/// Samples that are made at once.
const BLOCK: usize = 64;

/// `x` within bounds, and the lower one for what is not a number.
fn bounded(x: f32, low: f32, high: f32) -> f32 {
    if x >= low { x.min(high) } else { low }
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2_ecs::{TransformComponent, World};
    use v2_math::{DVec3, Quat};

    #[test]
    fn mixer_renders_spatial_panning_and_attenuation() {
        let mut mixer = AudioMixer::new(44_100);
        mixer.set_listener(DVec3::ZERO, Quat::IDENTITY);
        mixer.play_one_shot(
            "jump",
            1.0,
            1.0,
            Some(DVec3::new(8.0, 0.0, 0.0)),
            AudioBus::Sfx,
        );

        let mut buf = vec![0.0f32; 1024];
        mixer.render_stereo(&mut buf);
        let energy_l: f32 = buf.iter().step_by(2).map(|s| s.abs()).sum();
        let energy_r: f32 = buf.iter().skip(1).step_by(2).map(|s| s.abs()).sum();
        assert!(
            energy_r > energy_l * 2.0,
            "expected sound on right: L={energy_l} R={energy_r}"
        );
    }

    #[test]
    fn sync_audio_world_drains_one_shot_and_tracks_sources() {
        let mut world = World::new();
        let l = world.spawn();
        world.insert(l, TransformComponent::from_position(DVec3::ZERO));
        world.insert(l, AudioListener::default());

        let src = world.spawn();
        world.insert(
            src,
            TransformComponent::from_position(DVec3::new(2.0, 0.0, 0.0)),
        );
        world.insert(
            src,
            AudioSource {
                clip: "chime".into(),
                looping: true,
                playing: true,
                ..AudioSource::default()
            },
        );

        let ev = world.spawn();
        world.insert(ev, PlaySoundEvent::sfx("dig", 0.7, 1.0));

        let mut mixer = AudioMixer::new(44_100);
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 2);
        assert!(!world.is_alive(ev));

        // Stopping the source removes its voice.
        world.get_mut::<AudioSource>(src).unwrap().playing = false;
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 1);
    }

    /// A world with one source and the mixer that has heard of it.
    fn source(looping: bool) -> (World, v2_ecs::Entity, AudioMixer) {
        let mut world = World::new();
        let e = world.spawn();
        let source = AudioSource {
            clip: "dig".into(),
            looping,
            playing: true,
            spatial: false,
            ..AudioSource::default()
        };
        world.insert(e, source);
        let mut mixer = AudioMixer::new(44_100);
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 1);
        (world, e, mixer)
    }

    #[test]
    fn a_sound_ends_with_its_object() {
        let (mut world, e, mut mixer) = source(true);
        assert!(world.despawn(e));
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 0);

        let (mut world, e, mut mixer) = source(true);
        world.remove::<AudioSource>(e);
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 0);
    }

    #[test]
    fn a_source_without_loop_plays_once() {
        let (mut world, e, mut mixer) = source(false);
        for _ in 0..3 {
            mixer.render_stereo(&mut vec![0.0; 44_100 * 4]);
            sync_audio_world(&mut world, &mut mixer);
            assert_eq!(mixer.active_voice_count(), 0);
        }
        assert!(!world.get::<AudioSource>(e).unwrap().playing);
        // The game can start it again.
        world.get_mut::<AudioSource>(e).unwrap().playing = true;
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 1);
    }

    #[test]
    fn a_playing_source_takes_a_changed_clip() {
        let clip = |value: f32| v2_assets::AudioClip {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![value; 1000],
        };
        let loudest = |mixer: &mut AudioMixer| {
            let mut out = vec![0.0; 64];
            mixer.render_stereo(&mut out);
            out.into_iter().fold(0.0f32, |a, b| a.max(b))
        };
        let (mut world, e, mut mixer) = source(true);
        mixer.register_clip("dig", clip(0.0));
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(loudest(&mut mixer), 0.0);
        mixer.register_clip("hum", clip(0.5));
        world.get_mut::<AudioSource>(e).unwrap().clip = "hum".into();
        sync_audio_world(&mut world, &mut mixer);
        assert!(loudest(&mut mixer) > 0.05);
    }

    #[test]
    fn many_short_sounds_do_not_stop_the_music() {
        let (mut world, _, mut mixer) = source(true);
        for _ in 0..200 {
            mixer.play_one_shot("jump", 1.0, 1.0, None, AudioBus::Sfx);
        }
        mixer.render_stereo(&mut vec![0.0; 44_100 * 10]);
        // Only the loop is left, and it is not a new voice.
        assert_eq!(mixer.active_voice_count(), 1);
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 1);
    }
}
