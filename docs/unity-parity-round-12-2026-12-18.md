# Unity parity, раунд 12: NavAgent в editor Play и textured particles в editor viewport

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-11-2026-12-18.md](unity-parity-round-11-2026-12-18.md).
MCP-каталог остаётся **109** (новых authored-схем нет).

## Editor Play: NavAgentElement / NpcDestination followers

- Editor Play теперь реально исполняет `NavAgentElement` + `NpcDestination` через
  `NavigationFollower` API, а не только legacy `NpcRoute` steering: `PlayNavigation`
  владеет `Vec<NavigationFollower>` для активных agent-owners (в порядке NodeId),
  legacy NpcRoute owners не добавляются.
- На каждом fixed `character.step`: `plan_follower_tick` из tick-start состояния →
  staging motions в `CharacterPhysics` → существующий `locomotion::fixed_step`
  (с animation root motion) потребляет их за один physics tick → commit cursor/
  speed state, или abort при ошибке. Для staged owners отключаются legacy
  `NpcRoute::steering` и player input этого тика, motion применяется ровно один раз;
  legacy NPC и player идут прежней веткой.
- Dynamic refresh: route updates применяются, затем follower'ы `rebind_route` до
  следующего тика; add/remove `NavAgentElement` подхватываются даже при
  `Unchanged` fingerprint. Checkpoint/portable restore пересобирает followers
  через `PlayNavigation::adopt` из restored routes+position (cursor по
  `remaining_waypoint_index`).
- Новое API: `NavigationFollower::from_route/rebind_route/owner()`,
  `NavigationFollowerTick`, `NavigationFollowerStaging`,
  `CharacterPhysics::{begin_navigation_followers,
  commit_navigation_followers, abort_navigation_followers}`,
  `plan_follower_tick`/`commit_follower_tick` (старый
  `step_navigation_followers` signature сохранён).
- 6 новых реальных Play-тестов: acceleration/speed/stopping, auto_braking,
  facing, legacy coexistence, velocity_obstacle avoidance, dynamic replan;
  `game_host_tests` 31, play_session checkpoint 12 (+1), editor lib 780.
  Gameplay 1289 (+1 from_route test), navigation 113.
- Ограничения: `auto_repath` остаётся metadata (refresh каждый кадр);
  checkpoint не сохраняет per-follower acceleration state (restart from rest;
  тест использует acceleration=0); `CharacterPhysics::npc_route_completed` и
  env-gated smoke-путь всё ещё смотрят legacy cursor (agent NPC не завершает
  его); native/web/voxy_app не исполняют staged follower ticks (NavAgent там
  по-прежнему legacy); root-rotation trajectory path приоритетнее facing;
  add/remove подхватывается в конце кадра (один тик может использовать
  предыдущий режим).

## Editor viewport: textured particle rendering

- `app/particles.rs`: `build_overlay_batches(...)` — полный painter-список на
  view: untextured systems получают bit-identical legacy `build_mesh` как
  `texture: None` batch; textured — optional trail-only mesh первым, затем
  `build_textured_batches` (untextured billboard'ы в depth order).
- `ParticleTextures` cache: ключи из `particle_texture_keys(system)` (также
  retired emitters, пока живы частицы), manifest/direct path resolution,
  source-stamp reload, eviction, count + RGBA8 mip-chain byte budgets, sticky
  `None` для missing/undecodable/over-limit → viewport white fallback; mirrors
  decal/native semantics. `UploadedParticleBatch`; texture cache живёт в
  `Graphics` (`particle_batches`, `particle_textures`).
- `app/viewport.rs`: собирает keys даже для пустой системы (preload), строит
  overlay batches, обновляет cache/upload, эмитит по одному textured
  `SceneDraw` на batch в порядке painter list на прежнем месте overlays; старый
  untextured upload loop удалён. `app/particles` стал `pub(crate)`.
- 12 particle-тестов (+1 ignored GPU) проверяют legacy bit parity, preload keys,
  trail→untextured→textured порядок, retired keys, fallback, mip budgets;
  editor lib 776 passed/0 failed; GPU cache test запущен и прошёл.
- Ограничения: нет automated pixel readback для textured viewport; overlays
  остаются в global list (split view как раньше); cache дублирует decal
  manifest/stamp логику; refresh синхронный при первом появлении.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1289 passed, 0 failed.
- `cargo test -p voxy_editor --lib app::particles` — 12 passed, 1 ignored.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7332 passed, 0 failed,
  433 ignored**. Staging merge вынесен в
  `character_physics/navigation_staging.rs` для line budget.
