//! Scene-collider collision for particles: a bounded first step toward Unity
//! `ParticleSystem` world collision.
//!
//! [`ParticleModule3D::WorldCollision`] probes the segment a particle travelled
//! during the current step against the same affine boxes used by the character
//! support queries (`BoxCollider` plus active `CharacterBody`). The snapshot is
//! a [`SceneQueries::from_scene`] built once per stepping pass (never per
//! particle) and every probe is a [`RayQuery`] `solid = false` cast, so an
//! outside-to-inside crossing reports the entry face and its outward normal.
//! The segment starts at the position before integration (after legacy
//! `Collider` responses) and ends at the integrated position. A particle that
//! starts inside a collider is not treated as a contact: its `started_inside`
//! exit hit is ignored.
//!
//! # Response
//!
//! On the first entry contact of a `WorldCollision` module (at most one contact
//! per particle and module per step; after a contact the remaining modules of
//! the step see no motion):
//!
//! * `position = hit.position + normal * 1e-4` (pushed out of the face);
//! * with `n = velocity · normal` and `n < 0`,
//!   `velocity = (velocity - normal * n) * (1 - dampen) + normal * (-n * bounce)`;
//! * `lifetime -= lifetime_loss` seconds, clamped to zero; the particle dies
//!   when `age >= lifetime`;
//! * `kill` ends the particle on the contact instead of bouncing.
//!
//! A particle is only considered when it moved this step, and only an
//! outside-to-inside crossing counts: touching a face exactly while moving
//! away, or starting inside a collider, never produces a contact. The probe is
//! a straight centre ray with no radius or sweep: a straight segment that
//! crosses a face (even when the endpoint is past the collider) is caught at
//! its entry point, while curved motion (orbital displacement) and any contact
//! that would only touch the particle's visual radius are not modelled (the
//! particle is a point). A contact consumes the rest of that step's motion, so
//! a resting particle is re-detected on the following step.
//!
//! # Bounds
//!
//! * The scene snapshot admits at most the crate's 4096 collider ceiling.
//! * One `WORLD_COLLISION_QUERY_BUDGET` is shared by the whole system per
//!   step. Every scanned surface spends one unit; once the budget is exhausted
//!   the remaining world-collision probes of that step are skipped (their
//!   particles keep the unmodified result) and the skip repeats deterministically.
//! * When the snapshot cannot be built (too many colliders, malformed geometry)
//!   world collision is skipped for that step instead of failing the particle
//!   tick. `collides_with`, when set, filters colliders by the same symmetric
//!   [`crate::CollisionLayers`] rule as other gameplay queries; absent collides
//!   with every scene collider.
//!
//! `WorldCollision` is evaluated after the legacy `Collider` modules (a legacy
//! collider contact consumes the step's motion, so world collision does not
//! probe the same segment again) and before `Trigger` and the BySpeed modules.

use super::*;
use crate::support::MAX_COLLIDERS;
use crate::{RayQuery, SceneQueries, SupportQueryBudget};

/// Query-work ceiling shared by all world-collision probes of one step.
///
/// Each scanned scene collider costs one unit through the shared
/// [`SupportQueryBudget`]. The bound is a constant so a scene with many
/// colliders and many particles degrades deterministically (later probes are
/// skipped) instead of running unboundedly.
pub const WORLD_COLLISION_QUERY_BUDGET: usize = 16_384;

/// Distance the particle is pushed out of the contacted face after a collision.
const CONTACT_SKIN: f32 = 1.0e-4;

/// One stepping pass's read-only scene snapshot plus its shared probe budget.
pub(super) struct WorldCollisionStep<'scene> {
    queries: SceneQueries<'scene>,
    budget: SupportQueryBudget,
    exhausted: bool,
}

impl<'scene> WorldCollisionStep<'scene> {
    /// Snapshot the scene's collision geometry, or `None` when the snapshot
    /// cannot be built (too many colliders / malformed geometry). A failed
    /// snapshot skips world collision for this step rather than failing the
    /// particle tick.
    pub(super) fn new(scene: &'scene SceneGraph) -> Option<Self> {
        let queries = SceneQueries::from_scene(scene, MAX_COLLIDERS).ok()?;
        let budget = SupportQueryBudget::new(WORLD_COLLISION_QUERY_BUDGET).ok()?;
        Some(Self {
            queries,
            budget,
            exhausted: false,
        })
    }
}

/// Whether any tracked emitter carries a `WorldCollision` module, so the
/// stepping pass can skip building a scene snapshot when no particle needs one.
pub(super) fn needed(emitters: &[super::EmitterState]) -> bool {
    emitters.iter().any(|state| {
        state
            .emitter
            .modules
            .iter()
            .any(|module| matches!(module, ParticleModule3D::WorldCollision { .. }))
    })
}

/// What one `WorldCollision` module did to a particle during this step.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct WorldCollisionEffect {
    /// An outside-to-inside segment contact was resolved (position snapped).
    pub contact: bool,
    /// `kill` was set and the particle must die on this contact.
    pub killed: bool,
    /// Seconds to subtract from the particle's lifetime on this contact.
    pub lifetime_loss: f32,
    /// World-space contact point on the collider face, before the skin push-out.
    pub contact_position: [f32; 3],
    /// Outward world-space normal of the contacted face.
    pub normal: [f32; 3],
    /// Particle speed (`|velocity|`) immediately before the contact response.
    pub speed: f32,
    /// Whether the bounce/dampen response path ran (`false` for a `kill` contact).
    pub bounced: bool,
}

/// Applies one `WorldCollision` module to the segment `previous -> position`.
///
/// Returns the effect. `position` and `velocity` are modified only on a contact.
pub(super) fn apply(
    step: &mut WorldCollisionStep<'_>,
    module: &ParticleModule3D,
    previous: Vec3,
    position: &mut Vec3,
    velocity: &mut Vec3,
) -> WorldCollisionEffect {
    let ParticleModule3D::WorldCollision {
        bounce,
        dampen,
        lifetime_loss,
        kill,
        collides_with,
    } = module
    else {
        return WorldCollisionEffect::default();
    };
    let (bounce, dampen, lifetime_loss, kill, collides_with) =
        (*bounce, *dampen, *lifetime_loss, *kill, *collides_with);
    let start = previous.as_dvec3();
    let delta = position.as_dvec3() - start;
    let distance = delta.length();
    if !delta.is_finite()
        || !distance.is_finite()
        || distance <= 0.0
        || distance > 1.0e6
        || start.abs().max_element() > 1.0e6
    {
        return WorldCollisionEffect::default();
    }
    let ray = RayQuery {
        origin: start,
        direction: delta / distance,
        max_distance: distance,
        solid: false,
    };
    let WorldCollisionStep {
        queries,
        budget,
        exhausted,
    } = step;
    if *exhausted {
        return WorldCollisionEffect::default();
    }
    let hit = if let Some(layers) = collides_with {
        let filter = queries.layer_filter(layers);
        queries.cast_ray(ray, budget, filter)
    } else {
        queries.cast_ray(ray, budget, |_| true)
    };
    let Ok(hit) = hit else {
        *exhausted = true;
        return WorldCollisionEffect::default();
    };
    let Some(hit) = hit else {
        return WorldCollisionEffect::default();
    };
    if hit.started_inside {
        return WorldCollisionEffect::default();
    }
    let Some(normal) = hit.normal else {
        return WorldCollisionEffect::default();
    };
    // A segment that starts exactly on a face and moves away gets a zero
    // distance hit on that face: only an inward crossing is a contact.
    if delta.dot(normal) >= 0.0 {
        return WorldCollisionEffect::default();
    }
    let normal = normal.as_vec3();
    let contact = hit.position.as_vec3();
    if !normal.is_finite() || !contact.is_finite() {
        return WorldCollisionEffect::default();
    }
    let speed = velocity.length();
    *position = contact + normal * CONTACT_SKIN;
    let effect = WorldCollisionEffect {
        contact: true,
        killed: kill,
        lifetime_loss: if kill { 0.0 } else { lifetime_loss },
        contact_position: contact.to_array(),
        normal: normal.to_array(),
        speed,
        bounced: !kill,
    };
    if kill {
        return effect;
    }
    let normal_speed = velocity.dot(normal);
    if normal_speed < 0.0 {
        let tangent = *velocity - normal * normal_speed;
        *velocity = tangent * (1.0 - dampen) + normal * (-normal_speed * bounce);
    }
    effect
}

/// Builds the per-step collision step for `scene` when any tracked emitter
/// carries a `WorldCollision` module. Keeping this check here means module-free
/// (and trigger-only) particle systems never touch scene collision queries.
pub(super) fn for_emitters<'scene>(
    emitters: &[super::EmitterState],
    scene: Option<&'scene SceneGraph>,
) -> Option<WorldCollisionStep<'scene>> {
    if needed(emitters) {
        scene.and_then(WorldCollisionStep::new)
    } else {
        None
    }
}
