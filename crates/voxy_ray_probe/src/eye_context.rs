//! Generated anatomical eyes drawn in place of the character's legacy globes, lit
//! through the same hardware rays that shadow the face.
use glam::Vec3;
use voxy_demos::female_eye_occlusion::{AMBIENT_REACH_M, FILL_LIGHT, KEY_LIGHT, cosine_hemisphere};
use voxy_demos::female_eye_surface::FemaleEyeSurface;
use voxy_demos::female_generated_eyes::EyeFrame;
use voxy_render::{
    RayScene, RaySegment, RayVisibilityPipeline, SceneCamera, SceneDraw, SceneMesh, SceneRenderer,
    SceneTransform,
};

const KEY_SAMPLES: usize = 24;
const FILL_SAMPLES: usize = 8;
const AMBIENT_SAMPLES: usize = 24;
const RAYS_PER_VERTEX: usize = KEY_SAMPLES + FILL_SAMPLES + AMBIENT_SAMPLES;

pub struct EyeContext {
    surface: FemaleEyeSurface,
    /// Shade with the CPU estimate other hosts use instead of per-vertex rays.
    estimated: bool,
}

impl EyeContext {
    pub fn new(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &EyeFrame,
        directional: bool,
        estimated: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            surface: FemaleEyeSurface::new(renderer, device, queue, frame, directional)?,
            estimated,
        })
    }

    /// Poses both eyes and traces their key, fill and ambient visibility against the
    /// posed face, so lids, lashes and brows shade the sclera, the iris and the
    /// corneal reflections.
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &RayVisibilityPipeline,
        frame: &EyeFrame,
        face: &SceneMesh,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.estimated {
            return Ok(self.surface.update(queue, frame, face)?);
        }
        let unlit = self.surface.eyes().meshes(frame, None)?;
        let mut triangles = Vec::with_capacity(face.indices().len());
        for ids in face.indices().chunks_exact(3) {
            if ids.iter().all(|&i| {
                let vertex = &face.vertices()[i as usize];
                vertex.color[3] > 0.0 && !voxy_demos::female_eye_tissue::is_wet_uv(vertex.uv)
            }) {
                triangles.extend(ids.iter().map(|&i| face.vertices()[i as usize].position));
            }
        }
        // The corneal bulge shades the sclera beside it.
        for mesh in &unlit {
            triangles.extend(
                mesh.indices()
                    .iter()
                    .map(|&i| mesh.vertices()[i as usize].position),
            );
        }
        let scene = RayScene::new(device, &triangles)?;
        let key = super::face::area_light_directions(
            Vec3::from_array(KEY_LIGHT.0).normalize(),
            KEY_LIGHT.1,
            KEY_SAMPLES,
        )?;
        let fill = super::face::area_light_directions(
            Vec3::from_array(FILL_LIGHT.0).normalize(),
            FILL_LIGHT.1,
            FILL_SAMPLES,
        )?;
        let vertex_count: usize = unlit.iter().map(|mesh| mesh.vertices().len()).sum();
        let mut segments = Vec::with_capacity(vertex_count * RAYS_PER_VERTEX);
        for mesh in &unlit {
            let normals = mesh
                .authored_normals()
                .ok_or("generated eye is missing its normals")?;
            for (vertex, normal) in mesh.vertices().iter().zip(normals) {
                let normal = Vec3::from_array(*normal).normalize();
                let point = Vec3::from_array(vertex.position) + normal * 0.00006;
                for direction in key.iter().chain(&fill) {
                    segments.push(RaySegment::new(
                        point.to_array(),
                        (point + *direction * 3.0).to_array(),
                        0.00003,
                    )?);
                }
                for direction in cosine_hemisphere(normal, AMBIENT_SAMPLES) {
                    segments.push(RaySegment::new(
                        point.to_array(),
                        (point + direction * AMBIENT_REACH_M).to_array(),
                        0.00003,
                    )?);
                }
            }
        }
        let output = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("generated eye visibility"),
            size: u64::try_from(segments.len())? * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.build(&mut encoder);
        let mut jobs = Vec::new();
        let mut offset = 0_u64;
        for batch in segments.chunks(400_000) {
            let job = pipeline.create_job(&scene, batch)?;
            job.encode(&mut encoder);
            let size = u64::try_from(batch.len())? * 4;
            encoder.copy_buffer_to_buffer(job.output(), 0, &output, offset, size);
            offset += size;
            jobs.push(job);
        }
        let bytes = super::face::submit_read(device, queue, encoder, &output)?;
        let mut rays = bytes
            .chunks_exact(4)
            .map(|flag| f32::from(u8::from(flag != [0; 4])));
        let mut mean = |count: usize| rays.by_ref().take(count).sum::<f32>() / count as f32;
        let light: Vec<Vec<[f32; 3]>> = unlit
            .iter()
            .map(|mesh| {
                mesh.vertices()
                    .iter()
                    .map(|_| [mean(KEY_SAMPLES), mean(FILL_SAMPLES), mean(AMBIENT_SAMPLES)])
                    .collect()
            })
            .collect();
        Ok(self.surface.update_with_light(queue, frame, &light)?)
    }

    pub fn append_draws<'a>(
        &'a self,
        transform: &'a SceneTransform,
        draws: &mut Vec<SceneDraw<'a>>,
    ) {
        self.surface.append_draws(transform, draws);
    }
}

/// Remove only the legacy eye triangles. Keep every other vertex and all bind-space
/// material streams intact so the existing skin/lid/groom shader is unchanged.
pub fn without_legacy_globes(mesh: &SceneMesh) -> Result<SceneMesh, Box<dyn std::error::Error>> {
    let indices = mesh
        .indices()
        .chunks_exact(3)
        .filter(|triangle| {
            !triangle.iter().all(|&index| {
                voxy_demos::female_eyes::is_eye_uv(mesh.vertices()[index as usize].uv)
            })
        })
        .flatten()
        .copied()
        .collect();
    let mut filtered = SceneMesh::new(mesh.vertices().to_vec(), indices)?;
    if let Some(coordinates) = mesh.explicit_material_coordinates() {
        filtered = filtered.with_material_coordinates(coordinates.to_vec())?;
    }
    if let Some(normals) = mesh.authored_normals() {
        filtered = filtered.with_normals(normals.to_vec())?;
    }
    Ok(filtered)
}

/// Three independent inspections: right-eye close-up, three-quarter head and full face.
pub fn camera(base: SceneCamera, frame: usize, side: bool) -> SceneCamera {
    let mut camera = base;
    match frame {
        0 if side => {
            camera.eye = Vec3::new(0.080, 0.716, 0.175);
            camera.target = Vec3::new(0.033, 0.712, 0.130);
        }
        1 if side => {
            camera.eye = Vec3::new(0.255, 0.730, 0.205);
            camera.target = Vec3::new(0.025, 0.708, 0.125);
        }
        1 => {
            camera.eye = Vec3::new(0.160, 0.742, 0.310);
            camera.target = Vec3::new(0.005, 0.708, 0.120);
        }
        2 => {
            camera.eye = Vec3::new(0.012, 0.716, 0.540);
            camera.target = Vec3::new(0.0, 0.700, 0.120);
        }
        _ => {}
    }
    camera
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_render::SceneVertex;

    #[test]
    fn legacy_globe_filter_preserves_skin_and_material_streams() {
        let vertices = vec![
            SceneVertex {
                position: [0.0, 0.0, 0.0],
                uv: [0.6, 0.5],
                color: [1.0; 4],
            },
            SceneVertex {
                position: [0.1, 0.0, 0.0],
                uv: [0.6, 0.6],
                color: [1.0; 4],
            },
            SceneVertex {
                position: [0.0, 0.1, 0.0],
                uv: [0.6, 0.7],
                color: [1.0; 4],
            },
            SceneVertex {
                position: [0.0, 0.0, 0.1],
                uv: [0.2, 0.024],
                color: [1.0; 4],
            },
            SceneVertex {
                position: [0.1, 0.0, 0.1],
                uv: [0.2, 0.024],
                color: [1.0; 4],
            },
            SceneVertex {
                position: [0.0, 0.1, 0.1],
                uv: [0.2, 0.024],
                color: [1.0; 4],
            },
        ];
        let mesh = SceneMesh::new(vertices, vec![0, 1, 2, 3, 4, 5])
            .unwrap()
            .with_normals(vec![[0.0, 0.0, 1.0]; 6])
            .unwrap()
            .with_material_coordinates(vec![[0.0, 0.0, 1.0]; 6])
            .unwrap();
        let filtered = without_legacy_globes(&mesh).unwrap();
        assert_eq!(filtered.indices(), [0, 1, 2]);
        assert_eq!(filtered.vertices().len(), 6);
        assert_eq!(filtered.authored_normals().unwrap().len(), 6);
        assert_eq!(filtered.explicit_material_coordinates().unwrap().len(), 6);
    }
}
