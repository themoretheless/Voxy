# Unity parity: финальная приёмка (раунды 1–54)

Дата: 19 декабря 2026 года. Коммит перед приёмкой: `3468e71b`.

## Итог

- **54 раунда** Unity-parity (REA-разбор `UnityEngine.ParticleSystemModule`,
  `AudioModule`, `AIModule`, `UnityEngine.UI`, `Localization`, `VideoModule` и
  движковых подсистем); каждый раунд — отдельный commit + отчёт
  `docs/unity-parity-round-<N>-*.md`, проверенный в чистом worktree.
- **8382 passed, 0 failed, 433 ignored** — полный `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` на `3468e71b`.
- **127 MCP-схем**; `cargo fmt --all -- --check`, `cargo clippy --locked
  --workspace --all-targets -- -D warnings`, `voxy_depgraph --test sources`
  (line budget) и `tools/check_engine_boundaries.py` — OK; wasm check
  `voxy_web --target wasm32-unknown-unknown` — OK.
- Актуальные сводки: [coverage matrix](unity-parity-coverage-2026-12-19.md),
  [status](unity-parity-status-2026-12-18.md), старый
  [audit](unity-parity-audit-2026-12-17.md) (помечен устаревшим).

## Что закрыто (REA-паритет)

- **Частицы**: lifecycle/emission/shapes, prewarm/speed, simulation space,
  forces, lifetime-by-speed, world collision + trigger-события/sub-emitters,
  trails (texture/UV, width/color curves, size/inherit color), texture sheet,
  render modes, sorting/fudge/size clamps, Play/Pause/Stop/clear/Emit,
  CustomData, Lights (bounded list), mesh particles во всех хостах с UV/
  texture.
- **Аудио**: полный набор AudioSource/Listener полей (rolloff custom curve,
  spatial/doppler/pan/spread, priority, reverb zone mix/bypass, velocity
  update mode, spatialize metadata), mixer groups/snapshots/runtime trims,
  sidechain ducking, 24 AudioReverbZone и AudioReverbFilter presets, low-pass
  custom cutoff curve, filters, RandomContainer, AudioRange, time seek,
  HRTF FIR profile + direction interpolation, процедурный AudioSampleProvider,
  host-injected AudioMicrophone PCM stream.
- **Навигация**: grid/polygon navmesh, NavAgent (speed/accel/avoidance/
  repath), NavGroup/BuildSettings, NavLinkData, areas/costs/filters, obstacles,
  query API, auto-bake (`SceneNavMesh::bake` + NavigationRuntime integration +
  `NavMeshBakeElement` host opt-in/overlay/diagnostics/checkpoint), baked
  world-space NavLinkElement links.
- **UI**: image modes/9-slice/tiled/filled/aspect fit, sprites/atlas,
  sprite/button transitions, text shadow/outline, rich text color/u/s/b/i/size,
  line/character/word spacing, best fit, overflow ellipsis, alignment, scale,
  AspectRatioFitter, content types/password masking/character limit/multiline
  input, dropdowns/tabs/controls/slider direction, scroll inertia+elasticity,
  CanvasGroup, layout groups, tooltips, accessibility, keyboard/pointer/
  scrollbar и web UI штат.
- **Локализация**: таблицы/fallback chain, startup locale, change events,
  pseudo-locale, named tables, date/time/currency, CLDR cardinal/ordinal,
  локализованные тексты/tooltip/dropdown/hints/assets/fonts/audio.
- **Видео (в пределах отложенного объёма)**: image-sequence player, events/
  state/checkpoint, seek/step/time/speed, aspect fit, sheet atlas, GIF→atlas
  decode, metadata (time_update_mode/render/time_reference/audio).
- **Физика/движок**: CCD, joints/motors, sleeping, layers, platforms, damping,
  gravity scale; 2D bodies/queries/sweeps/triggers + host wiring; host
  checkpoints, MCP schema, editor overlay/authoring.

## Осознанно вне объёма / отложено

1. Реальные видеоконтейнеры (mp4/webm/mov) и audio tracks — **отложено по
   решению пользователя**; GIF/atlas path есть.
2. WebCam и device-capture backend (microphone host-injected PCM API есть;
   `device` — metadata; getUserMedia/cpal не подключены).
3. Внешний SOFA/HRTF plug-in (inline FIR profile + interpolation есть),
   точные Unity-пресеты AudioReverb/AudioReverbFilter (аппроксимации).
4. GPU/parallel particle simulation/jobs, particle lights host rendering,
   soft bodies/cloth, 2D circle colliders/joints/layers.
5. NavMeshData pipeline (auto-bake runtime/editor есть), straight-segment
   navmesh raycast без riser-ов, >2-way HRTF interpolation, полный Unity
   SmartFormat/CLDR.

Эти пункты — задокументированные ограничения (см. coverage/status и отчёты
раундов), а не скрытые регрессии. REA-паритет в объёме, покрытом матрицей,
считается принятым на `3468e71b`.
