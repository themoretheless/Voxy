//! Distance-driven streaming of authored [`SceneGroup`] members.
//!
//! Voxy already owns durable scene groups for explicit switches. Scene streaming
//! reuses the same groups as bounded sub-scene units and activates or deactivates
//! their nodes as an authored viewer moves. Every zone lives on a scene node; its
//! world position anchors the load/unload radius. Hysteresis uses the group's
//! current authored activity, so an active group is only released beyond
//! `unload_distance` while an inactive group is only admitted within
//! `load_distance`.
use crate::{GameplayError, SceneGroup, VoxelCell};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use voxy_scene::{NodeId, SceneGraph};

/// Maximum stream zones admitted in one scene.
pub const MAX_STREAM_ZONES: usize = 64;
/// Maximum distinct groups driven by streaming.
pub const MAX_STREAM_GROUPS: usize = 32;
/// Maximum authored load or unload radius in world units.
pub const MAX_STREAM_DISTANCE: f32 = 100_000.0;

/// Marks the scene node whose world position drives streaming zones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneStreamViewer;

/// A radius around this node that streams one [`SceneGroup`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneStreamZone {
    pub group: String,
    pub load_distance: f32,
    pub unload_distance: f32,
}

impl SceneStreamZone {
    #[must_use]
    pub fn valid(&self) -> bool {
        (1..=64).contains(&self.group.len())
            && self
                .group
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
            && self.load_distance.is_finite()
            && self.unload_distance.is_finite()
            && self.load_distance >= 0.0
            && self.unload_distance >= self.load_distance
            && self.unload_distance <= MAX_STREAM_DISTANCE
    }
}

fn check_valid_name(name: &str) -> Result<(), GameplayError> {
    if !(1..=64).contains(&name.len())
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
    {
        return Err("invalid scene streaming group name".into());
    }
    Ok(())
}

fn is_ancestor(scene: &SceneGraph, ancestor: NodeId, node: NodeId) -> Result<bool, GameplayError> {
    let mut current = Some(node);
    let mut guard = 0_usize;
    while let Some(candidate) = current {
        if candidate == ancestor {
            return Ok(true);
        }
        guard += 1;
        if guard > 1024 {
            return Err("scene streaming hierarchy depth exceeded".into());
        }
        current = scene.parent(candidate)?;
    }
    Ok(false)
}

/// Validates zones, viewer markers and their scene relationships before use.
/// # Errors
/// Rejects malformed zones, missing or reserved groups, mixed baseline group
/// activity, conflicting switches, cycles through the viewer and budget overflow.
pub fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    let viewers: Vec<NodeId> = scene
        .components::<SceneStreamViewer>()
        .map(|(owner, _)| owner)
        .collect();
    if viewers.len() > 1 {
        return Err("multiple game.scene-stream-viewer.v1 markers".into());
    }
    let zones: Vec<(NodeId, &SceneStreamZone)> = scene.components::<SceneStreamZone>().collect();
    if zones.is_empty() {
        return Ok(());
    }
    if zones.len() > MAX_STREAM_ZONES {
        return Err("scene streaming zone capacity".into());
    }
    let Some(viewer) = viewers.first().copied() else {
        return Err("scene streaming requires game.scene-stream-viewer.v1".into());
    };
    if !scene.active_in_hierarchy(viewer)? {
        return Err("scene streaming viewer must be active in the scene hierarchy".into());
    }
    use std::collections::{BTreeMap, BTreeSet};
    let mut groups: BTreeMap<&str, Vec<(NodeId, bool)>> = BTreeMap::new();
    for (owner, group) in scene.components::<SceneGroup>() {
        check_valid_name(&group.0)?;
        groups
            .entry(group.0.as_str())
            .or_default()
            .push((owner, scene.active_self(owner)?));
    }
    let zone_owners: Vec<NodeId> = zones.iter().map(|(owner, _)| *owner).collect();
    let mut streamed_groups = BTreeSet::new();
    for (zone_owner, zone) in &zones {
        if !zone.valid() {
            return Err("invalid game.scene-stream-zone.v1 descriptor".into());
        }
        if streamed_groups.len() >= MAX_STREAM_GROUPS
            && !streamed_groups.contains(zone.group.as_str())
        {
            return Err("scene streaming group capacity".into());
        }
        if !groups.contains_key(zone.group.as_str()) {
            return Err("scene streaming references an unknown group".into());
        }
        streamed_groups.insert(zone.group.as_str());
        let world = scene.world_matrix(*zone_owner)?;
        if !world.w_axis.truncate().is_finite() {
            return Err("invalid scene streaming zone transform".into());
        }
    }
    for name in &streamed_groups {
        let members = groups
            .get(name)
            .ok_or("scene streaming references an unknown group")?;
        let first_active = members
            .first()
            .ok_or("scene streaming group has no nodes")?
            .1;
        for (owner, active) in members {
            if *active != first_active {
                return Err("streamed scene group has mixed baseline activity".into());
            }
            if scene.component::<VoxelCell>(*owner)?.is_some() {
                return Err("streamed scene group contains a reserved voxel cell".into());
            }
            if is_ancestor(scene, *owner, viewer)? {
                return Err("streamed scene group contains the streaming viewer".into());
            }
            for zone_owner in &zone_owners {
                if is_ancestor(scene, *owner, *zone_owner)? {
                    return Err("streamed scene group contains a streaming zone".into());
                }
            }
        }
    }
    for (_, switch) in scene.components::<crate::SceneSwitch>() {
        if switch
            .enable
            .iter()
            .chain(&switch.disable)
            .any(|name| streamed_groups.contains(name.as_str()))
        {
            return Err("streamed scene group is also driven by a scene switch".into());
        }
    }
    Ok(())
}

/// Advances distance-driven streaming once and returns whether any node changed.
/// # Errors
/// Rejects invalid handles, transforms and unexpected multiple active viewers.
pub fn step(scene: &mut SceneGraph) -> Result<bool, GameplayError> {
    let mut zones: Vec<(String, Vec3, f32, f32)> = Vec::new();
    for (owner, zone) in scene.active_components::<SceneStreamZone>() {
        if !zone.valid() {
            return Err("invalid game.scene-stream-zone.v1 descriptor".into());
        }
        let anchor = scene.world_matrix(owner)?.w_axis.truncate();
        if !anchor.is_finite() {
            return Err("invalid scene streaming zone transform".into());
        }
        zones.push((
            zone.group.clone(),
            anchor,
            zone.load_distance,
            zone.unload_distance,
        ));
    }
    if zones.is_empty() {
        return Ok(false);
    }
    let mut viewer = None;
    for (owner, _) in scene.active_components::<SceneStreamViewer>() {
        if viewer.replace(owner).is_some() {
            return Err("multiple active game.scene-stream-viewer.v1 markers".into());
        }
    }
    let Some(viewer) = viewer else {
        return Err("scene streaming requires an active game.scene-stream-viewer.v1 marker".into());
    };
    let viewer_position = scene.world_matrix(viewer)?.w_axis.truncate();
    if !viewer_position.is_finite() {
        return Err("invalid scene streaming viewer transform".into());
    }
    // Include currently inactive members that streaming is about to admit.
    let mut groups: std::collections::BTreeMap<String, Vec<NodeId>> =
        std::collections::BTreeMap::new();
    for (owner, group) in scene.components::<SceneGroup>() {
        check_valid_name(&group.0)?;
        groups.entry(group.0.clone()).or_default().push(owner);
    }
    let mut updates: Vec<(Vec<NodeId>, bool)> = Vec::new();
    for (group, members) in groups {
        let group_zones: Vec<(Vec3, f32, f32)> = zones
            .iter()
            .filter(|(name, ..)| *name == group)
            .map(|(_, anchor, load, unload)| (*anchor, *load, *unload))
            .collect();
        if group_zones.is_empty() {
            continue;
        }
        let Some(first) = members.first().copied() else {
            continue;
        };
        let current = scene.active_self(first)?;
        // Any zone may admit the group; release requires every zone to be
        // beyond its own unload radius. Zones between their thresholds keep the
        // current state, so a second zone can widen but not narrow coverage.
        let any_load = group_zones
            .iter()
            .any(|(anchor, load, _)| viewer_position.distance(*anchor) <= *load);
        let all_unload = group_zones
            .iter()
            .all(|(anchor, _, unload)| viewer_position.distance(*anchor) >= *unload);
        let desired = if any_load {
            true
        } else if all_unload {
            false
        } else {
            current
        };
        if desired != current {
            updates.push((members, desired));
        }
    }
    let mut changed = false;
    for (members, desired) in updates {
        for member in members {
            if scene.active_self(member)? != desired {
                scene.set_active(member, desired)?;
                changed = true;
            }
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    fn scene_with_viewer() -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(8);
        let viewer = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(viewer, SceneStreamViewer).unwrap();
        (scene, viewer)
    }

    fn spawn_at(scene: &mut SceneGraph, x: f32) -> NodeId {
        scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(x, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap()
    }

    fn move_viewer(scene: &mut SceneGraph, viewer: NodeId, x: f32) {
        let mut transform = scene.local(viewer).unwrap();
        transform.translation.x = x;
        scene.set_local(viewer, transform).unwrap();
    }

    #[test]
    fn zone_validation_rejects_malformed_settings() {
        assert!(
            SceneStreamZone {
                group: "detail".into(),
                load_distance: 4.0,
                unload_distance: 8.0,
            }
            .valid()
        );
        assert!(
            !SceneStreamZone {
                group: "detail".into(),
                load_distance: 9.0,
                unload_distance: 8.0,
            }
            .valid()
        );
        assert!(
            !SceneStreamZone {
                group: "detail".into(),
                load_distance: f32::NAN,
                unload_distance: 8.0,
            }
            .valid()
        );
        assert!(
            !SceneStreamZone {
                group: "bad group".into(),
                load_distance: 4.0,
                unload_distance: 8.0,
            }
            .valid()
        );
    }

    #[test]
    fn streaming_uses_load_and_unload_hysteresis() {
        let (mut scene, viewer) = scene_with_viewer();
        let zone = spawn_at(&mut scene, 10.0);
        scene
            .insert_component(
                zone,
                SceneStreamZone {
                    group: "detail".into(),
                    load_distance: 5.0,
                    unload_distance: 8.0,
                },
            )
            .unwrap();
        let member = spawn_at(&mut scene, 10.0);
        scene
            .insert_component(member, SceneGroup("detail".into()))
            .unwrap();
        validate(&scene).unwrap();
        scene.set_active(member, false).unwrap();
        // Distance 10: beyond unload.
        step(&mut scene).unwrap();
        assert!(!scene.active_self(member).unwrap());
        // Distance 6: between thresholds, stays inactive.
        move_viewer(&mut scene, viewer, 4.0);
        step(&mut scene).unwrap();
        assert!(!scene.active_self(member).unwrap());
        // Distance 4: within load, becomes active.
        move_viewer(&mut scene, viewer, 6.0);
        assert!(step(&mut scene).unwrap());
        assert!(scene.active_self(member).unwrap());
        // Distance 7: between thresholds, stays active.
        move_viewer(&mut scene, viewer, 3.0);
        assert!(!step(&mut scene).unwrap());
        assert!(scene.active_self(member).unwrap());
        // Distance 9: beyond unload.
        move_viewer(&mut scene, viewer, 1.0);
        assert!(step(&mut scene).unwrap());
        assert!(!scene.active_self(member).unwrap());
    }

    #[test]
    fn multiple_zones_share_one_group_region() {
        let (mut scene, viewer) = scene_with_viewer();
        for x in [10.0, 30.0] {
            let zone = spawn_at(&mut scene, x);
            scene
                .insert_component(
                    zone,
                    SceneStreamZone {
                        group: "detail".into(),
                        load_distance: 5.0,
                        unload_distance: 8.0,
                    },
                )
                .unwrap();
        }
        let member = spawn_at(&mut scene, 10.0);
        scene
            .insert_component(member, SceneGroup("detail".into()))
            .unwrap();
        scene.set_active(member, false).unwrap();
        validate(&scene).unwrap();
        move_viewer(&mut scene, viewer, 26.0);
        step(&mut scene).unwrap();
        assert!(scene.active_self(member).unwrap());
        move_viewer(&mut scene, viewer, 17.0);
        step(&mut scene).unwrap();
        assert!(scene.active_self(member).unwrap());
        move_viewer(&mut scene, viewer, 18.0);
        step(&mut scene).unwrap();
        assert!(!scene.active_self(member).unwrap());
    }

    #[test]
    fn validation_rejects_missing_viewer_and_viewer_inside_streamed_group() {
        let mut scene = SceneGraph::new(4);
        let zone = spawn_at(&mut scene, 0.0);
        scene
            .insert_component(
                zone,
                SceneStreamZone {
                    group: "detail".into(),
                    load_distance: 5.0,
                    unload_distance: 8.0,
                },
            )
            .unwrap();
        assert!(validate(&scene).is_err());
        // The viewer itself carries the streamed group; validation must reject
        // a group that would deactivate its own streaming viewer.
        let mut scene = SceneGraph::new(4);
        let viewer = spawn_at(&mut scene, 0.0);
        scene.insert_component(viewer, SceneStreamViewer).unwrap();
        scene
            .insert_component(viewer, SceneGroup("detail".into()))
            .unwrap();
        let zone = spawn_at(&mut scene, 0.0);
        scene
            .insert_component(
                zone,
                SceneStreamZone {
                    group: "detail".into(),
                    load_distance: 5.0,
                    unload_distance: 8.0,
                },
            )
            .unwrap();
        assert!(validate(&scene).is_err());
    }

    #[test]
    fn shared_scene_dynamics_advances_streaming_before_derived_systems() {
        let (mut scene, viewer) = scene_with_viewer();
        let zone = spawn_at(&mut scene, 8.0);
        scene
            .insert_component(
                zone,
                SceneStreamZone {
                    group: "detail".into(),
                    load_distance: 3.0,
                    unload_distance: 5.0,
                },
            )
            .unwrap();
        let member = spawn_at(&mut scene, 8.0);
        scene
            .insert_component(member, SceneGroup("detail".into()))
            .unwrap();
        scene.set_active(member, false).unwrap();
        let mut behaviors = voxy_scene::BehaviorRunner::default();
        let mut platform = crate::PlatformMotion::default();
        crate::SceneDynamics::default()
            .step(&mut scene, &mut behaviors, &mut platform, 0.1, |_| None)
            .unwrap();
        assert!(!scene.active_self(member).unwrap());
        move_viewer(&mut scene, viewer, 6.0);
        crate::SceneDynamics::default()
            .step(&mut scene, &mut behaviors, &mut platform, 0.1, |_| None)
            .unwrap();
        assert!(scene.active_self(member).unwrap());
        move_viewer(&mut scene, viewer, 2.0);
        crate::SceneDynamics::default()
            .step(&mut scene, &mut behaviors, &mut platform, 0.1, |_| None)
            .unwrap();
        assert!(!scene.active_self(member).unwrap());
    }

    #[test]
    fn validation_rejects_unknown_group_switch_conflict_mixed_activity_and_multiple_viewers() {
        let (mut scene, _viewer) = scene_with_viewer();
        let zone = spawn_at(&mut scene, 0.0);
        let valid_zone = SceneStreamZone {
            group: "detail".into(),
            load_distance: 5.0,
            unload_distance: 8.0,
        };
        scene.insert_component(zone, valid_zone.clone()).unwrap();
        assert!(validate(&scene).is_err());
        let first = spawn_at(&mut scene, 0.0);
        scene
            .insert_component(first, SceneGroup("detail".into()))
            .unwrap();
        let second_viewer = spawn_at(&mut scene, 0.0);
        scene
            .insert_component(second_viewer, SceneStreamViewer)
            .unwrap();
        assert!(validate(&scene).is_err());
        let mut single = SceneGraph::new(8);
        let viewer = spawn_at(&mut single, 0.0);
        single.insert_component(viewer, SceneStreamViewer).unwrap();
        let zone = spawn_at(&mut single, 0.0);
        single.insert_component(zone, valid_zone.clone()).unwrap();
        let member = spawn_at(&mut single, 0.0);
        single
            .insert_component(member, SceneGroup("detail".into()))
            .unwrap();
        validate(&single).unwrap();
        let other = spawn_at(&mut single, 0.0);
        single
            .insert_component(other, SceneGroup("detail".into()))
            .unwrap();
        single.set_active(other, false).unwrap();
        assert!(validate(&single).is_err());
        single.set_active(other, true).unwrap();
        single
            .insert_component(
                zone,
                crate::SceneSwitch {
                    actor: None,
                    enable: vec!["detail".into()],
                    disable: Vec::new(),
                },
            )
            .unwrap();
        assert!(validate(&single).is_err());
        let json = serde_json::to_string(&valid_zone).unwrap();
        let restored: SceneStreamZone = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, valid_zone);
    }

    #[test]
    fn inactive_streaming_viewer_is_rejected_instead_of_freezing() {
        let (mut scene, viewer) = scene_with_viewer();
        scene.set_active(viewer, false).unwrap();
        let zone = spawn_at(&mut scene, 0.0);
        scene
            .insert_component(
                zone,
                SceneStreamZone {
                    group: "detail".into(),
                    load_distance: 5.0,
                    unload_distance: 8.0,
                },
            )
            .unwrap();
        let member = spawn_at(&mut scene, 0.0);
        scene
            .insert_component(member, SceneGroup("detail".into()))
            .unwrap();
        assert!(validate(&scene).is_err());
        assert!(step(&mut scene).is_err());
        // Without zones the inactive marker is harmless.
        let mut quiet = SceneGraph::new(2);
        let viewer = spawn_at(&mut quiet, 0.0);
        quiet.insert_component(viewer, SceneStreamViewer).unwrap();
        quiet.set_active(viewer, false).unwrap();
        validate(&quiet).unwrap();
        assert!(!step(&mut quiet).unwrap());
    }
}
