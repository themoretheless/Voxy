//! Self-written audio engine: reflected components, procedural SFX synthesis,
//! safe polyphonic stereo 3D mixer, and optional `cpal` output with headless fallback.

mod components;
mod device;
mod mixer;
mod synth;

pub use components::{
    AudioBus, AudioListener, AudioSource, PlaySoundEvent, register_audio_types, spawn_sfx,
};
pub use device::AudioEngine;
pub use mixer::{AudioMixer, is_builtin_clip, sync_audio_world};
pub use synth::{synth_chime, synth_dig, synth_jump, synth_place};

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
}
