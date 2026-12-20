//! Smooth shading normals of the legacy globes that still ride in the body mesh.
use crate::{female_eyes, female_face::FacePose};
use glam::{Mat4, Vec3};
use voxy_render::SceneVertex;

pub(super) fn globe_color(rest: &SceneVertex, head: Mat4, pose: FacePose) -> [f32; 4] {
    // OBJ corner splits must not turn the globe into flat-shaded patches.
    let bind = Vec3::from_array(rest.position);
    let radial = (bind - female_eyes::center(bind.x)).normalize();
    let bind_normal = (Vec3::from_array(rest.color[..3].try_into().unwrap()) * 2.0 - Vec3::ONE)
        .try_normalize()
        .unwrap_or(radial);
    let n = head
        .transform_vector3(pose.eye_rotation(bind.x) * bind_normal)
        .normalize();
    [0.5 + 0.5 * n.x, 0.5 + 0.5 * n.y, 0.5 + 0.5 * n.z, 1.]
}
