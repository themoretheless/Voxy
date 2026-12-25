//! Solid modelling: parts are described by sizes, joined and cut exactly, and
//! come out as closed meshes for drawing, simulation and printing.
//!
//! Lengths are millimetres and Z is up. A [`Solid`] is only a description;
//! [`Solid::build`] evaluates it as a whole.

mod kernel;
mod model;
mod profile;
mod solid;

pub use model::Model;
pub use profile::Profile;
pub use solid::{Axis, Solid};

/// Why a part cannot be built, in words for its author.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn error<T>(message: impl Into<String>) -> Result<T> {
    Err(Error(message.into()))
}

fn positive(name: &str, size: f64) -> Result<f64> {
    if size.is_finite() && size > 0.0 {
        Ok(size)
    } else {
        error(format!("{name} must be greater than 0, not {size}"))
    }
}

/// The finest detail is 1/65536 mm, and a part can reach 32 m from its origin.
const GRID: f64 = 65536.0;
const REACH: f64 = 32_000.0;

fn snap(length: f64) -> Result<i64> {
    if length.abs() <= REACH {
        Ok((length * GRID).round() as i64)
    } else {
        error(format!("{length} mm is more than 32 m from the origin"))
    }
}
