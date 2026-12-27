use crate::GpuContext;
use v2_assets::{ImageData, Sampler, Wrap};

/// A picture with all its smaller versions.
#[derive(Debug)]
pub struct GpuTexture {
    pub(crate) view: wgpu::TextureView,
    /// Whether some of it lets something through.
    pub(crate) has_alpha: bool,
}

impl GpuTexture {
    pub fn new(gpu: &GpuContext, image: &ImageData) -> Self {
        let levels = image.mips();
        let size = |image: &ImageData| wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("model_texture"),
            size: size(image),
            mip_level_count: levels.len() as u32 + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, image) in std::iter::once(image).chain(&levels).enumerate() {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &image.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(image.width * 4),
                    rows_per_image: Some(image.height),
                },
                size(image),
            );
        }
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            has_alpha: image.has_alpha(),
        }
    }
}

pub(crate) fn make_sampler(device: &wgpu::Device, how: &Sampler) -> wgpu::Sampler {
    let [u, v] = how.wrap.map(|wrap| match wrap {
        Wrap::Clamp => wgpu::AddressMode::ClampToEdge,
        Wrap::Repeat => wgpu::AddressMode::Repeat,
        Wrap::Mirror => wgpu::AddressMode::MirrorRepeat,
    });
    let filter = |linear| match linear {
        true => wgpu::FilterMode::Linear,
        false => wgpu::FilterMode::Nearest,
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("model_sampler"),
        address_mode_u: u,
        address_mode_v: v,
        mag_filter: filter(how.linear_mag),
        min_filter: filter(how.linear_min),
        mipmap_filter: match how.linear_mip {
            true => wgpu::MipmapFilterMode::Linear,
            false => wgpu::MipmapFilterMode::Nearest,
        },
        lod_max_clamp: if how.mips { 32.0 } else { 0.0 },
        anisotropy_clamp: how.anisotropy,
        ..Default::default()
    })
}
