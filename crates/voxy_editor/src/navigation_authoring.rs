//! Inspector editing for a scene-authored NPC destination.
use crate::{App, component_fields::morph_edit_token};
use voxy_gameplay::{CharacterBody, NpcDestination};

pub(crate) const SCHEMA: &str = "game.npc-destination.v1";

pub(crate) fn field_label(path: &str) -> &str {
    match path {
        "/goal/0" => "Destination X",
        "/goal/1" => "Destination Z",
        "/origin/0" => "Region origin X",
        "/origin/1" => "Region origin Z",
        "/cells/0" => "Cells along X",
        "/cells/1" => "Cells along Z",
        "/cell_size" => "Cell size (m)",
        "/floor_y/0" => "Lowest floor Y",
        "/floor_y/1" => "Highest floor Y",
        "/max_step_height" => "Max step (m)",
        "/max_slope_tan" => "Max slope tangent",
        "/min_clearance" => "Headroom (m)",
        "/group" => "Group",
        path if path.starts_with("/area_filter/") => "Area filter",
        path if path.starts_with("/cost_overrides/") => "Area cost override",
        _ => path,
    }
}

/// Schema-aware Components inspector labels. Existing grid destination labels
/// remain unchanged; the other navigation schemas get human-readable names.
pub(crate) fn schema_field_label<'a>(schema: &str, path: &'a str) -> Option<&'a str> {
    match schema {
        SCHEMA => Some(field_label(path)),
        "game.nav-polygon.v1" => nav_polygon_field_label(path),
        "game.nav-mesh-link.v1" => nav_mesh_link_field_label(path),
        "game.nav-link.v1" => nav_link_field_label(path),
        "game.npc-nav-mesh-destination.v1" => nav_destination_field_label(path),
        "game.nav-group.v1" => nav_group_field_label(path),
        "game.nav-bounds.v1" => nav_bounds_field_label(path),
        "game.nav-area.v1" => nav_area_field_label(path),
        "game.nav-obstacle.v1" => nav_obstacle_field_label(path),
        "game.nav-agent.v1" => nav_agent_field_label(path),
        "game.nav-mesh-bake.v1" => nav_mesh_bake_field_label(path),
        _ => None,
    }
}

fn nav_mesh_bake_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/navigation/origin/0" => "Region origin X",
        "/navigation/origin/1" => "Region origin Z",
        "/navigation/width" => "Cells along X",
        "/navigation/depth" => "Cells along Z",
        "/navigation/cell_size" => "Voxel size (m)",
        "/navigation/floor_y/0" => "Lowest floor Y",
        "/navigation/floor_y/1" => "Highest floor Y",
        "/navigation/max_step_height" => "Max step (m)",
        "/navigation/max_slope_tan" => "Max slope tangent",
        "/navigation/min_clearance" => "Headroom (m)",
        "/agent_radius" => "Agent radius (m)",
        "/agent_height" => "Agent height (m)",
        "/max_polygons" => "Max polygons",
        "/agent_group" => "Agent group",
        _ => return None,
    })
}

fn nav_agent_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/speed" => "Agent speed (m/s)",
        "/acceleration" => "Acceleration (m/s²)",
        "/angular_speed" => "Angular speed (deg/s)",
        "/stopping_distance" => "Stopping distance (m)",
        "/auto_braking" => "Auto braking",
        "/auto_repath" => "Auto repath",
        "/avoidance_priority" => "Avoidance priority",
        "/avoidance_radius" => "Avoidance radius (m)",
        _ => return None,
    })
}

fn nav_polygon_field_label(path: &str) -> Option<&'static str> {
    let mut parts = path.strip_prefix("/vertices/")?.split('/');
    parts.next()?.parse::<usize>().ok()?;
    let axis = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    match axis {
        "0" => Some("Vertex X"),
        "1" => Some("Vertex Y"),
        "2" => Some("Vertex Z"),
        _ => None,
    }
}

fn nav_mesh_link_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/from" => "From polygon",
        "/to" => "To polygon",
        "/midpoint/0" => "Midpoint X",
        "/midpoint/1" => "Midpoint Y",
        "/midpoint/2" => "Midpoint Z",
        "/cost" => "Link cost",
        "/bidirectional" => "Bidirectional",
        _ => return None,
    })
}

fn nav_destination_field_label(path: &str) -> Option<&'static str> {
    if path
        .strip_prefix("/area_filter/")
        .is_some_and(|index| index.parse::<usize>().is_ok())
    {
        return Some("Area filter");
    }
    if path
        .strip_prefix("/cost_overrides/")
        .is_some_and(|name| !name.is_empty())
    {
        return Some("Area cost override");
    }
    Some(match path {
        "/goal/0" => "Goal X",
        "/goal/1" => "Goal Y",
        "/goal/2" => "Goal Z",
        _ => return None,
    })
}

fn nav_link_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/from/0" => "Link from X",
        "/from/1" => "Link from Y",
        "/from/2" => "Link from Z",
        "/to/0" => "Link to X",
        "/to/1" => "Link to Y",
        "/to/2" => "Link to Z",
        "/cost" => "Link cost",
        "/bidirectional" => "Bidirectional",
        "/width" => "Link width (m)",
        "/area" => "Link area",
        "/agent_group" => "Agent group",
        _ => return None,
    })
}

fn nav_obstacle_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/shape" => "Obstacle shape",
        "/half_extents/0" => "Obstacle half extent X",
        "/half_extents/1" => "Obstacle half extent Y",
        "/half_extents/2" => "Obstacle half extent Z",
        "/radius" => "Obstacle radius",
        "/half_height" => "Obstacle half height",
        _ => return None,
    })
}

fn nav_group_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/name" => "Group name",
        "/height" => "Agent height (m)",
        "/max_climb_height" => "Max climb (m)",
        "/max_slope_degrees" => "Max slope (degrees)",
        "/radius" => "Agent radius (m)",
        "/ledge_drop_height" => "Ledge drop height (m)",
        "/max_jump_across_distance" => "Max jump across distance (m)",
        "/min_region_area" => "Min region area (m²)",
        "/override_voxel_size" => "Override voxel size",
        "/voxel_size" => "Voxel size (m)",
        "/override_tile_size" => "Override tile size",
        "/tile_size" => "Tile size (voxels)",
        "/max_job_workers" => "Max job workers",
        "/build_height_mesh" => "Build height mesh",
        _ => return None,
    })
}

fn nav_bounds_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/min/0" => "Bounds min X",
        "/min/1" => "Bounds min Y",
        "/min/2" => "Bounds min Z",
        "/max/0" => "Bounds max X",
        "/max/1" => "Bounds max Y",
        "/max/2" => "Bounds max Z",
        _ => return None,
    })
}

fn nav_area_field_label(path: &str) -> Option<&'static str> {
    Some(match path {
        "/name" => "Area name",
        "/cost" => "Area cost multiplier",
        "/min/0" => "Area min X",
        "/min/1" => "Area min Y",
        "/min/2" => "Area min Z",
        "/max/0" => "Area max X",
        "/max/1" => "Area max Y",
        "/max/2" => "Area max Z",
        _ => return None,
    })
}

impl App {
    pub(crate) fn toggle_npc_destination(
        &mut self,
        token: [u8; 32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut document = self.authoring_document()?;
        let object = document
            .objects
            .get_mut(self.selected)
            .ok_or("missing NPC owner")?;
        if morph_edit_token(object) != token {
            return Err("NPC changed before activation".into());
        }
        if object.components.remove(SCHEMA).is_none() {
            let owner = self.resolve_object(&object.id).ok_or("missing NPC owner")?;
            let body = self
                .scene
                .component::<CharacterBody>(owner)?
                .ok_or("add a character before setting an NPC destination")?;
            if self
                .scene
                .component::<voxy_gameplay::NpcRoute>(owner)?
                .is_some()
            {
                return Err("remove the authored NPC route before adding a destination".into());
            }
            let position = self.scene.world_matrix(owner)?.w_axis.truncate().as_dvec3();
            let [half_x, half_y, half_z] = body.half_extents;
            let cell_size = (2. * half_x.max(half_z)).max(0.25);
            let offset = 8.5 * f64::from(cell_size);
            let floor = position.y - f64::from(half_y);
            let destination = NpcDestination {
                origin: [position.x - offset, position.z - offset],
                cells: [16; 2],
                cell_size,
                floor_y: [floor - 0.25, floor + 0.25],
                max_step_height: 0.02,
                max_slope_tan: 0.6,
                min_clearance: 2. * half_y,
                goal: [position.x, position.z],
                group: None,
                area_filter: None,
                cost_overrides: Default::default(),
            };
            object
                .components
                .insert(SCHEMA.into(), serde_json::to_value(destination)?);
        }
        let page = crate::component_fields::fields(object)?
            .iter()
            .position(|field| field.schema == SCHEMA && field.path == "/goal/0")
            .map_or(0, |index| index / 6);
        self.commit_follow_document(document)?;
        self.inspector = crate::InspectorMode::Components(page);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_field_labels_are_schema_aware() {
        for (path, label) in [
            ("/goal/0", "Destination X"),
            ("/goal/1", "Destination Z"),
            ("/origin/0", "Region origin X"),
            ("/origin/1", "Region origin Z"),
            ("/cells/0", "Cells along X"),
            ("/cells/1", "Cells along Z"),
            ("/cell_size", "Cell size (m)"),
            ("/floor_y/0", "Lowest floor Y"),
            ("/floor_y/1", "Highest floor Y"),
            ("/max_step_height", "Max step (m)"),
            ("/max_slope_tan", "Max slope tangent"),
            ("/min_clearance", "Headroom (m)"),
        ] {
            assert_eq!(field_label(path), label);
            assert_eq!(schema_field_label(SCHEMA, path), Some(label));
        }
        assert_eq!(field_label("/unknown"), "/unknown");
        assert_eq!(schema_field_label(SCHEMA, "/unknown"), Some("/unknown"));

        for (path, label) in [
            ("/vertices/0/0", "Vertex X"),
            ("/vertices/0/1", "Vertex Y"),
            ("/vertices/0/2", "Vertex Z"),
            ("/vertices/15/2", "Vertex Z"),
        ] {
            assert_eq!(schema_field_label("game.nav-polygon.v1", path), Some(label));
        }
        for path in ["/vertices/0", "/vertices/x/0", "/vertices/0/3"] {
            assert_eq!(schema_field_label("game.nav-polygon.v1", path), None);
        }

        for (path, label) in [
            ("/from", "From polygon"),
            ("/to", "To polygon"),
            ("/midpoint/0", "Midpoint X"),
            ("/midpoint/1", "Midpoint Y"),
            ("/midpoint/2", "Midpoint Z"),
            ("/cost", "Link cost"),
            ("/bidirectional", "Bidirectional"),
        ] {
            assert_eq!(
                schema_field_label("game.nav-mesh-link.v1", path),
                Some(label)
            );
        }
        assert_eq!(
            schema_field_label("game.nav-mesh-link.v1", "/midpoint/3"),
            None
        );

        for (path, label) in [
            ("/goal/0", "Goal X"),
            ("/goal/1", "Goal Y"),
            ("/goal/2", "Goal Z"),
        ] {
            assert_eq!(
                schema_field_label("game.npc-nav-mesh-destination.v1", path),
                Some(label)
            );
        }
        assert_eq!(
            schema_field_label("game.npc-nav-mesh-destination.v1", "/goal/3"),
            None
        );
        assert_eq!(
            schema_field_label("game.npc-nav-mesh-destination.v1", "/area_filter/0"),
            Some("Area filter")
        );
        assert_eq!(field_label("/area_filter/0"), "Area filter");
        for (path, label) in [
            ("/name", "Area name"),
            ("/cost", "Area cost multiplier"),
            ("/min/0", "Area min X"),
            ("/min/1", "Area min Y"),
            ("/min/2", "Area min Z"),
            ("/max/0", "Area max X"),
            ("/max/1", "Area max Y"),
            ("/max/2", "Area max Z"),
        ] {
            assert_eq!(schema_field_label("game.nav-area.v1", path), Some(label));
        }
        assert_eq!(
            schema_field_label("game.nav-area.v1", "/area_filter/0"),
            None
        );
        for (path, label) in [
            ("/speed", "Agent speed (m/s)"),
            ("/acceleration", "Acceleration (m/s²)"),
            ("/angular_speed", "Angular speed (deg/s)"),
            ("/stopping_distance", "Stopping distance (m)"),
            ("/auto_braking", "Auto braking"),
            ("/auto_repath", "Auto repath"),
            ("/avoidance_priority", "Avoidance priority"),
            ("/avoidance_radius", "Avoidance radius (m)"),
        ] {
            assert_eq!(schema_field_label("game.nav-agent.v1", path), Some(label));
        }
        assert_eq!(schema_field_label("game.nav-agent.v1", "/speed/0"), None);
        assert_eq!(schema_field_label("game.nav-agent.v1", "/unknown"), None);
        assert_eq!(schema_field_label("game.character.v1", "/goal/0"), None);
    }

    #[test]
    fn navigation_link_and_group_build_setting_labels_are_schema_aware() {
        for (path, label) in [
            ("/from/0", "Link from X"),
            ("/from/1", "Link from Y"),
            ("/from/2", "Link from Z"),
            ("/to/0", "Link to X"),
            ("/to/1", "Link to Y"),
            ("/to/2", "Link to Z"),
            ("/cost", "Link cost"),
            ("/bidirectional", "Bidirectional"),
            ("/width", "Link width (m)"),
            ("/area", "Link area"),
            ("/agent_group", "Agent group"),
        ] {
            assert_eq!(schema_field_label("game.nav-link.v1", path), Some(label));
        }
        for path in ["/from", "/from/3", "/area/0", "/unknown"] {
            assert_eq!(schema_field_label("game.nav-link.v1", path), None);
        }
        for (path, label) in [
            ("/name", "Group name"),
            ("/height", "Agent height (m)"),
            ("/max_climb_height", "Max climb (m)"),
            ("/max_slope_degrees", "Max slope (degrees)"),
            ("/radius", "Agent radius (m)"),
            ("/ledge_drop_height", "Ledge drop height (m)"),
            ("/max_jump_across_distance", "Max jump across distance (m)"),
            ("/min_region_area", "Min region area (m²)"),
            ("/override_voxel_size", "Override voxel size"),
            ("/voxel_size", "Voxel size (m)"),
            ("/override_tile_size", "Override tile size"),
            ("/tile_size", "Tile size (voxels)"),
            ("/max_job_workers", "Max job workers"),
            ("/build_height_mesh", "Build height mesh"),
        ] {
            assert_eq!(schema_field_label("game.nav-group.v1", path), Some(label));
        }
        for path in ["/unknown", "/ledge_drop_height/x", "/tile_size/0"] {
            assert_eq!(schema_field_label("game.nav-group.v1", path), None);
        }
    }

    #[test]
    fn nav_mesh_bake_labels_cover_every_editable_field() {
        for (path, label) in [
            ("/navigation/origin/0", "Region origin X"),
            ("/navigation/origin/1", "Region origin Z"),
            ("/navigation/width", "Cells along X"),
            ("/navigation/depth", "Cells along Z"),
            ("/navigation/cell_size", "Voxel size (m)"),
            ("/navigation/floor_y/0", "Lowest floor Y"),
            ("/navigation/floor_y/1", "Highest floor Y"),
            ("/navigation/max_step_height", "Max step (m)"),
            ("/navigation/max_slope_tan", "Max slope tangent"),
            ("/navigation/min_clearance", "Headroom (m)"),
            ("/agent_radius", "Agent radius (m)"),
            ("/agent_height", "Agent height (m)"),
            ("/max_polygons", "Max polygons"),
            ("/agent_group", "Agent group"),
        ] {
            assert_eq!(
                schema_field_label("game.nav-mesh-bake.v1", path),
                Some(label)
            );
        }
        for path in [
            "/unknown",
            "/navigation",
            "/navigation/origin/2",
            "/agent_radius/0",
        ] {
            assert_eq!(schema_field_label("game.nav-mesh-bake.v1", path), None);
        }
    }
}
