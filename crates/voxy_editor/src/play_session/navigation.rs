//! Dynamic navigation state owned by the editor Play session.
use serde::{Deserialize, Serialize};
use voxy_gameplay::{
    CharacterPhysics, NavAgentElement, NavigationFollower, NavigationRefreshState,
    NavigationRuntime, NpcRoute, SupportQueryBudget,
};
use voxy_player::desktop::save::{NavigationFollowerCheckpoint, validate_navigation_followers};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

/// Query budget granted to each dynamic navigation refresh.
const NAVIGATION_QUERY_BUDGET: usize = 65_536;

/// Play-facing snapshot of the dynamic navigation runtime and its last refresh.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayNavigationDiagnostics {
    /// Last successfully rebuilt navigation revision.
    pub revision: u64,
    /// State of the most recent successful refresh attempt (`None` before the
    /// first advance after adopting a scene); rejections keep the previous
    /// successful state and are reported through `rejected_refreshes`/`last_error`.
    pub last_state: Option<NavigationRefreshState>,
    pub refresh_attempts: u64,
    pub rejected_refreshes: u64,
    pub route_count: usize,
    pub grid_count: usize,
    pub has_navmesh: bool,
    pub preserved_routes: usize,
    /// Routes held byte-for-byte by `NavAgentElement::auto_repath == false`.
    ///
    /// A geometry change still changes the fingerprint and reports
    /// `last_state = rebuilt`; this counter marks the subset of
    /// `preserved_routes` whose route update was suppressed by the flag.
    #[serde(default)]
    pub frozen_routes: usize,
    pub recomputed_routes: usize,
    pub removed_routes: usize,
    pub unreachable_routes: usize,
    pub last_error: Option<String>,
}

impl PlayNavigationDiagnostics {
    /// Human-readable state label for Play overlays, MCP and live status.
    #[must_use]
    pub(crate) fn state_label(&self) -> &'static str {
        match self.last_state {
            Some(NavigationRefreshState::Rebuilt) => "rebuilt",
            Some(NavigationRefreshState::Unchanged) => "unchanged",
            None => "idle",
        }
    }

    /// Compact key/value rows shared by the profiler panel and its tests.
    #[must_use]
    pub(crate) fn summary_rows(&self) -> Vec<(&'static str, String)> {
        let mut rows = vec![
            (
                "Navigation",
                format!("{} · rev {}", self.state_label(), self.revision),
            ),
            (
                "Routes",
                format!("{} · preserved {}", self.route_count, self.preserved_routes),
            ),
            ("Replan", format!("recomputed {}", self.recomputed_routes)),
            (
                "Refresh",
                format!(
                    "{} attempts · {} rejected",
                    self.refresh_attempts, self.rejected_refreshes
                ),
            ),
            (
                "Graph",
                format!(
                    "{} grid{}",
                    self.grid_count,
                    if self.has_navmesh { " + navmesh" } else { "" }
                ),
            ),
            ("Removed", self.removed_routes.to_string()),
            ("Unreach", self.unreachable_routes.to_string()),
        ];
        if self.frozen_routes > 0 {
            rows.push(("Frozen", self.frozen_routes.to_string()));
        }
        if let Some(error) = &self.last_error {
            rows.push(("Error", truncate_error(error, 28)));
        }
        rows
    }
}

/// Progress snapshot of one staged `NavAgentElement` follower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlayFollowerProgress {
    /// Index of the next waypoint; equals the route length when complete.
    pub cursor: usize,
    /// Whether the follower reached the end of its current route.
    pub route_completed: bool,
    /// Planar length of the waypoint chain remaining from the cursor onward.
    pub remaining_distance: f64,
    /// Acceleration-ramped scalar speed state (m/s).
    pub current_speed: f64,
    /// Last accepted planar velocity (m/s), including avoidance/collision.
    pub current_velocity: [f64; 2],
}

fn truncate_error(error: &str, max_chars: usize) -> String {
    if error.chars().count() <= max_chars {
        return error.to_owned();
    }
    let mut truncated: String = error.chars().take(max_chars.saturating_sub(1)).collect();
    truncated.push('…');
    truncated
}

/// Owns the Play session's [`NavigationRuntime`] and last refresh state.
#[derive(Debug, Default)]
pub(crate) struct PlayNavigation {
    runtime: Option<NavigationRuntime>,
    last_state: Option<NavigationRefreshState>,
    /// Followers for active `NavAgentElement` owners (ordered by owner node id).
    ///
    /// Legacy `NpcRoute` owners are never added here: they keep stepping through
    /// `CharacterPhysics`' built-in route steering exactly as before.
    followers: Vec<NavigationFollower>,
}

impl PlayNavigation {
    /// Builds the runtime from the already-prepared Play scene. A checkpoint
    /// restore or scene transition starts from route components serialized in
    /// the scene, so valid routes keep their progress while stale or missing
    /// routes are replanned on the first refresh.
    pub(crate) fn adopt(
        &mut self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut budget = SupportQueryBudget::new(NAVIGATION_QUERY_BUDGET)?;
        let runtime = NavigationRuntime::from_scene(scene, resolve, &mut budget)?;
        self.followers = Self::agent_followers(scene, runtime.routes())?;
        self.runtime = Some(runtime);
        self.last_state = None;
        Ok(())
    }

    pub(crate) fn reset(&mut self) {
        self.runtime = None;
        self.last_state = None;
        self.followers.clear();
    }

    /// Builds followers for the active `NavAgentElement` owners that already own
    /// a route in the adopted runtime. Legacy owners are skipped.
    fn agent_followers(
        scene: &SceneGraph,
        routes: &std::collections::BTreeMap<NodeId, NpcRoute>,
    ) -> Result<Vec<NavigationFollower>, Box<dyn std::error::Error>> {
        let mut owners = Vec::new();
        for (owner, _) in scene.components::<NavAgentElement>() {
            if scene.active_in_hierarchy(owner)? && routes.contains_key(&owner) {
                owners.push(owner);
            }
        }
        owners.sort_unstable();
        let mut followers = Vec::with_capacity(owners.len());
        for owner in owners {
            let route = routes.get(&owner).expect("filtered on tracked route");
            followers.push(NavigationFollower::from_route(scene, owner, route)?);
        }
        Ok(followers)
    }

    /// Reconciles followers with the runtime's current routes and the scene's
    /// active `NavAgentElement` components after a refresh (including unchanged
    /// refreshes, because movement fields are not part of the route fingerprint).
    fn sync_followers(&mut self, scene: &SceneGraph) -> Result<(), Box<dyn std::error::Error>> {
        let Some(runtime) = self.runtime.as_ref() else {
            self.followers.clear();
            return Ok(());
        };
        let routes = runtime.routes();
        let mut owners = Vec::new();
        for (owner, _) in scene.components::<NavAgentElement>() {
            if scene.active_in_hierarchy(owner)? && routes.contains_key(&owner) {
                owners.push(owner);
            }
        }
        owners.sort_unstable();
        self.followers
            .retain(|follower| owners.binary_search(&follower.owner()).is_ok());
        for owner in owners {
            let route = routes.get(&owner).expect("filtered on tracked route");
            if let Some(follower) = self
                .followers
                .iter_mut()
                .find(|follower| follower.owner() == owner)
            {
                // Unchanged routes keep cursor and acceleration state; replanned
                // routes re-infer the cursor from the owner's current position.
                follower.rebind_route(scene, route)?;
            } else {
                self.followers
                    .push(NavigationFollower::from_route(scene, owner, route)?);
            }
        }
        self.followers.sort_by_key(NavigationFollower::owner);
        Ok(())
    }

    /// Whether this Play tick has active `NavAgentElement` followers.
    pub(crate) fn has_agent_followers(&self) -> bool {
        !self.followers.is_empty()
    }

    /// Plans this fixed tick for the active followers and stages their explicit
    /// motions on `physics` for the animation-aware character transaction.
    ///
    /// # Errors
    /// Rejects invalid follower state, duplicate/foreign followers and physics
    /// admission failures without changing follower cursors.
    pub(crate) fn begin_follower_tick(
        &mut self,
        physics: &mut CharacterPhysics,
        scene: &SceneGraph,
        dt: f64,
    ) -> Result<(), voxy_gameplay::PhysicsError> {
        // A behavior or trigger may deactivate or strip an agent mid-frame,
        // before the end-of-frame refresh reconciles the list. Drop such
        // followers for this tick instead of rejecting the entire Play step;
        // the refresh re-adds them if they become eligible again.
        self.followers.retain(|follower| {
            let owner = follower.owner();
            scene.active_in_hierarchy(owner).unwrap_or(false)
                && scene
                    .component::<NavAgentElement>(owner)
                    .ok()
                    .flatten()
                    .is_some()
                && scene
                    .component::<voxy_gameplay::CharacterBody>(owner)
                    .ok()
                    .flatten()
                    .is_some()
        });
        physics.begin_navigation_followers(scene, dt, &mut self.followers)
    }

    /// Commits follower cursors and accepted speed state after a successful
    /// fixed step consumed the staged motions.
    ///
    /// # Errors
    /// Rejects a missing or not-yet-consumed staged tick.
    pub(crate) fn commit_follower_tick(
        &mut self,
        physics: &mut CharacterPhysics,
        dt: f64,
    ) -> Result<(), voxy_gameplay::PhysicsError> {
        physics.commit_navigation_followers(dt, &mut self.followers)
    }

    /// Discards the staged follower tick after a rejected character step.
    pub(crate) fn abort_follower_tick(&mut self, physics: &mut CharacterPhysics) {
        physics.abort_navigation_followers();
    }

    /// Progress snapshot for the staged follower that owns `owner`.
    #[must_use]
    pub(crate) fn follower_progress(&self, owner: NodeId) -> Option<PlayFollowerProgress> {
        let follower = self
            .followers
            .iter()
            .find(|follower| follower.owner() == owner)?;
        Some(PlayFollowerProgress {
            cursor: follower.cursor(),
            route_completed: follower.route_completed(),
            remaining_distance: follower.remaining_route_distance(),
            current_speed: follower.current_speed(),
            current_velocity: follower.current_velocity(),
        })
    }

    /// Captures per-follower cursor and acceleration state for checkpointing.
    ///
    /// Every staged follower must resolve to a durable identity; silently
    /// dropping one would reintroduce the rest-from-zero restore gap.
    pub(crate) fn checkpoint_followers(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Vec<NavigationFollowerCheckpoint>, Box<dyn std::error::Error>> {
        let mut saved = Vec::with_capacity(self.followers.len());
        for follower in &self.followers {
            saved.push(NavigationFollowerCheckpoint {
                owner: identify(follower.owner())
                    .ok_or("missing staged follower owner identity")?,
                cursor: follower.cursor(),
                current_speed: follower.current_speed().to_bits(),
                current_velocity: follower.current_velocity().map(f64::to_bits),
            });
        }
        saved.sort_by(|a, b| a.owner.0.cmp(&b.owner.0));
        validate_navigation_followers(&saved)?;
        Ok(saved)
    }

    /// Restores checkpointed follower cursor/speed state after [`Self::adopt`].
    ///
    /// An empty list is the legacy encoding: position-inferred cursors and
    /// zero acceleration state are kept. A non-empty list must cover every
    /// active staged follower exactly once with an in-range cursor.
    pub(crate) fn restore_followers(
        &mut self,
        saved: &[NavigationFollowerCheckpoint],
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        validate_navigation_followers(saved)?;
        if saved.is_empty() {
            return Ok(());
        }
        if saved.len() != self.followers.len() {
            return Err("saved navigation followers do not match active staged followers".into());
        }
        let mut seen = std::collections::HashSet::with_capacity(saved.len());
        for entry in saved {
            let owner =
                resolve(&entry.owner).ok_or("saved navigation follower owner is missing")?;
            if !seen.insert(owner) {
                return Err("duplicate saved navigation follower owner".into());
            }
            let follower = self
                .followers
                .iter_mut()
                .find(|follower| follower.owner() == owner)
                .ok_or("saved navigation follower is not an active staged follower")?;
            follower.restore_checkpoint_state(
                entry.cursor,
                f64::from_bits(entry.current_speed),
                entry.current_velocity.map(f64::from_bits),
            )?;
        }
        Ok(())
    }

    /// Returns diagnostics for the active Play navigation runtime.
    #[must_use]
    pub(crate) fn diagnostics(&self) -> Option<PlayNavigationDiagnostics> {
        let status = self.runtime.as_ref()?.status();
        Some(PlayNavigationDiagnostics {
            revision: status.revision,
            last_state: self.last_state,
            refresh_attempts: status.refresh_attempts,
            rejected_refreshes: status.rejected_refreshes,
            route_count: status.route_count,
            grid_count: status.grid_count,
            has_navmesh: status.has_navmesh,
            preserved_routes: status.preserved_routes,
            frozen_routes: status.frozen_routes,
            recomputed_routes: status.recomputed_routes,
            removed_routes: status.removed_routes,
            unreachable_routes: status.unreachable_routes,
            last_error: status.last_error,
        })
    }

    /// Refreshes navigation after Play fixed steps.
    ///
    /// Minimal `NpcRoute` updates are applied to the Play scene and character
    /// physics is synchronized when routes changed. A rejected refresh keeps the
    /// previous routes and remains observable through [`Self::diagnostics`].
    /// Active `NavAgentElement` owners with `auto_repath == false` keep their
    /// route (and follower cursor/speed state) across obstacle-only rebuilds.
    pub(crate) fn refresh(
        &mut self,
        scene: &mut SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
        physics: Option<&mut CharacterPhysics>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let Some(runtime) = self.runtime.as_mut() else {
            return Ok(false);
        };
        let mut budget = SupportQueryBudget::new(NAVIGATION_QUERY_BUDGET)?;
        let Ok(refresh) = runtime.refresh(scene, resolve, &mut budget) else {
            return Ok(false);
        };
        self.last_state = Some(refresh.state);
        let mut changed = false;
        if !refresh.route_updates.is_empty() {
            refresh.apply_to_scene(scene)?;
            if let Some(physics) = physics {
                physics.synchronize(scene)?;
            }
            changed = true;
        }
        // Route updates (and NavAgentElement presence/removal) must be visible
        // to followers before the next fixed tick plans its motions.
        self.sync_followers(scene)?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_summary_and_serialization_cover_idle_rebuilt_and_rejected() {
        let idle = PlayNavigationDiagnostics::default();
        assert_eq!(idle.state_label(), "idle");
        let rows = idle.summary_rows();
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0], ("Navigation", "idle · rev 0".into()));

        let rebuilt = PlayNavigationDiagnostics {
            revision: 4,
            last_state: Some(NavigationRefreshState::Rebuilt),
            refresh_attempts: 9,
            rejected_refreshes: 0,
            route_count: 1,
            grid_count: 1,
            has_navmesh: false,
            preserved_routes: 1,
            frozen_routes: 0,
            recomputed_routes: 0,
            removed_routes: 0,
            unreachable_routes: 0,
            last_error: None,
        };
        assert_eq!(rebuilt.state_label(), "rebuilt");
        let rows = rebuilt.summary_rows();
        assert_eq!(rows[0].1, "rebuilt · rev 4");
        assert_eq!(rows[1].1, "1 · preserved 1");
        assert_eq!(rows[2].1, "recomputed 0");
        assert_eq!(rows[3].1, "9 attempts · 0 rejected");
        assert_eq!(rows[4].1, "1 grid");
        assert_eq!(rows[5], ("Removed", "0".into()));
        assert_eq!(rows[6], ("Unreach", "0".into()));
        let json = serde_json::to_value(&rebuilt).unwrap();
        assert_eq!(json["lastState"], "rebuilt");
        assert_eq!(json["preservedRoutes"], 1);
        assert_eq!(json["refreshAttempts"], 9);
        let decoded: PlayNavigationDiagnostics = serde_json::from_value(json).unwrap();
        assert_eq!(decoded, rebuilt);

        let mut frozen = rebuilt.clone();
        frozen.frozen_routes = 1;
        let rows = frozen.summary_rows();
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[7], ("Frozen", "1".into()));
        assert_eq!(serde_json::to_value(&frozen).unwrap()["frozenRoutes"], 1);

        let mut rejected = rebuilt.clone();
        rejected.last_state = Some(NavigationRefreshState::Unchanged);
        rejected.rejected_refreshes = 2;
        rejected.last_error = Some("x".repeat(80));
        let rows = rejected.summary_rows();
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[7].0, "Error");
        let error = &rows[7].1;
        assert_eq!(error.chars().count(), 28);
        assert!(error.ends_with('…'));
    }
}
