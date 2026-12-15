//! GLSL depth sampling fallback; native backends retain direct nearest depth samples.
pub(crate) fn shader(
    device: &wgpu::Device,
    source: &'static str,
) -> std::borrow::Cow<'static, str> {
    shader_for_backend(device.adapter_info().backend, source)
}
pub(crate) fn shader_for_backend(
    backend: wgpu::Backend,
    source: &'static str,
) -> std::borrow::Cow<'static, str> {
    if backend != wgpu::Backend::Gl {
        return source.into();
    }
    let mut source = source
        .replace(
            "var depth_sampler: sampler;",
            "var depth_sampler: sampler_comparison;",
        )
        .replace(
            "textureSampleLevel(depth, depth_sampler, uv, 0)",
            "read_depth(depth, depth_sampler, uv)",
        )
        .replace(
            "textureSampleLevel(depth,depth_sampler,uv,0)",
            "read_depth(depth,depth_sampler,uv)",
        );
    source.push_str(
        r"
fn read_depth(source: texture_depth_2d, sampling: sampler_comparison, uv: vec2<f32>) -> f32 {
    // Strict Less distinguishes exact reverse-Z background zero.
    if textureSampleCompareLevel(source,sampling,uv,0.0) == 0.0 { return 0.0; }
    var low = 0.0; var high = 1.0;
    for (var step = 0; step < 24; step++) {
        let middle = (low+high)*0.5;
        if textureSampleCompareLevel(source,sampling,uv,middle) > 0.5 { low = middle; }
        else { high = middle; }
    }
    return high;
}
",
    );
    source.into()
}
pub(crate) fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("nearest primary depth"),
        compare: (device.adapter_info().backend == wgpu::Backend::Gl)
            .then_some(wgpu::CompareFunction::Less),
        ..Default::default()
    })
}

pub(crate) fn module(
    device: &wgpu::Device,
    label: &str,
    source: &'static str,
) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(shader(device, source)),
    })
}

pub(crate) fn sampler_binding_type(device: &wgpu::Device) -> wgpu::SamplerBindingType {
    if device.adapter_info().backend == wgpu::Backend::Gl {
        wgpu::SamplerBindingType::Comparison
    } else {
        wgpu::SamplerBindingType::NonFiltering
    }
}

#[cfg(test)]
pub(crate) fn assert_glsl_shadow_fragment(shader: &str) {
    use naga::{back::glsl, proc::BoundsCheckPolicies, valid};
    let module = naga::front::wgsl::parse_str(shader).unwrap();
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
        .validate(&module)
        .unwrap();
    let options = glsl::Options {
        version: glsl::Version::new_gles(300),
        ..Default::default()
    };
    let pipeline = glsl::PipelineOptions {
        shader_stage: naga::ShaderStage::Fragment,
        entry_point: "fs_main".into(),
        multiview: None,
    };
    let mut output = String::new();
    glsl::Writer::new(
        &mut output,
        &module,
        &info,
        &options,
        &pipeline,
        BoundsCheckPolicies::default(),
    )
    .unwrap()
    .write()
    .unwrap();
    assert!(output.contains("sampler2DShadow"));
}
