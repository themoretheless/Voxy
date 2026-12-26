//! Navigation follower staging merge for the animation-aware character tick.

use std::collections::HashSet;

use glam::Vec3;
use voxy_scene::NodeId;

use super::{CharacterMotion, PhysicsError};

/// Mixed motions and navigation-owned bodies consumed by one fixed-step attempt.
pub(super) struct StagedNavigation {
    pub(super) owners: HashSet<NodeId>,
    pub(super) motions: Option<Vec<CharacterMotion>>,
    pub(super) staged: bool,
}

/// Consumes the pending follower staging (success or failure) and merges its
/// explicit motions with host-supplied motions, summing same-owner
/// displacements and rejecting conflicting angular trajectories.
pub(super) fn take_navigation_staging(
    navigation_tick: &mut Option<crate::navigation::follower_step::NavigationFollowerTick>,
    motions: &[CharacterMotion],
) -> Result<StagedNavigation, PhysicsError> {
    let Some(staging) = navigation_tick
        .as_mut()
        .and_then(|tick| tick.staging.take())
    else {
        return Ok(StagedNavigation {
            owners: HashSet::new(),
            motions: None,
            staged: false,
        });
    };
    let mut owners = HashSet::with_capacity(staging.owners.len());
    owners.extend(staging.owners.iter().copied());
    let mut merged = Vec::with_capacity(motions.len() + staging.motions.len());
    merged.extend_from_slice(motions);
    for &motion in &staging.motions {
        if let Some(existing) = merged
            .iter_mut()
            .find(|existing| existing.owner == motion.owner)
        {
            existing.displacement += motion.displacement;
            if motion.angular_displacement != Vec3::ZERO {
                if existing.angular_displacement != Vec3::ZERO {
                    return Err(PhysicsError::InvalidMotion);
                }
                existing.angular_displacement = motion.angular_displacement;
            }
        } else {
            merged.push(motion);
        }
    }
    Ok(StagedNavigation {
        owners,
        motions: Some(merged),
        staged: true,
    })
}
