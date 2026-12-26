//! Anatomical eyes from `voxy_model::eye`, fitted to the female head's sockets.
//!
//! A host removes the legacy globe layer (`female_eyes::is_eye_uv`) from the posed
//! character and draws these four meshes with [`shader`] and the two textures.
//! Geometry is posed on the CPU. The fragment shader works in eye-local metres
//! taken from the material-coordinate stream, with the world-to-eye rotation in
//! the per-draw parameters at vertex location 4, so it needs no transform of its
//! own beyond the character's view projection and camera position.
use crate::female_face::FacePose;
use glam::{Mat4, Quat, Vec3};
use voxy_model::eye::{
    EyeAnatomy, EyeConfig, EyeError, EyeMesh, EyePart, MeshQuality, Rgba8Image, generate,
};
use voxy_render::{SceneError, SceneMesh, SceneVertex};

const SHADER: &str = include_str!("female_generated_eye.wgsl");
const CONSTANTS_BEGIN: &str = "// >>> EYE CONSTANTS";
const CONSTANTS_END: &str = "// <<< EYE CONSTANTS";

/// The sockets and lid margins of this head were sculpted around an 11 mm globe.
pub const GLOBE_RADIUS_MM: f32 = 11.0;
/// Tear-film clearance kept between posed lid skin and the eye surface.
pub const LID_CLEARANCE_M: f32 = 0.0003;
/// Bind-pose depth inside the eye over which the clearance fades out.
pub const LINING_DEPTH_M: f32 = 0.0005;
/// Bind-space X sign of each eye, in the order used by `FacePose`.
pub const SIDES: [f32; 2] = [1., -1.];
/// Sclera and corneal carrier for each side.
pub const MESH_COUNT: usize = 4;

/// Vertex alpha tags read by the shader. RGB carries key, fill and ambient visibility.
const SCLERA_TAG: f32 = 1.;
const CORNEA_TAGS: [f32; 2] = [0., 0.25];

#[must_use]
pub fn anatomy() -> EyeAnatomy {
    EyeAnatomy {
        globe_radius_mm: GLOBE_RADIUS_MM,
        ..EyeAnatomy::default()
    }
}

/// Union of the globe and the corneal sphere, in metres about the globe centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeSurface {
    globe_radius: f32,
    cornea_radius: f32,
    cornea_center_z: f32,
}

impl EyeSurface {
    #[must_use]
    pub fn fitted() -> Self {
        let anatomy = anatomy();
        Self {
            globe_radius: anatomy.globe_radius_mm * 0.001,
            cornea_radius: anatomy.cornea_radius_mm * 0.001,
            cornea_center_z: anatomy.cornea_center_z_m(),
        }
    }

    /// Signed distance of `offset` (from the globe centre) to the eye surface and the
    /// outward direction of the nearer sphere. `gaze` is the unit optical axis.
    #[must_use]
    pub fn distance(self, offset: Vec3, gaze: Vec3) -> (f32, Vec3) {
        let globe = offset.length() - self.globe_radius;
        let from_cornea = offset - gaze * self.cornea_center_z;
        let cornea = from_cornea.length() - self.cornea_radius;
        if cornea < globe {
            (cornea, from_cornea.try_normalize().unwrap_or(gaze))
        } else {
            (globe, offset.try_normalize().unwrap_or(gaze))
        }
    }

    /// Surface point along the unit `direction` from the globe centre, with its
    /// outward normal.
    #[must_use]
    pub fn point(self, direction: Vec3, gaze: Vec3) -> (Vec3, Vec3) {
        let along = direction.dot(gaze) * self.cornea_center_z;
        let discriminant = along * along - self.cornea_center_z * self.cornea_center_z
            + self.cornea_radius * self.cornea_radius;
        let cornea = if discriminant >= 0. {
            along + discriminant.sqrt()
        } else {
            0.
        };
        let offset = direction * cornea.max(self.globe_radius);
        (offset, self.distance(offset, gaze).1)
    }

    /// Depth of the forward-looking eye's front at an offset from the globe centre.
    /// Past the silhouette it falls away steeply instead of ending.
    #[must_use]
    pub fn front(self, x: f32, y: f32) -> f32 {
        let across = x * x + y * y;
        let depth = |radius: f32| {
            let squared = radius * radius - across;
            squared.max(0.).sqrt() + squared.min(0.) / radius
        };
        depth(self.globe_radius).max(self.cornea_center_z + depth(self.cornea_radius))
    }

    /// Whether a ray that starts outside the eye at `origin` (from the globe centre)
    /// runs back into the globe or the corneal bulge.
    #[must_use]
    pub fn blocks(self, origin: Vec3, direction: Vec3, gaze: Vec3) -> bool {
        let enters = |center: Vec3, radius: f32| {
            let from = origin - center;
            let toward = from.dot(direction);
            let outside = from.length_squared() - radius * radius;
            outside > 0. && toward < 0. && toward * toward > outside
        };
        enters(Vec3::ZERO, self.globe_radius)
            || enters(gaze * self.cornea_center_z, self.cornea_radius)
    }

    /// Moves a posed skin point out of the eye. A point keeps at least the smaller of
    /// its bind-pose distance and the lid clearance, so skin that starts behind the
    /// lid margin stays there and an unposed face is returned unchanged. Lining bound
    /// deeper than [`LINING_DEPTH_M`] inside the eye is hidden and follows the lid.
    #[must_use]
    pub fn clear(self, rest: Vec3, posed: Vec3, center: Vec3, gaze: Vec3) -> Vec3 {
        let bind = self.distance(rest - center, Vec3::Z).0;
        let hold = (bind / LINING_DEPTH_M + 2.).clamp(0., 1.);
        if hold == 0. {
            return posed;
        }
        let limit = bind.min(LID_CLEARANCE_M);
        let mut point = posed;
        for _ in 0..2 {
            let (distance, outward) = self.distance(point - center, gaze);
            if distance >= limit {
                break;
            }
            point += outward * (limit - distance);
        }
        posed.lerp(point, hold)
    }
}

/// Rigid state of both eyes for one frame. Index 0 is the +X eye, as in `FacePose`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeFrame {
    /// Bind-to-world transform of the head.
    pub head: Mat4,
    /// Gaze rotation of each eye about its bind-space centre.
    pub rotation: [Quat; 2],
    pub pupil_radius_m: f32,
    pub blink: [f32; 2],
}

impl EyeFrame {
    /// Bind pose: head at the origin, eyes forward and open.
    pub const REST: Self = Self {
        head: Mat4::IDENTITY,
        rotation: [Quat::IDENTITY; 2],
        pupil_radius_m: 0.002,
        blink: [0.; 2],
    };

    #[must_use]
    pub fn from_pose(head: Mat4, pose: FacePose, pupil_radius_m: f32) -> Self {
        Self {
            head,
            rotation: SIDES.map(|side| pose.eye_rotation(side)),
            pupil_radius_m,
            blink: SIDES.map(|side| pose.blink_for_side(side)),
        }
    }

    /// World-space globe centre of one eye.
    #[must_use]
    pub fn center(&self, side: usize) -> Vec3 {
        self.head
            .transform_point3(crate::female_eyes::center(SIDES[side]))
    }
}

/// Which of the two textures a mesh from [`GeneratedEyes::meshes`] samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EyeTexture {
    /// Equirectangular sclera colour; U wraps around the optical axis.
    Sclera,
    /// Iris colour in the left half; normal XY and occlusion in the right half.
    Iris,
}

#[must_use]
pub const fn texture_of(mesh: usize) -> EyeTexture {
    if mesh.is_multiple_of(2) {
        EyeTexture::Sclera
    } else {
        EyeTexture::Iris
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedEyes {
    anatomy: EyeAnatomy,
    sclera: EyeMesh,
    cornea: EyeMesh,
    sclera_levels: Vec<Rgba8Image>,
    iris_levels: Vec<Rgba8Image>,
}

impl GeneratedEyes {
    /// Generates geometry and complete mip chains. `texture_size` is a power of two.
    /// # Errors
    /// Returns the generator's validation error for an unsupported texture size.
    pub fn new(texture_size: u32) -> Result<Self, EyeError> {
        let eye = generate(&EyeConfig {
            seed: 42,
            anatomy: anatomy(),
            quality: MeshQuality {
                angular_segments: 160,
                sclera_rings: 80,
                iris_rings: 4,
                cornea_rings: 32,
            },
            texture_size,
            ..EyeConfig::default()
        })?;
        let mut sclera_color = eye.textures.sclera_color.clone();
        opaque(&mut sclera_color);
        Ok(Self {
            anatomy: eye.config.anatomy,
            sclera: eye.mesh(EyePart::Sclera).clone(),
            cornea: eye.mesh(EyePart::Cornea).clone(),
            sclera_levels: mip_chain(sclera_color),
            iris_levels: mip_chain(iris_atlas(
                &eye.textures.iris_color,
                &eye.textures.iris_normal,
                &eye.textures.iris_orm,
            )),
        })
    }

    /// Mip levels from the base image down to one texel.
    #[must_use]
    pub fn texture(&self, texture: EyeTexture) -> &[Rgba8Image] {
        match texture {
            EyeTexture::Sclera => &self.sclera_levels,
            EyeTexture::Iris => &self.iris_levels,
        }
    }

    /// Scene shader with this head's anatomy. `directional` narrows the studio sources.
    #[must_use]
    pub fn shader(&self, directional: bool) -> String {
        let anatomy = self.anatomy;
        let constants = format!(
            "{CONSTANTS_BEGIN}\n\
             const GLOBE_RADIUS: f32 = {:.7};\n\
             const CORNEA_RADIUS: f32 = {:.7};\n\
             const CORNEA_CENTER_Z: f32 = {:.7};\n\
             const IRIS_RADIUS: f32 = {:.7};\n\
             const IRIS_Z: f32 = {:.7};\n\
             const PUPIL_REST: f32 = {:.7};\n\
             const EYE_DIRECTIONAL: f32 = {:.1};\n",
            anatomy.globe_radius_mm * 0.001,
            anatomy.cornea_radius_mm * 0.001,
            anatomy.cornea_center_z_m(),
            anatomy.iris_radius_mm * 0.001,
            anatomy.iris_z_m(),
            anatomy.pupil_radius_mm * 0.001,
            f32::from(directional),
        );
        let begin = SHADER
            .find(CONSTANTS_BEGIN)
            .expect("eye shader constant block");
        let end = SHADER
            .find(CONSTANTS_END)
            .expect("eye shader constant block");
        format!("{}{constants}{}", &SHADER[..begin], &SHADER[end..])
    }

    /// Posed meshes in the order sclera, cornea for the +X eye, then for the -X eye.
    /// `light` optionally gives each vertex its key, fill and ambient visibility;
    /// without it the eyes are unoccluded.
    /// # Errors
    /// Rejects a light table of the wrong shape and nonfinite posed geometry.
    pub fn meshes(
        &self,
        frame: &EyeFrame,
        light: Option<&[Vec<[f32; 3]>]>,
    ) -> Result<Vec<SceneMesh>, SceneError> {
        if light.is_some_and(|light| light.len() != MESH_COUNT) {
            return Err(SceneError::InvalidGeometry);
        }
        let head_rotation = frame.head.to_scale_rotation_translation().1;
        let mut meshes = Vec::with_capacity(MESH_COUNT);
        for (side, sign) in SIDES.into_iter().enumerate() {
            // The -X eye is the +X eye turned half a turn about its axis with the
            // textures flipped vertically: together a mirror image in the head.
            let base = if side == 0 {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_z(std::f32::consts::PI)
            };
            let to_head = frame.rotation[side] * base;
            let to_world = (head_rotation * to_head).normalize();
            let from_world = to_world.inverse();
            let center = crate::female_eyes::center(sign);
            for (part, source) in [&self.sclera, &self.cornea].into_iter().enumerate() {
                let light = light.map(|light| light[meshes.len()].as_slice());
                if light.is_some_and(|light| light.len() != source.vertices.len()) {
                    return Err(SceneError::InvalidGeometry);
                }
                let tag = if part == 0 {
                    SCLERA_TAG
                } else {
                    CORNEA_TAGS[side]
                };
                let mut vertices = Vec::with_capacity(source.vertices.len());
                let mut normals = Vec::with_capacity(source.vertices.len());
                let mut coordinates = Vec::with_capacity(source.vertices.len());
                for (index, vertex) in source.vertices.iter().enumerate() {
                    let local = Vec3::from_array(vertex.position);
                    let uv = match (part, side) {
                        (0, 0) => vertex.uv,
                        (0, _) => [1. - vertex.uv[0], vertex.uv[1]],
                        _ => [frame.pupil_radius_m * 1000., frame.blink[side]],
                    };
                    let [key, fill, ambient] = light.map_or([1.; 3], |light| light[index]);
                    vertices.push(SceneVertex {
                        position: frame
                            .head
                            .transform_point3(center + to_head * local)
                            .to_array(),
                        uv,
                        color: [key, fill, ambient, tag],
                    });
                    normals.push((to_world * Vec3::from_array(vertex.normal)).to_array());
                    coordinates.push(vertex.position);
                }
                meshes.push(
                    SceneMesh::new(vertices, source.indices.clone())?
                        .with_normals(normals)?
                        .with_material_coordinates(coordinates)?
                        .with_material_parameters(from_world.to_array())?,
                );
            }
        }
        Ok(meshes)
    }
}

fn opaque(image: &mut Rgba8Image) {
    let (width, height) = (image.width(), image.height());
    let mut pixels = std::mem::replace(image, blank(1, 1)).into_raw();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    *image = Rgba8Image::from_raw(width, height, pixels).expect("unchanged image dimensions");
}

fn blank(width: u32, height: u32) -> Rgba8Image {
    Rgba8Image::from_raw(width, height, vec![0; (width * height * 4) as usize])
        .expect("positive image dimensions")
}

/// Colour beside normal XY plus occlusion. Texels outside the pigment disk repeat
/// its rim so filtering and coarse mips never pull black into the limbus.
fn iris_atlas(color: &Rgba8Image, normal: &Rgba8Image, orm: &Rgba8Image) -> Rgba8Image {
    let size = color.width();
    assert!(
        color.height() == size
            && normal.width() == size
            && normal.height() == size
            && orm.width() == size
            && orm.height() == size,
        "generated iris maps share one square size"
    );
    let half = size as f32 * 0.5;
    let rim = half - 1.5;
    let mut pixels = vec![255_u8; (size * 2 * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let offset = [x as f32 + 0.5 - half, y as f32 + 0.5 - half];
            let radius = offset[0].hypot(offset[1]);
            let (sx, sy) = if radius > rim {
                let scale = rim / radius;
                (
                    ((half + offset[0] * scale) as u32).min(size - 1),
                    ((half + offset[1] * scale) as u32).min(size - 1),
                )
            } else {
                (x, y)
            };
            let source = ((sy * size + sx) * 4) as usize;
            let row = (y * size * 2 * 4) as usize;
            let left = row + (x * 4) as usize;
            pixels[left..left + 3].copy_from_slice(&color.as_raw()[source..source + 3]);
            let right = row + ((size + x) * 4) as usize;
            pixels[right..right + 2].copy_from_slice(&normal.as_raw()[source..source + 2]);
            pixels[right + 2] = orm.as_raw()[source];
        }
    }
    Rgba8Image::from_raw(size * 2, size, pixels).expect("iris atlas dimensions")
}

fn mip_chain(base: Rgba8Image) -> Vec<Rgba8Image> {
    let mut levels = vec![base];
    loop {
        let previous = levels.last().expect("mip chain starts with its base");
        let (width, height) = (previous.width(), previous.height());
        if width == 1 && height == 1 {
            return levels;
        }
        let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
        let source = previous.as_raw();
        let mut pixels = Vec::with_capacity((next_width * next_height * 4) as usize);
        for y in 0..next_height {
            for x in 0..next_width {
                for channel in 0..4 {
                    let mut total = 0_u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(width - 1);
                        let sy = (y * 2 + dy).min(height - 1);
                        total += u32::from(source[((sy * width + sx) * 4 + channel) as usize]);
                    }
                    pixels.push(((total + 2) / 4) as u8);
                }
            }
        }
        levels.push(Rgba8Image::from_raw(next_width, next_height, pixels).expect("mip dimensions"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest_frame() -> EyeFrame {
        EyeFrame::from_pose(Mat4::IDENTITY, FacePose::default(), 0.002)
    }

    #[test]
    fn fitted_surface_joins_globe_and_cornea_at_the_limbus() {
        let anatomy = anatomy();
        let surface = EyeSurface::fitted();
        let apex = Vec3::Z * anatomy.cornea_apex_z_m();
        assert!(surface.distance(apex, Vec3::Z).0.abs() < 1e-7);
        assert!(anatomy.cornea_apex_z_m() > 0.0115 && anatomy.cornea_apex_z_m() < 0.0125);
        let limbus = Vec3::new(anatomy.iris_radius_mm * 0.001, 0., anatomy.limbus_z_m());
        assert!(surface.distance(limbus, Vec3::Z).0.abs() < 1e-6);
        let back = surface.distance(Vec3::NEG_Z * 0.02, Vec3::Z);
        assert!((back.0 - 0.009).abs() < 1e-6);
        assert!(back.1.abs_diff_eq(Vec3::NEG_Z, 1e-6));
    }

    #[test]
    fn clearance_keeps_rest_skin_and_lifts_skin_pushed_into_the_cornea() {
        let surface = EyeSurface::fitted();
        let center = crate::female_eyes::center(1.);
        let outside = center + Vec3::new(0., 0.008, 0.0095);
        assert_eq!(surface.clear(outside, outside, center, Vec3::Z), outside);
        let fold = center + Vec3::new(0., 0.006, 0.0085);
        assert!(surface.distance(fold - center, Vec3::Z).0 < 0.);
        assert_eq!(surface.clear(fold, fold, center, Vec3::Z), fold);
        let closed = center + Vec3::new(0., -0.001, 0.0105);
        let lifted = surface.clear(outside, closed, center, Vec3::Z);
        let distance = surface.distance(lifted - center, Vec3::Z).0;
        assert!((distance - LID_CLEARANCE_M).abs() < 2e-5, "{distance}");
        // A cornea turned under still skin lifts it too.
        let gaze = Quat::from_rotation_x(-0.2) * Vec3::Z;
        let lid = center + Vec3::new(0., 0.0045, 0.0109);
        assert!(surface.distance(lid - center, Vec3::Z).0 > 0.);
        assert_eq!(surface.clear(lid, lid, center, Vec3::Z), lid);
        assert!(surface.clear(lid, lid, center, gaze).z > lid.z);
        // Lining bound deep inside the eye follows the lid untouched.
        let lining = center + Vec3::new(0., 0.005, 0.0056);
        assert!(surface.distance(lining - center, Vec3::Z).0 < -2. * LINING_DEPTH_M);
        let drawn = center + Vec3::new(0., -0.0026, 0.0056);
        assert_eq!(surface.clear(lining, drawn, center, Vec3::Z), drawn);
    }

    #[test]
    fn meshes_sit_on_the_socket_centres_and_follow_gaze() {
        let eyes = GeneratedEyes::new(64).unwrap();
        let mut frame = rest_frame();
        let rest = eyes.meshes(&frame, None).unwrap();
        assert_eq!(rest.len(), MESH_COUNT);
        for (index, mesh) in rest.iter().enumerate() {
            let center = frame.center(index / 2);
            let radius = mesh
                .vertices()
                .iter()
                .map(|v| Vec3::from_array(v.position).distance(center))
                .fold(0_f32, f32::max);
            let expected = if index % 2 == 0 { 0.011 } else { 0.01198 };
            assert!((radius - expected).abs() < 2e-5, "{index}: {radius}");
            assert_eq!(
                texture_of(index),
                [EyeTexture::Sclera, EyeTexture::Iris][index % 2]
            );
        }
        frame.rotation[0] = Quat::from_rotation_y(0.2);
        let turned = eyes.meshes(&frame, None).unwrap();
        let apex = |meshes: &[SceneMesh], mesh: usize| {
            Vec3::from_array(meshes[mesh].vertices()[0].position) - frame.center(mesh / 2)
        };
        assert!(apex(&turned, 1).abs_diff_eq(Quat::from_rotation_y(0.2) * apex(&rest, 1), 1e-6));
        assert_eq!(apex(&turned, 3), apex(&rest, 3));
        // The shader recovers eye-local directions from the per-draw rotation.
        let coordinates = turned[1].explicit_material_coordinates().unwrap();
        assert_eq!(coordinates[0], eyes.cornea.vertices[0].position);
    }

    #[test]
    fn negative_side_is_a_mirror_image() {
        let eyes = GeneratedEyes::new(64).unwrap();
        let frame = rest_frame();
        let meshes = eyes.meshes(&frame, None).unwrap();
        for (right, left) in meshes[0].vertices().iter().zip(meshes[2].vertices()) {
            let a = Vec3::from_array(right.position) - frame.center(0);
            let b = Vec3::from_array(left.position) - frame.center(1);
            assert!(b.abs_diff_eq(Vec3::new(-a.x, -a.y, a.z), 1e-6));
            assert!((left.uv[0] - (1. - right.uv[0])).abs() < 1e-6);
            assert_eq!(left.uv[1], right.uv[1]);
        }
        assert_eq!(meshes[1].vertices()[0].color[3], CORNEA_TAGS[0]);
        assert_eq!(meshes[3].vertices()[0].color[3], CORNEA_TAGS[1]);
        let [pupil_mm, blink] = meshes[3].vertices()[0].uv;
        assert!((pupil_mm - 2.).abs() < 1e-5 && blink == 0.);
    }

    #[test]
    fn light_table_is_validated_and_written_to_vertex_colour() {
        let eyes = GeneratedEyes::new(64).unwrap();
        let frame = rest_frame();
        let rest = eyes.meshes(&frame, None).unwrap();
        let mut light: Vec<_> = rest
            .iter()
            .map(|mesh| vec![[0.5, 0.25, 0.75]; mesh.vertices().len()])
            .collect();
        let lit = eyes.meshes(&frame, Some(&light)).unwrap();
        assert_eq!(lit[0].vertices()[7].color, [0.5, 0.25, 0.75, SCLERA_TAG]);
        light[2].pop();
        assert!(eyes.meshes(&frame, Some(&light)).is_err());
        assert!(eyes.meshes(&frame, Some(&light[..3])).is_err());
    }

    #[test]
    fn textures_have_complete_opaque_mip_chains() {
        let eyes = GeneratedEyes::new(64).unwrap();
        let sclera = eyes.texture(EyeTexture::Sclera);
        let iris = eyes.texture(EyeTexture::Iris);
        assert_eq!(sclera.len(), 7);
        assert_eq!(iris.len(), 8);
        assert_eq!([iris[0].width(), iris[0].height()], [128, 64]);
        assert_eq!([iris[7].width(), iris[7].height()], [1, 1]);
        for level in sclera.iter().chain(iris) {
            assert!(level.as_raw().chunks_exact(4).all(|pixel| pixel[3] == 255));
        }
        // The corner outside the pigment disk repeats rim pigment, not black.
        assert_ne!(iris[0].pixel(0, 0).unwrap()[..3], [0, 0, 0]);
    }

    #[test]
    fn shader_receives_the_fitted_anatomy() {
        let eyes = GeneratedEyes::new(64).unwrap();
        let shader = eyes.shader(true);
        assert!(shader.contains("const GLOBE_RADIUS: f32 = 0.0110000;"));
        assert!(shader.contains("const EYE_DIRECTIONAL: f32 = 1.0;"));
        assert_eq!(shader.matches("const GLOBE_RADIUS").count(), 1);
        assert_eq!(shader.matches(CONSTANTS_END).count(), 1);
        assert!(
            eyes.shader(false)
                .contains("const EYE_DIRECTIONAL: f32 = 0.0;")
        );
    }
}
