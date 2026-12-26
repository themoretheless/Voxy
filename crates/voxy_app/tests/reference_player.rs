//! The editor-free `voxy_player` binary runs every reference game from its project
//! directory and from an in-memory-packed `.voxypkg`, including a UI scene transition.
use std::path::{Path, PathBuf};
use std::process::Command;
use voxy_assets::{PROJECT_LAUNCH_SOURCE, PackageLimits, ResourcePackage, SourcePath};

/// Each reference game and the scene its UI button must load.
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

fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "README.md" || name == "LICENSE.md" {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, out);
        } else {
            let rel = path.strip_prefix(root).unwrap().to_string_lossy();
            out.push(rel.replace('\\', "/"));
        }
    }
}

fn pack(name: &str, output: &Path) {
    pack_project(&example(name), output);
}

fn pack_project(root: &Path, output: &Path) {
    let mut files = Vec::new();
    collect(root, root, &mut files);
    files.push(PROJECT_LAUNCH_SOURCE.to_owned());
    files.sort();
    let paths: Vec<SourcePath> = files
        .iter()
        .map(|f| SourcePath::new(f.clone()).unwrap())
        .collect();
    let limits = PackageLimits {
        max_entries: 256,
        max_payload_bytes: 16 * 1024 * 1024,
        max_document_bytes: 64 * 1024 * 1024,
    };
    let captured = ResourcePackage::capture(&paths, limits, |id, _| {
        if id.0 == PROJECT_LAUNCH_SOURCE {
            Ok(br#"{"version":2,"project":"project.voxy"}"#.to_vec())
        } else {
            std::fs::read(root.join(&id.0)).map_err(|e| e.to_string())
        }
    })
    .unwrap();
    std::fs::write(output, captured.value().to_bytes(limits).unwrap()).unwrap();
}

fn run(target: &Path, ticks: u32, extra: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_voxy_player"))
        .arg(target)
        .args(["--headless", "--ticks"])
        .arg(ticks.to_string())
        .args(extra)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}: {}",
        target.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn portable_bundles_resume_after_relocation_without_sharing_the_quick_slot() {
    let root = std::env::temp_dir().join(format!("voxy-bundles-{}", std::process::id()));
    let cwd = root.join("empty");
    let saves = root.join("user data");
    let game = root.join("game");
    for dir in [&cwd, &saves, &game] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let binary = format!("voxy_player{}", std::env::consts::EXE_SUFFIX);
    std::fs::copy(env!("CARGO_BIN_EXE_voxy_player"), game.join(&binary)).unwrap();
    let launch = |installed: &Path, action: &str, ticks: &str| {
        let output = Command::new(installed.join(&binary))
            .current_dir(&cwd)
            .env("HOME", &saves)
            .env("LOCALAPPDATA", &saves)
            .env("XDG_DATA_HOME", &saves)
            .args(["--headless", "--ticks", ticks, action, "quick"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()["ticks"]
            .as_u64()
            .unwrap()
    };
    let package = game.join("game.vpak");
    pack("reference-3d-action", &package);
    assert_eq!(launch(&game, "--save-slot", "5"), 5);
    pack("reference-interactive-scene", &package);
    assert_eq!(launch(&game, "--save-slot", "7"), 7);
    assert_eq!(launch(&game, "--load-slot", "1"), 8);
    pack("reference-3d-action", &package);
    let moved = root.join("Игра после переноса");
    std::fs::rename(game, &moved).unwrap();
    assert_eq!(launch(&moved, "--load-slot", "2"), 7);
    assert_eq!(std::fs::read_dir(&cwd).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(&moved).unwrap().count(), 2);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn corrupt_declared_font_fails_at_startup_in_a_package_and_directory() {
    let root = std::env::temp_dir().join(format!("voxy-invalid-font-{}", std::process::id()));
    let source = root.join("authoring");
    let original = example("reference-3d-action");
    let mut files = Vec::new();
    collect(&original, &original, &mut files);
    for rel in files {
        let dest = source.join(&rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(original.join(rel), dest).unwrap();
    }
    std::fs::write(source.join("fonts/axis.ttf"), b"broken font").unwrap();
    let package = root.join("game.vpak");
    pack_project(&source, &package);
    for target in [&source, &package] {
        let output = Command::new(env!("CARGO_BIN_EXE_voxy_player"))
            .arg(target)
            .arg("--headless")
            .output()
            .unwrap();
        assert!(!output.status.success());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("UI font interface (fonts/axis.ttf)"),
            "{message}"
        );
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn standalone_player_runs_reference_projects_and_packages() {
    let dir = std::env::temp_dir().join(format!("voxy-player-ref-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, transition) in GAMES {
        let summary = run(&example(name), 30, &["--key", "W"]);
        assert_eq!(summary["ticks"], 30, "{name}");
        assert!(summary["objects"].as_u64().unwrap() > 0, "{name}");
        assert!(summary["audioRms"].as_f64().unwrap() > 0.0, "{name} audio");
        let package = dir.join(format!("{name}.voxypkg"));
        pack(name, &package);
        if *name == "reference-3d-action" {
            for target in [&example(name), &package] {
                assert_eq!(run(target, 1, &[])["completedNpcRoutes"], 0);
                assert_eq!(run(target, 120, &[])["completedNpcRoutes"], 1);
            }
        }
        let packaged = run(&package, 30, &["--click", "60", "30"]);
        assert_eq!(packaged["sceneTransitions"], 1, "{name} UI transition");
        assert_eq!(
            packaged["scene"], *transition,
            "{name} UI transition must load its authored target"
        );
    }
    // A `.voxy` descriptor path and a `.vpak` package extension must resolve like the
    // folder form; the macOS bundle uses `game.vpak`.
    let descriptor = run(
        &example("reference-3d-action").join("project.voxy"),
        10,
        &[],
    );
    assert_eq!(descriptor["name"], "Reference 3D Action Arena");
    assert_eq!(descriptor["ticks"], 10);
    let renamed = dir.join("game.vpak");
    std::fs::copy(dir.join("reference-3d-action.voxypkg"), &renamed).unwrap();
    let pak = run(&renamed, 10, &[]);
    assert_eq!(pak["name"], "Reference 3D Action Arena");
    assert_eq!(pak["ticks"], 10);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--capture` must write a decodable PNG of the requested size, not an empty frame.
/// The offscreen path needs a GPU adapter, so a machine without one reports a skip
/// instead of a failure; the assertion itself is never weakened.
#[test]
fn capture_writes_a_decodable_png_of_the_requested_viewport() {
    if !offscreen_adapter_available() {
        eprintln!("skipping capture test: no GPU adapter available");
        return;
    }
    let dir = std::env::temp_dir().join(format!("voxy-player-capture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("nested/diorama.png");
    let extra = [
        "--capture",
        png.to_str().unwrap(),
        "--width",
        "320",
        "--height",
        "200",
    ];
    let summary = run(&example("reference-interactive-scene"), 30, &extra);
    assert!(summary["captureBlake3"].is_string(), "capture hash");
    let image = image::load_from_memory(&std::fs::read(&png).unwrap()).unwrap();
    assert_eq!((image.width(), image.height()), (320, 200));
    let rgba = image.to_rgba8();
    let first = *rgba.get_pixel(0, 0);
    assert!(
        rgba.pixels().any(|pixel| *pixel != first),
        "capture frame is uniform"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The voxel outpost's breach: an atomic spherical blast against real procedural terrain.
#[test]
fn voxel_outpost_breach_commits_atomic_blast_destruction() {
    use physics_voxel::{DestructionPlan, Explosion, plan_explosion};
    use voxy_world::{BlockStateId, EditSource, Sample, VoxelPos, VoxelView as _};
    let mut scene = voxy_runtime::build_bootstrap_scene(42, 0).unwrap();
    let solid = (-64..64)
        .rev()
        .map(|y| VoxelPos { x: 16, y, z: 16 })
        .find(|&pos| matches!(scene.world.sample(pos), Sample::Loaded(b) if b != BlockStateId::AIR))
        .expect("procedural surface voxel");
    let plan = plan_explosion(
        &scene.world,
        scene.world.registry(),
        EditSource::Simulation,
        Explosion {
            center: solid,
            radius: 2,
            power: 10_000,
            ..Explosion::default()
        },
    )
    .unwrap();
    let DestructionPlan::Transaction(txn) = plan else {
        panic!("breach removed nothing");
    };
    assert!(!txn.writes.is_empty());
    scene.world.commit(txn).unwrap();
    assert_eq!(scene.world.sample(solid), Sample::Loaded(BlockStateId::AIR));
}

#[test]
fn standalone_slot_continues_an_inflight_route_across_processes_and_packaging() {
    let dir = std::env::temp_dir().join(format!("voxy-player-slot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let game = example("reference-3d-action");
    let package = dir.join("game.voxypkg");
    pack("reference-3d-action", &package);
    let intermediate = dir.join("intermediate.save");
    let uninterrupted = dir.join("uninterrupted.save");
    let continued = dir.join("continued.save");
    let full = run(
        &game,
        120,
        &["--key", "W", "--save", uninterrupted.to_str().unwrap()],
    );
    let mid = run(
        &game,
        10,
        &["--key", "W", "--save", intermediate.to_str().unwrap()],
    );
    assert_eq!(mid["completedNpcRoutes"], 0);
    let restored = run(
        &package,
        110,
        &[
            "--load",
            intermediate.to_str().unwrap(),
            "--save",
            continued.to_str().unwrap(),
        ],
    );
    assert_eq!(restored["completedNpcRoutes"], 1);
    assert_eq!(restored, full);
    let payload = |p| {
        let bytes = std::fs::read(p).unwrap();
        serde_json::from_slice::<serde_json::Value>(&bytes[40..]).unwrap()
    };
    assert_eq!(payload(&continued), payload(&uninterrupted));

    let after_transition = dir.join("victory.save");
    let transitioned = run(
        &package,
        30,
        &[
            "--click",
            "60",
            "30",
            "--save",
            after_transition.to_str().unwrap(),
        ],
    );
    let next = run(
        &package,
        10,
        &["--load", after_transition.to_str().unwrap()],
    );
    assert_eq!(transitioned["sceneTransitions"], 1);
    assert_eq!(next["ticks"], 40);
    assert_eq!(next["scene"], transitioned["scene"]);
    assert_eq!(next["sceneTransitions"], 1);
    assert!(next["audioRms"].as_f64().unwrap() > 0.0);

    let invalid = dir.join("damaged.save");
    let mut bytes = std::fs::read(&intermediate).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(&invalid, bytes).unwrap();
    let original = std::fs::read(&continued).unwrap();
    for (target, slot) in [
        (&package, &invalid),
        (&example("reference-interactive-scene"), &intermediate),
    ] {
        let status = Command::new(env!("CARGO_BIN_EXE_voxy_player"))
            .arg(target)
            .arg("--headless")
            .arg("--load")
            .arg(slot)
            .arg("--save")
            .arg(&continued)
            .output()
            .unwrap()
            .status;
        assert!(!status.success());
        assert_eq!(std::fs::read(&continued).unwrap(), original);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn packaged_voxel_and_interactive_slots_resume_without_source_files() {
    let dir = std::env::temp_dir().join(format!("voxy-packaged-slots-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["reference-voxel-destruction", "reference-interactive-scene"] {
        let package = dir.join(format!("{name}.voxypkg"));
        let source = dir.join("temporary-authoring-project");
        let original = example(name);
        let mut files = Vec::new();
        collect(&original, &original, &mut files);
        for rel in files {
            let dest = source.join(&rel);
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            std::fs::copy(original.join(rel), dest).unwrap();
        }
        pack_project(&source, &package);
        std::fs::remove_dir_all(&source).unwrap();
        let run_package = |ticks: &str, slot: &str, load: Option<&str>| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_voxy_player"));
            command.current_dir(&dir).arg(&package).args([
                "--headless",
                "--ticks",
                ticks,
                "--save",
                slot,
            ]);
            if let Some(load) = load {
                command.args(["--load", load]);
            } else {
                command.args(["--key", "W"]);
            }
            let output = command.output().unwrap();
            assert!(
                output.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        run_package("30", "full.slot", None);
        run_package("10", "intermediate.slot", None);
        run_package("20", "continued.slot", Some("intermediate.slot"));
        assert_eq!(
            std::fs::read(dir.join("full.slot")).unwrap(),
            std::fs::read(dir.join("continued.slot")).unwrap(),
            "{name}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn offscreen_adapter_available() -> bool {
    let instance = voxy_render::GraphicsOptions::default().create_instance();
    pollster::block_on(instance.request_adapter(&Default::default())).is_ok()
}
