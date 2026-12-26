//! Persist from an accepted frame, using durable IDs in every participant.
use super::{App, EditorCamera, Result, Slot, Transfer, revision};
use voxy_gameplay::{
    SceneAudioCheckpoint, TriggerPhase, encode_input_checkpoint, extract_scene_audio,
};
use voxy_player::desktop::save::{LIMIT, ui_limits};
use voxy_scene::SceneCheckpointView;

fn capture_audio(
    app: &App,
    transfer: &Transfer,
    view: &SceneCheckpointView<'_>,
) -> Result<SceneAudioCheckpoint> {
    let mut clips = std::collections::BTreeMap::new();
    let runtime = if let Some(play) = app.audio.play() {
        // Checkpoint clip names follow the resolved snapshot assets, matching
        // the keys the audio catalog was imported under.
        let snapshot = extract_scene_audio(&app.scene, 128)?;
        for source in &snapshot.sources {
            for asset_key in &source.playback_assets {
                if let Some(imported) = play
                    .catalog
                    .snapshot(&voxy_assets::AssetId(asset_key.clone()))
                {
                    clips.insert(asset_key.clone(), imported);
                }
            }
        }
        &play.runtime
    } else {
        &transfer.silent
    };
    Ok(runtime.checkpoint(
        |node| view.reserved_identity(node).cloned(),
        |clip| {
            clips
                .iter()
                .find(|(_, asset)| clip.shares_pcm(asset.value()))
                .map(|(name, _)| name.clone())
        },
        LIMIT,
    )?)
}

fn capture_events(
    transfer: &Transfer,
    view: &SceneCheckpointView<'_>,
) -> Result<Vec<(voxy_scene::ObjectId, voxy_scene::ObjectId, bool)>> {
    let id = |node| view.reserved_identity(node).cloned();
    let mut events = Vec::with_capacity(transfer.events.len());
    for event in &transfer.events {
        events.push((
            id(event.trigger).ok_or("missing trigger identity")?,
            id(event.collider).ok_or("missing collider identity")?,
            event.phase == TriggerPhase::Enter,
        ));
    }
    Ok(events)
}

impl App {
    fn portable_view(&self) -> Result<SceneCheckpointView<'_>> {
        let bindings = voxy_gameplay::checkpoint_identity_bindings(&self.scene, |node| {
            self.object_ids
                .iter()
                .zip(&self.instances)
                .find_map(|(id, instance)| (*instance == node).then(|| id.clone()))
        })?;
        Ok(SceneCheckpointView::new(&self.scene, bindings)?
            .with_component_mirror::<crate::ModelInstance, String>(|model, id| {
                &model.asset.0 == id
            })?)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "serializes every portable Play participant in one ordered pass"
    )]
    pub(crate) fn portable_slot(&self) -> Result<Slot> {
        let transfer = self
            .portable
            .as_ref()
            .ok_or("open a portable session before saving")?;
        let scene_path = self
            .active_play_scene
            .as_ref()
            .ok_or("no active Play scene")?
            .as_str();
        if transfer.revision != revision(self, scene_path)? {
            return Err("project resources changed since the scene was loaded".into());
        }
        let graph = &self.scene;
        let view = self.portable_view()?;
        let id = |node| view.reserved_identity(node).cloned();
        let play = &self.play;
        let simulation = play.simulation.as_ref().ok_or("missing Play simulation")?;
        let events = capture_events(transfer, &view)?;
        let (ui, activation_keys) = self.game_ui_input.portable_checkpoint(&view)?;
        let liquid = play
            .liquid
            .as_ref()
            .map(|liquid| liquid.checkpoint(graph, id)?.to_bytes(LIMIT))
            .transpose()?;
        let decals = play
            .decals
            .as_ref()
            .map(|decals| decals.checkpoint(graph, |node| view.identity(node).cloned(), LIMIT))
            .transpose()?;
        Ok(Slot {
            project: transfer.revision,
            scene_path: scene_path.to_owned(),
            scene: simulation.checkpoint_view(
                &view,
                &self.authoring.authoring_project.registry,
                LIMIT,
            )?,
            physics: play
                .physics
                .as_ref()
                .map(|p| p.checkpoint(graph, id))
                .transpose()?,
            navigation_followers: play.navigation.checkpoint_followers(id)?,
            physics_2d: play
                .physics_2d
                .as_ref()
                .map(|p| p.checkpoint(id))
                .transpose()?,
            triggers_2d: match &play.triggers_2d {
                Some(tracker) if !tracker.is_empty() => Some(tracker.checkpoint(&view)?),
                _ => None,
            },
            animation_3d: play.animations.capture_portable(
                graph,
                id,
                &self.animation_models(),
                LIMIT,
            )?,
            animation_2d: play
                .animation_2d
                .as_ref()
                .map(|p| p.checkpoint(id, LIMIT))
                .transpose()?,
            video: play
                .video
                .as_ref()
                .filter(|video| !video.is_empty())
                .map(|video| video.checkpoint(id, LIMIT))
                .transpose()?,
            physics_3d: play
                .physics_3d
                .as_ref()
                .map(|p| p.checkpoint(id))
                .transpose()?,
            decals,
            angular: play
                .angular_motion
                .as_ref()
                .ok_or("missing Play motion")?
                .checkpoint(),
            key_map: play.key_map.checkpoint(),
            liquid,
            input: encode_input_checkpoint(&play.player_input.checkpoint(), LIMIT, 128, 128)?,
            triggers: play
                .triggers
                .as_ref()
                .ok_or("missing Play triggers")?
                .checkpoint(&view)?,
            events,
            ui,
            activation_keys,
            actions: play
                .ui_actions
                .as_ref()
                .ok_or("missing Play actions")?
                .checkpoint(graph, id, ui_limits())?,
            pending_scene: self
                .pending_play_scene_transition
                .as_ref()
                .map(|s| s.as_str().to_owned()),
            audio: capture_audio(self, transfer, &view)?,
            rms: transfer.rms.to_bits(),
            samples: transfer.samples,
            animation_time: transfer.clock.to_bits(),
            ticks: play.simulation_ticks,
            transitions: transfer.transitions,
            camera: play
                .follow_camera
                .as_ref()
                .map(|f| f.portable(&self.camera)),
            authored_view: graph
                .active_components::<EditorCamera>()
                .next()
                .map(|(_, view)| view.clone()),
        })
    }
}
