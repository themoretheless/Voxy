//! Standalone native authoring entry point.
use voxy_editor::{ModelSource, ViewportMode, run_model_viewport_with_scene};
#[cfg(target_os = "macos")]
mod project_picker;
mod replay_cli;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Windows reserves only 1 MiB of stack for the main thread by default, which
    // debug package/scene loading can overflow before window creation. Run the
    // entry point logic on a worker thread with an explicit stack budget.
    let worker = std::thread::Builder::new()
        .name("voxy-editor-main".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(|| run_main().map_err(|error| error.to_string()))?;
    worker
        .join()
        .map_err(|_| "voxy_editor main worker thread panicked")?
        .map_err(Into::into)
}

#[cfg(not(windows))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_main()
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn run_main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments: Vec<_> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => {
            if let Some(package) = embedded_game_package()? {
                return voxy_editor::run_packaged_game(&package, ViewportMode::Game);
            }
            #[cfg(feature = "project-browser")]
            return voxy_editor::run_project_browser(None);
            #[cfg(all(target_os = "macos", not(feature = "project-browser")))]
            return native_picker();
        }
        #[cfg(feature = "project-browser")]
        [flag, options @ ..] if flag == "--rust-game" => {
            let (path, capture) = match options {
                [] => (None, None),
                [path] => (Some(path), None),
                [key, file] if key == "--capture" => (None, Some(file.into())),
                [path, key, file] if key == "--capture" => (Some(path), Some(file.into())),
                _ => return Err("expected --rust-game [PROJECT] [--capture IMAGE.png]".into()),
            };
            return voxy_editor::run_rust_game_workspace(path.map(std::path::Path::new), capture);
        }
        #[cfg(feature = "project-browser")]
        [flag, project, options @ ..] if flag == "--animation-graph" => {
            let (mut file, mut preview, mut capture) = (None, None, None);
            for pair in options.chunks(2) {
                match pair {
                    [key, value] if key == "--capture" && capture.is_none() => {
                        capture = Some(value.into());
                    }
                    [key, value] if key == "--preview" && preview.is_none() => {
                        preview = Some(value.as_str());
                    }
                    [key, value] if key == "--machine" && file.is_none() => {
                        file = Some(value.as_str());
                    }
                    _ => return Err(
                        "expected [--machine FILE.json] [--preview MODEL_ID] [--capture IMAGE.png]"
                            .into(),
                    ),
                }
            }
            return voxy_editor::run_animation_graph(
                std::path::Path::new(project),
                file,
                preview,
                capture,
            );
        }
        #[cfg(feature = "project-browser")]
        [flag] if flag == "--projects" => return voxy_editor::run_project_browser(None),
        #[cfg(feature = "project-browser")]
        [flag, capture, path] if flag == "--projects" && capture == "--capture" => {
            return voxy_editor::run_project_browser(Some(path.into()));
        }
        #[cfg(target_os = "macos")]
        [flag] if flag == "--native-picker" => return native_picker(),
        #[cfg(feature = "project-browser")]
        [flag, path, name, arg, id] if flag == "--create-project" && arg == "--template" => {
            let template = voxy_editor::project::Template::ALL
                .into_iter()
                .find(|t| t.id() == id)
                .ok_or("expected sky-relay, river-run or atelier")?;
            let file = template.create(std::path::Path::new(path), name)?;
            println!("Created {}", file.display());
            return Ok(());
        }
        [flag]
            if matches!(
                flag.as_str(),
                "--embedded-game-check" | "--embedded-game-native-smoke"
            ) =>
        {
            let package = embedded_game_package()?
                .ok_or("embedded game requires a Voxy game distribution")?;
            let mode = if flag == "--embedded-game-check" {
                ViewportMode::GameCheck
            } else {
                ViewportMode::GameSmoke
            };
            return voxy_editor::run_packaged_game(&package, mode);
        }
        [flag] if flag == "--help" || flag == "-h" => {
            #[cfg(feature = "project-browser")]
            println!(
                "Desktop projects\n  --projects [--capture IMAGE.png]\n  --rust-game [PROJECT] [--capture IMAGE.png]\n  --animation-graph PROJECT [--machine FILE.json] [--preview MODEL_ID] [--capture IMAGE.png]\n  --create-project DIRECTORY NAME --template sky-relay|river-run|atelier"
            );
            #[cfg(target_os = "macos")]
            println!("  --native-picker");
            println!(
                "Voxy editor\n\
                 Headless project commands:\n\
                   --create-project DIRECTORY NAME\n\
                   --validate-project PROJECT\n\
                   --rename-project PROJECT NAME\n\
                   --build-project PROJECT OUTPUT\n\
                   --certify-lod BASE COARSE OUTPUT [--kind static|skinned|morph] [--search indexed|subdivided] [--depth N] [--triangle-budget N] [--weight-bound F[,F...]] [--limits key=value,...]\n\
                   --bundle-package GAME.vpak NEW_DIRECTORY (NEW_GAME.app on macOS)\n\
                   --project PROJECT --replay FILE.json [--load SLOT] [--save NEW_SLOT] [--frame-report REPORT.json [--msaa4] [--frame-png NEW.png]]\n\
                   --package PACKAGE --replay FILE.json [--load SLOT] [--save NEW_SLOT] [--frame-report REPORT.json [--msaa4] [--frame-png NEW.png]]\n\
                   --project PROJECT --import-slot SLOT NEW.voxyedr\n\
                   --project PROJECT --export-slot SNAPSHOT.voxyedr NEW_SLOT\n\
                   --package PACKAGE --export-slot SNAPSHOT.voxyedr NEW_SLOT\n\
                   --project PROJECT --game-check\n\
                   --package PACKAGE --game-check\n\
                 Native editor/game commands (open windows):\n\
                   --project PROJECT [--game | --prefab-smoke]\n\
                   MODEL.obj|MODEL.gltf|MODEL.glb [--scene SCENE]\n\
                   --manifest MANIFEST ASSET [--scene SCENE]"
            );
            return Ok(());
        }
        [kind, path, operation, input, output]
            if (kind == "--project" && operation == "--import-slot")
                || (matches!(kind.as_str(), "--project" | "--package")
                    && operation == "--export-slot") =>
        {
            return replay_cli::convert(kind, path, operation, input, output);
        }
        [kind, path, flag, trace, options @ ..]
            if matches!(kind.as_str(), "--project" | "--package") && flag == "--replay" =>
        {
            return replay_cli::run(kind, path, trace, options);
        }
        [command, path, name] if command == "--rename-project" => {
            let registry = voxy_editor::editor_component_registry()?;
            let mut project = voxy_editor::project::open(std::path::Path::new(path), &registry)?;
            let mut descriptor = project.descriptor.clone();
            descriptor.name.clone_from(name);
            project.save_descriptor(&descriptor, &registry)?;
            println!("Saved project {:?}", project.descriptor.name);
            return Ok(());
        }
        [command, directory, name] if command == "--create-project" => {
            let path = voxy_editor::project::create(std::path::Path::new(directory), name)?;
            println!("Created {}", path.display());
            return Ok(());
        }
        [command, path, output] if command == "--bundle-package" => {
            let binary = voxy_editor::bundle_package(
                std::path::Path::new(path),
                std::path::Path::new(output),
            )?;
            println!("Created {}", binary.display());
            return Ok(());
        }
        [command, path, output] if command == "--build-project" => {
            return voxy_editor::export_project_package(
                std::path::Path::new(path),
                std::path::Path::new(output),
            );
        }
        [command, options @ ..] if command == "--certify-lod" => {
            voxy_editor::model_lod_certify::run_cli(options).map_err(std::io::Error::other)?;
            return Ok(());
        }
        [command, path] if command == "--game-package" => {
            return voxy_editor::run_packaged_game(std::path::Path::new(path), ViewportMode::Game);
        }
        [command, path, mode] if matches!(command.as_str(), "--package" | "--game-package") => {
            let mode = match mode.as_str() {
                "--game" => ViewportMode::Game,
                "--game-check" => ViewportMode::GameCheck,
                "--game-native-smoke" => ViewportMode::GameSmoke,
                _ => return Err("package requires a game mode".into()),
            };
            return voxy_editor::run_packaged_game(std::path::Path::new(path), mode);
        }
        [command, path] if command == "--project" => {
            return open_project(std::path::Path::new(path), ViewportMode::Interactive);
        }
        [command, path, mode] if command == "--project" => {
            let mode = match mode.as_str() {
                "--game" => ViewportMode::Game,
                "--game-check" => ViewportMode::GameCheck,
                "--game-native-smoke" => ViewportMode::GameSmoke,
                "--prefab-smoke" => ViewportMode::PrefabSmoke,
                _ => return Err("unknown project mode".into()),
            };
            if mode == ViewportMode::PrefabSmoke {
                return open_project(std::path::Path::new(path), mode);
            }
            return voxy_editor::run_project(std::path::Path::new(path), mode);
        }
        [command, path] if command == "--validate-project" => {
            let registry = voxy_editor::editor_component_registry()?;
            let project = voxy_editor::project::open(std::path::Path::new(path), &registry)?;
            let loaded = project.scene.load(&registry, 4096)?;
            project.validate_model_graphs(&loaded.graph)?;
            println!(
                "Validated project {:?}: {} scene objects",
                project.descriptor.name,
                project.scene.objects.len()
            );
            return Ok(());
        }
        _ => {}
    }
    let scene = if let Some(index) = arguments.iter().position(|arg| arg == "--scene") {
        arguments.remove(index);
        if index >= arguments.len() {
            return Err("--scene requires a path".into());
        }
        Some(std::path::PathBuf::from(arguments.remove(index)))
    } else {
        None
    };
    let export_game = if let Some(index) = arguments.iter().position(|arg| arg == "--export-game") {
        arguments.remove(index);
        if index >= arguments.len() {
            return Err("--export-game requires an output path".into());
        }
        Some(std::path::PathBuf::from(arguments.remove(index)))
    } else {
        None
    };
    let mode = if let Some(index) = arguments
        .iter()
        .position(|arg| arg == "--game-native-smoke")
    {
        arguments.remove(index);
        ViewportMode::GameSmoke
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--game-check") {
        arguments.remove(index);
        ViewportMode::GameCheck
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--game") {
        arguments.remove(index);
        ViewportMode::Game
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--prefab-smoke") {
        arguments.remove(index);
        ViewportMode::PrefabSmoke
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--scene3d-smoke") {
        arguments.remove(index);
        ViewportMode::Scene3DSmoke
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--game-smoke") {
        arguments.remove(index);
        ViewportMode::GameplaySmoke
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--lod-smoke") {
        arguments.remove(index);
        ViewportMode::LodSmoke
    } else if let Some(index) = arguments.iter().position(|arg| {
        matches!(
            arg.as_str(),
            "--animation-smoke" | "--animation-native-smoke"
        )
    }) {
        arguments.remove(index);
        ViewportMode::AnimationSmoke
    } else if let Some(index) = arguments.iter().position(|arg| arg == "--smoke") {
        arguments.remove(index);
        ViewportMode::Smoke
    } else {
        ViewportMode::Interactive
    };
    let source = match arguments.as_slice() {
        [flag, path, asset] if matches!(flag.as_str(), "--manifest" | "--model-manifest") => {
            ModelSource::Manifest {
                path: path.into(),
                asset: voxy_assets::AssetId(asset.clone()),
            }
        }
        [flag, path] if flag == "--model" => ModelSource::File(path.into()),
        [path] if !path.starts_with("--") => ModelSource::File(path.into()),
        _ => return Err("usage: voxy_editor --create-project NEW_DIRECTORY NAME | --build-project project.voxy game.vpak | --certify-lod BASE COARSE OUTPUT | --package game.vpak --game|--game-check | --validate-project project.voxy | --project project.voxy [--game | --game-check | --game-native-smoke] | [--model] model.obj|model.gltf|model.glb | --manifest|--model-manifest assets.json logical-id [--scene scene.json] [--export-game game.vpak] [--game | --game-check | --smoke | --game-smoke | --scene3d-smoke | --prefab-smoke | --lod-smoke | --animation-smoke]".into()),
    };
    if let Some(output) = export_game {
        return voxy_editor::export_game_package(
            &source,
            scene.as_deref().ok_or("--export-game requires --scene")?,
            &output,
        );
    }
    run_model_viewport_with_scene(&source, mode, scene.as_deref())
}

#[cfg(target_os = "macos")]
fn native_picker() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(path) = project_picker::choose()? {
        return open_project(&path, ViewportMode::Interactive);
    }
    Ok(())
}

fn open_project(
    path: &std::path::Path,
    mode: ViewportMode,
) -> Result<(), Box<dyn std::error::Error>> {
    let editor = std::env::current_exe()?;
    let player = editor.with_file_name(format!("voxy_game{}", std::env::consts::EXE_SUFFIX));
    voxy_editor::run_project_with_package_player(
        path,
        mode,
        if player.is_file() { player } else { editor },
    )
}

fn embedded_game_package() -> Result<Option<std::path::PathBuf>, std::io::Error> {
    use std::ffi::OsStr;

    let executable = std::env::current_exe()?;
    if executable.file_stem() != Some(OsStr::new("voxy_game")) {
        return Ok(None);
    }
    voxy_editor::bundled_game_package(&executable).map(Some)
}
