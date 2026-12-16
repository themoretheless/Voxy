//! Dynamic navigation state owned by the editor Play session.
use voxy_gameplay::{
    CharacterPhysics, NavigationRefreshState, NavigationRuntime, SupportQueryBudget,
};
use voxy_scene::{NodeId, ObjectId, SceneGraph};

/// Query budget granted to each dynamic navigation refresh.
const NAVIGATION_QUERY_BUDGET: usize = 65_536;

/// Play-facing snapshot of the dynamic navigation runtime and its last refresh.
#[allow(dead_code)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayNavigationDiagnostics {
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
    #[allow(dead_code)]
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
