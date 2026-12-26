//! Automated architectural guardrails for Voxy V2:
//! 1. Only thin OS/GPU floor external crates (`wgpu`, `winit`, `pollster`, `cpal`).
//! 2. Strict DAG: only `v2_sandbox_editor` may depend on `v2_editor`.
//! 3. Hard LOC budgets per crate and across the workspace.
