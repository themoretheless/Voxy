//! Optional Unity-style `ParticleSystemRenderer` settings for 3D particles.
//!
//! [`ParticleRenderer3D`] is an optional `game.particle-renderer-3d.v1`
//! component on the same scene node as a [`ParticleEmitter3D`]. Absent, the
//! host renders the legacy screen-aligned billboard exactly as before.
//!
//! The four render modes:
//!
//! * `billboard` (default): the legacy camera-facing logical-pixel quad.
//!   `size` is the quad width and height, `rotation` turns it around the
//!   center and the other scale fields are ignored.
//! * `stretched_billboard`: the screen quad follows the particle's projected
//!   screen-space velocity direction plus `Particle3D::rotation`. Its
//!   perpendicular width stays `size`; its length is
//!   `size * length_scale * velocity_scale * speed` (`speed` is the world-space
//!   velocity magnitude), clamped to [`MAX_STRETCHED_BILLBOARD_LENGTH`]. A zero
//!   (or view-aligned) velocity, `velocity_scale == 0` or a zero `length_scale`
//!   falls back to a regular billboard with `Particle3D::rotation`.
//! * `horizontal_billboard`: a world-space quad in the world XZ plane (its
//!   normal is world +Y). `size` is still interpreted as logical screen
//!   pixels: the quad's world extent is chosen so its projected edge length at
//!   the particle origin is `size * camera_scale`, then all four corners are
//!   projected and clipped together. `particle.rotation` is ignored.
//! * `vertical_billboard`: a world-space quad containing world +Y and the
//!   horizontal camera right vector `cross(+Y, view_dir)`; it faces the
//!   camera horizontally. Same `size -> world extent` mapping, `camera_scale`
//!   and rotation rule as the horizontal mode.
//!
//! `length_scale` and `velocity_scale` apply only to `stretched_billboard`;
//! `camera_scale` applies only to the two world-aligned modes (a value of
//! `0.0` collapses them, which culls the quad). World-aligned modes cull the
//! whole quad when any corner is behind the camera or outside the clip volume
//! or when the projected quad is degenerate (for example viewed edge-on).
//!
//! One renderer exists per node because scene components are keyed by type;
//! a renderer on an inactive node is ignored (it is not counted toward
//! [`MAX_PARTICLE_RENDERERS`] and its emitter is not simulated), and a
//! renderer whose owner has no [`ParticleEmitter3D`] is rejected. Live
//! particles resolve their owning emitter's current renderer via
//! [`ParticleSystem::particle_renderer`].

use super::*;

/// Maximum number of effectively active `game.particle-renderer-3d.v1`
/// components. Matches the 64-active-emitter cap; inactive nodes are ignored.
pub const MAX_PARTICLE_RENDERERS: usize = 64;

/// Unity-style billboard render mode for one emitter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleRenderMode3D {
    /// Legacy screen-aligned logical-pixel billboard, rotated by the particle.
    #[default]
    Billboard,
    /// Screen billboard stretched along the projected screen-space velocity.
    StretchedBillboard,
    /// World-space quad in the XZ plane, facing up.
    HorizontalBillboard,
    /// World-space quad containing world +Y, facing the camera horizontally.
    VerticalBillboard,
}

/// How one emitter's billboards are oriented by the host renderers.
///
/// Serialized as `game.particle-renderer-3d.v1`. All fields have defaults and
/// all-default values serialize as `{}` (legacy descriptors stay unchanged);
/// unknown fields are rejected.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleRenderer3D {
    /// Billboard variant; `billboard` (the default) is the legacy path.
    #[serde(default, skip_serializing_if = "is_billboard")]
    pub render_mode: ParticleRenderMode3D,
    /// Stretched length multiplier (`0.1..=20.0`, default `2.0`).
    /// Ignored outside `stretched_billboard`.
    #[serde(
        default = "default_length_scale",
        skip_serializing_if = "is_default_length_scale"
    )]
    pub length_scale: f32,
    /// Stretched speed multiplier (`0.0..=10.0`, default `1.0`).
    /// `0.0` disables stretching. Ignored outside `stretched_billboard`.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub velocity_scale: f32,
    /// World-aligned size multiplier (`0.0..=10.0`, default `1.0`). Multiplies
    /// the logical-pixel `size` target converted into a world-space quad for
    /// `horizontal_billboard` and `vertical_billboard`; `0.0` culls them.
    /// Ignored outside the two world-aligned modes.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub camera_scale: f32,
}

fn default_length_scale() -> f32 {
    2.0
}

fn default_one() -> f32 {
    1.0
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_billboard(mode: &ParticleRenderMode3D) -> bool {
    *mode == ParticleRenderMode3D::Billboard
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_length_scale(value: &f32) -> bool {
    *value == default_length_scale()
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_one(value: &f32) -> bool {
    *value == default_one()
}

impl Default for ParticleRenderer3D {
    fn default() -> Self {
        Self {
            render_mode: ParticleRenderMode3D::Billboard,
            length_scale: default_length_scale(),
            velocity_scale: default_one(),
            camera_scale: default_one(),
        }
    }
}

impl ParticleRenderer3D {
    /// Smallest accepted `length_scale`.
    pub const MIN_LENGTH_SCALE: f32 = 0.1;
    /// Largest accepted `length_scale`.
    pub const MAX_LENGTH_SCALE: f32 = 20.0;
    /// Largest accepted `velocity_scale`.
    pub const MAX_VELOCITY_SCALE: f32 = 10.0;
    /// Largest accepted `camera_scale`.
    pub const MAX_CAMERA_SCALE: f32 = 10.0;

    /// Whether this renderer is the legacy `billboard` mode (all scale fields
    /// are ignored by the host geometry).
    #[must_use]
    pub fn is_billboard(&self) -> bool {
        self.render_mode == ParticleRenderMode3D::Billboard
    }

    /// Whether every field is finite and inside its documented range.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.length_scale.is_finite()
            && (Self::MIN_LENGTH_SCALE..=Self::MAX_LENGTH_SCALE).contains(&self.length_scale)
            && self.velocity_scale.is_finite()
            && (0.0..=Self::MAX_VELOCITY_SCALE).contains(&self.velocity_scale)
            && self.camera_scale.is_finite()
            && (0.0..=Self::MAX_CAMERA_SCALE).contains(&self.camera_scale)
    }
}

/// Validates every `game.particle-renderer-3d.v1` descriptor in `scene`
/// (including inactive nodes), the same-owner emitter requirement and the
/// active renderer budget.
///
/// This is the scene metadata hook for `validate_common_game_descriptors` and
/// the same check [`ParticleSystem::build`] and [`ParticleSystem::sync`] run.
/// Inactive nodes still have their descriptor and owner validated, but they
/// are ignored by the budget and by the live system.
///
/// # Errors
/// Rejects invalid renderer descriptors, renderers whose owner has no
/// `game.particle-emitter-3d.v1`, and more than [`MAX_PARTICLE_RENDERERS`]
/// effectively active renderers.
pub fn validate_particle_renderers(scene: &SceneGraph) -> Result<(), GameplayError> {
    let mut active = 0_usize;
    for (owner, renderer) in scene.components::<ParticleRenderer3D>() {
        if !renderer.valid() {
            return Err("invalid game.particle-renderer-3d.v1 descriptor".into());
        }
        if scene.component::<ParticleEmitter3D>(owner)?.is_none() {
            return Err(
                "game.particle-renderer-3d.v1 requires a same-owner game.particle-emitter-3d.v1"
                    .into(),
            );
        }
        if scene.active_in_hierarchy(owner)? {
            active += 1;
            if active > MAX_PARTICLE_RENDERERS {
                return Err("particle renderer capacity".into());
            }
        }
    }
    Ok(())
}

/// Reads the same-owner renderer for an active emitter owner, defaulting to
/// the legacy billboard when no `game.particle-renderer-3d.v1` is authored.
pub(super) fn renderer_for(
    scene: &SceneGraph,
    owner: NodeId,
) -> Result<ParticleRenderer3D, GameplayError> {
    Ok(scene
        .component::<ParticleRenderer3D>(owner)?
        .copied()
        .unwrap_or_default())
}

impl ParticleSystem {
    /// Renderer settings for the live particle at `index`.
    ///
    /// `None` only when `index` is out of range. A particle whose emitter has
    /// no authored `game.particle-renderer-3d.v1` reports the all-default
    /// [`ParticleRenderer3D`] (legacy `billboard`). Settings are resolved from
    /// the same-owner scene component on `build`/`sync`; `sync` also updates
    /// live particles when the renderer is added, changed or removed.
    #[must_use]
    pub fn particle_renderer(&self, index: usize) -> Option<ParticleRenderer3D> {
        let emitter_id = *self.particle_emitters.get(index)?;
        self.emitters
            .iter()
            .find(|state| state.id == emitter_id)
            .map(|state| state.renderer)
    }

    /// Render mode applied to the live particle at `index`, or `None` when the
    /// index is out of range. Legacy emitters report
    /// [`ParticleRenderMode3D::Billboard`].
    #[must_use]
    pub fn particle_render_mode(&self, index: usize) -> Option<ParticleRenderMode3D> {
        self.particle_renderer(index)
            .map(|renderer| renderer.render_mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ParticleEmitter3D, ParticleSimulationSpace3D, ParticleSystem,
        validate_authoring_game_descriptors,
    };
    use voxy_scene::{NodeId, Transform};

    fn burst_emitter() -> ParticleEmitter3D {
        ParticleEmitter3D {
            initial_burst: 1,
            lifetime: 1.0,
            gravity: 0.0,
            size: 2.0,
            ..ParticleEmitter3D::default()
        }
    }

    fn with_emitter(renderer: Option<ParticleRenderer3D>, active: bool) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(8);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, burst_emitter()).unwrap();
        if let Some(renderer) = renderer {
            scene.insert_component(owner, renderer).unwrap();
        }
        scene.set_active(owner, active).unwrap();
        (scene, owner)
    }

    fn stretched() -> ParticleRenderer3D {
        ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::StretchedBillboard,
            length_scale: 3.0,
            velocity_scale: 2.0,
            camera_scale: 1.0,
        }
    }

    #[test]
    fn renderer_serde_defaults_skip_defaults_and_roundtrip() {
        let default: ParticleRenderer3D = serde_json::from_str("{}").unwrap();
        assert_eq!(default, ParticleRenderer3D::default());
        assert_eq!(default.render_mode, ParticleRenderMode3D::Billboard);
        assert_eq!(default.length_scale, 2.0);
        assert_eq!(default.velocity_scale, 1.0);
        assert_eq!(default.camera_scale, 1.0);
        assert_eq!(
            serde_json::to_value(default).unwrap(),
            serde_json::json!({})
        );

        let full: ParticleRenderer3D = serde_json::from_str(
            r#"{"render_mode":"stretched_billboard","length_scale":3.0,"velocity_scale":2.0,"camera_scale":1.5}"#,
        )
        .unwrap();
        assert_eq!(full, stretched_with_camera(1.5));
        assert_eq!(
            serde_json::to_value(full).unwrap(),
            serde_json::json!({
                "render_mode": "stretched_billboard",
                "length_scale": 3.0,
                "velocity_scale": 2.0,
                "camera_scale": 1.5
            })
        );
        let restored: ParticleRenderer3D =
            serde_json::from_str(&serde_json::to_value(full).unwrap().to_string()).unwrap();
        assert_eq!(restored, full);

        for mode in [
            "billboard",
            "stretched_billboard",
            "horizontal_billboard",
            "vertical_billboard",
        ] {
            let parsed: ParticleRenderer3D =
                serde_json::from_str(&format!(r#"{{"render_mode":"{mode}"}}"#)).unwrap();
            assert!(parsed.valid(), "{mode}");
        }
        assert!(
            serde_json::from_str::<ParticleRenderer3D>(
                r#"{"render_mode":"stretched_billboard","bogus":1}"#
            )
            .unwrap_err()
            .to_string()
            .contains("unknown field")
        );
        assert!(
            serde_json::from_str::<ParticleRenderer3D>(r#"{"render_mode":"sideways"}"#).is_err()
        );
    }

    fn stretched_with_camera(camera_scale: f32) -> ParticleRenderer3D {
        ParticleRenderer3D {
            camera_scale,
            ..stretched()
        }
    }

    #[test]
    fn renderer_validation_bounds_and_registry_name() {
        let valid = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::HorizontalBillboard,
            length_scale: 0.1,
            velocity_scale: 0.0,
            camera_scale: 10.0,
        };
        assert!(valid.valid());
        let valid = ParticleRenderer3D {
            length_scale: 20.0,
            velocity_scale: 10.0,
            camera_scale: 0.0,
            ..valid
        };
        assert!(valid.valid());
        for (field, value) in [
            ("length_scale", 0.09_f32),
            ("length_scale", 20.01),
            ("velocity_scale", -0.01),
            ("velocity_scale", 10.01),
            ("camera_scale", -0.01),
            ("camera_scale", 10.01),
            ("length_scale", f32::NAN),
            ("velocity_scale", f32::INFINITY),
            ("camera_scale", f32::NEG_INFINITY),
        ] {
            let mut renderer = ParticleRenderer3D::default();
            match field {
                "length_scale" => renderer.length_scale = value,
                "velocity_scale" => renderer.velocity_scale = value,
                _ => renderer.camera_scale = value,
            }
            assert!(!renderer.valid(), "{field}={value}");
        }

        let mut registry = voxy_scene::ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        assert!(
            registry
                .schemas()
                .any(|name| name == "game.particle-renderer-3d.v1")
        );
    }

    #[test]
    fn build_and_sync_map_particles_to_same_owner_renderers() {
        let mut scene = SceneGraph::new(8);
        let plain = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(plain, burst_emitter()).unwrap();
        let stretched_owner = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(1.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene
            .insert_component(stretched_owner, burst_emitter())
            .unwrap();
        scene
            .insert_component(stretched_owner, stretched())
            .unwrap();
        let horizontal = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::HorizontalBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
        };
        let third = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::new(2.0, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(third, burst_emitter()).unwrap();
        scene.insert_component(third, horizontal).unwrap();

        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(system.len(), 3);
        let renderer_at = |x: f32| {
            let index = system
                .particles()
                .iter()
                .position(|particle| (particle.position[0] - x).abs() < 1e-5)
                .unwrap();
            (
                system.particle_renderer(index).unwrap(),
                system.particle_render_mode(index).unwrap(),
            )
        };
        assert_eq!(
            renderer_at(0.0),
            (
                ParticleRenderer3D::default(),
                ParticleRenderMode3D::Billboard
            )
        );
        assert_eq!(
            renderer_at(1.0),
            (stretched(), ParticleRenderMode3D::StretchedBillboard)
        );
        assert_eq!(
            renderer_at(2.0),
            (horizontal, ParticleRenderMode3D::HorizontalBillboard)
        );
        assert!(system.particle_renderer(3).is_none());
        assert!(system.particle_render_mode(3).is_none());

        // `sync` picks up live renderer edits and removal.
        let vertical = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::VerticalBillboard,
            ..ParticleRenderer3D::default()
        };
        scene.insert_component(plain, vertical).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(
            system.particle_renderer(0).unwrap().render_mode,
            ParticleRenderMode3D::VerticalBillboard
        );
        scene.remove_component::<ParticleRenderer3D>(plain).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(
            system.particle_renderer(0).unwrap(),
            ParticleRenderer3D::default()
        );
    }

    #[test]
    fn invalid_misplaced_and_over_budget_renderers_are_rejected() {
        // Invalid descriptor on an emitter owner: metadata, build and sync all reject.
        let (scene, _) = with_emitter(
            Some(ParticleRenderer3D {
                length_scale: f32::NAN,
                ..ParticleRenderer3D::default()
            }),
            true,
        );
        let error = validate_authoring_game_descriptors(&scene, 64).unwrap_err();
        assert!(error.to_string().contains("game.particle-renderer-3d.v1"));
        assert!(ParticleSystem::build(&scene, 8).is_err());

        // Renderer on a node without an emitter is rejected.
        let mut scene = SceneGraph::new(8);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, ParticleRenderer3D::default())
            .unwrap();
        let error = validate_authoring_game_descriptors(&scene, 64).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("same-owner game.particle-emitter-3d.v1")
        );
        assert!(ParticleSystem::build(&scene, 8).is_err());

        // A valid renderer on an inactive emitter is ignored by the live system,
        // but a bad descriptor is still a metadata error.
        let (mut scene, _) = with_emitter(Some(stretched()), false);
        assert!(validate_authoring_game_descriptors(&scene, 64).is_ok());
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        assert_eq!(system.emitter_count(), 0);
        let owner = scene.components::<ParticleRenderer3D>().next().unwrap().0;
        scene
            .insert_component(
                owner,
                ParticleRenderer3D {
                    length_scale: 0.0,
                    ..ParticleRenderer3D::default()
                },
            )
            .unwrap();
        assert!(validate_authoring_game_descriptors(&scene, 64).is_err());
        assert!(ParticleSystem::build(&scene, 8).is_err());

        // The active renderer budget is 64; inactive renderers do not count.
        let mut scene = SceneGraph::new(80);
        for index in 0..MAX_PARTICLE_RENDERERS {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene.insert_component(owner, burst_emitter()).unwrap();
            let mut renderer = ParticleRenderer3D::default();
            if index == 0 {
                renderer.render_mode = ParticleRenderMode3D::StretchedBillboard;
            }
            scene.insert_component(owner, renderer).unwrap();
        }
        assert!(validate_particle_renderers(&scene).is_ok());
        let extra = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(extra, burst_emitter()).unwrap();
        scene
            .insert_component(extra, ParticleRenderer3D::default())
            .unwrap();
        assert_eq!(
            validate_particle_renderers(&scene).unwrap_err().to_string(),
            "particle renderer capacity"
        );
        scene.set_active(extra, false).unwrap();
        assert!(validate_particle_renderers(&scene).is_ok());
    }

    #[test]
    fn retired_emitters_keep_their_renderer_for_live_particles() {
        // Changing simulation space or moving the emitter must not lose the
        // renderer mapping, and a retired emitter's live particle keeps its
        // last renderer even after the node deactivates.
        let (mut scene, owner) = with_emitter(Some(stretched()), true);
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        let emitter: ParticleEmitter3D = scene
            .component::<ParticleEmitter3D>(owner)
            .unwrap()
            .unwrap()
            .clone();
        let mut local = emitter;
        local.simulation_space = ParticleSimulationSpace3D::Local;
        scene.insert_component(owner, local).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.particle_renderer(0), Some(stretched()));
        scene.set_active(owner, false).unwrap();
        system.sync(&scene).unwrap();
        assert_eq!(system.len(), 1);
        assert_eq!(
            system.particle_render_mode(0),
            Some(ParticleRenderMode3D::StretchedBillboard)
        );
    }
}
