# Unity parity, раунд 47: RigidDamping3D (linear/angular drag)

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-46-2026-12-19.md](unity-parity-round-46-2026-12-19.md).
MCP-каталог 121 → **122** схемы (`game.rigid-damping-3d.v1`).

## RigidDamping3D

- Новый serde-компонент `RigidDamping3D` (`game.rigid-damping-3d.v1`,
  deny_unknown_fields) на same-owner dynamic 3D rigid body: `linear_damping:
  f32`, `angular_damping: f32` (serde default 0), valid finite 0..=100;
  `MAX_RIGID_DAMPING_3D=100.0`. Validation всех компонентов (active/inactive):
  bad bounds → `invalid game.rigid-damping-3d.v1 descriptor ...`; owner без
  same-node box/sphere/capsule/composite → clear error; static/kinematic
  rejected, inactive dynamic accepted.
- Damping читается из scene graph на каждом `step_with_platform` (нового
  состояния Scene3dPhysics/checkpoint нет): editing/removal применяется со
  следующего шага без rebuild; restored graph re-derives.
- Применяется ровно один раз перед branch dispatch/solver snapshot ко всем
  dynamic kinds: single boxes, legacy composite part boxes (owner=root),
  extended composite group velocity, spheres, capsules (angular state где есть):
  `v *= exp(-linear_damping*dt)`, `ω *= exp(-angular_damping*dt)`. Zero damping
  (absent or both 0) skipped → bit-exact legacy. Sleeping flags не меняются.
  Invalid dt (0,1] → factor plan пуст (solver original error); rejected step
  восстанавливает pre-damping velocities через undo snapshot.
- No checkpoint layout/version change; setter APIs без изменений.
- Файлы: new `physics_3d/damping.rs` (246 prod), `damping_tests.rs` (17 tests);
  physics_3d.rs (mod/re-exports/validate/build/step wrapper+step_selected,
  `physics_3d.rs` 157 prod), lib.rs (exports/register/validate), editor
  schemas/rigid.rs + schemas.rs/mod.rs count 122, tools/docs counts.
- Tests: gameplay 1925 (+17), physics_3d 215, tests 50, editor 877, depgraph 5.
  Cover: serde/default/unknown; bounds/owners; inactive; all dynamic kinds;
  legacy box exp(-k dt) + damped displacement; gravity-after-damping ordering;
  sphere linear+angular; capsule legacy/oriented; oriented box/identity
  composite angular; extended composite group once; zero-damping bit-exact;
  sleeping stays asleep; per-owner independence/component removal; per-step
  not per-iteration decay; checkpoint continuation (box+sphere+extended
  composite); mesh legacy/oriented; oriented-joint bystander; invalid dt.
- Ограничения: damping range capped 100; no getter; legacy translation-only
  box/capsule angular state untouched by legacy solver (angular damping
  observable где angular velocity интегрируется: spheres, oriented paths);
  damping не меняет wake logic (sleeping remains asleep; solver may wake with
  above-threshold velocity as before).

## Проверка

- Temp: gameplay 1925, editor 877, physics_3d 215, tests 50; fmt/clippy/wasm/
  depgraph OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8284 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
