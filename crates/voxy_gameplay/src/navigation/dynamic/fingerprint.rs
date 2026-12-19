//! Content fingerprint of navigation-relevant scene state and bake settings.
//!
//! The digest gates [`super::NavigationRuntime::refresh`]: unchanged content
//! skips rebuilds, while bake settings, geometry, navigation descriptors or
//! resolved links changing triggers a rebuild. When auto-bake is enabled the
//! authored polygon and `NavMeshLinkElement` components are ignored (the baked
//! mesh is derived from static colliders), so they are excluded from the digest
//! too. World-space `NavLinkElement` links are always included: they feed both
//! sampled grid routing and baked polygon mesh links. All other metadata
//! (groups, bounds, areas, obstacles, destinations, agents) stays included.

use super::super::is_static_box;
use super::super::{
    NavAreaElement, NavBoundsElement, NavGroupElement, NavLinkElement, NavMeshBakeSettings,
    NavMeshLinkElement, NavObstacleElement, NavPolygonElement, NpcDestination,
    NpcNavMeshDestination, SceneNavigationSettings,
};
use super::NavigationFingerprint;
use crate::CharacterBody;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

const STATIC_BOX_TAG: &[u8] = b"boxes";
const BODY_TAG: &[u8] = b"bodies";
const POLYGON_TAG: &[u8] = b"polygons";
const NAV_LINK_TAG: &[u8] = b"nav-links";
const NAV_DESTINATION_TAG: &[u8] = b"nav-destinations";
const GRID_DESTINATION_TAG: &[u8] = b"grid-destinations";
const GRID_LINK_TAG: &[u8] = b"grid-links";
const NAV_GROUP_TAG: &[u8] = b"nav-groups";
const NAV_BOUNDS_TAG: &[u8] = b"nav-bounds";
const NAV_AREA_TAG: &[u8] = b"nav-areas";
const NAV_OBSTACLE_TAG: &[u8] = b"nav-obstacles";
const AUTO_REPATH_TAG: &[u8] = b"auto-repath";
const RESOLVED_LINK_TAG: &[u8] = b"resolved-links";
const BAKE_SETTINGS_TAG: &[u8] = b"bake-settings";

/// Auto-bake inputs that participate in the runtime content fingerprint.
#[derive(Clone, Copy)]
pub(super) struct BakeFingerprint<'a> {
    pub(super) settings: &'a NavMeshBakeSettings,
    pub(super) group: Option<&'a str>,
}

#[expect(
    clippy::too_many_lines,
    reason = "one deterministic digest covers geometry, navigation descriptors and resolved links"
)]
pub(super) fn compute_fingerprint(
    scene: &SceneGraph,
    resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
    bake: Option<BakeFingerprint<'_>>,
) -> NavigationFingerprint {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"voxy.navigation.fingerprint.v6");
    let mut boxes = Vec::new();
    for (node, collider) in scene.components::<crate::BoxCollider>() {
        if !scene.active_in_hierarchy(node).unwrap_or(false) || !is_static_box(scene, node) {
            continue;
        }
        let matrix = scene
            .world_matrix(node)
            .map_or([f32::NAN; 16], |matrix| matrix.to_cols_array());
        boxes.push((node, collider.half_extents, matrix));
    }
    boxes.sort_by_key(|(node, _, _)| *node);
    hasher.update(STATIC_BOX_TAG);
    hasher.update(&(boxes.len() as u64).to_le_bytes());
    for (node, half_extents, matrix) in boxes {
        hash_node(&mut hasher, node);
        for value in half_extents {
            hash_f32(&mut hasher, value);
        }
        for value in matrix {
            hash_f32(&mut hasher, value);
        }
    }
    let mut bodies: Vec<NodeId> = scene
        .components::<CharacterBody>()
        .filter(|(node, _)| scene.active_in_hierarchy(*node).unwrap_or(false))
        .map(|(node, _)| node)
        .collect();
    bodies.sort_unstable();
    hasher.update(BODY_TAG);
    hasher.update(&(bodies.len() as u64).to_le_bytes());
    for node in bodies {
        hash_node(&mut hasher, node);
    }
    // Authored polygon/`NavMeshLinkElement` geometry feeds `SceneNavMesh::build`
    // only. With auto-bake enabled the mesh is derived from static colliders and
    // world-space `NavLinkElement` links (hashed below in every mode), so a valid
    // edit to these ignored components must not force a rebuild.
    if bake.is_none() {
        hash_components::<NavPolygonElement>(&mut hasher, scene, POLYGON_TAG, |hasher, polygon| {
            hasher.update(&(polygon.vertices.len() as u64).to_le_bytes());
            for vertex in &polygon.vertices {
                for value in vertex {
                    hash_f32(hasher, *value);
                }
            }
        });
        hash_components::<NavMeshLinkElement>(&mut hasher, scene, NAV_LINK_TAG, |hasher, link| {
            hash_str(hasher, &link.from.0);
            hash_str(hasher, &link.to.0);
            for value in link.midpoint {
                hash_f32(hasher, value);
            }
            hash_f32(hasher, link.cost);
            hasher.update(&[u8::from(link.bidirectional)]);
        });
    }
    hash_components::<NpcNavMeshDestination>(
        &mut hasher,
        scene,
        NAV_DESTINATION_TAG,
        |hasher, destination| {
            for value in destination.goal {
                hash_f32(hasher, value);
            }
            hash_area_filter(hasher, destination.area_filter.as_deref());
            hash_cost_overrides(hasher, &destination.cost_overrides);
        },
    );
    hash_components::<NpcDestination>(
        &mut hasher,
        scene,
        GRID_DESTINATION_TAG,
        hash_grid_destination,
    );
    hash_components::<NavLinkElement>(&mut hasher, scene, GRID_LINK_TAG, |hasher, link| {
        for value in link.from {
            hash_f32(hasher, value);
        }
        for value in link.to {
            hash_f32(hasher, value);
        }
        hash_f32(hasher, link.cost);
        hasher.update(&[u8::from(link.bidirectional)]);
        hash_f32(hasher, link.width);
        hash_optional_str(hasher, link.area.as_deref());
        hash_optional_str(hasher, link.agent_group.as_deref());
    });
    hash_navigation_metadata(&mut hasher, scene);
    if bake.is_none() {
        let mut resolved = Vec::new();
        for (node, link) in scene.active_components::<NavMeshLinkElement>() {
            let from = resolve(&link.from);
            let to = resolve(&link.to);
            let from_active =
                from.is_some_and(|target| scene.active_in_hierarchy(target).unwrap_or(false));
            let to_active =
                to.is_some_and(|target| scene.active_in_hierarchy(target).unwrap_or(false));
            resolved.push((node, from, to, from_active, to_active));
        }
        resolved.sort_by_key(|(node, _, _, _, _)| *node);
        hasher.update(RESOLVED_LINK_TAG);
        hasher.update(&(resolved.len() as u64).to_le_bytes());
        for (node, from, to, from_active, to_active) in resolved {
            hash_node(&mut hasher, node);
            hash_option_node(&mut hasher, from);
            hash_option_node(&mut hasher, to);
            hasher.update(&[u8::from(from_active), u8::from(to_active)]);
        }
    }
    if let Some(bake) = bake {
        hash_bake_settings(&mut hasher, bake);
    }
    NavigationFingerprint(*hasher.finalize().as_bytes())
}

/// Hashes every effective auto-bake input. `None` (legacy authored routing)
/// never writes this tag, so its digest stream stays byte-identical.
fn hash_bake_settings(hasher: &mut blake3::Hasher, bake: BakeFingerprint<'_>) {
    hasher.update(BAKE_SETTINGS_TAG);
    hash_navigation_settings(hasher, &bake.settings.navigation);
    hash_f32(hasher, bake.settings.agent_radius);
    hash_f32(hasher, bake.settings.agent_height);
    hash_usize(hasher, bake.settings.max_polygons);
    hash_optional_str(hasher, bake.group);
}

fn hash_navigation_settings(hasher: &mut blake3::Hasher, navigation: &SceneNavigationSettings) {
    hash_f64(hasher, navigation.origin.x);
    hash_f64(hasher, navigation.origin.y);
    hash_usize(hasher, navigation.width);
    hash_usize(hasher, navigation.depth);
    hash_f32(hasher, navigation.cell_size);
    for value in navigation.floor_y {
        hash_f64(hasher, value);
    }
    hash_f32(hasher, navigation.max_step_height);
    hash_f32(hasher, navigation.max_slope_tan);
    hash_f32(hasher, navigation.min_clearance);
}

fn hash_navigation_metadata(hasher: &mut blake3::Hasher, scene: &SceneGraph) {
    hash_components::<NavGroupElement>(hasher, scene, NAV_GROUP_TAG, |hasher, group| {
        hash_str(hasher, &group.name);
        hash_f32(hasher, group.height);
        hash_f32(hasher, group.max_climb_height);
        hash_f32(hasher, group.max_slope_degrees);
        hash_f32(hasher, group.radius);
        hash_f32(hasher, group.ledge_drop_height);
        hash_f32(hasher, group.max_jump_across_distance);
        hash_f32(hasher, group.min_region_area);
        hasher.update(&[u8::from(group.override_voxel_size)]);
        hash_f32(hasher, group.voxel_size);
        hasher.update(&[u8::from(group.override_tile_size)]);
        hasher.update(&group.tile_size.to_le_bytes());
        hasher.update(&group.max_job_workers.to_le_bytes());
        hasher.update(&[u8::from(group.build_height_mesh)]);
    });
    hash_components::<NavBoundsElement>(hasher, scene, NAV_BOUNDS_TAG, |hasher, bounds| {
        for value in bounds.min {
            hash_f32(hasher, value);
        }
        for value in bounds.max {
            hash_f32(hasher, value);
        }
    });
    hash_components::<NavAreaElement>(hasher, scene, NAV_AREA_TAG, |hasher, area| {
        hash_str(hasher, &area.name);
        hash_f32(hasher, area.cost);
        for value in area.min {
            hash_f32(hasher, value);
        }
        for value in area.max {
            hash_f32(hasher, value);
        }
    });
    hash_obstacles(hasher, scene);
    // `auto_repath` gates whether the runtime may replace an existing route, so
    // toggling it must rebuild; movement fields stay excluded from the
    // fingerprint (see `navigation::agent`).
    let mut agents: Vec<(NodeId, bool)> = scene
        .components::<super::super::NavAgentElement>()
        .filter(|(node, _)| scene.active_in_hierarchy(*node).unwrap_or(false))
        .map(|(node, agent)| (node, agent.auto_repath))
        .collect();
    agents.sort_by_key(|(node, _)| *node);
    hasher.update(AUTO_REPATH_TAG);
    hasher.update(&(agents.len() as u64).to_le_bytes());
    for (node, auto_repath) in agents {
        hash_node(hasher, node);
        hasher.update(&[u8::from(auto_repath)]);
    }
}

fn hash_grid_destination(hasher: &mut blake3::Hasher, destination: &NpcDestination) {
    for value in destination.origin {
        hash_f64(hasher, value);
    }
    hash_usize(hasher, destination.cells[0]);
    hash_usize(hasher, destination.cells[1]);
    hash_f32(hasher, destination.cell_size);
    for value in destination.floor_y {
        hash_f64(hasher, value);
    }
    hash_f32(hasher, destination.max_step_height);
    hash_f32(hasher, destination.max_slope_tan);
    hash_f32(hasher, destination.min_clearance);
    for value in destination.goal {
        hash_f64(hasher, value);
    }
    match &destination.group {
        Some(group) => {
            hasher.update(&[1]);
            hash_str(hasher, group);
        }
        None => {
            hasher.update(&[0]);
        }
    }
    hash_area_filter(hasher, destination.area_filter.as_deref());
    hash_cost_overrides(hasher, &destination.cost_overrides);
}

fn hash_cost_overrides(hasher: &mut blake3::Hasher, overrides: &BTreeMap<String, f32>) {
    // `BTreeMap` iteration is sorted by area name, so equal override maps hash
    // to the same fingerprint regardless of insertion order.
    hasher.update(&(overrides.len() as u64).to_le_bytes());
    for (name, cost) in overrides {
        hash_str(hasher, name);
        hash_f32(hasher, *cost);
    }
}

fn hash_obstacles(hasher: &mut blake3::Hasher, scene: &SceneGraph) {
    let mut items = Vec::new();
    for (node, obstacle) in scene.components::<NavObstacleElement>() {
        let active = scene.active_in_hierarchy(node).unwrap_or(false);
        let translation = scene
            .world_matrix(node)
            .map_or([f32::NAN; 3], |matrix| matrix.w_axis.truncate().to_array());
        items.push((node, active, *obstacle, translation));
    }
    items.sort_by_key(|(node, _, _, _)| *node);
    hasher.update(NAV_OBSTACLE_TAG);
    hasher.update(&(items.len() as u64).to_le_bytes());
    for (node, active, obstacle, translation) in items {
        hash_node(hasher, node);
        hasher.update(&[u8::from(active)]);
        match obstacle {
            NavObstacleElement::Box { half_extents } => {
                hasher.update(&[0]);
                for value in half_extents {
                    hash_f32(hasher, value);
                }
            }
            NavObstacleElement::Cylinder {
                radius,
                half_height,
            } => {
                hasher.update(&[1]);
                hash_f32(hasher, radius);
                hash_f32(hasher, half_height);
            }
        }
        // Obstacle position follows the owner's world translation; rotation
        // and scale are ignored by carving, so only the translation is hashed.
        for value in translation {
            hash_f32(hasher, value);
        }
    }
}

fn hash_area_filter(hasher: &mut blake3::Hasher, filter: Option<&[String]>) {
    let Some(names) = filter.filter(|names| !names.is_empty()) else {
        hasher.update(&[0]);
        return;
    };
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    names.sort_unstable();
    hasher.update(&[1]);
    hash_usize(hasher, names.len());
    for name in names {
        hash_str(hasher, name);
    }
}

fn hash_components<T: std::any::Any + Send + Sync>(
    hasher: &mut blake3::Hasher,
    scene: &SceneGraph,
    tag: &[u8],
    mut hash: impl FnMut(&mut blake3::Hasher, &T),
) {
    let mut items: Vec<(NodeId, bool, &T)> = scene
        .components::<T>()
        .map(|(node, value)| {
            (
                node,
                scene.active_in_hierarchy(node).unwrap_or(false),
                value,
            )
        })
        .collect();
    items.sort_by_key(|(node, _, _)| *node);
    hasher.update(tag);
    hasher.update(&(items.len() as u64).to_le_bytes());
    for (node, active, value) in items {
        hash_node(hasher, node);
        hasher.update(&[u8::from(active)]);
        hash(hasher, value);
    }
}

fn hash_node(hasher: &mut blake3::Hasher, node: NodeId) {
    let mut local = std::collections::hash_map::DefaultHasher::new();
    node.hash(&mut local);
    hasher.update(&local.finish().to_le_bytes());
}

fn hash_option_node(hasher: &mut blake3::Hasher, node: Option<NodeId>) {
    match node {
        Some(node) => {
            hasher.update(&[1]);
            hash_node(hasher, node);
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

fn hash_optional_str(hasher: &mut blake3::Hasher, value: Option<&str>) {
    match value {
        Some(value) => {
            hasher.update(&[1]);
            hash_str(hasher, value);
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

fn hash_str(hasher: &mut blake3::Hasher, value: &str) {
    hasher.update(&(value.len() as u64).to_le_bytes());
    hasher.update(value.as_bytes());
}

fn hash_f32(hasher: &mut blake3::Hasher, value: f32) {
    hasher.update(&value.to_bits().to_le_bytes());
}

fn hash_f64(hasher: &mut blake3::Hasher, value: f64) {
    hasher.update(&value.to_bits().to_le_bytes());
}

fn hash_usize(hasher: &mut blake3::Hasher, value: usize) {
    hasher.update(&(value as u64).to_le_bytes());
}
