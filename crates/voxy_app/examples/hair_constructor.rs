//! Live native hairstyle preview driven by the hair constructor's JSON preset.
//!
//! The constructor (`tools/hair-constructor/server.py`) writes the preset
//! atomically; `FemaleScene::with_hair_parameter_file` re-reads it when its
//! mtime changes and rebuilds only the hair groom when the parameters differ.
//! Invalid JSON or out-of-range values keep the last valid model.
//!
//! Without an explicit path both sides default to
//! `<system temp dir>/voxy-hair-current.json` (`$TMPDIR` or `/tmp` on Unix), so
//! running the constructor never leaves an untracked file in the repository.

use std::path::PathBuf;

const USAGE: &str = "usage: hair_constructor [--preset PATH] [PATH]";
const DEFAULT_PRESET_FILE: &str = "voxy-hair-current.json";

fn preset_path_from_args() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let path = match arguments.next() {
        None => std::env::temp_dir().join(DEFAULT_PRESET_FILE),
        Some(flag) if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            std::process::exit(0);
        }
        Some(flag) if flag == "--preset" => match arguments.next() {
            Some(value) if !value.starts_with("--") => PathBuf::from(value),
            Some(value) => {
                return Err(
                    format!("--preset requires a path, got option {value:?}\n{USAGE}").into(),
                );
            }
            None => return Err(format!("--preset requires a path\n{USAGE}").into()),
        },
        Some(value) if !value.starts_with("--") => PathBuf::from(value),
        Some(other) => return Err(format!("unknown argument {other:?}\n{USAGE}").into()),
    };
    if let Some(extra) = arguments.next() {
        return Err(format!("unexpected argument {extra:?}\n{USAGE}").into());
    }
    Ok(path)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = preset_path_from_args()?;
    voxy_shell::SceneApp::new(false)?
        .with_demo(Box::new(
            voxy_demos::female_scene::FemaleScene::animation()?.with_hair_parameter_file(path)?,
        ))
        .run(winit::event_loop::EventLoop::new()?)
}
