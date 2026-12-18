//! Keyboard page scrolling for focused UI scroll containers.
use super::*;

impl SceneUiRuntime {
    /// Jumps a scroll container toward a track (not thumb) click position.
    /// # Errors
    /// Rejects a missing/malformed scroll component.
    pub fn scrollbar_track_click(
        &mut self,
        scene: &mut SceneGraph,
        cursor: [f32; 2],
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        let Some(snapshot) = &self.snapshot else {
            return Ok(false);
        };
        let Some(hit) = crate::ui_scrollbar::track_at(snapshot, scene, cursor) else {
            return Ok(false);
        };
        if hit.thumb_hit(cursor) {
            return Ok(false);
        }
        let Some(current) = scene.component::<UiScroll>(hit.owner)?.copied() else {
            return Ok(false);
        };
        let mut offset = current.offset;
        offset[hit.axis] = hit.centered(cursor);
        self.set_scroll_owner(scene, hit.owner, offset)
    }

    /// Scrolls the nearest ancestor of the focused element by half a viewport.
    /// # Errors
    /// Rejects malformed scene/UI components.
    pub fn scroll_focused_page(
        &mut self,
        scene: &mut SceneGraph,
        direction: i32,
    ) -> Result<bool, GameplayError> {
        self.cancel_scroll_inertia();
        let Some(owner) = self.focused_owner() else {
            return Ok(false);
        };
        let mut ancestor = Some(owner);
        while let Some(node) = ancestor {
            if scene.component::<UiScroll>(node)?.is_some() {
                let Some(snapshot) = &self.snapshot else {
                    return Ok(false);
                };
                if let Some(bounds) = crate::ui_scrollbar::scroll_bounds(snapshot, scene, node)
                    && bounds.max[1] > bounds.min[1]
                {
                    let delta = f32::from(i8::try_from(direction.signum()).unwrap_or(0))
                        * bounds.viewport[1]
                        * 0.5;
                    // Keyboard/gamepad paging follows the focused element, so
                    // its scroll ancestor is admitted even when only the
                    // focused subtree escaped a non-interactable parent group
                    // via `ignore_parent_groups`.
                    return self.scroll_owner_unchecked(scene, node, [0., delta]);
                }
            }
            ancestor = scene.parent(node)?;
        }
        Ok(false)
    }
}
