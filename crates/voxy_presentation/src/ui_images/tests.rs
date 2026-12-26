use super::*;
use crate::overlay_image_limits;

fn image_element(
    owner: voxy_scene::NodeId,
    rect: [f32; 4],
    texture: &str,
    borders: [f32; 4],
) -> voxy_gameplay::UiElementSnapshot {
    let mut scene = voxy_scene::SceneGraph::new(1);
    let node = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
    let element = voxy_gameplay::UiElement {
        origin: [0.0; 2],
        size: [1.0; 2],
        color: [0.2, 0.3, 0.4, 1.0],
        layer: 0,
        enabled: true,
        action: None,
        text: None,
    };
    scene.insert_component(node, element).unwrap();
    let mut element = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 1)
        .unwrap()
        .elements
        .remove(0);
    element.owner = owner;
    element.rect = rect;
    element.clip = Some(rect);
    let image = element.image.insert(Default::default());
    image.texture = texture.into();
    image.borders = borders;
    image.tint = [0.8, 0.6, 0.4, 0.5];
    element
}

#[test]
fn ui_image_meshes_preserve_painter_order_tint_and_clipping() -> Result<(), String> {
    let mut scene = voxy_scene::SceneGraph::new(2);
    let first = scene
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    let second = scene
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    let mut a = image_element(first, [0.0, 0.0, 100.0, 100.0], "ui/panel", [10.0; 4]);
    a.clip = Some([5.0, 5.0, 90.0, 90.0]);
    let b = image_element(second, [0.0, 0.0, 50.0, 50.0], "ui/icon", [0.0; 4]);
    let snapshot = SceneUiSnapshot {
        viewport: [100.0, 100.0],
        elements: vec![a, b],
    };
    assert_eq!(
        ui_image_texture_keys(&snapshot)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ui/icon".to_owned(), "ui/panel".to_owned()]
    );
    let batches =
        ui_image_batches(&snapshot, Vec2::new(100.0, 100.0)).map_err(|error| error.to_string())?;
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].texture.as_deref(), Some("ui/panel"));
    assert_eq!(batches[1].texture.as_deref(), Some("ui/icon"));
    assert_eq!(batches[0].mesh.vertices().len(), 9 * 4);
    assert_eq!(batches[0].mesh.indices().len(), 9 * 6);
    assert_eq!(batches[1].mesh.vertices().len(), 4);
    for vertex in batches[0].mesh.vertices() {
        assert_eq!(vertex.color, [0.8, 0.6, 0.4, 0.5]);
        let x = (vertex.position[0] + 1.0) * 50.0;
        let y = (1.0 - vertex.position[1]) * 50.0;
        assert!((5.0 - 0.01..=95.0 + 0.01).contains(&x), "{x}");
        assert!((5.0 - 0.01..=95.0 + 0.01).contains(&y), "{y}");
        assert!(vertex.uv.iter().all(|uv| (0.0..=1.0).contains(uv)));
    }
    let min_uv = batches[0]
        .mesh
        .vertices()
        .iter()
        .flat_map(|vertex| vertex.uv)
        .fold(f32::INFINITY, f32::min);
    let max_uv = batches[0]
        .mesh
        .vertices()
        .iter()
        .flat_map(|vertex| vertex.uv)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(min_uv > 0.0 && max_uv < 1.0, "{min_uv}..{max_uv}");

    let mut invalid = snapshot.clone();
    invalid.elements[0].image.as_mut().unwrap().texture.clear();
    assert_eq!(
        ui_image_batches(&invalid, Vec2::new(100.0, 100.0))
            .unwrap_err()
            .to_string(),
        "invalid game.ui-image.v1 descriptor"
    );
    // Invalid descriptors never request textures.
    assert_eq!(
        ui_image_texture_keys(&invalid)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ui/icon".to_owned()]
    );
    Ok(())
}

#[test]
fn ui_image_meshes_consume_aspect_fit_patches() -> Result<(), String> {
    let mut scene = voxy_scene::SceneGraph::new(1);
    let owner = scene
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    let mut element = image_element(owner, [0.0, 0.0, 100.0, 100.0], "ui/video", [0.0; 4]);
    element.clip = Some([0.0, 0.0, 100.0, 100.0]);
    let image = element.image.as_mut().unwrap();
    image.mode = voxy_gameplay::UiImageMode::Simple;
    image.aspect_fit = Some(voxy_gameplay::UiImageAspectFit::FitInside);
    image.source_size = Some([200.0, 100.0]);
    let snapshot = SceneUiSnapshot {
        viewport: [100.0, 100.0],
        elements: vec![element],
    };

    // FitInside letterboxes the 2:1 source in the 100x100 target: the
    // mesh consumes the shared patches and spans y 25..75.
    let batches =
        ui_image_batches(&snapshot, Vec2::new(100.0, 100.0)).map_err(|error| error.to_string())?;
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("ui/video"));
    assert_eq!(batches[0].mesh.vertices().len(), 4);
    for vertex in batches[0].mesh.vertices() {
        let x = (vertex.position[0] + 1.0) * 50.0;
        let y = (1.0 - vertex.position[1]) * 50.0;
        assert!((0.0..=100.0).contains(&x), "{x}");
        assert!((25.0 - 0.01..=75.0 + 0.01).contains(&y), "{y}");
    }

    // FitOutside crops the UVs to the target through the same patch path.
    let mut outside = snapshot.clone();
    outside.elements[0].image.as_mut().unwrap().aspect_fit =
        Some(voxy_gameplay::UiImageAspectFit::FitOutside);
    let batches =
        ui_image_batches(&outside, Vec2::new(100.0, 100.0)).map_err(|error| error.to_string())?;
    let mesh = &batches[0].mesh;
    let min_u = mesh
        .vertices()
        .iter()
        .map(|vertex| vertex.uv[0])
        .fold(f32::INFINITY, f32::min);
    let max_u = mesh
        .vertices()
        .iter()
        .map(|vertex| vertex.uv[0])
        .fold(f32::NEG_INFINITY, f32::max);
    assert!((min_u - 0.25).abs() < 1e-4, "{min_u}");
    assert!((max_u - 0.75).abs() < 1e-4, "{max_u}");
    Ok(())
}

#[test]
fn ui_image_keys_and_meshes_follow_a_runtime_sprite_swap() -> Result<(), String> {
    let mut scene = voxy_scene::SceneGraph::new(4);
    for (name, texture) in [("normal", "ui/atlas"), ("hover", "ui/other")] {
        let node = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                node,
                voxy_gameplay::UiSpriteElement {
                    name: name.into(),
                    texture: texture.into(),
                    uv_min: [0.0; 2],
                    uv_max: [1.0; 2],
                    borders: [0.0; 4],
                    source_size: None,
                    pixels_per_unit: None,
                },
            )
            .map_err(|error| error.to_string())?;
    }
    let owner = scene
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: Some("play".into()),
                text: None,
            },
        )
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiImage {
                texture: "ui/authored".into(),
                ..Default::default()
            },
        )
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiSpriteTransition {
                normal: "normal".into(),
                hover: Some("hover".into()),
                pressed: None,
                disabled: None,
            },
        )
        .map_err(|error| error.to_string())?;
    let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
    ui.refresh(&scene, [100.0; 2])
        .map_err(|error| error.to_string())?;
    assert_eq!(
        ui_image_texture_keys(ui.snapshot().unwrap())
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ui/atlas".to_owned()]
    );
    ui.pointer_move(Some([50.0; 2]));
    let snapshot = ui.snapshot().unwrap();
    assert_eq!(
        ui_image_texture_keys(snapshot)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ui/other".to_owned()]
    );
    let batches =
        ui_image_batches(snapshot, Vec2::new(100.0, 100.0)).map_err(|error| error.to_string())?;
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("ui/other"));
    Ok(())
}

#[test]
fn video_sheet_runtime_texture_is_preloaded_from_the_snapshot() -> Result<(), String> {
    let mut scene = voxy_scene::SceneGraph::new(2);
    let owner = scene
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        )
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiImage {
                texture: "ui/authored".into(),
                ..Default::default()
            },
        )
        .map_err(|error| error.to_string())?;
    let video: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
        "frames_per_second": 10.0,
        "autoplay": true,
        "sheet": {"texture": "ui/atlas", "columns": 2, "rows": 2, "frame_count": 4}
    }))
    .map_err(|error| error.to_string())?;
    scene
        .insert_component(owner, video)
        .map_err(|error| error.to_string())?;
    let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4)
        .map_err(|error| error.to_string())?;
    video
        .step(&mut scene, 0.1)
        .map_err(|error| error.to_string())?;
    let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
    ui.refresh(&scene, [100.0; 2])
        .map_err(|error| error.to_string())?;
    let snapshot = ui.snapshot().unwrap();
    let image = snapshot.elements[0].image.as_ref().unwrap();
    assert_eq!(image.texture, "ui/atlas");
    assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
    assert_eq!(
        ui_image_texture_keys(snapshot)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ui/atlas".to_owned()]
    );
    Ok(())
}

/// 3-frame 2x2 GIF: solid red, green, blue, 5 cs per frame. Its auto grid
/// is columns = ceil(sqrt(3)) = 2, rows = ceil(3 / 2) = 2 -> 4x4 atlas.
fn gif_clip() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &[]).unwrap();
        for color in [[255_u8, 0, 0], [0, 255, 0], [0, 0, 255]] {
            let mut pixels = [color[0], color[1], color[2], 255].repeat(4);
            let mut frame = gif::Frame::from_rgba(2, 2, &mut pixels);
            frame.delay = 5;
            encoder.write_frame(&frame).unwrap();
        }
    }
    bytes
}

#[test]
fn video_sheet_samples_the_gif_atlas_grid() -> Result<(), String> {
    let atlas = voxy_render::ImageAsset::decode(&gif_clip(), overlay_image_limits())
        .map_err(|error| error.to_string())?;
    let info = atlas.gif().expect("GIF atlas metadata").clone();
    assert_eq!((atlas.width(), atlas.height()), (4, 4));
    assert_eq!((info.frame_count, info.columns, info.rows), (3, 2, 2));
    assert_eq!((info.frame_width, info.frame_height), (2, 2));
    assert_eq!(info.delays_cs, vec![5, 5, 5]);
    assert_eq!(info.average_frames_per_second(), Some(20.0));

    let mut scene = voxy_scene::SceneGraph::new(2);
    let owner = scene
        .spawn(None, voxy_scene::Transform::default())
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiElement {
                origin: [0.0; 2],
                size: [0.5; 2],
                color: [1.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: None,
            },
        )
        .map_err(|error| error.to_string())?;
    scene
        .insert_component(
            owner,
            voxy_gameplay::UiImage {
                texture: "ui/authored".into(),
                ..Default::default()
            },
        )
        .map_err(|error| error.to_string())?;
    let video: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
        "frames_per_second": 20.0,
        "autoplay": true,
        "aspect_ratio": "fit_inside",
        "source_size": [info.frame_width as f32, info.frame_height as f32],
        "sheet": {
            "texture": "ui/clip.gif",
            "columns": info.columns,
            "rows": info.rows,
            "frame_count": info.frame_count,
        }
    }))
    .map_err(|error| error.to_string())?;
    scene
        .insert_component(owner, video)
        .map_err(|error| error.to_string())?;
    let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4)
        .map_err(|error| error.to_string())?;
    video
        .step(&mut scene, 0.05)
        .map_err(|error| error.to_string())?;
    let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
    ui.refresh(&scene, [100.0; 2])
        .map_err(|error| error.to_string())?;
    let snapshot = ui.snapshot().unwrap();
    let image = snapshot.elements[0].image.as_ref().unwrap();
    assert_eq!(image.texture, "ui/clip.gif");
    assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
    assert_eq!(image.source_size, Some([2.0, 2.0]));
    // Sampling the atlas at the centre of the UV-selected cell picks
    // frame 1, which is solid green.
    let x = (((image.uv_min[0] + image.uv_max[0]) * 0.5 * atlas.width() as f32) as u32)
        .min(atlas.width() - 1);
    let y = (((image.uv_min[1] + image.uv_max[1]) * 0.5 * atlas.height() as f32) as u32)
        .min(atlas.height() - 1);
    let offset = ((y * atlas.width() + x) * 4) as usize;
    assert_eq!(&atlas.rgba()[offset..offset + 4], &[0, 255, 0, 255]);
    assert_eq!(
        ui_image_texture_keys(snapshot)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["ui/clip.gif".to_owned()]
    );
    Ok(())
}
