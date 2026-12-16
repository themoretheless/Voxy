//! Mesh-level contacts, gaps, overlaps and nearest-triangle queries.
//!
//! These helpers run the exact per-triangle contacts of [`super::contacts`]
//! through the deterministic BVH broad phase and provide exact branch-and-bound
//! gap/overlap queries in ascending triangle order.
use super::CONTACT_TOLERANCE_FACTOR;
use super::contacts::{
    MeshContact, shape_bounding_radius, shape_triangle_contact_with_tolerance, shape_triangle_gap,
    shape_triangle_proximity, triangle_tolerance,
};
use super::mesh::{TriangleMesh3D, point_aabb_distance_squared};
use crate::math::{add, sub};
use crate::oriented_3d::Obb3;
use crate::oriented_capsule_3d::OrientedCapsule3;
use crate::oriented_composite_3d::{CompositeWorldShape, OrientedCompositeBody3D};

fn shape_center(shape: CompositeWorldShape) -> [f64; 3] {
    match shape {
        CompositeWorldShape::Box(obb) => obb.center,
        CompositeWorldShape::Capsule(capsule) => capsule.center,
        CompositeWorldShape::Sphere { center, .. } => center,
    }
}

/// Signed lower bound on the gap between a shape and any triangle inside an
/// axis-aligned node box: `distance(center, node_box) - bounding_radius`.
///
/// Unlike an AABB-AABB distance this can be negative, so it remains a valid
/// lower bound for overlapping shapes during branch-and-bound pruning.
fn shape_node_lower_bound(
    shape: CompositeWorldShape,
    node_min: [f64; 3],
    node_max: [f64; 3],
) -> f64 {
    point_aabb_distance_squared(shape_center(shape), node_min, node_max).sqrt()
        - shape_bounding_radius(shape)
}

fn shape_aabb(shape: CompositeWorldShape) -> ([f64; 3], [f64; 3]) {
    let aabb = shape.aabb();
    (
        sub(aabb.center, aabb.half_extents),
        add(aabb.center, aabb.half_extents),
    )
}

// ---------------------------------------------------------------------------
// Mesh-level contacts, gaps and overlaps
// ---------------------------------------------------------------------------

fn expanded_aabb(shape: CompositeWorldShape, margin: f64) -> ([f64; 3], [f64; 3]) {
    let (min, max) = shape_aabb(shape);
    (
        [min[0] - margin, min[1] - margin, min[2] - margin],
        [max[0] + margin, max[1] + margin, max[2] + margin],
    )
}

/// Contacts between one world shape and every mesh triangle within the
/// explicit tolerance band, in ascending triangle-index order; `part` is
/// `None`.
#[must_use]
pub fn shape_mesh_contacts_with_tolerance(
    shape: CompositeWorldShape,
    mesh: &TriangleMesh3D,
    tolerance: f64,
) -> Vec<MeshContact> {
    let mut contacts = Vec::new();
    if !shape.valid() || !tolerance.is_finite() || tolerance < 0.0 || mesh.is_empty() {
        return contacts;
    }
    let (min, max) = expanded_aabb(shape, tolerance);
    let mut candidates = Vec::new();
    mesh.query_aabb_raw(min, max, &mut candidates);
    for &triangle_index in &candidates {
        let triangle = mesh.triangle(triangle_index as usize);
        if let Some(manifold) = shape_triangle_contact_with_tolerance(shape, &triangle, tolerance) {
            contacts.push(MeshContact {
                triangle: triangle_index as usize,
                part: None,
                manifold,
            });
        }
    }
    contacts
}

/// Contacts between one world shape and the mesh using the per-triangle
/// size-relative base tolerance, in ascending triangle-index order.
#[must_use]
pub fn shape_mesh_contacts(shape: CompositeWorldShape, mesh: &TriangleMesh3D) -> Vec<MeshContact> {
    let mut contacts = Vec::new();
    if !shape.valid() || mesh.is_empty() {
        return contacts;
    }
    let margin =
        CONTACT_TOLERANCE_FACTOR * shape.max_extent().max(mesh.max_triangle_extent()).max(1.0);
    let (min, max) = expanded_aabb(shape, margin);
    let mut candidates = Vec::new();
    mesh.query_aabb_raw(min, max, &mut candidates);
    for &triangle_index in &candidates {
        let triangle = mesh.triangle(triangle_index as usize);
        let tolerance = triangle_tolerance(shape, &triangle);
        if let Some(manifold) = shape_triangle_contact_with_tolerance(shape, &triangle, tolerance) {
            contacts.push(MeshContact {
                triangle: triangle_index as usize,
                part: None,
                manifold,
            });
        }
    }
    contacts
}

/// Sphere/mesh contacts (base tolerance) in ascending triangle order.
#[must_use]
pub fn sphere_mesh_contacts(
    center: [f64; 3],
    radius: f64,
    mesh: &TriangleMesh3D,
) -> Vec<MeshContact> {
    shape_mesh_contacts(CompositeWorldShape::Sphere { center, radius }, mesh)
}

/// Sphere/mesh contacts with an explicit uniform tolerance band.
#[must_use]
pub fn sphere_mesh_contacts_with_tolerance(
    center: [f64; 3],
    radius: f64,
    mesh: &TriangleMesh3D,
    tolerance: f64,
) -> Vec<MeshContact> {
    shape_mesh_contacts_with_tolerance(
        CompositeWorldShape::Sphere { center, radius },
        mesh,
        tolerance,
    )
}

/// Capsule/mesh contacts (base tolerance) in ascending triangle order.
#[must_use]
pub fn capsule_mesh_contacts(capsule: OrientedCapsule3, mesh: &TriangleMesh3D) -> Vec<MeshContact> {
    shape_mesh_contacts(CompositeWorldShape::Capsule(capsule), mesh)
}

/// Capsule/mesh contacts with an explicit uniform tolerance band.
#[must_use]
pub fn capsule_mesh_contacts_with_tolerance(
    capsule: OrientedCapsule3,
    mesh: &TriangleMesh3D,
    tolerance: f64,
) -> Vec<MeshContact> {
    shape_mesh_contacts_with_tolerance(CompositeWorldShape::Capsule(capsule), mesh, tolerance)
}

/// OBB/mesh contacts (base tolerance) in ascending triangle order.
#[must_use]
pub fn obb_mesh_contacts(obb: Obb3, mesh: &TriangleMesh3D) -> Vec<MeshContact> {
    shape_mesh_contacts(CompositeWorldShape::Box(obb), mesh)
}

/// OBB/mesh contacts with an explicit uniform tolerance band.
#[must_use]
pub fn obb_mesh_contacts_with_tolerance(
    obb: Obb3,
    mesh: &TriangleMesh3D,
    tolerance: f64,
) -> Vec<MeshContact> {
    shape_mesh_contacts_with_tolerance(CompositeWorldShape::Box(obb), mesh, tolerance)
}

fn composite_world_shapes(body: &OrientedCompositeBody3D) -> Vec<CompositeWorldShape> {
    body.shape
        .parts
        .iter()
        .map(|part| part.world_shape(body.center, body.orientation))
        .collect()
}

/// Contacts between every part of a dynamic composite and the mesh with an
/// explicit uniform tolerance band, ordered by ascending part index and then
/// ascending triangle index.
#[must_use]
pub fn composite_mesh_contacts_with_tolerance(
    body: &OrientedCompositeBody3D,
    mesh: &TriangleMesh3D,
    tolerance: f64,
) -> Vec<MeshContact> {
    let mut contacts = Vec::new();
    if !body.valid() || !tolerance.is_finite() || tolerance < 0.0 || mesh.is_empty() {
        return contacts;
    }
    let shapes = composite_world_shapes(body);
    for (part_index, shape) in shapes.iter().enumerate() {
        let (min, max) = expanded_aabb(*shape, tolerance);
        let mut candidates = Vec::new();
        mesh.query_aabb_raw(min, max, &mut candidates);
        for &triangle_index in &candidates {
            let triangle = mesh.triangle(triangle_index as usize);
            if let Some(manifold) =
                shape_triangle_contact_with_tolerance(*shape, &triangle, tolerance)
            {
                contacts.push(MeshContact {
                    triangle: triangle_index as usize,
                    part: Some(part_index),
                    manifold,
                });
            }
        }
    }
    contacts
}

/// Contacts between every part of a dynamic composite and the mesh using
/// per-triangle base tolerance, ordered by ascending part index and then
/// ascending triangle index.
#[must_use]
pub fn composite_mesh_contacts(
    body: &OrientedCompositeBody3D,
    mesh: &TriangleMesh3D,
) -> Vec<MeshContact> {
    let mut contacts = Vec::new();
    if !body.valid() || mesh.is_empty() {
        return contacts;
    }
    let shapes = composite_world_shapes(body);
    for (part_index, shape) in shapes.iter().enumerate() {
        let margin =
            CONTACT_TOLERANCE_FACTOR * shape.max_extent().max(mesh.max_triangle_extent()).max(1.0);
        let (min, max) = expanded_aabb(*shape, margin);
        let mut candidates = Vec::new();
        mesh.query_aabb_raw(min, max, &mut candidates);
        for &triangle_index in &candidates {
            let triangle = mesh.triangle(triangle_index as usize);
            let tolerance = triangle_tolerance(*shape, &triangle);
            if let Some(manifold) =
                shape_triangle_contact_with_tolerance(*shape, &triangle, tolerance)
            {
                contacts.push(MeshContact {
                    triangle: triangle_index as usize,
                    part: Some(part_index),
                    manifold,
                });
            }
        }
    }
    contacts
}

/// Minimum signed separating gap between a world shape and the mesh over all
/// triangles (`f64::INFINITY` for an empty mesh or invalid geometry). Uses a
/// BVH branch-and-bound with an AABB lower bound, so the result is exact.
#[must_use]
pub fn shape_mesh_gap(shape: CompositeWorldShape, mesh: &TriangleMesh3D) -> f64 {
    if !shape.valid() || mesh.is_empty() {
        return f64::INFINITY;
    }
    mesh.search_min_gap(
        |node_min, node_max| shape_node_lower_bound(shape, node_min, node_max),
        |_, triangle| shape_triangle_gap(shape, triangle),
    )
    .0
}

fn shape_mesh_proximity(
    shape: CompositeWorldShape,
    mesh: &TriangleMesh3D,
) -> Option<(f64, [f64; 3], usize)> {
    if !shape.valid() || mesh.is_empty() {
        return None;
    }
    let (_, triangle_index) = mesh.search_min_gap(
        |node_min, node_max| shape_node_lower_bound(shape, node_min, node_max),
        |_, triangle| shape_triangle_gap(shape, triangle),
    );
    let triangle_index = triangle_index?;
    let triangle = mesh.triangle(triangle_index);
    let (gap, normal) = shape_triangle_proximity(shape, &triangle)?;
    Some((gap, normal, triangle_index))
}

/// Minimum signed separating gap between a sphere and the mesh.
#[must_use]
pub fn sphere_mesh_gap(center: [f64; 3], radius: f64, mesh: &TriangleMesh3D) -> f64 {
    shape_mesh_gap(CompositeWorldShape::Sphere { center, radius }, mesh)
}

/// Minimum signed separating gap between an oriented capsule and the mesh.
#[must_use]
pub fn capsule_mesh_gap(capsule: OrientedCapsule3, mesh: &TriangleMesh3D) -> f64 {
    shape_mesh_gap(CompositeWorldShape::Capsule(capsule), mesh)
}

/// Minimum signed separating gap between an OBB and the mesh.
#[must_use]
pub fn obb_mesh_gap(obb: Obb3, mesh: &TriangleMesh3D) -> f64 {
    shape_mesh_gap(CompositeWorldShape::Box(obb), mesh)
}

/// Minimum signed separating gap between a composite (over all parts) and the
/// mesh.
#[must_use]
pub fn composite_mesh_gap(body: &OrientedCompositeBody3D, mesh: &TriangleMesh3D) -> f64 {
    if !body.valid() || mesh.is_empty() {
        return f64::INFINITY;
    }
    let shapes = composite_world_shapes(body);
    mesh.search_min_gap(
        |node_min, node_max| {
            shapes
                .iter()
                .map(|shape| shape_node_lower_bound(*shape, node_min, node_max))
                .fold(f64::INFINITY, f64::min)
        },
        |_, triangle| {
            shapes
                .iter()
                .map(|shape| shape_triangle_gap(*shape, triangle))
                .fold(f64::INFINITY, f64::min)
        },
    )
    .0
}

/// True when a world shape overlaps or touches any mesh triangle.
#[must_use]
pub fn shape_overlaps_mesh(shape: CompositeWorldShape, mesh: &TriangleMesh3D) -> bool {
    shape_mesh_gap(shape, mesh) <= 0.0
}

/// True when a sphere overlaps or touches the mesh.
#[must_use]
pub fn sphere_overlaps_mesh(center: [f64; 3], radius: f64, mesh: &TriangleMesh3D) -> bool {
    shape_overlaps_mesh(CompositeWorldShape::Sphere { center, radius }, mesh)
}

/// True when an oriented capsule overlaps or touches the mesh.
#[must_use]
pub fn capsule_overlaps_mesh(capsule: OrientedCapsule3, mesh: &TriangleMesh3D) -> bool {
    shape_overlaps_mesh(CompositeWorldShape::Capsule(capsule), mesh)
}

/// True when an OBB overlaps or touches the mesh.
#[must_use]
pub fn obb_overlaps_mesh(obb: Obb3, mesh: &TriangleMesh3D) -> bool {
    shape_overlaps_mesh(CompositeWorldShape::Box(obb), mesh)
}

/// True when any part of a composite overlaps or touches the mesh.
#[must_use]
pub fn composite_overlaps_mesh(body: &OrientedCompositeBody3D, mesh: &TriangleMesh3D) -> bool {
    composite_mesh_gap(body, mesh) <= 0.0
}

/// `(gap, normal, triangle index)` for a shape against its closest mesh
/// triangle, used by position projection and sweeps. `None` for an empty mesh
/// or invalid geometry.
pub(crate) fn shape_mesh_nearest(
    shape: CompositeWorldShape,
    mesh: &TriangleMesh3D,
) -> Option<(f64, [f64; 3], usize)> {
    shape_mesh_proximity(shape, mesh)
}
