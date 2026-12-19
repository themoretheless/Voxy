# Unity parity, раунд 48: RigidGravityScale3D (per-body gravityScale)

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-47-2026-12-19.md](unity-parity-round-47-2026-12-19.md).
MCP-каталог 122 → **123** схемы (`game.rigid-gravity-scale-3d.v1`).

## RigidGravityScale3D

- Новый serde-компонент `RigidGravityScale3D` (`game.rigid-gravity-scale-3d.v1`,
  deny_unknown_fields) на same-owner dynamic 3D rigid body: `gravity_scale:
  f32` (serde default 1.0), valid finite −10..=10;
  `MIN_RIGID_GRAVITY_SCALE_3D=-10.0`, `MAX_RIGID_GRAVITY_SCALE_3D=10.0`;
  helper `effective_gravity([f64; 3]) -> [f64; 3]`. Validation всех
  компонентов (active/inactive): bad bounds → `invalid
  game.rigid-gravity-scale-3d.v1 descriptor ...`; owner без same-node
  box/sphere/capsule/composite → clear error; static/kinematic rejected,
  inactive dynamic accepted. Валидация вызывается и в build, и на каждом
  `step` (через `GravityScaleStep::from_scene`), поэтому поздняя правка
  компонента на невалидное значение отвергает следующий тик без изменения
  состояния.
- Подход: pre-step velocity impulse после damping hook и до solver snapshot:
  `velocity += (gravity_scale - 1) * gravity * dt`. Solver затем добавляет свой
  обычный `gravity * dt` ровно один раз, поэтому эффективное ускорение тика =
  `gravity_scale * gravity`. Порядок: damping → gravity-scale impulse → solver
  (т.е. `v' = v*exp(-k dt) + scale*g*dt`); импульс действует ровно один раз на
  тик, не на итерацию solver. Scale 0 отменяет гравитацию, отрицательный —
  инвертирует, 2 — удваивает; scale 1.0 или отсутствие компонента (как и
  нулевая мировая гравитация) → пустой план, legacy путь бит-в-бит, никакой
  работы. Импульс применяется к single boxes, legacy composite part boxes
  (owner = root), extended composite group velocity, sphere и capsule во всех
  ветках: legacy mixed, oriented box/sphere/capsule, oriented composite,
  oriented mesh, oriented joints и moving-platform тики.
- Sleeping: тела, которые начинают тик спящими, пропускаются (solver всё равно
  пропускает для них гравитацию), поэтому правка gravity scale не будит
  спящее тело; resting-тело с scale 0 не падает. Solver-эвристики сна
  (`settle` slope, gravity-fraction sleep threshold, spring balance)
  продолжают смотреть на мировой gravity vector: scale меняет ускорение, а не
  правила sleep eligibility (см. ограничения).
- Invalid dt / non-finite gravity → план пуст, solver возвращает прежнюю
  ошибку, состояние не меняется. Отвергнутый solver-тик (например
  iterations=0/65) восстанавливает pre-impulse скорости через undo snapshot;
  gravity undo применяется раньше damping undo, поэтому оба хука
  восстанавливаются вместе.
- Checkpoint не меняется (ни layout, ни версия): scale читается из scene graph
  каждый тик; restore re-derives; removal/edit применяются со следующего шага
  без rebuild. Legacy checkpoint бит-в-бит (wire не содержит `gravity_scale`).
- Файлы: new `physics_3d/gravity_scale.rs` (266 prod), `gravity_scale_tests.rs`
  (21 test); `physics_3d.rs` (mod/re-export/validate/build/step wrapper +
  damping undo order + doc, 1409 total); lib.rs (exports/register/validate);
  editor `mcp/schemas/rigid.rs` + counts 123 в schemas.rs/mod.rs, tools tests,
  docs/voxy-mcp.md; PLAN.
- Tests (+21, gameplay lib 1925 → 1946): serde/default/unknown/bounds;
  validation owner/inactive + поздняя invalid правка; free-fall one-step
  velocity+displacement для 0/0.5/2/−1/−10/10; once-per-step not per-iteration;
  multi-step free fall; combined damping ordering; legacy box/sphere/capsule/
  legacy composite; oriented box/tilted capsule/identity composite (angular
  command)/extended composite; mesh legacy+oriented; oriented joint bystander +
  hinge scale 0; moving-platform tick; sleeping (edit не будит, explicit wake
  работает); resting scale 0 на полу; zero world gravity no-op; checkpoint
  continuation (legacy + oriented); absent/1.0 bit-exact; edit/removal/per-owner;
  invalid dt/gravity/iterations + combined undo; CCD через тонкий пол при
  scale 2.
- Ограничения: диапазон capped −10..=10; pre-step impulse не меняет
  solver-эвристики, которые читают мировой gravity (slope/ceiling support,
  gravity-fraction sleep threshold, spring balance probe), поэтому на склонах/
  потолках и в soft-spring joint сценах sleep eligibility для нестандартного
  scale может отличаться от мира с реально изменённым gravity vector; спящее
  тело, разбуженное joint/moving-platform внутри тика, получает для этого
  первого тика unscaled gravity (импульс был пропущен на старте тика); нет
  getter API (только helper `effective_gravity`).

## Проверка

- Temp (shared target, `-Z checksum-freshness` из-за общего target dir):
  `cargo test -p voxy_gameplay --lib` — 1946 passed; `--test integration` — 50
  passed; `cargo test -p voxy_editor --lib` — 877 passed (62 ignored);
  `cargo fmt --all -- --check`,
  `cargo clippy -p voxy_gameplay --lib --tests -- -D warnings`,
  `cargo clippy -p voxy_editor --lib --tests -- -D warnings`,
  `cargo test -p voxy_depgraph --test sources` (5/5, budgets <1500),
  `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — ok.
- Финальный чистый worktree / полный workspace test / wasm — после интеграции.

## Финальная проверка

- Чистый worktree: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked --workspace --lib --bins --tests --no-fail-fast` — **8305 passed, 0 failed, 433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.
