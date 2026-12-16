//! Integration tests for oriented shapes against a static triangle mesh:
//! mesh validation and queries, exact sphere/capsule/OBB/composite contacts,
//! sequential-impulse stepping (resting, slopes, friction, restitution,
//! projection, sleep/wake), conservative CCD through thin meshes and
//! determinism/capacity/atomicity/randomized sanity.
#![allow(clippy::too_many_lines)]

use physics::math::{add, cross, dot, norm, scale, sub};
use physics::oriented_3d::{
    Obb3, ObbBody3D, point_obb_distance_3d, quat_from_axis_angle, quat_identity, quat_rotate,
};
use physics::oriented_capsule_3d::{
    OrientedCapsule3, OrientedCapsuleBody3D, point_capsule_distance_3d,
};
use physics::oriented_composite_3d::{CompositePart, CompositeWorldShape, OrientedCompositeBody3D};
use physics::oriented_triangle_3d::*;
use physics::sphere_3d::SphereBody3D;
use physics::triangle_3d::StaticTriangle3D;

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual={actual} expected={expected} tolerance={tolerance}"
    );
}

fn vec_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, what: &str) {
    for axis in 0..3 {
        close(
            actual[axis],
            expected[axis],
            tolerance,
            &format!("{what}[{axis}]"),
        );
    }
}

fn quat_z(angle: f64) -> [f64; 4] {
    quat_from_axis_angle([0.0, 0.0, 1.0], angle).expect("valid axis")
}

fn vec_bits_equal(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|axis| a[axis].to_bits() == b[axis].to_bits())
}

fn quat_bits_equal(a: [f64; 4], b: [f64; 4]) -> bool {
    (0..4).all(|axis| a[axis].to_bits() == b[axis].to_bits())
}

/// Two-triangle floor covering `[-half, half]^2` at `y = 0`, winding `+Y`.
fn floor_mesh(half: f64) -> TriangleMesh3D {
    let positions = vec![
        [-half, 0.0, -half],
        [half, 0.0, -half],
        [half, 0.0, half],
        [-half, 0.0, half],
    ];
    let indices = vec![[0, 2, 1], [0, 3, 2]];
    TriangleMesh3D::new(positions, indices).expect("valid floor mesh")
}

/// Two-triangle vertical wall in the plane `x = x` spanning `[-half, half]` in
/// `y` and `z`, winding `+X`.
fn wall_mesh_at(x: f64, half: f64) -> TriangleMesh3D {
    let positions = vec![
        [x, -half, -half],
        [x, half, -half],
        [x, half, half],
        [x, -half, half],
    ];
    let indices = vec![[0, 1, 2], [0, 2, 3]];
    TriangleMesh3D::new(positions, indices).expect("valid wall mesh")
}

/// Two-triangle vertical wall in the plane `x = 0`.
fn wall_mesh(half: f64) -> TriangleMesh3D {
    wall_mesh_at(0.0, half)
}

/// Ramp through the origin with normal `(-sin(angle), cos(angle), 0)` and
/// tangent `u = (cos(angle), sin(angle), 0)`.
fn slope_mesh(angle: f64, half_length: f64, half_width: f64) -> TriangleMesh3D {
    let (sin, cos) = angle.sin_cos();
    let u = [cos, sin, 0.0];
    let w = [0.0, 0.0, 1.0];
    let point = |along: f64, across: f64| -> [f64; 3] { add(scale(u, along), scale(w, across)) };
    let a = point(-half_length, half_width);
    let b = point(half_length, half_width);
    let c = point(half_length, -half_width);
    let d = point(-half_length, -half_width);
    TriangleMesh3D::from_triangles(&[[a, b, c], [a, c, d]]).expect("valid slope mesh")
}

fn triangle_at(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> StaticTriangle3D {
    StaticTriangle3D { a, b, c }
}

/// Standard test triangle in the `y = 0` plane: `x >= 0, z >= 0, x + z <= 2`.
fn unit_triangle() -> StaticTriangle3D {
    triangle_at([0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0])
}

fn min_x_of_box(body: &ObbBody3D) -> f64 {
    body.aabb().center[0] - body.aabb().half_extents[0]
}

fn min_x_of_capsule(body: &OrientedCapsuleBody3D) -> f64 {
    body.capsule().aabb().0[0] - body.capsule().aabb().1[0]
}

fn capsule_axis(body: &OrientedCapsuleBody3D) -> [f64; 3] {
    quat_rotate(body.orientation, [0.0, 1.0, 0.0])
}

fn min_x_of_composite(body: &OrientedCompositeBody3D) -> f64 {
    body.world_parts()
        .iter()
        .map(|shape| {
            let aabb = shape.aabb();
            aabb.center[0] - aabb.half_extents[0]
        })
        .fold(f64::INFINITY, f64::min)
}

fn box_snapshot(body: &ObbBody3D) -> ([f64; 3], [f64; 3], [f64; 4], [f64; 3], bool) {
    (
        body.center,
        body.velocity,
        body.orientation,
        body.angular_velocity,
        body.sleeping,
    )
}

fn assert_box_unchanged(before: ([f64; 3], [f64; 3], [f64; 4], [f64; 3], bool), body: &ObbBody3D) {
    assert!(vec_bits_equal(before.0, body.center), "center changed");
    assert!(vec_bits_equal(before.1, body.velocity), "velocity changed");
    assert!(
        quat_bits_equal(before.2, body.orientation),
        "orientation changed"
    );
    assert!(
        vec_bits_equal(before.3, body.angular_velocity),
        "angular velocity changed"
    );
    assert_eq!(before.4, body.sleeping, "sleeping changed");
}

struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next_f64()
    }

    fn unit_vector(&mut self) -> [f64; 3] {
        loop {
            let vector = [
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
            ];
            let length = norm(vector);
            if (0.2..=1.0).contains(&length) {
                return scale(vector, length.recip());
            }
        }
    }

    fn orientation(&mut self) -> [f64; 4] {
        let axis = self.unit_vector();
        let angle = self.range(-std::f64::consts::PI, std::f64::consts::PI);
        quat_from_axis_angle(axis, angle).expect("valid axis")
    }
}

// ---------------------------------------------------------------------------
// Mesh validation and queries
// ---------------------------------------------------------------------------

#[test]
fn mesh_validation_accepts_valid_and_rejects_malformed_meshes() {
    let floor = floor_mesh(5.0);
    assert_eq!(floor.triangle_count(), 2);
    assert_eq!(floor.vertex_count(), 4);
    assert!(!floor.is_empty());
    for index in 0..floor.triangle_count() {
        vec_close(
            floor.triangle_normal(index),
            [0.0, 1.0, 0.0],
            1e-12,
            "normal",
        );
        assert!(floor.triangle(index).normal()[1] > 0.99);
    }
    assert_eq!(floor.bounds(), ([-5.0, 0.0, -5.0], [5.0, 0.0, 5.0]));
    close(
        floor.max_triangle_extent(),
        10.0_f64.hypot(10.0),
        1e-12,
        "extent",
    );

    // from_f32 and from_triangles agree with the indexed constructor.
    let f32_mesh = TriangleMesh3D::from_f32(
        &[[-1.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 0.0, -1.0]],
        &[[0, 1, 2]],
    )
    .expect("valid f32 mesh");
    assert_eq!(f32_mesh.triangle_count(), 1);
    assert!(f32_mesh.triangle_normal(0)[1] > 0.99);
    let unindexed =
        TriangleMesh3D::from_triangles(&[[[-1.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 0.0, -1.0]]])
            .expect("valid unindexed mesh");
    assert_eq!(unindexed.triangle_count(), 1);

    // Precomputed parallel normals are accepted and normalized.
    let with_normals = TriangleMesh3D::with_normals(
        vec![[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]],
        vec![[0, 1, 2]],
        Some(vec![[0.0, 4.0, 0.0]]),
    )
    .expect("parallel normals");
    vec_close(
        with_normals.triangle_normal(0),
        [0.0, 1.0, 0.0],
        1e-12,
        "normal",
    );
    // A flipped but parallel normal is accepted as supplied.
    let flipped = TriangleMesh3D::with_normals(
        vec![[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]],
        vec![[0, 1, 2]],
        Some(vec![[0.0, -1.0, 0.0]]),
    )
    .expect("flipped parallel normal");
    vec_close(
        flipped.triangle_normal(0),
        [0.0, -1.0, 0.0],
        1e-12,
        "normal",
    );
    // Non-parallel normals are rejected.
    assert_eq!(
        TriangleMesh3D::with_normals(
            vec![[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]],
            vec![[0, 1, 2]],
            Some(vec![[1.0, 0.0, 0.0]]),
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    assert_eq!(
        TriangleMesh3D::with_normals(
            vec![[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]],
            vec![[0, 1, 2]],
            Some(vec![]),
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );

    // Empty mesh is valid and has no queries.
    let empty = TriangleMesh3D::new(vec![], vec![]).expect("empty mesh");
    assert!(empty.is_empty());
    assert!(empty.closest_point([0.0; 3]).is_none());
    assert!(empty.raycast([0.0; 3], [0.0, 1.0, 0.0], 10.0).is_none());
    assert!(empty.triangles_in_aabb([-1.0; 3], [1.0; 3]).is_empty());

    // Non-finite vertex.
    assert_eq!(
        TriangleMesh3D::new(
            vec![[0.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0], [0.0, 0.0, 1.0]],
            vec![[0, 1, 2]],
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    // Out-of-range index.
    assert_eq!(
        TriangleMesh3D::new(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            vec![[0, 1, 3]],
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    // Degenerate (collinear) triangle.
    assert_eq!(
        TriangleMesh3D::new(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
            vec![[0, 1, 2]],
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    // Duplicate index.
    assert_eq!(
        TriangleMesh3D::new(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], vec![[0, 1, 1]],),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    // Coordinate outside the bounded world.
    assert_eq!(
        TriangleMesh3D::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 0.0, MAX_MESH_COORDINATE + 1.0],
            ],
            vec![[0, 1, 2]],
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    // Axis-aligned span above the mesh extent bound.
    assert_eq!(
        TriangleMesh3D::new(
            vec![
                [-800_000.0, 0.0, 0.0],
                [800_000.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            vec![[0, 1, 2]],
        ),
        Err(OrientedTriangle3dError::InvalidMesh)
    );
    // Triangle budget.
    let big_indices = vec![[0u32, 1, 2]; MAX_MESH_TRIANGLES + 1];
    assert_eq!(
        TriangleMesh3D::new(
            vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            big_indices,
        ),
        Err(OrientedTriangle3dError::Capacity)
    );
    // Vertex budget.
    let big_positions = vec![[0.0; 3]; MAX_MESH_VERTICES + 1];
    assert_eq!(
        TriangleMesh3D::new(big_positions, vec![]),
        Err(OrientedTriangle3dError::Capacity)
    );
}

#[test]
fn mesh_closest_point_raycast_and_aabb_queries() {
    let floor = floor_mesh(5.0);
    // Interior point above one triangle.
    let closest = floor.closest_point([1.0, 2.0, 0.2]).expect("closest");
    vec_close(closest.point, [1.0, 0.0, 0.2], 1e-12, "closest");
    close(closest.distance, 2.0, 1e-12, "distance");
    assert_eq!(closest.triangle, 0);
    // The origin lies on the shared diagonal; ties prefer the lower index.
    let tie = floor.closest_point([0.0, 3.0, 0.0]).expect("closest");
    vec_close(tie.point, [0.0, 0.0, 0.0], 1e-12, "diagonal closest");
    close(tie.distance, 3.0, 1e-12, "diagonal distance");
    assert_eq!(tie.triangle, 0);
    // Outside the quad: closest point lies on the boundary.
    let outside = floor.closest_point([10.0, 1.0, 0.0]).expect("closest");
    vec_close(outside.point, [5.0, 0.0, 0.0], 1e-12, "outside closest");
    close(
        outside.distance,
        5.0_f64.hypot(1.0),
        1e-12,
        "outside distance",
    );
    // Degenerate query inputs.
    assert!(floor.closest_point([f64::NAN, 0.0, 0.0]).is_none());
    assert!(floor.closest_point([0.0, 0.0, 0.0]).is_some());

    // Downward ray hits the floor from above.
    let hit = floor
        .raycast([1.0, 2.0, 0.2], [0.0, -1.0, 0.0], 10.0)
        .expect("ray hit");
    close(hit.distance, 2.0, 1e-12, "ray distance");
    vec_close(hit.point, [1.0, 0.0, 0.2], 1e-12, "ray point");
    vec_close(hit.normal, [0.0, 1.0, 0.0], 1e-12, "ray normal");
    assert_eq!(hit.triangle, 0);
    // Direction need not be unit: same hit, world distance.
    let scaled = floor
        .raycast([1.0, 2.0, 0.2], [0.0, -3.0, 0.0], 10.0)
        .expect("ray hit");
    close(scaled.distance, 2.0, 1e-12, "scaled ray distance");
    // Ray from below: normal opposes the ray direction.
    let from_below = floor
        .raycast([1.0, -2.0, 0.2], [0.0, 1.0, 0.0], 10.0)
        .expect("ray hit");
    close(from_below.distance, 2.0, 1e-12, "below distance");
    vec_close(from_below.normal, [0.0, -1.0, 0.0], 1e-12, "below normal");
    // max_distance is inclusive; a miss above the floor is None.
    assert!(
        floor
            .raycast([1.0, 2.0, 0.2], [0.0, -1.0, 0.0], 1.999)
            .is_none()
    );
    assert!(
        floor
            .raycast([1.0, 2.0, 0.2], [0.0, -1.0, 0.0], 2.0)
            .is_some()
    );
    assert!(
        floor
            .raycast([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], 10.0)
            .is_none()
    );
    // Through the shared diagonal vertex: tie prefers triangle 0.
    let diagonal_hit = floor
        .raycast([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], 10.0)
        .expect("diagonal hit");
    assert_eq!(diagonal_hit.triangle, 0);
    close(diagonal_hit.distance, 2.0, 1e-12, "diagonal ray distance");
    // Invalid rays.
    assert!(
        floor
            .raycast([0.0, 1.0, 0.0], [0.0, 0.0, 0.0], 10.0)
            .is_none()
    );
    assert!(
        floor
            .raycast([0.0, 1.0, 0.0], [0.0, -1.0, 0.0], -1.0)
            .is_none()
    );
    assert!(
        floor
            .raycast([0.0, 1.0, 0.0], [0.0, -1.0, 0.0], f64::NAN)
            .is_none()
    );

    // AABB query returns ascending triangle indices that actually overlap.
    // Both floor triangles share the quad's bounds, so any overlap returns both
    // in ascending order.
    let near_v1 = floor.triangles_in_aabb([4.0, -1.0, -5.0], [6.0, 1.0, 0.0]);
    assert_eq!(near_v1, vec![0, 1]);
    assert!(
        floor
            .triangles_in_aabb([10.0, 1.0, 10.0], [11.0, 2.0, 11.0])
            .is_empty()
    );
    assert!(floor.overlaps_aabb([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0]));
    assert!(!floor.overlaps_aabb([10.0, 10.0, 10.0], [11.0, 11.0, 11.0]));

    // Mesh with a hole: cells without triangles do not report hits.
    let single =
        TriangleMesh3D::from_triangles(&[[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 2.0]]])
            .expect("single");
    assert!(
        single
            .raycast([5.0, 1.0, 5.0], [0.0, -1.0, 0.0], 10.0)
            .is_none()
    );
    assert!(
        single
            .raycast([0.5, 1.0, 0.5], [0.0, -1.0, 0.0], 10.0)
            .is_some()
    );
}

// ---------------------------------------------------------------------------
// Exact contacts
// ---------------------------------------------------------------------------

#[test]
fn sphere_triangle_contacts_cover_face_edge_and_vertex() {
    let triangle = unit_triangle();
    let shape = |center: [f64; 3], radius: f64| CompositeWorldShape::Sphere { center, radius };

    // Face: 0.5 gap, exact geometric values.
    close(
        sphere_triangle_gap([0.5, 1.0, 0.5], 0.5, &triangle),
        0.5,
        1e-12,
        "face gap",
    );
    assert!(!sphere_overlaps_triangle([0.5, 1.0, 0.5], 0.5, &triangle));
    assert!(sphere_triangle_contact([0.5, 1.0, 0.5], 0.5, &triangle).is_none());
    assert!(sphere_triangle_contact_with_tolerance([0.5, 1.0, 0.5], 0.5, &triangle, 0.6).is_some());
    // Touching: penetration zero, normal from sphere toward triangle (down),
    // contact point on the triangle.
    let touching = sphere_triangle_contact([0.5, 0.5, 0.5], 0.5, &triangle).expect("touch");
    vec_close(touching.normal, [0.0, -1.0, 0.0], 1e-12, "touch normal");
    assert_eq!(touching.count, 1);
    close(
        touching.points[0].penetration,
        0.0,
        1e-12,
        "touch penetration",
    );
    vec_close(
        touching.points[0].position,
        [0.5, 0.0, 0.5],
        1e-12,
        "touch point",
    );
    // Overlapping: penetration 0.25; point at the overlap midpoint.
    let overlap = sphere_triangle_contact([0.5, 0.25, 0.5], 0.5, &triangle).expect("overlap");
    vec_close(overlap.normal, [0.0, -1.0, 0.0], 1e-12, "overlap normal");
    close(
        overlap.points[0].penetration,
        0.25,
        1e-12,
        "overlap penetration",
    );
    vec_close(
        overlap.points[0].position,
        [0.5, -0.125, 0.5],
        1e-12,
        "overlap point",
    );

    // Edge: closest point on the hypotenuse x + z = 2 at (1.5, 0, 0.5).
    let edge_center = [1.5, 1.0, 0.5];
    let edge_gap = sphere_triangle_gap(edge_center, 0.5, &triangle);
    close(edge_gap, 0.5, 1e-12, "edge gap");
    let edge_contact =
        sphere_triangle_contact([1.5, 0.5, 0.5], 0.5, &triangle).expect("edge contact");
    vec_close(edge_contact.normal, [0.0, -1.0, 0.0], 1e-12, "edge normal");
    close(
        edge_contact.points[0].penetration,
        0.0,
        1e-12,
        "edge penetration",
    );

    // Vertex: closest point is (2, 0, 0).
    let vertex_center = [2.5, 1.0, -1.0];
    let vertex_radius = 1.6;
    let delta = sub([2.0, 0.0, 0.0], vertex_center);
    let distance = norm(delta);
    close(
        sphere_triangle_gap(vertex_center, vertex_radius, &triangle),
        distance - vertex_radius,
        1e-12,
        "vertex gap",
    );
    let vertex_contact =
        sphere_triangle_contact(vertex_center, vertex_radius, &triangle).expect("vertex contact");
    vec_close(
        vertex_contact.normal,
        scale(delta, distance.recip()),
        1e-12,
        "vertex normal",
    );
    close(
        vertex_contact.points[0].penetration,
        vertex_radius - distance,
        1e-12,
        "vertex penetration",
    );

    // Sphere centre on the triangle plane inside the face: deepest penetration
    // `-radius` and the normal escapes to the side the centre is on (here -Y).
    let centered = [0.5, 0.0, 0.5];
    close(
        sphere_triangle_gap(centered, 0.25, &triangle),
        -0.25,
        1e-12,
        "centered gap",
    );
    let centered_contact = sphere_triangle_contact_with_tolerance(centered, 0.25, &triangle, 1e-9)
        .expect("centered contact");
    vec_close(
        centered_contact.normal,
        [0.0, -1.0, 0.0],
        1e-12,
        "centered normal",
    );
    close(
        centered_contact.points[0].penetration,
        0.25,
        1e-12,
        "centered penetration",
    );

    // Sphere centre below the triangle plane: the normal points up toward the
    // triangle and the contact sits between the sphere surface and the plane.
    let below = [0.5, -0.1, 0.5];
    close(
        sphere_triangle_gap(below, 0.5, &triangle),
        -0.4,
        1e-12,
        "below gap",
    );
    let below_contact = sphere_triangle_contact(below, 0.5, &triangle).expect("below contact");
    vec_close(below_contact.normal, [0.0, 1.0, 0.0], 1e-12, "below normal");
    close(
        below_contact.points[0].penetration,
        0.4,
        1e-12,
        "below penetration",
    );
    vec_close(
        below_contact.points[0].position,
        [0.5, 0.2, 0.5],
        1e-12,
        "below point",
    );

    // Tolerance helpers and invalid inputs.
    let tolerance = triangle_tolerance(shape([0.5, 1.0, 0.5], 0.5), &triangle);
    assert!(tolerance > 0.0 && tolerance < 1e-10);
    let contact_tolerance = triangle_contact_tolerance(shape([0.5, 1.0, 0.5], 0.5), &triangle);
    assert!((contact_tolerance - 5e-3).abs() < 1e-9);
    assert!(triangle_contact_band(shape([0.5, 1.0, 0.5], 0.5), &triangle) > contact_tolerance);
    assert!(!sphere_triangle_gap([0.5, 1.0, 0.5], 0.0, &triangle).is_finite());
    assert!(
        sphere_triangle_contact_with_tolerance([0.5, 1.0, 0.5], 0.5, &triangle, -1.0).is_none()
    );
    let degenerate = triangle_at([0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    assert!(!sphere_triangle_gap([0.0, 1.0, 0.0], 0.5, &degenerate).is_finite());
    assert!(sphere_triangle_contact([0.0, 1.0, 0.0], 0.5, &degenerate).is_none());
}

#[test]
fn capsule_triangle_contacts_cover_flat_tilted_edge_and_crossing() {
    let triangle = unit_triangle();

    // Flat capsule parallel to the triangle face: two points at the core ends,
    // zero penetration, normals down.
    let flat =
        OrientedCapsule3::new([0.7, 0.5, 0.5], [1.0, 0.0, 0.0], 0.5, 0.5).expect("flat capsule");
    close(
        capsule_triangle_gap(flat, &triangle),
        0.0,
        1e-12,
        "flat gap",
    );
    assert!(capsule_overlaps_triangle(flat, &triangle));
    let flat_contact = capsule_triangle_contact(flat, &triangle).expect("flat contact");
    assert_eq!(flat_contact.count, 2);
    vec_close(flat_contact.normal, [0.0, -1.0, 0.0], 1e-12, "flat normal");
    let first = flat_contact.points[0];
    let second = flat_contact.points[1];
    assert!(first.position[0] < second.position[0]);
    close(first.position[0], 0.2, 1e-6, "flat first x");
    close(second.position[0], 1.2, 1e-6, "flat second x");
    close(first.position[1], 0.0, 1e-9, "flat y");
    close(first.penetration, 0.0, 1e-9, "flat penetration");
    close(second.penetration, 0.0, 1e-9, "flat penetration");

    // Penetrating flat capsule: gap = -depth and points at the overlap midpoint.
    let sunk =
        OrientedCapsule3::new([0.7, 0.4, 0.5], [1.0, 0.0, 0.0], 0.5, 0.5).expect("sunk capsule");
    close(
        capsule_triangle_gap(sunk, &triangle),
        -0.1,
        1e-12,
        "sunk gap",
    );
    let sunk_contact = capsule_triangle_contact(sunk, &triangle).expect("sunk contact");
    assert_eq!(sunk_contact.count, 2);
    close(
        sunk_contact.points[0].penetration,
        0.1,
        1e-9,
        "sunk penetration",
    );
    close(sunk_contact.points[0].position[1], -0.05, 1e-9, "sunk y");

    // Slightly tilted capsule: closest core point plus the far band end; the
    // deepest point has positive penetration.
    let tilted = OrientedCapsule3::new([0.7, 0.45, 0.5], [0.999, 0.05, 0.0], 0.5, 0.5)
        .expect("tilted capsule");
    let tilted_gap = capsule_triangle_gap(tilted, &triangle);
    assert!(
        tilted_gap < 0.0 && tilted_gap > -0.1,
        "tilted gap {tilted_gap}"
    );
    let tilted_contact = capsule_triangle_contact(tilted, &triangle).expect("tilted contact");
    assert!(tilted_contact.count >= 1);
    let deepest = tilted_contact
        .points()
        .iter()
        .map(|point| point.penetration)
        .fold(f64::NEG_INFINITY, f64::max);
    close(deepest, -tilted_gap, 1e-6, "tilted deepest penetration");
    assert!(tilted_contact.normal[1] < -0.9);

    // Edge contact: capsule core above the hypotenuse with one end near it.
    let edge =
        OrientedCapsule3::new([1.5, 0.8, 0.5], [1.0, 0.0, 0.0], 0.4, 0.2).expect("edge capsule");
    let edge_gap = capsule_triangle_gap(edge, &triangle);
    close(edge_gap, 0.6, 1e-12, "edge gap");
    assert!(!capsule_overlaps_triangle(edge, &triangle));

    // Vertex contact: capsule end above the triangle vertex (2, 0, 0).
    let vertex = OrientedCapsule3::new([3.0, 1.0, -1.0], [0.0, 0.0, 1.0], 0.5, 0.25)
        .expect("vertex capsule");
    let expected = norm(sub([2.0, 0.0, 0.0], [2.5, 1.0, -1.0])) - 0.25;
    close(
        capsule_triangle_gap(vertex, &triangle),
        expected,
        1e-12,
        "vertex gap",
    );

    // Core crossing the triangle: penetration equals the radius, the normal
    // escapes to the capsule centre's side (downward; the centre is on the
    // triangle plane so the deterministic -normal side is chosen).
    let crossing = OrientedCapsule3::new([0.5, 0.0, 0.5], [0.0, 1.0, 0.0], 1.0, 0.2)
        .expect("crossing capsule");
    close(
        capsule_triangle_gap(crossing, &triangle),
        -0.2,
        1e-12,
        "crossing gap",
    );
    let crossing_contact = capsule_triangle_contact(crossing, &triangle).expect("crossing contact");
    vec_close(
        crossing_contact.normal,
        [0.0, -1.0, 0.0],
        1e-12,
        "crossing normal",
    );
    close(
        crossing_contact.points[0].penetration,
        0.2,
        1e-12,
        "crossing penetration",
    );
    // Centre above the plane: normal points down toward the triangle.
    let above =
        OrientedCapsule3::new([0.5, 0.3, 0.5], [0.0, 1.0, 0.0], 0.6, 0.2).expect("above capsule");
    let above_contact = capsule_triangle_contact(above, &triangle).expect("above contact");
    assert!(above_contact.normal[1] < -0.9);
    close(
        above_contact.points[0].penetration,
        0.2,
        1e-9,
        "above penetration",
    );

    // Sphere-like capsule (half_segment == 0) matches the sphere contact.
    let sphere_capsule =
        OrientedCapsule3::new([0.5, 0.25, 0.5], [0.0, 1.0, 0.0], 0.0, 0.5).expect("sphere capsule");
    let sphere_contact = sphere_triangle_contact([0.5, 0.25, 0.5], 0.5, &triangle).expect("sphere");
    let capsule_contact = capsule_triangle_contact(sphere_capsule, &triangle).expect("capsule");
    assert_eq!(sphere_contact.count, capsule_contact.count);
    vec_close(
        capsule_contact.normal,
        sphere_contact.normal,
        1e-12,
        "sphere capsule normal",
    );
    close(
        capsule_contact.points[0].penetration,
        sphere_contact.points[0].penetration,
        1e-12,
        "sphere capsule penetration",
    );
}

#[test]
fn obb_triangle_contacts_cover_face_edge_vertex_and_deep_overlap() {
    let triangle = unit_triangle();

    // Face-on: unit-ish box above the triangle, bottom below the plane.
    let box_above = Obb3::new([0.5, 0.2, 0.5], [0.3; 3], quat_identity());
    close(
        obb_triangle_gap(box_above, &triangle),
        -0.1,
        1e-12,
        "face gap",
    );
    assert!(obb_overlaps_triangle(box_above, &triangle));
    let face = obb_triangle_contact(box_above, &triangle).expect("face contact");
    vec_close(face.normal, [0.0, -1.0, 0.0], 1e-12, "face normal");
    assert_eq!(face.count, 4);
    for point in face.points() {
        close(point.penetration, 0.1, 1e-9, "face penetration");
        close(point.position[1], -0.05, 1e-9, "face point y");
    }
    // Ordered lexicographically by position.
    for pair in face.points().windows(2) {
        assert!(
            (pair[0].position[0], pair[0].position[2])
                <= (pair[1].position[0], pair[1].position[2])
        );
    }

    // Separated: exact SAT gap along Y.
    let separated = Obb3::new([0.5, 0.5, 0.5], [0.3; 3], quat_identity());
    close(
        obb_triangle_gap(separated, &triangle),
        0.2,
        1e-12,
        "separated gap",
    );
    assert!(!obb_overlaps_triangle(separated, &triangle));
    assert!(obb_triangle_contact(separated, &triangle).is_none());
    assert!(
        obb_triangle_contact_with_tolerance(separated, &triangle, 0.25).is_some(),
        "inside explicit tolerance band"
    );

    // Touching: zero overlap, penetration zero.
    let touching = Obb3::new([0.5, 0.3, 0.5], [0.3; 3], quat_identity());
    close(
        obb_triangle_gap(touching, &triangle),
        0.0,
        1e-12,
        "touching gap",
    );
    let touching_contact = obb_triangle_contact(touching, &triangle).expect("touching contact");
    assert_eq!(touching_contact.count, 4);
    for point in touching_contact.points() {
        close(point.penetration, 0.0, 1e-9, "touching penetration");
        close(point.position[1], 0.0, 1e-9, "touching point y");
    }

    // Edge contact: box rotated 45 degrees about Z; its bottom Z-edge touches
    // the triangle plane at x = 0.5, z in {0.2, 0.8}.
    let edge_box = Obb3::new(
        [0.5, 0.3 * 2.0_f64.sqrt() - 0.02, 0.5],
        [0.3; 3],
        quat_z(std::f64::consts::FRAC_PI_4),
    );
    close(
        obb_triangle_gap(edge_box, &triangle),
        -0.02,
        1e-9,
        "edge gap",
    );
    let edge = obb_triangle_contact(edge_box, &triangle).expect("edge contact");
    vec_close(edge.normal, [0.0, -1.0, 0.0], 1e-9, "edge normal");
    assert_eq!(edge.count, 2);
    for point in edge.points() {
        close(point.penetration, 0.02, 1e-9, "edge penetration");
        close(point.position[0], 0.5, 1e-9, "edge x");
        close(point.position[1], -0.01, 1e-9, "edge y");
    }
    close(edge.points[0].position[2], 0.2, 1e-9, "edge first z");
    close(edge.points[1].position[2], 0.8, 1e-9, "edge second z");

    // Triangle face poking into the box: box centred at the origin, triangle
    // inside the upper half at y = 0.4. Box-face reference wins with +Y normal.
    let deep_box = Obb3::new([0.0; 3], [0.5; 3], quat_identity());
    let inside_triangle = triangle_at([0.0, 0.4, 0.0], [0.2, 0.4, 0.0], [0.0, 0.4, 0.2]);
    close(
        obb_triangle_gap(deep_box, &inside_triangle),
        -0.1,
        1e-12,
        "deep gap",
    );
    let deep = obb_triangle_contact(deep_box, &inside_triangle).expect("deep contact");
    vec_close(deep.normal, [0.0, 1.0, 0.0], 1e-12, "deep normal");
    assert_eq!(deep.count, 3);
    for point in deep.points() {
        close(point.penetration, 0.1, 1e-9, "deep penetration");
        close(point.position[1], 0.45, 1e-9, "deep point y");
    }

    // Triangle passing through the box interior: all axis overlaps tie at
    // 0.5, so the deterministic tie-break keeps the first box face (+X) and
    // clips the triangle to that face rectangle with penetration 0.5.
    let through_box = Obb3::new([0.0; 3], [0.5; 3], quat_identity());
    let crossing_triangle = triangle_at([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 2.0]);
    close(
        obb_triangle_gap(through_box, &crossing_triangle),
        -0.5,
        1e-12,
        "through gap",
    );
    let through = obb_triangle_contact(through_box, &crossing_triangle).expect("through contact");
    vec_close(through.normal, [1.0, 0.0, 0.0], 1e-12, "through normal");
    assert_eq!(through.count, 2);
    for point in through.points() {
        close(point.penetration, 0.5, 1e-9, "through penetration");
        close(point.position[0], 0.25, 1e-9, "through point x");
        close(point.position[1], 0.0, 1e-9, "through point y");
    }

    // Triangle vertex poking a box corner from outside: fallback candidates
    // must still find a contact.
    let corner_box = Obb3::new([0.0; 3], [0.5; 3], quat_z(0.5));
    let poke = triangle_at([0.7, 0.1, 0.1], [0.9, 0.1, 0.1], [0.7, 0.1, 0.3]);
    let poke_gap = obb_triangle_gap(corner_box, &poke);
    if poke_gap <= 0.0 {
        let contact = obb_triangle_contact(corner_box, &poke).expect("corner contact");
        assert!(contact.count >= 1);
        assert!((norm(contact.normal) - 1.0).abs() < 1e-9);
    }

    // Yaw about the vertical axis: the box rests on its bottom face on the
    // plane, keeps the plane normal and has the vertical separation as gap.
    let yaw = quat_from_axis_angle([0.0, 1.0, 0.0], 0.7).expect("yaw");
    let yawed = Obb3::new([0.5, 0.5, 0.5], [0.2, 0.3, 0.25], yaw);
    close(obb_triangle_gap(yawed, &triangle), 0.2, 1e-12, "yawed gap");
    let yawed_contact = obb_triangle_contact(
        Obb3::new([0.5, 0.3 - 0.01, 0.5], [0.2, 0.3, 0.25], yaw),
        &triangle,
    )
    .expect("yawed contact");
    vec_close(yawed_contact.normal, [0.0, -1.0, 0.0], 1e-9, "yawed normal");
    assert_eq!(yawed_contact.count, 4);
    for point in yawed_contact.points() {
        close(point.penetration, 0.01, 1e-9, "yawed penetration");
        close(point.position[1], -0.005, 1e-9, "yawed point y");
    }

    // Edge-edge SAT feature: a box rotated 45 degrees about Y near the edge
    // x = 0 of a large triangle. The vertical overlap is 0.3 and the box-face
    // overlaps are larger, while the cross product of the box's vertical edge
    // and the triangle edge along Z gives the minimum overlap 0.2071. The
    // manifold is the closest pair of the box support edge and the triangle
    // edge, with normal +X pointing from box toward triangle.
    let edge_mesh =
        TriangleMesh3D::from_triangles(&[[[0.0, 0.0, -5.0], [0.0, 0.0, 5.0], [10.0, 0.0, 0.0]]])
            .expect("edge mesh");
    let edge_edge_box = Obb3::new(
        [-0.5, 0.2, 0.5],
        [0.5; 3],
        quat_from_axis_angle([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_4).expect("yaw"),
    );
    let expected_overlap = 0.5 * 2.0_f64.sqrt() + 5.0 - 5.5;
    close(
        obb_mesh_gap(edge_edge_box, &edge_mesh),
        -expected_overlap,
        1e-9,
        "edge-edge SAT gap",
    );
    let edge_edge_contacts = obb_mesh_contacts(edge_edge_box, &edge_mesh);
    assert_eq!(edge_edge_contacts.len(), 1);
    let edge_edge = edge_edge_contacts[0].manifold;
    vec_close(edge_edge.normal, [1.0, 0.0, 0.0], 1e-9, "edge-edge normal");
    assert_eq!(edge_edge.count, 1);
    close(
        edge_edge.points[0].penetration,
        expected_overlap,
        1e-9,
        "edge-edge penetration",
    );
    vec_close(
        edge_edge.points[0].position,
        [0.5 * (0.5 * 2.0_f64.sqrt() - 0.5), 0.0, 0.5],
        1e-9,
        "edge-edge position",
    );
}

#[test]
fn composite_and_mesh_level_contacts_are_deterministic() {
    let floor = floor_mesh(5.0);

    // Composite with a box part and a horizontal capsule part; both penetrate
    // the floor by 0.01. The box sits entirely in triangle 0's half-plane
    // (x >= z); the capsule crosses the shared diagonal.
    let capsule_orientation = quat_z(-std::f64::consts::FRAC_PI_2);
    let parts = vec![
        CompositePart::box_at([0.5, 0.19, 0.0], [0.2; 3], 1.0, 0.0, 0.5).expect("box part"),
        CompositePart::capsule(
            [0.8, 0.14, 0.8],
            capsule_orientation,
            0.3,
            0.15,
            0.5,
            0.0,
            0.5,
        )
        .expect("capsule part"),
    ];
    let composite = OrientedCompositeBody3D::from_parts(parts.clone(), [0.0; 3], quat_identity())
        .expect("composite");
    close(
        composite_mesh_gap(&composite, &floor),
        -0.01,
        1e-9,
        "composite gap",
    );
    assert!(composite_overlaps_mesh(&composite, &floor));
    let contacts = composite_mesh_contacts(&composite, &floor);
    assert_eq!(contacts.len(), 3);
    // Part-major then triangle order.
    let mut last = (0usize, 0usize);
    for contact in &contacts {
        let key = (contact.part.expect("part index"), contact.triangle);
        assert!(key >= last, "contacts not ordered: {last:?} then {key:?}");
        last = key;
        assert!((norm(contact.manifold.normal) - 1.0).abs() < 1e-9);
        assert!(contact.manifold.count >= 1);
    }
    // Box part is entirely in triangle 0's half-plane (x >= z): 4 points.
    let box_part_contacts: Vec<_> = contacts
        .iter()
        .filter(|contact| contact.part == Some(0))
        .collect();
    assert_eq!(box_part_contacts.len(), 1);
    assert_eq!(box_part_contacts[0].triangle, 0);
    assert_eq!(box_part_contacts[0].manifold.count, 4);
    for point in box_part_contacts[0].manifold.points() {
        close(point.penetration, 0.01, 1e-9, "box part penetration");
        close(point.position[1], -0.005, 1e-9, "box part y");
    }
    // Explicit per-triangle contacts agree with the mesh-level list: both
    // parts touch triangle 0 (box 4 points, capsule 2 points).
    let single_triangle = composite_triangle_contacts(&composite, &floor.triangle(0), 1e-3);
    assert_eq!(single_triangle.len(), 2);
    assert_eq!(single_triangle[0].part, 0);
    assert_eq!(single_triangle[0].manifold.count, 4);
    assert_eq!(single_triangle[1].part, 1);
    assert_eq!(single_triangle[1].manifold.count, 2);
    // Capsule part lies across the diagonal: contacts on both triangles.
    let capsule_part_contacts: Vec<_> = contacts
        .iter()
        .filter(|contact| contact.part == Some(1))
        .collect();
    assert_eq!(capsule_part_contacts.len(), 2);
    assert_eq!(capsule_part_contacts[0].triangle, 0);
    assert_eq!(capsule_part_contacts[1].triangle, 1);
    assert_eq!(capsule_part_contacts[0].manifold.count, 2);
    assert_eq!(capsule_part_contacts[1].manifold.count, 2);
    for contact in &capsule_part_contacts {
        for point in contact.manifold.points() {
            close(point.penetration, 0.01, 1e-6, "capsule part penetration");
            close(point.position[1], -0.005, 1e-6, "capsule part y");
            close(point.position[2], 0.8, 1e-4, "capsule part z");
        }
    }

    // Composite gap is the minimum over parts; moving one part off the mesh
    // leaves the other part in contact.
    let lifted_parts = vec![
        CompositePart::box_at([0.5, 2.19, 0.0], [0.2; 3], 1.0, 0.0, 0.5).expect("box part"),
        parts[1],
    ];
    let lifted = OrientedCompositeBody3D::from_parts(lifted_parts, [0.0; 3], quat_identity())
        .expect("lifted composite");
    close(
        composite_mesh_gap(&lifted, &floor),
        -0.01,
        1e-9,
        "lifted gap",
    );
    let lifted_contacts = composite_mesh_contacts(&lifted, &floor);
    assert_eq!(lifted_contacts.len(), 2);
    assert!(
        lifted_contacts
            .iter()
            .all(|contact| contact.part == Some(1))
    );

    // Mesh-level sphere contacts and overlaps.
    let shape = CompositeWorldShape::Sphere {
        center: [1.0, 0.3, 0.2],
        radius: 0.5,
    };
    close(
        shape_mesh_gap(shape, &floor),
        -0.2,
        1e-12,
        "sphere mesh gap",
    );
    assert!(shape_overlaps_mesh(shape, &floor));
    assert!(sphere_overlaps_mesh([1.0, 0.3, 0.2], 0.5, &floor));
    let sphere_contacts = sphere_mesh_contacts([1.0, 0.3, 0.2], 0.5, &floor);
    assert_eq!(sphere_contacts.len(), 1);
    assert_eq!(sphere_contacts[0].triangle, 0);
    assert_eq!(sphere_contacts[0].part, None);
    close(
        sphere_contacts[0].manifold.points[0].penetration,
        0.2,
        1e-12,
        "mesh penetration",
    );

    // Explicit tolerance band picks up a resting gap.
    let above = [1.0, 0.7, 0.2];
    close(
        shape_mesh_gap(
            CompositeWorldShape::Sphere {
                center: above,
                radius: 0.5,
            },
            &floor,
        ),
        0.2,
        1e-12,
        "above gap",
    );
    assert!(sphere_mesh_contacts(above, 0.5, &floor).is_empty());
    assert!(!sphere_overlaps_mesh(above, 0.5, &floor));
    let banded = sphere_mesh_contacts_with_tolerance(above, 0.5, &floor, 0.25);
    assert_eq!(banded.len(), 1);
    close(
        banded[0].manifold.points[0].penetration,
        -0.2,
        1e-12,
        "band penetration",
    );
    vec_close(
        banded[0].manifold.points[0].position,
        [1.0, 0.1, 0.2],
        1e-12,
        "band point",
    );

    // Capsule and OBB mesh-level contacts/gaps.
    let capsule =
        OrientedCapsule3::new([0.7, 0.3, 0.2], [1.0, 0.0, 0.0], 0.4, 0.25).expect("capsule");
    close(
        capsule_mesh_gap(capsule, &floor),
        0.05,
        1e-12,
        "capsule mesh gap",
    );
    assert!(!capsule_overlaps_mesh(capsule, &floor));
    let capsule_contacts = capsule_mesh_contacts(capsule, &floor);
    assert!(capsule_contacts.is_empty());
    // Overlapping capsule: one contact manifold on triangle 0.
    let overlapping =
        OrientedCapsule3::new([0.9, 0.2, 0.1], [1.0, 0.0, 0.0], 0.4, 0.25).expect("capsule");
    close(
        capsule_mesh_gap(overlapping, &floor),
        -0.05,
        1e-12,
        "overlapping capsule gap",
    );
    assert!(capsule_overlaps_mesh(overlapping, &floor));
    let capsule_contacts = capsule_mesh_contacts(overlapping, &floor);
    assert_eq!(capsule_contacts.len(), 1);
    assert_eq!(capsule_contacts[0].triangle, 0);
    let obb = Obb3::new([1.0, 0.2, 0.2], [0.3; 3], quat_identity());
    close(obb_mesh_gap(obb, &floor), -0.1, 1e-12, "obb mesh gap");
    assert!(obb_overlaps_mesh(obb, &floor));
    let obb_contacts = obb_mesh_contacts(obb, &floor);
    assert_eq!(obb_contacts.len(), 1);
    assert_eq!(obb_contacts[0].triangle, 0);
    assert_eq!(obb_contacts[0].manifold.count, 4);
    // OBB straddling both triangles produces two manifold entries ordered by
    // triangle index.
    let straddling = Obb3::new([0.0, 0.2, 0.0], [0.5, 0.3, 0.5], quat_identity());
    let straddling_contacts = obb_mesh_contacts(straddling, &floor);
    assert_eq!(straddling_contacts.len(), 2);
    assert_eq!(straddling_contacts[0].triangle, 0);
    assert_eq!(straddling_contacts[1].triangle, 1);
    assert!(straddling_contacts[0].manifold.count >= 1);
    assert!(straddling_contacts[1].manifold.count >= 1);
}

// ---------------------------------------------------------------------------
// Solver stepping
// ---------------------------------------------------------------------------

#[test]
fn solver_bodies_rest_and_sleep_on_mesh_floor() {
    let mesh = floor_mesh(8.0);
    let mut boxes =
        [
            ObbBody3D::new_oriented([-3.0, 0.4, 0.2], [0.25; 3], quat_z(0.25), 1.0, 0.0, 0.6)
                .expect("box"),
        ];
    let mut capsules =
        [
            OrientedCapsuleBody3D::new([-1.0, 0.5, 0.2], [1.0, 0.0, 0.0], 0.4, 0.25, 1.0, 0.0, 0.6)
                .expect("capsule"),
        ];
    let mut spheres = [SphereBody3D::new([1.0, 0.5, 0.2], 0.3, 1.0, 0.0, 0.6).expect("sphere")];
    let mut composites = [OrientedCompositeBody3D::from_parts(
        vec![
            CompositePart::box_at([-0.3, 0.0, 0.0], [0.2; 3], 1.0, 0.0, 0.6).expect("part"),
            CompositePart::box_at([0.3, 0.0, 0.0], [0.2; 3], 1.0, 0.0, 0.6).expect("part"),
        ],
        [3.0, 0.35, 0.2],
        quat_identity(),
    )
    .expect("composite")];

    let gravity = [0.0, -9.81, 0.0];
    for _ in 0..900 {
        step_oriented_bodies_against_mesh_3d(
            MeshBodies3D {
                boxes: &mut boxes,
                capsules: &mut capsules,
                spheres: &mut spheres,
                composites: &mut composites,
            },
            &mesh,
            gravity,
            1.0 / 120.0,
            12,
        )
        .expect("step");
    }
    assert!(boxes[0].sleeping, "box should sleep");
    assert!(capsules[0].sleeping, "capsule should sleep");
    assert!(spheres[0].sleeping, "sphere should sleep");
    assert!(composites[0].sleeping, "composite should sleep");
    close(boxes[0].center[1], 0.25, 0.03, "box rest height");
    close(capsules[0].center[1], 0.25, 0.03, "capsule rest height");
    close(spheres[0].center[1], 0.3, 0.03, "sphere rest height");
    close(composites[0].center[1], 0.2, 0.03, "composite rest height");
    // Bodies stayed near their drop columns and have no residual motion.
    close(boxes[0].center[0], -3.0, 0.15, "box x");
    close(capsules[0].center[0], -1.0, 0.15, "capsule x");
    close(spheres[0].center[0], 1.0, 0.15, "sphere x");
    close(composites[0].center[0], 3.0, 0.15, "composite x");
    for body in &boxes {
        assert_eq!(body.velocity, [0.0; 3]);
        assert_eq!(body.angular_velocity, [0.0; 3]);
    }
    for body in &capsules {
        assert_eq!(body.velocity, [0.0; 3]);
        assert_eq!(body.angular_velocity, [0.0; 3]);
    }
    for body in &spheres {
        assert_eq!(body.velocity, [0.0; 3]);
        assert_eq!(body.angular_velocity, [0.0; 3]);
    }
    for body in &composites {
        assert_eq!(body.velocity, [0.0; 3]);
        assert_eq!(body.angular_velocity, [0.0; 3]);
    }
    // Sleeping bodies keep their pose across further steps.
    let before = boxes[0].center;
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut boxes,
            capsules: &mut capsules,
            spheres: &mut spheres,
            composites: &mut composites,
        },
        &mesh,
        gravity,
        1.0 / 120.0,
        12,
    )
    .expect("step");
    assert!(vec_bits_equal(before, boxes[0].center));
    assert!(boxes[0].sleeping);
}

fn slope_box(angle: f64, friction: f64) -> (TriangleMesh3D, ObbBody3D) {
    let (sin, cos) = angle.sin_cos();
    let normal = [-sin, cos, 0.0];
    let mesh = slope_mesh(angle, 6.0, 4.0);
    let center = scale(normal, 0.2);
    let body = ObbBody3D::new_oriented(center, [0.2; 3], quat_z(angle), 1.0, 0.0, friction)
        .expect("slope box");
    (mesh, body)
}

#[test]
fn solver_friction_on_slope_holds_high_friction_and_slides_low_friction() {
    let angle = 20.0_f64.to_radians();
    let (sin, cos) = angle.sin_cos();
    let uphill = [cos, sin, 0.0];
    let gravity = [0.0, -9.81, 0.0];
    let dt = 1.0 / 120.0;

    // High friction (0.8 > tan 20 deg): the box holds its position and sleeps.
    let (mesh, mut high) = slope_box(angle, 0.8);
    let start = high.center;
    let mut high_boxes = [high];
    for _ in 0..360 {
        step_oriented_bodies_against_mesh_3d(
            MeshBodies3D {
                boxes: &mut high_boxes,
                ..Default::default()
            },
            &mesh,
            gravity,
            dt,
            16,
        )
        .expect("high friction step");
    }
    high = high_boxes[0];
    let hold_displacement = dot(sub(high.center, start), uphill);
    assert!(
        hold_displacement.abs() < 0.08,
        "high-friction box slid by {hold_displacement}"
    );
    assert!(high.sleeping, "high-friction box should sleep on the slope");
    close(high.center[1], start[1], 0.05, "high-friction height");

    // Low friction (0.05 < tan 20 deg): the box slides downhill.
    let (mesh, mut low) = slope_box(angle, 0.05);
    let start = low.center;
    let mut low_boxes = [low];
    for _ in 0..120 {
        step_oriented_bodies_against_mesh_3d(
            MeshBodies3D {
                boxes: &mut low_boxes,
                ..Default::default()
            },
            &mesh,
            gravity,
            dt,
            16,
        )
        .expect("low friction step");
    }
    low = low_boxes[0];
    let slide = dot(sub(low.center, start), uphill);
    assert!(
        slide < -0.2,
        "low-friction box should slide downhill, got {slide}"
    );
    assert!(
        dot(low.velocity, uphill) < -0.2,
        "low-friction box velocity should point downhill: {:?}",
        low.velocity
    );
}

#[test]
fn solver_restitution_bounces_elastic_and_settles_inelastic_spheres() {
    let mesh = floor_mesh(5.0);
    let dt = 1.0 / 240.0;
    let gravity = [0.0, -9.81, 0.0];
    let start_y = 2.0;
    let radius = 0.25;

    let mut elastic =
        [SphereBody3D::new([0.5, start_y, 0.2], radius, 1.0, 0.6, 0.0).expect("sphere")];
    let mut inelastic =
        [SphereBody3D::new([1.5, start_y, 0.2], radius, 1.0, 0.0, 0.0).expect("sphere")];

    let mut elastic_min_y = f64::INFINITY;
    let mut elastic_peak_after_contact = 0.0_f64;
    let mut elastic_contacted = false;
    let mut elastic_max_upward_speed = 0.0_f64;
    let mut inelastic_peak_after_contact = 0.0_f64;
    let mut inelastic_contacted = false;

    for _ in 0..720 {
        step_oriented_bodies_against_mesh_3d(
            MeshBodies3D {
                spheres: &mut elastic,
                ..Default::default()
            },
            &mesh,
            gravity,
            dt,
            8,
        )
        .expect("elastic step");
        step_oriented_bodies_against_mesh_3d(
            MeshBodies3D {
                spheres: &mut inelastic,
                ..Default::default()
            },
            &mesh,
            gravity,
            dt,
            8,
        )
        .expect("inelastic step");
        let e = &elastic[0];
        elastic_min_y = elastic_min_y.min(e.center[1]);
        if e.center[1] < radius + 0.01 {
            elastic_contacted = true;
        }
        if elastic_contacted {
            elastic_peak_after_contact = elastic_peak_after_contact.max(e.center[1]);
            elastic_max_upward_speed = elastic_max_upward_speed.max(e.velocity[1]);
        }
        let i = &inelastic[0];
        if i.center[1] < radius + 0.01 {
            inelastic_contacted = true;
        }
        if inelastic_contacted {
            inelastic_peak_after_contact = inelastic_peak_after_contact.max(i.center[1]);
        }
        assert!(elastic_min_y >= radius - 0.06, "elastic sphere sank");
        assert!(i.center[1] >= radius - 0.06, "inelastic sphere sank");
    }

    assert!(elastic_contacted && inelastic_contacted);
    // Drop of 1.75 m with restitution 0.6 rebounds to about e^2 * 1.75 =
    // 0.63 m above the floor.
    close(
        elastic_peak_after_contact,
        radius + 1.75 * 0.36,
        0.15,
        "elastic rebound height",
    );
    assert!(
        elastic_max_upward_speed > 2.5,
        "elastic sphere should bounce upward, max speed {elastic_max_upward_speed}"
    );
    assert!(
        inelastic_peak_after_contact < radius + 0.12,
        "inelastic sphere should not rebound: {inelastic_peak_after_contact}"
    );
    // Both eventually rest and sleep.
    assert!(
        elastic[0].sleeping,
        "elastic sphere should eventually sleep"
    );
    assert!(inelastic[0].sleeping, "inelastic sphere should sleep");
    close(elastic[0].center[1], radius, 0.03, "elastic rest height");
    close(
        inelastic[0].center[1],
        radius,
        0.03,
        "inelastic rest height",
    );
}

#[test]
fn solver_projects_penetration_and_wakes_on_velocity() {
    let mesh = floor_mesh(5.0);
    // Box dropped halfway into the floor with zero gravity and velocity.
    let mut boxes = [ObbBody3D::new([0.5, 0.1, 0.2], [0.2; 3], 1.0, 0.0, 0.5).expect("box")];
    let report = obb_mesh_gap(boxes[0].obb(), &mesh);
    close(report, -0.1, 1e-12, "initial gap");
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut boxes,
            ..Default::default()
        },
        &mesh,
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .expect("projection step");
    close(boxes[0].center[1], 0.2, 1e-9, "projected height");
    assert!(obb_mesh_gap(boxes[0].obb(), &mesh) >= -1e-9);
    assert!(boxes[0].sleeping, "zero-gravity supported box sleeps");

    // Velocity change above the sleep threshold wakes the body and moves it.
    boxes[0].velocity = [0.0, 3.0, 0.0];
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut boxes,
            ..Default::default()
        },
        &mesh,
        [0.0; 3],
        1.0 / 60.0,
        8,
    )
    .expect("wake step");
    assert!(!boxes[0].sleeping, "box should wake");
    assert!(boxes[0].center[1] > 0.2 + 0.04, "box should move upward");
    close(boxes[0].velocity[1], 3.0, 1e-9, "free upward velocity");
}

#[test]
fn composite_off_centre_com_orbits_about_com() {
    // A composite whose centre of mass is offset from its authoring origin:
    // with no forces and pure angular velocity the centre of mass must stay put
    // while the body origin orbits it.
    let empty = TriangleMesh3D::new(vec![], vec![]).expect("empty mesh");
    let parts =
        vec![CompositePart::box_at([0.4, 0.0, 0.0], [0.1; 3], 1.0, 0.0, 0.5).expect("part")];
    let mut composites = [
        OrientedCompositeBody3D::from_parts(parts, [0.0; 3], quat_identity()).expect("composite"),
    ];
    assert!(vec_close_silent(
        composites[0].center_of_mass_local(),
        [0.4, 0.0, 0.0],
        1e-12
    ));
    composites[0].angular_velocity = [0.0, 0.0, 2.0];
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            composites: &mut composites,
            ..Default::default()
        },
        &empty,
        [0.0; 3],
        0.1,
        4,
    )
    .expect("step");
    let angle = 0.2_f64;
    vec_close(
        composites[0].center_of_mass_world(),
        [0.4, 0.0, 0.0],
        1e-12,
        "centre of mass stays put",
    );
    vec_close(
        composites[0].center,
        [0.4 - 0.4 * angle.cos(), -0.4 * angle.sin(), 0.0],
        1e-12,
        "origin orbits the centre of mass",
    );
    close(
        composites[0].angular_velocity[2],
        2.0,
        1e-12,
        "omega unchanged",
    );
    assert!(!composites[0].sleeping);
}

fn vec_close_silent(actual: [f64; 3], expected: [f64; 3], tolerance: f64) -> bool {
    (0..3).all(|axis| (actual[axis] - expected[axis]).abs() <= tolerance)
}

fn distance_to_shape(point: [f64; 3], shape: CompositeWorldShape) -> f64 {
    match shape {
        CompositeWorldShape::Box(obb) => point_obb_distance_3d(point, obb),
        CompositeWorldShape::Capsule(capsule) => point_capsule_distance_3d(point, capsule),
        CompositeWorldShape::Sphere { center, radius } => {
            (norm(sub(point, center)) - radius).max(0.0)
        }
    }
}

#[test]
fn solver_repeat_is_bitwise_deterministic() {
    let build = || {
        let mesh = floor_mesh(8.0);
        let boxes =
            [
                ObbBody3D::new_oriented([-3.0, 0.6, 0.2], [0.25; 3], quat_z(0.3), 1.0, 0.4, 0.5)
                    .expect("box"),
            ];
        let capsules = [OrientedCapsuleBody3D::new(
            [-1.0, 0.7, 0.2],
            [0.3, 0.9, 0.2],
            0.4,
            0.2,
            1.0,
            0.3,
            0.5,
        )
        .expect("capsule")];
        let spheres = [SphereBody3D::new([1.0, 0.7, 0.2], 0.25, 1.0, 0.6, 0.4).expect("sphere")];
        let composites = [OrientedCompositeBody3D::from_parts(
            vec![
                CompositePart::box_at([-0.3, 0.0, 0.0], [0.2; 3], 1.0, 0.2, 0.5).expect("part"),
                CompositePart::capsule_at([0.3, 0.0, 0.0], 0.2, 0.15, 1.0, 0.2, 0.5).expect("part"),
            ],
            [3.0, 0.8, 0.2],
            quat_z(0.2),
        )
        .expect("composite")];
        (
            mesh,
            boxes.to_vec(),
            capsules.to_vec(),
            spheres.to_vec(),
            composites.to_vec(),
        )
    };
    let run = |continuous: bool| {
        let (mesh, mut boxes, mut capsules, mut spheres, mut composites) = build();
        for _ in 0..90 {
            let bodies = MeshBodies3D {
                boxes: &mut boxes,
                capsules: &mut capsules,
                spheres: &mut spheres,
                composites: &mut composites,
            };
            if continuous {
                step_oriented_bodies_against_mesh_3d_ccd(
                    bodies,
                    &mesh,
                    [0.0, -9.81, 0.0],
                    1.0 / 60.0,
                    10,
                )
                .expect("ccd step");
            } else {
                step_oriented_bodies_against_mesh_3d(
                    bodies,
                    &mesh,
                    [0.0, -9.81, 0.0],
                    1.0 / 60.0,
                    10,
                )
                .expect("discrete step");
            }
        }
        (mesh, boxes, capsules, spheres, composites)
    };
    for continuous in [false, true] {
        let (_, first_boxes, first_capsules, first_spheres, first_composites) = run(continuous);
        let (_, second_boxes, second_capsules, second_spheres, second_composites) = run(continuous);
        for (left, right) in first_boxes.iter().zip(&second_boxes) {
            assert!(vec_bits_equal(left.center, right.center), "box center");
            assert!(
                vec_bits_equal(left.velocity, right.velocity),
                "box velocity"
            );
            assert!(
                quat_bits_equal(left.orientation, right.orientation),
                "box orientation"
            );
            assert!(
                vec_bits_equal(left.angular_velocity, right.angular_velocity),
                "box angular velocity"
            );
            assert_eq!(left.sleeping, right.sleeping);
        }
        for (left, right) in first_capsules.iter().zip(&second_capsules) {
            assert!(vec_bits_equal(left.center, right.center), "capsule center");
            assert!(
                vec_bits_equal(left.velocity, right.velocity),
                "capsule velocity"
            );
            assert!(vec_bits_equal(left.axis, right.axis), "capsule axis");
            assert!(
                quat_bits_equal(left.orientation, right.orientation),
                "capsule orientation"
            );
            assert!(
                vec_bits_equal(left.angular_velocity, right.angular_velocity),
                "capsule angular velocity"
            );
            assert_eq!(left.sleeping, right.sleeping);
        }
        for (left, right) in first_spheres.iter().zip(&second_spheres) {
            assert!(vec_bits_equal(left.center, right.center), "sphere center");
            assert!(
                vec_bits_equal(left.velocity, right.velocity),
                "sphere velocity"
            );
            assert!(
                quat_bits_equal(left.orientation, right.orientation),
                "sphere orientation"
            );
            assert_eq!(left.sleeping, right.sleeping);
        }
        for (left, right) in first_composites.iter().zip(&second_composites) {
            assert!(
                vec_bits_equal(left.center, right.center),
                "composite center"
            );
            assert!(
                vec_bits_equal(left.velocity, right.velocity),
                "composite velocity"
            );
            assert!(
                quat_bits_equal(left.orientation, right.orientation),
                "composite orientation"
            );
            assert!(
                vec_bits_equal(left.angular_velocity, right.angular_velocity),
                "composite angular velocity"
            );
            assert_eq!(left.sleeping, right.sleeping);
        }
    }
}

// ---------------------------------------------------------------------------
// Conservative CCD
// ---------------------------------------------------------------------------

#[test]
fn ccd_translating_bodies_and_falling_shapes_do_not_tunnel() {
    let wall = wall_mesh(6.0);
    let dt = 1.0 / 60.0;
    let mut boxes = [ObbBody3D::new([1.5, 0.0, 0.0], [0.2; 3], 1.0, 0.0, 0.3).expect("box")];
    let mut capsules =
        [
            OrientedCapsuleBody3D::new([1.5, 1.5, 0.0], [0.0, 0.0, 1.0], 0.5, 0.05, 1.0, 0.0, 0.3)
                .expect("capsule"),
        ];
    let mut spheres = [SphereBody3D::new([1.5, -1.5, 0.0], 0.15, 1.0, 0.0, 0.3).expect("sphere")];
    let mut composites = [OrientedCompositeBody3D::from_parts(
        vec![
            CompositePart::box_at([-0.2, 0.0, 0.0], [0.2; 3], 1.0, 0.0, 0.3).expect("part"),
            CompositePart::box_at([0.2, 0.0, 0.0], [0.2; 3], 1.0, 0.0, 0.3).expect("part"),
        ],
        [1.5, 3.0, 0.0],
        quat_identity(),
    )
    .expect("composite")];
    for body in &mut boxes {
        body.velocity = [-100.0, 0.0, 0.0];
    }
    for body in &mut capsules {
        body.velocity = [-100.0, 0.0, 0.0];
    }
    for body in &mut spheres {
        body.velocity = [-100.0, 0.0, 0.0];
    }
    for body in &mut composites {
        body.velocity = [-100.0, 0.0, 0.0];
    }
    step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            boxes: &mut boxes,
            capsules: &mut capsules,
            spheres: &mut spheres,
            composites: &mut composites,
        },
        &wall,
        [0.0; 3],
        dt,
        10,
    )
    .expect("ccd step");

    // Every body stopped on the +X side of the wall.
    assert!(
        boxes[0].center[0] > 0.1,
        "box tunneled: x={}",
        boxes[0].center[0]
    );
    assert!(min_x_of_box(&boxes[0]) > -0.02, "box penetrated the wall");
    assert!(boxes[0].velocity[0] >= -0.01, "box kept moving into wall");
    assert!(
        capsules[0].center[0] > 0.02,
        "capsule tunneled: x={}",
        capsules[0].center[0]
    );
    assert!(
        min_x_of_capsule(&capsules[0]) > -0.02,
        "capsule penetrated the wall"
    );
    assert!(capsules[0].velocity[0] >= -0.01);
    assert!(
        spheres[0].center[0] > 0.08,
        "sphere tunneled: x={}",
        spheres[0].center[0]
    );
    assert!(
        spheres[0].center[0] - 0.15 > -0.02,
        "sphere penetrated the wall"
    );
    assert!(spheres[0].velocity[0] >= -0.01);
    assert!(
        composites[0].center[0] > 0.2,
        "composite tunneled: x={}",
        composites[0].center[0]
    );
    assert!(
        min_x_of_composite(&composites[0]) > -0.02,
        "composite penetrated the wall: {}",
        min_x_of_composite(&composites[0])
    );
    assert!(composites[0].velocity[0] >= -0.01);

    // Non-CCD discrete stepping tunnels the same box through the wall,
    // confirming the scenario actually exercises continuous collision detection.
    let mut discrete_box = [ObbBody3D::new([1.5, 0.0, 0.0], [0.2; 3], 1.0, 0.0, 0.3).expect("box")];
    discrete_box[0].velocity = [-100.0, 0.0, 0.0];
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut discrete_box,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        10,
    )
    .expect("discrete step");
    assert!(
        discrete_box[0].center[0] < 0.0,
        "discrete step should tunnel in this scenario, got x={}",
        discrete_box[0].center[0]
    );

    // Fast falling sphere and capsule onto a floor mesh.
    let floor = floor_mesh(6.0);
    let mut falling_sphere =
        [SphereBody3D::new([0.5, 5.0, 0.2], 0.25, 1.0, 0.0, 0.2).expect("sphere")];
    falling_sphere[0].velocity = [0.0, -400.0, 0.0];
    let mut falling_capsule =
        [
            OrientedCapsuleBody3D::new([1.5, 5.0, 0.2], [0.0, 1.0, 0.0], 0.3, 0.1, 1.0, 0.0, 0.2)
                .expect("capsule"),
        ];
    falling_capsule[0].velocity = [0.0, -300.0, 0.0];
    step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            spheres: &mut falling_sphere,
            capsules: &mut falling_capsule,
            ..Default::default()
        },
        &floor,
        [0.0; 3],
        dt,
        10,
    )
    .expect("falling ccd step");
    close(
        falling_sphere[0].center[1],
        0.25,
        0.03,
        "falling sphere rest height",
    );
    assert!(
        falling_sphere[0].velocity[1] >= -0.01,
        "falling sphere kept falling"
    );
    // Capsule is vertical: half_segment + radius = 0.4.
    close(
        falling_capsule[0].center[1],
        0.4,
        0.03,
        "falling capsule rest height",
    );
    assert!(
        falling_capsule[0].velocity[1] >= -0.01,
        "falling capsule kept falling"
    );
}

#[test]
fn ccd_spinning_box_and_capsule_do_not_tunnel_through_thin_wall() {
    let wall = wall_mesh(6.0);
    let dt = 1.0 / 60.0;
    let omega = std::f64::consts::PI / dt; // half turn per tick

    // Spinning long box: starts and ends with its thin side facing the wall,
    // but sweeps its long axis through the wall mid-tick.
    let make_box = || {
        let mut body = ObbBody3D::new_oriented(
            [0.62, 0.0, 0.0],
            [0.7, 0.05, 0.2],
            quat_z(std::f64::consts::FRAC_PI_2),
            2.0,
            0.0,
            0.4,
        )
        .expect("spinning box");
        body.angular_velocity = [0.0, 0.0, omega];
        body
    };
    let mut spinning_box = [make_box()];
    let initial_omega = spinning_box[0].angular_velocity;
    step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            boxes: &mut spinning_box,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        12,
    )
    .expect("spinning box ccd step");
    assert!(
        (spinning_box[0].angular_velocity[2] - initial_omega[2]).abs() > 1.0,
        "spinning box should have hit the wall, omega={:?}",
        spinning_box[0].angular_velocity
    );
    assert!(
        min_x_of_box(&spinning_box[0]) > -0.03,
        "spinning box penetrated the wall: {}",
        min_x_of_box(&spinning_box[0])
    );
    assert!(spinning_box[0].center[0] > 0.0);

    // Discrete stepping misses the mid-tick sweep and leaves the spin intact.
    let mut discrete_spin = [make_box()];
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut discrete_spin,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        12,
    )
    .expect("spinning box discrete step");
    close(
        discrete_spin[0].angular_velocity[2],
        initial_omega[2],
        1e-9,
        "discrete spin unchanged",
    );
    assert!(min_x_of_box(&discrete_spin[0]) >= 0.5);

    // Spinning long capsule about Z: thin side faces the wall at both ends of
    // the tick, long axis sweeps through the wall in between.
    let make_capsule = || {
        let mut body =
            OrientedCapsuleBody3D::new([0.62, 0.0, 0.0], [0.0, 1.0, 0.0], 0.7, 0.05, 2.0, 0.0, 0.4)
                .expect("spinning capsule");
        body.angular_velocity = [0.0, 0.0, omega];
        body
    };
    let mut spinning_capsule = [make_capsule()];
    let initial_omega = spinning_capsule[0].angular_velocity;
    step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            capsules: &mut spinning_capsule,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        12,
    )
    .expect("spinning capsule ccd step");
    assert!(
        (spinning_capsule[0].angular_velocity[2] - initial_omega[2]).abs() > 1.0,
        "spinning capsule should have hit the wall, omega={:?}",
        spinning_capsule[0].angular_velocity
    );
    assert!(
        min_x_of_capsule(&spinning_capsule[0]) > -0.03,
        "spinning capsule penetrated the wall: {}",
        min_x_of_capsule(&spinning_capsule[0])
    );
    assert!(spinning_capsule[0].center[0] > 0.0);
    // The output axis and orientation remain consistent.
    vec_close(
        capsule_axis(&spinning_capsule[0]),
        quat_rotate(spinning_capsule[0].orientation, [0.0, 1.0, 0.0]),
        1e-9,
        "capsule axis consistency",
    );

    let mut discrete_capsule = [make_capsule()];
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            capsules: &mut discrete_capsule,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        12,
    )
    .expect("spinning capsule discrete step");
    close(
        discrete_capsule[0].angular_velocity[2],
        initial_omega[2],
        1e-9,
        "discrete capsule spin unchanged",
    );
    assert!(min_x_of_capsule(&discrete_capsule[0]) >= 0.5);
}

fn composite_part_x_ranges(body: &OrientedCompositeBody3D) -> Vec<(f64, f64)> {
    body.world_parts()
        .iter()
        .map(|shape| {
            let aabb = shape.aabb();
            (
                aabb.center[0] - aabb.half_extents[0],
                aabb.center[0] + aabb.half_extents[0],
            )
        })
        .collect()
}

/// Spinning composites whose parts orbit the centre of mass must be blocked by
/// a thin wall: a part that starts beyond the wall must not tunnel through it.
/// The orbit term `|omega| * |arm|` in the conservative closing rate is what
/// catches the wall even when the instantaneous part-centre velocity is
/// perpendicular to the swept axis (the verifier round-20 repro).
#[test]
fn ccd_spinning_orbiting_composite_does_not_tunnel_through_thin_wall() {
    let dt = 1.0 / 60.0;

    // Verifier repro: two cubes at +/-2, COM at the origin, omega_z = 100,
    // wall x = 1.0. Part 1 starts at x in [1.9, 2.1] beyond the wall and would
    // end at x in [-0.30, -0.08] without CCD.
    let symmetric_parts = || {
        vec![
            CompositePart::box_at([-2.0, 0.0, 0.0], [0.1; 3], 1.0, 0.0, 0.3).expect("part"),
            CompositePart::box_at([2.0, 0.0, 0.0], [0.1; 3], 1.0, 0.0, 0.3).expect("part"),
        ]
    };
    let wall = wall_mesh_at(1.0, 8.0);
    let mut composites =
        [
            OrientedCompositeBody3D::from_parts(symmetric_parts(), [0.0; 3], quat_identity())
                .expect("composite"),
        ];
    composites[0].angular_velocity = [0.0, 0.0, 100.0];
    let before = composite_part_x_ranges(&composites[0]);
    assert!(before[1].0 >= 1.9 && before[1].1 <= 2.1);
    step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            composites: &mut composites,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        12,
    )
    .expect("symmetric orbit ccd step");
    let after = composite_part_x_ranges(&composites[0]);
    assert!(
        after[1].0 >= 1.0 - 0.02,
        "orbiting part tunneled through the wall: {:?}",
        after[1]
    );
    assert!(
        after[0].1 <= 1.0 - 0.3,
        "near-side part crossed the wall: {:?}",
        after[0]
    );
    assert!(
        (composites[0].angular_velocity[2] - 100.0).abs() > 1.0,
        "wall impact should change the spin: {:?}",
        composites[0].angular_velocity
    );
    assert!(composites[0].velocity.iter().all(|value| value.is_finite()));

    // The same initial state stepped discretely tunnels through the wall,
    // confirming the scenario actually exercises continuous collision
    // detection rather than a discrete contact at the end pose.
    let mut discrete =
        [
            OrientedCompositeBody3D::from_parts(symmetric_parts(), [0.0; 3], quat_identity())
                .expect("composite"),
        ];
    discrete[0].angular_velocity = [0.0, 0.0, 100.0];
    step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            composites: &mut discrete,
            ..Default::default()
        },
        &wall,
        [0.0; 3],
        dt,
        12,
    )
    .expect("symmetric orbit discrete step");
    let discrete_ranges = composite_part_x_ranges(&discrete[0]);
    assert!(
        discrete_ranges[1].0 < 0.0,
        "discrete step should tunnel in this scenario: {:?}",
        discrete_ranges[1]
    );

    // Asymmetric spinning composite: heavy part beyond the wall (mass 2 at
    // x = +2.7), light part on the near side (mass 1 at x = -2.0), so the COM
    // is off-centre and the two parts have different orbits. The heavy part
    // starts beyond wall x = 2.0 and would sweep through it.
    let asymmetric_parts = || {
        vec![
            CompositePart::box_at([-2.0, 0.0, 0.0], [0.05; 3], 1.0, 0.0, 0.3).expect("part"),
            CompositePart::box_at([2.7, 0.0, 0.0], [0.1; 3], 2.0, 0.0, 0.3).expect("part"),
        ]
    };
    for (wall_x, omega) in [(2.0, 100.0_f64), (2.3, 80.0_f64)] {
        let wall = wall_mesh_at(wall_x, 8.0);
        let mut composites =
            [
                OrientedCompositeBody3D::from_parts(asymmetric_parts(), [0.0; 3], quat_identity())
                    .expect("composite"),
            ];
        composites[0].angular_velocity = [0.0, 0.0, omega];
        let before = composite_part_x_ranges(&composites[0]);
        // Part 1 starts beyond the wall; part 0 starts far on the near side.
        assert!(before[1].0 > wall_x);
        assert!(before[0].1 < wall_x - 3.0);
        step_oriented_bodies_against_mesh_3d_ccd(
            MeshBodies3D {
                composites: &mut composites,
                ..Default::default()
            },
            &wall,
            [0.0; 3],
            dt,
            12,
        )
        .expect("asymmetric orbit ccd step");
        let after = composite_part_x_ranges(&composites[0]);
        assert!(
            after[1].0 >= wall_x - 0.02,
            "asymmetric orbiting part tunneled (wall {wall_x}, omega {omega}): {:?}",
            after[1]
        );
        assert!(
            after[0].1 <= wall_x - 0.3,
            "asymmetric near-side part crossed the wall (wall {wall_x}, omega {omega}): {:?}",
            after[0]
        );
        assert!(
            (composites[0].angular_velocity[2] - omega).abs() > 1.0,
            "wall impact should change the spin (wall {wall_x}, omega {omega}): {:?}",
            composites[0].angular_velocity
        );
        assert!(
            composites[0]
                .world_parts()
                .iter()
                .all(|shape| shape.valid())
        );
    }
}

// ---------------------------------------------------------------------------
// Capacity and atomicity
// ---------------------------------------------------------------------------

#[test]
fn solver_capacity_and_atomicity_leave_inputs_unchanged() {
    let mesh = floor_mesh(2.0);
    let gravity = [0.0, -9.81, 0.0];

    // Invalid configuration.
    let mut boxes = [ObbBody3D::new([0.5, 0.4, 0.2], [0.2; 3], 1.0, 0.0, 0.5).expect("box")];
    boxes[0].velocity = [0.3, -0.2, 0.1];
    boxes[0].angular_velocity = [0.1, 0.2, 0.3];
    let before = box_snapshot(&boxes[0]);
    for (gravity, dt, iterations) in [
        ([0.0, -9.81, 0.0], 0.0, 8),
        ([0.0, -9.81, 0.0], -0.1, 8),
        ([0.0, -9.81, 0.0], 1.5, 8),
        ([0.0, -9.81, 0.0], 0.01, 0),
        ([0.0, -9.81, 0.0], 0.01, 65),
        ([f64::NAN, -9.81, 0.0], 0.01, 8),
    ] {
        let error = step_oriented_bodies_against_mesh_3d(
            MeshBodies3D {
                boxes: &mut boxes,
                ..Default::default()
            },
            &mesh,
            gravity,
            dt,
            iterations,
        )
        .expect_err("invalid config must fail");
        assert_eq!(error, OrientedTriangle3dError::InvalidConfig);
        assert_box_unchanged(before, &boxes[0]);
    }

    // Continuous mode validates and stays atomic the same way.
    for (gravity, dt, iterations) in [
        ([0.0, -9.81, 0.0], 0.0, 8),
        ([f64::NAN, -9.81, 0.0], 0.01, 8),
    ] {
        let error = step_oriented_bodies_against_mesh_3d_ccd(
            MeshBodies3D {
                boxes: &mut boxes,
                ..Default::default()
            },
            &mesh,
            gravity,
            dt,
            iterations,
        )
        .expect_err("invalid ccd config must fail");
        assert_eq!(error, OrientedTriangle3dError::InvalidConfig);
        assert_box_unchanged(before, &boxes[0]);
    }

    // Invalid body: one malformed capsule makes the whole call atomic.
    let mut good_capsule =
        OrientedCapsuleBody3D::new([0.5, 0.5, 0.2], [0.0, 1.0, 0.0], 0.2, 0.1, 1.0, 0.0, 0.5)
            .expect("capsule");
    good_capsule.velocity = [0.0, -1.0, 0.0];
    let good_snapshot = (
        good_capsule.center,
        good_capsule.velocity,
        good_capsule.orientation,
    );
    let mut bad_capsule = good_capsule;
    bad_capsule.axis = [0.0, 0.0, 0.0];
    let mut capsules = [good_capsule, bad_capsule];
    let error = step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut boxes,
            capsules: &mut capsules,
            ..Default::default()
        },
        &mesh,
        gravity,
        1.0 / 60.0,
        8,
    )
    .expect_err("malformed capsule must fail");
    assert_eq!(error, OrientedTriangle3dError::InvalidBody);
    assert_box_unchanged(before, &boxes[0]);
    assert!(vec_bits_equal(good_snapshot.0, capsules[0].center));
    let error = step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            boxes: &mut boxes,
            capsules: &mut capsules,
            ..Default::default()
        },
        &mesh,
        gravity,
        1.0 / 60.0,
        8,
    )
    .expect_err("malformed capsule must fail in continuous mode too");
    assert_eq!(error, OrientedTriangle3dError::InvalidBody);
    assert_box_unchanged(before, &boxes[0]);
    assert!(vec_bits_equal(good_snapshot.1, capsules[0].velocity));
    assert!(vec_bits_equal(good_snapshot.1, capsules[0].velocity));
    assert!(quat_bits_equal(good_snapshot.2, capsules[0].orientation));
    assert_eq!(capsules[1].center, good_snapshot.0);

    // Invalid composite shape (zero-mass parts are rejected by the body).
    let composites = [OrientedCompositeBody3D::from_parts(
        vec![CompositePart::box_at([0.0; 3], [0.2; 3], 1.0, 0.0, 0.5).expect("part")],
        [0.5, 0.6, 0.2],
        quat_identity(),
    )
    .expect("composite")];
    let composite_before = composites[0].center;
    let mut bad_composites = composites.clone();
    bad_composites[0].center = [f64::NAN, 0.0, 0.0];
    let error = step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            composites: &mut bad_composites,
            ..Default::default()
        },
        &mesh,
        gravity,
        1.0 / 60.0,
        8,
    )
    .expect_err("NaN composite must fail");
    assert_eq!(error, OrientedTriangle3dError::InvalidBody);
    assert_eq!(composites[0].center, composite_before);
    assert_eq!(bad_composites[0].velocity, [0.0; 3]);

    // Body budget: one more than MAX_BODIES_3D.
    let mut many: Vec<ObbBody3D> = (0..=MAX_BODIES_3D)
        .map(|_| ObbBody3D::new([0.5, 0.5, 0.2], [0.1; 3], 1.0, 0.0, 0.5).expect("box"))
        .collect();
    let first_before = box_snapshot(&many[0]);
    let last_before = box_snapshot(&many[MAX_BODIES_3D]);
    let error = step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut many,
            ..Default::default()
        },
        &mesh,
        gravity,
        1.0 / 60.0,
        8,
    )
    .expect_err("body budget");
    assert_eq!(error, OrientedTriangle3dError::Capacity);
    assert_box_unchanged(first_before, &many[0]);
    assert_box_unchanged(last_before, &many[MAX_BODIES_3D]);

    // Contact budget: a large box overlapping the same triangle repeated many
    // times produces more contact points than MAX_CONTACTS_3D.
    let triangle = [[-10.0, 0.0, -10.0], [10.0, 0.0, -10.0], [0.0, 0.0, 10.0]];
    let repeated = TriangleMesh3D::from_triangles(&vec![triangle; 20_000]).expect("repeated mesh");
    let mut crowded = [ObbBody3D::new([0.0, 0.0, 0.0], [5.0; 3], 1.0, 0.0, 0.5).expect("box")];
    let crowded_before = box_snapshot(&crowded[0]);
    let error = step_oriented_bodies_against_mesh_3d(
        MeshBodies3D {
            boxes: &mut crowded,
            ..Default::default()
        },
        &repeated,
        [0.0; 3],
        1.0 / 60.0,
        4,
    )
    .expect_err("contact budget");
    assert_eq!(error, OrientedTriangle3dError::Capacity);
    assert_box_unchanged(crowded_before, &crowded[0]);
    let error = step_oriented_bodies_against_mesh_3d_ccd(
        MeshBodies3D {
            boxes: &mut crowded,
            ..Default::default()
        },
        &repeated,
        [0.0; 3],
        1.0 / 60.0,
        4,
    )
    .expect_err("continuous contact budget");
    assert_eq!(error, OrientedTriangle3dError::Capacity);
    assert_box_unchanged(crowded_before, &crowded[0]);
}

// ---------------------------------------------------------------------------
// Randomized sanity
// ---------------------------------------------------------------------------

fn random_triangle(lcg: &mut Lcg) -> StaticTriangle3D {
    loop {
        let a = [
            lcg.range(-2.5, 2.5),
            lcg.range(-2.5, 2.5),
            lcg.range(-2.5, 2.5),
        ];
        let b = [
            lcg.range(-2.5, 2.5),
            lcg.range(-2.5, 2.5),
            lcg.range(-2.5, 2.5),
        ];
        let c = [
            lcg.range(-2.5, 2.5),
            lcg.range(-2.5, 2.5),
            lcg.range(-2.5, 2.5),
        ];
        let area2 = norm(cross(sub(b, a), sub(c, a)));
        let longest = norm(sub(b, a)).max(norm(sub(c, b))).max(norm(sub(a, c)));
        if longest > 0.3 && area2 > 0.05 * longest * longest {
            return triangle_at(a, b, c);
        }
    }
}

fn random_shape(lcg: &mut Lcg) -> CompositeWorldShape {
    let center = [
        lcg.range(-2.2, 2.2),
        lcg.range(-2.2, 2.2),
        lcg.range(-2.2, 2.2),
    ];
    match (lcg.next_f64() * 3.0) as usize {
        0 => CompositeWorldShape::Sphere {
            center,
            radius: lcg.range(0.08, 0.6),
        },
        1 => {
            let axis = lcg.unit_vector();
            let capsule =
                OrientedCapsule3::new(center, axis, lcg.range(0.0, 0.8), lcg.range(0.08, 0.4))
                    .expect("capsule");
            CompositeWorldShape::Capsule(capsule)
        }
        _ => {
            let half_extents = [
                lcg.range(0.08, 0.6),
                lcg.range(0.08, 0.6),
                lcg.range(0.08, 0.6),
            ];
            CompositeWorldShape::Box(Obb3::new(center, half_extents, lcg.orientation()))
        }
    }
}

fn ray_triangle_brute(
    origin: [f64; 3],
    direction: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> Option<f64> {
    let edge1 = sub(b, a);
    let edge2 = sub(c, a);
    let p = cross(direction, edge2);
    let determinant = dot(edge1, p);
    if determinant.abs() <= 1e-15 {
        return None;
    }
    let inverse = determinant.recip();
    let tvec = sub(origin, a);
    let u = dot(tvec, p) * inverse;
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return None;
    }
    let q = cross(tvec, edge1);
    let v = dot(direction, q) * inverse;
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return None;
    }
    let t = dot(edge2, q) * inverse;
    (t >= 0.0 && t.is_finite()).then_some(t)
}

#[test]
fn randomized_contacts_gaps_and_queries_match_brute_force() {
    let mut lcg = Lcg::new(0x5eed_1247);
    let triangles: Vec<StaticTriangle3D> = (0..28).map(|_| random_triangle(&mut lcg)).collect();
    let mesh = TriangleMesh3D::from_triangles(
        &triangles
            .iter()
            .map(|triangle| [triangle.a, triangle.b, triangle.c])
            .collect::<Vec<_>>(),
    )
    .expect("random mesh");

    // Closest-point query matches a brute-force scan over all triangles.
    for _ in 0..24 {
        let point = [
            lcg.range(-4.0, 4.0),
            lcg.range(-4.0, 4.0),
            lcg.range(-4.0, 4.0),
        ];
        let query = mesh.closest_point(point).expect("closest");
        let mut best = (f64::INFINITY, 0usize);
        for (index, triangle) in triangles.iter().enumerate() {
            let closest = physics::triangle_3d::closest_point_on_triangle(
                point, triangle.a, triangle.b, triangle.c,
            );
            let distance = norm(sub(point, closest));
            if distance < best.0 {
                best = (distance, index);
            }
        }
        close(query.distance, best.0, 1e-12, "random closest distance");
        close(
            norm(sub(point, query.point)),
            query.distance,
            1e-12,
            "random closest consistency",
        );
        assert_eq!(query.triangle, best.1, "random closest triangle");
    }

    // Raycast matches a brute-force scan over all triangles.
    for _ in 0..24 {
        let origin = [
            lcg.range(-3.0, 3.0),
            lcg.range(-3.0, 3.0),
            lcg.range(-3.0, 3.0),
        ];
        let direction = lcg.unit_vector();
        let max_distance = 12.0;
        let query = mesh.raycast(origin, direction, max_distance);
        let mut best: Option<(f64, usize)> = None;
        for (index, triangle) in triangles.iter().enumerate() {
            if let Some(distance) =
                ray_triangle_brute(origin, direction, triangle.a, triangle.b, triangle.c)
                && distance <= max_distance
                && best.is_none_or(|(current, _)| distance < current)
            {
                best = Some((distance, index));
            }
        }
        match (query, best) {
            (None, None) => {}
            (Some(hit), Some((distance, index))) => {
                close(hit.distance, distance, 1e-9, "random ray distance");
                assert_eq!(hit.triangle, index, "random ray triangle");
                vec_close(
                    hit.point,
                    add(origin, scale(direction, distance)),
                    1e-9,
                    "random ray point",
                );
            }
            (query, best) => panic!("raycast mismatch: query={query:?} brute={best:?}"),
        }
    }

    // Shape gaps, overlaps and contacts against the mesh.
    for _ in 0..70 {
        let shape = random_shape(&mut lcg);
        let gap = shape_mesh_gap(shape, &mesh);
        let brute = triangles
            .iter()
            .map(|triangle| shape_triangle_gap(shape, triangle))
            .fold(f64::INFINITY, f64::min);
        assert!(gap.is_finite(), "gap must be finite for finite shapes");
        close(gap, brute, 1e-9 * (1.0 + gap.abs()), "random mesh gap");
        assert_eq!(shape_overlaps_mesh(shape, &mesh), gap <= 0.0);
        let contacts = shape_mesh_contacts(shape, &mesh);
        // Ordering: ascending triangle index and no duplicates.
        for pair in contacts.windows(2) {
            assert!(pair[0].triangle < pair[1].triangle, "triangle order");
        }
        if gap > 1e-9 {
            assert!(
                contacts.is_empty(),
                "separated shape (gap={gap}) must not report contacts"
            );
        }
        if gap <= -1e-7 {
            assert!(
                !contacts.is_empty(),
                "overlapping shape (gap={gap}) must report at least one contact"
            );
        }
        for contact in &contacts {
            let triangle = &triangles[contact.triangle];
            let per_triangle_gap = shape_triangle_gap(shape, triangle);
            assert!(
                per_triangle_gap <= 1e-9,
                "contact reported for separated triangle: {per_triangle_gap}"
            );
            assert!((norm(contact.manifold.normal) - 1.0).abs() < 1e-6);
            assert!(contact.manifold.count >= 1 && contact.manifold.count <= 4);
            let triangle_vertices = [triangle.a, triangle.b, triangle.c];
            let _ = triangle_vertices;
            for point in contact.manifold.points() {
                assert!(point.position.iter().all(|value| value.is_finite()));
                assert!(point.penetration.is_finite());
                // Contact points sit between the two surfaces: close to both
                // the triangle and the shape (never stray far away).
                let on_triangle = physics::triangle_3d::closest_point_on_triangle(
                    point.position,
                    triangle.a,
                    triangle.b,
                    triangle.c,
                );
                let to_triangle = norm(sub(point.position, on_triangle));
                let to_shape = distance_to_shape(point.position, shape);
                let allowance = point.penetration.abs() + 0.1 * shape.max_extent() + 1e-6;
                assert!(
                    to_triangle <= allowance,
                    "contact point too far from triangle: {to_triangle} > {allowance} (pen {})",
                    point.penetration
                );
                assert!(
                    to_shape <= allowance,
                    "contact point too far from shape: {to_shape} > {allowance} (pen {})",
                    point.penetration
                );
            }
        }
    }
}

fn random_ccd_shape(
    lcg: &mut Lcg,
    x: f64,
    y: f64,
    z: f64,
) -> (ObbBody3D, OrientedCapsuleBody3D, SphereBody3D) {
    let mut box_body = ObbBody3D::new(
        [x, y, z],
        [
            lcg.range(0.08, 0.35),
            lcg.range(0.08, 0.35),
            lcg.range(0.08, 0.35),
        ],
        1.0,
        0.0,
        0.3,
    )
    .expect("random box");
    box_body.orientation = lcg.orientation();
    let radius = lcg.range(0.08, 0.25);
    let capsule_body = OrientedCapsuleBody3D::new(
        [x, y, z],
        lcg.unit_vector(),
        lcg.range(0.1, 0.5),
        radius,
        1.0,
        0.0,
        0.3,
    )
    .expect("random capsule");
    let sphere_body = SphereBody3D::new([x, y, z], radius, 1.0, 0.0, 0.3).expect("random sphere");
    (box_body, capsule_body, sphere_body)
}

#[test]
fn randomized_ccd_stops_fast_spinning_bodies_at_thin_wall() {
    let mut lcg = Lcg::new(0x0ccd_3d77);
    let wall = wall_mesh(8.0);
    let dt = 1.0 / 60.0;
    for case in 0..24 {
        let x = lcg.range(1.2, 2.2);
        let y = lcg.range(-1.0, 1.0);
        let z = lcg.range(-1.0, 1.0);
        let travel = x + 1.5;
        let velocity = [-travel / dt, 0.0, 0.0];
        let (mut box_body, mut capsule_body, mut sphere_body) = random_ccd_shape(&mut lcg, x, y, z);
        // Give every body a random spin about a random axis as well.
        let spin_axis = lcg.unit_vector();
        let spin = lcg.range(0.0, 50.0);
        let omega = scale(spin_axis, spin);
        box_body.velocity = velocity;
        box_body.angular_velocity = omega;
        capsule_body.velocity = velocity;
        capsule_body.angular_velocity = omega;
        sphere_body.velocity = velocity;
        sphere_body.angular_velocity = omega;
        let mut boxes = [box_body];
        let mut capsules = [capsule_body];
        let mut spheres = [sphere_body];
        step_oriented_bodies_against_mesh_3d_ccd(
            MeshBodies3D {
                boxes: &mut boxes,
                capsules: &mut capsules,
                spheres: &mut spheres,
                ..Default::default()
            },
            &wall,
            [0.0; 3],
            dt,
            12,
        )
        .unwrap_or_else(|error| panic!("case {case} ccd step failed: {error:?}"));
        for (label, min_x, center_x) in [
            ("box", min_x_of_box(&boxes[0]), boxes[0].center[0]),
            (
                "capsule",
                min_x_of_capsule(&capsules[0]),
                capsules[0].center[0],
            ),
            (
                "sphere",
                spheres[0].center[0] - spheres[0].radius,
                spheres[0].center[0],
            ),
        ] {
            assert!(
                min_x > -0.05,
                "case {case} ({label}) tunneled through the wall: min_x={min_x}, center_x={center_x}"
            );
            assert!(
                center_x > 0.0,
                "case {case} ({label}) ended on the far side: center_x={center_x}"
            );
            assert!(min_x.is_finite() && center_x.is_finite());
        }
    }
}

#[test]
fn randomized_ccd_handles_composite_bodies_against_thin_wall() {
    let mut lcg = Lcg::new(0xc0ff_ee12);
    let wall = wall_mesh(8.0);
    let dt = 1.0 / 60.0;
    // Strong spin and a long orbit lever arm: the parts orbit a COM that is
    // itself translating toward the wall, so both the `|omega| * |arm|` orbit
    // term and the swept broad-phase reach are exercised.
    for case in 0..16 {
        let orbit = lcg.range(0.5, 1.5);
        let half_a = [
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
        ];
        let half_b = [
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
            lcg.range(0.08, 0.25),
        ];
        let x = orbit + 0.8 + lcg.range(0.0, 0.8);
        let y = lcg.range(-0.6, 0.6);
        let z = lcg.range(-0.6, 0.6);
        let parts = vec![
            CompositePart::box_at([-orbit, 0.0, 0.0], half_a, 1.0, 0.0, 0.3).expect("part"),
            CompositePart::box_at([orbit, 0.0, 0.0], half_b, 1.0, 0.0, 0.3).expect("part"),
        ];
        let mut composite =
            OrientedCompositeBody3D::from_parts(parts, [x, y, z], lcg.orientation())
                .expect("random composite");
        let reach = orbit + half_a[0].max(half_b[0]);
        let travel = x + reach + 1.5;
        composite.velocity = [-travel / dt, 0.0, 0.0];
        composite.angular_velocity = scale(lcg.unit_vector(), lcg.range(40.0, 140.0));
        let mut composites = [composite];
        step_oriented_bodies_against_mesh_3d_ccd(
            MeshBodies3D {
                composites: &mut composites,
                ..Default::default()
            },
            &wall,
            [0.0; 3],
            dt,
            12,
        )
        .unwrap_or_else(|error| panic!("case {case} composite ccd failed: {error:?}"));
        let min_x = min_x_of_composite(&composites[0]);
        assert!(
            min_x > -0.06,
            "case {case} composite tunneled: min_x={min_x}, center={:?}",
            composites[0].center
        );
        assert!(composites[0].center[0] > 0.0);
        assert!(composites[0].center.iter().all(|value| value.is_finite()));
        // The unconstrained COM would have ended far on the far side, so a
        // positive center means the wall contact changed its motion.
        assert!(composites[0].velocity.iter().all(|value| value.is_finite()));
    }
}

/// Randomized spinning composites that straddle a thin wall: one part starts
/// beyond the wall and the other on the near side, with strong spin and a
/// long orbit lever. Parts must not switch sides (centres must not cross) and
/// any geometry crossing the wall is limited to a bounded pinch, never a
/// through-tunnel.
#[test]
fn randomized_ccd_orbiting_composites_do_not_switch_sides_of_thin_wall() {
    let mut lcg = Lcg::new(0x0b17_0f1a);
    let wall_x = 1.0;
    let wall = wall_mesh_at(wall_x, 8.0);
    let dt = 1.0 / 60.0;
    for case in 0..16 {
        let orbit = lcg.range(1.5, 2.6);
        let mass_a = lcg.range(0.5, 2.0);
        let mass_b = lcg.range(0.5, 2.0);
        let half_a = [
            lcg.range(0.06, 0.16),
            lcg.range(0.06, 0.16),
            lcg.range(0.06, 0.16),
        ];
        let half_b = [
            lcg.range(0.06, 0.16),
            lcg.range(0.06, 0.16),
            lcg.range(0.06, 0.16),
        ];
        let y_a = lcg.range(-0.5, 0.5);
        let z_a = lcg.range(-0.5, 0.5);
        let y_b = lcg.range(-0.5, 0.5);
        let z_b = lcg.range(-0.5, 0.5);
        let parts = vec![
            CompositePart::box_at([-orbit, y_b, z_b], half_b, mass_b, 0.0, 0.3).expect("part"),
            CompositePart::box_at([orbit, y_a, z_a], half_a, mass_a, 0.0, 0.3).expect("part"),
        ];
        let mut composite = OrientedCompositeBody3D::from_parts(parts, [0.0; 3], quat_identity())
            .expect("random composite");
        let sign = if lcg.next_f64() < 0.5 { -1.0 } else { 1.0 };
        let omega = scale([0.0, 0.0, sign], lcg.range(100.0, 180.0));
        composite.angular_velocity = omega;
        let before = composite_part_x_ranges(&composite);
        // Part 1 starts beyond the wall (+x side), part 0 starts on the near
        // side (-x side).
        assert!(before[1].0 > wall_x + 0.2, "case {case}: {:?}", before[1]);
        assert!(before[0].1 < wall_x - 0.2, "case {case}: {:?}", before[0]);
        let mut composites = [composite];
        step_oriented_bodies_against_mesh_3d_ccd(
            MeshBodies3D {
                composites: &mut composites,
                ..Default::default()
            },
            &wall,
            [0.0; 3],
            dt,
            16,
        )
        .unwrap_or_else(|error| panic!("case {case} orbiting composite ccd failed: {error:?}"));
        let after = composite_part_x_ranges(&composites[0]);
        let com = composites[0].center_of_mass_world();
        // No part may pass through the wall: the far-side part stays on the
        // +x side (its nearest point is at or beyond the wall) and the
        // near-side part stays on the -x side (its farthest point is at or
        // before the wall, allowing bounded contact pinch).
        assert!(
            after[1].0 >= wall_x - 0.06,
            "case {case}: far-side part tunneled: after={:?} com={com:?} omega={:?}",
            after[1],
            composites[0].angular_velocity
        );
        assert!(
            after[0].1 <= wall_x + 0.12,
            "case {case}: near-side part tunneled: after={:?} com={com:?} omega={:?}",
            after[0],
            composites[0].angular_velocity
        );
        // The unconstrained orbit would carry both parts through the wall
        // within the tick, so the wall must have changed the motion.
        let spin_changed = (composites[0].angular_velocity[2] - omega[2]).abs() > 1e-6;
        let com_moved = norm(composites[0].velocity) > 1e-6;
        assert!(
            spin_changed || com_moved,
            "case {case}: composite never interacted with the wall: com={com:?} omega={:?}",
            composites[0].angular_velocity
        );
        assert!(com.iter().all(|value| value.is_finite()));
        assert!(composites[0].velocity.iter().all(|value| value.is_finite()));
        assert!(
            composites[0]
                .angular_velocity
                .iter()
                .all(|value| value.is_finite())
        );
    }
}
