//! Offscreen preview for scene_mcp: renders a SceneDocument straight from memory.
//! Geometry: built-in primitives (`cube`, `plane`, `sphere`) or scene-local OBJ files.
use glam::{Mat4, Vec3, Vec4};
use serde_json::{Value, json};
use std::{error::Error, path::Path};
use voxy_render::{SceneCamera, SceneDraw, SceneProjection, SceneRenderer};
use voxy_scene::{ComponentRegistry, LoadedScene, SceneDocument};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraOverride {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    #[serde(default = "default_fov")]
    pub fov_degrees: f32,
}
fn default_fov() -> f32 {
    60.
}

pub const PRIMITIVES: [&str; 3] = ["cube", "plane", "sphere"];

fn primitive_obj(name: &str) -> Option<String> {
    use std::fmt::Write as _;
    let mut s = String::new();
    match name {
        "cube" => {
            for z in [-0.5f32, 0.5] {
                for y in [-0.5f32, 0.5] {
                    for x in [-0.5f32, 0.5] {
                        let _ = writeln!(s, "v {x} {y} {z}");
                    }
                }
            }
            // Counter-clockwise faces seen from outside, 1-based indices.
            for f in [
                [1, 3, 4, 2],
                [5, 6, 8, 7],
                [1, 2, 6, 5],
                [3, 7, 8, 4],
                [1, 5, 7, 3],
                [2, 4, 8, 6],
            ] {
                let _ = writeln!(
                    s,
                    "f {} {} {}\nf {} {} {}",
                    f[0], f[1], f[2], f[0], f[2], f[3]
                );
            }
        }
        "plane" => {
            s += "v -0.5 0 -0.5\nv 0.5 0 -0.5\nv 0.5 0 0.5\nv -0.5 0 0.5\nf 1 3 2\nf 1 4 3\n";
        }
        "sphere" => {
            let (rings, segs) = (16, 24);
            for r in 0..=rings {
                let phi = std::f32::consts::PI * r as f32 / rings as f32;
                for g in 0..segs {
                    let th = std::f32::consts::TAU * g as f32 / segs as f32;
                    let _ = writeln!(
                        s,
                        "v {} {} {}",
                        0.5 * phi.sin() * th.cos(),
                        0.5 * phi.cos(),
                        0.5 * phi.sin() * th.sin()
                    );
                }
            }
            for r in 0..rings {
                for g in 0..segs {
                    let a = r * segs + g + 1;
                    let b = r * segs + (g + 1) % segs + 1;
                    let c = a + segs;
                    let d = b + segs;
                    let _ = writeln!(s, "f {a} {b} {d}\nf {a} {d} {c}");
                }
            }
        }
        _ => return None,
    }
    Some(s)
}

/// Resolves `editor.model.v1` to OBJ text: primitive, `assets.json` binding, or relative .obj.
pub fn model_source(dir: &Path, id: &str) -> Result<String> {
    if let Some(obj) = primitive_obj(id) {
        return Ok(obj);
    }
    let mut source = id.to_owned();
    let manifest = dir.join("assets.json");
    if manifest.exists() {
        let m: Value = serde_json::from_slice(&std::fs::read(manifest)?)?;
        if let Some(s) = m["assets"]
            .as_array()
            .and_then(|a| a.iter().find(|a| a["asset"].as_str() == Some(id)))
            .and_then(|a| a["source"].as_str())
        {
            s.clone_into(&mut source);
        }
    }
    let path = dir.join(&source).canonicalize()?;
    if !path.starts_with(dir) || path.extension().and_then(|s| s.to_str()) != Some("obj") {
        return Err(format!(
            "model '{id}' must be a primitive {PRIMITIVES:?} or a scene-local .obj"
        )
        .into());
    }
    Ok(std::fs::read_to_string(path)?)
}

fn active(loaded: &LoadedScene, id: &voxy_scene::ObjectId) -> bool {
    loaded
        .resolve(id)
        .and_then(|n| loaded.graph.active_in_hierarchy(n).ok())
        .unwrap_or(false)
}

pub struct Rendered {
    pub rgb: Vec<u8>,
    pub info: Value,
}

#[allow(clippy::too_many_lines)] // One linear offscreen pass: camera, uploads, draw, readback.
pub fn render(
    scene: &SceneDocument,
    registry: &ComponentRegistry,
    dir: &Path,
    camera_override: Option<CameraOverride>,
    size: u32,
) -> Result<Rendered> {
    let loaded = scene.load(registry, 4096)?;
    let world = |o: &voxy_scene::SceneObject| -> Result<Mat4> {
        Ok(loaded
            .graph
            .world_matrix(loaded.resolve(&o.id).ok_or("missing object")?)?)
    };
    let models: Vec<_> = scene
        .objects
        .iter()
        .filter(|o| active(&loaded, &o.id))
        .filter_map(|o| {
            o.components
                .get("editor.model.v1")
                .and_then(Value::as_str)
                .map(|m| (o, m))
        })
        .collect();

    // Camera: explicit override > active authored camera > auto-frame of models.
    let (eye, target, projection, source) = if let Some(c) = camera_override {
        let (eye, target) = (Vec3::from_array(c.eye), Vec3::from_array(c.target));
        let d = eye.distance(target).max(0.01);
        let p = SceneProjection::Perspective {
            vertical_fov: c.fov_degrees.clamp(5., 150.).to_radians(),
            aspect: 1.,
            near: d * 0.001,
            far: d * 100.,
        };
        (eye, target, p, "override".to_owned())
    } else if let Some(cam) = scene
        .objects
        .iter()
        .filter(|o| active(&loaded, &o.id))
        .find_map(|o| o.components.get("editor.camera.v1").map(|c| (o, c)))
    {
        let (o, camera) = cam;
        let target = Vec3::from_array(serde_json::from_value(camera["target"].clone())?);
        let yaw = camera["yaw"].as_f64().unwrap_or(0.) as f32;
        let pitch = camera["pitch"].as_f64().unwrap_or(0.3) as f32;
        let distance = camera["distance"].as_f64().unwrap_or(5.) as f32;
        let eye = target
            + Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            ) * distance;
        let p = if camera["perspective"].as_bool().unwrap_or(true) {
            SceneProjection::Perspective {
                vertical_fov: std::f32::consts::FRAC_PI_3,
                aspect: 1.,
                near: distance * 0.001,
                far: distance * 100.,
            }
        } else {
            let h = distance * 0.5;
            SceneProjection::Orthographic {
                left: -h,
                right: h,
                bottom: -h,
                top: h,
                near: distance * 0.001,
                far: distance * 100.,
            }
        };
        (eye, target, p, format!("object:{}", o.id.0))
    } else {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (o, _) in &models {
            let w = world(o)?;
            let r = w.transform_vector3(Vec3::splat(0.5)).abs().max_element();
            let c = w.transform_point3(Vec3::ZERO);
            lo = lo.min(c - r);
            hi = hi.max(c + r);
        }
        if models.is_empty() {
            (lo, hi) = (Vec3::splat(-1.), Vec3::splat(1.));
        }
        let center = (lo + hi) * 0.5;
        let radius = ((hi - lo).length() * 0.5).max(0.5);
        let distance = radius / (std::f32::consts::FRAC_PI_6).sin() * 1.1;
        let eye = center + Vec3::new(1., 0.8, 1.).normalize() * distance;
        let p = SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_3,
            aspect: 1.,
            near: distance * 0.001,
            far: distance * 100.,
        };
        (eye, center, p, "auto-frame".to_owned())
    };
    let view = SceneCamera {
        eye,
        target,
        up: Vec3::Y,
        projection,
    }
    .view_projection()?;

    let instance = voxy_render::GraphicsOptions::default().create_instance();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    pollster::block_on(renderer.reload_shader(&device, voxy_render::LAMBERT_SCENE_SHADER))?;
    let white = renderer.upload_texture(&device, &queue, 1, 1, &[255; 4])?;
    let mut meshes = Vec::new();
    let mut transforms = Vec::new();
    let mut objects = Vec::new();
    for (o, model) in &models {
        let asset = voxy_render::ObjAsset::parse(
            &model_source(dir, model)?,
            voxy_render::ObjLimits::default(),
        )?;
        meshes.push(renderer.upload_mesh(&device, &asset.mesh)?);
        let w = world(o)?;
        let transform = renderer.create_transform(&device, view * w)?;
        let material = o.components.get("editor.material.v1");
        let lit = material.and_then(|v| v["lit"].as_bool()).unwrap_or(true);
        let tint = material
            .map(|v| serde_json::from_value::<[f32; 4]>(v["tint"].clone()))
            .transpose()?
            .unwrap_or([0.8, 0.8, 0.8, 1.]);
        transform.update_scene_material(
            &queue,
            w,
            tint,
            [0.4, 0.8, 1., if lit { 0.8 } else { 0. }],
        )?;
        transforms.push(transform);
        // Screen-space data so the caller can relate the image to object ids.
        let centre = w.transform_point3(Vec3::ZERO);
        let clip = view * Vec4::from((centre, 1.));
        let ndc = clip.truncate() / clip.w;
        let on_screen = clip.w > 0. && ndc.x.abs() <= 1. && ndc.y.abs() <= 1.;
        objects.push(json!({
            "id": o.id.0, "name": o.name, "model": model,
            "world_center": centre.to_array(),
            "screen_px": [((ndc.x + 1.) * 0.5 * size as f32).round(), ((1. - ndc.y) * 0.5 * size as f32).round()],
            "depth": ndc.z, "on_screen": on_screen,
            "triangles": asset.mesh.indices().len() / 3,
        }));
    }
    let extent = wgpu::Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    };
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene_mcp preview"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let color = texture(
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = texture(
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let row = size * 4;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scene_mcp readback"),
        size: u64::from(row) * u64::from(size),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let draws: Vec<_> = meshes
        .iter()
        .zip(&transforms)
        .map(|(geometry, transform)| SceneDraw {
            geometry,
            texture: &white,
            transform,
            overlay: false,
        })
        .collect();
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(
        &mut encoder,
        &color.create_view(&Default::default()),
        &depth.create_view(&Default::default()),
        wgpu::Color {
            r: 0.075,
            g: 0.09,
            b: 0.12,
            a: 1.,
        },
        &draws,
    );
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &color,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size),
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::channel();
    readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = sender.send(r);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    receiver.recv()??;
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    let pixels = readback.slice(..).get_mapped_range()?;
    let mut rgb = Vec::with_capacity((size * size * 3) as usize);
    for p in pixels.chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    drop(pixels);
    readback.unmap();
    Ok(Rendered {
        rgb,
        info: json!({
            "camera": {"source": source, "eye": eye.to_array(), "target": target.to_array()},
            "adapter": adapter.get_info().name,
            "drawn_objects": objects,
        }),
    })
}
