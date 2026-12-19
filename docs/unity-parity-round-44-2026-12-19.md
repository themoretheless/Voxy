# Unity parity, раунд 44: Particle TrailModule curves / size / inherit color

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-43-2026-12-19.md](unity-parity-round-43-2026-12-19.md).
MCP-каталог остаётся **120** (новых authored-схем нет).

## ParticleTrail3D: кривые и size/inherit color

- Новые serde-default поля `ParticleTrail3D` (legacy defaults → bit-exact):
  - `width_over_trail: Option<ParticleCurve3D>` — сэмплируется по
    `along = index/(point_count−1)` (0=oldest tail, 1=newest head; single point
    along=1), умножает `width_end→width_start` taper. Значения 0..=16,
    validated `ParticleCurve3D::valid()` как emitter curves (unsorted/
    out-of-range/non-finite/too-many keys → build reject); defensive sample
    clamp.
  - `color_over_trail: Option<ParticleGradient3D>` — RGBA multiplier по тому
    же `along` (не age), применяется после alpha ramps: final alpha = particle
    alpha(progress) × alpha ramp(along) × gradient alpha(along); RGB scales
    inherited/neutral RGB.
  - `size_affects_width: bool` default false — абсолютный Unity-style
    множитель: `width = base_taper * width_curve(along) * particle.size`
    (current logical px после jitter/size_over_lifetime/SizeBySpeed; size1.0
    no-op, default2.0 удваивает). Final width clamp `MAX_EFFECTIVE_WIDTH=1024`;
    non-finite → 0 (cullable).
  - `size_affects_lifetime: bool` default false — effective vertex-age cap =
    clamp(lifetime * particle.size, 0.01..=60); `TrailState::sample` принимает
    particle_size; newest vertex always kept; non-finite size → authored
    lifetime.
  - `inherit_particle_color: bool` default true — false игнорирует particle
    color→end_color и color_over_lifetime, vertices start neutral white
    [1,1,1,1] (затем alpha ramp и color_over_trail).
  - `die_with_particles`: пропущено (history per-particle, always dies with
    particle; documented).
- `snapshot()` evaluates per point; legacy defaults идут exact old arithmetic
  (frozen `to_bits()` 4-point snapshot test); identity curves == legacy bits;
  texture mode/scale/UV/tile splits не изменены.
- Файлы: trails.rs (+5 fields/valid/docs/snapshot/sample, ~11 unit tests),
  particles_3d.rs call site, tests/trail.rs (+6 integration), tests/curves.rs
  literal, editor schema scene.rs summary/sample. Новый public const
  `ParticleTrail3D::MAX_EFFECTIVE_WIDTH=1024.0`; no lib.rs changes.
- Tests: gameplay 1883; trails::tests 19 (11 new: legacy bits, identity curves,
  along-vs-progress, key clamp, gradient RGBA+alpha, inherit false, size width,
  composition/1024 clamp/NaN, lifetime scaling, UV invariance); trail tests 14
  (6 new); editor schema 24; host smoke native9/web9/editor7.
- Ограничения: `dieWithParticles=false` не моделируется; width/color curves —
  index-based along-trail multipliers (не age-based); `size_affects_width` —
  абсолютный particle.size (не ratio); `ribbonCount`, `shadowBias`, attach/
  split, lighting остаются вне scope.

## Проверка

- Temp: gameplay 1883, editor schema 24, host smoke 9/9/7; fmt/budget OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8233 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
