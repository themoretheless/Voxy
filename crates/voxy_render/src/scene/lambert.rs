//! Optional directional visibility for the editor and standalone Lambert material.
use super::{SceneRenderer, SceneShaderError};
use crate::{
    ShadowMap, ShadowSettings,
    shadow_visibility::{ShadowBindings, directional_shader},
};
use std::sync::Arc;

const DIRECT: &str =
    "let illumination = (0.2 + abs(dot(normal, direction)) * in.light.w) * in.light_color.rgb;";
const SHADOWED: &str = "var illumination = vec3<f32>(0.2) * in.light_color.rgb;
    if in.light.w > 0.0 {
        illumination += abs(dot(normal, direction)) * in.light.w * shadow_visibility(in.world_position) * in.light_color.rgb;
    }";

fn shader(material: &str, backend: wgpu::Backend) -> Result<String, SceneShaderError> {
    if material.matches(DIRECT).count() != 1 {
        return Err(SceneShaderError(
            "expected the directional Lambert material".into(),
        ));
    }
    let mut shader = material.replacen(DIRECT, SHADOWED, 1);
    shader.push_str(&directional_shader(backend));
    Ok(shader)
}

/// Whether `source` is what [`shader`] makes of `material`, without building it.
fn is_shadowed(source: &str, material: &str) -> bool {
    material.split_once(DIRECT).is_some_and(|(head, tail)| {
        source
            .strip_prefix(head)
            .and_then(|rest| rest.strip_prefix(SHADOWED))
            .is_some_and(|rest| rest.starts_with(tail))
    })
}

impl SceneRenderer {
    /// Construct the built-in Lambert pipeline with an immutable shadow map
    /// binding. Browser project loading is synchronous and cannot block on a
    /// native pipeline validation future.
    ///
    /// # Errors
    /// Rejects a foreign map or invalid projection before creating pipelines.
    pub fn new_shadowed_lambert(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<Self, SceneShaderError> {
        let binding = ShadowBindings::new(device, map, settings)
            .map_err(|err| SceneShaderError(err.to_string()))?;
        let source = shader(super::LAMBERT_SCENE_SHADER, device.adapter_info().backend)?;
        Ok(Self::new_builtin(
            device,
            format,
            false,
            &source,
            Some(binding),
        ))
    }

    fn lambert_shadow_layout(&mut self) -> wgpu::BindGroupLayout {
        self.lambert_shadow_layout
            .get_or_insert_with(|| {
                ShadowBindings::layout(&self.device, wgpu::ShaderStages::FRAGMENT)
            })
            .clone()
    }

    fn scene_pipelines(&self) -> super::PreparedScenePipelines {
        super::PreparedScenePipelines {
            solid_opaque: self.solid_opaque_pipeline.clone(),
            world: self.world_pipeline.clone(),
            overlay: self.overlay_pipeline.clone(),
            transparent: self.transparent_pipeline.clone(),
            msaa: self.msaa_pipelines.clone(),
        }
    }

    /// A spare compiled before four-sample output was enabled is not usable.
    fn take_lambert_spare(&mut self, source: &str) -> Option<super::PreparedScenePipelines> {
        self.lambert_spare
            .take_if(|(spare, pipelines)| {
                spare == source && pipelines.msaa.is_some() == self.msaa_pipelines.is_some()
            })
            .map(|(_, pipelines)| pipelines)
    }

    /// Compile the shadowed variant of the active Lambert material before a
    /// scene needs it, so attaching a shadow map later only creates bindings.
    /// Call after enabling four-sample output. Drawing is unaffected.
    ///
    /// # Errors
    /// Rejects an incompatible material and failed shader compilation.
    pub async fn prepare_lambert_shadows(
        &mut self,
        material: &str,
    ) -> Result<(), SceneShaderError> {
        if self.shadow.is_some() || self.environment.is_some() || self.shader_source != material {
            return Err(SceneShaderError(
                "expected the active unshadowed Lambert material".into(),
            ));
        }
        let source = shader(material, self.device.adapter_info().backend)?;
        if self
            .lambert_spare
            .as_ref()
            .is_some_and(|(spare, pipelines)| {
                *spare == source && pipelines.msaa.is_some() == self.msaa_pipelines.is_some()
            })
        {
            return Ok(());
        }
        let layout = self.lambert_shadow_layout();
        if let Some(pipelines) = self
            .prepare_scene_pipelines(&source, Some(&layout), None)
            .await?
        {
            self.lambert_spare = Some((source, pipelines));
        }
        Ok(())
    }

    /// Attach one shared shadow or one per viewport in draw order. Pass the
    /// same unmodified Lambert material and None to restore the unshadowed path.
    /// A new immutable uniform snapshot preserves already recorded frames.
    /// Projection changes reuse the existing pipeline and binding layout, and
    /// repeating the current maps and settings changes nothing.
    ///
    /// # Errors
    /// Rejects absent or foreign resources, incompatible materials, invalid
    /// projections, and failed shader compilation before publishing changes.
    pub async fn set_lambert_shadows(
        &mut self,
        material: &str,
        shadows: Option<(&[Arc<ShadowMap>], ShadowSettings)>,
    ) -> Result<(), SceneShaderError> {
        if shadows.is_none() && self.shadow.is_none() {
            return Ok(());
        }
        if self.environment.is_some() || self.lighting_revision == u64::MAX {
            return Err(SceneShaderError(
                "incompatible Lambert lighting state".into(),
            ));
        }
        if !if self.shadow.is_some() {
            is_shadowed(&self.shader_source, material)
        } else {
            self.shader_source == material
        } {
            return Err(SceneShaderError(
                "active scene uses another material".into(),
            ));
        }
        let (candidate, source) = if let Some((maps, settings)) = shadows {
            let (first, rest) = maps
                .split_first()
                .ok_or_else(|| SceneShaderError("missing directional shadow map".into()))?;
            if self.shadow.is_some() {
                return self.rebind_lambert_shadows(maps.iter().map(Arc::as_ref), settings);
            }
            let source = shader(material, self.device.adapter_info().backend)?;
            let layout = self.lambert_shadow_layout();
            let mut binding = ShadowBindings::with_layout(&self.device, first, settings, layout)
                .map_err(|e| SceneShaderError(e.to_string()))?;
            for map in rest {
                binding
                    .add_view(&self.device, map)
                    .map_err(|e| SceneShaderError(e.to_string()))?;
            }
            (Some(binding), source)
        } else {
            (None, material.to_owned())
        };
        if source != self.shader_source {
            let pipelines = match self.take_lambert_spare(&source) {
                Some(ready) => Some(ready),
                None => {
                    self.prepare_scene_pipelines(
                        &source,
                        candidate.as_ref().map(|b| &b.layout),
                        None,
                    )
                    .await?
                }
            };
            self.lambert_spare = Some((self.shader_source.clone(), self.scene_pipelines()));
            self.install_scene_pipelines(source, pipelines);
        }
        self.lambert_geometry = material == super::LAMBERT_SCENE_SHADER;
        self.shadow = candidate;
        self.lighting_revision += 1;
        Ok(())
    }

    /// Point the attached Lambert shadow at another map or projection. Only
    /// bindings are created, so a browser can call this inside a frame. Frames
    /// recorded earlier keep the snapshot they were recorded with.
    ///
    /// # Errors
    /// Rejects a renderer without a Lambert shadow, a foreign map and invalid
    /// settings, keeping the current shadow.
    pub fn update_lambert_shadow(
        &mut self,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<(), SceneShaderError> {
        if self.environment.is_some()
            || self.lighting_revision == u64::MAX
            || !self.shader_source.contains(SHADOWED)
        {
            return Err(SceneShaderError(
                "expected an attached Lambert shadow".into(),
            ));
        }
        self.rebind_lambert_shadows([map], settings)
    }

    fn rebind_lambert_shadows<'m>(
        &mut self,
        maps: impl IntoIterator<Item = &'m ShadowMap, IntoIter: Clone>,
        settings: ShadowSettings,
    ) -> Result<(), SceneShaderError> {
        let next = self
            .shadow
            .as_ref()
            .ok_or_else(|| SceneShaderError("missing directional shadow".into()))?
            .rebind(&self.device, maps, settings)
            .map_err(|e| SceneShaderError(e.to_string()))?;
        if next.is_some() {
            self.shadow = next;
            self.lighting_revision += 1;
        }
        Ok(())
    }
}

#[test]
fn shadow_material_translates_to_gles_300_with_explicit_comparison_taps() {
    let shader = shader(super::LAMBERT_SCENE_SHADER, wgpu::Backend::Gl).unwrap();
    assert!(!shader.contains("textureLoad(shadow_depth"));
    assert!(is_shadowed(&shader, super::LAMBERT_SCENE_SHADER));
    assert!(!is_shadowed(
        super::LAMBERT_SCENE_SHADER,
        super::LAMBERT_SCENE_SHADER
    ));
    crate::depth_sample::assert_glsl_shadow_fragment(&shader);
}

#[cfg(test)]
fn validate_wgsl(name: &str, source: &str) {
    use naga::{front::wgsl, valid};
    let module = wgsl::parse_str(source).unwrap_or_else(|error| panic!("{name}: {error:?}"));
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
}

#[test]
fn shadow_material_applies_authored_light_color_only_when_lit() {
    let shadowed = shader(super::LAMBERT_SCENE_SHADER, wgpu::Backend::Vulkan).unwrap();
    assert!(shadowed.contains("in.light_color.rgb"));
    assert!(shadowed.contains("var illumination = vec3<f32>(0.2) * in.light_color.rgb;"));
    assert!(!shadowed.contains("let illumination = (0.2"));
    validate_wgsl("lambert", super::LAMBERT_SCENE_SHADER);
    validate_wgsl("shadowed lambert", &shadowed);
}

#[test]
fn shared_transform_layout_shaders_validate_with_light_color_uniform() {
    // The extended 272-byte transform uniform keeps the old prefix; every
    // shader sharing the transform bind group layout must still validate.
    for (name, source) in [
        ("default", super::DEFAULT_SCENE_SHADER),
        ("point light", crate::TEXTURED_POINT_LIGHT_SHADER),
        ("motion", crate::MOTION_SCENE_SHADER),
        ("planar clip", crate::PLANAR_REFLECTION_CLIP_SHADER),
        ("planar rough", crate::PLANAR_REFLECTION_ROUGH_SHADER),
        ("planar fresnel", crate::PLANAR_REFLECTION_FRESNEL_SHADER),
        ("planar surface", crate::PLANAR_REFLECTION_SURFACE_SHADER),
    ] {
        validate_wgsl(name, source);
    }
}
