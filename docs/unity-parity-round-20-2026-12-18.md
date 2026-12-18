# Unity parity, раунд 20: ParticleRenderer3D sorting/size clamps, AudioSource rolloffFactor/min/max volume

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-19-2026-12-18.md](unity-parity-round-19-2026-12-18.md).
MCP-каталог остаётся **113** (новых authored-схем нет).

## Частицы: ParticleRenderer3D sorting / sorting_fudge / min/max size

- `ParticleRenderer3D` новые serde-default поля: `sort_mode:
  ParticleSortMode3D { by_distance (default), none, oldest_in_front,
  youngest_in_front }`, `sorting_fudge: f32` -1000..=1000, `min_particle_size:
  f32` 0..=1000 (0 off), `max_particle_size: f32` 0..=1000 (0 no cap; max>0 ⇒
  min<=max). Validation/serde defaults skip; схема summary/sample обновлены;
  catalog 113.
- Shared `particles_3d/sorting.rs`: `ParticleSortItem`, `sort_particles`,
  `sort_particle_items`. by_distance = legacy painter far→near effective depth
  `ndc.z + sorting_fudge` (положительный fudge дальше/раньше, отрицательный
  ближе/позже — Unity sortingFudge), ties by live particle index; `none` =
  ascending live index (stable emission order); `oldest_in_front` = age
  ascending painter (oldest painted last/top); `youngest_in_front` = age
  descending. Mixed renderers один global sort: mode groups declaration order
  `by_distance < none < oldest_in_front < youngest_in_front`, then mode key,
  then index. Fudge только для by_distance.
- Size clamp в shared `particle_size_color`: после lifetime size interpolation
  и legacy 0.5 px floor; min floor, max cap (cap wins last, может быть <0.5,
  финальный guard ≥1e-4 px); `Particle3D.size` не мутируется; применяется к
  billboard w/h, stretched width+length, H/V camera_scale extents.
- Hosts: editor `app/particles.rs` untextured+textured sort через helper (trail
  quads keep legacy depth sort); native `render.rs` per-particle sprite sort +
  `ui_cache.rs` textured batch sort; web `particle_cpu.rs` untextured/textured
  per-particle sort+size clamps. Legacy default bit-identical (raw depth incl.
  -0.0/+0.0 total_cmp). 12 новых тестов sorting/geometry/host; gameplay 1463,
  editor 807, native 130, web 45.
- Ограничения: arbitrary mixed-mode group precedence; sorting_fudge only
  by_distance; positive cap below 1e-4 px floored; no browser GPU E2E; trails
  не участвуют в sort modes (legacy depth).

## Аудио: AudioSource rolloff_factor, min/max volume, velocity_update_mode

- `AudioSource` новые поля: `rolloff_factor: f32` default1.0 (0.1..=10) —
  power-law exponent: attenuation = base(distance)^rolloff_factor (`1.0`
  bit-identical base); base: Legacy/Linear = clamp01((far-d)/(far-near)),
  Logarithmic = 1 inside near else near/d. `min_volume` default0,
  `max_volume` default1 (0..=1, min<=max) — clamp distance-attenuation stage
  после mode curve+rolloff, до spread → cone → occlusion → elevation ILD →
  spatial_blend → pan (cone/occlusion могут опустить ниже min; gain/mute/pan не
  cap; 2D route игнорирует clamp; partial spatial_blend интерполирует clamped
  3D gains к [1,1] без повторного clamp). `velocity_update_mode:
  AudioVelocityUpdateMode { auto(default), fixed_update, dynamic_update }`
  (aliases fixed/dynamic) — metadata only: Doppler derivation одинаков.
- `AudioSource::distance_attenuation(distance_m: f64) -> f64`,
  `AudioRolloffMode::attenuation_with_rolloff_factor(...)`; helpers
  `SpatialRouteInput` carries source; unified `distance_attenuation()` +
  `spatial_gains_with_attenuation`. Getters/setters:
  `source_rolloff_factor/min_volume/max_volume/velocity_update_mode`,
  `set_source_*` (validate incl min<=max, reapply without restart);
  authored resync applies without restart. Exports
  `AudioVelocityUpdateMode`, `AUDIO_SOURCE_ROLLOFF_FACTOR_MIN/MAX`.
- Legacy JSON: new defaults omit; old descriptors/checkpoints restore defaults;
  default checkpoint bytes identical; non-default serialize. Checkpoint
  validates descriptor bounds/min<=max (saved channel gains не пересчитываются).
- 7 новых тестов: defaults/bounds/enum/extraction, formulas/minmax helper,
  runtime power-law Legacy/Linear/Log, composition cone+occlusion+blend+pan+
  gain+mute, setters+resync no restart, metadata-only Doppler equality,
  checkpoint roundtrip/tamper. gameplay 1457, audio 261, voxy_audio 112.
- Ограничения: rolloff_factor — документированный Voxy power-law exponent, не
  Unity obsolete rolloffFactor; clamp только distance stage; velocity mode
  metadata only; нет inspector UI.

## Проверка

- Temp: gameplay 1463/1457, editor 807, native 130, web 45, voxy_audio 112.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7605 passed, 0 failed,
  433 ignored**.
