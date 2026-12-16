//! Geometry, inertia, query and contact tests for the oriented 3D capsule core.
use super::*;

fn capsule(center: [f64; 3], axis: [f64; 3], half_segment: f64, radius: f64) -> OrientedCapsule3 {
    OrientedCapsule3::new(center, axis, half_segment, radius).unwrap()
}

fn vector_close(a: [f64; 3], b: [f64; 3], tolerance: f64, label: &str) {
    for axis in 0..3 {
        assert!(
            (a[axis] - b[axis]).abs() <= tolerance,
            "{label}: axis {axis}: {a:?} vs {b:?}"
        );
    }
}

fn rotate(orientation: [f64; 4], vector: [f64; 3]) -> [f64; 3] {
    rotate_by_orientation(orientation, vector).unwrap()
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1_u64 << 53) as f64)
    }

    fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn point(&mut self, extent: f64) -> [f64; 3] {
        [
            self.range(-extent, extent),
            self.range(-extent, extent),
            self.range(-extent, extent),
        ]
    }

    fn unit(&mut self) -> [f64; 3] {
        loop {
            let candidate = self.point(1.0);
            if let Some(unit) = normalize3(candidate) {
                return unit;
            }
        }
    }
}

#[test]
fn capsule_primitive_normalizes_and_reports_segment_endpoints() {
    let value = capsule([1.0, 2.0, 3.0], [0.0, 2.0, 0.0], 0.5, 0.25);
    assert_eq!(value.axis, [0.0, 1.0, 0.0]);
    assert_eq!(value.endpoints(), ([1.0, 1.5, 3.0], [1.0, 2.5, 3.0]));
    let (center, half) = value.aabb();
    assert_eq!(center, [1.0, 2.0, 3.0]);
    assert!((half[0] - 0.25).abs() < 1e-15);
    assert!((half[1] - 0.75).abs() < 1e-15);
    assert!((half[2] - 0.25).abs() < 1e-15);

    let from_ends =
        OrientedCapsule3::from_endpoints([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], 0.5).unwrap();
    assert_eq!(from_ends.center, [1.0, 0.0, 0.0]);
    assert_eq!(from_ends.axis, [1.0, 0.0, 0.0]);
    assert!((from_ends.half_segment - 1.0).abs() < 1e-15);

    // Coincident endpoints degenerate to a sphere with deterministic +Y axis.
    let sphere = OrientedCapsule3::from_endpoints([1.0, 2.0, 3.0], [1.0, 2.0, 3.0], 0.4).unwrap();
    assert_eq!(sphere.half_segment, 0.0);
    assert_eq!(sphere.axis, [0.0, 1.0, 0.0]);
    assert_eq!(sphere.center, [1.0, 2.0, 3.0]);
    assert_eq!(sphere.endpoints().0, sphere.endpoints().1);

    assert!(OrientedCapsule3::new([0.0; 3], [0.0; 3], 1.0, 0.5).is_err());
    assert!(OrientedCapsule3::new([f64::NAN, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.5).is_err());
    assert!(OrientedCapsule3::new([0.0; 3], [0.0, 1.0, 0.0], -0.1, 0.5).is_err());
    assert!(OrientedCapsule3::new([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.0).is_err());
    assert!(OrientedCapsule3::from_endpoints([0.0; 3], [1.0, 0.0, 0.0], f64::NAN).is_err());
}

#[test]
fn solid_capsule_inertia_matches_limits_tensor_and_independent_slice_integral() {
    // Sphere limit L = 0: I = 2/5 m r^2 about every axis.
    let sphere = capsule_inertia_3d(2.0, 0.0, 0.5);
    let expected_sphere = 0.4 * 2.0 * 0.25;
    assert!((sphere.axial - expected_sphere).abs() < 1e-15);
    assert!((sphere.perpendicular - expected_sphere).abs() < 1e-15);

    // Thin-rod limit: I_perp -> m L^2 / 3.
    let rod = capsule_inertia_3d(1.5, 1.0, 1e-6);
    assert!((rod.perpendicular - 1.5 / 3.0).abs() < 1e-5, "rod={rod:?}");
    assert!(rod.axial < 1e-10, "rod axial={}", rod.axial);

    // Independent numerical slice integration of the same solid:
    // at height z the cross-section is a disk of radius R(z); dm = rho*pi*R^2 dz.
    let mass = 2.3_f64;
    let half_segment = 0.8_f64;
    let radius = 0.45_f64;
    let slices = 200_000usize;
    let bottom = -half_segment - radius;
    let top = half_segment + radius;
    let step = (top - bottom) / slices as f64;
    let mut volume = 0.0;
    let mut axial_integral = 0.0;
    let mut perpendicular_integral = 0.0;
    for slice in 0..slices {
        let z = bottom + (slice as f64 + 0.5) * step;
        let overhang = (z.abs() - half_segment).max(0.0);
        let disk_radius_squared = radius * radius - overhang * overhang;
        if disk_radius_squared <= 0.0 {
            continue;
        }
        let area = std::f64::consts::PI * disk_radius_squared;
        let dm = area * step;
        volume += dm;
        axial_integral += 0.5 * dm * disk_radius_squared;
        perpendicular_integral += dm * (0.25 * disk_radius_squared + z * z);
    }
    let density = mass / volume;
    let numeric_axial = axial_integral * density;
    let numeric_perpendicular = perpendicular_integral * density;
    let closed = capsule_inertia_3d(mass, half_segment, radius);
    assert!(
        (closed.axial - numeric_axial).abs() < 2e-4 * numeric_axial,
        "axial closed={} numeric={numeric_axial}",
        closed.axial
    );
    assert!(
        (closed.perpendicular - numeric_perpendicular).abs() < 2e-4 * numeric_perpendicular,
        "perpendicular closed={} numeric={numeric_perpendicular}",
        closed.perpendicular
    );

    // Tensor: parallel component uses I_axial, perpendicular uses I_perp.
    let axis = normalize3([1.0, 2.0, -0.5]).unwrap();
    let tensor = capsule_inertia_tensor_3d(mass, half_segment, radius, axis);
    let applied_parallel = [
        tensor[0][0] * axis[0] + tensor[0][1] * axis[1] + tensor[0][2] * axis[2],
        tensor[1][0] * axis[0] + tensor[1][1] * axis[1] + tensor[1][2] * axis[2],
        tensor[2][0] * axis[0] + tensor[2][1] * axis[1] + tensor[2][2] * axis[2],
    ];
    vector_close(
        applied_parallel,
        scale3(axis, closed.axial),
        1e-12,
        "tensor parallel",
    );
    let perpendicular_direction = canonical_perpendicular(axis);
    let applied_perpendicular = [
        tensor[0][0] * perpendicular_direction[0]
            + tensor[0][1] * perpendicular_direction[1]
            + tensor[0][2] * perpendicular_direction[2],
        tensor[1][0] * perpendicular_direction[0]
            + tensor[1][1] * perpendicular_direction[1]
            + tensor[1][2] * perpendicular_direction[2],
        tensor[2][0] * perpendicular_direction[0]
            + tensor[2][1] * perpendicular_direction[1]
            + tensor[2][2] * perpendicular_direction[2],
    ];
    vector_close(
        applied_perpendicular,
        scale3(perpendicular_direction, closed.perpendicular),
        1e-12,
        "tensor perpendicular",
    );
    // Inverse tensor: I * I^-1 * v = v for a mixed vector.
    let vector = [0.3, -1.2, 0.7];
    let applied = [
        tensor[0][0] * vector[0] + tensor[0][1] * vector[1] + tensor[0][2] * vector[2],
        tensor[1][0] * vector[0] + tensor[1][1] * vector[1] + tensor[1][2] * vector[2],
        tensor[2][0] * vector[0] + tensor[2][1] * vector[1] + tensor[2][2] * vector[2],
    ];
    let inverse = capsule_inverse_inertia_apply(mass, half_segment, radius, axis, vector);
    let restored = [
        tensor[0][0] * inverse[0] + tensor[0][1] * inverse[1] + tensor[0][2] * inverse[2],
        tensor[1][0] * inverse[0] + tensor[1][1] * inverse[1] + tensor[1][2] * inverse[2],
        tensor[2][0] * inverse[0] + tensor[2][1] * inverse[1] + tensor[2][2] * inverse[2],
    ];
    vector_close(restored, vector, 1e-12, "inverse tensor");
    assert!(dot3(applied, vector) > 0.0);
    let inverse_components = capsule_inverse_inertia_3d(mass, half_segment, radius);
    assert!((inverse_components.axial * closed.axial - 1.0).abs() < 1e-14);
    assert!((inverse_components.perpendicular * closed.perpendicular - 1.0).abs() < 1e-14);
}

#[test]
fn oriiented_box_construction_round_trips_axes_and_quaternions() {
    let q = quaternion_from_axis_angle([1.0, 2.0, 3.0], 0.7).unwrap();
    let obb = OrientedBox3D::new([1.0, -2.0, 0.5], [0.5, 0.25, 0.75], q).unwrap();
    let axes = obb.axes();
    let rebuilt = OrientedBox3D::from_axes(obb.center, obb.half_extents, axes).unwrap();
    let rebuilt_axes = rebuilt.axes();
    for index in 0..3 {
        vector_close(rebuilt_axes[index], axes[index], 1e-12, "axes roundtrip");
    }
    let local = [0.1, -0.2, 0.3];
    let world = obb.local_to_world(local);
    let back = obb.world_to_local(world);
    vector_close(back, local, 1e-12, "local roundtrip");
    assert_eq!(
        quaternion_from_axis_angle([0.0, 1.0, 0.0], 0.0).unwrap(),
        [0.0, 0.0, 0.0, 1.0]
    );
    assert!(OrientedBox3D::new([0.0; 3], [1.0, 0.0, 1.0], q).is_err());
    assert!(OrientedBox3D::new([0.0; 3], [1.0; 3], [0.0; 4]).is_err());
    assert!(OrientedBox3D::from_axes([0.0; 3], [1.0; 3], [[1.0, 0.0, 0.0]; 3]).is_err());

    // Static oriented box carries materials and geometry.
    let fixed = StaticOrientedBox3D::new([0.0; 3], [1.0, 0.5, 1.0], q, 0.2, 0.6).unwrap();
    assert!(fixed.valid());
    assert_eq!(fixed.shape().orientation, fixed.orientation);
    assert!(StaticOrientedBox3D::new([0.0; 3], [1.0; 3], q, 0.2, f64::NAN).is_err());

    let fixed_capsule =
        StaticOrientedCapsule3D::new([0.0; 3], [0.0, 3.0, 0.0], 0.5, 0.25, 0.0, 0.5).unwrap();
    assert!(fixed_capsule.valid());
    assert_eq!(fixed_capsule.axis, [0.0, 1.0, 0.0]);
    assert_eq!(fixed_capsule.shape().half_segment, 0.5);
    assert!(
        StaticOrientedCapsule3D::from_endpoints([0.0; 3], [1.0, 0.0, 0.0], 0.2, 0.0, 0.5).is_ok()
    );
    assert!(StaticOrientedCapsule3D::new([0.0; 3], [0.0; 3], 0.5, 0.25, 0.0, 0.5).is_err());
}

#[test]
fn closest_points_segments_cover_parallel_skew_and_endpoints() {
    // Skew segments: A along X at z = 0, B along Z at y = 1.
    let skew = closest_points_segments_3d(
        [-1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, -2.0],
        [0.0, 1.0, 2.0],
    );
    assert!((skew.distance - 1.0).abs() < 1e-15);
    vector_close(skew.point_a, [0.0, 0.0, 0.0], 1e-15, "skew a");
    vector_close(skew.point_b, [0.0, 1.0, 0.0], 1e-15, "skew b");

    // Endpoint-to-endpoint: disjoint collinear segments.
    let endcap = closest_points_segments_3d(
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [4.0, 0.0, 0.0],
    );
    assert!((endcap.distance - 2.0).abs() < 1e-15);
    assert!((endcap.s - 1.0).abs() < 1e-15);
    assert!(endcap.t.abs() < 1e-15);

    // Parallel overlapping segments: minimum is the perpendicular distance;
    // deterministic tie-break picks the lexicographically smallest (s, t).
    let parallel = closest_points_segments_3d(
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [1.0, 0.5, 0.0],
        [3.0, 0.5, 0.0],
    );
    assert!((parallel.distance - 0.5).abs() < 1e-15);
    assert_eq!(parallel.s, 0.5);
    assert_eq!(parallel.t, 0.0);
    vector_close(parallel.point_a, [1.0, 0.0, 0.0], 1e-15, "parallel a");
    vector_close(parallel.point_b, [1.0, 0.5, 0.0], 1e-15, "parallel b");
    let repeated = closest_points_segments_3d(
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [1.0, 0.5, 0.0],
        [3.0, 0.5, 0.0],
    );
    assert_eq!(parallel, repeated);
    // Reversed argument order swaps the points.
    let reversed = closest_points_segments_3d(
        [1.0, 0.5, 0.0],
        [3.0, 0.5, 0.0],
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
    );
    vector_close(reversed.point_a, parallel.point_b, 1e-15, "reversed a");
    vector_close(reversed.point_b, parallel.point_a, 1e-15, "reversed b");

    // Degenerate segment treated as a point.
    let point_segment = closest_points_segments_3d(
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 3.0, 0.0],
    );
    assert!((point_segment.distance - 1.0).abs() < 1e-15);
    vector_close(
        point_segment.point_a,
        [0.0, 0.0, 0.0],
        1e-15,
        "degenerate a",
    );
    vector_close(
        point_segment.point_b,
        [1.0, 0.0, 0.0],
        1e-15,
        "degenerate b",
    );
    assert!(
        (segment_segment_distance_3d(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 3.0, 0.0],
        ) - 1.0)
            .abs()
            < 1e-15
    );

    let on_segment = closest_point_on_segment_3d([0.5, 2.0, 0.0], [0.0; 3], [1.0, 0.0, 0.0]);
    vector_close(on_segment, [0.5, 0.0, 0.0], 1e-15, "on segment");
}

#[test]
fn capsule_capsule_contacts_cover_parallel_skew_endcap_and_ties() {
    let a = capsule([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    // Parallel side-by-side: two points at the segment ends along +X.
    let b = capsule([0.0, 0.4, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    let manifold = capsule_capsule_contact(a, b).expect("parallel overlap");
    assert_eq!(manifold.count, 2);
    vector_close(manifold.normal, [0.0, 1.0, 0.0], 1e-15, "parallel normal");
    for (index, expected_x) in [-1.0, 1.0].into_iter().enumerate() {
        let point = manifold.points[index];
        assert!((point.penetration - 0.1).abs() < 1e-15);
        vector_close(
            point.position,
            [expected_x, 0.2, 0.0],
            1e-14,
            "parallel point",
        );
    }
    // Reversed order flips the normal and keeps both points and penetration.
    let reversed = capsule_capsule_contact(b, a).expect("reversed overlap");
    assert_eq!(reversed.count, 2);
    vector_close(reversed.normal, [0.0, -1.0, 0.0], 1e-15, "reversed normal");
    assert!((reversed.points[0].penetration - 0.1).abs() < 1e-15);
    vector_close(
        reversed.points[0].position,
        [-1.0, 0.2, 0.0],
        1e-14,
        "reversed point",
    );

    // Partial parallel overlap: points sit at the overlap ends.
    let shifted = capsule([-0.5, 0.4, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    let partial = capsule_capsule_contact(a, shifted).expect("partial overlap");
    assert_eq!(partial.count, 2);
    vector_close(
        partial.points[0].position,
        [-1.0, 0.2, 0.0],
        1e-14,
        "partial first",
    );
    vector_close(
        partial.points[1].position,
        [0.5, 0.2, 0.0],
        1e-14,
        "partial second",
    );

    // Skew segments crossing in projection: closest approach is perpendicular.
    let skew = capsule([0.0, 0.3, 0.0], [0.0, 0.0, 1.0], 1.0, 0.25);
    let skew_contact = capsule_capsule_contact(a, skew).expect("skew overlap");
    assert_eq!(skew_contact.count, 1);
    vector_close(skew_contact.normal, [0.0, 1.0, 0.0], 1e-15, "skew normal");
    assert!((skew_contact.points[0].penetration - 0.2).abs() < 1e-15);
    vector_close(
        skew_contact.points[0].position,
        [0.0, 0.15, 0.0],
        1e-14,
        "skew point",
    );

    // Endcap contact: closest points are the touching tips.
    let end_a = capsule([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25);
    let end_b = capsule([1.4, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25);
    let end_contact = capsule_capsule_contact(end_a, end_b).expect("endcap overlap");
    assert_eq!(end_contact.count, 1);
    vector_close(end_contact.normal, [1.0, 0.0, 0.0], 1e-15, "endcap normal");
    assert!((end_contact.points[0].penetration - 0.1).abs() < 1e-15);
    vector_close(
        end_contact.points[0].position,
        [0.7, 0.0, 0.0],
        1e-14,
        "endcap point",
    );
    assert!(
        capsule_capsule_contact(end_a, capsule([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5, 0.25))
            .is_none()
    );

    // Coincident cores: deterministic canonical perpendicular tie-break.
    let same = capsule_capsule_contact(a, a).expect("coincident");
    assert_eq!(same.count, 1);
    assert_eq!(same.normal, [0.0, 1.0, 0.0]);
    assert!((same.points[0].penetration - 0.5).abs() < 1e-15);
    assert_eq!(
        same,
        capsule_capsule_contact(a, a).expect("coincident repeat")
    );
    // Crossing cores at the same centre: deterministic and unit.
    let crossing = capsule([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.25);
    let crossing_contact = capsule_capsule_contact(a, crossing).expect("crossing");
    assert_eq!(crossing_contact.count, 1);
    assert!((norm3(crossing_contact.normal) - 1.0).abs() < 1e-15);
    assert!((crossing_contact.points[0].penetration - 0.5).abs() < 1e-15);
    assert_eq!(
        crossing_contact,
        capsule_capsule_contact(a, crossing).expect("crossing repeat")
    );

    // Tolerance band: separated bodies report negative penetration inside the
    // band and no contact outside it.
    let near = capsule([0.0, 0.51, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    assert!(capsule_capsule_contact_with_tolerance(a, near, 0.005).is_none());
    let band = capsule_capsule_contact_with_tolerance(a, near, 0.02).expect("band");
    assert!((band.points[0].penetration + 0.01).abs() < 1e-15);
    assert!((capsule_capsule_gap_3d(a, near) - 0.01).abs() < 1e-15);
}

#[test]
fn capsule_sphere_contacts_cover_side_cap_inside_and_ties() {
    let a = capsule([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    // Side contact: closest core point is the centre.
    let side = capsule_sphere_contact(a, [0.0, 0.5, 0.0], 0.3).expect("side contact");
    assert_eq!(side.count, 1);
    vector_close(side.normal, [0.0, 1.0, 0.0], 1e-15, "side normal");
    assert!((side.points[0].penetration - 0.05).abs() < 1e-15);
    vector_close(
        side.points[0].position,
        [0.0, 0.225, 0.0],
        1e-14,
        "side point",
    );

    // Endcap contact: closest core point is the segment end.
    let cap = capsule_sphere_contact(a, [1.5, 0.0, 0.0], 0.3).expect("cap contact");
    vector_close(cap.normal, [1.0, 0.0, 0.0], 1e-15, "cap normal");
    assert!((cap.points[0].penetration - 0.05).abs() < 1e-15);
    vector_close(
        cap.points[0].position,
        [1.225, 0.0, 0.0],
        1e-14,
        "cap point",
    );
    assert!(capsule_sphere_contact(a, [2.0, 0.0, 0.0], 0.3).is_none());

    // Sphere centre on the core: deterministic canonical perpendicular (+Y for
    // a core along X) and penetration equal to the radius sum.
    let centred = capsule_sphere_contact(a, [0.0, 0.0, 0.0], 0.1).expect("centred");
    assert_eq!(centred.normal, [0.0, 1.0, 0.0]);
    assert!((centred.points[0].penetration - 0.35).abs() < 1e-15);
    vector_close(
        centred.points[0].position,
        [0.0, 0.075, 0.0],
        1e-14,
        "centred point",
    );
    assert_eq!(
        centred,
        capsule_sphere_contact(a, [0.0, 0.0, 0.0], 0.1).unwrap()
    );

    // Tolerance band.
    let near_center = [0.0, 0.56, 0.0];
    assert!(capsule_sphere_contact_with_tolerance(a, near_center, 0.3, 0.005).is_none());
    let band = capsule_sphere_contact_with_tolerance(a, near_center, 0.3, 0.02).unwrap();
    assert!((band.points[0].penetration + 0.01).abs() < 1e-15);
    let signed = point_capsule_signed_distance_3d(near_center, a);
    assert!((signed - (0.56 - 0.25)).abs() < 1e-15);
    assert!(capsule_sphere_contact(a, near_center, 0.3).is_none());
}

#[test]
#[allow(clippy::too_many_lines)]
fn capsule_obb_contacts_cover_face_edge_endcap_and_deep_penetration() {
    // Capsule lying along the top face of an axis-aligned box: two-point
    // manifold at the segment ends.
    let top_face = OrientedBox3D::axis_aligned([0.0, 0.0, 0.0], [5.0, 0.5, 5.0]).unwrap();
    let resting = capsule([0.0, 0.75, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    let face = capsule_obb_contact(resting, top_face).expect("face touch");
    assert_eq!(face.count, 2);
    vector_close(face.normal, [0.0, -1.0, 0.0], 1e-15, "face normal");
    for (index, expected_x) in [-1.0, 1.0].into_iter().enumerate() {
        assert!(face.points[index].penetration.abs() < 1e-15);
        vector_close(
            face.points[index].position,
            [expected_x, 0.5, 0.0],
            1e-14,
            "face point",
        );
    }
    // Pressed slightly into the box: penetration grows, contact moves inward.
    let pressed = capsule([0.0, 0.7, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    let pressed_face = capsule_obb_contact(pressed, top_face).expect("pressed");
    assert_eq!(pressed_face.count, 2);
    assert!((pressed_face.points[0].penetration - 0.05).abs() < 1e-15);
    vector_close(
        pressed_face.points[0].position,
        [-1.0, 0.475, 0.0],
        1e-14,
        "pressed point",
    );
    // Capsule extending past the box edges: contacts sit at the box edges.
    let long = capsule([0.0, 0.7, 0.0], [1.0, 0.0, 0.0], 8.0, 0.25);
    let long_face = capsule_obb_contact(long, top_face).expect("long overlap");
    assert_eq!(long_face.count, 2);
    vector_close(
        long_face.points[0].position,
        [-5.0, 0.475, 0.0],
        1e-6,
        "long first",
    );
    vector_close(
        long_face.points[1].position,
        [5.0, 0.475, 0.0],
        1e-6,
        "long second",
    );

    // Endcap-on-face: vertical capsule standing on the top face.
    let standing = capsule([0.0, 1.25, 0.0], [0.0, 1.0, 0.0], 0.5, 0.25);
    let endcap = capsule_obb_contact(standing, top_face).expect("endcap touch");
    assert_eq!(endcap.count, 1);
    vector_close(endcap.normal, [0.0, -1.0, 0.0], 1e-15, "endcap normal");
    assert!(endcap.points[0].penetration.abs() < 1e-15);
    vector_close(
        endcap.points[0].position,
        [0.0, 0.5, 0.0],
        1e-14,
        "endcap point",
    );
    // Lifted just above the surface: no contact.
    let lifted = capsule([0.0, 1.26, 0.0], [0.0, 1.0, 0.0], 0.5, 0.25);
    assert!(capsule_obb_contact(lifted, top_face).is_none());

    // Edge contact: capsule parallel to a box edge, outside the corner.
    let cube = OrientedBox3D::axis_aligned([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
    let edge_capsule = capsule([1.15, 1.15, 0.0], [0.0, 0.0, 1.0], 0.5, 0.25);
    let edge = capsule_obb_contact(edge_capsule, cube).expect("edge overlap");
    assert_eq!(edge.count, 2);
    let expected_normal = [
        -std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
        0.0,
    ];
    vector_close(edge.normal, expected_normal, 1e-12, "edge normal");
    let expected_penetration = 0.25 - 0.15 * std::f64::consts::SQRT_2;
    let expected_x = 0.5 * (1.15 + 1.0 + expected_normal[0] * 0.25);
    for (index, expected_z) in [-0.5, 0.5].into_iter().enumerate() {
        assert!((edge.points[index].penetration - expected_penetration).abs() < 1e-12);
        vector_close(
            edge.points[index].position,
            [expected_x, expected_x, expected_z],
            1e-12,
            "edge point",
        );
    }

    // Rotated face contact is rotation-equivariant.
    let angle = 0.6_f64;
    let rotation = quaternion_from_axis_angle([0.0, 0.0, 1.0], angle).unwrap();
    let rotated_box = OrientedBox3D::new([0.0; 3], [5.0, 0.5, 5.0], rotation).unwrap();
    let rotated_capsule = capsule(
        rotate(rotation, [0.0, 0.7, 0.0]),
        rotate(rotation, [1.0, 0.0, 0.0]),
        1.0,
        0.25,
    );
    let rotated = capsule_obb_contact(rotated_capsule, rotated_box).expect("rotated face");
    assert_eq!(rotated.count, 2);
    vector_close(
        rotated.normal,
        rotate(rotation, pressed_face.normal),
        1e-12,
        "rotated normal",
    );
    for index in 0..2 {
        assert!((rotated.points[index].penetration - 0.05).abs() < 1e-12);
        vector_close(
            rotated.points[index].position,
            rotate(rotation, pressed_face.points[index].position),
            1e-12,
            "rotated point",
        );
    }

    // Core inside the box: push out through the nearest face with
    // penetration radius + depth.
    let small_box = OrientedBox3D::axis_aligned([0.0; 3], [0.5, 0.5, 0.5]).unwrap();
    let buried = capsule([0.0; 3], [1.0, 0.0, 0.0], 0.2, 0.1);
    let inside = capsule_obb_contact(buried, small_box).expect("buried");
    assert_eq!(inside.count, 1);
    vector_close(inside.normal, [1.0, 0.0, 0.0], 1e-15, "inside normal");
    assert!((inside.points[0].penetration - 0.4).abs() < 1e-15);
    vector_close(
        inside.points[0].position,
        [-0.5, 0.0, 0.0],
        1e-14,
        "inside point",
    );

    // Core crossing a thin wall: deterministic nearest-face push.
    let wall = OrientedBox3D::axis_aligned([0.0; 3], [0.05, 2.0, 2.0]).unwrap();
    let through = capsule([0.02, 0.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.2);
    let wall_contact = capsule_obb_contact(through, wall).expect("wall");
    assert_eq!(wall_contact.count, 1);
    vector_close(wall_contact.normal, [-1.0, 0.0, 0.0], 1e-15, "wall normal");
    assert!((wall_contact.points[0].penetration - 0.23).abs() < 1e-15);
    vector_close(
        wall_contact.points[0].position,
        [0.05, -0.5, 0.0],
        1e-14,
        "wall point",
    );

    // Axis-aligned helpers agree with the OBB path.
    let box_shape = OrientedBox3D::axis_aligned([0.0, 0.0, 0.0], [5.0, 0.5, 5.0]).unwrap();
    assert_eq!(
        capsule_box_contact(pressed, [0.0; 3], [5.0, 0.5, 5.0]),
        capsule_obb_contact(pressed, box_shape)
    );
    let static_box =
        crate::rigid_3d::StaticBox3D::new([0.0; 3], [5.0, 0.5, 5.0], 0.0, 0.6).unwrap();
    assert_eq!(
        capsule_static_box_contact(pressed, &static_box),
        capsule_obb_contact(pressed, box_shape)
    );

    // Tolerance band: a small gap is reported with negative penetration.
    let hovering = capsule([0.0, 0.76, 0.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    assert!(capsule_obb_contact_with_tolerance(hovering, top_face, 0.005).is_none());
    let band = capsule_obb_contact_with_tolerance(hovering, top_face, 2e-2).expect("band");
    assert!((band.points[0].penetration + 0.01).abs() < 1e-15);
    assert_eq!(band.count, 2);

    // Non-origin box: world contact positions include the box centre.
    let offset_box = OrientedBox3D::axis_aligned([1.0, 2.0, -3.0], [5.0, 0.5, 5.0]).unwrap();
    let offset_capsule = capsule([1.0, 2.7, -3.0], [1.0, 0.0, 0.0], 1.0, 0.25);
    let offset_contact = capsule_obb_contact(offset_capsule, offset_box).expect("offset box");
    assert_eq!(offset_contact.count, 2);
    vector_close(
        offset_contact.normal,
        [0.0, -1.0, 0.0],
        1e-15,
        "offset normal",
    );
    for (index, expected_x) in [0.0, 2.0].into_iter().enumerate() {
        assert!((offset_contact.points[index].penetration - 0.05).abs() < 1e-15);
        vector_close(
            offset_contact.points[index].position,
            [expected_x, 2.475, -3.0],
            1e-14,
            "offset point",
        );
    }

    // Closest-point queries.
    let closest = closest_point_on_obb([3.0, 2.0, -4.0], top_face);
    vector_close(closest, [3.0, 0.5, -4.0], 1e-15, "closest on box");
    assert!((point_obb_distance_3d([3.0, 2.0, -4.0], top_face) - 1.5).abs() < 1e-15);
    assert_eq!(point_obb_distance_3d([0.0, 0.0, 0.0], top_face), 0.0);
    let segment_closest = segment_obb_closest_3d([-1.0, 2.0, 0.0], [1.0, 2.0, 0.0], top_face);
    assert!((segment_closest.distance - 1.5).abs() < 1e-15);
    // Parallel minimizing interval: earliest segment parameter wins.
    vector_close(
        segment_closest.point_on_box,
        [-1.0, 0.5, 0.0],
        1e-15,
        "segment closest box",
    );
    vector_close(
        segment_closest.point_on_segment,
        [-1.0, 2.0, 0.0],
        1e-15,
        "segment closest",
    );
    assert!((segment_closest.segment_parameter).abs() < 1e-15);
}

#[test]
fn point_and_segment_queries_match_brute_force() {
    let mut rng = Lcg(0x9e37_79b9_7f4a_7c15);
    for _ in 0..60 {
        let capsule = capsule(
            rng.point(2.0),
            rng.unit(),
            rng.range(0.0, 1.5),
            rng.range(0.1, 0.6),
        );
        let point = rng.point(4.0);
        let signed = point_capsule_signed_distance_3d(point, capsule);
        // Independent closed-form point-to-segment distance.
        let (start, end) = capsule.endpoints();
        let edge = sub3(end, start);
        let t = (dot3(sub3(point, start), edge) / dot3(edge, edge)).clamp(0.0, 1.0);
        let core = add3(start, scale3(edge, t));
        let expected = norm3(sub3(point, core)) - capsule.radius;
        assert!(
            (signed - expected).abs() < 1e-12,
            "signed={signed} expected={expected}"
        );
        assert!((point_capsule_distance_3d(point, capsule) - signed.max(0.0)).abs() < 1e-15);
        let surface = closest_point_on_capsule(point, capsule);
        assert!(point_capsule_signed_distance_3d(surface, capsule).abs() < 1e-9);
        let closest_core = closest_point_on_capsule_segment(point, capsule);
        vector_close(
            closest_core,
            closest_point_on_segment_3d(point, capsule.endpoints().0, capsule.endpoints().1),
            1e-15,
            "closest core",
        );
    }
}

#[test]
fn randomized_segment_and_obb_closest_approaches_are_consistent() {
    let mut rng = Lcg(0x1234_5678_9abc_def0);
    for _ in 0..120 {
        let a0 = rng.point(3.0);
        let a1 = rng.point(3.0);
        let b0 = rng.point(3.0);
        let b1 = rng.point(3.0);
        let closest = closest_points_segments_3d(a0, a1, b0, b1);
        // Reported points lie on their segments and match the distance.
        let expected_a = add3(a0, scale3(sub3(a1, a0), closest.s));
        let expected_b = add3(b0, scale3(sub3(b1, b0), closest.t));
        vector_close(closest.point_a, expected_a, 1e-12, "reported a");
        vector_close(closest.point_b, expected_b, 1e-12, "reported b");
        assert!((closest.distance - norm3(sub3(closest.point_a, closest.point_b))).abs() < 1e-12);
        // Noise-floor optimality: dense sampling cannot beat the reported
        // distance, and the reported pair is at least as good as sampling.
        let samples = 80usize;
        let mut best_sample = f64::INFINITY;
        for i in 0..=samples {
            let s = i as f64 / samples as f64;
            let pa = add3(a0, scale3(sub3(a1, a0), s));
            for j in 0..=samples {
                let t = j as f64 / samples as f64;
                let pb = add3(b0, scale3(sub3(b1, b0), t));
                best_sample = best_sample.min(norm3(sub3(pa, pb)));
            }
        }
        assert!(
            closest.distance <= best_sample + 1e-9,
            "distance {} above sampled {best_sample}",
            closest.distance
        );
        // Local optimality: perturbing either parameter cannot improve.
        for delta in [-1e-3, 1e-3] {
            let s = (closest.s + delta).clamp(0.0, 1.0);
            let t = (closest.t + delta).clamp(0.0, 1.0);
            let pa_s = add3(a0, scale3(sub3(a1, a0), s));
            let pb_t = add3(b0, scale3(sub3(b1, b0), t));
            assert!(
                norm3(sub3(pa_s, closest.point_b)) >= closest.distance - 1e-9,
                "s perturbation improved"
            );
            assert!(
                norm3(sub3(closest.point_a, pb_t)) >= closest.distance - 1e-9,
                "t perturbation improved"
            );
        }
        assert_eq!(closest, closest_points_segments_3d(a0, a1, b0, b1));

        // OBB closest approach against dense sampling.
        let obb = OrientedBox3D::new(
            rng.point(2.0),
            [
                rng.range(0.2, 1.5),
                rng.range(0.2, 1.5),
                rng.range(0.2, 1.5),
            ],
            quaternion_from_axis_angle(rng.unit(), rng.range(-3.0, 3.0)).unwrap(),
        )
        .unwrap();
        let segment = segment_obb_closest_3d(a0, a1, obb);
        let expected_point = add3(a0, scale3(sub3(a1, a0), segment.segment_parameter));
        vector_close(
            segment.point_on_segment,
            expected_point,
            1e-12,
            "segment point",
        );
        assert!(
            (segment.distance - point_obb_distance_3d(segment.point_on_segment, obb)).abs() < 1e-9
        );
        let mut best = f64::INFINITY;
        for step in 0..=200 {
            let point = add3(a0, scale3(sub3(a1, a0), step as f64 / 200.0));
            best = best.min(point_obb_distance_3d(point, obb));
        }
        assert!(
            segment.distance <= best + 1e-9,
            "obb distance {} above sampled {best}",
            segment.distance
        );
    }
}

#[test]
fn randomized_capsule_obb_contacts_are_consistent_with_closest_distance() {
    let mut rng = Lcg(0xfeed_face_cafe_beef);
    let tolerance = 1e-9;
    let mut contacts = 0usize;
    for _ in 0..160 {
        let shape = capsule(
            rng.point(2.0),
            rng.unit(),
            rng.range(0.0, 1.2),
            rng.range(0.1, 0.6),
        );
        let obb = OrientedBox3D::new(
            rng.point(1.5),
            [
                rng.range(0.2, 1.5),
                rng.range(0.2, 1.5),
                rng.range(0.2, 1.5),
            ],
            quaternion_from_axis_angle(rng.unit(), rng.range(-3.0, 3.0)).unwrap(),
        )
        .unwrap();
        let (start, end) = shape.endpoints();
        let closest = segment_obb_closest_3d(start, end, obb);
        let contact = capsule_obb_contact_with_tolerance(shape, obb, tolerance);
        if closest.distance > shape.radius + tolerance {
            assert!(
                contact.is_none(),
                "unexpected contact at distance {}",
                closest.distance
            );
            continue;
        }
        let contact = contact.expect("contact expected");
        contacts += 1;
        // The manifold contains the closest-approach point (deepest
        // penetration); a second point may sit at the far edge of the contact
        // band with negative penetration.
        let deepest_penetration = contact.points[..contact.count]
            .iter()
            .map(|point| point.penetration)
            .fold(f64::NEG_INFINITY, f64::max);
        if closest.distance > 1e-12 {
            assert!(
                (deepest_penetration - (shape.radius - closest.distance)).abs() < 1e-9,
                "penetration {deepest_penetration} distance {} expected {}",
                closest.distance,
                shape.radius - closest.distance
            );
        } else {
            assert!(deepest_penetration >= shape.radius - 1e-9);
        }
        for index in 0..contact.count {
            let penetration = contact.points[index].penetration;
            assert!(penetration >= -tolerance - 1e-9);
            assert!(finite3(contact.points[index].position));
        }
    }
    assert!(
        contacts > 20,
        "random sample produced few contacts: {contacts}"
    );
}

#[test]
fn randomized_ray_capsule_hits_and_normals_are_on_the_surface() {
    let mut rng = Lcg(0x0bad_5eed_1234_5678);
    let mut hits = 0usize;
    for _ in 0..120 {
        let shape = capsule(
            rng.point(2.0),
            rng.unit(),
            rng.range(0.0, 1.2),
            rng.range(0.15, 0.6),
        );
        let (start, end) = shape.endpoints();
        let core_target = add3(start, scale3(sub3(end, start), rng.next()));
        let target = add3(
            core_target,
            scale3(rng.unit(), shape.radius * 0.5 * rng.next()),
        );
        let origin = add3(target, scale3(rng.unit(), rng.range(2.0, 6.0)));
        let direction = sub3(target, origin);
        let (time, normal) = ray_capsule(origin, direction, shape).expect("ray should hit");
        assert!(time >= 0.0 && time.is_finite());
        let unit_direction = normalize3(direction).unwrap();
        let point = add3(origin, scale3(unit_direction, time));
        assert!(
            point_capsule_signed_distance_3d(point, shape).abs() < 1e-7,
            "hit point not on surface: {}",
            point_capsule_signed_distance_3d(point, shape)
        );
        assert!((norm3(normal) - 1.0).abs() < 1e-12);
        // The normal points outward from the core.
        let core = closest_point_on_capsule_segment(point, shape);
        let outward = sub3(point, core);
        assert!(dot3(normal, outward) > 0.0);
        // A tiny step along the normal leaves the capsule; the opposite enters.
        assert!(point_capsule_signed_distance_3d(add3(point, scale3(normal, 1e-4)), shape) > 0.0);
        assert!(point_capsule_signed_distance_3d(add3(point, scale3(normal, -1e-4)), shape) < 0.0);
        hits += 1;
    }
    assert_eq!(hits, 120);

    // Deterministic direct cases.
    let shape = capsule([0.0; 3], [1.0, 0.0, 0.0], 1.0, 0.5);
    let (time, normal) = ray_capsule([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], shape).unwrap();
    assert!((time - 4.5).abs() < 1e-12);
    vector_close(normal, [0.0, 1.0, 0.0], 1e-12, "cylinder ray");
    let (time, normal) = ray_capsule([-3.0, 0.0, 0.0], [1.0, 0.0, 0.0], shape).unwrap();
    assert!((time - 1.5).abs() < 1e-12);
    vector_close(normal, [-1.0, 0.0, 0.0], 1e-12, "cap ray");
    let (time, normal) = ray_capsule([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], shape).unwrap();
    assert!((time - 0.5).abs() < 1e-12);
    vector_close(normal, [0.0, 1.0, 0.0], 1e-12, "inside exit");
    let (time, normal) = ray_capsule([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], shape).unwrap();
    assert!((time - 1.5).abs() < 1e-12);
    vector_close(normal, [1.0, 0.0, 0.0], 1e-12, "inside axial exit");
    let (time, normal) = ray_capsule([0.0, 0.5, 0.0], [0.0, 1.0, 0.0], shape).unwrap();
    assert!(time.abs() < 1e-12);
    vector_close(normal, [0.0, 1.0, 0.0], 1e-12, "surface exit");
    assert!(ray_capsule([0.0, 5.0, 2.0], [0.0, -1.0, 0.0], shape).is_none());
    assert!(ray_capsule([0.0, 5.0, 0.0], [0.0, 0.0, 0.0], shape).is_none());
    assert!(ray_capsule([f64::NAN, 0.0, 0.0], [0.0, -1.0, 0.0], shape).is_none());
    let invalid = OrientedCapsule3 {
        center: [0.0; 3],
        axis: [0.0; 3],
        half_segment: 1.0,
        radius: 0.5,
    };
    assert!(ray_capsule([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], invalid).is_none());
}

#[test]
fn query_sweeps_cover_capsule_sphere_and_obb_targets() {
    let moving = capsule([0.0; 3], [1.0, 0.0, 0.0], 1.0, 0.25);
    // Head-on sphere hit: exact entry fraction.
    let (fraction, normal, point) =
        sweep_capsule_against_sphere_3d(moving, [3.0, 0.0, 0.0], [3.0, 0.0, 0.0], 0.3, 1e-9)
            .expect("sphere sweep");
    assert!((fraction - 1.45 / 3.0).abs() < 1e-6, "fraction={fraction}");
    vector_close(normal, [-1.0, 0.0, 0.0], 1e-9, "sphere sweep normal");
    vector_close(point, [2.7, 0.0, 0.0], 1e-6, "sphere sweep point");
    // Miss: lateral pass.
    assert!(
        sweep_capsule_against_sphere_3d(moving, [0.0, 0.0, 5.0], [3.0, 0.0, 0.0], 0.3, 1e-9)
            .is_none()
    );

    // Head-on capsule-capsule hit.
    let target = capsule([3.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.5, 0.25);
    let (fraction, normal, point) =
        sweep_capsule_against_capsule_3d(moving, [3.0, 0.0, 0.0], target, 1e-9)
            .expect("capsule sweep");
    assert!((fraction - 0.5).abs() < 1e-6, "fraction={fraction}");
    vector_close(normal, [-1.0, 0.0, 0.0], 1e-9, "capsule sweep normal");
    vector_close(point, [2.75, 0.0, 0.0], 1e-6, "capsule sweep point");
    assert!(sweep_capsule_against_capsule_3d(moving, [0.0, 0.0, 5.0], target, 1e-9).is_none());

    // Head-on box hit from below: capsule top at y = 0.25, box bottom at 1.5.
    let target_box = OrientedBox3D::axis_aligned([0.0, 2.0, 0.0], [5.0, 0.5, 5.0]).unwrap();
    let (fraction, normal, point) =
        sweep_capsule_against_obb_3d(moving, [0.0, 3.0, 0.0], target_box, 1e-9).expect("box sweep");
    assert!((fraction - 1.25 / 3.0).abs() < 1e-6, "fraction={fraction}");
    vector_close(normal, [0.0, -1.0, 0.0], 1e-9, "box sweep normal");
    assert!(
        (point[1] - 1.5).abs() < 1e-6,
        "box sweep point y={}",
        point[1]
    );
    // Miss: capsule stays well below the box.
    assert!(sweep_capsule_against_obb_3d(moving, [0.0, 1.0, 0.0], target_box, 1e-9).is_none());

    // Rotated box hit: verify the reported fraction is consistent with a
    // contact at that pose and no contact well before.
    let rotation = quaternion_from_axis_angle([0.0, 0.0, 1.0], 0.5).unwrap();
    let rotated_box = OrientedBox3D::new([2.0, 0.0, 0.0], [0.2, 1.0, 1.0], rotation).unwrap();
    let displacement = [5.0, 0.0, 0.0];
    let (fraction, normal, point) =
        sweep_capsule_against_obb_3d(moving, displacement, rotated_box, 1e-9).expect("rotated box");
    assert!(fraction > 0.0 && fraction < 1.0, "fraction={fraction}");
    let impact = capsule(
        add3(moving.center, scale3(displacement, fraction)),
        moving.axis,
        moving.half_segment,
        moving.radius,
    );
    let contact = capsule_obb_contact_with_tolerance(impact, rotated_box, 2e-9)
        .expect("contact at reported fraction");
    assert!(contact.points[0].penetration >= -2e-9 - 1e-11);
    assert!((norm3(normal) - 1.0).abs() < 1e-12);
    assert!(finite3(point));
    if fraction > 0.02 {
        let earlier = capsule(
            add3(moving.center, scale3(displacement, fraction - 0.02)),
            moving.axis,
            moving.half_segment,
            moving.radius,
        );
        assert!(capsule_obb_contact_with_tolerance(earlier, rotated_box, 2e-9).is_none());
    }

    // Initial contact returns fraction zero with the target-to-capsule normal.
    let touching = capsule([0.0; 3], [1.0, 0.0, 0.0], 1.0, 0.25);
    let (fraction, normal, _) =
        sweep_capsule_against_sphere_3d(touching, [2.0, 0.0, 0.0], [1.55, 0.0, 0.0], 0.3, 1e-6)
            .expect("initial contact");
    assert!(fraction < 1e-6);
    vector_close(normal, [-1.0, 0.0, 0.0], 1e-6, "initial normal");

    // Random pure-translation sweeps: a reported hit is contact-consistent
    // and not obviously preceded by contact.
    let mut rng = Lcg(0x5151_2323_9999_0001);
    let mut hits = 0usize;
    for _ in 0..40 {
        let shape = capsule(
            rng.point(1.0),
            rng.unit(),
            rng.range(0.1, 1.0),
            rng.range(0.15, 0.5),
        );
        let target_center = rng.point(4.0);
        let target_radius = rng.range(0.2, 0.6);
        let start_direction = normalize3(sub3(target_center, shape.center)).unwrap();
        let displacement = scale3(start_direction, rng.range(3.0, 8.0));
        let tolerance = 1e-7;
        if let Some((fraction, normal, point)) = sweep_capsule_against_sphere_3d(
            shape,
            displacement,
            target_center,
            target_radius,
            tolerance,
        ) {
            hits += 1;
            assert!((0.0..=1.0).contains(&fraction));
            assert!((norm3(normal) - 1.0).abs() < 1e-9);
            assert!(finite3(point));
            let impact = capsule(
                add3(shape.center, scale3(displacement, fraction)),
                shape.axis,
                shape.half_segment,
                shape.radius,
            );
            let gap = point_capsule_signed_distance_3d(target_center, impact) - target_radius;
            assert!(gap <= tolerance + 1e-6, "reported fraction gap={gap}");
        }
    }
    assert!(hits > 10, "random sweep hits={hits}");
}

#[test]
fn contact_tolerance_helpers_are_size_relative_and_finite() {
    let a = capsule([0.0; 3], [0.0, 1.0, 0.0], 1.0, 0.5);
    let b = capsule([0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.5);
    let tolerance = capsule_capsule_tolerance_3d(a, b);
    assert!(tolerance > 0.0 && tolerance.is_finite());
    assert!(tolerance < 1e-10);
    // Invalid geometry yields NaN query results rather than panics.
    let invalid = OrientedCapsule3 {
        center: [f64::NAN; 3],
        axis: [0.0, 1.0, 0.0],
        half_segment: 1.0,
        radius: 0.5,
    };
    assert!(capsule_capsule_gap_3d(invalid, b).is_nan());
    assert!(point_capsule_signed_distance_3d([0.0; 3], invalid).is_nan());
    assert!(point_capsule_distance_3d([0.0; 3], invalid).is_nan());
    assert!(closest_point_on_capsule([0.0; 3], invalid)[0].is_nan());
    assert!(ray_capsule([0.0; 3], [1.0, 0.0, 0.0], invalid).is_none());
    assert!(capsule_capsule_contact_with_tolerance(a, b, -1.0).is_none());
    assert!(
        capsule_obb_contact_with_tolerance(
            a,
            OrientedBox3D::axis_aligned([0.0; 3], [1.0; 3]).unwrap(),
            f64::NAN,
        )
        .is_none()
    );
}
