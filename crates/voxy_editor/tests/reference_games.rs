//! The three CC0 reference games load, export, launch from `.voxypkg`, simulate and
//! transition scenes through the editor's `HeadlessGame` host.
use std::path::{Path, PathBuf};
use voxy_editor::{GameHost, HeadlessGame, editor_component_registry, export_project_package};

const GAMES: &[(&str, &str)] = &[
    ("reference-3d-action", "victory.scene.json"),
    ("reference-voxel-destruction", "aftermath.scene.json"),
    ("reference-interactive-scene", "closeup.scene.json"),
];

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn scratch(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "voxy-reference-{name}-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn reference_games_ship_cc0_license_and_valid_project_files() {
    for (name, _) in GAMES {
        let root = example(name);
        let license = std::fs::read_to_string(root.join("LICENSE.md")).unwrap();
        assert!(license.contains("CC0-1.0"), "{name} license");
        assert!(root.join("README.md").is_file(), "{name} readme");
        // Every manifest entry must resolve inside the game folder, so a clean checkout
        // builds the project without a missing source.
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("assets.json")).unwrap())
                .unwrap();
        let entries = manifest["assets"].as_array().unwrap();
        assert!(!entries.is_empty(), "{name} asset manifest");
        for entry in entries {
            let source = entry["source"].as_str().unwrap();
            assert!(
                root.join(source).is_file(),
                "{name}: asset source {source} is missing"
            );
        }
        // Every scene-load button must name a scene that exists in the project.
        for document in scene_documents(&root) {
            for action in ui_actions(&document) {
                let Some(target) = action.strip_prefix("voxy.scene.load:") else {
                    continue;
                };
                assert!(
                    root.join(target).is_file(),
                    "{name}: transition target {target} is missing"
                );
            }
        }
        let registry = editor_component_registry().unwrap();
        let opened = voxy_editor::project::open(&root.join("project.voxy"), &registry).unwrap();
        assert!(!opened.scene.objects.is_empty(), "{name} startup scene");
    }
}

fn scene_documents(root: &Path) -> Vec<serde_json::Value> {
    let mut documents = Vec::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let document: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        if document["objects"].is_array() {
            documents.push(document);
        }
    }
    assert!(
        !documents.is_empty(),
        "{} has no scene documents",
        root.display()
    );
    documents
}

fn ui_actions(document: &serde_json::Value) -> Vec<&str> {
    document["objects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|object| object["components"]["game.ui-element.v1"]["action"].as_str())
        .collect()
}

#[test]
fn reference_games_export_launch_simulate_and_transition_from_packages() {
    for (name, target) in GAMES {
        let dir = scratch(name);
        let package = dir.join("game.voxypkg");
        export_project_package(&example(name).join("project.voxy"), &package).unwrap();
        let host = GameHost::new(editor_component_registry().unwrap());
        let mut game = HeadlessGame::open_package(&package, host).unwrap();
        for _ in 0..30 {
            game.advance(1.0 / 60.0).unwrap();
        }
        assert_eq!(game.fixed_ticks(), 30, "{name} ticks");
        assert!(!game.snapshot().unwrap().objects.is_empty());
        if *name == "reference-3d-action" {
            for _ in 30..120 {
                game.advance(1.0 / 60.0).unwrap();
            }
            let scene = game.snapshot().unwrap();
            let scout = scene
                .objects
                .iter()
                .find(|o| o.id.0 == "arena-scout")
                .unwrap();
            let [x, _, z] = scout.translation;
            assert!((x - 3.).hypot(z - 3.) < 0.1, "scout stopped at ({x}, {z})");
        }
        game.transition_scene(target).unwrap();
        for _ in 0..10 {
            game.advance(1.0 / 60.0).unwrap();
        }
        assert_eq!(game.active_scene_path(), Some(*target), "{name} transition");
        game.stop().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
