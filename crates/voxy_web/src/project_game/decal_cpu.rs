//! Host-testable CPU decal quad grouping shared by the wasm browser player.
use glam::Vec3;
use voxy_render::{SceneMesh, SceneVertex};

pub(crate) struct DecalMeshGroup {
    pub(crate) texture: Option<String>,
    pub(crate) mesh: SceneMesh,
}

pub(crate) struct DecalQuad {
    pub(crate) texture: Option<String>,
    /// Owning node world origin, matching the native/editor distance sort key.
    pub(crate) origin: Vec3,
    pub(crate) normal: [f32; 3],
    pub(crate) vertices: [SceneVertex; 4],
}

/// Builds far-to-near ordered decal groups. Adjacent quads with the same
/// texture key merge; untextured decals form one white-fallback group.
pub(crate) fn build_meshes(
    mut quads: Vec<DecalQuad>,
    eye: Option<Vec3>,
) -> Result<Vec<DecalMeshGroup>, String> {
    if let Some(eye) = eye {
        quads.sort_by(|left, right| {
            right
                .origin
                .distance_squared(eye)
                .total_cmp(&left.origin.distance_squared(eye))
        });
    }
    let mut groups: Vec<DecalMeshGroup> = Vec::new();
    let mut current_texture: Option<Option<String>> = None;
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let flush = |groups: &mut Vec<DecalMeshGroup>,
                 current_texture: &mut Option<Option<String>>,
                 vertices: &mut Vec<SceneVertex>,
                 normals: &mut Vec<[f32; 3]>,
                 indices: &mut Vec<u32>|
     -> Result<(), String> {
        let Some(texture) = current_texture.take() else {
            return Ok(());
        };
        let vertices = std::mem::take(vertices);
        let normals = std::mem::take(normals);
        let indices = std::mem::take(indices);
        if vertices.is_empty() {
            return Ok(());
        }
        let mesh = SceneMesh::new(vertices, indices)
            .and_then(|mesh| mesh.with_normals(normals))
            .map_err(|error| error.to_string())?;
        groups.push(DecalMeshGroup { texture, mesh });
        Ok(())
    };
    for quad in quads {
        if current_texture.as_ref() != Some(&quad.texture) {
            flush(
                &mut groups,
                &mut current_texture,
                &mut vertices,
                &mut normals,
                &mut indices,
            )?;
            current_texture = Some(quad.texture.clone());
        }
        let base =
            u32::try_from(vertices.len()).map_err(|_| "browser decal vertex budget exceeded")?;
        for vertex in quad.vertices {
            normals.push(quad.normal);
            vertices.push(vertex);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    flush(
        &mut groups,
        &mut current_texture,
        &mut vertices,
        &mut normals,
        &mut indices,
    )?;
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(texture: Option<&str>, origin: Vec3, size: [f32; 2], color: [f32; 4]) -> DecalQuad {
        let vertices =
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| SceneVertex {
                position: [
                    origin.x + x * size[0],
                    origin.y + y * size[1],
                    origin.z + 0.001,
                ],
                uv: [x + 0.5, 0.5 - y],
                color,
            });
        DecalQuad {
            texture: texture.map(str::to_owned),
            origin,
            normal: [0.0, 0.0, 1.0],
            vertices,
        }
    }

    #[test]
    fn decal_meshes_group_adjacent_textures_and_preserve_far_to_near_order() -> Result<(), String> {
        let eye = Vec3::new(0.0, 0.0, 10.0);
        let quads = vec![
            quad(
                Some("tex-a"),
                Vec3::new(0.0, 0.0, 1.0),
                [2.0, 1.0],
                [0.5, 0.25, 0.75, 0.8],
            ),
            quad(
                Some("tex-a"),
                Vec3::new(0.0, 0.0, 2.0),
                [2.0, 1.0],
                [0.5, 0.25, 0.75, 0.8],
            ),
            quad(None, Vec3::new(0.0, 0.0, 5.0), [2.0, 1.0], [1.0; 4]),
        ];
        let groups = build_meshes(quads, Some(eye))?;
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].texture.as_deref(), Some("tex-a"));
        assert_eq!(groups[1].texture, None);
        assert_eq!(groups[0].mesh.vertices().len(), 8);
        assert_eq!(groups[1].mesh.vertices().len(), 4);
        // Eye z=10: z=1 is farther than z=2, so it comes first in the merged group.
        assert!((groups[0].mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((groups[0].mesh.vertices()[4].position[2] - 2.001).abs() < 1e-4);
        assert_eq!(groups[0].mesh.vertices()[0].uv, [0.0, 1.0]);
        assert_eq!(groups[0].mesh.vertices()[0].color, [0.5, 0.25, 0.75, 0.8]);
        assert_eq!(
            groups[0].mesh.authored_normals().map(|normals| normals[0]),
            Some([0.0, 0.0, 1.0])
        );
        Ok(())
    }

    #[test]
    fn decal_groups_split_interleaved_textures_without_reordering() -> Result<(), String> {
        let eye = Vec3::new(0.0, 0.0, 10.0);
        let quads = vec![
            quad(Some("a"), Vec3::new(0.0, 0.0, 1.0), [1.0; 2], [1.0; 4]),
            quad(Some("b"), Vec3::new(1.0, 0.0, 2.0), [1.0; 2], [1.0; 4]),
            quad(Some("a"), Vec3::new(2.0, 0.0, 3.0), [1.0; 2], [1.0; 4]),
        ];
        let groups = build_meshes(quads, Some(eye))?;
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].texture.as_deref(), Some("a"));
        assert_eq!(groups[1].texture.as_deref(), Some("b"));
        assert_eq!(groups[2].texture.as_deref(), Some("a"));
        assert!((groups[0].mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((groups[1].mesh.vertices()[0].position[2] - 2.001).abs() < 1e-4);
        assert!((groups[2].mesh.vertices()[0].position[2] - 3.001).abs() < 1e-4);
        Ok(())
    }
}
