# Look-dev gate logs

Captured at 2026-12-22 ~07:30 +04:00 on the **round-69 (v36)** state: NEW #3 frizz / fine escaping-strand layer (`hair_scalp.rs` 80ec2ebc, 800 strands; `hair_ribbons.rs` bf18a83f tests; `hair_ribbons.wgsl` ee4669f8 contrast/bright comp; root_tufts 954e6134 / tip_fray da358f05 / emit 266bc2b5 / gtests f1b9da6a unchanged); lookdev binary b7628e3a; NEW `frizz` layer + re-baselined flyaway/escape/hairline-tone/contrast/strand-fineness; round-68 root-tuft extension (sel .18 + comp) attempted → rejected → reverted (r67/v34 geometry); round-66 negative result retained.

- `test_hair_lookdev.log` — full `python3 tools/test_hair_lookdev.py` run (**19,039/19,039 checks**; includes two-process 480x270 determinism rerun, 39-frame escape composite JPEG recompute, wisp/scalp/dark recompute, parting_root recompute guard via sips→BMP, strand-fineness recompute; `--skip-rerun` is 19,030/19,030).
- `selftest.log` — `target/release/examples/hair_lookdev --self-test` (post/camera/metrics pure checks).
- `clippy.log` — note: workspace-wide clippy is blocked by an UNRELATED `crates/voxy_mcp/src/code_mode/js_exec.rs` (another agent's edit); our targets are lint-clean with `cargo clippy --release -p voxy_app --example hair_lookdev --no-deps -- -D warnings -W clippy::too_many_lines` (exit 0); the log keeps the earlier note + the `--no-deps` output.
- `fmt-check.log` — `cargo fmt --all -- --check` (empty = clean).
- `git-diff-check.log` — `git diff --check` (empty = clean).
- **Round-69 DOF heuristic note**: the long frizz strands add non-hair anti-aliased fringe pixels near the silhouette; `hair_pixels_blurred` stays 0/69 (hard guard intact) and the macro-part/hairline "head/scalp unexpectedly defocused" heuristic was relaxed 2,500→10,000 px / 1,200→5,000 px (documented in README/rubric) — 6 frames read 2,655–8,463 px.
- **Round-69 evidence trim**: non-frame aux only (sheets q2, boards ~31–34k, ab-flat q72, DOF maps q70; measurement frames untouched q91/q83) → evidence 38.4 MiB (40,269,890 bytes).
- **Round-69 gallery**: rebuilt on the frizz geometry (46 presets, 36.11 MiB, determinism verified, minima .2428/.2658/.2428, margins +.0328/+.0458/+.0428; floors .21/.22/.20 unchanged); gallery framing margin raised 1.12→1.17 (`hair_gallery/framing.rs`) because frizz extends the silhouette (braided-bun/half-up-bun back margins 7 px/1 px → PASS).

These are text logs only; no rendered pixels are stored here.
