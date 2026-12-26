//! Fixed-tick animation authority. Rendering receives immutable accepted frames.
#[path = "animation_runtime_checkpoint.rs"]
pub mod checkpoint;
mod parent_basis;
#[path = "root_reference_checkpoint.rs"]
mod reference_checkpoint;
mod root_reference;
use crate::PlaybackError;
use crate::{ModelAnimation, ModelInstance, ModelPart, model_playback::ModelPlayback};
use parent_basis::{
    constant_parent_basis, constant_parent_similarity_enclosure, retarget_parent_basis,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};
use voxy_animation::AnimatorFrame;
use voxy_assets::AssetId;
use voxy_model::ModelAsset;
use voxy_scene::{NodeId, SceneGraph, SceneId};

pub const MAX_OWNERS: usize = 128;

/// Adds fixed-step model playback to the character and liquid transaction.
pub fn schedule() -> Result<&'static voxy_scene::SchedulePlan, voxy_scene::ScheduleError> {
    static PLAN: std::sync::OnceLock<Result<voxy_scene::SchedulePlan, voxy_scene::ScheduleError>> =
        std::sync::OnceLock::new();
    PLAN.get_or_init(|| {
        voxy_gameplay::gameplay_schedule()?
            .with_resource_access(
                "character.step",
                voxy_scene::SystemAccess {
                    resource: "animation.playback".into(),
                    write: true,
                },
            )?
            .with_resource_access(
                "character.step",
                voxy_scene::SystemAccess {
                    resource: "liquid.world".into(),
                    write: true,
                },
            )
    })
    .as_ref()
    .map_err(Clone::clone)
}

#[derive(Clone, Copy, Debug)]
struct RootReference {
    scale: voxy_animation::RootUniformScaleEnclosure,
    body_to_world: voxy_animation::RootRigidEnclosure,
    authored_to_body: voxy_animation::RootRigidEnclosure,
    // Explicit and legacy references initially provide the body-local
    // enclosure only. Once projected, keep the same world anchor for life.
    authored_to_world: Option<voxy_animation::RootRigidEnclosure>,
}
impl RootReference {
    fn transport(&mut self, body: voxy_animation::RootRigidEnclosure) -> Result<(), PlaybackError> {
        let world = match self.authored_to_world {
            Some(world) => world,
            None => self.body_to_world.compose(&self.authored_to_body)?,
        };
        // Reintegrating previous input intervals compounds dependency error
        // even at rest. Always reproject the unchanged world enclosure.
        let projected = body.inverse()?.compose(&world)?;
        self.authored_to_world = Some(world);
        self.authored_to_body = projected;
        self.body_to_world = body;
        Ok(())
    }

    fn matches(&self, other: &Self) -> bool {
        let bounds = |world: voxy_animation::RootRigidEnclosure| {
            (world.translation_bounds(), world.rotation_bounds())
        };
        self.authored_to_world.map(bounds) == other.authored_to_world.map(bounds)
            && self.scale.bounds() == other.scale.bounds()
            && self.body_to_world.translation_bounds() == other.body_to_world.translation_bounds()
            && self.body_to_world.rotation_bounds() == other.body_to_world.rotation_bounds()
            && self.authored_to_body.translation_bounds()
                == other.authored_to_body.translation_bounds()
            && self.authored_to_body.rotation_bounds() == other.authored_to_body.rotation_bounds()
    }
}

#[derive(Debug)]
pub struct PreparedOwnerFade {
    motion: crate::model_playback::PreparedModelFadeMotion,
    scene: SceneId,
    owner: NodeId,
    asset: AssetId,
    settings: ModelAnimation,
    reference: RootReference,
    model: Arc<ModelAsset>,
    animation_model: Arc<ModelAsset>,
    retarget_profile: Option<crate::ModelRetarget>,
    feet_settings: Option<crate::ModelFootPlacement>,
}
/// Collision admission policy for a fade already expressed in body-local space.
#[derive(Clone, Copy, Debug)]
pub struct OwnerFadeAdmission {
    pub coordinate_axis: usize,
    pub evaluation_radius: f64,
    pub evaluation_axes: Option<[f64; 3]>,
}

#[derive(Debug)]
pub struct AdmittedOwnerFade<'a> {
    prepared: &'a PreparedOwnerFade,
}
impl AdmittedOwnerFade<'_> {
    /// Common-reference preparation already maps the field into body-local space.
    pub fn request(
        &self,
        coordinate_axis: usize,
        evaluation_radius: f64,
    ) -> voxy_gameplay::CharacterCertifiedFadeMotion<'_> {
        self.prepared.motion.request(
            glam::DQuat::IDENTITY,
            glam::Vec3::ZERO,
            1.,
            coordinate_axis,
            evaluation_radius,
        )
    }
}
impl PreparedOwnerFade {
    /// Call at the transaction boundary before borrowing the scene for physics.
    pub fn admit_scene<'a>(
        &'a self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
    ) -> Result<AdmittedOwnerFade<'a>, PlaybackError> {
        self.validate_scene(scene, models)?;
        Ok(AdmittedOwnerFade { prepared: self })
    }
    fn validate_scene(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
    ) -> Result<(), PlaybackError> {
        if scene.identity() != self.scene {
            return Err("staged fade scene changed".into());
        }
        let instance = scene
            .component::<ModelInstance>(self.owner)?
            .ok_or("fade model instance disappeared")?;
        if instance.asset != self.asset
            || !models
                .get(&instance.asset)
                .is_some_and(|model| Arc::ptr_eq(model, &self.model))
        {
            return Err("staged fade scene asset changed".into());
        }
        if scene
            .component::<ModelPart>(self.owner)?
            .is_some_and(|part| part.node != u32::MAX)
        {
            return Err("staged fade owner became a hierarchy part".into());
        }
        let profile = scene
            .component::<crate::ModelRetarget>(self.owner)?
            .cloned();
        if let Some(mapping) = &profile
            && !models
                .get(&AssetId(mapping.source.clone()))
                .is_some_and(|model| Arc::ptr_eq(model, &self.animation_model))
        {
            return Err("staged fade source revision changed".into());
        }
        if profile != self.retarget_profile {
            return Err("staged fade scene retarget profile changed".into());
        }
        let mut settings = scene
            .component::<ModelAnimation>(self.owner)?
            .cloned()
            .unwrap_or(ModelAnimation {
                clip: (!self.animation_model.animations.is_empty()).then_some(0),
                ..Default::default()
            });
        settings.validate(
            Some(self.animation_model.animations.len()),
            Some(self.animation_model.skeleton.joints().len()),
        )?;
        settings.clip = settings.resolve_clip(&self.animation_model)?;
        let feet = scene
            .component::<crate::ModelFootPlacement>(self.owner)?
            .filter(|feet| !feet.feet.is_empty());
        if feet != self.feet_settings.as_ref() {
            return Err("staged fade scene foot binding changed".into());
        }
        if settings != self.settings {
            return Err("staged fade scene animation settings changed".into());
        }
        Ok(())
    }
    fn matches(&self, owner: &Owner) -> bool {
        Arc::ptr_eq(&self.model, &owner.model)
            && Arc::ptr_eq(&self.animation_model, &owner.animation_model)
            && self.settings == owner.settings
            && self.retarget_profile == owner.retarget_profile
            && self.feet_settings.as_ref()
                == owner
                    .feet
                    .as_ref()
                    .map(super::foot_placement::FootRuntime::settings)
            && owner
                .root_reference
                .is_some_and(|reference| self.reference.matches(&reference))
    }
}

#[derive(Clone, Debug)]
struct Owner {
    root_reference: Option<RootReference>,
    model: Arc<ModelAsset>,
    animation_model: Arc<ModelAsset>,
    retarget_profile: Option<crate::ModelRetarget>,
    retarget_binding: Option<voxy_animation::RetargetBinding>,
    settings: ModelAnimation,
    playback: ModelPlayback,
    frame: Arc<AnimatorFrame>,
    feet: Option<crate::foot_placement::FootRuntime>,
}
impl Owner {
    // The reference transports authored motion into accepted body space.
    // Select source axes before integration, then apply this similarity once.
    fn root_mapping(&self) -> Result<voxy_animation::RetargetRootSimilarity, PlaybackError> {
        let joint = self.settings.resolve_motion_joint(&self.animation_model)?;
        let axes = self.settings.root_motion_axes;
        if let Some(binding) = &self.retarget_binding {
            let profile = self
                .retarget_profile
                .as_ref()
                .ok_or("retarget root reference profile disappeared")?;
            return Ok(profile.root_similarity(
                &self.animation_model,
                &self.model,
                binding,
                joint,
                axes,
            )?);
        }
        let (frame, scale) = constant_parent_similarity_enclosure(&self.model, joint)?;
        Ok(voxy_animation::RetargetRootSimilarity {
            target_joint: joint,
            source_axes: axes,
            frame,
            scale,
        })
    }

    fn source_axes(&self) -> Result<[bool; 3], PlaybackError> {
        let axes = self.settings.root_motion_axes;
        if let Some(binding) = &self.retarget_binding {
            let joint = self.settings.resolve_motion_joint(&self.animation_model)?;
            Ok(binding.source_root_motion_axes(joint, axes)?)
        } else {
            Ok(axes)
        }
    }
}

static NEXT_ANIMATION_CHANGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationChangeToken(u64);
impl AnimationChangeToken {
    fn fresh() -> Self {
        Self(
            NEXT_ANIMATION_CHANGE
                .fetch_update(
                    std::sync::atomic::Ordering::Relaxed,
                    std::sync::atomic::Ordering::Relaxed,
                    |n| n.checked_add(1),
                )
                .expect("animation change token space exhausted"),
        )
    }
}
#[derive(Clone, Debug)]
pub struct AnimationRuntime {
    change: AnimationChangeToken,
    scene: Option<SceneId>,
    owners: HashMap<NodeId, Owner>,
    serial: u64,
    motions: Vec<(NodeId, glam::Vec3)>,
    rotations: Vec<(
        NodeId,
        voxy_animation::RootRigidPath,
        glam::DQuat,
        glam::Vec3,
        f64,
    )>,
}
impl Default for AnimationRuntime {
    fn default() -> Self {
        Self {
            change: AnimationChangeToken::fresh(),
            scene: None,
            owners: Default::default(),
            serial: 0,
            motions: Vec::new(),
            rotations: Vec::new(),
        }
    }
}
#[allow(dead_code)]
impl AnimationRuntime {
    pub fn owner_count(&self) -> usize {
        self.owners.len()
    }

    pub fn settings(&self, owner: NodeId) -> Option<&ModelAnimation> {
        self.owners.get(&owner).map(|state| &state.settings)
    }
    pub fn is_transitioning(&self, owner: NodeId) -> Option<bool> {
        self.owners
            .get(&owner)
            .map(|state| state.playback.has_transition())
    }
    pub fn has_root_reference(&self, owner: NodeId) -> bool {
        self.owners
            .get(&owner)
            .is_some_and(|state| state.root_reference.is_some())
    }

    pub fn change_token(&self) -> AnimationChangeToken {
        self.change
    }
    fn mark_changed(&mut self) {
        self.change = AnimationChangeToken::fresh();
    }

    /// Stages from the owner-held authored frame; never substitutes a clip's
    /// current phase for the reference retained after physical acceptance.
    #[expect(
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn prepare_owner_fade(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
        dt: f64,
        origin_tolerance: f64,
        angular_tolerance: f64,
        max_spans: usize,
    ) -> Result<Option<PreparedOwnerFade>, PlaybackError> {
        // This single-model API can authorize only a clip on that same
        // revision. Scene selection supplies both revisions for retargeting.
        self.prepare_bound_fade(
            scene,
            models,
            owner,
            (expected_model, expected_model),
            dt,
            origin_tolerance,
            angular_tolerance,
            max_spans,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "same policy and budgets as prepare_owner_fade"
    )]
    fn prepare_bound_fade(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        owner: NodeId,
        (target, source): (&Arc<ModelAsset>, &Arc<ModelAsset>),
        dt: f64,
        origin_tolerance: f64,
        angular_tolerance: f64,
        max_spans: usize,
    ) -> Result<Option<PreparedOwnerFade>, PlaybackError> {
        let state = self.owners.get(&owner).ok_or("fade owner disappeared")?;
        if !Arc::ptr_eq(target, &state.model) {
            return Err("fade target model changed".into());
        }
        if !Arc::ptr_eq(source, &state.animation_model) {
            return Err("fade source model changed".into());
        }
        if !state.settings.root_motion_rotation {
            return Err("certified owner fade requires rigid root extraction".into());
        }
        let reference = state
            .root_reference
            .ok_or("fade root reference is not initialized")?;
        state
            .playback
            .prepare_certified_fade_wall(dt, state.source_axes()?, max_spans)?
            .map(|prepared| {
                let motion = prepared.bind_original_sources_common_similarity(
                    owner,
                    reference.authored_to_body,
                    reference.scale,
                    origin_tolerance,
                    angular_tolerance,
                    max_spans,
                )?;
                let asset = scene
                    .component::<ModelInstance>(owner)?
                    .ok_or("fade model instance disappeared")?
                    .asset
                    .clone();
                let prepared = PreparedOwnerFade {
                    motion,
                    scene: self.scene.ok_or("fade scene disappeared")?,
                    owner,
                    asset,
                    settings: state.settings.clone(),
                    reference,
                    model: state.model.clone(),
                    animation_model: state.animation_model.clone(),
                    retarget_profile: state.retarget_profile.clone(),
                    feet_settings: state.feet.as_ref().map(|feet| feet.settings().clone()),
                };
                prepared.validate_scene(scene, models)?;
                Ok(prepared)
            })
            .transpose()
    }

    /// Admits a selection change without advancing its clocks or replacing the
    /// accepted displayed frame. Resource rebinding remains in ordinary prepare.
    pub fn stage_owner_selection(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
    ) -> Result<Self, PlaybackError> {
        if self.scene != Some(scene.identity()) {
            return Err("animation selection scene changed".into());
        }
        let state = self
            .owners
            .get(&owner)
            .ok_or("animation selection owner disappeared")?;
        let instance = scene
            .component::<ModelInstance>(owner)?
            .ok_or("animation selection model disappeared")?;
        if !Arc::ptr_eq(expected_model, &state.model)
            || !models
                .get(&instance.asset)
                .is_some_and(|model| Arc::ptr_eq(model, &state.model))
        {
            return Err("animation selection model changed".into());
        }
        let profile = scene.component::<crate::ModelRetarget>(owner)?.cloned();
        let animation_model = match &profile {
            Some(profile) => models
                .get(&AssetId(profile.source.clone()))
                .ok_or("retarget source is not loaded")?,
            None => expected_model,
        };
        if profile != state.retarget_profile
            || !Arc::ptr_eq(animation_model, &state.animation_model)
        {
            return Err("animation selection binding changed".into());
        }
        if scene
            .component::<ModelPart>(owner)?
            .is_some_and(|part| part.node != u32::MAX)
        {
            return Err("animation selection owner became a hierarchy part".into());
        }
        let mut settings = scene
            .component::<ModelAnimation>(owner)?
            .cloned()
            .unwrap_or(ModelAnimation {
                clip: (!animation_model.animations.is_empty()).then_some(0),
                ..Default::default()
            });
        settings.validate(
            Some(animation_model.animations.len()),
            Some(animation_model.skeleton.joints().len()),
        )?;
        settings.clip = settings.resolve_clip(animation_model)?;
        let feet = scene
            .component::<crate::ModelFootPlacement>(owner)?
            .filter(|feet| !feet.feet.is_empty());
        if feet
            != state
                .feet
                .as_ref()
                .map(super::foot_placement::FootRuntime::settings)
        {
            return Err("animation selection foot binding changed".into());
        }
        if let Some(feet) = feet {
            let name = settings
                .clip
                .and_then(|index| animation_model.animations.get(index))
                .map(|clip| clip.name());
            for foot in &feet.feet {
                foot.contact_keys(name)?;
            }
        }
        let (playback, _, _, _) =
            prepare_playback_selection(Some(state), animation_model, &settings, true)?;
        let mut candidate = self.clone();
        candidate.mark_changed();
        let next = candidate.owners.get_mut(&owner).unwrap();
        if next.settings.root_motion_joint != settings.root_motion_joint
            || next.settings.root_motion_bone != settings.root_motion_bone
            || next.settings.root_motion_axes != settings.root_motion_axes
            || next.settings.root_motion_rotation != settings.root_motion_rotation
        {
            next.root_reference = None;
        }
        next.settings = settings;
        next.playback = playback;
        candidate.motions.clear();
        candidate.rotations.clear();
        Ok(candidate)
    }

    /// Stage scene selections and compile every initialized rigid fade before any
    /// clock advances. Quality limits are supplied by the caller; this does not
    /// invent a production sampling-error allowance.
    pub fn prepare_scene_fades(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        dt: f64,
        origin_tolerance: f64,
        angular_tolerance: f64,
        max_spans: usize,
    ) -> Result<(Self, Vec<PreparedOwnerFade>), PlaybackError> {
        let mut candidate = self.clone();
        candidate.mark_changed();
        let mut prepared = Vec::new();
        for (owner, instance) in scene.active_components::<ModelInstance>() {
            let Some(state) = candidate.owners.get(&owner) else {
                continue;
            };
            if state.root_reference.is_none() {
                continue;
            }
            let Some(model) = models.get(&instance.asset) else {
                continue;
            };
            // Asset/binding changes belong to ordinary preparation, which resets
            // the retained reference before another certified plan is admitted.
            let profile = scene.component::<crate::ModelRetarget>(owner)?;
            let feet = scene
                .component::<crate::ModelFootPlacement>(owner)?
                .filter(|settings| !settings.feet.is_empty());
            let source = match profile {
                Some(profile) => models
                    .get(&AssetId(profile.source.clone()))
                    .ok_or("retarget source is not loaded")?,
                None => model,
            };
            if !state.settings.root_motion_rotation
                || !Arc::ptr_eq(model, &state.model)
                || profile != state.retarget_profile.as_ref()
                || !Arc::ptr_eq(source, &state.animation_model)
                || feet
                    != state
                        .feet
                        .as_ref()
                        .map(super::foot_placement::FootRuntime::settings)
            {
                continue;
            }
            candidate = candidate.stage_owner_selection(scene, models, owner, model)?;
            let state = &candidate.owners[&owner];
            if state.root_reference.is_some()
                && state.playback.has_transition()
                && let Some(fade) = candidate.prepare_bound_fade(
                    scene,
                    models,
                    owner,
                    (model, source),
                    dt,
                    origin_tolerance,
                    angular_tolerance,
                    max_spans,
                )?
            {
                prepared.push(fade);
            }
        }
        Ok((candidate, prepared))
    }

    /// Production fixed tick. Stage every selection first, then publish clocks,
    /// physical bodies and displayed poses through one mixed transaction.
    pub fn fixed_step(
        &self,
        scene: &mut SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        physics: &mut voxy_gameplay::CharacterPhysics,
        input: &mut voxy_input::InputMap,
        dt: f64,
    ) -> Result<Self, voxy_gameplay::CharacterTickError<PlaybackError>> {
        use voxy_gameplay::CharacterTickError;
        // Approximation quality targets in the common body/world frame. These
        // bound field approximation; numerical evaluation is derived by physics.
        let (candidate, plans) = self
            .prepare_scene_fades(
                scene,
                models,
                dt,
                1e-4,
                1e-4,
                voxy_gameplay::MAX_CHARACTER_TRAJECTORY_SPANS,
            )
            .map_err(CharacterTickError::Preparation)?;
        let requests = plans
            .iter()
            .map(|plan| {
                let orientation = match physics.accepted_pose(scene, plan.owner)? {
                    Some(pose) => pose.physical_rotation,
                    None => scene.local(plan.owner)?.rotation.as_dquat().normalize(),
                };
                let preferred = voxy_gameplay::rigid_source_coordinate_axis(
                    orientation,
                    glam::DQuat::IDENTITY,
                    1,
                );
                Ok((
                    plan,
                    OwnerFadeAdmission {
                        coordinate_axis: plan.motion.automatic_coordinate_axis(preferred)?,
                        evaluation_radius: 0.,
                        evaluation_axes: None,
                    },
                ))
            })
            .collect::<Result<Vec<_>, PlaybackError>>()
            .map_err(CharacterTickError::Preparation)?;
        let (_, accepted) =
            candidate.fixed_step_owner_fades(scene, models, physics, input, dt, &requests)?;
        Ok(accepted)
    }

    /// Complete scene-driven selection, plan admission and physical publication
    /// through the same mixed-tick transaction used by explicitly prepared fades.
    #[expect(
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn fixed_step_scene_fades(
        &self,
        scene: &mut SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        physics: &mut voxy_gameplay::CharacterPhysics,
        input: &mut voxy_input::InputMap,
        dt: f64,
        origin_tolerance: f64,
        angular_tolerance: f64,
        max_spans: usize,
        frames: &BTreeMap<NodeId, OwnerFadeAdmission>,
    ) -> Result<
        (Vec<voxy_gameplay::AppliedCharacterTrajectoryMotion>, Self),
        voxy_gameplay::CharacterTickError<PlaybackError>,
    > {
        let (candidate, plans) = self
            .prepare_scene_fades(
                scene,
                models,
                dt,
                origin_tolerance,
                angular_tolerance,
                max_spans,
            )
            .map_err(voxy_gameplay::CharacterTickError::Preparation)?;
        let requests = plans
            .iter()
            .map(|plan| {
                frames
                    .get(&plan.owner)
                    .copied()
                    .map(|frame| (plan, frame))
                    .ok_or_else(|| PlaybackError::from("fade evaluation frame is missing"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(voxy_gameplay::CharacterTickError::Preparation)?;
        if requests.len() != frames.len() {
            return Err(voxy_gameplay::CharacterTickError::Preparation(
                "fade evaluation frame has no active plan".into(),
            ));
        }
        candidate.fixed_step_owner_fades(scene, models, physics, input, dt, &requests)
    }

    /// Revalidates scene admission and performs physics plus accepted-pose
    /// preparation without exposing an intervening scene mutation opportunity.
    pub fn fixed_step_owner_fades(
        &self,
        scene: &mut SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        physics: &mut voxy_gameplay::CharacterPhysics,
        input: &mut voxy_input::InputMap,
        dt: f64,
        fades: &[(&PreparedOwnerFade, OwnerFadeAdmission)],
    ) -> Result<
        (Vec<voxy_gameplay::AppliedCharacterTrajectoryMotion>, Self),
        voxy_gameplay::CharacterTickError<PlaybackError>,
    > {
        use voxy_gameplay::CharacterTickError;
        let admitted = fades
            .iter()
            .map(|(prepared, _)| {
                let owner = self
                    .owners
                    .get(&prepared.owner)
                    .ok_or("fade owner disappeared")?;
                if !prepared.matches(owner) {
                    return Err("staged fade owner settings or root reference changed".into());
                }
                prepared.admit_scene(scene, models)
            })
            .collect::<Result<Vec<_>, PlaybackError>>()
            .map_err(CharacterTickError::Preparation)?;
        let requests = admitted
            .iter()
            .zip(fades)
            .map(|(admitted, (_, frame))| {
                let mut request = admitted.request(frame.coordinate_axis, frame.evaluation_radius);
                request.evaluation_axes = frame.evaluation_axes;
                request
            })
            .collect::<Vec<_>>();
        let deferred = fades
            .iter()
            .map(|(prepared, _)| prepared.owner)
            .collect::<HashSet<_>>();
        let ordinary = self
            .prepare_deferred(scene, models, dt, &deferred)
            .map_err(CharacterTickError::Preparation)?;
        let ordinary_paths = ordinary.trajectories();
        physics.fixed_step_with_mixed_certified_fade_preparation(
            scene,
            input,
            dt,
            ordinary.motions(),
            &ordinary_paths,
            &requests,
            |preview, budget| {
                let mut candidate = ordinary.clone();
                for admitted in &admitted {
                    let owner = admitted.prepared.owner;
                    let receipt = preview
                        .motions
                        .iter()
                        .find(|receipt| receipt.owner == owner)
                        .ok_or("fade receipt disappeared")?;
                    let pose = preview
                        .characters
                        .iter()
                        .find(|pose| pose.owner == owner)
                        .ok_or("fade accepted pose disappeared")?;
                    candidate =
                        candidate.accept_fade(&admitted.prepared.model, admitted, receipt, pose)?;
                }
                candidate.prepare_accepted_pose(preview, budget)
            },
        )
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// Registers markers on the owner's animation source (including retargeting).
    pub fn set_clip_events(
        &mut self,
        owner: NodeId,
        clip: usize,
        events: Vec<voxy_animation::ClipEvent>,
    ) -> Result<(), PlaybackError> {
        self.mark_changed();
        self.owners
            .get_mut(&owner)
            .ok_or("animation event owner is not loaded")?
            .playback
            .set_clip_events(clip, events)
    }
    /// Drain only the runtime adopted after the enclosing scene transaction.
    /// Owner ordering is stable; occurrence ordering within an owner is retained.
    pub fn take_events(&mut self) -> Vec<(NodeId, voxy_animation::ClipEventOccurrence)> {
        self.mark_changed();
        let mut owners: Vec<_> = self.owners.keys().copied().collect();
        owners.sort();
        let mut events = Vec::new();
        for owner in owners {
            for event in self
                .owners
                .get_mut(&owner)
                .expect("existing owner")
                .playback
                .take_events()
            {
                events.push((owner, event));
            }
        }
        events
    }
    pub fn motions(&self) -> &[(NodeId, glam::Vec3)] {
        &self.motions
    }
    pub fn trajectories(&self) -> Vec<voxy_gameplay::CharacterRigidTrajectoryMotion<'_>> {
        self.rotations
            .iter()
            .map(|(owner, trajectory, basis, origin, scale)| {
                voxy_gameplay::CharacterRigidTrajectoryMotion {
                    owner: *owner,
                    trajectory,
                    basis: *basis,
                    origin: *origin,
                    scale: *scale,
                }
            })
            .collect()
    }
    pub fn has_foot_placement(&self) -> bool {
        self.owners.values().any(|owner| owner.feet.is_some())
    }
    pub fn requires_pose_preparation(&self) -> bool {
        self.has_foot_placement()
            || self.owners.values().any(|owner| {
                owner.root_reference.is_some()
                    || (owner.settings.root_motion_rotation && owner.settings.clip.is_some())
            })
    }
    pub fn prepare_accepted_pose(
        mut self,
        preview: &voxy_gameplay::CharacterTickPreview,
        budget: &mut voxy_gameplay::SupportQueryBudget,
    ) -> Result<Self, PlaybackError> {
        self.mark_changed();
        for accepted in &preview.characters {
            let Some(owner) = self.owners.get_mut(&accepted.owner) else {
                continue;
            };
            if let Some(reference) = &mut owner.root_reference {
                let body = voxy_animation::RootRigidEnclosure::from_transform(
                    voxy_animation::RootRigidTransform {
                        translation: accepted.physical_center,
                        rotation: accepted.physical_rotation,
                    },
                )?;
                reference.transport(body)?;
            } else if owner.settings.root_motion_rotation && owner.settings.clip.is_some() {
                let voxy_animation::RetargetRootSimilarity {
                    source_axes: axes,
                    frame,
                    scale,
                    ..
                } = owner.root_mapping()?;
                let authored_to_body = owner
                    .playback
                    .reference_at_current_phase(axes, frame, scale)?;
                let body_to_world = voxy_animation::RootRigidEnclosure::from_transform(
                    voxy_animation::RootRigidTransform {
                        translation: accepted.physical_center,
                        rotation: accepted.physical_rotation,
                    },
                )?;
                let mut reference = RootReference {
                    scale,
                    body_to_world,
                    authored_to_body,
                    authored_to_world: None,
                };
                reference.transport(body_to_world)?;
                owner.root_reference = Some(reference);
            }
            let Some(feet) = &mut owner.feet else {
                continue;
            };
            let support = preview.support.for_character(accepted.owner, budget)?;
            owner.frame = Arc::new(crate::foot_placement::correct_at_phase(
                feet,
                &owner.model,
                (*owner.frame).clone(),
                accepted.world_matrix.as_dmat4(),
                accepted.grounded,
                &support,
                budget,
                owner
                    .playback
                    .pose_blend_phases()
                    .map(|phase| phase.target.clip.name()),
                owner.playback.contact_phase(),
                owner.playback.contact_interval(),
                owner.playback.pose_blend_phases(),
                owner.playback.source_contact_interval(),
                owner.playback.frozen_source_tick(),
            )?);
            owner.model.validate_morph_frame(&owner.frame)?;
        }
        Ok(self)
    }
    /// Rebuilds the displayed frame from the physically accepted playback,
    /// retaining the same extraction/retarget owner used by ordinary ticks.
    pub fn accept_fade(
        mut self,
        expected_model: &Arc<ModelAsset>,
        admitted: &AdmittedOwnerFade<'_>,
        receipt: &voxy_gameplay::AppliedCharacterTrajectoryMotion,
        accepted_pose: &voxy_gameplay::AcceptedCharacterPose,
    ) -> Result<Self, PlaybackError> {
        self.mark_changed();
        let staged = admitted.prepared;
        let owner = self
            .owners
            .get_mut(&receipt.owner)
            .ok_or("fade owner disappeared")?;
        if accepted_pose.owner != receipt.owner || !Arc::ptr_eq(expected_model, &owner.model) {
            return Err("fade target model changed".into());
        }
        if !staged.matches(owner) {
            return Err("staged fade owner settings or root reference changed".into());
        }
        let (playback, frame) = staged.motion.accepted_playback(&owner.playback, receipt)?;
        let (frame, _) = prepare_displayed_frame(
            frame,
            &owner.model,
            &owner.settings,
            owner.retarget_binding.as_ref(),
        )?;
        owner.playback = playback;
        owner.frame = Arc::new(frame);
        // prepare_deferred owns the tick serial; each accepted owner only
        // replaces its staged playback/frame within that same transaction.
        Ok(self)
    }

    pub fn clip_name(&self, owner: NodeId) -> Option<&str> {
        Some(
            self.owners
                .get(&owner)?
                .playback
                .pose_blend_phases()?
                .target
                .clip
                .name(),
        )
    }
    pub fn clip_phase(&self, owner: NodeId) -> Option<f64> {
        self.owners.get(&owner)?.playback.contact_phase()
    }
    pub fn serial(&self) -> u64 {
        self.serial
    }
    pub fn checkpoint_frame_roots(&self) -> Vec<(NodeId, Arc<AnimatorFrame>)> {
        let mut roots: Vec<_> = self
            .owners
            .iter()
            .map(|(owner, state)| (*owner, state.frame.clone()))
            .collect();
        roots.sort_by_key(|(owner, _)| *owner);
        roots
    }
    /// Join a detached restored frame to its explicitly archived shared owner.
    /// Exact native checkpoint equality prevents merging different accepted states.
    pub fn restore_shared_frame(
        &mut self,
        owner: NodeId,
        frame: Arc<AnimatorFrame>,
        max: usize,
    ) -> Result<(), PlaybackError> {
        let previous = self
            .owners
            .get(&owner)
            .ok_or("missing shared runtime frame owner")?
            .frame
            .clone();
        // A runtime-only alias class may already have been restored before the
        // outer GPU join. Admit every target first, then transfer the whole class.
        for state in self
            .owners
            .values()
            .filter(|state| Arc::ptr_eq(&state.frame, &previous))
        {
            state.model.validate_morph_frame(&frame)?;
            let encode = |frame: &AnimatorFrame| {
                frame
                    .checkpoint(&state.model.skeleton, max)
                    .and_then(|saved| saved.to_json(max))
                    .map_err(|error| error.to_string())
            };
            if encode(&state.frame)? != encode(&frame)? {
                return Err("shared accepted frame contents differ".into());
            }
        }
        for state in self
            .owners
            .values_mut()
            .filter(|state| Arc::ptr_eq(&state.frame, &previous))
        {
            state.frame = frame.clone();
        }
        Ok(())
    }
    pub fn frame(&self, owner: NodeId, model: &Arc<ModelAsset>) -> Option<Arc<AnimatorFrame>> {
        let state = self.owners.get(&owner)?;
        Arc::ptr_eq(&state.model, model).then(|| state.frame.clone())
    }
    pub fn synchronize(&mut self, scene: &SceneGraph) -> Result<(), PlaybackError> {
        if self.scene.is_some_and(|id| id != scene.identity()) {
            return Err("foreign animation scene".into());
        }
        self.mark_changed();
        self.owners.retain(|owner, _| {
            scene
                .component::<ModelInstance>(*owner)
                .ok()
                .flatten()
                .is_some()
                && scene
                    .component::<ModelPart>(*owner)
                    .ok()
                    .flatten()
                    .is_none_or(|part| part.node == u32::MAX)
        });
        Ok(())
    }
    /// Stage one fixed tick; publish the returned owner only after physics accepts.
    pub fn prepare(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        dt: f32,
    ) -> Result<Self, PlaybackError> {
        self.prepare_wall(scene, models, f64::from(dt))
    }

    pub fn prepare_wall(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        dt: f64,
    ) -> Result<Self, PlaybackError> {
        self.prepare_deferred(scene, models, dt, &HashSet::new())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn prepare_deferred(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        dt: f64,
        deferred: &HashSet<NodeId>,
    ) -> Result<Self, PlaybackError> {
        if !dt.is_finite() || dt <= 0.0 || dt > f64::from(0.1_f32) {
            return Err("invalid fixed animation timestep".into());
        }
        let mut next = self.clone();
        next.motions.clear();
        next.rotations.clear();
        let mut rotation_spans = 0_usize;
        next.synchronize(scene)?;
        next.scene = Some(scene.identity());
        // Imported hierarchy parts reference the shared model but own no clocks.
        // Inactive logical owners count too: their retained playback consumes storage.
        let owner_count = scene
            .components::<ModelInstance>()
            .filter(|(owner, instance)| {
                (models.contains_key(&instance.asset) || next.owners.contains_key(owner))
                    && scene
                        .component::<ModelPart>(*owner)
                        .ok()
                        .flatten()
                        .is_none_or(|part| part.node == u32::MAX)
            })
            .count();
        if owner_count > MAX_OWNERS {
            return Err("animation owner capacity exceeded".into());
        }
        for (owner, instance) in scene.active_components::<ModelInstance>() {
            if deferred.contains(&owner) {
                continue;
            }
            // The graph component owns its complete fixed-step pose and clocks.
            // Never also sample clip markers, root motion or an ordinary transition.
            if scene
                .component::<crate::ModelAnimationGraph>(owner)?
                .is_some()
            {
                next.owners.remove(&owner);
                continue;
            }
            if scene
                .component::<ModelPart>(owner)?
                .is_some_and(|part| part.node != u32::MAX)
            {
                continue;
            }
            let Some(model) = models.get(&instance.asset) else {
                continue;
            };
            let profile = scene.component::<crate::ModelRetarget>(owner)?.cloned();
            let animation_model = if let Some(profile) = &profile {
                models
                    .get(&AssetId(profile.source.clone()))
                    .ok_or("retarget source is not loaded")?
            } else {
                model
            };
            let current = next.owners.get(&owner);
            let same_binding = current.is_some_and(|old| {
                old.retarget_profile == profile
                    && old.model.skeleton.joints() == model.skeleton.joints()
            });
            let binding = if let Some(profile) = &profile {
                // Explicit morph mappings compile against immutable node
                // layouts; a target/source revision change requires a fresh
                // binding even when the skeletal palette is compatible.
                let morph_models_stable = profile.morphs.is_empty()
                    || current.is_some_and(|old| {
                        Arc::ptr_eq(&old.model, model)
                            && Arc::ptr_eq(&old.animation_model, animation_model)
                    });
                if let Some(old) = current.filter(|old| {
                    same_binding
                        && Arc::ptr_eq(&old.animation_model, animation_model)
                        && morph_models_stable
                }) {
                    old.retarget_binding.clone()
                } else {
                    Some(profile.compile_models(animation_model, model)?)
                }
            } else {
                None
            };
            let mut settings = scene
                .component::<ModelAnimation>(owner)?
                .cloned()
                .unwrap_or(ModelAnimation {
                    clip: (!animation_model.animations.is_empty()).then_some(0),
                    ..Default::default()
                });
            settings.validate(
                Some(animation_model.animations.len()),
                Some(animation_model.skeleton.joints().len()),
            )?;
            settings.clip = settings.resolve_clip(animation_model)?;

            let (mut playback, same_clip, compatible_model, reload_transition) =
                prepare_playback_selection(current, animation_model, &settings, same_binding)?;
            let source_axes = if settings.root_motion_rotation {
                if let Some(binding) = &binding {
                    binding.source_root_motion_axes(
                        settings.resolve_motion_joint(animation_model)?,
                        settings.root_motion_axes,
                    )?
                } else {
                    settings.root_motion_axes
                }
            } else {
                settings.root_motion_axes
            };
            let (mut frame, mut trajectory) = playback.advance_with_motion_wall(
                dt,
                settings.root_motion_rotation,
                source_axes,
                |_, frame, path| Ok((frame.clone(), path.cloned())),
            )?;
            if let Some(binding) = &binding
                && let Some(path) = trajectory.as_ref()
            {
                trajectory = Some(binding.apply_root_path(
                    path,
                    frame.root_motion_joint,
                    settings.root_motion_axes,
                )?);
            }
            let (displayed, extracted_displacement) =
                prepare_displayed_frame(frame, model, &settings, binding.as_ref())?;
            frame = displayed;
            if settings.root_motion_rotation
                || settings.root_motion_axes.into_iter().any(|axis| axis)
            {
                if scene
                    .component::<voxy_gameplay::CharacterBody>(owner)?
                    .is_none()
                {
                    return Err("root motion requires a CharacterBody on the model owner".into());
                }
                let (basis, rotation_basis, scale) = if let Some(profile) = &profile {
                    retarget_parent_basis(
                        model,
                        animation_model,
                        profile,
                        frame.root_motion_joint,
                        settings.root_motion_rotation,
                    )?
                } else {
                    constant_parent_basis(model, &settings, frame.root_motion_joint)?
                };
                let displacement = extracted_displacement;
                let world = scene.world_matrix(owner)?;
                let displacement = world.transform_vector3(basis.transform_vector3(displacement));
                if !basis.is_finite() || !displacement.is_finite() {
                    return Err("root motion coordinate conversion overflow".into());
                }
                if !settings.root_motion_rotation {
                    next.motions.push((owner, displacement));
                }
                if settings.root_motion_rotation {
                    let origin = basis.w_axis.truncate();
                    if !origin.is_finite() {
                        return Err("root trajectory origin conversion overflow".into());
                    }
                    if let Some(trajectory) = trajectory {
                        rotation_spans = rotation_spans
                            .checked_add(trajectory.spans().len())
                            .ok_or("root rotation span overflow")?;
                        if rotation_spans > voxy_gameplay::MAX_CHARACTER_TRAJECTORY_SPANS {
                            return Err(
                                "aggregate root rotation trajectory capacity exceeded".into()
                            );
                        }
                        next.rotations
                            .push((owner, trajectory, rotation_basis, origin, scale));
                    }
                }
            }
            let feet = if let Some(foot_settings) = scene
                .component::<crate::ModelFootPlacement>(owner)?
                .filter(|settings| !settings.feet.is_empty())
            {
                if scene
                    .component::<voxy_gameplay::CharacterBody>(owner)?
                    .is_none()
                {
                    return Err("foot placement requires a CharacterBody on the model owner".into());
                }
                if let Some(feet) = current
                    .filter(|_| {
                        (compatible_model || reload_transition)
                            && (same_clip
                                || playback.has_transition()
                                || playback.source_contact_interval().is_some()
                                || playback.frozen_source_tick().is_some())
                    })
                    .and_then(|old| old.feet.as_ref())
                    .filter(|feet| feet.matches(foot_settings))
                {
                    Some(feet.clone())
                } else {
                    Some(crate::foot_placement::new_with_clips(
                        model,
                        foot_settings.clone(),
                        &animation_model.animations,
                    )?)
                }
            } else {
                None
            };
            let frame = Arc::new(frame);
            next.owners.insert(
                owner,
                Owner {
                    root_reference: current
                        .filter(|old| {
                            Arc::ptr_eq(&old.model, model)
                                && Arc::ptr_eq(&old.animation_model, animation_model)
                                && old.retarget_profile == profile
                                && old.settings.root_motion_joint == settings.root_motion_joint
                                && old.settings.root_motion_bone == settings.root_motion_bone
                                && old.settings.root_motion_axes == settings.root_motion_axes
                                && old.settings.root_motion_rotation
                                    == settings.root_motion_rotation
                        })
                        .and_then(|old| old.root_reference),
                    model: model.clone(),
                    animation_model: animation_model.clone(),
                    retarget_profile: profile,
                    retarget_binding: binding,
                    settings,
                    playback,
                    frame,
                    feet,
                },
            );
        }
        next.serial = next
            .serial
            .checked_add(1)
            .ok_or("animation tick overflow")?;
        Ok(next)
    }
}

fn prepare_playback_selection(
    current: Option<&Owner>,
    animation_model: &Arc<ModelAsset>,
    settings: &ModelAnimation,
    same_binding: bool,
) -> Result<(ModelPlayback, bool, bool, bool), PlaybackError> {
    let named_identity = current.is_some_and(|old| {
        !settings.clip_name.is_empty() && old.settings.clip_name == settings.clip_name
    });
    let same_clip = current.is_some_and(|old| old.settings.clip == settings.clip || named_identity);
    let compatible_model = current.is_some_and(|old| {
        same_binding
            && (Arc::ptr_eq(&old.animation_model, animation_model)
                || old.playback.can_rebind(animation_model, named_identity))
    });
    let reload_transition = same_binding
        && !compatible_model
        && settings.transition_seconds > 0.
        && current.is_some_and(|old| {
            same_clip
                && old.animation_model.skeleton.joints() == animation_model.skeleton.joints()
                && old.animation_model.morph_basis_compatible(animation_model)
                && old
                    .settings
                    .clip
                    .zip(settings.clip)
                    .is_some_and(|(old_index, index)| {
                        old.animation_model
                            .animations
                            .get(old_index)
                            .zip(animation_model.animations.get(index))
                            .is_some_and(|(a, b)| a.name() == b.name())
                    })
        });
    let mut playback = if current.is_none_or(|old| {
        !(compatible_model || reload_transition)
            || (!same_clip
                && (settings.transition_seconds == 0.
                    || old.settings.clip.is_none()
                    || settings.clip.is_none()))
    }) {
        ModelPlayback::new(animation_model.clone(), settings.clone())?
    } else {
        let mut playback = current.unwrap().playback.clone();
        playback.rebind(animation_model.clone())?;
        if reload_transition {
            playback.reload_clip(
                settings.clip.ok_or("missing reload target")?,
                settings.transition_seconds,
            )?;
        }
        if !same_clip {
            playback.transition_to_clip(
                settings.clip.ok_or("missing transition target")?,
                settings.transition_seconds,
            )?;
        }
        playback.set_speed(settings.speed)?;
        playback.set_root_motion_joint(settings.resolve_motion_joint(animation_model)?)?;
        playback
    };
    if current.is_some_and(|old| {
        (!settings.events.is_empty() || !old.settings.events.is_empty())
            && (settings.events != old.settings.events
                || settings.clip != old.settings.clip
                || !Arc::ptr_eq(&old.animation_model, animation_model))
    }) {
        playback.bind_authored_events(settings)?;
    }
    Ok((playback, same_clip, compatible_model, reload_transition))
}

pub fn prepare_displayed_frame(
    mut frame: AnimatorFrame,
    model: &ModelAsset,
    settings: &ModelAnimation,
    binding: Option<&voxy_animation::RetargetBinding>,
) -> Result<(AnimatorFrame, glam::Vec3), PlaybackError> {
    let extracted =
        settings.root_motion_rotation || settings.root_motion_axes.into_iter().any(|axis| axis);
    if let Some(binding) = binding {
        frame = if extracted {
            binding.apply_frame(&frame)
        } else {
            binding.apply_pose_frame(&frame)
        }?;
    }
    let mut displacement = glam::Vec3::ZERO;
    if extracted {
        (frame, displacement) =
            frame.into_in_place_translation(&model.skeleton, settings.root_motion_axes)?;
        if settings.root_motion_rotation {
            frame = frame.without_root_rotation(&model.skeleton)?;
        }
    }
    settings.apply_morph_weights(model, &mut frame)?;
    model.validate_morph_frame(&frame)?;
    Ok((frame, displacement))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod rotation_tests;

#[cfg(test)]
mod morph_tests;
