//! Editor preview/Play and package-validation parity for `editor.model-part.v1`
//! with certified static `.vmodel` LOD.
use std::path::{Path, PathBuf};
use voxy_editor::model_lod_certify::{CertifyLodOptions, certify_lod};
use voxy_editor::{GameHost, HeadlessGame, editor_component_registry, export_project_package};

const MAX_PART: u32 = u32::MAX;

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "voxy-model-parts-{name}-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn object(
    id: &str,
    parent: Option<&str>,
    translation: [f64; 3],
    components: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "parent": parent,
        "name": id,
        "active": true,
        "translation": translation,
        "rotation": [0, 0, 0, 1],
        "scale": [1, 1, 1],
        "components": components,
    })
}

fn scene(objects: Vec<serde_json::Value>) -> String {
    let mut all = objects;
    all.push(object(
        "camera",
        None,
        [0., 0., 0.],
        serde_json::json!({"editor.camera.v1": {
            "legacy": false, "perspective": true, "target": [0., 0., 0.],
            "distance": 8.0, "yaw": 0.0, "pitch": 0.0,
        }}),
    ));
    all.push(object(
        "sun",
        None,
        [0., 0., 0.],
        serde_json::json!({"editor.light.v1": {"direction": [-0.5, 0.85, 0.66], "intensity": 1.18}}),
    ));
    serde_json::json!({"version": 1, "objects": all}).to_string()
}

fn write_part_scene(root: &Path, part: u32, raw_part: Option<u32>) {
    let mut objects = vec![
        object(
            "whole",
            None,
            [0., 2., 0.],
            serde_json::json!({"editor.model.v1": "mesh"}),
        ),
        object(
            "part",
            None,
            [-2., 0., 0.],
            serde_json::json!({
                "editor.model.v1": "mesh",
                "editor.model-part.v1": {"node": part},
            }),
        ),
        object(
            "root-container",
            None,
            [0., 0., 0.],
            serde_json::json!({
                "editor.model.v1": "mesh",
                "editor.model-part.v1": {"node": 0},
            }),
        ),
        object(
            "container",
            None,
            [0., -2., 0.],
            serde_json::json!({
                "editor.model.v1": "mesh",
                "editor.model-part.v1": {"node": MAX_PART},
            }),
        ),
        object(
            "container-part",
            Some("container"),
            [1., 0., 0.],
            serde_json::json!({
                "editor.model.v1": "mesh",
                "editor.model-part.v1": {"node": 2},
            }),
        ),
    ];
    if let Some(raw_part) = raw_part {
        objects.push(object(
            "raw-part",
            None,
            [2., 0., 0.],
            serde_json::json!({
                "editor.model.v1": "raw",
                "editor.model-part.v1": {"node": raw_part},
            }),
        ));
    }
    std::fs::write(root.join("main.scene.json"), scene(objects)).unwrap();
}

/// Builds a static multi-node `.vmodel` project: `assembly.glb` has node 0
/// (root, no mesh), node 1 and node 2 (mesh nodes).
fn valid_project(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    let glb = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scene3d/assembly.glb");
    std::fs::copy(&glb, root.join("base.glb")).unwrap();
    let bytes = std::fs::read(root.join("base.glb")).unwrap();
    let imported = voxy_model::import_project_gltf::<Box<dyn std::error::Error>>(&bytes, |_| {
        Err("embedded fixture must not read URIs".into())
    })
    .unwrap();
    let voxy_model::ImportedGltf::Static { mesh, .. } = imported else {
        panic!("assembly.glb must be static");
    };
    let coarse = root.join("coarse.indices");
    std::fs::write(
        &coarse,
        mesh.indices()
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(" "),
    )
    .unwrap();
    let report = certify_lod(
        &root.join("base.glb"),
        &coarse,
        &CertifyLodOptions::default(),
    )
    .unwrap();
    std::fs::write(root.join("proof.lod"), &report.archive).unwrap();
    std::fs::write(
        root.join("model.vmodel"),
        br#"{"version":1,"base":"base.glb","certificate":"proof.lod"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets.json"),
        br#"{"version":1,"assets":[{"asset":"mesh","source":"model.vmodel"},{"asset":"raw","source":"base.glb"}]}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("project.voxy"),
        br#"{"version":1,"name":"Model Parts","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
    )
    .unwrap();
    write_part_scene(root, 1, Some(2));
}

fn host() -> GameHost {
    GameHost::new(editor_component_registry().unwrap())
}

#[test]
fn valid_parts_package_plays_and_restores_with_certified_lod()
-> Result<(), Box<dyn std::error::Error>> {
    let root = temp_dir("valid");
    valid_project(&root);
    let output = root.parent().unwrap().join(format!(
        "voxy-model-parts-valid-{}.vpak",
        std::process::id()
    ));
    export_project_package(&root, &output)?;
    let bytes = std::fs::read(&output)?;
    let package =
        voxy_assets::ResourcePackage::from_bytes(&bytes, voxy_assets::PROJECT_PACKAGE_LIMITS)?;
    let paths: std::collections::BTreeSet<_> = package.paths().collect();
    for required in ["base.glb", "proof.lod", "model.vmodel", "main.scene.json"] {
        assert!(
            paths.contains(required),
            "package missing {required}: {paths:?}"
        );
    }
    // Editor Play accepts whole + part + expanded-hierarchy container owners.
    let mut play = HeadlessGame::play_project(&root, host())?;
    for _ in 0..4 {
        play.advance(1. / 60.)?;
    }
    assert!(play.fixed_ticks() >= 4);
    let snapshot = play.snapshot()?;
    let parts: Vec<_> = snapshot
        .objects
        .iter()
        .filter_map(|object| {
            object
                .components
                .get("editor.model-part.v1")
                .map(|value| (object.id.0.as_str(), value["node"].as_u64().unwrap()))
        })
        .collect();
    assert!(parts.contains(&("part", 1)));
    assert!(parts.contains(&("root-container", 0)));
    assert!(parts.contains(&("container", u64::from(MAX_PART))));
    assert!(parts.contains(&("container-part", 2)));
    assert!(parts.contains(&("raw-part", 2)));
    play.stop()?;
    // The same packaged project opens without access to source files.
    let mut packaged = HeadlessGame::open_package(&output, host())?;
    packaged.advance(1. / 60.)?;
    assert!(packaged.fixed_ticks() >= 1);
    packaged.stop()?;
    std::fs::remove_file(&output).ok();
    std::fs::remove_dir_all(&root).ok();
    Ok(())
}

#[test]
fn invalid_parts_are_rejected_at_package_validation() -> Result<(), Box<dyn std::error::Error>> {
    let root = temp_dir("invalid");
    let output = root.parent().unwrap().join(format!(
        "voxy-model-parts-invalid-{}.vpak",
        std::process::id()
    ));
    for (label, part, raw_part, expected) in [
        ("out-of-range", 99, None, "invalid imported model part 99"),
        (
            "raw-out-of-range",
            1,
            Some(99),
            "invalid imported model part 99",
        ),
    ] {
        valid_project(&root);
        write_part_scene(&root, part, raw_part);
        let error = export_project_package(&root, &output)
            .expect_err("invalid model part must fail package validation");
        assert!(
            error.to_string().contains(expected),
            "{label}: expected {expected:?}, got {error}"
        );
        assert!(
            !output.exists(),
            "{label}: rejected package must not be written"
        );
        std::fs::remove_dir_all(&root).ok();
    }
    std::fs::remove_file(&output).ok();
    Ok(())
}

#[test]
fn animated_vmodel_and_obj_parts_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let docs =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/engine-status-2026-12-12/vmodel");
    let output = std::env::temp_dir().join(format!(
        "voxy-model-parts-reject-{}.vpak",
        std::process::id()
    ));
    // Skinned `.vmodel` base: concrete part selections require a static model.
    let skinned = temp_dir("skinned");
    for name in [
        "base.glb",
        "proof.lod",
        "model.vmodel",
        "assets.json",
        "project.voxy",
    ] {
        std::fs::copy(docs.join("skinned/project").join(name), skinned.join(name))?;
    }
    write_part_scene(&skinned, 0, None);
    let error = export_project_package(&skinned, &output)
        .expect_err("animated model part must fail package validation");
    assert!(
        error.to_string().contains("requires a static model"),
        "{error}"
    );
    assert!(!output.exists());
    std::fs::remove_dir_all(&skinned).ok();

    // Static OBJ `.vmodel` base has no glTF node hierarchy.
    let obj = temp_dir("obj");
    for name in [
        "base.obj",
        "proof.lod",
        "model.vmodel",
        "assets.json",
        "project.voxy",
    ] {
        std::fs::copy(docs.join("project").join(name), obj.join(name))?;
    }
    write_part_scene(&obj, 0, None);
    let error = export_project_package(&obj, &output)
        .expect_err("OBJ model part must fail package validation");
    assert!(
        error.to_string().contains("invalid imported model part"),
        "{error}"
    );
    assert!(!output.exists());
    std::fs::remove_dir_all(&obj).ok();
    Ok(())
}

#[test]
fn textured_and_per_part_lod_fixtures_export_and_play() -> Result<(), Box<dyn std::error::Error>> {
    let docs =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/engine-status-2026-12-12/vmodel");
    for (label, project, required) in [
        (
            "textured",
            "textured/project",
            vec![
                "base.glb",
                "base.obj",
                "tex.png",
                "model.vmodel",
                "obj.vmodel",
                "proof.lod",
                "obj.lod",
                "main.scene.json",
            ],
        ),
        (
            "parts-lod",
            "parts-lod/project",
            vec![
                "base.glb",
                "model.vmodel",
                "proof.lod",
                "left.lod",
                "right.lod",
                "main.scene.json",
            ],
        ),
    ] {
        let root = docs.join(project);
        let output = temp_dir(label).join("fixture.vpak");
        export_project_package(&root, &output)?;
        let bytes = std::fs::read(&output)?;
        let package =
            voxy_assets::ResourcePackage::from_bytes(&bytes, voxy_assets::PROJECT_PACKAGE_LIMITS)?;
        let paths: std::collections::BTreeSet<_> = package.paths().collect();
        for path in required {
            assert!(
                paths.contains(path),
                "{label}: package missing {path}: {paths:?}"
            );
        }
        // Editor Play opens the exported package and advances.
        let mut play = HeadlessGame::play_project(&root, host())?;
        for _ in 0..4 {
            play.advance(1. / 60.)?;
        }
        assert!(play.fixed_ticks() >= 4);
        play.stop()?;
        let mut packaged = HeadlessGame::open_package(&output, host())?;
        packaged.advance(1. / 60.)?;
        assert!(packaged.fixed_ticks() >= 1);
        packaged.stop()?;
    }
    Ok(())
}
