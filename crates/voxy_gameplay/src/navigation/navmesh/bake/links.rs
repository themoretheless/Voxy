//! Resolution of authored world-space [`NavLinkElement`] links against the
//! geometry of a freshly baked polygon mesh.
//!
//! Baked links are the polygon-mesh counterpart of the sampled grid's authored
//! link application: active world-space links are mapped to the baked polygons
//! that contain their endpoints, then added to the core [`NavMesh`] as
//! ordinary off-mesh [`NavMeshLink`]s. Authored
//! [`super::super::NavMeshLinkElement`] links (durable `ObjectId` endpoints)
//! remain authored-mesh only and are ignored by the bake.
//!
//! # Endpoint resolution
//!
//! Each endpoint uses the same vertical floor snap as runtime baked routes
//! (`SceneNavMesh::snap_baked_endpoint`): the authored X/Z must stay over a
//! walkable baked polygon after vertical projection (at most `1e-3` horizontal
//! drift) and the authored Y may be within one effective agent height
//! (`NavMeshBakeMetadata::agent_height`) of the sampled floor. The snapped
//! floor elevation replaces the authored Y. Endpoints outside every walkable
//! polygon fail with [`SceneNavigationError::BakedNavLinkEndpoint`].
//!
//! The link's route `midpoint` is the arithmetic mean of the two snapped
//! endpoints; it is a waypoint only and may lie off-mesh (for example above a
//! gap between islands).
//!
//! # Validation and semantics
//!
//! * A link whose endpoints resolve to the same polygon is invalid
//!   ([`SceneNavigationError::AuthoredLink`]); use shared-edge portals there.
//! * Unordered polygon pairs must be unique regardless of direction
//!   ([`SceneNavigationError::DuplicateNavMeshLink`]), matching the grid's
//!   duplicate-pair rule.
//! * At most [`MAX_LINKS_PER_POLYGON`] resolved links may touch one polygon
//!   (both endpoints of a link count, bidirectional or not); exceeding the
//!   budget fails with [`SceneNavigationError::BakedNavLinkCapacity`].
//! * `cost` is the link traversal cost; like every core portal/link it is
//!   multiplied by the destination polygon's cost multiplier during path
//!   search. When `area` names an active area its authored cost multiplier is
//!   applied to the link cost and clamped to the `1.0` floor, matching
//!   [`SceneNavigationGrid::add_authored_links`](super::super::super::SceneNavigationGrid::add_authored_links).
//!   Per-query `cost_overrides` rescale polygon costs but do not rewrite an
//!   already baked link cost.
//! * `bidirectional` adds the reverse traversal; a one-way link is only
//!   usable from `from` to `to`.
//! * `agent_group`, when set, gates the link exactly like the grid: it applies
//!   only when the bake's resolved agent group has the same name, and
//!   group-less bakes skip it. Gated-out links are skipped before endpoint,
//!   duplicate and capacity checks (descriptors/references are still
//!   validated scene-wide by `validate_navigation_metadata`).
//! * `width` stays validated metadata only, as on the sampled grid; baked
//!   links are exact polygon-to-polygon connections with no proximity test.

use super::super::super::area::ActiveArea;
use super::super::super::{NavLinkElement, SceneNavigationError};
use super::super::query::snap_baked_point;
use std::collections::BTreeSet;
use voxy_navigation::NavigationError;
use voxy_navigation::navmesh::{MAX_LINKS_PER_POLYGON, NavMesh, NavMeshLink};
use voxy_scene::SceneGraph;

/// Resolves every active, applicable world-space [`NavLinkElement`] to a core
/// [`NavMeshLink`] over `mesh`.
///
/// `max_snap_distance` is the effective agent height from the bake metadata;
/// `agent_group` is the resolved bake group (`None` for a group-less bake).
/// Scene descriptors and active area/group references are validated by the
/// bake before this runs.
///
/// # Errors
/// Rejects an endpoint outside every walkable polygon
/// ([`SceneNavigationError::BakedNavLinkEndpoint`]), endpoints on the same
/// polygon ([`SceneNavigationError::AuthoredLink`]), duplicate unordered
/// polygon pairs ([`SceneNavigationError::DuplicateNavMeshLink`]), a polygon
/// touched by more than [`MAX_LINKS_PER_POLYGON`] links
/// ([`SceneNavigationError::BakedNavLinkCapacity`]) and a missing active area
/// reference ([`SceneNavigationError::UnknownNavArea`]).
pub(super) fn resolve_baked_links(
    scene: &SceneGraph,
    mesh: &NavMesh,
    max_snap_distance: f32,
    agent_group: Option<&str>,
    active_areas: &[ActiveArea],
) -> Result<Vec<NavMeshLink>, SceneNavigationError> {
    let mut links = Vec::new();
    let mut seen_pairs = BTreeSet::new();
    let mut incident = vec![0_usize; mesh.polygon_count()];
    for (_, link) in scene.active_components::<NavLinkElement>() {
        if link
            .agent_group
            .as_deref()
            .is_some_and(|required| Some(required) != agent_group)
        {
            continue;
        }
        let from_point = snap_baked_point(mesh, link.from, max_snap_distance, None)
            .ok_or(SceneNavigationError::BakedNavLinkEndpoint)?;
        let to_point = snap_baked_point(mesh, link.to, max_snap_distance, None)
            .ok_or(SceneNavigationError::BakedNavLinkEndpoint)?;
        let from = mesh
            .polygon_at(from_point)
            .ok_or(SceneNavigationError::BakedNavLinkEndpoint)?;
        let to = mesh
            .polygon_at(to_point)
            .ok_or(SceneNavigationError::BakedNavLinkEndpoint)?;
        if from == to {
            return Err(SceneNavigationError::AuthoredLink);
        }
        let pair = (from.min(to), from.max(to));
        if !seen_pairs.insert(pair) {
            return Err(SceneNavigationError::DuplicateNavMeshLink);
        }
        incident[from] = incident[from].saturating_add(1);
        incident[to] = incident[to].saturating_add(1);
        if incident[from] > MAX_LINKS_PER_POLYGON || incident[to] > MAX_LINKS_PER_POLYGON {
            return Err(SceneNavigationError::BakedNavLinkCapacity);
        }
        let cost = match link.area.as_deref() {
            Some(name) => {
                let area = active_areas
                    .iter()
                    .find(|area| area.name == name)
                    .ok_or(SceneNavigationError::UnknownNavArea)?;
                (link.cost * area.cost).max(1.0)
            }
            None => link.cost,
        };
        links.push(NavMeshLink {
            from,
            to,
            midpoint: midpoint(from_point, to_point),
            cost,
            bidirectional: link.bidirectional,
        });
    }
    Ok(links)
}

/// Adds resolved links to `mesh`.
///
/// The resolver already enforces the per-polygon incidence budget; this also
/// maps the core mesh's total link capacity limit to
/// [`SceneNavigationError::BakedNavLinkCapacity`].
///
/// # Errors
/// Rejects core link validation or capacity failures.
pub(super) fn add_baked_links(
    mesh: &mut NavMesh,
    links: &[NavMeshLink],
) -> Result<(), SceneNavigationError> {
    for link in links {
        mesh.add_link(*link).map_err(|error| match error {
            NavigationError::Capacity => SceneNavigationError::BakedNavLinkCapacity,
            other => SceneNavigationError::Navigation(other),
        })?;
    }
    Ok(())
}

fn midpoint(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    [
        (from[0] + to[0]) * 0.5,
        (from[1] + to[1]) * 0.5,
        (from[2] + to[2]) * 0.5,
    ]
}
