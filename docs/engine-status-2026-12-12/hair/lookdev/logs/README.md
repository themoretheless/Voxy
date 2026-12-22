# Look-dev gate logs

Captured at 2026-12-22 ~04:35 +04:00 on the reverted **round-66 (v33)** state: the denser micro-filament strands attempt (STRIPS 60→72, and 66) was rejected and reverted to round-65 geometry — **v33 = v32 frames (69/69, no net change)**; sources wgsl 414f79b0, tip_fray da358f05, hair_ribbons.rs ee24a474; lookdev binary 32b2c853 (+ strand-fineness diagnostics code); NEW `strand_fineness_diagnostics` baseline.

- `test_hair_lookdev.log` — full `python3 tools/test_hair_lookdev.py` run (**18,956/18,956 checks**; includes two-process 480x270 determinism rerun, 39-frame escape composite JPEG recompute, wisp/scalp/dark recompute, NEW strand-fineness recompute guard via sips→BMP; `--skip-rerun` is 18,947/18,947).
- `selftest.log` — `target/release/examples/hair_lookdev --self-test` (post/camera/metrics pure checks).
- `clippy.log` — note: workspace-wide clippy is blocked by an UNRELATED `crates/voxy_mcp/src/code_mode/js_exec.rs` (2× redundant_closure_for_method_calls, another agent's edit); our targets are lint-clean with `cargo clippy --release -p voxy_app --example hair_lookdev --no-deps -- -D warnings -W clippy::too_many_lines` (exit 0); the log keeps the earlier note + the `--no-deps` output.
- `fmt-check.log` — `cargo fmt --all -- --check` (empty = clean).
- `git-diff-check.log` — `git diff --check` (empty = clean).

These are text logs only; no rendered pixels are stored here.
