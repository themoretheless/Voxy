use crate::{SceneError, ShadowMap};
use glam::Mat4;
use std::sync::atomic::{AtomicBool, Ordering};
use wgpu::util::DeviceExt;
/// Fixed square percentage-closer kernels, measured in shadow-map texels.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadowFilter {
    #[default]
    Hard,
    Pcf3x3,
    Pcf5x5,
}
#[derive(Clone, Copy, Debug)]
pub struct ShadowSettings {
    pub light_from_world: Mat4,
    /// Constant conventional clip-depth comparison bias, in [0,1].
    pub bias: f32,
    pub enabled: bool,
    pub filter: ShadowFilter,
}
impl ShadowSettings {
    fn values(self) -> Result<[f32; 20], SceneError> {
        if !self.light_from_world.is_finite()
            || !self.bias.is_finite()
            || !(0.0..=1.0).contains(&self.bias)
        {
            return Err(SceneError::InvalidTransform);
        }
        let mut values = [0.0; 20];
        values[..16].copy_from_slice(&self.light_from_world.to_cols_array());
        values[16] = self.bias;
        values[17] = if self.enabled { 1.0 } else { 0.0 };
        values[18] = match self.filter {
            ShadowFilter::Hard => 0.0,
            ShadowFilter::Pcf3x3 => 1.0,
            ShadowFilter::Pcf5x5 => 2.0,
        };
        Ok(values)
    }
}
#[derive(Debug)]
pub(crate) struct ShadowBindings {
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    pub(crate) extra_views: Vec<wgpu::BindGroup>,
    /// What this snapshot shows, to recognize a request for the same one.
    values: [f32; 20],
    maps: Vec<wgpu::TextureView>,
    /// `update` overwrote the uniform, so `values` no longer describes it.
    rewritten: AtomicBool,
}
impl ShadowBindings {
    pub(crate) fn new(
        device: &wgpu::Device,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<Self, SceneError> {
        Self::with_visibility(device, map, settings, wgpu::ShaderStages::FRAGMENT)
    }
    pub(crate) fn with_visibility(
        device: &wgpu::Device,
        map: &ShadowMap,
        settings: ShadowSettings,
        visibility: wgpu::ShaderStages,
    ) -> Result<Self, SceneError> {
        Self::with_layout(device, map, settings, Self::layout(device, visibility))
    }
    /// The binding ABI alone, for compiling a pipeline before any map exists.
    pub(crate) fn layout(
        device: &wgpu::Device,
        visibility: wgpu::ShaderStages,
    ) -> wgpu::BindGroupLayout {
        let bindings = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(80),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
        ];
        let count = if device.adapter_info().backend == wgpu::Backend::Gl {
            3
        } else {
            2
        };
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene shadow visibility"),
            entries: &bindings[..count],
        })
    }
    /// New immutable settings/map snapshot with the exact cached pipeline ABI.
    pub(crate) fn snapshot(
        &self,
        device: &wgpu::Device,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<Self, SceneError> {
        Self::with_layout(device, map, settings, self.layout.clone())
    }
    /// A snapshot of these maps, one per viewport in draw order, or `None`
    /// when this one already shows exactly them with the same settings.
    pub(crate) fn rebind<'m>(
        &self,
        device: &wgpu::Device,
        maps: impl IntoIterator<Item = &'m ShadowMap, IntoIter: Clone>,
        settings: ShadowSettings,
    ) -> Result<Option<Self>, SceneError> {
        let mut maps = maps.into_iter();
        let values = settings.values()?;
        if !self.rewritten.load(Ordering::Relaxed)
            && bytemuck::bytes_of(&values) == bytemuck::bytes_of(&self.values)
            && maps.clone().map(ShadowMap::view).eq(&self.maps)
        {
            return Ok(None);
        }
        let first = maps.next().ok_or(SceneError::InvalidGeometry)?;
        let mut next = self.snapshot(device, first, settings)?;
        for map in maps {
            next.add_view(device, map)?;
        }
        Ok(Some(next))
    }
    pub(crate) fn with_layout(
        device: &wgpu::Device,
        map: &ShadowMap,
        settings: ShadowSettings,
        layout: wgpu::BindGroupLayout,
    ) -> Result<Self, SceneError> {
        if !map.belongs_to(device) {
            return Err(SceneError::DeviceMismatch);
        }
        let values = settings.values()?;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene shadow settings"),
            contents: bytemuck::cast_slice(&values),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let group = Self::group(device, map, &uniform, &layout);
        Ok(Self {
            layout,
            group,
            uniform,
            extra_views: Vec::new(),
            values,
            maps: vec![map.view().clone()],
            rewritten: AtomicBool::new(false),
        })
    }
    pub(crate) fn add_view(
        &mut self,
        device: &wgpu::Device,
        map: &ShadowMap,
    ) -> Result<(), SceneError> {
        if !map.belongs_to(device) {
            return Err(SceneError::DeviceMismatch);
        }
        self.extra_views
            .push(Self::group(device, map, &self.uniform, &self.layout));
        self.maps.push(map.view().clone());
        Ok(())
    }
    fn group(
        device: &wgpu::Device,
        map: &ShadowMap,
        uniform: &wgpu::Buffer,
        layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        let bindings = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(map.view()),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: uniform.as_entire_binding(),
            },
        ];
        let extended;
        let sampler;
        let entries: &[_] = if device.adapter_info().backend == wgpu::Backend::Gl {
            sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("nearest directional shadow compare"),
                compare: Some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            });
            let [depth, settings] = bindings;
            extended = [
                depth,
                settings,
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ];
            &extended
        } else {
            &bindings
        };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene shadow inputs"),
            layout,
            entries,
        })
    }
    pub(crate) fn update(
        &self,
        queue: &wgpu::Queue,
        settings: ShadowSettings,
    ) -> Result<(), SceneError> {
        let values = settings.values()?;
        self.rewritten.store(true, Ordering::Relaxed);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&values));
        Ok(())
    }
}
pub(crate) fn shader() -> String {
    let lit = crate::TEXTURED_POINT_LIGHT_SHADER.replace(
        "* nl * in.light.w / distance2",
        "* nl * in.light.w / distance2 * shadow_visibility(in.world)",
    );
    format!("{lit}\n{SHADOW}")
}
/// Naga cannot lower textureLoad on a depth image to GLSL ES. A nearest
/// LessEqual comparison at the center of each explicit PCF tap evaluates
/// the same predicate. Border taps retain the source material's lit value.
pub(crate) fn directional_shader(backend: wgpu::Backend) -> std::borrow::Cow<'static, str> {
    if backend != wgpu::Backend::Gl {
        return SHADOW.into();
    }
    let declarations = "@group(2) @binding(2) var shadow_compare: sampler_comparison;\n";
    let source = SHADOW.replace(
        "let stored = textureLoad(shadow_depth,tap,0);\n                visibility += select(0.0,1.0,p.z-shadow.options.x <= stored);",
        "let center = (vec2<f32>(tap) + vec2(0.5)) / vec2<f32>(size);\n                visibility += textureSampleCompareLevel(shadow_depth,shadow_compare,center,p.z-shadow.options.x);",
    );
    format!("{declarations}{source}").into()
}

pub(crate) const SHADOW: &str = r"
struct ShadowSettings { light_from_world: mat4x4<f32>, options: vec4<f32> }
@group(2) @binding(0) var shadow_depth: texture_depth_2d;
@group(2) @binding(1) var<uniform> shadow: ShadowSettings;
fn shadow_visibility(world: vec3<f32>) -> f32 {
    if shadow.options.y == 0.0 { return 1.0; }
    let clip = shadow.light_from_world * vec4(world,1.0);
    if clip.w <= 0.0 { return 1.0; }
    let p = clip.xyz / clip.w;
    let uv = vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    if any(uv < vec2(0.0)) || any(uv >= vec2(1.0)) || p.z < 0.0 || p.z > 1.0 { return 1.0; }
    let size = textureDimensions(shadow_depth);
    let pixel = vec2<i32>(uv * vec2<f32>(size));
    let radius = i32(clamp(shadow.options.z,0.0,2.0));
    var visibility = 0.0;
    for (var y = -radius; y <= radius; y++) {
        for (var x = -radius; x <= radius; x++) {
            let tap = pixel + vec2(x,y);
            if any(tap < vec2<i32>(0)) || any(tap >= vec2<i32>(size)) {
                visibility += 1.0;
            } else {
                let stored = textureLoad(shadow_depth,tap,0);
                visibility += select(0.0,1.0,p.z-shadow.options.x <= stored);
            }
        }
    }
    let width = f32(2 * radius + 1);
    return visibility / (width * width);
}
";

/// Computes the 4-cascade far split distances `[split_0, split_1, split_2, z_far]` using
/// Zhang et al.'s Practical Split Scheme (`lambda` blending logarithmic and uniform splits).
///
/// Returns `None` if `z_near <= 0.0`, `z_far <= z_near`, or inputs are non-finite.
#[must_use]
pub fn practical_cascade_splits(z_near: f32, z_far: f32, lambda: f32) -> Option<[f32; 4]> {
    if !z_near.is_finite()
        || !z_far.is_finite()
        || !lambda.is_finite()
        || z_near <= 0.0
        || z_far <= z_near
    {
        return None;
    }
    let l = lambda.clamp(0.0, 1.0);
    let ratio = z_far / z_near;
    Some(std::array::from_fn(|i| {
        let p = (i + 1) as f32 / 4.0;
        let c_log = z_near * ratio.powf(p);
        let c_uni = z_near + (z_far - z_near) * p;
        l * c_log + (1.0 - l) * c_uni
    }))
}

/// Evaluates Fernando (2005) Percentage-Closer Soft Shadows (PCSS) similar-triangles penumbra
/// filter radius `w_penumbra = light_world_size * (receiver_depth - avg_blocker_depth) / avg_blocker_depth`,
/// clamped to `[0.0, max_radius]`.
#[must_use]
pub fn pcss_penumbra_filter_radius(
    light_world_size: f32,
    receiver_depth: f32,
    avg_blocker_depth: f32,
    max_radius: f32,
) -> f32 {
    if !light_world_size.is_finite()
        || !receiver_depth.is_finite()
        || !avg_blocker_depth.is_finite()
        || !max_radius.is_finite()
        || light_world_size <= 0.0
        || avg_blocker_depth <= 1e-6
        || receiver_depth <= avg_blocker_depth
        || max_radius <= 0.0
    {
        return 0.0;
    }
    let w = light_world_size * (receiver_depth - avg_blocker_depth) / avg_blocker_depth;
    w.clamp(0.0, max_radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practical_cascade_splits_are_strictly_increasing_and_reach_far_plane() {
        let splits = practical_cascade_splits(0.1, 200.0, 0.75).unwrap();
        assert!(splits[0] > 0.1 && splits[0] < splits[1]);
        assert!(splits[1] < splits[2] && splits[2] < splits[3]);
        assert!((splits[3] - 200.0).abs() < 1e-4);
        assert_eq!(pcss_penumbra_filter_radius(2.0, 5.0, 5.0, 16.0), 0.0);
        assert!((pcss_penumbra_filter_radius(2.0, 10.0, 5.0, 16.0) - 2.0).abs() < 1e-6);
    }
}
