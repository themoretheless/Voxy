//! Bind an authored root frame to the accepted physical pose of its owner.
use super::{AnimationRuntime, PlaybackError, RootReference};
use std::{collections::BTreeMap, sync::Arc};
use voxy_assets::AssetId;
use voxy_model::ModelAsset;
use voxy_scene::{NodeId, SceneGraph};

impl AnimationRuntime {
    /// Captures a caller-selected authored reference at a known body pose.
    /// A live reference cannot be silently reset by another clip switch.
    pub fn initialize_root_reference(
        &mut self,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
        body_to_world: voxy_animation::RootRigidTransform,
        authored_to_body: voxy_animation::RootRigidEnclosure,
    ) -> Result<(), PlaybackError> {
        self.mark_changed();
        let body_to_world = voxy_animation::RootRigidEnclosure::from_transform(body_to_world)?;
        let state = self
            .owners
            .get_mut(&owner)
            .ok_or("root reference owner disappeared")?;
        if !Arc::ptr_eq(expected_model, &state.model) {
            return Err("root reference model changed".into());
        }
        if state.root_reference.is_some() {
            return Err("root reference is already initialized".into());
        }
        state.root_reference = Some(RootReference {
            authored_to_world: None,
            scale: voxy_animation::RootUniformScaleEnclosure::ONE,
            body_to_world,
            authored_to_body,
        });
        Ok(())
    }

    /// Captures an unblended root phase at an explicit accepted body pose.
    /// The caller chooses the current root frame. Later clip switches do
    /// not replace this anchor. Stored factor/compiler error remains conditional.
    pub fn initialize_root_reference_at_phase(
        &mut self,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
        body_to_world: voxy_animation::RootRigidTransform,
        current_root_to_body: voxy_animation::RootRigidEnclosure,
    ) -> Result<(), PlaybackError> {
        self.initialize_root_reference_at_scaled_phase(
            owner,
            expected_model,
            body_to_world,
            current_root_to_body,
            voxy_animation::RootUniformScaleEnclosure::ONE,
        )
    }

    fn initialize_root_reference_at_scaled_phase(
        &mut self,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
        body_to_world: voxy_animation::RootRigidTransform,
        current_root_to_body: voxy_animation::RootRigidEnclosure,
        scale: voxy_animation::RootUniformScaleEnclosure,
    ) -> Result<(), PlaybackError> {
        let state = self
            .owners
            .get(&owner)
            .ok_or("root reference owner disappeared")?;
        if !Arc::ptr_eq(expected_model, &state.model) {
            return Err("root reference model or binding changed".into());
        }
        if !state.settings.root_motion_rotation {
            return Err("phase root reference requires rigid root extraction".into());
        }
        let reference = state.playback.reference_at_current_phase(
            state.source_axes()?,
            current_root_to_body,
            scale,
        )?;
        self.initialize_root_reference(owner, expected_model, body_to_world, reference)?;
        self.owners
            .get_mut(&owner)
            .unwrap()
            .root_reference
            .as_mut()
            .unwrap()
            .scale = scale;
        Ok(())
    }

    /// Captures an explicit signed parent similarity at the published solver pose.
    #[expect(
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn capture_owner_reference_with_scale(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        physics: &voxy_gameplay::CharacterPhysics,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
        current_root_to_body: voxy_animation::RootRigidEnclosure,
        scale: f64,
    ) -> Result<Self, PlaybackError> {
        self.capture_owner_reference_with_similarity(
            scene,
            models,
            physics,
            owner,
            expected_model,
            current_root_to_body,
            voxy_animation::RootUniformScaleEnclosure::from_scale(scale)?,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn capture_owner_reference_with_similarity(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        physics: &voxy_gameplay::CharacterPhysics,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
        current_root_to_body: voxy_animation::RootRigidEnclosure,
        scale: voxy_animation::RootUniformScaleEnclosure,
    ) -> Result<Self, PlaybackError> {
        let pose = physics
            .accepted_pose(scene, owner)?
            .ok_or("root reference needs a current accepted body pose")?;
        let mut candidate = self.stage_owner_selection(scene, models, owner, expected_model)?;
        candidate.initialize_root_reference_at_scaled_phase(
            owner,
            expected_model,
            voxy_animation::RootRigidTransform {
                translation: pose.physical_center,
                rotation: pose.physical_rotation,
            },
            current_root_to_body,
            scale,
        )?;
        Ok(candidate)
    }

    pub fn capture_owner_reference_from_parent(
        &self,
        scene: &SceneGraph,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        physics: &voxy_gameplay::CharacterPhysics,
        owner: NodeId,
        expected_model: &Arc<ModelAsset>,
    ) -> Result<Self, PlaybackError> {
        let candidate = self.stage_owner_selection(scene, models, owner, expected_model)?;
        let state = &candidate.owners[&owner];
        let mapping = state.root_mapping()?;
        candidate.capture_owner_reference_with_similarity(
            scene,
            models,
            physics,
            owner,
            expected_model,
            mapping.frame,
            mapping.scale,
        )
    }
}
