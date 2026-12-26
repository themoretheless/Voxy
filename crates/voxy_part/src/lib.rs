//! Part files: Rush programs that describe solids by sizes.
//!
//! A file asks for its sizes with `size` and `count`, builds solids and names
//! the finished ones with `part`. See `docs/parts.md` for all functions.

mod export;
mod record;
mod script;

pub use export::{glb, project};
pub use record::{Built, RECORD_BYTES, Record, SOURCE_BYTES};

pub use rush::CancellationToken;
use std::sync::atomic::{AtomicUsize, Ordering};
use voxy_cad::Model;

/// A size that a file asked for.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Size {
    pub name: String,
    pub value: f64,
    pub least: f64,
    pub most: f64,
    /// Whether only whole numbers are allowed.
    pub whole: bool,
}

impl Size {
    /// Checks a new value for this size.
    ///
    /// # Errors
    /// The message names the allowed values.
    pub fn check(&self, value: f64) -> Result<(), String> {
        let Self {
            name, least, most, ..
        } = self;
        if !(*least..=*most).contains(&value) {
            return Err(format!(
                "`{name}` must be from {least} to {most}, not {value}"
            ));
        }
        if self.whole && value.fract() != 0.0 {
            return Err(format!("`{name}` must be a whole number, not {value}"));
        }
        Ok(())
    }
}

/// A finished solid with its name and colour.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    /// Red, green and blue as in an image file, from 0 to 255.
    pub color: [u8; 3],
    pub model: Model,
}

/// Everything that a part file describes.
#[derive(Clone, Debug)]
pub struct Assembly {
    pub sizes: Vec<Size>,
    pub parts: Vec<Part>,
}

/// Runs a part file with some sizes changed and builds its parts.
///
/// # Errors
/// The message says what is wrong in the file, with the line, or which size
/// does not fit.
pub fn build(source: &str, changes: &[(String, f64)]) -> Result<Assembly, String> {
    let stop = CancellationToken::default();
    let (assembly, unknown) = build_unless(source, changes, &stop)?;
    if let Some(name) = unknown {
        let known: Vec<_> = assembly.sizes.iter().map(|s| s.name.as_str()).collect();
        return Err(format!(
            "no size is called `{name}`, only: {}",
            known.join(", ")
        ));
    }
    Ok(assembly)
}

/// Room for as many operations inside each other as a solid can have.
const STACK: usize = 16 << 20;

/// Also returns the first change that the file did not ask for.
fn build_unless(
    source: &str,
    changes: &[(String, f64)],
    stop: &CancellationToken,
) -> Result<(Assembly, Option<String>), String> {
    // Values of the program can be nested as deep as it has steps. The system
    // only provides the part of a stack that is used.
    let run = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(scope, || script::run(source, changes, stop))
            .map_err(|error| format!("the part file did not start: {error}"))?
            .join()
            .map_err(|_| "the part file could not be run")?
    })?;
    let solids = run.parts;
    // Parts do not depend on each other, so each thread takes the next one.
    let next = AtomicUsize::new(0);
    let work = || {
        let mut models = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some((_, _, solid)) = solids.get(index) else {
                return models;
            };
            models.push((index, solid.build_unless(&|| stop.is_cancelled())));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut models = std::thread::scope(|scope| -> Result<Vec<_>, String> {
        let workers = (0..threads.min(solids.len()))
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, work)
                    .map_err(|error| format!("the solid kernel did not start: {error}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut models = Vec::with_capacity(solids.len());
        for worker in workers {
            models.extend(worker.join().map_err(|_| "the solid kernel failed")?);
        }
        Ok(models)
    })?;
    models.sort_unstable_by_key(|(index, _)| *index);
    let mut parts = Vec::with_capacity(solids.len());
    for ((name, color, _), (_, model)) in solids.into_iter().zip(models) {
        let model = model.map_err(|error| format!("part `{name}`: {error}"))?;
        if model.triangles.is_empty() {
            return Err(format!("part `{name}` has no material"));
        }
        parts.push(Part { name, color, model });
    }
    let sizes = run.sizes;
    Ok((Assembly { sizes, parts }, run.unknown))
}
