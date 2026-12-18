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
//! Limits: one bounded floor grid per distinct [`NpcDestination`] settings key,
//! one polygon `SceneNavMesh`, [`MAX_DYNAMIC_ROUTES`] tracked destinations,
//! `NpcRoute::MAX_WAYPOINTS` cells/waypoints per region and the caller-provided
//! [`SupportQueryBudget`]. Static colliders on dynamic bodies are ignored by the
//! same rules as route preparation.

use super::{
    NavAreaElement, NavBoundsElement, NavGroupElement, NavLinkElement, NavMeshLinkElement,
    NavObstacleElement, NavPolygonElement, NpcDestination, NpcNavMeshDestination, NpcRoute,
    ResolvedGridSettings, SceneNavMesh, SceneNavigationError, SceneNavigationGrid,
    SupportQueryBudget, area, bounds, cached_grid, is_static_box, navmesh,
};
use crate::{CharacterBody, PhysicsError};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use voxy_navigation::NavigationError;
use voxy_navigation::navmesh::NavBounds;
use voxy_scene::{NodeId, ObjectId, SceneChangeToken, SceneGraph, SceneGraphError, SceneId};

/// Maximum active grid + navmesh destinations tracked by one runtime.
pub const MAX_DYNAMIC_ROUTES: usize = 128;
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// Whether a polygon navmesh is in the last published state.
    pub has_navmesh: bool,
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

/// Owns the current bounded navigation snapshot and generated NPC routes.
#[derive(Debug)]
pub struct NavigationRuntime {
    collider_capacity: usize,
    scene: Option<SceneId>,
    fingerprint: Option<NavigationFingerprint>,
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
            scene: None,
            fingerprint: None,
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

    /// Forces the next refresh to rebuild even when the fingerprint is unchanged.
    ///
    /// Previous routes/grids stay available until a refresh succeeds.
    pub fn invalidate(&mut self) {
        self.fingerprint = None;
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
        NavigationRuntimeStatus {
            revision: self.revision,
            last_state: self.last_state,
            refresh_attempts: self.refresh_attempts,
            rejected_refreshes: self.rejected_refreshes,
            route_count: self.routes.len(),
            grid_count: self.grids.len(),
            has_navmesh: self.navmesh.is_some(),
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
        let mut runtime = Self::new();
        let mut staged_budget = *budget;
        let staged = stage_state(
            scene,
            &resolve,
            runtime.collider_capacity,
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
            let valid = if navmesh_route_matches_destination(route, destination) {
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
            runtime.fingerprint = Some(compute_fingerprint(scene, &resolve));
            runtime.last_token = Some(scene.change_token());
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
        if same_scene && self.fingerprint.is_some() && self.last_token == Some(scene.change_token())
        {
            return Ok(self.unchanged_refresh());
        }
        let fingerprint = compute_fingerprint(scene, &resolve);
        if same_scene && self.fingerprint == Some(fingerprint) {
            self.last_token = Some(scene.change_token());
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
    let navmesh = if scene
        .active_components::<NavPolygonElement>()
        .next()
        .is_some()
        || scene
            .active_components::<NavMeshLinkElement>()
            .next()
            .is_some()
        || !navmesh_destinations.is_empty()
    {
        Some(SceneNavMesh::build(scene, resolve)?)
    } else {
        None
    };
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
    match mesh.waypoints_with_overrides(
        position.as_vec3().to_array(),
        destination.goal,
        SceneNavMesh::MAX_EXPANDED,
        destination.area_filter.as_deref(),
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
) -> bool {
    route.waypoints.last().is_some_and(|last| {
        last.iter()
            .zip(destination.goal)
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

#[expect(
    clippy::too_many_lines,
    reason = "one deterministic digest covers geometry, navigation descriptors and resolved links"
)]
fn compute_fingerprint(
    scene: &SceneGraph,
    resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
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
    let mut resolved = Vec::new();
    for (node, link) in scene.active_components::<NavMeshLinkElement>() {
        let from = resolve(&link.from);
        let to = resolve(&link.to);
        let from_active =
            from.is_some_and(|target| scene.active_in_hierarchy(target).unwrap_or(false));
        let to_active = to.is_some_and(|target| scene.active_in_hierarchy(target).unwrap_or(false));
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
    NavigationFingerprint(*hasher.finalize().as_bytes())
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
        .components::<super::NavAgentElement>()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BoxCollider, CharacterPhysics, NpcDestination, NpcNavMeshDestination, NpcRoute,
        player_input,
    };
    use glam::Vec3;
    use std::cell::Cell as TestCell;
    use std::error::Error;
    use voxy_scene::{ComponentRegistry, SceneDocument, Transform};

    type TestResult = Result<(), Box<dyn Error>>;

    fn grid_destination(cells: [usize; 2], goal: [f64; 2]) -> NpcDestination {
        NpcDestination {
            origin: [0.0, 0.0],
            cells,
            cell_size: 1.0,
            floor_y: [-0.1, 0.2],
            max_step_height: 0.02,
            max_slope_tan: 0.6,
            min_clearance: 0.4,
            goal,
            group: None,
            area_filter: None,
            cost_overrides: Default::default(),
        }
    }

    fn grid_scene(width: usize, depth: usize) -> Result<(SceneGraph, NodeId), Box<dyn Error>> {
        let mut scene = SceneGraph::new(16);
        let floor = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(width as f32 / 2.0, -0.25, depth as f32 / 2.0),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [width as f32 / 2.0, 0.25, depth as f32 / 2.0],
            },
        )?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            grid_destination([width, depth], [width as f64 - 0.5, 0.5]),
        )?;
        Ok((scene, owner))
    }

    fn block(scene: &mut SceneGraph, x: f32, z: f32) -> Result<NodeId, Box<dyn Error>> {
        let node = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(x, 1.0, z),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            node,
            BoxCollider {
                half_extents: [0.5, 1.0, 0.5],
            },
        )?;
        Ok(node)
    }

    fn refresh(
        runtime: &mut NavigationRuntime,
        scene: &SceneGraph,
    ) -> Result<NavigationRefresh, NavigationRuntimeError> {
        let mut budget = SupportQueryBudget::new(65_536)?;
        runtime.refresh(scene, |_| None, &mut budget)
    }

    fn points(route: &NpcRoute) -> Vec<[f64; 3]> {
        route.waypoints.clone()
    }

    fn avoids_cell(route: &NpcRoute, min_x: f64, max_x: f64, min_z: f64, max_z: f64) -> bool {
        route.waypoints.iter().all(|point| {
            !(point[0] > min_x && point[0] < max_x && point[2] > min_z && point[2] < max_z)
        })
    }

    fn route_matches(route: &NpcRoute, expected: &[[f64; 3]]) -> bool {
        route.waypoints.len() == expected.len()
            && route
                .waypoints
                .iter()
                .zip(expected)
                .all(|(a, b)| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-5))
    }

    #[test]
    fn static_obstacles_add_remove_move_and_unchanged_content_stays_put() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 3)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        assert_eq!(first.revision, 1);
        assert_eq!(first.recomputed_routes, 1);
        assert_eq!(first.preserved_routes, 0);
        assert_eq!(first.route_count, 1);
        let baseline = points(runtime.route(owner).expect("baseline route"));
        assert_eq!(
            baseline,
            [
                [0.5, 0.0, 0.5],
                [1.5, 0.0, 0.5],
                [2.5, 0.0, 0.5],
                [3.5, 0.0, 0.5],
                [4.5, 0.0, 0.5]
            ]
        );
        assert_eq!(first.apply_to_scene(&mut scene)?, 1);
        assert!(scene.component::<NpcRoute>(owner)?.is_some());

        let unchanged = refresh(&mut runtime, &scene)?;
        assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
        assert_eq!(unchanged.revision, 1);
        assert!(unchanged.route_updates.is_empty());
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(0.6, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        let moved_only = refresh(&mut runtime, &scene)?;
        assert_eq!(moved_only.state, NavigationRefreshState::Unchanged);
        assert_eq!(runtime.revision(), 1);

        let obstacle = block(&mut scene, 2.5, 0.5)?;
        let blocked = refresh(&mut runtime, &scene)?;
        assert_eq!(blocked.state, NavigationRefreshState::Rebuilt);
        assert_eq!(blocked.revision, 2);
        assert_eq!(blocked.recomputed_routes, 1);
        let avoided = runtime.route(owner).expect("blocked route");
        assert_ne!(points(avoided), baseline);
        assert!(avoids_cell(avoided, 2.0, 3.0, 0.0, 1.0));
        assert_eq!(avoided.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
        assert_eq!(blocked.apply_to_scene(&mut scene)?, 1);

        scene.remove_component::<BoxCollider>(obstacle)?;
        let removed = refresh(&mut runtime, &scene)?;
        assert_eq!(removed.revision, 3);
        assert_eq!(
            points(runtime.route(owner).expect("restored route")),
            baseline
        );

        let moving = block(&mut scene, 3.5, 0.5)?;
        let moved = refresh(&mut runtime, &scene)?;
        assert_eq!(moved.revision, 4);
        let avoided = runtime.route(owner).expect("moved obstacle route");
        assert!(avoids_cell(avoided, 3.0, 4.0, 0.0, 1.0));
        assert_eq!(avoided.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
        scene.set_local(
            moving,
            Transform {
                translation: Vec3::new(1.5, 1.0, 0.5),
                ..Default::default()
            },
        )?;
        let moved_again = refresh(&mut runtime, &scene)?;
        assert_eq!(moved_again.revision, 5);
        let avoided = runtime.route(owner).expect("relocated obstacle route");
        assert!(avoids_cell(avoided, 1.0, 2.0, 0.0, 1.0));
        assert_eq!(avoided.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
        assert_eq!(runtime.status().rejected_refreshes, 0);
        Ok(())
    }

    #[test]
    fn route_progress_is_preserved_when_suffix_valid_and_replanned_when_blocked() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 2)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.revision, 1);
        let baseline = points(runtime.route(owner).expect("baseline route"));
        first.apply_to_scene(&mut scene)?;
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(1.55, 0.1, 0.5),
                ..Default::default()
            },
        )?;

        let behind = block(&mut scene, 0.5, 0.5)?;
        let preserved = refresh(&mut runtime, &scene)?;
        assert_eq!(preserved.state, NavigationRefreshState::Rebuilt);
        assert_eq!(preserved.revision, 2);
        assert_eq!(preserved.preserved_routes, 1);
        assert_eq!(preserved.recomputed_routes, 0);
        assert!(preserved.route_updates.is_empty());
        assert_eq!(
            points(runtime.route(owner).expect("preserved route")),
            baseline
        );
        assert_eq!(runtime.status().preserved_routes, 1);
        let _ = behind;

        let ahead = block(&mut scene, 2.5, 0.5)?;
        let recomputed = refresh(&mut runtime, &scene)?;
        assert_eq!(recomputed.revision, 3);
        assert_eq!(recomputed.preserved_routes, 0);
        assert_eq!(recomputed.recomputed_routes, 1);
        assert_eq!(recomputed.route_updates.len(), 1);
        assert_eq!(recomputed.route_updates[0].owner, owner);
        let route = runtime.route(owner).expect("recomputed route");
        assert_ne!(points(route), baseline);
        assert!(avoids_cell(route, 2.0, 3.0, 0.0, 1.0));
        assert!(route.waypoints[0][0] >= 1.0);
        assert_eq!(route.waypoints.last().copied(), Some([4.5, 0.0, 0.5]));
        assert_eq!(recomputed.apply_to_scene(&mut scene)?, 1);
        assert_eq!(
            points(scene.component::<NpcRoute>(owner)?.expect("scene route")),
            points(route)
        );
        let _ = ahead;
        Ok(())
    }

    #[test]
    fn destination_and_region_changes_rebuild_and_invalid_regions_roll_back() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 2)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.revision, 1);
        first.apply_to_scene(&mut scene)?;

        scene.insert_component(owner, grid_destination([5, 2], [4.5, 1.5]))?;
        let goal_changed = refresh(&mut runtime, &scene)?;
        assert_eq!(goal_changed.revision, 2);
        assert_eq!(goal_changed.recomputed_routes, 1);
        assert_eq!(
            runtime
                .route(owner)
                .expect("new goal route")
                .waypoints
                .last(),
            Some(&[4.5, 0.0, 1.5])
        );
        goal_changed.apply_to_scene(&mut scene)?;

        scene.insert_component(owner, grid_destination([4, 2], [3.5, 0.5]))?;
        let resized = refresh(&mut runtime, &scene)?;
        assert_eq!(resized.revision, 3);
        assert_eq!(
            runtime
                .route(owner)
                .expect("resized route")
                .waypoints
                .last(),
            Some(&[3.5, 0.0, 0.5])
        );
        resized.apply_to_scene(&mut scene)?;
        let retained_routes = runtime.routes().clone();
        let retained_fingerprint = runtime.fingerprint();
        let retained_revision = runtime.revision();
        let retained_scene_route = scene.component::<NpcRoute>(owner)?.cloned();

        scene.insert_component(owner, grid_destination([4, 2], [4.5, 0.5]))?;
        let mut budget = SupportQueryBudget::new(65_536)?;
        let outside = runtime.refresh(&scene, |_| None, &mut budget);
        assert!(matches!(
            outside,
            Err(NavigationRuntimeError::Scene(SceneNavigationError::Region))
        ));
        assert_eq!(runtime.routes(), &retained_routes);
        assert_eq!(runtime.fingerprint(), retained_fingerprint);
        assert_eq!(runtime.revision(), retained_revision);
        assert_eq!(
            scene.component::<NpcRoute>(owner)?.cloned(),
            retained_scene_route
        );
        assert_eq!(runtime.status().rejected_refreshes, 1);
        assert!(runtime.status().last_error.is_some());

        scene.insert_component(owner, grid_destination([0, 2], [0.5, 0.5]))?;
        assert!(matches!(
            refresh(&mut runtime, &scene),
            Err(NavigationRuntimeError::Physics(PhysicsError::InvalidMotion))
        ));
        assert_eq!(runtime.routes(), &retained_routes);
        assert_eq!(runtime.revision(), retained_revision);
        assert_eq!(runtime.status().rejected_refreshes, 2);
        Ok(())
    }

    #[test]
    fn budget_exhaustion_and_cancellation_preserve_previous_state_atomically() -> TestResult {
        let (mut scene, owner) = grid_scene(4, 2)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        first.apply_to_scene(&mut scene)?;
        let baseline = points(runtime.route(owner).expect("baseline route"));
        let retained_fingerprint = runtime.fingerprint();

        block(&mut scene, 1.5, 0.5)?;
        let mut tiny = SupportQueryBudget::new(1)?;
        let exhausted = runtime.refresh(&scene, |_| None, &mut tiny);
        assert!(matches!(
            exhausted,
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::Physics(PhysicsError::SweepBudget)
            ))
        ));
        assert_eq!(tiny.remaining(), 1);
        assert_eq!(runtime.revision(), 1);
        assert_eq!(runtime.fingerprint(), retained_fingerprint);
        assert_eq!(
            points(runtime.route(owner).expect("retained route")),
            baseline
        );
        assert_eq!(runtime.status().rejected_refreshes, 1);
        assert!(runtime.status().last_error.is_some());

        let second = refresh(&mut runtime, &scene)?;
        assert_eq!(second.revision, 2);
        second.apply_to_scene(&mut scene)?;
        let updated = points(runtime.route(owner).expect("updated route"));
        assert_ne!(updated, baseline);

        block(&mut scene, 2.5, 0.5)?;
        let mut budget = SupportQueryBudget::new(65_536)?;
        let cancelled = runtime.refresh_cancellable(&scene, |_| None, &mut budget, || true);
        assert!(matches!(cancelled, Err(NavigationRuntimeError::Cancelled)));
        assert_eq!(runtime.revision(), 2);
        assert_eq!(
            points(runtime.route(owner).expect("retained after cancel")),
            updated
        );
        assert_eq!(runtime.status().rejected_refreshes, 2);

        let calls = TestCell::new(0_usize);
        let mut mid_budget = SupportQueryBudget::new(65_536)?;
        let remaining_before = mid_budget.remaining();
        let mid = runtime.refresh_cancellable(
            &scene,
            |_| None,
            &mut mid_budget,
            || {
                let call = calls.get();
                calls.set(call + 1);
                call >= 3
            },
        );
        assert!(matches!(mid, Err(NavigationRuntimeError::Cancelled)));
        assert_eq!(mid_budget.remaining(), remaining_before);
        assert_eq!(runtime.revision(), 2);
        assert_eq!(
            points(runtime.route(owner).expect("retained after mid cancel")),
            updated
        );
        assert_eq!(runtime.status().rejected_refreshes, 3);

        let final_refresh = refresh(&mut runtime, &scene)?;
        assert_eq!(final_refresh.revision, 3);
        assert_eq!(final_refresh.recomputed_routes, 1);
        assert_eq!(runtime.status().rejected_refreshes, 3);
        assert!(runtime.status().last_error.is_none());
        Ok(())
    }

    #[test]
    fn refresh_results_are_deterministic_for_the_same_scene() -> TestResult {
        let (mut scene, owner) = grid_scene(4, 2)?;
        block(&mut scene, 1.5, 0.5)?;
        let mut first = NavigationRuntime::new();
        let mut second = NavigationRuntime::new();
        let [first_refresh, second_refresh] = {
            let first_refresh = refresh(&mut first, &scene)?;
            let second_refresh = refresh(&mut second, &scene)?;
            [first_refresh, second_refresh]
        };
        assert_eq!(first_refresh, second_refresh);
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.routes(), second.routes());
        assert_eq!(first.status(), second.status());
        assert_eq!(first.revision(), 1);
        assert_eq!(second.revision(), 1);
        assert!(first_refresh.apply_to_scene(&mut scene)? >= 1);
        let unchanged = refresh(&mut first, &scene)?;
        assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
        assert_eq!(unchanged.revision, 1);
        assert_eq!(
            points(first.route(owner).expect("route")),
            points(second.route(owner).expect("route"))
        );
        first.invalidate();
        let invalidated = refresh(&mut first, &scene)?;
        assert_eq!(invalidated.state, NavigationRefreshState::Rebuilt);
        assert_eq!(invalidated.revision, 2);
        assert_eq!(invalidated.route_count, 1);
        assert_eq!(
            points(first.route(owner).expect("route")),
            points(second.route(owner).expect("route"))
        );
        Ok(())
    }

    fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> NavPolygonElement {
        NavPolygonElement {
            vertices: vec![[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers link add/move/remove plus polygon portal and broken-route transitions"
    )]
    #[test]
    fn navmesh_polygon_and_link_edits_rebuild_and_drop_broken_routes() -> TestResult {
        let mut scene = SceneGraph::new(16);
        let polygon_a = scene.spawn(None, Transform::default())?;
        scene.insert_component(polygon_a, quad(0.0, 1.0, 0.0, 1.0, 0.1))?;
        let polygon_b = scene.spawn(None, Transform::default())?;
        scene.insert_component(polygon_b, quad(2.0, 3.0, 0.0, 1.0, 0.1))?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.1, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "polygon-a" => Some(polygon_a),
            "polygon-b" => Some(polygon_b),
            _ => None,
        };
        let mut runtime = NavigationRuntime::new();
        let mut budget = SupportQueryBudget::new(65_536)?;

        let unreachable = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(unreachable.revision, 1);
        assert_eq!(unreachable.unreachable_routes, 1);
        assert_eq!(unreachable.route_count, 0);
        assert!(runtime.status().has_navmesh);

        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavMeshLinkElement {
                from: ObjectId("polygon-a".into()),
                to: ObjectId("polygon-b".into()),
                midpoint: [1.5, 0.1, 0.5],
                cost: 1.0,
                bidirectional: true,
            },
        )?;
        let linked = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(linked.revision, 2);
        assert_eq!(linked.route_count, 1);
        assert_eq!(linked.recomputed_routes, 1);
        assert_eq!(linked.route_updates.len(), 1);
        assert_eq!(linked.route_updates[0].owner, owner);
        assert!(route_matches(
            runtime.route(owner).expect("linked route"),
            &[[0.5, 0.1, 0.5], [1.5, 0.1, 0.5], [2.5, 0.1, 0.5]]
        ));
        assert_eq!(linked.apply_to_scene(&mut scene)?, 1);

        scene.insert_component(
            link,
            NavMeshLinkElement {
                from: ObjectId("polygon-a".into()),
                to: ObjectId("polygon-b".into()),
                midpoint: [1.5, 0.1, 0.8],
                cost: 1.0,
                bidirectional: true,
            },
        )?;
        let moved_link = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(moved_link.revision, 3);
        assert_eq!(moved_link.recomputed_routes, 1);
        let route = runtime.route(owner).expect("moved-link route");
        assert!(route_matches(
            route,
            &[[0.5, 0.1, 0.5], [1.5, 0.1, 0.8], [2.5, 0.1, 0.5]]
        ));
        moved_link.apply_to_scene(&mut scene)?;

        scene.remove_component::<NavMeshLinkElement>(link)?;
        scene.insert_component(polygon_b, quad(1.0, 3.0, 0.0, 1.0, 0.1))?;
        let moved_polygon = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(moved_polygon.revision, 4);
        assert_eq!(moved_polygon.recomputed_routes, 1);
        assert!(route_matches(
            runtime.route(owner).expect("portal route"),
            &[[0.5, 0.1, 0.5], [1.0, 0.1, 0.5], [2.5, 0.1, 0.5]]
        ));
        moved_polygon.apply_to_scene(&mut scene)?;

        scene.remove_component::<NavPolygonElement>(polygon_b)?;
        let broken = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(broken.revision, 5);
        assert_eq!(broken.unreachable_routes, 1);
        assert_eq!(broken.removed_routes, 1);
        assert_eq!(broken.route_count, 0);
        assert_eq!(broken.route_updates.len(), 1);
        assert_eq!(broken.route_updates[0].owner, owner);
        assert!(broken.route_updates[0].route.is_none());
        assert_eq!(broken.apply_to_scene(&mut scene)?, 1);
        assert!(scene.component::<NpcRoute>(owner)?.is_none());
        Ok(())
    }

    fn checkpoint_scene() -> Result<(ComponentRegistry, voxy_scene::LoadedScene), Box<dyn Error>> {
        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry)?;
        let document = SceneDocument::from_json(
            r#"{"version":1,"objects":[
              {"id":"body","parent":null,"name":"body","active":true,"translation":[0.5,0.1,0.5],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{
                "game.character.v1":{"half_extents":[0.1,0.1,0.1],"speed":2.0,"gravity":-9.8,"jump_speed":3.0},
                "game.npc-destination.v1":{"origin":[0,0],"cells":[5,1],"cell_size":1.0,"floor_y":[-0.1,0.2],"max_step_height":0.02,"max_slope_tan":0.6,"min_clearance":0.4,"goal":[4.5,0.5]}
              }},
              {"id":"floor","parent":null,"name":"floor","active":true,"translation":[2.5,-0.25,0.5],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{
                "game.box.v1":{"half_extents":[2.5,0.25,0.5]}
              }}
            ]}"#,
        )?;
        let scene = document.load(&registry, 16)?;
        Ok((registry, scene))
    }

    #[test]
    fn from_scene_rejects_stale_adopted_routes_and_refresh_removes_them() -> TestResult {
        let (mut scene, owner) = grid_scene(4, 1)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        first.apply_to_scene(&mut scene)?;
        assert!(scene.component::<NpcRoute>(owner)?.is_some());
        let _ = block(&mut scene, 1.5, 0.5)?;
        let mut budget = SupportQueryBudget::new(65_536)?;
        let mut adopted = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
        assert_eq!(adopted.route_count(), 1);
        assert!(adopted.fingerprint().is_none());
        let refresh = adopted.refresh(&scene, |_| None, &mut budget)?;
        assert_eq!(refresh.revision, 1);
        assert_eq!(refresh.unreachable_routes, 1);
        assert_eq!(refresh.removed_routes, 1);
        assert_eq!(refresh.route_updates.len(), 1);
        assert_eq!(refresh.route_updates[0].owner, owner);
        assert!(refresh.route_updates[0].route.is_none());
        assert_eq!(refresh.apply_to_scene(&mut scene)?, 1);
        assert!(scene.component::<NpcRoute>(owner)?.is_none());
        Ok(())
    }

    #[test]
    fn from_scene_stale_goal_mismatch_at_old_route_end_replans() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 1)?;
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(2.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(owner, NpcRoute::new(vec![[2.5, 0.0, 0.5]])?)?;
        let mut budget = SupportQueryBudget::new(65_536)?;
        let mut runtime = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
        assert_eq!(runtime.route_count(), 1);
        assert!(runtime.fingerprint().is_none());
        let refresh = runtime.refresh(&scene, |_| None, &mut budget)?;
        assert_eq!(refresh.state, NavigationRefreshState::Rebuilt);
        assert_eq!(refresh.preserved_routes, 0);
        assert_eq!(refresh.recomputed_routes, 1);
        assert_eq!(refresh.removed_routes, 0);
        assert_eq!(refresh.route_updates.len(), 1);
        assert_eq!(refresh.route_updates[0].owner, owner);
        assert!(route_matches(
            runtime.route(owner).expect("replanned route"),
            &[[2.5, 0.0, 0.5], [3.5, 0.0, 0.5], [4.5, 0.0, 0.5]]
        ));
        assert_eq!(refresh.apply_to_scene(&mut scene)?, 1);
        assert!(route_matches(
            scene.component::<NpcRoute>(owner)?.expect("scene route"),
            &[[2.5, 0.0, 0.5], [3.5, 0.0, 0.5], [4.5, 0.0, 0.5]]
        ));
        Ok(())
    }

    #[test]
    fn from_scene_unvalidated_route_is_never_preserved_at_old_end() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 1)?;
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(4.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            NpcRoute::new(vec![
                [0.5, 0.0, 0.5],
                [1.5, 0.0, 0.5],
                [2.5, 0.0, 0.5],
                [3.5, 0.0, 0.5],
                [4.5, 0.0, 0.5],
            ])?,
        )?;
        let _ = block(&mut scene, 4.5, 0.5)?;
        let mut budget = SupportQueryBudget::new(65_536)?;
        let mut runtime = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
        assert_eq!(runtime.route_count(), 1);
        assert!(runtime.fingerprint().is_none());
        let refresh = runtime.refresh(&scene, |_| None, &mut budget)?;
        assert_eq!(refresh.preserved_routes, 0);
        assert_eq!(refresh.unreachable_routes, 1);
        assert_eq!(refresh.removed_routes, 1);
        assert_eq!(refresh.route_updates.len(), 1);
        assert!(refresh.route_updates[0].route.is_none());
        assert_eq!(runtime.route_count(), 0);
        Ok(())
    }

    #[test]
    fn from_scene_owner_outside_region_is_invalid_adoption_not_error() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 1)?;
        scene.set_local(
            owner,
            Transform {
                translation: Vec3::new(5.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(owner, NpcRoute::new(vec![[4.5, 0.0, 0.5]])?)?;
        let mut budget = SupportQueryBudget::new(65_536)?;
        let mut runtime = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
        assert_eq!(runtime.route_count(), 1);
        assert!(runtime.fingerprint().is_none());
        let refresh = runtime.refresh(&scene, |_| None, &mut budget)?;
        assert_eq!(refresh.state, NavigationRefreshState::Rebuilt);
        assert_eq!(refresh.preserved_routes, 0);
        assert_eq!(refresh.unreachable_routes, 1);
        assert_eq!(refresh.removed_routes, 1);
        assert_eq!(refresh.route_updates.len(), 1);
        assert_eq!(refresh.route_updates[0].owner, owner);
        assert!(refresh.route_updates[0].route.is_none());
        assert_eq!(refresh.apply_to_scene(&mut scene)?, 1);
        assert!(scene.component::<NpcRoute>(owner)?.is_none());
        assert_eq!(runtime.status().rejected_refreshes, 0);
        Ok(())
    }

    #[test]
    fn checkpoint_restore_reconstructs_runtime_and_continues_route_progress() -> TestResult {
        let (registry, mut original) = checkpoint_scene()?;
        let owner_id = ObjectId("body".into());
        let owner = original.resolve(&owner_id).expect("original owner");
        let mut runtime = NavigationRuntime::new();
        let mut budget = SupportQueryBudget::new(65_536)?;
        let initial = runtime.refresh(&original.graph, |id| original.resolve(id), &mut budget)?;
        assert_eq!(initial.revision, 1);
        assert_eq!(initial.apply_to_scene(&mut original.graph)?, 1);
        let baseline = points(runtime.route(owner).expect("initial route"));
        let mut physics = CharacterPhysics::new(&original.graph, 2, 8).with_depenetration(true);
        let mut input = player_input()?;
        for _ in 0..20 {
            physics.fixed_step(&mut original.graph, &mut input, 1.0 / 60.0)?;
        }
        let progressed = original.graph.local(owner)?.translation;
        assert!(
            progressed.x > 0.75,
            "NPC should have progressed from the start"
        );
        let saved = physics.checkpoint(&original.graph, |node| original.identity(node).cloned())?;
        let encoded = saved.to_json(1_000_000)?;
        let decoded = crate::CharacterPhysicsCheckpoint::from_json(&encoded, 1_000_000, 2)?;

        let document = original.capture(&registry)?;
        let mut resumed = document.load(&registry, 16)?;
        let restored_owner = resumed.resolve(&owner_id).expect("restored owner");
        assert!(
            resumed
                .graph
                .component::<NpcRoute>(restored_owner)?
                .is_some()
        );
        let mut restored_runtime =
            NavigationRuntime::from_scene(&resumed.graph, |id| resumed.resolve(id), &mut budget)?;
        assert_eq!(
            points(
                restored_runtime
                    .route(restored_owner)
                    .expect("adopted route")
            ),
            baseline
        );
        let unchanged =
            restored_runtime.refresh(&resumed.graph, |id| resumed.resolve(id), &mut budget)?;
        assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
        assert_eq!(unchanged.revision, 0);
        assert!(unchanged.route_updates.is_empty());
        let mut restored_physics =
            CharacterPhysics::new(&resumed.graph, 2, 8).with_depenetration(true);
        restored_physics.restore_checkpoint(&resumed.graph, &decoded, |id| resumed.resolve(id))?;

        let _ = block(&mut original.graph, 0.5, 0.5)?;
        let _ = block(&mut resumed.graph, 0.5, 0.5)?;
        let original_refresh =
            runtime.refresh(&original.graph, |id| original.resolve(id), &mut budget)?;
        let restored_refresh =
            restored_runtime.refresh(&resumed.graph, |id| resumed.resolve(id), &mut budget)?;
        assert_eq!(original_refresh.preserved_routes, 1);
        assert_eq!(restored_refresh.preserved_routes, 1);
        assert!(original_refresh.route_updates.is_empty());
        assert!(restored_refresh.route_updates.is_empty());
        assert_eq!(original_refresh.apply_to_scene(&mut original.graph)?, 0);
        assert_eq!(restored_refresh.apply_to_scene(&mut resumed.graph)?, 0);
        assert_eq!(
            points(
                restored_runtime
                    .route(restored_owner)
                    .expect("preserved restored route")
            ),
            baseline
        );
        for _ in 0..20 {
            physics.fixed_step(&mut original.graph, &mut input, 1.0 / 60.0)?;
            restored_physics.fixed_step(&mut resumed.graph, &mut input, 1.0 / 60.0)?;
        }
        let original_position = original.graph.local(owner)?.translation;
        let restored_position = resumed.graph.local(restored_owner)?.translation;
        assert!(
            (original_position - restored_position).length() < 1e-5,
            "restored route progress must match the uninterrupted tick stream"
        );
        assert!(restored_position.x > progressed.x);
        assert_eq!(restored_runtime.revision(), 1);
        assert_eq!(runtime.revision(), 2);
        Ok(())
    }

    #[test]
    fn group_parameter_change_changes_fingerprint_and_replans_dynamic_routes() -> TestResult {
        let mut scene = SceneGraph::new(16);
        let floor = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(1.5, -0.25, 1.0),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            floor,
            BoxCollider {
                half_extents: [1.5, 0.25, 1.0],
            },
        )?;
        let ceiling = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(1.5, 1.0, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            ceiling,
            BoxCollider {
                half_extents: [0.5, 0.5, 0.5],
            },
        )?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.1, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        let group_node = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            group_node,
            NavGroupElement {
                name: "low".into(),
                height: 0.4,
                max_climb_height: 0.02,
                max_slope_degrees: 30.0,
                radius: 0.0,
                ..NavGroupElement::default()
            },
        )?;
        let mut destination = grid_destination([3, 2], [2.5, 0.5]);
        destination.group = Some("low".into());
        scene.insert_component(owner, destination)?;

        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        assert_eq!(first.recomputed_routes, 1);
        let baseline = points(runtime.route(owner).expect("baseline grouped route"));
        assert!(baseline.contains(&[1.5, 0.0, 0.5]));
        let first_fingerprint = runtime.fingerprint().expect("fingerprint");

        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .height = 1.0;
        let replanned_refresh = refresh(&mut runtime, &scene)?;
        assert_eq!(replanned_refresh.state, NavigationRefreshState::Rebuilt);
        assert_eq!(replanned_refresh.revision, 2);
        assert_eq!(replanned_refresh.recomputed_routes, 1);
        let replanned = points(runtime.route(owner).expect("replanned grouped route"));
        assert_ne!(replanned, baseline);
        assert!(!replanned.contains(&[1.5, 0.0, 0.5]));
        assert_ne!(runtime.fingerprint(), Some(first_fingerprint));

        let mut fresh = NavigationRuntime::new();
        let _ = refresh(&mut fresh, &scene)?;
        assert_eq!(fresh.fingerprint(), runtime.fingerprint());

        scene
            .component_mut::<NavGroupElement>(group_node)?
            .expect("group")
            .height = 0.4;
        let restored_refresh = refresh(&mut runtime, &scene)?;
        assert_eq!(restored_refresh.recomputed_routes, 1);
        assert_eq!(
            points(runtime.route(owner).expect("restored grouped route")),
            baseline
        );
        assert_eq!(restored_refresh.apply_to_scene(&mut scene)?, 1);
        assert_eq!(runtime.fingerprint(), Some(first_fingerprint));
        Ok(())
    }

    #[test]
    fn unknown_group_reference_is_rejected_and_retains_previous_state() -> TestResult {
        let (mut scene, owner) = grid_scene(2, 1)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        let fingerprint = runtime.fingerprint();
        let baseline = points(runtime.route(owner).expect("baseline"));
        scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .group = Some("ghost".into());
        let mut budget = SupportQueryBudget::new(65_536)?;
        assert!(matches!(
            runtime.refresh(&scene, |_| None, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::UnknownNavGroup
            ))
        ));
        assert_eq!(runtime.fingerprint(), fingerprint);
        assert_eq!(points(runtime.route(owner).expect("retained")), baseline);
        assert!(matches!(
            NavigationRuntime::from_scene(&scene, |_| None, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::UnknownNavGroup
            ))
        ));
        Ok(())
    }

    #[test]
    fn destination_group_assignment_changes_fingerprint() -> TestResult {
        let (mut scene, owner) = grid_scene(2, 1)?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        let ungrouped_fingerprint = runtime.fingerprint();

        let group_node = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            group_node,
            NavGroupElement {
                name: "guard".into(),
                height: 0.4,
                max_climb_height: 0.02,
                max_slope_degrees: 45.0,
                radius: 0.0,
                ..NavGroupElement::default()
            },
        )?;
        let with_group_component = refresh(&mut runtime, &scene)?;
        assert_eq!(with_group_component.state, NavigationRefreshState::Rebuilt);
        let group_component_fingerprint = runtime.fingerprint();
        assert_ne!(group_component_fingerprint, ungrouped_fingerprint);

        scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .group = Some("guard".into());
        let assigned = refresh(&mut runtime, &scene)?;
        assert_eq!(assigned.state, NavigationRefreshState::Rebuilt);
        assert_eq!(assigned.revision, 3);
        assert_eq!(assigned.recomputed_routes, 1);
        assert_ne!(runtime.fingerprint(), group_component_fingerprint);
        Ok(())
    }

    #[test]
    fn navmesh_bounds_edit_changes_fingerprint_and_rejects_out_of_bounds_destination() -> TestResult
    {
        let mut scene = SceneGraph::new(16);
        let polygon_a = scene.spawn(None, Transform::default())?;
        scene.insert_component(polygon_a, quad(0.0, 1.0, 0.0, 1.0, 0.0))?;
        let polygon_b = scene.spawn(None, Transform::default())?;
        scene.insert_component(polygon_b, quad(1.0, 2.0, 0.0, 1.0, 0.0))?;
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.0, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [1.5, 0.0, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )?;
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "polygon-a" => Some(polygon_a),
            "polygon-b" => Some(polygon_b),
            _ => None,
        };
        let mut runtime = NavigationRuntime::new();
        let mut budget = SupportQueryBudget::new(65_536)?;
        let baseline = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(baseline.recomputed_routes, 1);
        let first_fingerprint = runtime.fingerprint().expect("fingerprint");
        let first_route = points(runtime.route(owner).expect("baseline route"));

        let bounds = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            bounds,
            NavBoundsElement {
                min: [0.0, -1.0, 0.0],
                max: [1.5, 1.0, 1.0],
            },
        )?;
        let bounded = runtime.refresh(&scene, resolve, &mut budget)?;
        assert_eq!(bounded.state, NavigationRefreshState::Rebuilt);
        assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
        assert_eq!(
            points(runtime.route(owner).expect("bounded route")),
            first_route
        );
        let bounded_fingerprint = runtime.fingerprint();

        scene
            .component_mut::<NavBoundsElement>(bounds)?
            .expect("bounds")
            .max[0] = 1.2;
        assert!(matches!(
            runtime.refresh(&scene, resolve, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::OutOfBoundsNavDestination
            ))
        ));
        assert_eq!(runtime.fingerprint(), bounded_fingerprint);
        assert_eq!(
            points(runtime.route(owner).expect("retained route")),
            first_route
        );
        Ok(())
    }

    #[test]
    fn grid_area_cost_change_changes_fingerprint_and_replans_detour() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 3)?;
        let area = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            area,
            NavAreaElement {
                name: "mud".into(),
                cost: 1.0,
                min: [2.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        assert_eq!(first.recomputed_routes, 1);
        let baseline = points(runtime.route(owner).expect("baseline route"));
        assert!(baseline.contains(&[2.5, 0.0, 0.5]));
        let first_fingerprint = runtime.fingerprint().expect("fingerprint");

        scene
            .component_mut::<NavAreaElement>(area)?
            .expect("area")
            .cost = 50.0;
        let replanned = refresh(&mut runtime, &scene)?;
        assert_eq!(replanned.state, NavigationRefreshState::Rebuilt);
        assert_eq!(replanned.revision, 2);
        assert_eq!(replanned.recomputed_routes, 1);
        assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
        let updated = points(runtime.route(owner).expect("replanned route"));
        assert_ne!(updated, baseline);
        assert!(
            !updated
                .iter()
                .any(|point| point[0] == 2.5 && point[2] == 0.5)
        );
        assert_eq!(updated.last().copied(), Some([4.5, 0.0, 0.5]));
        let updated_fingerprint = runtime.fingerprint();

        scene
            .component_mut::<NavAreaElement>(area)?
            .expect("area")
            .cost = 0.0;
        let mut budget = SupportQueryBudget::new(65_536)?;
        assert!(matches!(
            runtime.refresh(&scene, |_| None, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::AuthoredNavArea
            ))
        ));
        assert_eq!(runtime.fingerprint(), updated_fingerprint);
        assert_eq!(runtime.revision(), 2);
        assert_eq!(
            points(runtime.route(owner).expect("retained route")),
            updated
        );
        assert_eq!(runtime.status().rejected_refreshes, 1);
        assert!(runtime.status().last_error.is_some());
        Ok(())
    }

    #[test]
    fn grid_area_filter_change_changes_fingerprint_and_unknown_filter_keeps_state() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 3)?;
        let safe = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            safe,
            NavAreaElement {
                name: "safe".into(),
                cost: 1.0,
                min: [0.0, -1.0, 0.0],
                max: [5.0, 1.0, 3.0],
            },
        )?;
        let hazard = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            hazard,
            NavAreaElement {
                name: "hazard".into(),
                cost: 1.0,
                min: [2.0, -1.0, 0.0],
                max: [3.0, 1.0, 1.0],
            },
        )?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        let direct = points(runtime.route(owner).expect("direct route"));
        assert!(direct.contains(&[2.5, 0.0, 0.5]));
        let first_fingerprint = runtime.fingerprint().expect("fingerprint");

        scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .area_filter = Some(vec!["safe".into()]);
        let filtered = refresh(&mut runtime, &scene)?;
        assert_eq!(filtered.state, NavigationRefreshState::Rebuilt);
        assert_eq!(filtered.revision, 2);
        assert_eq!(filtered.recomputed_routes, 1);
        assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
        let detoured = points(runtime.route(owner).expect("filtered route"));
        assert!(
            !detoured
                .iter()
                .any(|point| point[0] == 2.5 && point[2] == 0.5)
        );
        let retained_fingerprint = runtime.fingerprint();

        scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .area_filter = Some(vec!["ghost".into()]);
        let mut budget = SupportQueryBudget::new(65_536)?;
        assert!(matches!(
            runtime.refresh(&scene, |_| None, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::UnknownNavArea
            ))
        ));
        assert_eq!(runtime.fingerprint(), retained_fingerprint);
        assert_eq!(runtime.revision(), 2);
        assert_eq!(
            points(runtime.route(owner).expect("retained route")),
            detoured
        );
        assert_eq!(runtime.status().rejected_refreshes, 1);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers polygon area costs, filter switches and rejected excluded goals in one scene"
    )]
    #[test]
    fn navmesh_area_cost_and_filter_changes_replan_and_reject_excluded_goal() -> TestResult {
        let mut scene = SceneGraph::new(32);
        for (x0, x1, z0, z1) in [
            (0.0, 1.0, 0.0, 1.0),
            (1.0, 2.0, 0.0, 1.0),
            (2.0, 3.0, 0.0, 1.0),
            (0.0, 1.0, 1.0, 2.0),
            (1.0, 2.0, 1.0, 2.0),
            (2.0, 3.0, 1.0, 2.0),
        ] {
            let polygon = scene.spawn(None, Transform::default())?;
            scene.insert_component(polygon, quad(x0, x1, z0, z1, 0.0))?;
        }
        let owner = scene.spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.0, 0.5),
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                ..Default::default()
            },
        )?;
        scene.insert_component(
            owner,
            NpcNavMeshDestination {
                goal: [2.5, 0.0, 0.5],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )?;
        let hazard = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            hazard,
            NavAreaElement {
                name: "hazard".into(),
                cost: 1.0,
                min: [1.0, -1.0, 0.0],
                max: [2.0, 1.0, 1.0],
            },
        )?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        assert_eq!(first.recomputed_routes, 1);
        let direct = points(runtime.route(owner).expect("direct route"));
        assert_eq!(direct.len(), 4);
        let first_fingerprint = runtime.fingerprint().expect("fingerprint");

        scene
            .component_mut::<NavAreaElement>(hazard)?
            .expect("area")
            .cost = 50.0;
        let replanned = refresh(&mut runtime, &scene)?;
        assert_eq!(replanned.state, NavigationRefreshState::Rebuilt);
        assert_eq!(replanned.revision, 2);
        assert_eq!(replanned.recomputed_routes, 1);
        assert_ne!(runtime.fingerprint(), Some(first_fingerprint));
        let detour = points(runtime.route(owner).expect("detour route"));
        assert_eq!(detour.len(), 6);
        assert!(detour.contains(&[0.5, 0.0, 1.0]));
        assert!(!detour.contains(&[1.5, 0.0, 0.5]));
        let detour_fingerprint = runtime.fingerprint();

        let safe = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            safe,
            NavAreaElement {
                name: "safe".into(),
                cost: 1.0,
                min: [0.0, -1.0, 0.0],
                max: [3.0, 1.0, 2.0],
            },
        )?;
        scene
            .component_mut::<NpcNavMeshDestination>(owner)?
            .expect("destination")
            .area_filter = Some(vec!["safe".into()]);
        let filtered = refresh(&mut runtime, &scene)?;
        assert_eq!(filtered.state, NavigationRefreshState::Rebuilt);
        assert_eq!(filtered.revision, 3);
        assert_eq!(filtered.recomputed_routes, 1);
        assert_ne!(runtime.fingerprint(), detour_fingerprint);
        let filtered_route = points(runtime.route(owner).expect("filtered route"));
        assert_eq!(filtered_route.len(), 6);
        assert!(!filtered_route.contains(&[1.5, 0.0, 0.5]));
        let filtered_fingerprint = runtime.fingerprint();

        scene
            .component_mut::<NpcNavMeshDestination>(owner)?
            .expect("destination")
            .area_filter = Some(vec!["ghost".into()]);
        let mut budget = SupportQueryBudget::new(65_536)?;
        assert!(matches!(
            runtime.refresh(&scene, |_| None, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::UnknownNavArea
            ))
        ));
        assert_eq!(runtime.fingerprint(), filtered_fingerprint);
        assert_eq!(
            points(runtime.route(owner).expect("retained route")),
            filtered_route
        );

        scene
            .component_mut::<NpcNavMeshDestination>(owner)?
            .expect("destination")
            .goal = [1.5, 0.0, 0.5];
        scene
            .component_mut::<NpcNavMeshDestination>(owner)?
            .expect("destination")
            .area_filter = Some(vec!["safe".into()]);
        assert!(matches!(
            runtime.refresh(&scene, |_| None, &mut budget),
            Err(NavigationRuntimeError::Scene(
                SceneNavigationError::ExcludedNavDestination
            ))
        ));
        assert_eq!(runtime.fingerprint(), filtered_fingerprint);
        assert_eq!(
            points(runtime.route(owner).expect("retained route")),
            filtered_route
        );
        Ok(())
    }

    #[test]
    fn agent_movement_parameters_do_not_change_fingerprint_or_replan() -> TestResult {
        let (mut scene, owner) = grid_scene(4, 1)?;
        scene.insert_component(owner, crate::navigation::NavAgentElement::default())?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        let fingerprint = runtime.fingerprint().expect("fingerprint");
        let route = points(runtime.route(owner).expect("route"));
        let revision = runtime.revision();

        let agent = scene
            .component_mut::<crate::navigation::NavAgentElement>(owner)?
            .expect("agent");
        agent.speed = 12.0;
        agent.acceleration = 32.0;
        agent.angular_speed = 720.0;
        agent.stopping_distance = 2.5;
        agent.avoidance_priority = 3;
        agent.avoidance_radius = 1.5;
        agent.avoidance_mode = crate::navigation::NavAvoidanceMode::VelocityObstacle;
        agent.avoidance_time_horizon = 7.5;
        agent.avoidance_strength = 0.35;
        agent.neighbor_distance = 12.0;
        let second = refresh(&mut runtime, &scene)?;
        assert_eq!(second.state, NavigationRefreshState::Unchanged);
        assert_eq!(runtime.fingerprint(), Some(fingerprint));
        assert_eq!(runtime.revision(), revision);
        assert_eq!(points(runtime.route(owner).expect("route")), route);
        Ok(())
    }

    #[test]
    fn auto_repath_false_freezes_route_and_cursor_until_reenabled() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 3)?;
        scene.insert_component(
            owner,
            crate::navigation::NavAgentElement {
                auto_repath: false,
                ..Default::default()
            },
        )?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        assert_eq!(first.recomputed_routes, 1, "initial route is still created");
        let baseline = points(runtime.route(owner).expect("initial route"));
        assert_eq!(first.apply_to_scene(&mut scene)?, 1);
        let baseline_fingerprint = runtime.fingerprint().expect("fingerprint");

        let obstacle = block(&mut scene, 2.5, 0.5)?;
        let blocked = refresh(&mut runtime, &scene)?;
        assert_eq!(blocked.state, NavigationRefreshState::Rebuilt);
        assert_eq!(blocked.revision, 2);
        assert_ne!(runtime.fingerprint(), Some(baseline_fingerprint));
        assert_eq!(blocked.frozen_routes, 1);
        assert_eq!(blocked.preserved_routes, 1);
        assert_eq!(blocked.recomputed_routes, 0);
        assert_eq!(blocked.unreachable_routes, 0);
        assert!(blocked.route_updates.is_empty());
        assert_eq!(
            points(runtime.route(owner).expect("frozen route")),
            baseline
        );
        assert_eq!(blocked.apply_to_scene(&mut scene)?, 0);

        scene.set_local(
            obstacle,
            Transform {
                translation: Vec3::new(1.5, 1.0, 0.5),
                ..Default::default()
            },
        )?;
        let moved = refresh(&mut runtime, &scene)?;
        assert_eq!(moved.revision, 3);
        assert_eq!(moved.frozen_routes, 1);
        assert_eq!(moved.recomputed_routes, 0);
        assert_eq!(
            points(runtime.route(owner).expect("still frozen route")),
            baseline
        );
        assert_eq!(runtime.status().frozen_routes, 1);

        scene
            .component_mut::<crate::navigation::NavAgentElement>(owner)?
            .expect("agent")
            .auto_repath = true;
        let enabled = refresh(&mut runtime, &scene)?;
        assert_eq!(enabled.state, NavigationRefreshState::Rebuilt);
        assert_eq!(enabled.revision, 4);
        assert_eq!(enabled.frozen_routes, 0);
        assert_eq!(enabled.recomputed_routes, 1);
        assert_eq!(enabled.route_updates.len(), 1);
        assert_ne!(
            points(runtime.route(owner).expect("replanned route")),
            baseline
        );
        assert_eq!(runtime.status().frozen_routes, 0);
        Ok(())
    }

    #[test]
    fn from_scene_adopts_destination_matching_frozen_route_after_obstacle_change() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 3)?;
        scene.insert_component(
            owner,
            crate::navigation::NavAgentElement {
                auto_repath: false,
                ..Default::default()
            },
        )?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.apply_to_scene(&mut scene)?, 1);
        let baseline = points(runtime.route(owner).expect("baseline route"));
        let _ = block(&mut scene, 2.5, 0.5)?;

        let mut budget = SupportQueryBudget::new(65_536)?;
        let mut adopted = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
        assert_eq!(adopted.route_count(), 1);
        assert!(
            adopted.fingerprint().is_some(),
            "a frozen destination-matching adoption is complete"
        );
        assert_eq!(
            points(adopted.route(owner).expect("adopted route")),
            baseline
        );
        let unchanged = adopted.refresh(&scene, |_| None, &mut budget)?;
        assert_eq!(unchanged.state, NavigationRefreshState::Unchanged);
        assert_eq!(points(adopted.route(owner).expect("kept route")), baseline);

        scene
            .component_mut::<crate::navigation::NavAgentElement>(owner)?
            .expect("agent")
            .auto_repath = true;
        let mut ungated = NavigationRuntime::from_scene(&scene, |_| None, &mut budget)?;
        assert!(ungated.fingerprint().is_none());
        let replanned = ungated.refresh(&scene, |_| None, &mut budget)?;
        assert_eq!(replanned.recomputed_routes, 1);
        assert_ne!(
            points(ungated.route(owner).expect("replanned route")),
            baseline
        );
        Ok(())
    }

    #[test]
    fn auto_repath_false_still_replans_an_explicit_destination_change() -> TestResult {
        let (mut scene, owner) = grid_scene(5, 3)?;
        scene.insert_component(
            owner,
            crate::navigation::NavAgentElement {
                auto_repath: false,
                ..Default::default()
            },
        )?;
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.apply_to_scene(&mut scene)?, 1);
        let baseline = points(runtime.route(owner).expect("baseline route"));
        let _ = block(&mut scene, 2.5, 0.5)?;
        let frozen = refresh(&mut runtime, &scene)?;
        assert_eq!(frozen.frozen_routes, 1);
        assert_eq!(
            points(runtime.route(owner).expect("frozen route")),
            baseline
        );

        scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .goal = [4.5, 2.5];
        let changed = refresh(&mut runtime, &scene)?;
        assert_eq!(changed.state, NavigationRefreshState::Rebuilt);
        assert_eq!(changed.frozen_routes, 0);
        assert_eq!(changed.recomputed_routes, 1);
        assert_eq!(
            runtime
                .route(owner)
                .expect("replanned route")
                .waypoints
                .last(),
            Some(&[4.5, 0.0, 2.5])
        );
        assert_ne!(
            points(runtime.route(owner).expect("replanned route")),
            baseline
        );
        Ok(())
    }

    #[test]
    fn group_build_settings_and_link_fields_change_fingerprint() -> TestResult {
        let (mut scene, owner) = grid_scene(3, 1)?;
        let group_node = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            group_node,
            NavGroupElement {
                name: "guard".into(),
                height: 0.4,
                max_climb_height: 0.02,
                max_slope_degrees: 45.0,
                radius: 0.0,
                ..NavGroupElement::default()
            },
        )?;
        let area_node = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            area_node,
            NavAreaElement {
                name: "road".into(),
                cost: 1.0,
                min: [10.0, -1.0, 10.0],
                max: [11.0, 1.0, 11.0],
            },
        )?;
        let link = scene.spawn(None, Transform::default())?;
        scene.insert_component(
            link,
            NavLinkElement {
                from: [0.5, 0.0, 0.5],
                to: [2.5, 0.0, 0.5],
                cost: 2.0,
                bidirectional: true,
                ..NavLinkElement::default()
            },
        )?;
        scene
            .component_mut::<NpcDestination>(owner)?
            .expect("destination")
            .group = Some("guard".into());
        let mut runtime = NavigationRuntime::new();
        let first = refresh(&mut runtime, &scene)?;
        assert_eq!(first.state, NavigationRefreshState::Rebuilt);
        let mut fingerprint = runtime.fingerprint().expect("fingerprint");

        for index in 0..9 {
            {
                let group = scene
                    .component_mut::<NavGroupElement>(group_node)?
                    .expect("group");
                match index {
                    0 => group.ledge_drop_height = 0.5,
                    1 => group.max_jump_across_distance = 2.0,
                    2 => group.min_region_area = 0.5,
                    3 => group.override_voxel_size = true,
                    4 => group.voxel_size = 0.25,
                    5 => group.override_tile_size = true,
                    6 => group.tile_size = 128,
                    7 => group.max_job_workers = 4,
                    _ => group.build_height_mesh = true,
                }
            }
            let _ = refresh(&mut runtime, &scene)?;
            let next = runtime.fingerprint().expect("fingerprint");
            assert_ne!(
                next, fingerprint,
                "group build-setting index {index} must change the fingerprint"
            );
            fingerprint = next;
        }
        for (index, field) in ["width", "area", "agent_group"].into_iter().enumerate() {
            {
                let link = scene.component_mut::<NavLinkElement>(link)?.expect("link");
                match index {
                    0 => link.width = 1.0,
                    1 => link.area = Some("road".into()),
                    _ => link.agent_group = Some("guard".into()),
                }
            }
            let _ = refresh(&mut runtime, &scene)?;
            let next = runtime.fingerprint().expect("fingerprint");
            assert_ne!(
                next, fingerprint,
                "link field {field} must change the fingerprint"
            );
            fingerprint = next;
        }
        Ok(())
    }
}

#[cfg(test)]
mod obstacle_tests;
