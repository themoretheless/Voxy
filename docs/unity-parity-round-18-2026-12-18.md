# Unity parity, раунд 18: trail texture/UV и runtime AudioMixer controls

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-17-2026-12-18.md](unity-parity-round-17-2026-12-18.md).
MCP-каталог остаётся **112** (новых authored-схем нет).

## Частицы: TrailModule texture/UV

- `ParticleTrail3D` новые serde-default поля: `texture: Option<String>` (те же
  правила ключа, ≤1024, без control), `texture_mode: ParticleTrailTextureMode
  { stretch (default), tile }`, `texture_scale: f32` 0.01..=100 (default1);
  default JSON не меняется. Texture settings captured at particle birth вместе
  с trail config.
- Новая общая geometry/UV projection `particle_trail_strip_quads` +
  `ParticleTrailQuad3D` для всех трёх хостов (заменила дублированные
  project/cull/average loops). Stretch: U 0→1 от oldest tail к newest head
  (scale игнорируется); Tile: U = normalized along-strip index × texture_scale
  (total repeats), сегменты пересекающие integer U делятся интерполированными
  sub-quads, UV всегда 0..=1; V 0..=1 across width. Untextured — exact legacy
  geometry + [0,0,1,1] UV.
- `ParticleSystem::{has_textured_trails, trail_texture(i),
  trail_texture_settings(i), trail_texture_keys}`; `particle_texture_keys`
  теперь включает trail textures. Типы экспортированы.
- Hosts: editor `app/particles.rs` (`build_textured_trail_batches`,
  coalesce; trail batches before billboards; pure-legacy bit-identical); native
  `render.rs`/`ui_cache.rs`/`ui_images.rs` (trail batches prepended в
  particle_quad_batches; overlay_rects skip legacy trail when textured);
  web `particle_cpu.rs`/`game_ui.rs` (same logic; authored trail textures
  preload до первого spawn). Mixed textured/untextured trails depth-sort
  together, run-coalesced by texture key; missing keys → white fallback;
  trails всегда перед billboards.
- Schema sample `game.particle-emitter-3d.v1`: TrailModule ribbon добавлен с
  texture `particles/trail`, tile, scale2; summary обновлён. 204 particle_3d
  теста (gameplay 1403), editor 18 app::particles, native render 62, web 41,
  schema count 112.
- Ограничения: нет `uv_scroll`/UV animation или texture_sheet для trails;
  Tile U основан на normalized vertex index (не world length); tiling через
  quad splitting (до segments+scale sub-quads); Stretch всегда 0..1;
  trails идут через существующий HTML/overlay gating; missing keys — white
  fallback.

## Аудио: runtime AudioMixer controls

- `SceneAudioRuntime` хранит `MixerRuntimeModel` (last-sync groups/snapshots/
  chains/buses + runtime overrides). Новые controls:
  `set_mixer_snapshot(name, transition_seconds: Option<f32>)`,
  `set_mixer_group_gain(name, gain)` (immediate multiplicative trim),
  `ramp_mixer_group_gain(name, gain, frames)`,
  `fade_mixer_group_gain(name, gain, seconds)`,
  `reset_mixer_runtime_overrides()`.
- Getters: `mixer_snapshot_names`, `mixer_group_names`, `mixer_group_gain`
  (current effective absolute), `mixer_group_authored_gain`,
  `mixer_group_chain_gain`, `mixer_group_bus`, `mixer_group_parent`,
  `mixer_group_depth`, `mixer_snapshot_group_gains`,
  `mixer_snapshot_transition_seconds`, `authored_mixer_snapshot`,
  `runtime_mixer_snapshot_override`, `mixer_group_overrides`,
  `mixer_group_override`; `active_mixer_snapshot` сообщает runtime override
  when active.
- Semantics: unknown/pre-sync name/group → `Ok(false)` без изменений; invalid
  name/duration (>5/negative/nonfinite)/gain (>1/negative/nonfinite) → Err.
  `set_mixer_snapshot` использует authored `transition_seconds` если None,
  explicit duration override; рампы через `Mixer::ramp_voice_gain`
  (round(seconds·rate) frames), без restart, same voice ids/cursors; repeated
  active snapshot no-op/не сбрасывает ramp; выбор authored snapshot
  canonicalizes to no override. Runtime snapshot override сохраняется через
  sync пока authored selector не изменён; authored selector change/removal
  очищает override и рампует к authored snapshot (legacy path); override
  dropped если snapshot исчез из synced model. Group trims persist across
  syncs/snapshots и pruned при удалении группы; effective group gain =
  selected snapshot absolute override (или authored gain) × trim; chain
  product → source `mixer_gain` → voice target = authored gain × chain
  (mute still 0); composes with `set_source_gain`/`ramp_source_gain`/mute.
- Checkpoint: optional top-level `mixer_runtime` wire (groups, snapshots,
  authored_snapshot, snapshot_override, group_overrides) — эмитится только
  при active overrides → legacy/override-free JSON byte-identical. Restore
  валидирует model caps/names/uniqueness/hierarchy/bounds/references/
  override membership/active agreement и every grouped source's mixer_gain
  = recomputed chain; in-flight ramps survive checkpoint; mid-ramp checkpoint
  continuation bit-identical.
- 14 новых mixer runtime tests; gameplay audio 240, gameplay lib 1409,
  integration 50; line budget OK (checkpoint 1486).
- Ограничения: model populated только sync или checkpoint с mixer_runtime
  block; legacy/override-free checkpoint restore имеет empty model до
  следующего sync (getters empty, setters Ok(false)); group gain — relative
  trim не absolute exposed parameter; reset immediate (не ramp); controls не
  меняют routing/bus/priority/pitch/spatial/filters.

## Проверка

- Temp: gameplay 1403/1409, editor 18 app::particles, native 62 render, web 41.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7531 passed, 0 failed,
  433 ignored**. Trail texture accessors вынесены в
  `particles_3d/trails.rs` под line budget.
