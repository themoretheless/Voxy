//! Bounded, deterministic dynamic navigation refresh for grid and navmesh routes.
//!
//! The runtime owns the last successfully published grid/navmesh state, the
//! generated routes for active NPC destinations, and a content fingerprint of
//! navigation-relevant scene state. [`NavigationRuntime::refresh`] is a no-op
//! while that fingerprint is unchanged. When static colliders, active voxel
//! cells, destinations (including per-query area cost overrides), authored grid
//! links, navigation obstacles (active flag or world translation), or navmesh
//! polygons/links change, grids and routes are rebuilt and published atomically:
//! budget, cancellation, admission and validation failures leave the previous
//! state untouched.
//!
//! Active route progress is inferred from the owner's published world position.
//! When the remaining old suffix is still valid on the rebuilt grid/navmesh and
//! the destination is unchanged, the old route is preserved byte-for-byte so a
//! `CharacterPhysics` route cursor keeps advancing. Otherwise a new route is
//! planned from the current owner position (never from the obsolete start), and
//! the caller replaces the `NpcRoute` component. Unreachable/blocked destinations
//! after admission are dropped safely instead of retaining a stale route through
//! new obstacles. An active `NavAgentElement` with `auto_repath == false` opts
//! out of environment-driven route replacement: its existing route is kept
//! byte-for-byte across collider, voxel, obstacle, link, area or bounds edits
//! while the destination descriptor is unchanged. Explicit destination edits
//! (goal, region, settings, area filter) still replan, as does toggling
//! `auto_repath` back to `true` (the flag is part of the fingerprint).
//!
//! Setting [`NavigationRuntime::with_bake_settings`] (or
//! [`NavigationRuntime::with_bake_from_group`], or
//! [`NavigationRuntime::from_scene_with_bake`]) switches polygon navmesh staging
//! from authored [`NavPolygonElement`]/[`NavMeshLinkElement`] geometry to
//! [`SceneNavMesh::bake`]: the sampled heightfield (static colliders, active
//! bounds, areas, obstacles, agent radius/height, polygon budget) produces the
//! polygon mesh used for [`NpcNavMeshDestination`] routes. Authored polygons and
//! navmesh links are ignored while baking is enabled. Bake settings and the
//! optional nav-group name are part of the content fingerprint, so changing them
//! rebuilds on the next refresh; failed bakes return [`NavigationRuntimeError`]
//! and preserve the previous published state. An all-blocked region is an
//! `EmptyNavMeshBake` error while a [`NpcNavMeshDestination`] is active, and
//! simply publishes no navmesh when no navmesh destination exists. Baked
//! endpoints are projected vertically onto the sampled floor (within one
//! effective agent height while staying over a walkable polygon), so
//! body-centred owners and floor-elevation goals both route on the baked
//! surface; authored meshes keep the exact legacy on-plane endpoint contract.
//! With no bake settings the runtime keeps the exact legacy authored/grid
//! behavior.
//!
//! Limits: one bounded floor grid per distinct [`NpcDestination`] settings key,
//! one polygon `SceneNavMesh`, [`MAX_DYNAMIC_ROUTES`] tracked destinations,
//! `NpcRoute::MAX_WAYPOINTS` cells/waypoints per region and the caller-provided
//! [`SupportQueryBudget`]. Static colliders on dynamic bodies are ignored by the
//! same rules as route preparation.

use super::{
    NavMeshBakeElement, NavMeshBakeMetadata, NavMeshBakeSettings, NavMeshLinkElement,
    NavPolygonElement, NpcDestination, NpcNavMeshDestination, NpcRoute, ResolvedGridSettings,
    SceneNavMesh, SceneNavigationError, SceneNavigationGrid, SupportQueryBudget, area, bounds,
    cached_grid, navmesh,
};
use crate::{CharacterBody, PhysicsError};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};
use voxy_navigation::NavigationError;
use voxy_navigation::navmesh::NavBounds;
use voxy_scene::{NodeId, ObjectId, SceneChangeToken, SceneGraph, SceneGraphError, SceneId};

#[cfg(test)]
mod bake_tests;
mod fingerprint;
#[cfg(test)]
mod tests;

use fingerprint::{BakeFingerprint, compute_fingerprint};

/// Maximum active grid + navmesh destinations tracked by one runtime.
pub const MAX_DYNAMIC_ROUTES: usize = 128;
const WAYPOINT_EPSILON: f64 = 1e-4;

/// Content fingerprint of navigation-relevant static geometry and descriptors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NavigationFingerprint(pub [u8; 32]);

/// Whether a refresh rebuilt or left the previous state untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavigationRefreshState {
    /// Fingerprint unchanged (or explicit no-op); no grids or routes rebuilt.
    Unchanged,
    /// Grids/navmesh/routes were re-planned and atomically published.
    Rebuilt,
}

/// One route component update produced by a refresh.
#[derive(Clone, Debug, PartialEq)]
pub struct NavigationRouteUpdate {
    pub owner: NodeId,
    /// `Some` installs/replaces the generated route; `None` removes a generated
    /// route whose destination disappeared or became unreachable.
    pub route: Option<NpcRoute>,
}

/// Result of a successful [`NavigationRuntime::refresh`].
#[derive(Clone, Debug, PartialEq)]
pub struct NavigationRefresh {
    pub state: NavigationRefreshState,
    /// Successful rebuild ordinal (`0` before the first rebuilding refresh, or
    /// for a runtime adopted with [`NavigationRuntime::from_scene`]).
    pub revision: u64,
    /// Routes currently owned by the runtime.
    pub route_count: usize,
    /// Old routes preserved byte-for-byte: their remaining suffix stayed valid,
    /// they were already complete, or the owner's `auto_repath` is `false`
    /// (see [`Self::frozen_routes`]).
    pub preserved_routes: usize,
    /// Routes preserved byte-for-byte because the owner's active
    /// `NavAgentElement::auto_repath` is `false` and its destination is
    /// unchanged. The fingerprint still changed, so the refresh is `Rebuilt`,
    /// but no route update is emitted for the frozen owner. Subset of
    /// [`Self::preserved_routes`].
    pub frozen_routes: usize,
    /// Routes planned from the current owner position (new or changed).
    pub recomputed_routes: usize,
    /// Prior routes dropped because no route remains for the owner: destination
    /// removed or a previously routed destination became unreachable/blocked.
    /// Includes routes counted in [`Self::unreachable_routes`].
    pub removed_routes: usize,
    /// Destinations whose route search was unreachable/blocked and are now route-less.
    pub unreachable_routes: usize,
    /// Minimal ordered component updates to publish into the scene.
    pub route_updates: Vec<NavigationRouteUpdate>,
}

impl NavigationRefresh {
    /// Applies route updates to `scene` through ordinary component insertion/removal.
    ///
    /// Returns the number of components actually changed.
    /// # Errors
    /// Rejects stale or foreign route owners from the scene.
    pub fn apply_to_scene(&self, scene: &mut SceneGraph) -> Result<usize, SceneNavigationError> {
        let mut applied = 0_usize;
        for update in &self.route_updates {
            match &update.route {
                Some(route) => {
                    let current = scene
                        .component::<NpcRoute>(update.owner)
                        .map_err(PhysicsError::from)?
                        .cloned();
                    if current.as_ref() != Some(route) {
                        scene
                            .insert_component(update.owner, route.clone())
                            .map_err(PhysicsError::from)?;
                        applied += 1;
                    }
                }
                None => match scene.remove_component::<NpcRoute>(update.owner) {
                    Ok(Some(_)) => applied += 1,
                    Ok(None) | Err(SceneGraphError::InvalidNode) => {}
                    Err(error) => return Err(PhysicsError::from(error).into()),
                },
            }
        }
        Ok(applied)
    }
}

/// Diagnostic snapshot of the runtime and its most recent refresh.
#[derive(Clone, Debug, PartialEq)]
pub struct NavigationRuntimeStatus {
    /// Successful rebuilding refresh count (last rebuild ordinal).
    pub revision: u64,
    /// State of the most recent successful refresh (`None` before the first
    /// refresh after `from_scene`); rejected refreshes keep the previous state.
    pub last_state: Option<NavigationRefreshState>,
    /// Total refresh calls, including unchanged and rejected attempts.
    pub refresh_attempts: u64,
    /// Refreshes rejected by budget/cancel/admission/error; previous state retained.
    pub rejected_refreshes: u64,
    /// Routes currently owned by the runtime.
    pub route_count: usize,
    /// Distinct cached grid settings in the last published state.
    pub grid_count: usize,
    /// Whether a polygon navmesh (authored or baked) is in the last published state.
    pub has_navmesh: bool,
    /// Whether the last published polygon navmesh was auto-baked from colliders.
    pub navmesh_is_baked: bool,
    /// Resolved settings and geometry summary of the last published auto-baked
    /// navmesh, or `None` for an authored mesh or no navmesh.
    pub bake_metadata: Option<NavMeshBakeMetadata>,
    /// Route counters from the last successful rebuild.
    pub preserved_routes: usize,
    pub frozen_routes: usize,
    pub recomputed_routes: usize,
    pub removed_routes: usize,
    pub unreachable_routes: usize,
    /// Most recent rejected refresh error; cleared by a later successful refresh
    /// (either `Unchanged` or `Rebuilt`).
    pub last_error: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum NavigationRuntimeError {
    #[error(transparent)]
    Scene(#[from] SceneNavigationError),
    #[error(transparent)]
    Physics(#[from] PhysicsError),
    #[error("navigation route limit {MAX_DYNAMIC_ROUTES} exceeded")]
    RouteLimit,
    #[error("navigation refresh cancelled")]
    Cancelled,
}

#[derive(Clone, Debug, PartialEq)]
enum RouteSource {
    Grid {
        destination: NpcDestination,
        settings: super::SceneNavigationSettings,
        agent_radius: f32,
        area_filter: area::AreaFilter,
    },
    NavMesh(NpcNavMeshDestination),
}

struct StagedState {
    grids: Vec<SceneNavigationGrid>,
    navmesh: Option<SceneNavMesh>,
    bounds: Option<NavBounds>,
    grid_destinations: Vec<(NodeId, NpcDestination, ResolvedGridSettings)>,
    navmesh_destinations: Vec<(NodeId, NpcNavMeshDestination)>,
}

/// Enabled auto-bake configuration: settings plus an optional nav-group name.
#[derive(Clone, Debug, PartialEq)]
struct BakeConfiguration {
    settings: NavMeshBakeSettings,
    group: Option<String>,
}

/// Owns the current bounded navigation snapshot and generated NPC routes.
#[derive(Debug)]
pub struct NavigationRuntime {
    collider_capacity: usize,
    /// `None` keeps exact legacy authored-polygon routing.
    bake: Option<BakeConfiguration>,
    scene: Option<SceneId>,
    fingerprint: Option<NavigationFingerprint>,
    /// Bake configuration the current fingerprint was computed with; matching
    /// this lets the unchanged-token fast path skip recomputing the digest.
    fingerprint_bake: Option<BakeConfiguration>,
    last_token: Option<SceneChangeToken>,
    grids: Vec<SceneNavigationGrid>,
    navmesh: Option<SceneNavMesh>,
    routes: BTreeMap<NodeId, NpcRoute>,
    sources: BTreeMap<NodeId, RouteSource>,
    revision: u64,
    last_state: Option<NavigationRefreshState>,
    refresh_attempts: u64,
    rejected_refreshes: u64,
    last_error: Option<String>,
    preserved_routes: usize,
    frozen_routes: usize,
    recomputed_routes: usize,
    removed_routes: usize,
    unreachable_routes: usize,
}

impl Default for NavigationRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl NavigationRuntime {
    /// Maximum tracked active destinations for one runtime.
    pub const MAX_ROUTES: usize = MAX_DYNAMIC_ROUTES;

    /// Creates an empty runtime using the standard route-preparation collider
    /// capacity (128).
    #[must_use]
    pub fn new() -> Self {
        Self {
            collider_capacity: 128,
            bake: None,
            scene: None,
            fingerprint: None,
            fingerprint_bake: None,
            last_token: None,
            grids: Vec::new(),
            navmesh: None,
            routes: BTreeMap::new(),
            sources: BTreeMap::new(),
            revision: 0,
            last_state: None,
            refresh_attempts: 0,
            rejected_refreshes: 0,
            last_error: None,
            preserved_routes: 0,
            frozen_routes: 0,
            recomputed_routes: 0,
            removed_routes: 0,
            unreachable_routes: 0,
        }
    }

    /// Overrides the collider capacity used by bounded grid sampling.
    #[must_use]
    pub fn with_collider_capacity(mut self, capacity: usize) -> Self {
        self.collider_capacity = capacity;
        self
    }

    /// Enables auto-baked polygon navmesh routing with `settings`.
    ///
    /// While enabled, [`Self::refresh`] and [`Self::from_scene_with_bake`]
    /// stage the polygon navmesh with [`SceneNavMesh::bake`] instead of
    /// [`SceneNavMesh::build`]: the sampled walkable heightfield (static
    /// colliders, active bounds/areas/obstacles, agent radius and height,
    /// polygon budget) replaces authored [`NavPolygonElement`] and
    /// [`NavMeshLinkElement`] geometry. Those authored components are ignored
    /// for baked mesh routing (they are also excluded from the fingerprint).
    /// The default, `None`, keeps exact legacy authored/grid routing.
    #[must_use]
    pub fn with_bake_settings(mut self, settings: NavMeshBakeSettings) -> Self {
        self.bake = Some(BakeConfiguration {
            settings,
            group: None,
        });
        self
    }

    /// Enables auto-baked polygon navmesh routing with an optional active
    /// [`NavGroupElement`](super::NavGroupElement) name.
    ///
    /// `Some(name)` calls [`SceneNavMesh::bake_with_group`] so the group's
    /// agent profile (height, climb, slope, radius, ledge/jump/region limits)
    /// overrides the matching `settings` fields; `None` is equivalent to
    /// [`Self::with_bake_settings`]. The region, floor band and polygon budget
    /// still come from `settings`.
    #[must_use]
    pub fn with_bake_from_group(
        mut self,
        settings: NavMeshBakeSettings,
        group: Option<String>,
    ) -> Self {
        self.bake = Some(BakeConfiguration { settings, group });
        self
    }

    /// Enables auto-bake with `settings`, or restores legacy authored routing
    /// with `None`.
    ///
    /// `Some(settings)` preserves a previously configured [`Self::with_bake_from_group`]
    /// group; use [`Self::with_bake_from_group`] to set or clear the group.
    #[must_use]
    pub fn with_auto_bake(mut self, settings: Option<NavMeshBakeSettings>) -> Self {
        self.bake = settings.map(|settings| BakeConfiguration {
            settings,
            group: self.bake.as_ref().and_then(|bake| bake.group.clone()),
        });
        self
    }

    /// Enabled auto-bake settings, or `None` for legacy authored polygons.
    #[must_use]
    pub fn bake_settings(&self) -> Option<NavMeshBakeSettings> {
        self.bake.as_ref().map(|bake| bake.settings)
    }

    /// Active nav-group name used for auto-bake, if any.
    #[must_use]
    pub fn bake_group(&self) -> Option<&str> {
        self.bake.as_ref()?.group.as_deref()
    }

    /// Resolved metadata of the last published auto-baked navmesh.
    #[must_use]
    pub fn bake_metadata(&self) -> Option<&NavMeshBakeMetadata> {
        self.navmesh.as_ref()?.bake_metadata()
    }

    /// Whether the last published polygon navmesh was auto-baked.
    #[must_use]
    pub fn navmesh_is_baked(&self) -> bool {
        self.navmesh.as_ref().is_some_and(SceneNavMesh::is_baked)
    }

    /// Replaces auto-bake settings without rebuilding immediately.
    ///
    /// Bake settings and the optional group are part of the content
    /// fingerprint, so the next [`Self::refresh`] rebuilds when the current
    /// configuration differs from the last published one. `None` restores
    /// legacy authored routing on the next refresh.
    pub fn set_bake_settings(&mut self, settings: Option<NavMeshBakeSettings>) {
        self.bake = settings.map(|settings| BakeConfiguration {
            settings,
            group: self.bake.as_ref().and_then(|bake| bake.group.clone()),
        });
    }

    /// Replaces settings and the optional nav-group name in one step (no
    /// immediate rebuild; the next refresh detects the changed fingerprint).
    pub fn set_bake_from_group(&mut self, settings: NavMeshBakeSettings, group: Option<String>) {
        self.bake = Some(BakeConfiguration { settings, group });
    }

    /// Replaces the optional auto-bake nav-group name without rebuilding.
    ///
    /// Takes effect only while bake settings are enabled.
    pub fn set_bake_group(&mut self, group: Option<String>) {
        if let Some(bake) = self.bake.as_mut() {
            bake.group = group;
        }
    }

    fn bake_fingerprint(&self) -> Option<BakeFingerprint<'_>> {
        let bake = self.bake.as_ref()?;
        Some(BakeFingerprint {
            settings: &bake.settings,
            group: bake.group.as_deref(),
        })
    }

    /// Forces the next refresh to rebuild even when the fingerprint is unchanged.
    ///
    /// Previous routes/grids stay available until a refresh succeeds.
    pub fn invalidate(&mut self) {
        self.fingerprint = None;
        self.fingerprint_bake = None;
        self.last_token = None;
    }

    /// Last successfully published fingerprint, if any.
    #[must_use]
    pub fn fingerprint(&self) -> Option<NavigationFingerprint> {
        self.fingerprint
    }

    /// Successful rebuild ordinal; unchanged refreshes do not advance it.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Current runtime-owned routes keyed by owner node.
    #[must_use]
    pub fn routes(&self) -> &BTreeMap<NodeId, NpcRoute> {
        &self.routes
    }

    /// Current runtime-owned route for `owner`.
    #[must_use]
    pub fn route(&self, owner: NodeId) -> Option<&NpcRoute> {
        self.routes.get(&owner)
    }

    /// Number of current runtime-owned routes.
    #[must_use]
    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    /// Diagnostic snapshot.
    #[must_use]
    pub fn status(&self) -> NavigationRuntimeStatus {
        let bake_metadata = self
            .navmesh
            .as_ref()
            .and_then(SceneNavMesh::bake_metadata)
            .cloned();
        NavigationRuntimeStatus {
            revision: self.revision,
            last_state: self.last_state,
            refresh_attempts: self.refresh_attempts,
            rejected_refreshes: self.rejected_refreshes,
            route_count: self.routes.len(),
            grid_count: self.grids.len(),
            has_navmesh: self.navmesh.is_some(),
            navmesh_is_baked: self.navmesh.as_ref().is_some_and(SceneNavMesh::is_baked),
            bake_metadata,
            preserved_routes: self.preserved_routes,
            frozen_routes: self.frozen_routes,
            recomputed_routes: self.recomputed_routes,
            removed_routes: self.removed_routes,
            unreachable_routes: self.unreachable_routes,
            last_error: self.last_error.clone(),
        }
    }

    /// Constructs a runtime by adopting an already-prepared scene (used by
    /// checkpoint restore and host startup).
    ///
    /// Grids/navmesh are validated and baked. Each existing `NpcRoute` on an
    /// active destination owner is checked against the destination and a bounded
    /// candidate planned from the owner's current position; matching routes keep
    /// their progress and install destination tracking, while missing, stale or
    /// out-of-region routes are tracked for replacement/removal and leave the
    /// fingerprint unset. Consequently the first [`Self::refresh`] replans
    /// unvalidated adoptions instead of preserving them; valid `from_scene`
    /// states stay `Unchanged` until navigation-relevant scene content changes.
    /// A destination-matching route on an active `auto_repath == false` owner
    /// is adopted without suffix revalidation, matching refresh's freeze.
    /// # Errors
    /// Rejects invalid descriptors/admission, unreachable grid builds and
    /// exhausted budgets.
    pub fn from_scene(
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, NavigationRuntimeError> {
        Self::from_scene_configured(Self::new(), scene, resolve, budget)
    }

    /// Constructs a runtime that auto-bakes its polygon navmesh from static
    /// colliders, like [`Self::from_scene`] plus [`Self::with_bake_settings`].
    ///
    /// `group: Some(name)` resolves an active
    /// [`NavGroupElement`](super::NavGroupElement) through
    /// [`SceneNavMesh::bake_with_group`]; `None` bakes with `settings` alone.
    /// Authored [`NavPolygonElement`]/[`NavMeshLinkElement`] components are
    /// ignored for the baked mesh. Budget accounting and route adoption match
    /// [`Self::from_scene`]: errors surface as [`NavigationRuntimeError`] and
    /// leave the passed budget unchanged.
    /// # Errors
    /// Same as [`Self::from_scene`], plus bake validation/capacity/empty errors
    /// and [`SceneNavigationError::UnknownNavGroup`] for a missing group.
    pub fn from_scene_with_bake(
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
        settings: NavMeshBakeSettings,
        group: Option<String>,
    ) -> Result<Self, NavigationRuntimeError> {
        Self::from_scene_configured(
            Self::new().with_bake_from_group(settings, group),
            scene,
            resolve,
            budget,
        )
    }

    /// Constructs a runtime from an authored scene, opting into auto-baked
    /// polygon routing when the scene has an active [`NavMeshBakeElement`].
    ///
    /// Scenes without an active bake element use the exact legacy
    /// [`Self::from_scene`] path. Scenes with one call
    /// [`Self::from_scene_with_bake`] with the element's settings and optional
    /// active [`NavGroupElement`](super::NavGroupElement) name. Invalid or
    /// multiple active bake elements and missing groups fail before any state is
    /// published and leave `budget` unchanged.
    ///
    /// This is the shared host entry point for editor Play, standalone
    /// start/checkpoint restore and browser startup.
    /// # Errors
    /// Same as [`Self::from_scene`] / [`Self::from_scene_with_bake`], plus
    /// [`SceneNavigationError::AuthoredNavMeshBake`],
    /// [`SceneNavigationError::ConflictingNavMeshBake`] and
    /// [`SceneNavigationError::UnknownNavGroup`] from the active element.
    pub fn from_scene_with_active_bake(
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, NavigationRuntimeError> {
        match NavMeshBakeElement::active(scene)? {
            Some(element) => Self::from_scene_with_bake(
                scene,
                resolve,
                budget,
                element.settings(),
                element.agent_group,
            ),
            None => Self::from_scene(scene, resolve, budget),
        }
    }

    fn from_scene_configured(
        mut runtime: Self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
    ) -> Result<Self, NavigationRuntimeError> {
        let mut staged_budget = *budget;
        let staged = stage_state(
            scene,
            &resolve,
            runtime.collider_capacity,
            runtime.bake_fingerprint(),
            &mut staged_budget,
            &|| false,
        )?;
        let mut routes = BTreeMap::new();
        let mut sources = BTreeMap::new();
        let mut complete = true;
        for (owner, destination, resolved) in &staged.grid_destinations {
            let Some(route) = scene
                .component::<NpcRoute>(*owner)
                .map_err(PhysicsError::from)?
            else {
                complete = false;
                continue;
            };
            routes.insert(*owner, route.clone());
            let grid = staged
                .grids
                .iter()
                .find(|grid| grid.matches(resolved))
                .expect("staged grid exists for every active destination");
            let position = crate::character_world::translation(scene, *owner)?.as_dvec3();
            let valid = if grid_route_matches_destination(route, destination) {
                // `auto_repath=false` keeps a destination-matching adopted
                // route even when its suffix no longer matches current geometry.
                auto_repath_disabled(scene, *owner)
                    || match plan_grid_route(grid, destination, position, staged.bounds.as_ref())? {
                        PlannedRoute::Route(candidate) => {
                            route_suffix_matches(route, position, &candidate)
                        }
                        PlannedRoute::Unreachable => false,
                    }
            } else {
                false
            };
            complete &= valid;
            if valid {
                sources.insert(
                    *owner,
                    RouteSource::Grid {
                        destination: destination.clone(),
                        settings: resolved.settings,
                        agent_radius: resolved.agent_radius,
                        area_filter: resolved.area_filter.clone(),
                    },
                );
            }
        }
        for (owner, destination) in &staged.navmesh_destinations {
            let Some(route) = scene
                .component::<NpcRoute>(*owner)
                .map_err(PhysicsError::from)?
            else {
                complete = false;
                continue;
            };
            routes.insert(*owner, route.clone());
            let mesh = staged
                .navmesh
                .as_ref()
                .expect("staged navmesh exists for every active navmesh destination");
            let position = crate::character_world::translation(scene, *owner)?.as_dvec3();
            let valid = if navmesh_route_matches_destination(route, destination, mesh) {
                auto_repath_disabled(scene, *owner)
                    || match plan_navmesh_route(mesh, position, destination)? {
                        PlannedRoute::Route(candidate) => {
                            route_suffix_matches(route, position, &candidate)
                        }
                        PlannedRoute::Unreachable => false,
                    }
            } else {
                false
            };
            complete &= valid;
            if valid {
                sources.insert(*owner, RouteSource::NavMesh(destination.clone()));
            }
        }
        *budget = staged_budget;
        runtime.scene = Some(scene.identity());
        runtime.grids = staged.grids;
        runtime.navmesh = staged.navmesh;
        runtime.sources = sources;
        runtime.routes = routes;
        if complete {
            runtime.fingerprint = Some(compute_fingerprint(
                scene,
                &resolve,
                runtime.bake_fingerprint(),
            ));
            runtime.last_token = Some(scene.change_token());
            runtime.fingerprint_bake.clone_from(&runtime.bake);
        }
        Ok(runtime)
    }

    /// Refreshes grids, navmesh and generated routes when navigation-relevant
    /// scene content changes.
    ///
    /// Unchanged content returns [`NavigationRefreshState::Unchanged`] without
    /// rebuilding. Explicit invalidation, changed fingerprints and changed scene
    /// identities rebuild. Budget, cancellation and admission/validation failures
    /// return an error and leave the previous published state intact.
    /// # Errors
    /// Rejects exhausted budgets, cancellation, invalid descriptors/admission,
    /// route-limit overflow and scene query/build errors without publishing.
    pub fn refresh(
        &mut self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
    ) -> Result<NavigationRefresh, NavigationRuntimeError> {
        self.refresh_cancellable(scene, resolve, budget, || false)
    }

    /// Cancellable variant of [`Self::refresh`].
    ///
    /// `cancelled` is polled between stages and before each destination. A true
    /// result aborts with [`NavigationRuntimeError::Cancelled`] and preserves the
    /// previous state atomically.
    /// # Errors
    /// Same as [`Self::refresh`], plus [`NavigationRuntimeError::Cancelled`].
    pub fn refresh_cancellable(
        &mut self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
        cancelled: impl Fn() -> bool,
    ) -> Result<NavigationRefresh, NavigationRuntimeError> {
        self.refresh_attempts = self.refresh_attempts.saturating_add(1);
        let same_scene = self.scene == Some(scene.identity());
        if cancelled() {
            return self.reject(NavigationRuntimeError::Cancelled);
        }
        // The token fast path is only valid while the bake configuration also
        // matches the one the stored fingerprint was computed with.
        let bake_unchanged = self.fingerprint_bake == self.bake;
        if same_scene
            && bake_unchanged
            && self.fingerprint.is_some()
            && self.last_token == Some(scene.change_token())
        {
            return Ok(self.unchanged_refresh());
        }
        let fingerprint = compute_fingerprint(scene, &resolve, self.bake_fingerprint());
        if same_scene && self.fingerprint == Some(fingerprint) {
            self.last_token = Some(scene.change_token());
            self.fingerprint_bake.clone_from(&self.bake);
            return Ok(self.unchanged_refresh());
        }
        match self.rebuild(scene, &resolve, budget, &cancelled, fingerprint, same_scene) {
            Ok(refresh) => Ok(refresh),
            Err(error) => self.reject(error),
        }
    }

    fn reject<T>(&mut self, error: NavigationRuntimeError) -> Result<T, NavigationRuntimeError> {
        self.rejected_refreshes = self.rejected_refreshes.saturating_add(1);
        self.last_error = Some(error.to_string());
        Err(error)
    }

    fn unchanged_refresh(&mut self) -> NavigationRefresh {
        self.last_error = None;
        self.last_state = Some(NavigationRefreshState::Unchanged);
        NavigationRefresh {
            state: NavigationRefreshState::Unchanged,
            revision: self.revision,
            route_count: self.routes.len(),
            preserved_routes: 0,
            frozen_routes: 0,
            recomputed_routes: 0,
            removed_routes: 0,
            unreachable_routes: 0,
            route_updates: Vec::new(),
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "atomic stage/plan/commit refresh keeps the previous state on every error path"
    )]
    fn rebuild(
        &mut self,
        scene: &SceneGraph,
        resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
        budget: &mut SupportQueryBudget,
        cancelled: &dyn Fn() -> bool,
        fingerprint: NavigationFingerprint,
        same_scene: bool,
    ) -> Result<NavigationRefresh, NavigationRuntimeError> {
        let mut staged_budget = *budget;
        let staged = stage_state(
            scene,
            resolve,
            self.collider_capacity,
            self.bake_fingerprint(),
            &mut staged_budget,
            cancelled,
        )?;
        let (prior_routes, prior_sources) = if same_scene {
            (self.routes.clone(), self.sources.clone())
        } else {
            let mut adopted = BTreeMap::new();
            for (owner, _, _) in &staged.grid_destinations {
                if let Some(route) = scene
                    .component::<NpcRoute>(*owner)
                    .map_err(PhysicsError::from)?
                {
                    adopted.insert(*owner, route.clone());
                }
            }
            for (owner, _) in &staged.navmesh_destinations {
                if let Some(route) = scene
                    .component::<NpcRoute>(*owner)
                    .map_err(PhysicsError::from)?
                {
                    adopted.insert(*owner, route.clone());
                }
            }
            (adopted, BTreeMap::new())
        };
        let mut new_routes = BTreeMap::new();
        let mut new_sources = BTreeMap::new();
        let mut preserved_routes = 0_usize;
        let mut frozen_routes = 0_usize;
        let mut recomputed_routes = 0_usize;
        let mut unreachable_routes = 0_usize;

        for (owner, destination, resolved) in &staged.grid_destinations {
            if cancelled() {
                return Err(NavigationRuntimeError::Cancelled);
            }
            let grid = staged
                .grids
                .iter()
                .find(|grid| grid.matches(resolved))
                .expect("staged grid exists for every active destination");
            let position = crate::character_world::translation(scene, *owner)?.as_dvec3();
            let old_route = prior_routes.get(owner);
            let destination_changed = match prior_sources.get(owner) {
                Some(RouteSource::Grid {
                    destination: old_destination,
                    settings: old_settings,
                    agent_radius: old_agent_radius,
                    area_filter: old_area_filter,
                }) => {
                    old_destination != destination
                        || old_settings != &resolved.settings
                        || old_agent_radius != &resolved.agent_radius
                        || old_area_filter != &resolved.area_filter
                }
                Some(RouteSource::NavMesh(_)) => true,
                // Only routes whose destination was validated by a previous
                // publication/from_scene adoption are trusted for progress reuse.
                None => true,
            };
            // `auto_repath=false` freezes an existing route against environment
            // changes only; a destination/settings change still replans.
            let frozen =
                old_route.is_some() && !destination_changed && auto_repath_disabled(scene, *owner);
            let completed = old_route.is_some_and(|old| {
                !destination_changed
                    && remaining_waypoint_index(&old.waypoints, position) >= old.waypoints.len()
            });
            let route = if frozen {
                frozen_routes += 1;
                preserved_routes += 1;
                old_route.cloned()
            } else if completed {
                preserved_routes += 1;
                old_route.cloned()
            } else {
                match plan_grid_route(grid, destination, position, staged.bounds.as_ref())? {
                    PlannedRoute::Route(candidate) => {
                        let keep_old = old_route.is_some_and(|old| {
                            !destination_changed && route_suffix_matches(old, position, &candidate)
                        });
                        if keep_old {
                            preserved_routes += 1;
                            old_route.cloned()
                        } else {
                            recomputed_routes += 1;
                            Some(candidate)
                        }
                    }
                    PlannedRoute::Unreachable => {
                        unreachable_routes += 1;
                        None
                    }
                }
            };
            if let Some(route) = route {
                new_routes.insert(*owner, route);
            }
            new_sources.insert(
                *owner,
                RouteSource::Grid {
                    destination: destination.clone(),
                    settings: resolved.settings,
                    agent_radius: resolved.agent_radius,
                    area_filter: resolved.area_filter.clone(),
                },
            );
        }

        for (owner, destination) in &staged.navmesh_destinations {
            if cancelled() {
                return Err(NavigationRuntimeError::Cancelled);
            }
            let mesh = staged
                .navmesh
                .as_ref()
                .expect("staged navmesh exists for every active navmesh destination");
            let position = crate::character_world::translation(scene, *owner)?.as_dvec3();
            let old_route = prior_routes.get(owner);
            let destination_changed = match prior_sources.get(owner) {
                Some(RouteSource::NavMesh(old)) => old != destination,
                Some(RouteSource::Grid { .. }) => true,
                None => true,
            };
            let frozen =
                old_route.is_some() && !destination_changed && auto_repath_disabled(scene, *owner);
            let preserved = if let Some(old) = old_route
                && !destination_changed
                && remaining_waypoint_index(&old.waypoints, position) >= old.waypoints.len()
            {
                Some(old.clone())
            } else {
                None
            };
            let route = if frozen {
                frozen_routes += 1;
                preserved_routes += 1;
                Some(old_route.expect("checked old route").clone())
            } else if let Some(route) = preserved {
                preserved_routes += 1;
                Some(route)
            } else {
                match plan_navmesh_route(mesh, position, destination)? {
                    PlannedRoute::Route(candidate) => {
                        let keep_old = old_route.is_some_and(|old| {
                            !destination_changed && route_suffix_matches(old, position, &candidate)
                        });
                        if keep_old {
                            preserved_routes += 1;
                            Some(old_route.expect("checked old route").clone())
                        } else {
                            recomputed_routes += 1;
                            Some(candidate)
                        }
                    }
                    PlannedRoute::Unreachable => {
                        unreachable_routes += 1;
                        None
                    }
                }
            };
            if let Some(route) = route {
                new_routes.insert(*owner, route);
            }
            new_sources.insert(*owner, RouteSource::NavMesh(destination.clone()));
        }

        let removed_routes = prior_routes
            .keys()
            .filter(|owner| !new_routes.contains_key(owner))
            .count();
        let mut route_updates = Vec::new();
        let owners: BTreeSet<NodeId> = prior_routes
            .keys()
            .chain(new_routes.keys())
            .copied()
            .collect();
        for owner in owners {
            let prior = prior_routes.get(&owner);
            let next = new_routes.get(&owner);
            if prior == next {
                continue;
            }
            route_updates.push(NavigationRouteUpdate {
                owner,
                route: next.cloned(),
            });
        }
        *budget = staged_budget;
        self.scene = Some(scene.identity());
        self.fingerprint = Some(fingerprint);
        self.fingerprint_bake.clone_from(&self.bake);
        self.last_token = Some(scene.change_token());
        self.grids = staged.grids;
        self.navmesh = staged.navmesh;
        self.routes = new_routes;
        self.sources = new_sources;
        self.revision = self.revision.saturating_add(1);
        self.last_error = None;
        self.last_state = Some(NavigationRefreshState::Rebuilt);
        self.preserved_routes = preserved_routes;
        self.frozen_routes = frozen_routes;
        self.recomputed_routes = recomputed_routes;
        self.removed_routes = removed_routes;
        self.unreachable_routes = unreachable_routes;
        Ok(NavigationRefresh {
            state: NavigationRefreshState::Rebuilt,
            revision: self.revision,
            route_count: self.routes.len(),
            preserved_routes,
            frozen_routes,
            recomputed_routes,
            removed_routes,
            unreachable_routes,
            route_updates,
        })
    }
}

/// Whether `owner` carries an active [`super::NavAgentElement`] opting out of
/// automatic route replacement.
fn auto_repath_disabled(scene: &SceneGraph, owner: NodeId) -> bool {
    scene
        .component::<super::NavAgentElement>(owner)
        .ok()
        .flatten()
        .is_some_and(|agent| !agent.auto_repath)
}

fn stage_state(
    scene: &SceneGraph,
    resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
    collider_capacity: usize,
    bake: Option<BakeFingerprint<'_>>,
    budget: &mut SupportQueryBudget,
    cancelled: &dyn Fn() -> bool,
) -> Result<StagedState, NavigationRuntimeError> {
    if cancelled() {
        return Err(NavigationRuntimeError::Cancelled);
    }
    navmesh::validate_descriptors(scene)?;
    super::agent::validate_descriptors(scene)?;
    let raw_grid_destinations: Vec<(NodeId, NpcDestination)> = scene
        .active_components::<NpcDestination>()
        .map(|(owner, destination)| (owner, destination.clone()))
        .collect();
    let navmesh_destinations: Vec<(NodeId, NpcNavMeshDestination)> = scene
        .active_components::<NpcNavMeshDestination>()
        .map(|(owner, destination)| (owner, destination.clone()))
        .collect();
    if raw_grid_destinations
        .len()
        .saturating_add(navmesh_destinations.len())
        > MAX_DYNAMIC_ROUTES
    {
        return Err(NavigationRuntimeError::RouteLimit);
    }
    for (owner, destination) in &raw_grid_destinations {
        destination.validate()?;
        if scene
            .component::<CharacterBody>(*owner)
            .map_err(PhysicsError::from)?
            .is_none()
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
    }
    for (owner, _) in &navmesh_destinations {
        if scene
            .component::<CharacterBody>(*owner)
            .map_err(PhysicsError::from)?
            .is_none()
        {
            return Err(PhysicsError::InvalidMotion.into());
        }
    }
    if cancelled() {
        return Err(NavigationRuntimeError::Cancelled);
    }
    let active_bounds = bounds::active(scene)?;
    let mut grid_destinations = Vec::with_capacity(raw_grid_destinations.len());
    for (owner, destination) in raw_grid_destinations {
        let resolved = destination.resolved_settings(scene)?;
        grid_destinations.push((owner, destination, resolved));
    }
    let navmesh = build_navmesh(
        scene,
        resolve,
        collider_capacity,
        bake,
        &navmesh_destinations,
        budget,
    )?;
    if cancelled() {
        return Err(NavigationRuntimeError::Cancelled);
    }
    let mut grids = Vec::new();
    for (_, _, resolved) in &grid_destinations {
        if cancelled() {
            return Err(NavigationRuntimeError::Cancelled);
        }
        let _ = cached_grid(&mut grids, scene, resolved, collider_capacity, budget)?;
    }
    Ok(StagedState {
        grids,
        navmesh,
        bounds: active_bounds,
        grid_destinations,
        navmesh_destinations,
    })
}

/// Stages the polygon navmesh: auto-baked from static colliders when bake
/// settings are enabled, otherwise the legacy authored `SceneNavMesh::build`.
fn build_navmesh(
    scene: &SceneGraph,
    resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
    collider_capacity: usize,
    bake: Option<BakeFingerprint<'_>>,
    navmesh_destinations: &[(NodeId, NpcNavMeshDestination)],
    budget: &mut SupportQueryBudget,
) -> Result<Option<SceneNavMesh>, NavigationRuntimeError> {
    if let Some(bake) = bake {
        let baked = match bake.group {
            Some(group) => SceneNavMesh::bake_with_group(
                scene,
                *bake.settings,
                group,
                SceneNavigationGrid::MAX_CELLS,
                collider_capacity,
                budget,
            ),
            None => SceneNavMesh::bake(
                scene,
                *bake.settings,
                SceneNavigationGrid::MAX_CELLS,
                collider_capacity,
                budget,
            ),
        };
        return match baked {
            Ok(mesh) => Ok(Some(mesh)),
            // With no navmesh destination there is nothing to route, so an
            // all-blocked region is simply "no navmesh" as in legacy staging.
            Err(SceneNavigationError::EmptyNavMeshBake) if navmesh_destinations.is_empty() => {
                Ok(None)
            }
            Err(error) => Err(error.into()),
        };
    }
    let has_authored = scene
        .active_components::<NavPolygonElement>()
        .next()
        .is_some()
        || scene
            .active_components::<NavMeshLinkElement>()
            .next()
            .is_some()
        || !navmesh_destinations.is_empty();
    if has_authored {
        Ok(Some(SceneNavMesh::build(scene, resolve)?))
    } else {
        Ok(None)
    }
}

enum PlannedRoute {
    Route(NpcRoute),
    Unreachable,
}

fn plan_grid_route(
    grid: &SceneNavigationGrid,
    destination: &NpcDestination,
    position: DVec3,
    bounds: Option<&NavBounds>,
) -> Result<PlannedRoute, NavigationRuntimeError> {
    // An owner that walked/teleported outside its destination region is a
    // route-local failure (adoption is invalid, stale route is dropped) rather
    // than a fatal refresh/checkpoint error. An out-of-region goal remains a
    // destination configuration error.
    let start = match destination.bounded_cell(glam::DVec2::new(position.x, position.z), bounds) {
        Ok(cell) => cell,
        Err(SceneNavigationError::Region) => return Ok(PlannedRoute::Unreachable),
        Err(error) => return Err(error.into()),
    };
    let goal = destination.bounded_cell(glam::DVec2::from_array(destination.goal), bounds)?;
    if grid.obstacle_blocks_xz(position.x, position.z)
        || grid.obstacle_blocks_xz(destination.goal[0], destination.goal[1])
    {
        return Ok(PlannedRoute::Unreachable);
    }
    match grid.waypoints(start, goal, NpcRoute::MAX_WAYPOINTS) {
        Ok(points) => {
            let waypoints = points.into_iter().map(|point| point.to_array()).collect();
            NpcRoute::new(waypoints)
                .map(PlannedRoute::Route)
                .map_err(NavigationRuntimeError::Physics)
        }
        Err(NavigationError::Unreachable | NavigationError::BlockedEndpoint) => {
            Ok(PlannedRoute::Unreachable)
        }
        Err(error) => Err(SceneNavigationError::Navigation(error).into()),
    }
}

fn plan_navmesh_route(
    mesh: &SceneNavMesh,
    position: DVec3,
    destination: &NpcNavMeshDestination,
) -> Result<PlannedRoute, NavigationRuntimeError> {
    let area_filter = destination.area_filter.as_deref();
    let mut start = position.as_vec3().to_array();
    let mut goal = destination.goal;
    if mesh.is_baked() {
        // Baked polygons carry sampled floor elevations while character bodies
        // are normally centred above the floor (and destinations often store
        // the body-centre height). Snap both endpoints vertically onto the
        // baked surface; authored meshes keep the exact legacy plane contract.
        let Some(snapped_start) = snap_baked_endpoint(mesh, start, area_filter) else {
            return Ok(PlannedRoute::Unreachable);
        };
        let Some(snapped_goal) = snap_baked_endpoint(mesh, goal, area_filter) else {
            return Ok(PlannedRoute::Unreachable);
        };
        start = snapped_start;
        goal = snapped_goal;
    }
    match mesh.waypoints_with_overrides(
        start,
        goal,
        SceneNavMesh::MAX_EXPANDED,
        area_filter,
        &destination.cost_overrides,
    ) {
        Ok(points) => NpcRoute::new(points)
            .map(PlannedRoute::Route)
            .map_err(NavigationRuntimeError::Physics),
        Err(NavigationError::Unreachable | NavigationError::BlockedEndpoint) => {
            Ok(PlannedRoute::Unreachable)
        }
        Err(error) => Err(SceneNavigationError::Navigation(error).into()),
    }
}

/// Projects `point` vertically onto a baked mesh surface.
///
/// The X/Z position must stay over the same walkable polygon (the legacy
/// "endpoint lies on the active polygon" rule); only the sampled floor
/// elevation is substituted. The search is bounded by one effective agent
/// height so a floating or off-mesh endpoint still fails as unreachable.
/// A second sample at the found elevation removes the horizontal drift
/// [`SceneNavMesh::sample_position`] has on tilted ramp polygons.
pub(super) fn snap_baked_endpoint(
    mesh: &SceneNavMesh,
    point: [f32; 3],
    area_filter: Option<&[String]>,
) -> Option<[f32; 3]> {
    let max_distance = mesh.bake_metadata()?.agent_height;
    if !point.iter().all(|value| value.is_finite()) || !max_distance.is_finite() {
        return None;
    }
    let first = mesh.sample_position_filtered(point, max_distance, area_filter)?;
    let second = mesh.sample_position_filtered(
        [point[0], first.position[1] as f32, point[2]],
        max_distance,
        area_filter,
    )?;
    let horizontal = (second.position[0] - f64::from(point[0])).abs() <= 1e-3
        && (second.position[2] - f64::from(point[2])).abs() <= 1e-3;
    horizontal.then_some([point[0], second.position[1] as f32, point[2]])
}

fn grid_route_matches_destination(route: &NpcRoute, destination: &NpcDestination) -> bool {
    let Some(last) = route.waypoints.last() else {
        return false;
    };
    let Ok(goal_cell) = destination.cell(glam::DVec2::from_array(destination.goal)) else {
        return false;
    };
    let Ok(last_cell) = destination.cell(glam::DVec2::new(last[0], last[2])) else {
        return false;
    };
    goal_cell == last_cell
}

fn navmesh_route_matches_destination(
    route: &NpcRoute,
    destination: &NpcNavMeshDestination,
    mesh: &SceneNavMesh,
) -> bool {
    let goal = if mesh.is_baked() {
        let Some(goal) =
            snap_baked_endpoint(mesh, destination.goal, destination.area_filter.as_deref())
        else {
            return false;
        };
        goal
    } else {
        destination.goal
    };
    route.waypoints.last().is_some_and(|last| {
        last.iter()
            .zip(goal)
            .all(|(a, b)| (a - f64::from(b)).abs() <= WAYPOINT_EPSILON)
    })
}

pub(super) fn remaining_waypoint_index(waypoints: &[[f64; 3]], position: DVec3) -> usize {
    if waypoints.is_empty() {
        return 0;
    }
    let (px, pz) = (position.x, position.z);
    let mut nearest: Option<(f64, usize)> = None;
    for (index, waypoint) in waypoints.iter().enumerate() {
        let dx = waypoint[0] - px;
        let dz = waypoint[2] - pz;
        let distance = dx * dx + dz * dz;
        if distance <= WAYPOINT_EPSILON * WAYPOINT_EPSILON
            && nearest.is_none_or(|(best, _)| distance <= best)
        {
            nearest = Some((distance, index));
        }
    }
    if let Some((_, index)) = nearest {
        let mut next = index + 1;
        while next < waypoints.len() {
            let dx = waypoints[next][0] - px;
            let dz = waypoints[next][2] - pz;
            if dx * dx + dz * dz <= WAYPOINT_EPSILON * WAYPOINT_EPSILON {
                next += 1;
            } else {
                break;
            }
        }
        return next.min(waypoints.len());
    }
    let mut best: Option<(f64, usize)> = None;
    for index in 0..waypoints.len().saturating_sub(1) {
        let (ax, az) = (waypoints[index][0], waypoints[index][2]);
        let (bx, bz) = (waypoints[index + 1][0], waypoints[index + 1][2]);
        let (vx, vz) = (bx - ax, bz - az);
        let length_sq = vx * vx + vz * vz;
        let t = if length_sq <= 1e-18 {
            0.0
        } else {
            (((px - ax) * vx + (pz - az) * vz) / length_sq).clamp(0.0, 1.0)
        };
        let qx = ax + t * vx;
        let qz = az + t * vz;
        let distance = (px - qx).powi(2) + (pz - qz).powi(2);
        if best.is_none_or(|(best, _)| distance < best) {
            best = Some((distance, index + 1));
        }
    }
    best.map_or(0, |(_, next)| next.min(waypoints.len()))
}

/// True when the candidate route's tail from the owner's current position still
/// follows the old route's remaining suffix. The candidate was planned from the
/// current position, so equality proves that suffix remains traversable on the
/// rebuilt grid/navmesh.
fn route_suffix_matches(old: &NpcRoute, position: DVec3, candidate: &NpcRoute) -> bool {
    let start_index = remaining_waypoint_index(&old.waypoints, position);
    if start_index >= old.waypoints.len() {
        return true;
    }
    let old_suffix = &old.waypoints[start_index..];
    let matches = |slice: &[[f64; 3]]| {
        old_suffix.len() == slice.len()
            && old_suffix.iter().zip(slice).all(|(a, b)| {
                a.iter()
                    .zip(b)
                    .all(|(x, y)| (x - y).abs() <= WAYPOINT_EPSILON)
            })
    };
    matches(&candidate.waypoints) || candidate.waypoints.get(1..).is_some_and(matches)
}

#[cfg(test)]
mod obstacle_tests;
