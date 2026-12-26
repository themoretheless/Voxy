//! CPU-only heightfield navigation check: off-mesh link and agent radius.
use voxy_navigation::{Cell, HeightfieldNavGrid, NavLink};

fn main() {
    let mut grid = HeightfieldNavGrid::new(6, 1, 6, 1.0, 0.45, 0.6, 1.8).expect("grid");
    for x in 1..5 {
        grid.set_span(Cell { x, y: 0 }, 0.0, 3.0, true)
            .expect("blocked span");
    }
    assert!(
        grid.find_path_3d(Cell { x: 0, y: 0 }, Cell { x: 5, y: 0 }, 16)
            .is_err()
    );
    grid.add_link(
        NavLink::new(Cell { x: 0, y: 0 }, Cell { x: 5, y: 0 }, 2.5, false).expect("link"),
    )
    .expect("add");
    let path = grid
        .find_path_3d(Cell { x: 0, y: 0 }, Cell { x: 5, y: 0 }, 16)
        .expect("linked path");
    assert_eq!(path.cells, vec![Cell { x: 0, y: 0 }, Cell { x: 5, y: 0 }]);

    let mut corridor = HeightfieldNavGrid::new(3, 1, 3, 1.0, 0.45, 0.6, 1.8).expect("grid");
    corridor
        .set_span(Cell { x: 1, y: 0 }, 0.0, 3.0, true)
        .expect("blocked");
    corridor.inflate_obstacles(1).expect("inflate");
    assert!(
        corridor
            .find_path_3d(Cell { x: 0, y: 0 }, Cell { x: 2, y: 0 }, 16)
            .is_err()
    );
    println!(
        "heightfield: link path {:?}, inflated corridor blocked, links={}",
        path.cells,
        grid.link_count()
    );
}
