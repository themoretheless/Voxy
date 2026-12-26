//! Exact operations on closed triangle meshes.
//!
//! Vertices of the input lie on an integer grid. Every other point is kept as
//! the intersection that defines it, so all decisions are exact and only the
//! finished result is rounded. All solids of an expression are cut in one pass,
//! which means that no operation has to work with the rounding of another.

mod arrange;
mod boxes;
mod cross;
mod int;
mod point;
mod triangulate;

pub(crate) use arrange::{Cut, Leaf, evaluate};
pub(crate) use triangulate::polygon;
