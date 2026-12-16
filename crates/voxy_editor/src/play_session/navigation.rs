//! Dynamic navigation state owned by the editor Play session.
use serde::{Deserialize, Serialize};
use voxy_gameplay::{
    CharacterPhysics, NavigationRefreshState, NavigationRuntime, SupportQueryBudget,
};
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
        if let Some(error) = &self.last_error {
            rows.push(("Error", truncate_error(error, 28)));
        }
        rows
    }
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
        self.runtime = Some(NavigationRuntime::from_scene(scene, resolve, &mut budget)?);
        self.last_state = None;
        Ok(())
    }

    pub(crate) fn reset(&mut self) {
        self.runtime = None;
        self.last_state = None;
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
        match runtime.refresh(scene, resolve, &mut budget) {
            Ok(refresh) => {
                self.last_state = Some(refresh.state);
                if refresh.route_updates.is_empty() {
                    return Ok(false);
                }
                refresh.apply_to_scene(scene)?;
                if let Some(physics) = physics {
                    physics.synchronize(scene)?;
                }
                Ok(true)
            }
            Err(_) => Ok(false),
        }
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
