# Look-dev gate logs

Captured at 2026-12-22 ~05:35 +04:00 on the **round-67 (v34)** state: NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts (root_tufts.rs bba3ba5a, hair_scalp.rs 9909e0b6, hair_ribbons.rs 34afa6c2; wgsl 414f79b0, tip_fray da358f05 unchanged); lookdev binary 6e21f98c; NEW `parting_root_diagnostics`; hairline-tone + contrast/DR + tip_fray + strand-fineness re-baselined; round-66 negative result retained (STRIPS 60→72/66 attempted → rejected → reverted; v33 = v32 frames).

- `test_hair_lookdev.log` — full `python3 tools/test_hair_lookdev.py` run (**19,026/19,026 checks**; includes two-process 480x270 determinism rerun, 39-frame escape composite JPEG recompute, wisp/scalp/dark recompute, NEW parting_root recompute guard via sips→BMP, strand-fineness recompute; `--skip-rerun` is 19,017/19,017).
- `selftest.log` — `target/release/examples/hair_lookdev --self-test` (post/camera/metrics pure checks).
- `clippy.log` — note: workspace-wide clippy is blocked by an UNRELATED `crates/voxy_mcp/src/code_mode/js_exec.rs` (another agent's edit); our targets are lint-clean with `cargo clippy --release -p voxy_app --example hair_lookdev --no-deps -- -D warnings -W clippy::too_many_lines` (exit 0); the log keeps the earlier note + the `--no-deps` output.
- `fmt-check.log` — `cargo fmt --all -- --check` (empty = clean).
- `git-diff-check.log` — `git diff --check` (empty = clean).

These are text logs only; no rendered pixels are stored here.
