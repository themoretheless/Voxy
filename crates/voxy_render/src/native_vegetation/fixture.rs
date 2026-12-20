use super::*;
pub(crate) fn cards(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    count: usize,
    format: wgpu::TextureFormat,
) -> NativeVegetation {
    use crate::archive_scene::{ArchiveMaterial, ArchiveVertex};
    let vertices = [[-0.2, 0., 0.], [0.2, 0., 0.], [0., 0.4, 0.]]
        .map(|position| ArchiveVertex {
            position,
            normal: [0., 0., 1.],
            tangent: [1., 0., 0., 1.],
            uv: [0.; 2],
        })
        .to_vec();
    NativeVegetation::new(
        device,
        queue,
        format,
        vec![
            ArchiveImageSource::Rgba(
                crate::ImageAsset::from_rgba(
                    1,
                    1,
                    vec![120, 210, 80, 255],
                    crate::ImageLimits::default(),
                )
                .unwrap(),
            ),
            ArchiveImageSource::Rgba(
                crate::ImageAsset::from_rgba(
                    1,
                    1,
                    vec![128, 128, 255, 255],
                    crate::ImageLimits::default(),
                )
                .unwrap(),
            ),
        ],
        vec![ArchiveMaterialSource {
            parameters: ArchiveMaterial::metallic_roughness([0.2, 0.7, 0.3, 1.], 0., 0.5, 0., -1.),
            images: [Some(0), None, Some(1), None],
            double_sided: true,
        }],
        vec![ArchiveMeshSource {
            vertices,
            indices: vec![0, 1, 2],
            instances: vec![ArchiveInstance::new(Mat4::IDENTITY); count],
            material: 0,
            center: Vec3::ZERO,
        }],
        (Vec3::splat(-1.), Vec3::ONE),
    )
    .unwrap()
}

pub(crate) fn retained(
    vp: Mat4,
    walls: Option<&crate::renderer::TerrainWalls>,
    centers: &[Vec3],
) -> Vec<u32> {
    let clip = ClipVolume::new(vp);
    let local = wind_bounds(1., [Vec3::splat(-0.22), Vec3::splat(0.22)].into_iter());
    let items = centers
        .iter()
        .map(|&p| PlantBounds::transformed(local, &ArchiveInstance::new(Mat4::from_translation(p))))
        .collect::<Vec<_>>();
    let list = InstanceBounds::from(items);
    let ranges = match walls {
        None => clip.visible_ranges_with(&list, None),
        Some(w) => clip.surface_ranges(&list, &mut culling::SurfaceCover::new(w)),
    };
    ranges.into_iter().flatten().collect()
}
