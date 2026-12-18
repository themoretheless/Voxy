# Unity parity, раунд 37: textured mesh particles (template UV + emitter texture)

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-36-2026-12-18.md](unity-parity-round-36-2026-12-18.md).
MCP-каталог остаётся **118** (новых authored-схем нет).

## Частицы: UV/texture для mesh particles

- Правило (документировано в `mesh_renderer.rs` и schema summary):
  - template `uvs` отсутствуют → **legacy exact** `uv=[0,0]`, `texture=None`;
    emitter texture игнорируется.
  - `uvs` есть, emitter `texture` отсутствует → legacy exact (`uv=[0,0]`,
    `texture=None`), template UV игнорируются.
  - оба есть → textured mesh: per-vertex template UV как authored (не зависят
    от size/rotation/translation), batch key = emitter texture; contiguous
    same-key runs в first-occurrence order (A,B,A → 3 batches); все mesh batches
    идут последними после trail/billboard.
  - `texture_sheet` — billboard-only; template UV имеют приоритет для mesh
    (sheet frame rect не применяется).
  - missing/undecodable texture: batch сохраняет Some(key), template UV и tint;
    существующий host texture cache даёт white fallback (как billboards).
- Новый API `ParticleSystem::{particle_mesh_is_textured, particle_mesh_texture,
  particle_mesh_uvs}`; `has_textured_particles` не меняется (textured mesh
  batching независим). Untextured meshes bit-identical (legacy).
- Hosts: editor `build_mesh_particles -> Vec<ParticleSpriteBatch>` per-texture
  runs + `build_overlay_batches`; native `particle_mesh_batches ->
  Vec<ParticleMeshBatch{texture,mesh}>` + `ui_cache` `UiImageBatch`; web
  `particle_mesh_batches -> Vec<ParticleBatch>` + `overlay_batches`. Schema
  summary обновлён (UV sampling, emitter texture, sheet precedence, fallback,
  legacy rule); catalog 118 без изменений. Status doc обновлён.
- 14 новых тестов: gameplay 2 (UV queries, sheet ignored/sync), editor 4
  (per-vertex UV + batch key, contiguous runs/sort, legacy without UVs/texture,
  missing key retains UV/tint), native 5, web 3 (same). Full affected:
  gameplay 1782, editor 854, native 158, web 90 temp; 3004 tests across 26
  suites; clippy/fmt/wasm/depgraph/boundaries OK.
- Ограничения: flat unlit vertex colour; no normals/lighting/GPU instancing;
  mesh batches после sprite batches (не interleaved); UV finite как authored
  (не clamp 0..1; sampler wrap прежний); web missing-key fallback — existing
  Display::append white fallback (GPU-free unit test не добавлен); no
  GPU/offscreen/wasm E2E.

## Проверка

- Temp: gameplay 1782, editor 854, native 158, web 90; 3004 affected tests;
  clippy/fmt/wasm/depgraph/boundaries OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8056 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
