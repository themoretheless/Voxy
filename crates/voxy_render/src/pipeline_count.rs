//! Compilation accounting for the scene presentation pipelines.
use std::cell::Cell;

thread_local! {
    static CREATED: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn note() {
    CREATED.with(|n| n.set(n.get() + 1));
}

/// Scene, fog, shadow, blit and skinning pipeline sets compiled by this thread.
/// A host can compare two readings to prove that a frame compiled nothing.
#[must_use]
pub fn scene_pipelines_compiled() -> u64 {
    CREATED.with(Cell::get)
}
