//! Builds a part file from the command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use voxy_part::Record;

const USAGE: &str = "\
Usage: voxy_part FILE.r [options]

  --set NAME=VALUE   change a size, can be repeated
  --stl FILE.stl     write a file for printing, one for each part if there are several
  --glb FILE.glb     write a coloured model
  --project FOLDER   write a new project for the Voxy editor";

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let [file, options @ ..] = arguments else {
        return Err(USAGE.into());
    };
    if file.starts_with('-') {
        return Err(USAGE.into());
    }
    let (mut changes, mut stl, mut glb, mut project) = (Vec::new(), None, None, None);
    for pair in options.chunks(2) {
        let [option, value] = pair else {
            return Err(format!("`{}` needs a value\n\n{USAGE}", pair[0]));
        };
        match option.as_str() {
            "--set" => changes.push(change(value)?),
            "--stl" => stl = Some(PathBuf::from(value)),
            "--glb" => glb = Some(PathBuf::from(value)),
            "--project" => project = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown option `{option}`\n\n{USAGE}")),
        }
    }
    let source = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let assembly =
        voxy_part::build(&source, &changes).map_err(|error| format!("{file}: {error}"))?;
    for size in &assembly.sizes {
        println!(
            "{} = {}  ({} to {})",
            size.name, size.value, size.least, size.most
        );
    }
    for part in &assembly.parts {
        let [low, high] = part.model.bounds().unwrap_or_default();
        println!(
            "{}: {:.1} x {:.1} x {:.1} mm, {:.2} cm³",
            part.name,
            high[0] - low[0],
            high[1] - low[1],
            high[2] - low[2],
            part.model.volume() / 1000.0
        );
    }
    let write = |path: &Path, bytes: Vec<u8>| {
        std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        println!("wrote {}", path.display());
        Ok::<_, String>(())
    };
    if let Some(path) = stl {
        for (index, part) in assembly.parts.iter().enumerate() {
            let path = if assembly.parts.len() == 1 {
                path.clone()
            } else {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                path.with_file_name(format!("{stem}-{}-{}.stl", index + 1, plain(&part.name)))
            };
            write(&path, part.model.stl())?;
        }
    }
    if let Some(path) = glb {
        write(&path, voxy_part::glb(&assembly.parts))?;
    }
    if let Some(folder) = project {
        let changes = changes.into_iter().collect();
        let built = Record::describe("model.r", &source, changes, assembly)
            .map_err(|error| format!("{file}: {error}"))?;
        voxy_part::project(&built, &source, &folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        println!("wrote {}", folder.display());
    }
    Ok(())
}

fn change(text: &str) -> Result<(String, f64), String> {
    text.split_once('=')
        .and_then(|(name, value)| Some((name.trim().to_owned(), value.trim().parse().ok()?)))
        .ok_or_else(|| format!("expected NAME=NUMBER, not `{text}`"))
}

/// A part name that is safe in a file name.
fn plain(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}
