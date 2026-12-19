# Unity parity, раунд 54: HRTF direction interpolation

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-53-2026-12-19.md](unity-parity-round-53-2026-12-19.md).
MCP-каталог остаётся **127** (новых authored-схем нет).

## `AudioHrtfProfileElement.interpolate`

- Новое поле `interpolate: bool` (serde default false, skip false) в
  `game.audio-hrtf-profile.v1`. false = точный round46 nearest-direction path.
  true = смешивание двух ближайших направлений по great-circle angular distance:
  candidates sorted (distance, index); `w_near = ds/(dn+ds)`, `w_far = 1−w_near`;
  equal distances → 0.5/0.5; exact hit (≤1e-7°), single direction, или два
  zero-distance → lowest-index nearest alone weight1. Per-ear taps zero-padded
  до длины более длинного направления, componentwise blend in f64, rounding
  once to f32.
- Новые `HrtfDirectionBlend`, `select_hrtf_direction_blend(...)` (nearest-only
  helper `select_hrtf_direction` reuses ordered candidates). `AudioHrtfCue`
  carries `direction_weight`, `second_direction_index`,
  `second_direction_weight` + `blend()`/`direction_weights()`.
- Runtime: `PreparedHrtf`/`SourceVoice` хранят `HrtfDirectionBlend`; blended raw
  taps проходят прежний `blend_hrtf_raw_taps(raw, spatial_weight)` (spatial_blend
  tap scaling/identity crossfade не менялся). `source_hrtf_direction` = primary
  nearest index; новые геттеры `source_hrtf_blend(owner) ->
  Option<HrtfDirectionBlend>`, `source_hrtf_direction_weights(owner) ->
  Option<[f32;2]>`.
- Checkpoint wire не менялся: effective `hrtf_left_taps/right_taps/state`;
  restore продолжает bit-exact и возвращает None для blend/weights до
  следующего sync. Re-exports `HrtfDirectionBlend`,
  `select_hrtf_direction_blend`.
- Schema summary обновлён (interpolate default, weight formula, tie/exact/
  zero-distance, per-ear zero-padding); sample sets `"interpolate": true`;
  catalog 127. Tests: 6 new (0/25/50/75% weight math, exact hits, single,
  ties incl 3-way + seam, azimuth wrap, duplicate zero-distance, differing tap
  lengths + zero padding, spatial_blend 0.5 composition, midpoint taps, false
  nearest exactness, live direction retune/cursor continuity, checkpoint
  bit-exact continuation + metadata restore, wire keys) + editor schema test.
  gameplay 2010 (HRTF 19), editor schema 28, voxy_audio hrtf 9 temp.
- Ограничения: только два ближайших направления (не >2-way/slerp/SOFA);
  weights linear in great-circle angle (не geodesic slerp); tap blending linear
  amplitude (no time alignment/normalization); blended weights scene-side
  (checkpoint хранит effective taps/history; weights re-derived next sync);
  per-ear zero padding независимо; duplicate exact directions → lowest index
  alone weight1.

## Проверка

- Temp: gameplay 2010, editor schema 28, audio hrtf 9; clippy/fmt/wasm/
  depgraph/boundaries OK.
- Финальный чистый worktree — после интеграции.

- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8382 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
