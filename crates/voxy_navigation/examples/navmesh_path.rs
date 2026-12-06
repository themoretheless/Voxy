//! CPU-only convex navigation-mesh path check.
use voxy_navigation::navmesh::{NavMesh, NavMeshLink, NavPolygon};

fn quad(min: [f32; 3], max: [f32; 3]) -> NavPolygon {
    NavPolygon {
        vertices: vec![
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], min[1], max[2]],
            [min[0], min[1], max[2]],
        ],
    }
}

fn main() {
    let mut mesh = NavMesh::new(
        vec![
            quad([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]),
            quad([3.0, 0.0, 0.0], [4.0, 0.0, 1.0]),
        ],
        4,
    )
    .expect("mesh");
    assert!(mesh.find_path([0.5, 0.0, 0.5], [3.5, 0.0, 0.5], 8).is_err());
    mesh.add_link(NavMeshLink {
        from: 0,
        to: 1,
        midpoint: [2.0, 0.0, 0.5],
        cost: 2.0,
        bidirectional: true,
    })
    .expect("link");
    let path = mesh
        .find_path([0.5, 0.0, 0.5], [3.5, 0.0, 0.5], 8)
        .expect("path");
    assert_eq!(path.polygons, vec![0, 1]);
    assert_eq!(path.points.len(), 3);
    println!(
        "navmesh: polygons={} links={} path={:?}",
        mesh.polygon_count(),
        mesh.link_count(),
        path.points
    );
}
