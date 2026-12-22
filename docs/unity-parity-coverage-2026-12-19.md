# Unity parity: матрица покрытия REA-областей (раунд 54)

Дата: 19 декабря 2026 года. Сводка по [статусу](unity-parity-status-2026-12-18.md)
и раундам [1–54]. Полный suite: **8382 passed / 0 failed / 433 ignored**,
MCP-каталог **127** схем, `origin/main` на `3468e71b` (после раунда 54).

| REA-область | Реализовано (сжато) | Раунды | Остаётся |
| --- | --- | --- | --- |
| ParticleSystemModule | emission/lifecycle/shapes, prewarm/speed, simulation space, forces, lifetime speed, collision/trigger, trails texture/UV + width/color curves/size/inherit color, texture sheet, render modes, sorting/fudge/size, Play/Pause/Stop/Emit, CustomData, Lights (list), mesh particles all hosts (UV+texture) | 7–12, 17–20, 22, 25, 31–32, 37 | GPU jobs, lights host rendering, flat unlit mesh (no normals/lighting), no particle jobs |
| AudioModule | source/listener fields, rolloff custom curve, mixer groups/snapshots/runtime, 24 AudioReverbZone presets + AudioReverbFilter presets, low-pass custom cutoff curve, reverb mix/bypass, velocity modes, spatial ITD/head-shadow/pinna/air/occlusion, filters, range/random container/priority/seek, HRTF FIR profile, AudioMixer sidechain ducking, procedural AudioSampleProvider, host-injected AudioMicrophone PCM, HRTF direction interpolation | 13–16, 20, 23–24, 27–29, 33, 38, 46 | WebCam, microphone device backend, external SOFA/spatializer plug-in, AudioMixer effects; presets approximate |
| Physics 2D | oriented box rigid/static bodies, CCD, SAT queries/sweeps, BoxTrigger2D + Scene2dTriggerTracker with host tick wiring/checkpoint | 50, 52 | no circle colliders/joints/layers; triggers catch active RigidBody2D only (pose-sampled) |
| Physics 3D | rigid boxes/spheres/capsules/composites/oriented/mesh, CCD, joints/motors, sleeping, sweeps/raycasts/queries, collision layers, mobile platforms, damping, gravity scale | 4–6, 20, 47–48 | no soft bodies/cloth; legacy translation-only boxes have no angular state; Euler/analytic only |
| AIModule / Navigation | grid + polygon navmesh, NavAgent params/avoidance/repath, Play integration, NavGroup/build settings/link data, query API, area costs/filters, obstacles, auto-bake API + NavigationRuntime integration + `NavMeshBakeElement` host/editor opt-in, baked overlay/diagnostics/checkpoint, baked world-space NavLinkElement links | 13–19, 29, 40, 43 | NavMeshData pipeline; jump/ledge portals; straight-segment raycast; web/no browser E2E |
| UnityEngine.UI | image modes/9-slice/tiled/filled/aspect fit, sprites/atlas, sprite transitions, button transitions, text shadow/outline, rich text color/u/s/b/i/size, spacing line/char/word, best fit, overflow ellipsis, alignment/scale, aspect ratio fitter, content types/password masking/character limit/multiline, dropdowns/tabs/controls/slider direction, scroll inertia/elasticity, canvas group, layout groups, tooltip, accessibility | 13–16, 19, 21–23, 25–27, 30, 32, 34–36, 38–40 | overflow not in focused editable; multiline no vertical scroll/Up-Down caret/per-row bidi; no CanvasScaler/anchor model; limited GPU pixel diff |
| Localization | tables/fallback chain, startup locale, change events, pseudo-locale, named tables, date/time/currency, CLDR cardinal 30+ языков, ordinal/selectordinal, localized texts/tooltips/dropdowns/hints/assets/fonts/audio | 14–15, 17, 21, 26 | full SmartFormat, all CLDR nuances (compact decimal), full table collections |
| VideoModule | image-sequence player (loop/autoplay/start/fps/speed/seek/step/time), events/state/checkpoint, aspect fit, time_update_mode, sprite-sheet atlas, render/time_ref/wait/skip metadata, audio metadata, GIF→atlas decode | 15, 21, 24, 28, 34, 38, 41 | mp4/webm/mov containers & audio tracks; URL/streaming; render targets/camera planes; GIF delays metadata only, cap 240 |
| Web/native/editor hosts | pointer hover, wheel, drag-scroll, scrollbar, tooltip, keyboard dispatch, control indicators, caret/selection, focus ring, mesh particles, UI codecs, locale, text features, image/GIF decode | 16–18, 21, 24, 30, 32, 37, 41 | web pixel E2E not all features; no device microphone/camera; audio devices playback-only on native |

## Приоритетные незакрытые пункты

1. Реальные video-контейнеры (FFmpeg/платформенный backend), audio-tracks.
2. WebCam/device capture backend (microphone host-injected PCM есть); внешний SOFA/spatializer plug-in (HRTF FIR-profile есть).
3. GPU particle simulation/jobs; particle lights rendering.
4. Точные Unity-пресеты AudioReverb/AudioReverbFilter (сейчас — аппроксимации).
5. Полный SmartFormat/CLDR; NavMeshData pipeline; soft bodies/GPU particle jobs.

Каждый раунд имеет отчёт `docs/unity-parity-round-<N>-*.md`; подробности —
в [status-документе](unity-parity-status-2026-12-18.md).

## Дополнение от 22 декабря 2026 (tmtl-goals, вне снимка раунда 54)

Проверено реальными тестами на текущем дереве (исходная таблица раунда 54 выше сохранена как исторический снимок):

- **AIModule `web/no browser E2E` — закрыт.** Браузерный динамический E2E `tools/test_web_navigation.py` (`web/tests/project-navigation.mjs`) существует и повторно прогнан на Chrome Canary `162.0.8231.0` (`target/web-navigation-e2e`): WebGPU и WebGL проходят, `cross_backend_equal: true`. Проверены replan вокруг препятствия за спиной NPC без потери прогресса маршрута, detour при препятствии на пути, восстановление прямого маршрута при переносе в задний ряд, удаление препятствия и достижение цели.
- **AIModule `straight-segment raycast` — реализован (planar + 3D surface).** `NavMesh::raycast` (планарный straight walkability raycast по выпуклым полигонам с allow-list маской) существует с раунда 7 (`628bca1e7`); 22 декабря добавлен непланарный 3D surface‑raycast `NavMesh::raycast_3d(from, to, max_height_delta, allowed)` (`crates/voxy_navigation/src/navmesh/query.rs`): пересечение XZ‑проекции сегмента с контуром полигона, точное линейное интервальное условие по допуску высоты `max_height_delta` (покрывает склоны и ступени, для которых планарный `raycast` возвращает `hit`), outward XZ‑нормаль границы или upward‑нормаль при выходе из полосы высот, игнор off‑mesh links, fail‑closed при NaN/отрицательном допуске/неверной длине маски. `cargo test -p voxy_navigation` — 48/48 PASS, clippy `-D warnings` чист.
- **AIModule «Остаётся» с учётом дополнения:** `NavMeshData` pipeline; jump/ledge polygon portals (`max_jump_across_distance`/`ledge_drop` не создают polygon portals; off‑mesh links в сетке есть отдельно). Остальные строки «Остаётся» выше в этом проходе не переоценивались.
