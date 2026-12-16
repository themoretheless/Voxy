//! Browser dynamic-navigation E2E automation: runtime obstacles and route snapshots.
use super::{ProjectGame, document_error};
use crate::browser::error;
use glam::Vec3;
use voxy_gameplay::BoxCollider;
use voxy_scene::NodeId;
use wasm_bindgen::JsValue;

impl ProjectGame {
    const MAX_NAVIGATION_OBSTACLES: usize = 64;

    /// Adds a runtime static obstacle for dynamic-navigation E2E automation.
    /// Returns a stable handle for move/remove; the obstacle is an ordinary
    /// `BoxCollider` node in the running Play scene.
    pub(crate) fn add_navigation_obstacle(
        &mut self,
        center: [f32; 3],
        half_extents: [f32; 3],
    ) -> Result<u32, JsValue> {
        let center = finite_navigation_vec(center, "navigation obstacle center")?;
        let half_extents = finite_navigation_vec(half_extents, "navigation obstacle half extents")?;
        if half_extents
            .iter()
            .any(|value| *value <= 0.0 || *value > 4096.0)
        {
            return Err(error("invalid navigation obstacle half extents"));
        }
        if self.navigation_obstacles.len() >= Self::MAX_NAVIGATION_OBSTACLES {
            return Err(error("navigation obstacle limit exceeded"));
        }
        let node = self
            .loaded
            .graph
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: Vec3::from_array(center),
                    ..Default::default()
                },
            )
            .map_err(error)?;
        self.loaded
            .graph
            .insert_component(node, BoxCollider { half_extents })
            .map_err(error)?;
        let handle = u32::try_from(self.navigation_obstacles.len())
            .map_err(|_| error("navigation obstacle handle overflow"))?;
        let mut index = handle;
        let identity = loop {
            let candidate = voxy_scene::ObjectId(format!("runtime-nav-obstacle-{index:06}"));
            if self.loaded.reserved_node(&candidate).is_none() {
                break candidate;
            }
            index = index
                .checked_add(1)
                .ok_or_else(|| error("navigation obstacle identity exhausted"))?;
        };
        self.loaded
            .identify(node, identity)
            .map_err(document_error)?;
        self.navigation_obstacles.push(Some(node));
        Ok(handle)
    }

    /// Moves a runtime navigation obstacle; returns false for a removed/unknown handle.
    pub(crate) fn move_navigation_obstacle(
        &mut self,
        handle: u32,
        center: [f32; 3],
    ) -> Result<bool, JsValue> {
        let center = finite_navigation_vec(center, "navigation obstacle center")?;
        let Some(Some(node)) = self.navigation_obstacles.get(handle as usize).copied() else {
            return Ok(false);
        };
        let mut local = self.loaded.graph.local(node).map_err(error)?;
        local.translation = Vec3::from_array(center);
        self.loaded.graph.set_local(node, local).map_err(error)?;
        Ok(true)
    }

    /// Removes a runtime navigation obstacle from collision/navigation; returns false when absent.
    pub(crate) fn remove_navigation_obstacle(&mut self, handle: u32) -> Result<bool, JsValue> {
        let Some(slot) = self.navigation_obstacles.get_mut(handle as usize) else {
            return Ok(false);
        };
        let Some(node) = slot.take() else {
            return Ok(false);
        };
        self.loaded
            .graph
            .remove_component::<BoxCollider>(node)
            .map_err(error)?;
        Ok(true)
    }

    /// Compact owner routes, owner positions, obstacles and runtime status for
    /// browser E2E and automation.
    pub(crate) fn navigation_snapshot(&self) -> serde_json::Value {
        let mut owner_nodes: Vec<NodeId> = self
            .loaded
            .graph
            .active_components::<voxy_gameplay::NpcDestination>()
            .map(|(owner, _)| owner)
            .chain(
                self.loaded
                    .graph
                    .active_components::<voxy_gameplay::NpcNavMeshDestination>()
                    .map(|(owner, _)| owner),
            )
            .collect();
        owner_nodes.sort();
        owner_nodes.dedup();
        let owners: Vec<_> = owner_nodes
            .into_iter()
            .map(|owner| {
                let object = self.loaded.identity(owner).map(|id| id.0.clone());
                let position = self
                    .loaded
                    .graph
                    .local(owner)
                    .ok()
                    .map(|local| local.translation.to_array());
                let route = self
                    .loaded
                    .graph
                    .component::<voxy_gameplay::NpcRoute>(owner)
                    .ok()
                    .flatten()
                    .map(|route| {
                        serde_json::json!({
                            "waypoints": route.waypoints(),
                            "goal": route.goal().to_array(),
                        })
                    });
                serde_json::json!({
                    "object": object,
                    "position": position,
                    "route": route,
                })
            })
            .collect();
        let obstacles: Vec<_> = self
            .navigation_obstacles
            .iter()
            .enumerate()
            .filter_map(|(handle, slot)| {
                let node = (*slot)?;
                let position = self
                    .loaded
                    .graph
                    .local(node)
                    .ok()
                    .map(|local| local.translation.to_array());
                let half_extents = self
                    .loaded
                    .graph
                    .component::<BoxCollider>(node)
                    .ok()
                    .flatten()
                    .map(|collider| collider.half_extents);
                Some(serde_json::json!({
                    "handle": handle,
                    "object": self.loaded.identity(node).map(|id| id.0.clone()),
                    "position": position,
                    "halfExtents": half_extents,
                }))
            })
            .collect();
        serde_json::json!({
            "status": self.navigation_status(),
            "owners": owners,
            "obstacles": obstacles,
        })
    }
}

fn finite_navigation_vec(values: [f32; 3], label: &str) -> Result<[f32; 3], JsValue> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err(error(format!("invalid {label}")));
    }
    Ok(values)
}
