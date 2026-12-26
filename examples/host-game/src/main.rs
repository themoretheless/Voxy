// The application owns its component codecs, behavior and checkpoint format.
use std::{ffi::OsString, path::Path};
use voxy_editor::{BehaviorSetup, GameHost, ViewportMode};
use voxy_scene::{Behavior, NodeId, SceneGraph};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveConfig {
    speed: f32,
}
#[derive(Debug)]
struct Move {
    speed: f32,
    fixed_ticks: u64,
}
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveState {
    speed_bits: u32,
    fixed_ticks: u64,
}
impl Behavior for Move {
    fn checkpoint(&self) -> Result<voxy_scene::BehaviorState, voxy_scene::BehaviorCheckpointError> {
        voxy_scene::BehaviorState::json(
            "sample.move-state.v1",
            &MoveState {
                speed_bits: self.speed.to_bits(),
                fixed_ticks: self.fixed_ticks,
            },
        )
    }
    fn fixed_update(&mut self, scene: &mut SceneGraph, owner: NodeId, dt: f64) {
        let mut pose = scene.local(owner).expect("live behavior owner");
        // Reverse every two seconds so the starter stays in view while debugging.
        let direction = if self.fixed_ticks % 240 < 120 {
            1.
        } else {
            -1.
        };
        pose.translation.x += direction * self.speed * dt as f32;
        scene.set_local(owner, pose).expect("finite sample motion");
        self.fixed_ticks = self.fixed_ticks.wrapping_add(1);
    }
    fn on_destroy(&mut self, scene: &mut SceneGraph, owner: NodeId) {
        if let Ok(pose) = scene.local(owner) {
            println!(
                "HOST MOVE END fixed={} x={:.6}",
                self.fixed_ticks, pose.translation.x
            );
        }
    }
}
fn game_host() -> Result<GameHost, Box<dyn std::error::Error>> {
    let mut registry = voxy_editor::editor_component_registry()?;
    registry.register::<MoveConfig>("sample.move.v1")?;
    let mut host = GameHost::new(registry);
    let mut checkpoints = voxy_scene::BehaviorCheckpointRegistry::default();
    checkpoints.register_with("sample.move-state.v1", |payload, _| {
        let state: MoveState = serde_json::from_slice(payload)
            .map_err(|error| voxy_scene::BehaviorCheckpointError::Codec(error.to_string()))?;
        let speed = f32::from_bits(state.speed_bits);
        if !speed.is_finite() || speed.abs() > 10. {
            return Err(voxy_scene::BehaviorCheckpointError::Invalid(
                "invalid saved sample speed".into(),
            ));
        }
        Ok(Box::new(Move {
            speed,
            fixed_ticks: state.fixed_ticks,
        }))
    })?;
    host.behavior_checkpoints = std::sync::Arc::new(checkpoints);

    host.behaviors = Some(BehaviorSetup::new(|scene, simulation| {
        let owners: Vec<_> = scene
            .components::<MoveConfig>()
            .map(|(id, value)| (id, *value))
            .collect();
        for (owner, config) in owners {
            if !config.speed.is_finite() || config.speed.abs() > 10. {
                return Err("sample speed must be finite and within [-10, 10]".into());
            }
            simulation.attach(
                scene,
                owner,
                Move {
                    speed: config.speed,
                    fixed_ticks: 0,
                },
            )?;
        }
        Ok(())
    }));
    Ok(host)
}
const USAGE: &str = "host-game [--embedded-game-check | --embedded-game-native-smoke]
  --editor | --game | --check | --behavior-check PROJECT.voxy
  --build PROJECT.voxy GAME.vpak
  --bundle GAME.vpak OUTPUT
  --package GAME.vpak [--game | --game-check | --game-native-smoke]
  --package-check GAME.vpak";

fn package_mode(args: &[OsString]) -> Result<ViewportMode, &'static str> {
    match args {
        [] => Ok(ViewportMode::Game),
        [mode] if mode == "--game" => Ok(ViewportMode::Game),
        [mode] if mode == "--game-check" => Ok(ViewportMode::GameCheck),
        [mode] if mode == "--game-native-smoke" => Ok(ViewportMode::GameSmoke),
        _ => Err(USAGE),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let bundled = || voxy_editor::bundled_game_package(&std::env::current_exe()?);
    let play =
        |path: &Path, mode| voxy_editor::run_packaged_game_with_host(path, mode, game_host()?);
    match args.as_slice() {
        [] => play(&bundled()?, ViewportMode::Game),
        [flag] if flag == "--embedded-game-check" => play(&bundled()?, ViewportMode::GameCheck),
        [flag] if flag == "--embedded-game-native-smoke" => {
            play(&bundled()?, ViewportMode::GameSmoke)
        }
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        [mode, path] if mode == "--behavior-check" => {
            let mut game = voxy_editor::HeadlessGame::open_project(Path::new(path), game_host()?)?;
            for _ in 0..120 {
                game.advance(1. / 60.)?;
            }
            let saved = game.behavior_checkpoint(1024 * 1024)?;
            let text = saved.to_json(128, 1024 * 1024)?;
            let decoded = voxy_scene::BehaviorCheckpoint::from_json(&text, 128, 1024 * 1024)?;
            if decoded != saved {
                return Err("behavior checkpoint codec changed sample state".into());
            }
            game.stop()?;
            println!(
                "HOST BEHAVIOR CHECKPOINT PASS bytes={} ticks=120 full_game_save=false",
                text.len()
            );
            Ok(())
        }
        [mode, path] if mode == "--editor" => {
            voxy_editor::run_editor_with_host_factory(Path::new(path), game_host)
        }
        [mode, path] if mode == "--check" || mode == "--game" => {
            let mode = if mode == "--check" {
                ViewportMode::GameCheck
            } else {
                ViewportMode::Game
            };
            voxy_editor::run_project_with_host(Path::new(path), mode, game_host()?)
        }
        [mode, package, output] if mode == "--bundle" => {
            let player = voxy_editor::bundle_host_package(
                Path::new(package),
                Path::new(output),
                &game_host()?.components,
            )?;
            println!("Game ready at {}", player.display());
            Ok(())
        }
        [mode, path, output] if mode == "--build" => voxy_editor::export_project_package_with_host(
            Path::new(path),
            Path::new(output),
            game_host()?,
        ),
        [flag, path, options @ ..] if flag == "--package" || flag == "--game-package" => {
            play(Path::new(path), package_mode(options)?)
        }
        [flag, path] if flag == "--package-check" => play(Path::new(path), ViewportMode::GameCheck),
        _ => Err(USAGE.into()),
    }
}
