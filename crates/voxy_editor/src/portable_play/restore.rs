//! Construct a new offline session. No part of a rejected candidate is
//! observable through the live editor or an existing game.
use super::{
    App, EditorCamera, LoadedScene, Result, Slot, SourcePath, Transfer, save, scene_limits,
};
use crate::{follow_camera::FollowRuntime, game_ui_input::GameUiInput};
use voxy_gameplay::{
    BoxCollider, CharacterBody, CharacterPhysics, ParticleSystem, Scene2dAnimation,
    SceneAudioCheckpoint, SceneAudioCheckpointLimits, SceneDecals, SceneDecalsCheckpoint,
    SceneLiquidCheckpoint, SceneVideoRuntime, SceneVideoRuntimeCheckpoint, TriggerTracker,
    validate_game_descriptors, validate_game_descriptors_with_liquid_runtime,
};
use voxy_player::desktop::{DesktopKeys, save::NavigationFollowerCheckpoint};
use voxy_scene::ObjectId;

fn restore_audio(
    app: &mut App,
    scene: &LoadedScene,
    transfer: &mut Transfer,
    saved: &SceneAudioCheckpoint,
) -> Result<()> {
    let play = app.audio.play_mut();
    let restored = saved.prepare(
        &scene.graph,
        |id| scene.reserved_node(id),
        |asset| {
            play.as_ref()?
                .catalog
                .snapshot(&voxy_assets::AssetId(asset.into()))
                .map(|a| a.value().clone())
        },
        SceneAudioCheckpointLimits {
            sample_rate: super::RATE,
            max_sources: 128,
            max_buses: 16,
            max_bytes: save::LIMIT,
        },
    )?;
    if let Some(play) = play {
        play.runtime = restored;
    } else {
        transfer.silent = restored;
    }
    Ok(())
}

fn restore_video(
    loaded: &mut LoadedScene,
    saved: Option<&SceneVideoRuntimeCheckpoint>,
) -> Result<SceneVideoRuntime> {
    let mut video = SceneVideoRuntime::new(64);
    let Some(saved) = saved else {
        return Ok(video);
    };
    let owners: Vec<_> = loaded
        .graph
        .nodes()
        .filter_map(|(node, _, _)| {
            loaded
                .identity(node)
                .cloned()
                .map(|identity| (identity, node))
        })
        .collect();
    video.restore(&mut loaded.graph, saved, |id| {
        owners
            .iter()
            .find_map(|(candidate, node)| (candidate == id).then_some(*node))
    })?;
    Ok(video)
}

impl App {
    fn prepare_portable_models(
        &self,
        loaded: &mut LoadedScene,
        decals: Option<&SceneDecalsCheckpoint>,
    ) -> Result<Vec<voxy_scene::NodeId>> {
        // Built-in actions can change state, but may not silently replace
        // a project object with another allocation or a foreign asset.
        if self.instances.len() != self.object_ids.len() {
            return Err("portable scene has a different object set".into());
        }
        let instances = self
            .object_ids
            .iter()
            .map(|id| loaded.resolve(id).ok_or("missing portable scene identity"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let authored: std::collections::BTreeSet<_> = instances.iter().copied().collect();
        for (node, _, _) in loaded.graph.nodes() {
            if authored.contains(&node) {
                continue;
            }
            let Some(id) = loaded.identity(node) else {
                return Err("portable scene has an unidentified runtime object".into());
            };
            if !decals.is_some_and(|saved| saved.references_owner(id))
                || loaded
                    .graph
                    .component::<voxy_gameplay::Decal3D>(node)?
                    .is_none()
            {
                return Err("portable scene has a different object set".into());
            }
        }
        for (&node, &original) in instances.iter().zip(&self.instances) {
            let asset = loaded.graph.component::<String>(node)?;
            if self
                .scene
                .component::<crate::ModelAnimationGraph>(original)?
                .map(crate::ModelAnimationGraph::document)
                != loaded
                    .graph
                    .component::<crate::ModelAnimationGraph>(node)?
                    .map(crate::ModelAnimationGraph::document)
            {
                return Err("Portable graph differs from its project binding.".into());
            }
            let model = self.scene.component::<crate::ModelInstance>(original)?;
            if asset != model.map(|m| &m.asset.0)
                || !voxy_model_runtime::same_binding(&self.scene, original, &loaded.graph, node)?
            {
                return Err("portable model differs from its project binding".into());
            }
            if let Some(model) = model {
                loaded.graph.insert_component(node, model.clone())?;
            }
        }
        if loaded
            .graph
            .components::<crate::ModelAnimationGraph>()
            .next()
            .is_some()
        {
            crate::graph_binding::bind(&mut loaded.graph, &self.animation_models())?;
        }
        Ok(instances)
    }

    fn restore_portable_followers(&mut self, saved: &[NavigationFollowerCheckpoint]) -> Result<()> {
        let object_ids = &self.object_ids;
        let instances = &self.instances;
        let resolve = |id: &ObjectId| {
            object_ids
                .iter()
                .zip(instances)
                .find_map(|(candidate, node)| (candidate == id).then_some(*node))
        };
        self.play.navigation.restore_followers(saved, resolve)?;
        Ok(())
    }

    pub(super) fn install_portable(&mut self, slot: Slot, transfer: &mut Transfer) -> Result<()> {
        let (mut loaded, simulation) = slot.scene.prepare(
            &self.authoring.authoring_project.registry,
            &self.behavior_checkpoints,
            save::SIMULATION,
            scene_limits::OBJECTS,
            save::LIMIT,
        )?;
        let instances = self.prepare_portable_models(&mut loaded, slot.decals.as_ref())?;
        let graph = &loaded.graph;
        let resolve = |id: &ObjectId| loaded.reserved_node(id);
        let mut physics = (graph.components::<CharacterBody>().next().is_some()
            || graph.components::<BoxCollider>().next().is_some())
        .then(|| CharacterPhysics::new(graph, 128, 128).with_depenetration(true));
        match (&mut physics, slot.physics) {
            (Some(p), Some(saved)) => {
                p.validate_start(graph)?;
                p.restore_checkpoint(graph, &saved, resolve)?;
            }
            (None, None) => {}
            _ => return Err("checkpoint physics owner mismatch".into()),
        }
        let liquid = slot
            .liquid
            .as_ref()
            .map(|b| {
                SceneLiquidCheckpoint::restore_game(b, &loaded, save::LIMIT, scene_limits::OBJECTS)
            })
            .transpose()?;
        if let Some(liquid) = &liquid {
            validate_game_descriptors_with_liquid_runtime(graph, 128, liquid)?;
        } else {
            validate_game_descriptors(graph, 128)?;
        }
        let mut animation = Scene2dAnimation::build(graph)?;
        if let Some(saved) = &slot.animation_2d {
            animation.restore(graph, saved, resolve, 256)?;
        }
        let animations = voxy_model_runtime::AnimationRuntime::restore_portable(
            graph,
            resolve,
            &self.animation_models(),
            slot.animation_3d.as_deref(),
            save::LIMIT,
        )?;
        restore_audio(self, &loaded, transfer, &slot.audio)?;
        let mut input = voxy_gameplay::player_input_with_gamepad()?;
        input.restore_checkpoint(&voxy_gameplay::decode_input_checkpoint(
            &slot.input,
            save::LIMIT,
            128,
            128,
        )?)?;
        self.play.key_map = DesktopKeys::restore(&slot.key_map, &input)?;
        self.play.player_input = input;
        self.play.physics = physics;
        self.play.angular_motion = Some(slot.angular.prepare(graph, scene_limits::OBJECTS)?);
        self.play.physics_2d = Some(save::prepare_physics_2d(&loaded, slot.physics_2d.as_ref())?);
        self.play.physics_3d = Some(save::prepare_physics_3d(&loaded, slot.physics_3d.as_ref())?);
        self.play.animations = animations;
        self.play.animation_2d = Some(animation);
        self.play.liquid = liquid;
        self.play.particles = Some(ParticleSystem::build(graph, 4096)?);
        self.play.decals = Some(match &slot.decals {
            Some(saved) => SceneDecals::restore(graph, saved, |id| loaded.resolve(id))?,
            None => SceneDecals::build(graph)?,
        });
        self.play.triggers = Some(TriggerTracker::from_checkpoint(&loaded, &slot.triggers)?);
        {
            let view = loaded.checkpoint_view();
            self.play.triggers_2d = Some(voxy_gameplay::Scene2dTriggerTracker::from_checkpoint(
                &view,
                slot.triggers_2d.as_ref(),
                voxy_gameplay::MAX_TRIGGER_PAIRS_2D,
            )?);
        }
        self.play.ui_actions = Some(self.ui_action_checkpoints.prepare(
            graph,
            &slot.actions,
            resolve,
            save::ui_limits(),
        )?);
        self.game_ui_input =
            GameUiInput::restore_portable(&loaded, &slot.ui, slot.activation_keys)?;
        self.pending_play_scene_transition = slot.pending_scene.map(SourcePath::new).transpose()?;
        self.install_portable_view(&loaded, slot.authored_view, slot.camera)?;
        self.play.video = Some(restore_video(&mut loaded, slot.video.as_ref())?);
        transfer.events = save::restore_events(&loaded, slot.events)?;
        transfer.transitions = slot.transitions;
        transfer.clock = f32::from_bits(slot.animation_time);
        transfer.samples = slot.samples;
        transfer.rms = f64::from_bits(slot.rms);
        self.play.simulation_ticks = slot.ticks;
        self.play.simulation = Some(simulation);
        self.instances = instances;
        self.scene = loaded.graph;
        self.play.navigation.reset();
        self.adopt_play_navigation()?;
        self.restore_portable_followers(&slot.navigation_followers)?;
        Ok(())
    }

    fn install_portable_view(
        &mut self,
        loaded: &LoadedScene,
        view: Option<EditorCamera>,
        follow: Option<save::SavedFollow<EditorCamera>>,
    ) -> Result<()> {
        if let Some(view) = view {
            if !view.valid() {
                return Err("invalid camera in portable save".into());
            }
            self.camera = view;
        }
        self.play.follow_camera = if let Some(follow) = follow {
            let (runtime, camera) = FollowRuntime::restore_portable(loaded, follow)?;
            self.camera = camera;
            Some(runtime)
        } else {
            None
        };
        Ok(())
    }
}
