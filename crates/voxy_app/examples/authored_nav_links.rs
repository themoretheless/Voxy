//! CPU-only authored off-mesh navigation link from scene components.
use glam::{DVec2, Vec3};
use voxy_gameplay::{
    BoxCollider, NavLinkElement, SceneNavigationGrid, SceneNavigationSettings, SupportQueryBudget,
};
use voxy_navigation::Cell;
use voxy_scene::{SceneGraph, Transform};

fn floor(scene: &mut SceneGraph, x: f32) -> Result<(), Box<dyn std::error::Error>> {
    let node = scene.spawn(
        None,
        Transform {
            translation: Vec3::new(x, -0.25, 0.5),
            ..Default::default()
        },
    )?;
    scene.insert_component(
        node,
        BoxCollider {
            half_extents: [0.5, 0.25, 0.5],
        },
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = SceneGraph::new(8);
    floor(&mut scene, 0.5)?;
    floor(&mut scene, 2.5)?;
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
    let settings = SceneNavigationSettings {
        origin: DVec2::ZERO,
        width: 3,
        depth: 1,
        cell_size: 1.0,
        floor_y: [-0.1, 0.2],
        max_step_height: 0.02,
        max_slope_tan: 0.6,
        min_clearance: 0.4,
    };
    let mut grid =
        SceneNavigationGrid::build(&scene, settings, 9, 8, &mut SupportQueryBudget::new(128)?)?;
    let added = grid.add_authored_links(&scene, 4)?;
    let path = grid.waypoints(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 9)?;
    println!("authored-links: added={added} waypoints={}", path.len());
    Ok(())
}
