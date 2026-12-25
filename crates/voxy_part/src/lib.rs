//! Part files: Rush programs that describe solids by sizes.
//!
//! A file asks for its sizes with `size` and `count`, builds solids and names
//! the finished ones with `part`. See `docs/parts.md` for all functions.

mod export;
mod script;

pub use export::{glb, project};

use voxy_cad::Model;

/// A size that a file asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Size {
    pub name: String,
    pub value: f64,
    pub least: f64,
    pub most: f64,
    /// Whether only whole numbers are allowed.
    pub whole: bool,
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
    let (sizes, solids) = script::run(source, changes)?;
    // Parts do not depend on each other, so each one gets a thread.
    let models: Vec<_> = std::thread::scope(|scope| {
        let work: Vec<_> = solids
            .iter()
            .map(|(_, _, solid)| scope.spawn(|| solid.build()))
            .collect();
        work.into_iter()
            .map(std::thread::ScopedJoinHandle::join)
            .collect()
    });
    let mut parts = Vec::with_capacity(solids.len());
    for ((name, color, _), model) in solids.into_iter().zip(models) {
        let model = model
            .map_err(|_| format!("part `{name}`: the solid kernel failed"))?
            .map_err(|error| format!("part `{name}`: {error}"))?;
        if model.triangles.is_empty() {
            return Err(format!("part `{name}` has no material"));
        }
        parts.push(Part { name, color, model });
    }
    Ok(Assembly { sizes, parts })
}
