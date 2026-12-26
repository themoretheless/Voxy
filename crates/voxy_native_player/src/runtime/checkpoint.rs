//! Host bindings for the portable desktop save format.
use super::*;
use std::{error::Error, path::Path};
use voxy_gameplay::*;
use voxy_player::desktop::{
    DesktopKeys, SavedKeyMapping,
    save::{self, LIMIT, prepare_physics_2d, prepare_physics_3d, restore_events, ui_limits},
};
use voxy_scene::ObjectId;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Slot = save::Slot<OrbitView>;
type SavedFollow = save::SavedFollow<OrbitView>;

pub(super) fn project_key(project: &LoadedPlayerProject, scene_path: &str) -> Result<[u8; 32]> {
    save::project_key(
        &project.descriptor,
        &project.assets,
        &project.provider,
        scene_path,
        |raw, read| {
            voxy_model::import_project_gltf::<Box<dyn Error>>(raw, read)?;
            Ok(())
        },
    )
}

type RestoredWorld = (
    Scene2dPhysics,
    Scene3dPhysics,
    BTreeMap<String, voxy_text::TextFont>,
    DesktopKeys,
);

fn prepare_restored_world(
    project: &LoadedPlayerProject,
    physics_2d: Option<&Scene2dPhysicsCheckpoint>,
    physics_3d: Option<&Scene3dPhysicsCheckpoint>,
    key_map: &[SavedKeyMapping],
    input: &InputMap,
) -> Result<RestoredWorld> {
    Ok((
        prepare_physics_2d(&project.loaded, physics_2d)?,
        prepare_physics_3d(&project.loaded, physics_3d)?,
        load_ui_fonts(project)?,
        DesktopKeys::restore(key_map, input)?,
    ))
}

fn capture(runtime: &StandaloneRuntime) -> Result<Slot> {
    let resource_revision = runtime
        .resource_revision
        .ok_or("save slot was not enabled")?;
    if project_key(&runtime.project, &runtime.project.active_scene_path)? != resource_revision {
        return Err("project resources changed since the scene was loaded".into());
    }
    let loaded = &runtime.project.loaded;
    let graph = &loaded.graph;
    let view = runtime.portable_view()?;
    let id = |node| loaded.reserved_identity(node).cloned();
    let mut events = Vec::with_capacity(runtime.trigger_events.len());
    for event in &runtime.trigger_events {
        events.push((
            id(event.trigger).ok_or("missing trigger identity")?,
            id(event.collider).ok_or("missing collider identity")?,
            event.phase == TriggerPhase::Enter,
        ));
    }
    let audio = runtime.audio_runtime.checkpoint(
        id,
        |clip| {
            runtime
                .audio_clips
                .iter()
                .find(|(_, other)| clip.shares_pcm(other))
                .map(|(name, _)| name.clone())
        },
        LIMIT,
    )?;
    let liquid = runtime
        .liquid
        .as_ref()
        .map(|liquid| liquid.checkpoint(graph, id)?.to_bytes(LIMIT))
        .transpose()?;
    let decals = runtime
        .decals
        .checkpoint(graph, |node| view.identity(node).cloned(), LIMIT)?;
    let video = (!runtime.video.is_empty())
        .then(|| runtime.video.checkpoint(id, LIMIT))
        .transpose()?;
    Ok(Slot {
        project: resource_revision,
        scene_path: runtime.project.active_scene_path.clone(),
        scene: runtime
            .simulation
            .checkpoint_view(&view, &runtime.registry, LIMIT)?,
        physics: runtime
            .physics
            .as_ref()
            .map(|p| p.checkpoint(graph, id))
            .transpose()?,
        // Native standalone follows legacy `NpcRoute` steering; staged
        // NavAgent follower state is produced only by editor Play.
        navigation_followers: Vec::new(),
        physics_2d: Some(runtime.physics_2d.checkpoint(id)?),
        animation_2d: Some(runtime.animation_2d.checkpoint(id, LIMIT)?),
        video,
        animation_3d: runtime.animations.capture_portable(
            graph,
            id,
            &runtime.models.revisions,
            LIMIT,
        )?,
        physics_3d: Some(runtime.physics_3d.checkpoint(id)?),
        decals: Some(decals),
        angular: runtime.angular.checkpoint(),
        key_map: runtime.key_map.checkpoint(),
        liquid,
        input: encode_input_checkpoint(&runtime.input.checkpoint(), LIMIT, 128, 128)?,
        triggers: runtime.triggers.checkpoint(&loaded.checkpoint_view())?,
        triggers_2d: if runtime.triggers_2d.is_empty() {
            None
        } else {
            Some(runtime.triggers_2d.checkpoint(&view)?)
        },
        events,
        ui: runtime.ui.checkpoint(id, LIMIT)?,
        activation_keys: runtime.activation_keys,
        actions: runtime.ui_actions.checkpoint(graph, id, ui_limits())?,
        pending_scene: runtime.pending_scene_load.clone(),
        audio,
        rms: runtime.audio_rms.to_bits(),
        samples: runtime.audio_samples,
        animation_time: runtime.animation_time.to_bits(),
        ticks: runtime.ticks,
        transitions: runtime.scene_transitions,
        camera: runtime.follow.as_ref().map(|c| SavedFollow {
            descriptor: c.descriptor.clone(),
            smoother: c.smoother.checkpoint(),
            view: c.view.clone(),
        }),
        authored_view: runtime.authored_view.clone(),
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "checkpoint restore pipeline; every participant is ordered and fallible"
)]
fn prepare(
    slot: Slot,
    mut project: LoadedPlayerProject,
    registry: ComponentRegistry,
    mut resources: ResourceStore,
) -> Result<StandaloneRuntime> {
    if slot.project != project_key(&project, &slot.scene_path)? {
        return Err("checkpoint project or resource revision mismatch".into());
    }
    let authored = project.load_scene(&slot.scene_path, &registry)?;
    resources.begin_scene();
    let clips = resources.scene_clips(
        &project.provider,
        &project.assets,
        &authored.graph,
        AUDIO_RATE,
    )?;
    let (mut loaded, simulation) = slot.scene.prepare(
        &registry,
        &Default::default(),
        simulation_limits(),
        SCENE_CAPACITY,
        LIMIT,
    )?;
    let graph = &loaded.graph;
    let resolve = |id: &ObjectId| loaded.reserved_node(id);
    let mut physics = init_character_physics(graph)?;
    match (&mut physics, slot.physics) {
        (Some(p), Some(saved)) => p.restore_checkpoint(graph, &saved, resolve)?,
        (None, None) => {}
        _ => return Err("checkpoint physics owner mismatch".into()),
    }
    let angular = slot.angular.prepare(graph, SCENE_CAPACITY)?;
    let liquid = slot
        .liquid
        .map(|bytes| SceneLiquidCheckpoint::restore_game(&bytes, &loaded, LIMIT, SCENE_CAPACITY))
        .transpose()?;
    if let Some(liquid) = &liquid {
        validate_game_descriptors_with_liquid_runtime(graph, 128, liquid)?;
    } else {
        validate_game_descriptors(graph, 128)?;
    }
    let triggers = TriggerTracker::from_checkpoint(&loaded, &slot.triggers)?;
    let triggers_2d = {
        let view = loaded.checkpoint_view();
        Scene2dTriggerTracker::from_checkpoint(
            &view,
            slot.triggers_2d.as_ref(),
            voxy_gameplay::MAX_TRIGGER_PAIRS_2D,
        )?
    };
    let trigger_events = restore_events(&loaded, slot.events)?;
    let ui = slot
        .ui
        .prepare_historical(&loaded.checkpoint_view(), 128, LIMIT)?;
    let ui_actions = voxy_player::builtin_ui_action_checkpoint_registry().prepare(
        graph,
        &slot.actions,
        resolve,
        ui_limits(),
    )?;
    let mut input = voxy_gameplay::player_input_with_gamepad()?;
    input.restore_checkpoint(&decode_input_checkpoint(&slot.input, LIMIT, 128, 128)?)?;
    let audio_runtime = slot.audio.prepare(
        graph,
        resolve,
        |k| clips.get(k).cloned(),
        SceneAudioCheckpointLimits {
            sample_rate: AUDIO_RATE,
            max_sources: 128,
            max_buses: 16,
            max_bytes: LIMIT,
        },
    )?;
    let audio_rms = f64::from_bits(slot.rms);
    let follow = prepare_follow(&loaded, slot.camera, slot.authored_view.as_ref())?;
    let joint_targets = collect_joint_targets(&loaded);
    let mut animation_2d = Scene2dAnimation::build(&loaded.graph)?;
    if let Some(saved) = &slot.animation_2d {
        animation_2d.restore(&loaded.graph, saved, resolve, 256)?;
    }
    let video_owners: Vec<_> = loaded
        .graph
        .nodes()
        .filter_map(|(node, _, _)| {
            loaded
                .reserved_identity(node)
                .cloned()
                .map(|identity| (identity, node))
        })
        .collect();
    let mut video = SceneVideoRuntime::new(64);
    if let Some(saved) = &slot.video {
        video.restore(&mut loaded.graph, saved, |id| {
            video_owners
                .iter()
                .find_map(|(candidate, node)| (candidate == id).then_some(*node))
        })?;
    }
    let particles = ParticleSystem::build(&loaded.graph, 4096)?;
    let decals = match &slot.decals {
        Some(saved) => {
            voxy_gameplay::SceneDecals::restore(&loaded.graph, saved, |id| loaded.resolve(id))?
        }
        None => voxy_gameplay::SceneDecals::build(&loaded.graph)?,
    };
    project.active_scene_path = slot.scene_path;
    super::super::loader::models::ModelResources::check_slot(&authored, &loaded)?;
    project.loaded = loaded;
    let mut navigation_budget = SupportQueryBudget::new(65_536)?;
    let navigation = NavigationRuntime::from_scene_with_active_bake(
        &project.loaded.graph,
        |id| project.loaded.resolve(id),
        &mut navigation_budget,
    )?;
    let models = super::super::loader::models::ModelResources::load(&mut project, &mut resources)?;
    resources.trim();
    let animations = voxy_model_runtime::AnimationRuntime::restore_portable(
        &project.loaded.graph,
        |id| project.loaded.reserved_node(id),
        &models.revisions,
        slot.animation_3d.as_deref(),
        LIMIT,
    )?;
    let secondary_follow = FollowState::from_loaded_secondary(&project.loaded)?;
    let (physics_2d, physics_3d, ui_fonts, key_map) = prepare_restored_world(
        &project,
        slot.physics_2d.as_ref(),
        slot.physics_3d.as_ref(),
        &slot.key_map,
        &input,
    )?;
    Ok(StandaloneRuntime {
        registry,
        project,
        target: std::path::PathBuf::new(),
        resource_revision: Some(slot.project),
        simulation,
        animation_time: f32::from_bits(slot.animation_time),
        models,
        resources,
        preparation: Default::default(),
        animations,
        physics,
        physics_2d,
        animation_2d,
        video,
        particles,
        decals,
        camera_shake: CameraShake::default(),
        physics_3d,
        angular,
        liquid,
        triggers,
        triggers_2d,
        trigger_events,
        ui,
        activation_keys: slot.activation_keys,
        rebind_overlay: None,
        ui_fonts,
        controls_font: load_controls_font()?,
        ui_actions,
        pending_scene_load: slot.pending_scene,
        input,
        key_map,
        audio_clips: clips,
        audio_runtime,
        audio_rms,
        audio_samples: slot.samples,
        audio_fade_in: 0,
        // Device output is owned by the running window, not by a slot: a restored
        // session starts a fresh queue timeline.
        pending_pcm: Vec::new(),
        backlog_warned: false,
        ticks: slot.ticks,
        scene_transitions: slot.transitions,
        render_worlds: Default::default(),
        follow,
        secondary_follow,
        authored_view: slot.authored_view,
        joint_targets,
        navigation,
    })
}

fn prepare_follow(
    loaded: &LoadedScene,
    camera: Option<SavedFollow>,
    authored_view: Option<&voxy_render::OrbitView>,
) -> Result<Option<FollowState>> {
    if authored_view.is_some_and(|view| !view.valid()) {
        return Err("invalid saved camera".into());
    }
    restore_follow(loaded, camera)
}

fn restore_follow(
    loaded: &LoadedScene,
    camera: Option<SavedFollow>,
) -> Result<Option<FollowState>> {
    let Some(camera) = camera else {
        return Ok(None);
    };
    if !camera.descriptor.valid() || !camera.view.valid() {
        return Err("invalid saved follow camera".into());
    }
    let target = loaded
        .resolve(&camera.descriptor.target)
        .ok_or("missing saved follow target")?;
    let (owner, actual) =
        select_follow_camera(&loaded.graph)?.ok_or("missing saved active follow camera")?;
    if actual != camera.descriptor {
        return Err("incompatible saved follow camera".into());
    }
    Ok(Some(FollowState {
        owner,
        target,
        descriptor: camera.descriptor,
        smoother: camera.smoother.prepare()?,
        view: camera.view,
    }))
}

impl StandaloneRuntime {
    fn portable_view(&self) -> Result<voxy_scene::SceneCheckpointView<'_>> {
        let loaded = &self.project.loaded;
        let base = loaded.checkpoint_view();
        let bindings = voxy_gameplay::extend_checkpoint_identity_bindings(&base)?;
        Ok(
            voxy_scene::SceneCheckpointView::new(&loaded.graph, bindings)?
                .with_component_mirror::<voxy_model_runtime::ModelInstance, String>(|model, id| {
                &model.asset.0 == id
            })?,
        )
    }

    /// Capture the same durable scene used in saves and replay observations.
    pub fn capture_scene(&self) -> Result<voxy_scene::SceneDocument> {
        Ok(self.portable_view()?.capture(&self.registry)?)
    }

    /// Serializes the complete accepted frame into the versioned checkpoint
    /// envelope used by files and named slots.
    pub fn save_bytes(&self) -> Result<Vec<u8>> {
        capture(self)?.encode()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = self.save_bytes()?;
        voxy_assets::save_atomic_file(path, &bytes, LIMIT)?;
        Ok(())
    }

    /// Opens one checkpoint envelope without consulting the filesystem.
    pub fn load_bytes(
        bytes: &[u8],
        project: LoadedPlayerProject,
        registry: ComponentRegistry,
    ) -> Result<Self> {
        Self::load_bytes_with(bytes, project, registry, ResourceStore::default())
    }

    /// `resources` may hold what the running session already decoded.
    pub(super) fn load_bytes_with(
        bytes: &[u8],
        project: LoadedPlayerProject,
        registry: ComponentRegistry,
        resources: ResourceStore,
    ) -> Result<Self> {
        prepare(Slot::decode(bytes)?, project, registry, resources)
    }

    pub fn load(
        path: &Path,
        project: LoadedPlayerProject,
        registry: ComponentRegistry,
    ) -> Result<Self> {
        let bytes = voxy_player::desktop::slots::read_game_file(path)?;
        Self::load_bytes(&bytes, project, registry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers slot roundtrip, trigger binding and legacy absence in one native fixture"
    )]
    fn native_slot_roundtrip_preserves_decal_timers_trigger_bindings_and_legacy_absence()
    -> std::result::Result<(), Box<dyn Error>> {
        let target = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry()?;
        let mut project = LoadedPlayerProject::open(&target, &registry)?;
        let nodes: Vec<_> = project
            .loaded
            .graph
            .nodes()
            .filter_map(|(node, _, _)| {
                project
                    .loaded
                    .reserved_identity(node)
                    .cloned()
                    .map(|id| (node, id))
            })
            .collect();
        assert!(nodes.len() >= 2);
        let (decal_owner, decal_id) = nodes[0].clone();
        let (trigger_owner, trigger_id) = nodes[1].clone();
        project.loaded.graph.insert_component(
            decal_owner,
            Decal3D {
                texture: Some("decals/native-burn".into()),
                size: [1.0, 1.0],
                color: [1.0; 4],
                lifetime: Some(2.0),
                fade: true,
            },
        )?;
        project.loaded.graph.insert_component(
            trigger_owner,
            TriggerDecal3D {
                decal: Decal3D {
                    texture: Some("decals/native-trigger".into()),
                    size: [1.0, 1.0],
                    color: [0.5; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
                despawn_on_exit: true,
            },
        )?;
        let mut runtime = StandaloneRuntime::start(registry, project, true)?;
        runtime.target = target;
        runtime.decals.spawn_triggered(
            &mut runtime.project.loaded.graph,
            trigger_owner,
            voxy_scene::Transform::default(),
            Decal3D {
                texture: Some("decals/native-trigger".into()),
                size: [1.0, 1.0],
                color: [1.0; 4],
                lifetime: Some(1.0),
                fade: true,
            },
        )?;
        runtime.decals.step(0.5);
        let bytes = runtime.save_bytes()?;
        let mut reloaded = runtime.reloaded_slot_bytes(&bytes)?;
        let restored_owner = reloaded
            .project
            .loaded
            .resolve(&decal_id)
            .ok_or("missing restored decal owner")?;
        let restored_trigger = reloaded
            .project
            .loaded
            .resolve(&trigger_id)
            .ok_or("missing restored trigger owner")?;
        let restored_runtime = reloaded
            .project
            .loaded
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .ok_or("missing restored runtime decal")?;
        assert!((reloaded.decals.remaining(restored_owner).unwrap() - 1.5).abs() < 1e-6);
        assert!((reloaded.decals.remaining(restored_runtime).unwrap() - 0.5).abs() < 1e-6);
        assert!((reloaded.decals.alpha(restored_owner) - 0.75).abs() < 1e-6);
        assert_eq!(reloaded.decals.len(), 2);
        assert_eq!(
            reloaded
                .project
                .loaded
                .graph
                .component::<Decal3D>(restored_owner)?
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/native-burn")
        );
        assert_eq!(
            reloaded
                .project
                .loaded
                .graph
                .component::<Decal3D>(restored_runtime)?
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/native-trigger")
        );
        assert_eq!(
            reloaded
                .decals
                .remove_triggered(&mut reloaded.project.loaded.graph, restored_trigger)?,
            1
        );
        assert!(
            reloaded
                .project
                .loaded
                .graph
                .component::<Decal3D>(restored_runtime)
                .is_err()
        );
        // Saving after the trigger-exit despawn must not resurrect the runtime
        // decal node or its trigger binding on the next restore.
        let after_exit_bytes = reloaded.save_bytes()?;
        let mut after_exit = reloaded.reloaded_slot_bytes(&after_exit_bytes)?;
        assert!(
            after_exit
                .project
                .loaded
                .resolve(&ObjectId("runtime-decal-000000".into()))
                .is_none(),
            "despawned runtime decal resurrected on restore"
        );
        let after_exit_owner = after_exit
            .project
            .loaded
            .resolve(&decal_id)
            .ok_or("missing post-exit decal owner")?;
        let after_exit_trigger = after_exit
            .project
            .loaded
            .resolve(&trigger_id)
            .ok_or("missing post-exit trigger owner")?;
        assert_eq!(after_exit.decals.len(), 1);
        assert_eq!(after_exit.decals.remaining(after_exit_owner), Some(1.5));
        assert_eq!(
            after_exit
                .decals
                .remove_triggered(&mut after_exit.project.loaded.graph, after_exit_trigger)?,
            0,
            "trigger binding resurrected after exit despawn"
        );
        let mut legacy_value = serde_json::to_value(Slot::decode(&bytes)?)?;
        legacy_value.as_object_mut().unwrap().remove("decals");
        let legacy_bytes = serde_json::from_value::<Slot>(legacy_value)?.encode()?;
        let mut legacy = runtime.reloaded_slot_bytes(&legacy_bytes)?;
        let legacy_owner = legacy
            .project
            .loaded
            .resolve(&decal_id)
            .ok_or("missing legacy decal owner")?;
        let legacy_trigger = legacy
            .project
            .loaded
            .resolve(&trigger_id)
            .ok_or("missing legacy trigger owner")?;
        let legacy_runtime = legacy
            .project
            .loaded
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .ok_or("missing legacy runtime decal")?;
        assert_eq!(legacy.decals.remaining(legacy_owner), Some(2.0));
        assert_eq!(legacy.decals.remaining(legacy_runtime), Some(1.0));
        assert_eq!(
            legacy
                .project
                .loaded
                .graph
                .component::<Decal3D>(legacy_owner)?
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/native-burn")
        );
        assert_eq!(
            legacy
                .decals
                .remove_triggered(&mut legacy.project.loaded.graph, legacy_trigger)?,
            0
        );
        // Even when the original slot captured expired/suppressed decals, a
        // legacy slot without `decals` rebuilds every descriptor with fresh
        // timers and no trigger bindings (never restores suppression state).
        let mut suppressed = runtime;
        let suppressed_runtime_owner = suppressed
            .project
            .loaded
            .graph
            .components::<Decal3D>()
            .map(|(node, _)| node)
            .find(|node| *node != decal_owner)
            .ok_or("missing suppressed runtime decal owner")?;
        suppressed.decals.step(2.0);
        assert_eq!(suppressed.decals.remaining(decal_owner), None);
        assert_eq!(suppressed.decals.remaining(suppressed_runtime_owner), None);
        let suppressed_bytes = suppressed.save_bytes()?;
        // The checkpoint itself preserves both suppressed entries; a normal
        // restore (with `decals`) keeps them suppressed and still honours a
        // later trigger exit for the runtime decal.
        let suppressed_slot = serde_json::to_value(Slot::decode(&suppressed_bytes)?)?;
        assert!(
            suppressed_slot["decals"]["entries"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            suppressed_slot["decals"]["suppressed"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let mut suppressed_reloaded = suppressed.reloaded_slot_bytes(&suppressed_bytes)?;
        let suppressed_reloaded_owner = suppressed_reloaded
            .project
            .loaded
            .resolve(&decal_id)
            .ok_or("missing restored suppressed decal owner")?;
        let suppressed_reloaded_trigger = suppressed_reloaded
            .project
            .loaded
            .resolve(&trigger_id)
            .ok_or("missing restored suppressed trigger owner")?;
        let suppressed_reloaded_runtime = suppressed_reloaded
            .project
            .loaded
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .ok_or("missing restored suppressed runtime decal")?;
        assert_eq!(
            suppressed_reloaded
                .decals
                .remaining(suppressed_reloaded_owner),
            None
        );
        assert_eq!(
            suppressed_reloaded
                .decals
                .remaining(suppressed_reloaded_runtime),
            None
        );
        assert_eq!(
            suppressed_reloaded.decals.remove_triggered(
                &mut suppressed_reloaded.project.loaded.graph,
                suppressed_reloaded_trigger,
            )?,
            1
        );
        assert!(
            suppressed_reloaded
                .project
                .loaded
                .resolve(&ObjectId("runtime-decal-000000".into()))
                .is_none()
        );
        let mut suppressed_value = serde_json::to_value(Slot::decode(&suppressed_bytes)?)?;
        suppressed_value.as_object_mut().unwrap().remove("decals");
        let suppressed_legacy_bytes = serde_json::from_value::<Slot>(suppressed_value)?.encode()?;
        let mut suppressed_legacy = suppressed.reloaded_slot_bytes(&suppressed_legacy_bytes)?;
        let fresh_owner = suppressed_legacy
            .project
            .loaded
            .resolve(&decal_id)
            .ok_or("missing fresh legacy decal owner")?;
        let fresh_trigger = suppressed_legacy
            .project
            .loaded
            .resolve(&trigger_id)
            .ok_or("missing fresh legacy trigger owner")?;
        let fresh_runtime = suppressed_legacy
            .project
            .loaded
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .ok_or("missing fresh legacy runtime decal")?;
        assert_eq!(suppressed_legacy.decals.remaining(fresh_owner), Some(2.0));
        assert_eq!(suppressed_legacy.decals.remaining(fresh_runtime), Some(1.0));
        assert_eq!(
            suppressed_legacy
                .decals
                .remove_triggered(&mut suppressed_legacy.project.loaded.graph, fresh_trigger,)?,
            0
        );
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers native slot video roundtrip, continuation and legacy absence"
    )]
    fn native_slot_roundtrip_preserves_video_clock_and_legacy_absence()
    -> std::result::Result<(), Box<dyn Error>> {
        let target = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-3d-action");
        let registry = crate::loader::build_player_registry()?;
        let mut project = LoadedPlayerProject::open(&target, &registry)?;
        let (owner, id) = project
            .loaded
            .graph
            .nodes()
            .find_map(|(node, _, _)| {
                project
                    .loaded
                    .reserved_identity(node)
                    .cloned()
                    .map(|id| (node, id))
            })
            .ok_or("missing identified scene object")?;
        project.loaded.graph.insert_component(
            owner,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        )?;
        project.loaded.graph.insert_component(
            owner,
            UiImage {
                texture: "v/f0".into(),
                uv_min: [0.0; 2],
                uv_max: [1.0; 2],
                borders: [0.0; 4],
                tint: [1.0; 4],
                ..Default::default()
            },
        )?;
        project.loaded.graph.insert_component(
            owner,
            VideoPlayerElement {
                frames: vec!["v/f0".into(), "v/f1".into(), "v/f2".into(), "v/f3".into()],
                frames_per_second: 4.0,
                playback_speed: 2.0,
                time_update_mode: voxy_gameplay::VideoTimeUpdateMode::GameTime,
                render_mode: voxy_gameplay::VideoRenderMode::MaterialOverride,
                time_reference: voxy_gameplay::VideoTimeReference::ExternalTime,
                wait_for_first_frame: true,
                skip_on_drop: false,
                audio_output_mode: voxy_gameplay::VideoAudioOutputMode::Direct,
                audio_track_count: 2,
                controlled_audio_track_count: 2,
                controlled_audio_tracks: vec![1, 0],
                mute: true,
                volume: 0.25,
                looping: true,
                autoplay: true,
                start_frame: 0,
                aspect_ratio: voxy_gameplay::VideoAspectRatio::NoScaling,
                source_size: None,
                name: None,
                sheet: None,
            },
        )?;
        let mut runtime = StandaloneRuntime::start(registry, project, true)?;
        runtime.target = target;
        runtime.video.sync(&mut runtime.project.loaded.graph)?;
        runtime.video.step(&mut runtime.project.loaded.graph, 0.3)?;
        let before = runtime.video.state(owner).ok_or("missing video state")?;
        assert_eq!(before.playback_speed, 2.0);
        assert!(before.frame > 0);
        assert_eq!(
            before.render_mode,
            voxy_gameplay::VideoRenderMode::MaterialOverride
        );
        assert_eq!(
            before.time_reference,
            voxy_gameplay::VideoTimeReference::ExternalTime
        );
        assert!(before.wait_for_first_frame);
        assert!(!before.skip_on_drop);
        assert_eq!(
            before.audio_output_mode,
            voxy_gameplay::VideoAudioOutputMode::Direct
        );
        assert_eq!(before.audio_track_count, 2);
        assert_eq!(before.controlled_audio_track_count, 2);
        assert_eq!(before.controlled_audio_tracks, vec![1, 0]);
        assert!(before.mute);
        assert_eq!(before.volume, 0.25);

        let bytes = runtime.save_bytes()?;
        let slot_json = serde_json::to_value(Slot::decode(&bytes)?)?;
        assert_eq!(
            slot_json["video"]["entries"][0]["playback_speed_bits"].as_u64(),
            Some(u64::from(2.0_f32.to_bits()))
        );
        for key in [
            "render_mode",
            "time_reference",
            "wait_for_first_frame",
            "skip_on_drop",
            "audio_output_mode",
            "audio_track_count",
            "controlled_audio_track_count",
            "controlled_audio_tracks",
            "mute",
            "volume",
        ] {
            assert!(
                slot_json["video"]["entries"][0].get(key).is_none(),
                "native slot video checkpoint must not serialize {key}"
            );
        }
        let mut reloaded = runtime.reloaded_slot_bytes(&bytes)?;
        let restored_owner = reloaded
            .project
            .loaded
            .resolve(&id)
            .ok_or("missing restored video owner")?;
        let restored = reloaded
            .video
            .state(restored_owner)
            .ok_or("missing restored video state")?;
        assert_eq!(restored.frame, before.frame);
        assert_eq!(restored.elapsed.to_bits(), before.elapsed.to_bits());
        assert_eq!(restored.time.to_bits(), before.time.to_bits());
        assert_eq!(restored.playback_speed, 2.0);
        assert_eq!(restored.render_mode, before.render_mode);
        assert_eq!(restored.time_reference, before.time_reference);
        assert_eq!(restored.wait_for_first_frame, before.wait_for_first_frame);
        assert_eq!(restored.skip_on_drop, before.skip_on_drop);
        assert_eq!(restored.audio_output_mode, before.audio_output_mode);
        assert_eq!(restored.audio_track_count, before.audio_track_count);
        assert_eq!(
            restored.controlled_audio_track_count,
            before.controlled_audio_track_count
        );
        assert_eq!(
            restored.controlled_audio_tracks,
            before.controlled_audio_tracks
        );
        assert_eq!(restored.mute, before.mute);
        assert_eq!(restored.volume, before.volume);

        for dt in [0.05, 0.11, 0.23] {
            runtime.video.step(&mut runtime.project.loaded.graph, dt)?;
            reloaded
                .video
                .step(&mut reloaded.project.loaded.graph, dt)?;
            let a = runtime.video.state(owner).expect("original video state");
            let b = reloaded
                .video
                .state(restored_owner)
                .expect("restored video state");
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.elapsed.to_bits(), b.elapsed.to_bits());
            assert_eq!(a.time.to_bits(), b.time.to_bits());
            assert_eq!(a.playback_speed, b.playback_speed);
        }
        assert_eq!(runtime.save_bytes()?, reloaded.save_bytes()?);

        // A legacy slot without a video field restores an empty runtime that
        // discovers the authored player on its next sync.
        let mut legacy_value = serde_json::to_value(Slot::decode(&bytes)?)?;
        legacy_value.as_object_mut().unwrap().remove("video");
        let legacy_bytes = serde_json::from_value::<Slot>(legacy_value)?.encode()?;
        let mut legacy = runtime.reloaded_slot_bytes(&legacy_bytes)?;
        assert!(legacy.video.is_empty());
        let legacy_owner = legacy
            .project
            .loaded
            .resolve(&id)
            .ok_or("missing legacy video owner")?;
        legacy.video.step(&mut legacy.project.loaded.graph, 0.0)?;
        let discovered = legacy
            .video
            .state(legacy_owner)
            .ok_or("missing legacy video state")?;
        assert_eq!(discovered.frame, 0);
        assert_eq!(discovered.playback_speed, 2.0);
        assert_eq!(discovered.status, VideoPlaybackStatus::Playing);
        assert_eq!(discovered.render_mode, before.render_mode);
        assert_eq!(discovered.time_reference, before.time_reference);
        assert_eq!(discovered.wait_for_first_frame, before.wait_for_first_frame);
        assert_eq!(discovered.skip_on_drop, before.skip_on_drop);
        assert_eq!(discovered.audio_output_mode, before.audio_output_mode);
        assert_eq!(discovered.audio_track_count, before.audio_track_count);
        assert_eq!(
            discovered.controlled_audio_tracks,
            before.controlled_audio_tracks
        );
        assert_eq!(discovered.mute, before.mute);
        assert_eq!(discovered.volume, before.volume);

        // The same slot checkpoint round-trips a texture-sheet player: the
        // clock shape is unchanged and restore re-derives the cell UVs.
        let sheet_source = voxy_gameplay::VideoSpriteSheet {
            texture: "v/atlas".into(),
            columns: 2,
            rows: 2,
            frame_count: 4,
        };
        let mut sheet = runtime
            .project
            .loaded
            .graph
            .component::<VideoPlayerElement>(owner)?
            .ok_or("missing native video descriptor")?
            .clone();
        sheet.frames.clear();
        sheet.sheet = Some(sheet_source.clone());
        runtime
            .project
            .loaded
            .graph
            .insert_component(owner, sheet)?;
        runtime.video.step(&mut runtime.project.loaded.graph, 0.0)?;
        let sheet_before = runtime
            .video
            .state(owner)
            .ok_or("missing sheet video state")?;
        let sheet_image = runtime
            .project
            .loaded
            .graph
            .component::<UiImage>(owner)?
            .ok_or("missing sheet image")?
            .clone();
        let sheet_uv = sheet_source
            .frame_uv(sheet_before.frame)
            .ok_or("missing sheet frame uv")?;
        assert_eq!(sheet_image.texture, "v/atlas");
        assert_eq!([sheet_image.uv_min, sheet_image.uv_max], sheet_uv);

        let sheet_bytes = runtime.save_bytes()?;
        let sheet_slot = serde_json::to_value(Slot::decode(&sheet_bytes)?)?;
        assert_eq!(
            sheet_slot["video"]["entries"][0]["frames_len"].as_u64(),
            Some(4)
        );
        let mut sheet_reloaded = runtime.reloaded_slot_bytes(&sheet_bytes)?;
        let sheet_restored_owner = sheet_reloaded
            .project
            .loaded
            .resolve(&id)
            .ok_or("missing restored sheet owner")?;
        let sheet_restored = sheet_reloaded
            .video
            .state(sheet_restored_owner)
            .ok_or("missing restored sheet state")?;
        assert_eq!(sheet_restored.frame, sheet_before.frame);
        assert_eq!(
            sheet_restored.elapsed.to_bits(),
            sheet_before.elapsed.to_bits()
        );
        let sheet_restored_image = sheet_reloaded
            .project
            .loaded
            .graph
            .component::<UiImage>(sheet_restored_owner)?
            .ok_or("missing restored sheet image")?
            .clone();
        assert_eq!(sheet_restored_image.texture, "v/atlas");
        assert_eq!(
            [sheet_restored_image.uv_min, sheet_restored_image.uv_max],
            sheet_uv
        );

        for dt in [0.05, 0.11, 0.23] {
            runtime.video.step(&mut runtime.project.loaded.graph, dt)?;
            sheet_reloaded
                .video
                .step(&mut sheet_reloaded.project.loaded.graph, dt)?;
            let a = runtime.video.state(owner).ok_or("missing sheet state")?;
            let b = sheet_reloaded
                .video
                .state(sheet_restored_owner)
                .ok_or("missing restored sheet state")?;
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.elapsed.to_bits(), b.elapsed.to_bits());
            let ai = runtime
                .project
                .loaded
                .graph
                .component::<UiImage>(owner)?
                .ok_or("missing sheet image")?;
            let bi = sheet_reloaded
                .project
                .loaded
                .graph
                .component::<UiImage>(sheet_restored_owner)?
                .ok_or("missing restored sheet image")?;
            assert_eq!(ai.texture, bi.texture);
            assert_eq!(ai.uv_min, bi.uv_min);
            assert_eq!(ai.uv_max, bi.uv_max);
        }
        assert_eq!(runtime.save_bytes()?, sheet_reloaded.save_bytes()?);
        Ok(())
    }
}
