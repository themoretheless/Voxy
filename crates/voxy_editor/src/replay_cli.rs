//! Desktop Play and standalone support the same replay inputs and saved game.
use std::{error::Error, path::Path};
use voxy_editor::{GameHost, HeadlessGame};
use voxy_player::{desktop::save::LIMIT, replay::Replay};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Default)]
struct Outputs<'a> {
    report: Option<&'a Path>,
    png: Option<&'a Path>,
    save: Option<&'a Path>,
    load: Option<&'a Path>,
    msaa4: bool,
}

fn options<'a>(items: &'a [String], inputs: [&Path; 2]) -> Result<Outputs<'a>> {
    let mut opts = Outputs::default();
    let mut args = items.iter();
    while let Some(option) = args.next() {
        let field = match option.as_str() {
            "--msaa4" if !opts.msaa4 => {
                opts.msaa4 = true;
                continue;
            }
            "--frame-report" => &mut opts.report,
            "--frame-png" => &mut opts.png,
            "--load" => &mut opts.load,
            "--save" => &mut opts.save,
            _ => return Err(format!("unknown or repeated replay option: {option}").into()),
        };
        let path = args
            .next()
            .filter(|s| !s.is_empty() && !s.starts_with("--"))
            .ok_or_else(|| format!("missing path for {option}"))?;
        if field.replace(Path::new(path)).is_some() {
            return Err(format!("duplicate replay option: {option}").into());
        }
    }
    if opts.report.is_none() && (opts.msaa4 || opts.png.is_some()) {
        return Err("capture options require --frame-report".into());
    }
    let mut outputs = std::collections::BTreeSet::new();
    for path in [opts.save, opts.png, opts.report].into_iter().flatten() {
        if inputs.contains(&path) || opts.load == Some(path) || path.try_exists()? {
            return Err(format!("replay requires a new output: {}", path.display()).into());
        }
        let name = path.file_name().ok_or("missing output name")?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if !outputs.insert(parent.canonicalize()?.join(name)) {
            return Err("replay outputs must be distinct".into());
        }
    }
    Ok(opts)
}

fn read_slot(path: &Path) -> Result<Vec<u8>> {
    if path.extension().is_some_and(|ext| ext == "voxyedr") {
        return HeadlessGame::game_from_editor_archive(path);
    }
    Ok(voxy_player::desktop::slots::read_game_file(path)?)
}

/// Bridge a portable save and a full editor snapshot without simulating an
/// extra tick. Both directions load the actual scene and verify its resources.
pub(super) fn convert(
    kind: &str,
    project: &str,
    operation: &str,
    input: &str,
    output: &str,
) -> Result<()> {
    let (source, target) = (Path::new(input), Path::new(output));
    let importing = operation == "--import-slot";
    let archive = |p: &Path| p.extension().is_some_and(|ext| ext == "voxyedr");
    if archive(source) == importing || archive(target) != importing || target.try_exists()? {
        return Err("expected a game slot and a .voxyedr snapshot with a new destination".into());
    }
    let bytes = read_slot(source)?;
    let project = Path::new(project);
    let mut game = if kind == "--project" {
        HeadlessGame::portable_project(project, Some(&bytes))?
    } else {
        HeadlessGame::portable_package(project, Some(&bytes))?
    };
    let converted = if importing {
        game.portable_editor_archive(std::time::Duration::from_mins(1))
    } else {
        game.portable_checkpoint()
    };
    game.stop()?;
    let result = converted?;
    voxy_assets::save_atomic_new_file(target, &result, result.len())?;
    Ok(())
}

pub(super) fn run(kind: &str, path: &str, trace: &str, args: &[String]) -> Result<()> {
    let (path, trace) = (Path::new(path), Path::new(trace));
    let opts = options(args, [path, trace])?;
    let tape = Replay::read(trace)?;
    let edit = kind == "--project";
    let mut game = if opts.load.is_some() || opts.save.is_some() {
        let bytes = opts.load.map(read_slot).transpose()?;
        if edit {
            HeadlessGame::portable_project(path, bytes.as_deref())?
        } else {
            HeadlessGame::portable_package(path, bytes.as_deref())?
        }
    } else {
        let host = GameHost::new(voxy_editor::editor_component_registry()?);
        if edit {
            HeadlessGame::play_project(path, host)?
        } else {
            HeadlessGame::open_package(path, host)?
        }
    };
    if let Some(report) = opts.report {
        return game.replay_window_with_checkpoint(tape, report, opts.msaa4, opts.png, opts.save);
    }
    let result = tape.run(&mut game);
    let state = opts
        .save
        .filter(|_| result.is_ok())
        .map(|_| game.portable_checkpoint())
        .transpose();
    game.stop()?;
    let observations = result?;
    if let (Some(output), Some(bytes)) = (opts.save, state?) {
        voxy_assets::save_atomic_new_file(output, &bytes, LIMIT)?;
    }
    let report =
        serde_json::json!({"replay":observations,"editor_play":edit,"authoring_restored":edit});
    println!("{report}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_rejects_partial_and_aliased_outputs_before_running() {
        let valid = |args: &[&str]| {
            options(
                &args.iter().map(|s| (*s).into()).collect::<Vec<_>>(),
                [Path::new("game.vpak"), Path::new("input.json")],
            )
            .is_ok()
        };
        assert!(valid(&["--load", "start.slot", "--save", "end.slot"]));
        assert!(!valid(&["--save", "input.json"]));
        assert!(!valid(&["--load", "start.slot", "--save", "start.slot"]));
        assert!(!valid(&[
            "--frame-report",
            "out.json",
            "--save",
            "./out.json"
        ]));
        assert!(!valid(&["--save", "--load", "a"]));
        assert!(!valid(&["--frame-png", "a.png"]));
        assert!(!valid(&["--save", "a", "--save", "b"]));
    }
}
