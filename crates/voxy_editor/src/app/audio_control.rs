//! Audio source, bus, listener, reverb and device control from the editor.
//!
//! Methods of [`App`] split out of lib.rs (plan step C4); they keep the same
//! bodies and private access through `crate::*`.

use crate::*;

impl App {
    // A deterministic replay can own a real swapchain. Its mixer must stay
    // offline through transitions and restores just like a headless session.
    pub(crate) fn live_audio_window(&self) -> bool {
        self.window.is_some() && self.replay_viewport.is_none()
    }

    pub(crate) fn toggle_audio_source(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("missing selected node")?;
        if self
            .scene
            .component::<voxy_gameplay::AudioSource>(node)?
            .is_some()
        {
            self.scene
                .remove_component::<voxy_gameplay::AudioSource>(node)?;
        } else {
            let asset = self
                .authoring
                .authoring_project
                .audio_assets()?
                .into_iter()
                .next()
                .ok_or("project has no WAV audio asset")?;
            self.scene.insert_component(
                node,
                voxy_gameplay::AudioSource {
                    import_settings: None,
                    asset: asset.0,
                    bus: 0,
                    gain: 1.,
                    looping: false,
                    spatial: true,
                    near: 1.,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )?;
        }
        self.commit_authoring()
    }

    pub(crate) fn toggle_audio_bus(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("missing selected node")?;
        if self
            .scene
            .component::<voxy_gameplay::AudioBus>(node)?
            .is_some()
        {
            self.scene
                .remove_component::<voxy_gameplay::AudioBus>(node)?;
        } else {
            let used: BTreeSet<_> = self
                .scene
                .active_components::<voxy_gameplay::AudioBus>()
                .map(|(_, bus)| bus.bus)
                .collect();
            let bus = (0..16)
                .find(|bus| !used.contains(bus))
                .ok_or("all audio buses have active owners")?;
            self.scene
                .insert_component(node, voxy_gameplay::AudioBus { bus, gain: 1. })?;
        }
        self.commit_authoring()
    }

    pub(crate) fn toggle_audio_listener(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("missing selected node")?;
        if self
            .scene
            .component::<voxy_gameplay::AudioListener>(node)?
            .is_some()
        {
            self.scene
                .remove_component::<voxy_gameplay::AudioListener>(node)?;
        } else {
            self.scene
                .insert_component(node, voxy_gameplay::AudioListener::default())?;
        }
        self.commit_authoring()
    }

    /// Toggles one reverb zone on the selected object. Multiple active owners
    /// are allowed; extraction selects the innermost containing zone, or the
    /// nearest falloff blend when the listener is outside every zone.
    pub(crate) fn toggle_audio_reverb(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("missing selected node")?;
        if self
            .scene
            .component::<voxy_gameplay::AudioReverb>(node)?
            .is_some()
        {
            self.scene
                .remove_component::<voxy_gameplay::AudioReverb>(node)?;
        } else {
            self.scene
                .insert_component(node, voxy_gameplay::AudioReverb::default())?;
        }
        self.commit_authoring()
    }

    pub(crate) fn toggle_audio_cone(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("missing selected node")?;
        if self
            .scene
            .component::<voxy_gameplay::AudioCone>(node)?
            .is_some()
        {
            self.scene
                .remove_component::<voxy_gameplay::AudioCone>(node)?;
        } else {
            self.scene
                .insert_component(node, voxy_gameplay::AudioCone::default())?;
        }
        self.commit_authoring()
    }

    pub(crate) fn edit_audio_mixer_field(
        &mut self,
        node: voxy_scene::NodeId,
        index: usize,
        value: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let has_bus = self
            .scene
            .component::<voxy_gameplay::AudioBus>(node)?
            .is_some();
        let bus_fields = usize::from(has_bus) * 2;
        if has_bus && index < bus_fields {
            let mut bus = self
                .scene
                .component::<voxy_gameplay::AudioBus>(node)?
                .copied()
                .ok_or("selected object has no audio bus")?;
            match index {
                0 if value.fract().abs() < f32::EPSILON && (0.0..=15.0).contains(&value) => {
                    bus.bus = value.to_string().parse()?;
                }
                1 => bus.gain = value,
                _ => return Err("audio mixer requires bus 0..15".into()),
            }
            if !bus.valid() {
                return Err("audio bus gain must be 0..1".into());
            }
            self.scene.insert_component(node, bus)?;
            return self.commit_authoring();
        }
        let Some(field) = index.checked_sub(bus_fields) else {
            return Err("missing audio mixer field".into());
        };
        let has_reverb = self
            .scene
            .component::<voxy_gameplay::AudioReverb>(node)?
            .is_some();
        let reverb_fields = usize::from(has_reverb) * 8;
        if has_reverb && field < reverb_fields {
            let mut reverb = self
                .scene
                .component::<voxy_gameplay::AudioReverb>(node)?
                .copied()
                .ok_or("selected object has no audio reverb")?;
            match field {
                0..=2 => reverb.room_size[field] = value,
                3 => reverb.absorption = value,
                4 => reverb.wet = value,
                5 => reverb.damping = value,
                6 => reverb.pre_delay = value,
                7 => reverb.falloff = value,
                _ => return Err("audio mixer reverb field is out of range".into()),
            }
            if !reverb.valid() {
                return Err(
                    "audio reverb requires room 1..20m, absorption 0.1..0.9, wet 0..1, damping 0..1, pre-delay 0..0.25s, falloff 0..100m"
                        .into(),
                );
            }
            self.scene.insert_component(node, reverb)?;
            return self.commit_authoring();
        }
        let Some(cone_field) = field.checked_sub(reverb_fields) else {
            return Err("missing audio mixer field".into());
        };
        let mut cone = self
            .scene
            .component::<voxy_gameplay::AudioCone>(node)?
            .copied()
            .ok_or("selected object has no audio cone")?;
        match cone_field {
            0 => cone.inner_cone_degrees = value,
            1 => cone.outer_cone_degrees = value,
            2 => cone.outer_gain = value,
            _ => {
                return Err(
                    "audio mixer requires bus 0..15, room 1..20m, absorption 0.1..0.9, wet 0..1, damping 0..1, pre-delay 0..0.25s, falloff 0..100m, inner 0..360, outer inner..360, outer gain 0..1"
                        .into(),
                );
            }
        }
        if !cone.valid() {
            return Err(
                "audio cone requires 0 <= inner <= outer <= 360 and outer gain 0..1".into(),
            );
        }
        self.scene.insert_component(node, cone)?;
        self.commit_authoring()
    }

    pub(crate) fn close_play_audio(&mut self) {
        self.audio.close_play_audio();
    }

    pub(crate) fn close_audio_device(&mut self) {
        self.audio.close_audio_device();
    }

    pub(crate) fn poll_audio_device(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        match self
            .audio
            .poll(&self.scene, &self.authoring.authoring_project)?
        {
            audio_session::AudioPoll::Ready | audio_session::AudioPoll::RetryPlay => {
                if self.play.playing.is_some() {
                    if let audio_session::AudioStart::Ready(audio) = self.audio.prepare_start(
                        &self.scene,
                        &self.authoring.authoring_project,
                        self.live_audio_window(),
                    )? {
                        self.audio.set_play(audio);
                    }
                } else if self.parts_are_building() {
                    // A size was changed while the sound was prepared.
                    eprintln!("PLAY NOT STARTED: a part is still being built");
                    self.close_audio_device();
                    self.update_edit_title();
                } else {
                    self.toggle_play()?;
                }
            }
            audio_session::AudioPoll::Pending => {}
        }
        Ok(())
    }
}
