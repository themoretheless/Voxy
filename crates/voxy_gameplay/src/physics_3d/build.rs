//! Scene sampling for the 3D rigid-body solver: oriented boxes, spheres,
//! capsules, composites and static triangles.
//!
//! Dynamic and static boxes are read as oriented boxes: the root rotation is
//! the body orientation and the X/Y/Z scale multiplies the configured size.
//! Capsules read their root rotation too: the capsule symmetry axis is the
//! rotated local `+Y` axis. Rigid composites read their root rotation as the
//! assembly orientation: part offsets and per-axis scales are applied in the
//! root frame and then rotated into the world. Historical box-only parts share
//! the root rotation and become oriented part boxes; extended parts (capsules
//! or non-identity local rotations) become core oriented composite parts with
//! their own local orientation, and the whole extended composite is kept as a
//! core composite body rather than part boxes. Root scale acts componentwise on
//! each part's local dimensions before its local rotation: box centres scale by
//! the root scale and box half extents by the per-axis root scale; capsule
//! axis half-length scales with the root scale along its local `+Y` axis, and
//! its radius scales with the root scale on the perpendicular axes, which must
//! be equal (`x` and `z` scale; an unequal perpendicular scale would make the
//! circular cross-section elliptical and is rejected). See
//! `composite_scene_parts` for the exact formulas.
//! Static composites are placed by their world transform (translation, rotation
//! and orthogonal positive scale): identity box parts become oriented static
//! boxes; extended static parts become static core composites with the same
//! per-part scaling rules and are exact in oriented/mesh/joint paths. The legacy
//! mixed solver still
//! receives axis-aligned views: axis-aligned boxes and vertical capsules keep
//! their exact geometry, while a rotated box is represented by its enclosing
//! world AABB and a tilted capsule by a conservative vertical bounding capsule
//! (documented residuals in mixed scenes). Static composite parts become
//! conservative AABBs in legacy scenes; dynamic composites are only allowed in
//! oriented-capable scenes.
use super::*;
use physics::capsule_3d::{CapsuleBody3D, StaticCapsule3D as LegacyStaticCapsule3D};
use physics::oriented_3d::{
    ObbBody3D, QUAT_IDENTITY, StaticObb3D, quat_axes, quat_normalize, quat_rotate,
};
use physics::oriented_capsule_3d::{OrientedCapsuleBody3D, StaticOrientedCapsule3D};
use physics::oriented_triangle_3d::TriangleMesh3D as OrientedTriangleMesh3D;

/// Builds the bounded oriented triangle mesh from the scene's world-space
/// static triangles, preserving `collect_triangles` order so mesh triangle
/// indices match the scene's triangle/owner lists. Returns `None` when there
/// are no triangles or the descriptors cannot form a valid bounded mesh
/// (degenerate triangle, or vertices/extent beyond the mesh core limits); such
/// scenes keep the historical legacy mixed path.
pub(super) fn oriented_triangle_mesh(
    triangles: &[StaticTriangle3D],
) -> Option<OrientedTriangleMesh3D> {
    if triangles.is_empty() {
        return None;
    }
    let raw: Vec<[[f64; 3]; 3]> = triangles.iter().map(|t| [t.a, t.b, t.c]).collect();
    OrientedTriangleMesh3D::from_triangles(&raw).ok()
}

pub(super) fn dynamic_boxes(
    scene: &SceneGraph,
    max_bodies: usize,
) -> Result<Vec<SceneBody3>, GameplayError> {
    let mut bodies = Vec::new();
    for (owner, body) in scene.components::<RigidBody3D>() {
        if !body.valid() {
            return Err("invalid game.rigid-body-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if bodies.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let (center, half_extents, orientation) = body_geometry(scene, owner, local, body.size)?;
        let body = ObbBody3D::new_oriented(
            center,
            half_extents,
            orientation,
            f64::from(body.mass),
            f64::from(body.restitution),
            f64::from(body.friction),
        )
        .map_err(|error| error.to_string())?;
        bodies.push(SceneBody3 { owner, body });
    }
    Ok(bodies)
}

pub(super) fn static_boxes(
    scene: &SceneGraph,
    box_limit: usize,
    used: usize,
    statics: &mut Vec<StaticObb3D>,
    static_owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, body) in scene.components::<StaticBody3D>() {
        if !body.valid() {
            return Err("invalid game.static-body-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + statics.len() >= box_limit {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let (center, half_extents, orientation) = body_geometry(scene, owner, local, body.size)?;
        statics.push(
            StaticObb3D::new_oriented(
                center,
                half_extents,
                orientation,
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        );
        static_owners.push(owner);
    }
    Ok(())
}

pub(super) fn collect_spheres(
    scene: &SceneGraph,
    max_bodies: usize,
    used: usize,
    spheres: &mut Vec<SceneSphere3>,
    sphere_statics: &mut Vec<PhysicsStaticSphere3D>,
    owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, body) in scene.components::<RigidSphere3D>() {
        if !body.valid() {
            return Err("invalid game.rigid-sphere-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + spheres.len() + sphere_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let center = sphere_center(scene, owner, local)?;
        let mut body = SphereBody3D::new(
            center,
            f64::from(body.radius) * f64::from(local.scale.x),
            f64::from(body.mass),
            f64::from(body.restitution),
            f64::from(body.friction),
        )
        .map_err(|error| error.to_string())?;
        body.set_orientation(local.rotation.to_array().map(f64::from))
            .map_err(|error| error.to_string())?;
        spheres.push(SceneSphere3 { owner, body });
    }
    for (owner, body) in scene.components::<StaticSphere3D>() {
        if !body.valid() {
            return Err("invalid game.static-sphere-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + spheres.len() + sphere_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let center = sphere_center(scene, owner, local)?;
        sphere_statics.push(
            PhysicsStaticSphere3D::new(
                center,
                f64::from(body.radius) * f64::from(local.scale.x),
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        );
        owners.push(owner);
    }
    Ok(())
}

/// Samples dynamic `RigidComposite3D` roots.
///
/// Historical box parts (box shape, identity local rotation) each become an
/// oriented part box at `origin + R * (center * scale)` with half extents
/// `size * scale / 2`, sharing the root orientation and an equal share of the
/// total mass; `offsets` are the scaled local part centres and the root origin
/// is kept separately on the group. Identity roots produce exactly the
/// historical axis-aligned part layout.
///
/// Extended composites (any capsule part or non-identity local rotation) become
/// a `CompositePart` list on the group (`extended_parts`) with the group
/// carrying the dynamic state; they contribute no part boxes to `bodies`. Root
/// scale acts per axis on each part's local dimensions before its local
/// rotation (see [`composite_scene_parts`]); capsules require equal root scale
/// on the axes perpendicular to their local `+Y` axis.
#[allow(clippy::too_many_lines)]
pub(super) fn collect_rigid_composites(
    scene: &SceneGraph,
    max_bodies: usize,
    bodies: &mut Vec<SceneBody3>,
    groups: &mut Vec<CompositeGroup>,
) -> Result<(), GameplayError> {
    for (owner, composite) in scene.components::<RigidComposite3D>() {
        if !composite.valid() {
            return Err("invalid game.rigid-composite-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let local = scene.local(owner)?;
        if scene.parent(owner)?.is_some()
            || !local.translation.is_finite()
            || !local.scale.is_finite()
            || local.scale.x <= 0.0
            || local.scale.y <= 0.0
            || local.scale.z <= 0.0
        {
            return Err("invalid 3D rigid composite transform".into());
        }
        let orientation = orientation_3d(local.rotation)?;
        let origin = scene.local_translation_f64(owner)?.to_array();
        let part_mass = f64::from(composite.mass) / composite.parts.len() as f64;
        let extended_parts = composite_parts_extended(&composite.parts);
        if !extended_parts {
            if bodies.len() + composite.parts.len() > max_bodies.min(MAX_3D_BODIES) {
                return Err("3D physics capacity exceeded".into());
            }
            let mut body_indices = Vec::with_capacity(composite.parts.len());
            let mut offsets = Vec::with_capacity(composite.parts.len());
            for part in &composite.parts {
                let offset = [
                    f64::from(part.center[0] * local.scale.x),
                    f64::from(part.center[1] * local.scale.y),
                    f64::from(part.center[2] * local.scale.z),
                ];
                // Part offsets and per-axis scales live in the root frame; the
                // root rotation carries them into the world. For an identity
                // orientation `quat_rotate` returns the offset exactly, keeping
                // the historical axis-aligned layout bit for bit.
                let rotated = quat_rotate(orientation, offset);
                let center = std::array::from_fn(|i| origin[i] + rotated[i]);
                let half = [
                    f64::from(part.size[0] * local.scale.x) * 0.5,
                    f64::from(part.size[1] * local.scale.y) * 0.5,
                    f64::from(part.size[2] * local.scale.z) * 0.5,
                ];
                let body = ObbBody3D::new_oriented(
                    center,
                    half,
                    orientation,
                    part_mass,
                    f64::from(composite.restitution),
                    f64::from(composite.friction),
                )
                .map_err(|error| error.to_string())?;
                body_indices.push(bodies.len());
                offsets.push(offset);
                bodies.push(SceneBody3 { owner, body });
            }
            groups.push(CompositeGroup {
                owner,
                body_indices,
                offsets,
                root: origin,
                extended_parts: Vec::new(),
                orientation,
                velocity: [0.0; 3],
                angular_velocity: [0.0; 3],
                sleeping: false,
            });
            continue;
        }
        let extended_count: usize = groups
            .iter()
            .filter(|group| group.is_extended())
            .map(|group| group.extended_parts.len())
            .sum();
        if bodies.len() + extended_count + composite.parts.len() > max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let scale = [
            f64::from(local.scale.x),
            f64::from(local.scale.y),
            f64::from(local.scale.z),
        ];
        let parts = composite_scene_parts(
            &composite.parts,
            scale,
            part_mass,
            f64::from(composite.restitution),
            f64::from(composite.friction),
            "rigid composite",
        )?;
        groups.push(CompositeGroup {
            owner,
            body_indices: Vec::new(),
            offsets: Vec::new(),
            root: origin,
            extended_parts: parts,
            orientation,
            velocity: [0.0; 3],
            angular_velocity: [0.0; 3],
            sleeping: false,
        });
    }
    Ok(())
}

/// Per-axis scale factors for one capsule part. A capsule is a sweep of a
/// sphere along its local `+Y` axis: the root scale along `+Y` stretches the
/// swept segment (`half_height`), and the two perpendicular root-scale
/// components (`x` and `z`) must be equal because they scale the circular
/// cross-section radius. Unequal perpendicular scale would make the
/// cross-section elliptical, which a capsule cannot represent, so it is
/// rejected with an explicit error instead of approximated.
fn capsule_part_scale(scale: [f64; 3], label: &str) -> Result<(f64, f64), GameplayError> {
    let perpendicular = [scale[0].abs(), scale[2].abs()];
    let max = perpendicular[0].max(perpendicular[1]);
    if !(max > 0.0 && max.is_finite() && (perpendicular[0] - perpendicular[1]).abs() <= 1e-4 * max)
    {
        return Err(format!(
            "capsule composite part requires equal root scale on the axes perpendicular to its local Y axis (x and z); {label} scale is {scale:?}"
        )
        .into());
    }
    Ok((scale[1].abs(), max))
}

/// Builds core oriented composite parts for a scene composite.
///
/// Root scale acts componentwise on each part's local dimensions before its
/// local rotation `R`:
/// - centre: `center * scale` (then the root rotation orients the root frame);
/// - box: half extents `size * |scale| / 2`, local orientation `R` (the box is
///   scaled in its local axes and then rotated, so the result stays an OBB);
/// - capsule: `half_segment = half_height * |scale.y|` along local `+Y`,
///   `radius = radius * |scale.x| = radius * |scale.z|` (requires equal `x`/`z`
///   scale), local orientation `R`.
///
/// Offsets are relative to the composite root origin (the core body's centre
/// for dynamic composites, and the `StaticOrientedComposite3D` root for static
/// composites). The legacy identity-box layout keeps its per-axis scale bit for
/// bit; for an identity local rotation this formula produces the same world
/// part as the legacy path.
fn composite_scene_parts(
    parts: &[CompositePart3D],
    scale: [f64; 3],
    mass: f64,
    restitution: f64,
    friction: f64,
    label: &str,
) -> Result<Vec<CompositePart>, GameplayError> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let offset = [
            f64::from(part.center[0]) * scale[0],
            f64::from(part.center[1]) * scale[1],
            f64::from(part.center[2]) * scale[2],
        ];
        let rotation = part.rotation_quat();
        let local_orientation = [
            f64::from(rotation.x),
            f64::from(rotation.y),
            f64::from(rotation.z),
            f64::from(rotation.w),
        ];
        let built = match part.shape {
            CompositePartShape3D::Box => {
                let half = [
                    f64::from(part.size[0]) * scale[0].abs() * 0.5,
                    f64::from(part.size[1]) * scale[1].abs() * 0.5,
                    f64::from(part.size[2]) * scale[2].abs() * 0.5,
                ];
                CompositePart::boxed(offset, local_orientation, half, mass, restitution, friction)
            }
            CompositePartShape3D::Capsule => {
                let (axis_scale, radius_scale) = capsule_part_scale(scale, label)?;
                let half_segment = f64::from(part.half_height) * axis_scale;
                let radius = f64::from(part.radius) * radius_scale;
                CompositePart::capsule(
                    offset,
                    local_orientation,
                    half_segment,
                    radius,
                    mass,
                    restitution,
                    friction,
                )
            }
        };
        out.push(built.map_err(|error| format!("invalid {label} part: {error}"))?);
    }
    Ok(out)
}

/// Samples static `CompositeCollider3D` roots.
///
/// Identity box parts are placed by the root world transform (translation,
/// rotation and orthogonal positive scale) and expanded into oriented static
/// boxes, so they are exact in oriented scenes and conservative AABBs in legacy
/// scenes. Extended parts (capsules or non-identity local rotations) become one
/// core static composite compound in `static_composites` (exact in
/// oriented/mesh/joint paths) with the same per-axis root-scale semantics as
/// dynamic extended composites: boxes scale their local extents per axis before
/// the local rotation; capsules scale their axis half-length with the local `y`
/// scale and their radius with the equal `x`/`z` perpendicular scale (unequal
/// perpendicular scale is rejected).
pub(super) fn collect_composite_statics(
    scene: &SceneGraph,
    max_bodies: usize,
    used: usize,
    statics: &mut Vec<StaticObb3D>,
    owners: &mut Vec<NodeId>,
    static_composites: &mut Vec<StaticCompositeScene>,
) -> Result<(), GameplayError> {
    for (owner, composite) in scene.components::<CompositeCollider3D>() {
        if !composite.valid() {
            return Err("invalid game.composite-collider-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let world = scene.precise_world_matrix(owner)?;
        let (orientation, scale) = static_composite_frame(world)?;
        if composite_parts_extended(&composite.parts) {
            let extended_count: usize = static_composites
                .iter()
                .map(|composite| composite.body.world_part_count())
                .sum();
            if used + statics.len() + extended_count + composite.parts.len()
                > max_bodies.min(MAX_3D_BODIES)
            {
                return Err("3D physics capacity exceeded".into());
            }
            let origin = world.w_axis.truncate().to_array();
            // Static core composite parts are local to the composite root
            // origin, which `StaticOrientedComposite3D` carries separately.
            let parts = composite_scene_parts(
                &composite.parts,
                [scale.x, scale.y, scale.z],
                1.0,
                0.0,
                0.7,
                "static composite",
            )?;
            let body = StaticOrientedComposite3D::from_parts(parts, origin, orientation)
                .map_err(|error| error.to_string())?;
            static_composites.push(StaticCompositeScene { owner, body });
            continue;
        }
        for part in &composite.parts {
            if used + statics.len() >= max_bodies.min(MAX_3D_BODIES) {
                return Err("3D physics capacity exceeded".into());
            }
            let center = world
                .transform_point3(Vec3::from_array(part.center).as_dvec3())
                .to_array();
            let half = (Vec3::from_array(part.size).as_dvec3() * scale * 0.5).to_array();
            statics.push(
                StaticObb3D::new_oriented(center, half, orientation, 0.0, 0.7)
                    .map_err(|error| error.to_string())?,
            );
            owners.push(owner);
        }
    }
    Ok(())
}

/// Decomposes a static composite's world matrix into its root rotation and
/// positive per-axis scale. The world linear columns must be orthogonal (a
/// rigid rotation composed with non-uniform scale in the root frame); sheared
/// or mirrored transforms are rejected.
fn static_composite_frame(world: glam::DMat4) -> Result<([f64; 4], glam::DVec3), GameplayError> {
    if !world.is_finite() {
        return Err("a static composite requires a finite orthogonal positive world scale".into());
    }
    let columns = [
        world.x_axis.truncate(),
        world.y_axis.truncate(),
        world.z_axis.truncate(),
    ];
    let lengths = columns.map(glam::DVec3::length);
    if lengths
        .iter()
        .any(|length| !length.is_finite() || *length <= 0.0)
    {
        return Err("a static composite requires a finite orthogonal positive world scale".into());
    }
    let axes: [glam::DVec3; 3] = std::array::from_fn(|axis| columns[axis] / lengths[axis]);
    let orthogonal = axes[0].dot(axes[1]).abs() <= 1e-6
        && axes[0].dot(axes[2]).abs() <= 1e-6
        && axes[1].dot(axes[2]).abs() <= 1e-6;
    let handed = axes[0].dot(axes[1].cross(axes[2]));
    if !orthogonal || handed <= 0.0 {
        return Err("a static composite requires a finite orthogonal positive world scale".into());
    }
    let rotation = glam::Quat::from_mat3(&glam::Mat3::from_cols(
        axes[0].as_vec3(),
        axes[1].as_vec3(),
        axes[2].as_vec3(),
    ));
    let orientation = orientation_3d(rotation)?;
    Ok((orientation, glam::DVec3::from_array(lengths)))
}

pub(super) fn collect_capsules(
    scene: &SceneGraph,
    max_bodies: usize,
    used: usize,
    capsules: &mut Vec<SceneCapsule3>,
    capsule_statics: &mut Vec<StaticOrientedCapsule3D>,
    owners: &mut Vec<NodeId>,
) -> Result<(), GameplayError> {
    for (owner, body) in scene.components::<RigidCapsule3D>() {
        if !body.valid() {
            return Err("invalid game.rigid-capsule-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + capsules.len() + capsule_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let geometry = capsule_geometry(scene, owner, local, body.radius, body.half_height)?;
        capsules.push(SceneCapsule3 {
            owner,
            body: OrientedCapsuleBody3D::new_with_orientation(
                geometry.center,
                geometry.orientation,
                geometry.half_segment,
                geometry.radius,
                f64::from(body.mass),
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        });
    }
    for (owner, body) in scene.components::<StaticCapsule3D>() {
        if !body.valid() {
            return Err("invalid game.static-capsule-3d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if used + capsules.len() + capsule_statics.len() >= max_bodies.min(MAX_3D_BODIES) {
            return Err("3D physics capacity exceeded".into());
        }
        let local = scene.local(owner)?;
        let geometry = capsule_geometry(scene, owner, local, body.radius, body.half_height)?;
        capsule_statics.push(
            StaticOrientedCapsule3D::new(
                geometry.center,
                quat_rotate(geometry.orientation, [0.0, 1.0, 0.0]),
                geometry.half_segment,
                geometry.radius,
                f64::from(body.restitution),
                f64::from(body.friction),
            )
            .map_err(|error| error.to_string())?,
        );
        owners.push(owner);
    }
    Ok(())
}

/// Oriented capsule geometry read from a root transform: centre, normalized
/// orientation, scaled half-segment length and radius.
struct CapsuleGeometry {
    center: [f64; 3],
    orientation: [f64; 4],
    half_segment: f64,
    radius: f64,
}

fn capsule_geometry(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
    radius: f32,
    half_height: f32,
) -> Result<CapsuleGeometry, GameplayError> {
    let center = sphere_center(scene, owner, local)?;
    let orientation = orientation_3d(local.rotation)?;
    let half_segment = f64::from(half_height) * f64::from(local.scale.y);
    let radius = f64::from(radius) * f64::from(local.scale.x);
    if !half_segment.is_finite() || half_segment < 0.0 || !radius.is_finite() || radius <= 0.0 {
        return Err("invalid 3D capsule extents".into());
    }
    Ok(CapsuleGeometry {
        center,
        orientation,
        half_segment,
        radius,
    })
}

/// World-space capsule symmetry axis (rotated local `+Y`) of an orientation.
pub(super) fn capsule_axis(orientation: [f64; 4]) -> [f64; 3] {
    let axis = quat_rotate(orientation, [0.0, 1.0, 0.0]);
    let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if length.is_finite() && length > 0.0 {
        axis.map(|value| value / length)
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn sphere_center(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
) -> Result<[f64; 3], GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("3D physics spheres must be root nodes".into());
    }
    if !local.translation.is_finite() {
        return Err("invalid 3D sphere transform".into());
    }
    if !local.rotation.is_finite() {
        return Err("invalid 3D sphere rotation".into());
    }
    if !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.x != local.scale.y
        || local.scale.x != local.scale.z
    {
        return Err("spheres and capsules require positive uniform scale".into());
    }
    Ok(scene.local_translation_f64(owner)?.to_array())
}

/// Reads a box root's orientation quaternion. Non-finite or zero quaternions
/// are rejected; a finite non-zero quaternion is normalized.
pub(super) fn orientation_3d(rotation: Quat) -> Result<[f64; 4], GameplayError> {
    if !rotation.is_finite() {
        return Err("invalid 3D physics transform".into());
    }
    quat_normalize(rotation.to_array().map(f64::from))
        .ok_or_else(|| "invalid 3D physics orientation".into())
}

fn body_geometry(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
    size: [f32; 3],
) -> Result<([f64; 3], [f64; 3], [f64; 4]), GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("3D physics bodies must be root nodes".into());
    }
    if !local.translation.is_finite()
        || !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.y <= 0.0
        || local.scale.z <= 0.0
    {
        return Err("invalid 3D physics transform".into());
    }
    let orientation = orientation_3d(local.rotation)?;
    let center = scene.local_translation_f64(owner)?.to_array();
    let half_extents = [
        f64::from(size[0] * local.scale.x) * 0.5,
        f64::from(size[1] * local.scale.y) * 0.5,
        f64::from(size[2] * local.scale.z) * 0.5,
    ];
    if !half_extents
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
    {
        return Err("invalid 3D physics extents".into());
    }
    Ok((center, half_extents, orientation))
}

/// World-axis half extents of an oriented box: the enclosing AABB. For the
/// identity orientation this equals `half_extents` exactly.
pub(super) fn aabb_half_extents(half_extents: [f64; 3], orientation: [f64; 4]) -> [f64; 3] {
    if orientation == QUAT_IDENTITY {
        return half_extents;
    }
    let axes = quat_axes(orientation);
    std::array::from_fn(|axis| {
        half_extents[0] * axes[0][axis].abs()
            + half_extents[1] * axes[1][axis].abs()
            + half_extents[2] * axes[2][axis].abs()
    })
}

/// Legacy mixed-solver view of an oriented dynamic box. Axis-aligned bodies
/// keep their local half extents; a rotated box uses its conservative world
/// AABB. Orientation and angular state are preserved separately by the caller.
pub(super) fn legacy_box(body: &ObbBody3D) -> Body3D {
    Body3D {
        center: body.center,
        velocity: body.velocity,
        half_extents: aabb_half_extents(body.half_extents, body.orientation),
        mass: body.mass,
        restitution: body.restitution,
        friction: body.friction,
        sleeping: body.sleeping,
    }
}

/// Legacy mixed-solver view of an oriented static box (conservative AABB for
/// rotated obstacles; exact for axis-aligned ones).
pub(super) fn legacy_static(fixed: &StaticObb3D) -> StaticBox3D {
    StaticBox3D {
        center: fixed.center,
        half_extents: aabb_half_extents(fixed.half_extents, fixed.rotation),
        restitution: fixed.restitution,
        friction: fixed.friction,
    }
}

/// Legacy mixed-solver view of an oriented dynamic capsule. An upright capsule
/// keeps its exact vertical geometry; a tilted capsule is replaced by a
/// conservative vertical bounding capsule centred on the same point. The
/// boundary is: `radius' = radius + half_segment * max(|axis_x|, |axis_z|)` and
/// `half_height' = half_segment * |axis_y|`, which encloses the oriented capsule
/// in every world axis. Orientation and angular state are preserved separately
/// by the caller.
pub(super) fn legacy_capsule(body: &OrientedCapsuleBody3D) -> CapsuleBody3D {
    let horizontal = body.axis[0].abs().max(body.axis[2].abs());
    CapsuleBody3D {
        center: body.center,
        velocity: body.velocity,
        radius: body.radius + body.half_segment * horizontal,
        half_height: body.half_segment * body.axis[1].abs(),
        mass: body.mass,
        restitution: body.restitution,
        friction: body.friction,
        sleeping: body.sleeping,
    }
}

/// Legacy mixed-solver view of an oriented static capsule (conservative vertical
/// bounding capsule for tilted obstacles; exact for upright ones).
pub(super) fn legacy_static_capsule(fixed: &StaticOrientedCapsule3D) -> LegacyStaticCapsule3D {
    let horizontal = fixed.axis[0].abs().max(fixed.axis[2].abs());
    LegacyStaticCapsule3D {
        center: fixed.center,
        radius: fixed.radius + fixed.half_segment * horizontal,
        half_height: fixed.half_segment * fixed.axis[1].abs(),
        restitution: fixed.restitution,
        friction: fixed.friction,
    }
}
