//! GPU tests of textured decals in the native player.
use crate::loader::LoadedPlayerProject;
use std::sync::Arc;

fn present(textures: &voxy_presentation::TextureCache, key: &str) -> bool {
    matches!(
        textures.entries()[key].state,
        voxy_presentation::SourceState::Present(_)
    )
}

fn classify(r: u8, g: u8, b: u8) -> &'static str {
    let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
    if r >= 100.0 && r >= 1.5 * g && r >= 1.5 * b {
        "red"
    } else if g >= 100.0 && g >= 1.5 * r && g >= 1.5 * b {
        "green"
    } else if b >= 100.0 && b >= 1.4 * r && b >= 1.25 * g {
        "blue"
    } else if r >= 100.0 && g >= 100.0 && b < 90.0 {
        "yellow"
    } else if r >= 100.0 && b >= 100.0 && g < 90.0 {
        "magenta"
    } else {
        "other"
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "builds a temp project and checks uploaded, fallback, textured and reloaded GPU decals"
)]
#[ignore = "requires a real GPU adapter"]
fn offscreen_textured_decals_and_fallbacks_render_pixels() -> Result<(), String> {
    let root = std::env::temp_dir().join(format!(
        "voxy-native-decals-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("textures")).map_err(|error| error.to_string())?;
    std::fs::write(
        root.join("textures/burn.png"),
        include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
        ),
    )
    .map_err(|error| error.to_string())?;
    std::fs::write(
        root.join("textures/soot.png"),
        include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
        ),
    )
    .map_err(|error| error.to_string())?;
    std::fs::write(root.join("textures/broken.png"), b"not a png")
        .map_err(|error| error.to_string())?;
    // 4097 px exceeds the 4096 px image limit -> white fallback.
    std::fs::write(
        root.join("textures/oversized.png"),
        include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/browser-decals-exit-project/textures/oversized.png"
        ),
    )
    .map_err(|error| error.to_string())?;
    std::fs::write(
        root.join("assets.json"),
        br#"{"version":1,"assets":[{"asset":"decal-burn","source":"textures/burn.png"},{"asset":"decal-soot","source":"textures/soot.png"},{"asset":"decal-broken","source":"textures/broken.png"},{"asset":"decal-oversized","source":"textures/oversized.png"},{"asset":"decal-missing-file","source":"textures/missing-file.png"}]}"#,
    )
    .map_err(|error| error.to_string())?;
    std::fs::write(
        root.join("project.voxy"),
        br#"{"version":1,"name":"Native Decals","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
    )
    .map_err(|error| error.to_string())?;
    let decal = |id: &str, x: f32, y: f32, color: [f32; 4], texture: Option<&str>| {
        let mut component = serde_json::json!({
            "size": [1.4, 1.4],
            "color": color,
            "fade": true,
        });
        if let Some(texture) = texture {
            component["texture"] = serde_json::json!(texture);
        }
        serde_json::json!({
            "id": id,
            "parent": null,
            "name": id,
            "active": true,
            "translation": [x, y, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {"game.decal-3d.v1": component},
        })
    };
    let scene = serde_json::json!({
        "version": 1,
        "objects": [
            {
                "id": "camera", "parent": null, "name": "Camera", "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                "components": {"editor.camera.v1": {
                    "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                    "distance": 4.5, "yaw": 0.0, "pitch": 0.0
                }}
            },
            decal("burn", -1.5, 0.8, [1.0, 1.0, 1.0, 1.0], Some("decal-burn")),
            decal("soot", 0.0, 0.8, [1.0, 1.0, 1.0, 1.0], Some("decal-soot")),
            decal("untextured", 1.5, 0.8, [1.0, 1.0, 0.0, 1.0], None),
            decal("missing", -1.5, -0.8, [0.2, 0.4, 1.0, 1.0], Some("decal-missing")),
            decal("broken", 1.5, -0.8, [0.2, 1.0, 0.2, 1.0], Some("decal-broken")),
            decal("oversized", 0.0, 2.45, [0.2, 1.0, 0.2, 1.0], Some("decal-oversized")),
            decal("missing-file", 0.0, -2.45, [0.2, 0.4, 1.0, 1.0], Some("decal-missing-file")),
        ]
    });
    std::fs::write(
        root.join("main.scene.json"),
        serde_json::to_vec(&scene).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let registry = crate::loader::build_player_registry()?;
    let project = LoadedPlayerProject::open(&root, &registry)?;
    let mut runtime = crate::runtime::StandaloneRuntime::start(registry, project, false)?;
    let mut target = crate::render::OffscreenRenderer::create_for_test(&mut runtime, [960, 540])?;
    target.submit(&mut runtime, false)?;
    let (first_burn, first_soot, unchanged) = {
        let gfx = target.graphics();
        for key in ["decal-burn", "decal-soot"] {
            assert!(
                gfx.decal_textures.entries()[key].texture.is_some(),
                "missing uploaded decal texture {key}"
            );
            assert_eq!(gfx.decal_textures.entries()[key].bytes, 340);
        }
        assert!(
            gfx.decal_textures.entries()["decal-broken"]
                .texture
                .is_none()
        );
        assert_eq!(gfx.decal_textures.entries()["decal-broken"].bytes, 0);
        assert!(present(&gfx.decal_textures, "decal-burn"));
        assert!(present(&gfx.decal_textures, "decal-broken"));
        for key in ["decal-oversized", "decal-missing-file"] {
            assert!(
                gfx.decal_textures.entries()[key].texture.is_none(),
                "fallback entry {key} should not upload"
            );
            assert_eq!(gfx.decal_textures.entries()[key].bytes, 0);
        }
        assert!(present(&gfx.decal_textures, "decal-oversized"));
        assert!(!present(&gfx.decal_textures, "decal-missing-file"));
        assert!(!gfx.decal_textures.entries().contains_key("decal-missing"));
        (
            Arc::clone(
                gfx.decal_textures.entries()["decal-burn"]
                    .texture
                    .as_ref()
                    .unwrap(),
            ),
            Arc::clone(
                gfx.decal_textures.entries()["decal-soot"]
                    .texture
                    .as_ref()
                    .unwrap(),
            ),
            gfx.decal_textures.reads(),
        )
    };
    let png = target.png()?;
    // An unchanged frame reuses every cached texture without hashing/reading.
    target.submit(&mut runtime, false)?;
    {
        let gfx = target.graphics();
        assert_eq!(gfx.decal_textures.reads(), unchanged);
        assert!(Arc::ptr_eq(
            &first_burn,
            gfx.decal_textures.entries()["decal-burn"]
                .texture
                .as_ref()
                .unwrap()
        ));
        assert!(Arc::ptr_eq(
            &first_soot,
            gfx.decal_textures.entries()["decal-soot"]
                .texture
                .as_ref()
                .unwrap()
        ));
    }
    // Editing a referenced texture asset reloads its GPU handle on the next frame.
    std::fs::write(
        root.join("textures/soot.png"),
        include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
        ),
    )
    .map_err(|error| error.to_string())?;
    let before_reload = {
        let gfx = target.graphics();
        gfx.decal_textures.reads()
    };
    target.submit(&mut runtime, false)?;
    {
        let gfx = target.graphics();
        assert_eq!(gfx.decal_textures.reads(), before_reload + 1);
        let reloaded = gfx.decal_textures.entries()["decal-soot"]
            .texture
            .as_ref()
            .unwrap();
        assert!(!Arc::ptr_eq(&first_soot, reloaded));
        assert!(Arc::ptr_eq(
            &first_burn,
            gfx.decal_textures.entries()["decal-burn"]
                .texture
                .as_ref()
                .unwrap()
        ));
    }
    let image = voxy_render::ImageAsset::decode(
        &png,
        voxy_render::ImageLimits {
            source_bytes: 16 * 1024 * 1024,
            dimension: 4096,
            pixel_bytes: 64 * 1024 * 1024,
        },
    )
    .map_err(|error| error.to_string())?;
    let width = f32::from(u16::try_from(image.width()).map_err(|_| "width")?);
    let height = f32::from(u16::try_from(image.height()).map_err(|_| "height")?);
    let half_h = 4.5 * 30_f32.to_radians().tan();
    let half_w = half_h * width / height;
    let count = |cx: f32, cy: f32, class: &str| -> usize {
        let px = |x: f32| (((x / half_w) * 0.5 + 0.5) * width) as i32;
        let py = |y: f32| ((0.5 - (y / half_h) * 0.5) * height) as i32;
        let (x0, x1) = (px(cx - 0.45), px(cx + 0.45));
        let (y0, y1) = (py(cy + 0.45), py(cy - 0.45));
        let mut total = 0;
        for y in y0.max(0)..y1.min(image.height() as i32) {
            for x in x0.max(0)..x1.min(image.width() as i32) {
                let offset = ((y as u32 * image.width() + x as u32) * 4) as usize;
                let rgba = &image.rgba()[offset..offset + 4];
                if classify(rgba[0], rgba[1], rgba[2]) == class {
                    total += 1;
                }
            }
        }
        total
    };
    assert!(count(-1.5, 0.8, "red") > 100);
    assert!(count(-1.5, 0.8, "green") > 100);
    assert!(count(-1.5, 0.8, "blue") > 100);
    assert!(count(-1.5, 0.8, "yellow") > 100);
    assert!(count(0.0, 0.8, "magenta") > 1000);
    assert!(count(1.5, 0.8, "yellow") > 1000);
    assert!(count(-1.5, -0.8, "blue") > 1000);
    assert!(count(1.5, -0.8, "green") > 1000);
    // Two 8x8 textures cost 340 mip-chain bytes each; a reduced budget
    // rejects the cross-texture total before replacing entries.
    target.graphics_mut().decal_textures.set_byte_budget(600);
    assert_eq!(
        target.submit(&mut runtime, false).unwrap_err(),
        "decal texture byte budget exceeded"
    );
    {
        let gfx = target.graphics();
        assert!(gfx.decal_textures.entries()["decal-burn"].texture.is_some());
        assert!(gfx.decal_textures.entries()["decal-soot"].texture.is_some());
    }
    // Changing a runtime decal's texture key evicts the unreferenced entry.
    target
        .graphics_mut()
        .decal_textures
        .set_byte_budget(voxy_gameplay::MAX_DECAL_TEXTURE_PIXEL_BYTES);
    let burn_owner = runtime
        .project
        .loaded
        .resolve(&voxy_scene::ObjectId("burn".into()))
        .ok_or("missing burn decal owner")?;
    runtime
        .project
        .loaded
        .graph
        .insert_component(
            burn_owner,
            voxy_gameplay::Decal3D {
                texture: None,
                size: [1.4, 1.4],
                color: [1.0; 4],
                lifetime: None,
                fade: true,
            },
        )
        .map_err(|error| error.to_string())?;
    target.submit(&mut runtime, false)?;
    let before_missing_file = {
        let gfx = target.graphics();
        assert!(!gfx.decal_textures.entries().contains_key("decal-burn"));
        for key in [
            "decal-soot",
            "decal-broken",
            "decal-oversized",
            "decal-missing-file",
        ] {
            assert!(
                gfx.decal_textures.entries().contains_key(key),
                "missing entry {key}"
            );
        }
        assert!(gfx.decal_textures.entries()["decal-soot"].texture.is_some());
        gfx.decal_textures.reads()
    };
    // A previously missing mapped file appears: one stat change reloads it,
    // while unchanged oversized/invalid fallbacks are not retried.
    std::fs::write(
        root.join("textures/missing-file.png"),
        include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/trigger.png"
        ),
    )
    .map_err(|error| error.to_string())?;
    target.submit(&mut runtime, false)?;
    {
        let gfx = target.graphics();
        assert_eq!(gfx.decal_textures.reads(), before_missing_file + 1);
        let entry = &gfx.decal_textures.entries()["decal-missing-file"];
        assert!(entry.texture.is_some());
        assert_eq!(entry.bytes, 340);
        assert!(present(&gfx.decal_textures, "decal-missing-file"));
    }
    std::fs::remove_dir_all(&root).ok();
    Ok(())
}

/// A renderer that kept its decals must show what a new one shows.
#[test]
#[ignore = "requires a real GPU adapter"]
fn kept_decals_match_a_fresh_renderer_after_every_change() -> Result<(), String> {
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/engine-status-2026-12-12/vmodel/decals/project");
    let registry = crate::loader::build_player_registry()?;
    let project = LoadedPlayerProject::open(&root, &registry)?;
    let mut runtime = crate::runtime::StandaloneRuntime::start(registry, project, false)?;
    let owner = |runtime: &crate::runtime::StandaloneRuntime, id: &str| {
        let id = voxy_scene::ObjectId(id.into());
        runtime.project.loaded.resolve(&id).unwrap()
    };
    let (burn, soot) = (owner(&runtime, "burn"), owner(&runtime, "soot"));
    let size = [480, 270];
    let mut kept = crate::render::OffscreenRenderer::create_for_test(&mut runtime, size)?;
    let mut shown = Vec::new();
    for change in ["none", "overlap", "camera", "fade", "remove"] {
        let graph = &mut runtime.project.loaded.graph;
        match change {
            "overlap" => {
                let mut place = graph.local(burn).map_err(|e| text(&e))?;
                place.translation += glam::Vec3::new(0.8, 0.4, 0.5);
                graph.set_local(soot, place).map_err(|e| text(&e))?;
            }
            "camera" => {
                // Decals have two sides, so the ones behind now cover the others.
                runtime.orbit_camera(std::f32::consts::PI, 0.0);
            }
            "fade" => {
                let decal = graph.component_mut::<voxy_gameplay::Decal3D>(soot);
                decal.map_err(|e| text(&e))?.unwrap().color[3] = 0.4;
            }
            "remove" => {
                graph.set_active(soot, false).map_err(|e| text(&e))?;
                runtime.decals.sync(graph).map_err(|e| text(&e))?;
            }
            _ => {}
        }
        kept.submit(&mut runtime, false)?;
        kept.submit(&mut runtime, false)?;
        let mut fresh = crate::render::OffscreenRenderer::create_for_test(&mut runtime, size)?;
        fresh.submit(&mut runtime, false)?;
        let png = kept.png()?;
        assert!(png == fresh.png()?, "{change}");
        assert!(!shown.contains(&png), "{change} must change the picture");
        shown.push(png);
    }
    Ok(())
}
