# Look-dev gate logs

Captured at 2026-12-21 ~19:07 +04:00 on the frozen round-58 (r57 polish) sources (look-dev v25).

- `test_hair_lookdev.log` — full `python3 tools/test_hair_lookdev.py` run (18,748/18,748 checks; includes two-process 480x270 determinism rerun, 39-frame escape composite JPEG recompute, and wisp/scalp/dark recompute).
- `selftest.log` — `target/release/examples/hair_lookdev --self-test` (post/camera/metrics pure checks).
- `clippy.log` — `cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings` (exit 0).
- `fmt-check.log` — `rustfmt --edition 2024 --check` on the new example files (empty = clean).
- `git-diff-check.log` — `git diff --check` (empty = clean).

These are text logs only; no rendered pixels are stored here.
