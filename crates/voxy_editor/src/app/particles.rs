//! Screen-space particle overlay geometry for the editor viewport.
use crate::*;
use glam::{Mat4, Vec2, Vec4};
use voxy_render::{SceneMesh, Sprite, SpriteBatch};

pub(crate) fn build_mesh(
    particles: &[voxy_gameplay::Particle3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, EditorError> {
    let mut keyed = Vec::with_capacity(particles.len());
    for particle in particles {
        let clip = view_projection
            * Vec4::new(
                particle.position[0],
                particle.position[1],
                particle.position[2],
                1.0,
            );
        if clip.w <= 0.0 {
            continue;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.x < -1.0 || ndc.x > 1.0 || ndc.y < -1.0 || ndc.y > 1.0 || ndc.z < 0.0 || ndc.z > 1.0
        {
            continue;
        }
        let progress = (particle.age / particle.lifetime).clamp(0.0, 1.0);
        let size = (particle.size + (particle.end_size - particle.size) * progress).max(0.5);
        let mut color = particle.color;
        for channel in 0..3 {
            color[channel] += (particle.end_color[channel] - particle.color[channel]) * progress;
        }
        color[3] = (particle.color[3] + (particle.end_color[3] - particle.color[3]) * progress)
            * (1.0 - progress);
        keyed.push((
            ndc.z,
            [
                (ndc.x * 0.5 + 0.5) * viewport.x - size * 0.5,
                (0.5 - ndc.y * 0.5) * viewport.y - size * 0.5,
                size,
                size,
            ],
            color,
            particle.rotation,
        ));
    }
    if keyed.is_empty() {
        return Ok(None);
    }
    keyed.sort_by(|left, right| right.0.total_cmp(&left.0));
    let mut batch = SpriteBatch::new(keyed.len());
    for (_, rect, color, rotation) in keyed {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(rect[0], rect[1]),
            Vec2::new(rect[2], rect[3]),
            viewport,
            color,
        )?;
        // Sprites rotate around their center. Zero keeps the legacy quad
        // bit-for-bit because `from_logical_rect` produces the same geometry.
        sprite.rotation = rotation;
        batch.push(sprite)?;
    }
    Ok(Some(batch.mesh()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_mesh_projects_screen_quads() {
        let particle = voxy_gameplay::Particle3D {
            position: [0.0, 0.0, 0.5],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        };
        let mesh = build_mesh(&[particle], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
        let offscreen = voxy_gameplay::Particle3D {
            position: [2.0, 0.0, 0.5],
            ..particle
        };
        assert!(
            build_mesh(&[offscreen], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn particle_mesh_rotates_billboards_around_their_center() {
        let particle = voxy_gameplay::Particle3D {
            position: [0.0, 0.0, 0.5],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: std::f32::consts::FRAC_PI_2,
            angular_velocity: 0.0,
        };
        let mesh = build_mesh(&[particle], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        let first = mesh.vertices()[0].position;
        assert!((first[0] - 0.1).abs() < 1e-6);
        assert!((first[1] + 0.1).abs() < 1e-6);
        let center: Vec2 = mesh.vertices().iter().fold(Vec2::ZERO, |sum, vertex| {
            sum + Vec2::new(vertex.position[0], vertex.position[1])
        }) / 4.0;
        assert!(center.length() < 1e-6);
        let unrotated = voxy_gameplay::Particle3D {
            rotation: 0.0,
            ..particle
        };
        let legacy = build_mesh(&[unrotated], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert!((legacy.vertices()[0].position[0] + 0.1).abs() < 1e-6);
        assert!((legacy.vertices()[0].position[1] + 0.1).abs() < 1e-6);
    }
}
