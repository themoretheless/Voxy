use glam::Vec3;

use super::EyeConfig;

/// Independently renderable anatomical surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EyePart {
    Sclera,
    Iris,
    Pupil,
    Cornea,
}

impl EyePart {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sclera => "sclera",
            Self::Iris => "iris",
            Self::Pupil => "pupil",
            Self::Cornea => "cornea",
        }
    }
}

/// Common alpha handling for the generated PBR materials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaMode {
    Opaque,
    Mask,
    Blend,
}

/// Renderer-neutral metallic/roughness PBR values plus transmissive cornea parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PbrMaterial {
    pub base_color_factor: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub ior: f32,
    pub transmission: f32,
    /// Approximate corneal thickness for volume-aware renderers; zero for other parts.
    pub thickness_m: f32,
    pub alpha_mode: AlphaMode,
    pub double_sided: bool,
}

/// Interleaved-independent vertex buffers suitable for direct GPU upload or export.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Tangent XYZ and bitangent handedness W. UV V increases down the textures.
    pub tangent: [f32; 4],
}

/// One indexed triangle surface and its material.
#[derive(Clone, Debug, PartialEq)]
pub struct EyeMesh {
    pub part: EyePart,
    pub vertices: Vec<EyeVertex>,
    pub indices: Vec<u32>,
    pub material: PbrMaterial,
}

pub(crate) fn generate_meshes(config: &EyeConfig) -> Vec<EyeMesh> {
    vec![sclera(config), iris(config), pupil(config), cornea(config)]
}

fn sclera(config: &EyeConfig) -> EyeMesh {
    let anatomy = config.anatomy;
    let quality = config.quality;
    let segments = quality.angular_segments as usize;
    let rings = quality.sclera_rings as usize;
    let radius = anatomy.globe_radius_mm * 0.001;
    let theta_min = (anatomy.iris_radius_mm / anatomy.globe_radius_mm).asin();
    let stride = segments + 1;
    let mut vertices = Vec::with_capacity(rings * stride + 1);
    for ring in 0..rings {
        let fraction = ring as f32 / rings as f32;
        let theta = theta_min + (std::f32::consts::PI - theta_min) * fraction;
        let (sin_theta, cos_theta) = theta.sin_cos();
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let normal = Vec3::new(sin_theta * cos_phi, sin_theta * sin_phi, cos_theta);
            vertices.push(EyeVertex {
                position: (normal * radius).to_array(),
                normal: normal.to_array(),
                uv: [
                    segment as f32 / segments as f32,
                    theta / std::f32::consts::PI,
                ],
                tangent: [-sin_phi, cos_phi, 0.0, -1.0],
            });
        }
    }
    let pole = vertices.len() as u32;
    vertices.push(EyeVertex {
        position: [0.0, 0.0, -radius],
        normal: [0.0, 0.0, -1.0],
        uv: [0.5, 1.0],
        tangent: [0.0, 1.0, 0.0, -1.0],
    });
    let mut indices = Vec::with_capacity((rings - 1) * segments * 6 + segments * 3);
    for ring in 0..rings - 1 {
        for segment in 0..segments {
            let a = (ring * stride + segment) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            indices.extend([a, c, b, b, c, d]);
        }
    }
    let last_ring = (rings - 1) * stride;
    for segment in 0..segments {
        let a = (last_ring + segment) as u32;
        indices.extend([a, pole, a + 1]);
    }
    EyeMesh {
        part: EyePart::Sclera,
        vertices,
        indices,
        material: PbrMaterial {
            base_color_factor: [1.0; 4],
            metallic: 0.0,
            roughness: config.sclera.roughness,
            ior: 1.4,
            transmission: 0.0,
            thickness_m: 0.0,
            alpha_mode: AlphaMode::Opaque,
            double_sided: false,
        },
    }
}

fn iris(config: &EyeConfig) -> EyeMesh {
    let anatomy = config.anatomy;
    let segments = config.quality.angular_segments as usize;
    let rings = config.quality.iris_rings as usize;
    let inner = anatomy.pupil_radius_mm * 0.001;
    let outer = anatomy.iris_radius_mm * 0.001;
    let z = anatomy.iris_z_m();
    let stride = segments + 1;
    let mut vertices = Vec::with_capacity((rings + 1) * stride);
    for ring in 0..=rings {
        let fraction = ring as f32 / rings as f32;
        let radius = inner + (outer - inner) * fraction;
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            let (sin_phi, cos_phi) = phi.sin_cos();
            let x = radius * cos_phi;
            let y = radius * sin_phi;
            vertices.push(EyeVertex {
                position: [x, y, z],
                normal: [0.0, 0.0, 1.0],
                uv: [0.5 + x / (2.0 * outer), 0.5 - y / (2.0 * outer)],
                tangent: [1.0, 0.0, 0.0, -1.0],
            });
        }
    }
    let mut indices = Vec::with_capacity(rings * segments * 6);
    annulus_indices(&mut indices, rings, segments, stride);
    EyeMesh {
        part: EyePart::Iris,
        vertices,
        indices,
        material: PbrMaterial {
            base_color_factor: [1.0; 4],
            metallic: 0.0,
            roughness: config.iris.roughness,
            ior: 1.4,
            transmission: 0.0,
            thickness_m: 0.0,
            alpha_mode: AlphaMode::Opaque,
            double_sided: false,
        },
    }
}

fn pupil(config: &EyeConfig) -> EyeMesh {
    let anatomy = config.anatomy;
    let segments = config.quality.angular_segments as usize;
    // A dark intraocular backing extends behind the iris. At oblique views this prevents
    // the far inner sclera from appearing as a bright crescent around the visible pupil.
    let radius = anatomy.iris_radius_mm * 0.001;
    let outer = anatomy.iris_radius_mm * 0.001;
    let z = anatomy.iris_z_m() - 0.00005;
    let mut vertices = Vec::with_capacity(segments + 2);
    vertices.push(EyeVertex {
        position: [0.0, 0.0, z],
        normal: [0.0, 0.0, 1.0],
        uv: [0.5, 0.5],
        tangent: [1.0, 0.0, 0.0, -1.0],
    });
    for segment in 0..=segments {
        let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
        let (sin_phi, cos_phi) = phi.sin_cos();
        let x = radius * cos_phi;
        let y = radius * sin_phi;
        vertices.push(EyeVertex {
            position: [x, y, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5 + x / (2.0 * outer), 0.5 - y / (2.0 * outer)],
            tangent: [1.0, 0.0, 0.0, -1.0],
        });
    }
    let mut indices = Vec::with_capacity(segments * 3);
    for segment in 0..segments {
        indices.extend([0, (segment + 1) as u32, (segment + 2) as u32]);
    }
    EyeMesh {
        part: EyePart::Pupil,
        vertices,
        indices,
        material: PbrMaterial {
            base_color_factor: [0.0002, 0.00025, 0.0003, 1.0],
            metallic: 0.0,
            roughness: 0.9,
            ior: 1.4,
            transmission: 0.0,
            thickness_m: 0.0,
            alpha_mode: AlphaMode::Opaque,
            double_sided: false,
        },
    }
}

fn cornea(config: &EyeConfig) -> EyeMesh {
    let anatomy = config.anatomy;
    let segments = config.quality.angular_segments as usize;
    let rings = config.quality.cornea_rings as usize;
    let aperture = anatomy.iris_radius_mm * 0.001;
    let sphere_radius = anatomy.cornea_radius_mm * 0.001;
    let center_z = anatomy.cornea_center_z_m();
    let stride = segments + 1;
    let mut vertices = Vec::with_capacity(1 + rings * stride);
    vertices.push(cornea_vertex(0.0, 0.0, aperture, sphere_radius, center_z));
    for ring in 1..=rings {
        let radius = aperture * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
            let (sin_phi, cos_phi) = phi.sin_cos();
            vertices.push(cornea_vertex(
                radius * cos_phi,
                radius * sin_phi,
                aperture,
                sphere_radius,
                center_z,
            ));
        }
    }
    let mut indices = Vec::with_capacity(segments * 3 + (rings - 1) * segments * 6);
    for segment in 0..segments {
        indices.extend([0, (segment + 1) as u32, (segment + 2) as u32]);
    }
    annulus_indices(&mut indices, rings - 1, segments, stride);
    // `annulus_indices` starts at vertex zero, while the first corneal ring starts at one.
    let center_triangle_count = segments * 3;
    for index in &mut indices[center_triangle_count..] {
        *index += 1;
    }
    EyeMesh {
        part: EyePart::Cornea,
        vertices,
        indices,
        material: PbrMaterial {
            base_color_factor: [1.0; 4],
            metallic: 0.0,
            roughness: 0.025,
            ior: 1.376,
            transmission: 1.0,
            thickness_m: 0.00055,
            alpha_mode: AlphaMode::Opaque,
            double_sided: true,
        },
    }
}

fn cornea_vertex(x: f32, y: f32, aperture: f32, sphere_radius: f32, center_z: f32) -> EyeVertex {
    let z = center_z + (sphere_radius * sphere_radius - x * x - y * y).sqrt();
    let normal = Vec3::new(x, y, z - center_z).normalize();
    let tangent = (Vec3::X - normal * normal.x).normalize_or_zero();
    let uv_bitangent = normal * normal.y - Vec3::Y;
    let handedness = if normal.cross(tangent).dot(uv_bitangent) < 0.0 {
        -1.0
    } else {
        1.0
    };
    EyeVertex {
        position: [x, y, z],
        normal: normal.to_array(),
        uv: [0.5 + x / (2.0 * aperture), 0.5 - y / (2.0 * aperture)],
        tangent: [tangent.x, tangent.y, tangent.z, handedness],
    }
}

fn annulus_indices(indices: &mut Vec<u32>, quad_rings: usize, segments: usize, stride: usize) {
    for ring in 0..quad_rings {
        for segment in 0..segments {
            let a = (ring * stride + segment) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            indices.extend([a, c, b, b, c, d]);
        }
    }
}
