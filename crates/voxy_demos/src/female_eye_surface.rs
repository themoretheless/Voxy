//! GPU side of the generated eyes: four posed meshes, two textures and their shader.
use crate::female_eye_occlusion::{Occlusion, Quality};
use crate::female_generated_eyes::{EyeFrame, EyeTexture, GeneratedEyes, texture_of};
use glam::Vec3;
use voxy_render::{
    ImageAsset, ImageLimits, SceneBounds, SceneDraw, SceneError, SceneGeometry, SceneMesh,
    SceneRenderer, SceneTexture, SceneTransform, TextureFilter, TextureSampling, TextureWrap,
};

const TEXTURE_SIZE: u32 = 1024;
/// Globe radius plus the corneal bulge, with margin.
const BOUNDS_RADIUS_M: f32 = 0.014;

#[derive(Debug)]
pub struct FemaleEyeSurface {
    eyes: GeneratedEyes,
    occlusion: Occlusion,
    geometries: Vec<SceneGeometry>,
    sclera: SceneTexture,
    iris: SceneTexture,
}

impl FemaleEyeSurface {
    /// Generates the eyes and uploads them posed at `frame` with nothing around
    /// them. `directional` narrows the studio sources reflected in the cornea.
    /// # Errors
    /// Returns generation, upload and shader failures.
    pub fn new(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &EyeFrame,
        directional: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_shader(renderer, device, queue, frame, directional, |shader| shader)
    }

    /// [`Self::new`] for a host whose lights differ from the studio: `patch` edits the
    /// generated WGSL before it is compiled, as hosts already do with the body material.
    /// # Errors
    /// Returns generation, upload and shader failures.
    pub fn with_shader(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &EyeFrame,
        directional: bool,
        patch: impl FnOnce(String) -> String,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let eyes = GeneratedEyes::new(TEXTURE_SIZE)?;
        let upload = |texture, wrap_u| -> Result<SceneTexture, Box<dyn std::error::Error>> {
            let levels = eyes
                .texture(texture)
                .iter()
                .map(|level| level.to_image_asset(ImageLimits::default()))
                .collect::<Result<Vec<ImageAsset>, _>>()?;
            Ok(renderer.upload_image_mips(
                device,
                queue,
                &levels,
                TextureSampling {
                    wrap_u,
                    min_filter: TextureFilter::Linear,
                    mag_filter: TextureFilter::Linear,
                    mipmap_filter: Some(TextureFilter::Linear),
                    ..Default::default()
                },
            )?)
        };
        let sclera = upload(EyeTexture::Sclera, TextureWrap::Repeat)?;
        let iris = upload(EyeTexture::Iris, TextureWrap::Clamp)?;
        let shader = patch(eyes.shader(directional));
        let mut geometries = Vec::new();
        for mesh in eyes.meshes(frame, None)? {
            let mut geometry = renderer.upload_mesh(device, &mesh)?;
            pollster::block_on(renderer.set_geometry_opaque_shader(
                device,
                &mut geometry,
                &shader,
            ))?;
            geometries.push(geometry);
        }
        Ok(Self {
            eyes,
            occlusion: Occlusion::open(),
            geometries,
            sclera,
            iris,
        })
    }

    #[must_use]
    pub fn eyes(&self) -> &GeneratedEyes {
        &self.eyes
    }

    /// Box around both posed eyes for view culling.
    #[must_use]
    pub fn bounds(frame: &EyeFrame) -> SceneBounds {
        let reach = Vec3::splat(BOUNDS_RADIUS_M)
            * frame.head.to_scale_rotation_translation().0.max_element();
        let centers = [frame.center(0), frame.center(1)];
        SceneBounds {
            min: centers[0].min(centers[1]) - reach,
            max: centers[0].max(centers[1]) + reach,
        }
    }

    /// Retraces how the posed character around the eyes hides the studio sources and
    /// the ambient light. The result is kept in head space and applies to every
    /// later [`Self::pose`] until the lids, lashes or brows move again.
    pub fn shade(&mut self, frame: &EyeFrame, face: &SceneMesh, quality: Quality) {
        self.occlusion = Occlusion::trace(frame, face, quality);
    }

    /// Moves both eyes to `frame` under the last traced occlusion.
    /// # Errors
    /// Returns invalid posed geometry.
    pub fn pose(&mut self, queue: &wgpu::Queue, frame: &EyeFrame) -> Result<(), SceneError> {
        let unlit = self.eyes.meshes(frame, None)?;
        let light = self.occlusion.light(frame, &unlit);
        self.update_with_light(queue, frame, &light)
    }

    /// Still-frame path: retraces the occlusion at full quality, then poses.
    /// # Errors
    /// Returns invalid posed geometry.
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        frame: &EyeFrame,
        face: &SceneMesh,
    ) -> Result<(), SceneError> {
        self.shade(frame, face, Quality::OFFLINE);
        self.pose(queue, frame)
    }

    /// Poses both eyes with visibility the host traced itself: key, fill and ambient
    /// for every vertex of `GeneratedEyes::meshes`.
    /// # Errors
    /// Returns a light table of the wrong shape and invalid posed geometry.
    pub fn update_with_light(
        &mut self,
        queue: &wgpu::Queue,
        frame: &EyeFrame,
        light: &[Vec<[f32; 3]>],
    ) -> Result<(), SceneError> {
        let lit = self.eyes.meshes(frame, Some(light))?;
        for (geometry, mesh) in self.geometries.iter_mut().zip(&lit) {
            geometry.update(queue, mesh)?;
        }
        Ok(())
    }

    /// Adds the eye draws. `transform` is the character's own: the eyes are posed in
    /// its space and read its view projection and camera position.
    pub fn append_draws<'a>(
        &'a self,
        transform: &'a SceneTransform,
        draws: &mut Vec<SceneDraw<'a>>,
    ) {
        for (index, geometry) in self.geometries.iter().enumerate() {
            draws.push(SceneDraw {
                geometry,
                transform,
                texture: match texture_of(index) {
                    EyeTexture::Sclera => &self.sclera,
                    EyeTexture::Iris => &self.iris,
                },
                overlay: false,
            });
        }
    }
}
