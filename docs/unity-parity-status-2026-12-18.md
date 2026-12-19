# Unity parity: текущий статус после 54 раундов

Дата: 19 декабря 2026 года. Это снимок покрытия после раунда 54
([unity-parity-round-54-2026-12-19.md](unity-parity-round-54-2026-12-19.md)).
Старый аудит [unity-parity-audit-2026-12-17.md](unity-parity-audit-2026-12-17.md)
описывает состояние до раундов и во многом устарел; раунды 1–54 закрыли
большинство его «быстрых побед» и значительную часть крупных пунктов.

- MCP-каталог: **127** схем. Полный test suite: **8382 passed, 0 failed, 433
  ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown` — OK.
- Раунды 1–54 покрывают: частицы, аудио, навигацию, UI, локализацию, видео
  (image-sequence/atlas), web/native/editor host-интеграции, editor MCP.

## Частицы

Реализовано: emission/lifecycle/shapes, prewarm/speed, simulation space
Local/World, external forces, lifetime-by-speed, world collision + trigger
события/sub-emitter, trails (texture/UV), texture sheet, render modes
(billboard/stretched/horizontal/vertical), sorting/fudge/min-max size, Play/
Pause/Stop/clear + Emit API, `CustomData` + `Lights` (bounded list), mesh particles
(`ParticleMeshRenderer3D` templates) в editor/native/web.

Остаётся/ограничения: Lights — API-only (хосты их не рендерят); mesh particles
flat unlit vertex colour/texture (template UVs + emitter texture, texture_sheet
к mesh не применяется), без normals/lighting/GPU instancing; нет particle
jobs/GPU-симуляции; CustomData без curves/modes; Lights без ratio/prefab.

## Аудио

Реализовано: AudioSource поля (pitch/mute/priority/pan_stereo/spatial_blend/
doppler/rolloff mode+factor/min-max volume/custom rolloff curve/bypass/
reverb_zone_mix/bypass zones/listener effects/spatialize metadata/velocity
update mode); rolloff custom curve; AudioListener volume/pause/velocity mode;
mixer groups/snapshots/runtime API; AudioReverbZone 24 пресета; AudioReverbFilter
с пресетами; low-pass custom cutoff curve; chorus/echo/distortion/high-pass/
low-pass фильтры; AudioRange; RandomContainer; priority stealing; time/
timeSamples seek; playOnAwake; spatial ITD/head-shadow/pinna/notch/air
absorption/occlusion.

Остаётся/ограничения: **WebCam**; Microphone — host-injected PCM stream (раунд 53,
без device backend/permissions); HRTF FIR-profile есть (раунд 46, inline direction
taps, nearest-direction, без внешнего SOFA/plug-in);
AudioSampleProvider; Unity-бит-точные пресеты — аппроксимации; часть Unity
AudioMixer features (effects/ducking) не моделируется.

## Навигация

Реализовано: grid/polygon navmesh, NavAgent параметры, avoidance, auto-repath,
Play-интеграция, NavGroup/NavMeshBuildSettings metadata, NavLink width/area/
agent group, NavMeshBuildSettings, NavArea costs/filters, NavObstacle carving,
query API (raycast/path/status/sample), NavMeshLinkData metadata, **auto-bake**
`SceneNavMesh::bake`/`bake_with_group` с `NavMeshBakeSettings` (grid → convex
polygons, risers, areas, agent radius/height).

Остаётся: auto-bake API + NavigationRuntime integration + `NavMeshBakeElement`/
host opt-in/editor overlay есть (раунды 29, 40, 43); нет NavMeshData pipeline;
max_jump_across_distance/ledge_drop не дают polygon portals; crossing boundary
profiles → ошибка; raycast straight-segment planar.

## UI

Реализовано: image modes (simple/sliced/tiled/filled, fillMethod/origin/amount,
preserve aspect, aspect-fit), sprites/atlas, `UiSpriteImage`/`UiSpriteTransition`
(normal/hover/pressed/disabled), button color transitions, text shadow/outline/
rich text colors + `<u>/<s>/<b>/<i>/<size>`, text alignment, text scale, UiAspectRatioFitter, UiTextSpacing
(line/character/word), UiTextBestFit, UiTextOverflow (max lines/ellipsis),
input placeholder/read-only/content types/password masking/character_limit/line_type multiline, dropdown/tabs/
checkbox/radio/slider (direction), scroll inertia+elasticity, CanvasGroup,
layout groups, tooltip, accessibility labels; keyboard/pointer/scrollbar.

Остаётся/ограничения: overflow не применяется к focused editable input;
многострочный input без вертикального скролла/Up-Down caret; CanvasScaler/anchors система —
относительные rect; нет GPU pixel-diff для некоторых host-функций.

## Локализация

Реализовано: tables/fallback chain, startup locale, events, pseudo-locale,
named tables, date/time/currency directives, CLDR cardinal plural (30+ языков),
ordinal/selectordinal, localized UI texts/tooltips/dropdowns/hints/assets,
localized fonts/audio.

Остаётся: нет полного SmartFormat (условия/математика), нет всех CLDR
ordinal/plural тонкостей (compact-decimal), limited table collections.

## Видео

Реализовано: image-sequence VideoPlayer (loop/autoplay/start_frame/fps/speed/
seek/time), events/State/checkpoint, aspect fit, time_update_mode, step_frames/
seek_relative/clock_time/is_looping, sprite-sheet atlas (`VideoSpriteSheet`),
render_mode/time_reference/wait/skip metadata; **GIF → sprite-sheet atlas**:
`voxy_render::ImageAsset::decode`/`decode_gif_atlas` декодируют GIF87a/GIF89a
(все кадры: sub-rect, transparency, disposal Keep/Any/Background/Previous) в
один RGBA8-атлас с auto grid `columns=ceil(sqrt(frame_count))`,
`rows=ceil(frame_count/columns)` (1→1x1, 5→3x2, 7→3x3; ≤240 кадров, пустые
хвостовые ячейки прозрачны); `ImageAsset::gif()`/`GifAtlasInfo` — grid,
`frame_width`/`frame_height`, `delays_cs`, `average_frames_per_second`;
лимиты `ImageLimits` (source_bytes, dimension для логического экрана и осей
атласа, pixel_bytes на пиковый RGBA-бюджет). Тот же
`VideoPlayerElement.sheet` с `texture: "ui/clip.gif"` пишет UV ячейки без
изменений; `source_size` = размер кадра (на `UiImage` или на плеере с
non-no_scaling `aspect_ratio`); редактор/native/web UI loaders используют
общий `ImageAsset::decode`; schema summary обновлён, каталог 119.

Остаётся/ограничения: **нет реального декодирования видео-контейнеров
(mp4/webm/mov)** и audio track; `VideoRenderMode`/`time_reference`/wait/skip —
metadata only; нет URL/VideoClip/streaming; нет render targets/camera planes.
GIF: background color index игнорируется (фон и Disposal Background →
прозрачный, как в `image`/browser); кадровые задержки — metadata only
(VideoPlayer использует постоянный `frames_per_second`, автор берёт
`average_frames_per_second`); ≤240 кадров (auto grid ≤16×16); нет
GIF-кодировщика/пережатия; размер ячейки = logical screen (sub-rect кадры
вписываются в него).

## Web / native / editor hosts

Web: pointer hover, wheel, drag-scroll, scrollbars, tooltip, keyboard dispatch
(typing/edit/navigation/clipboard/IME), control indicators, caret/selection,
focus ring, mesh particles, UI codecs, locale wiring; native & editor: mesh
particles, text spacing/best-fit/overflow/italic, UiSpriteTransition, slider
direction, scroll elasticity, etc.

Остаётся: web full pixel E2E не для всех фич; no device microphone/camera;
 audio devices — только playback на native.

## Явно не сделано (крупные пункты)

1. Реальные video-контейнеры (mp4/webm/mov) и audio-tracks; GIF atlas-codec
   slice есть (раунд 41).
2. Microphone/WebCam capture и измеренный HRTF/SOFA spatializer plug-in.
3. GPU particle simulation/jobs, particle lights rendering.
4. Unity-бит-точные AudioReverb/AudioReverbFilter presets (Voxy approximations).
5. Полный Unity SmartFormat и все CLDR nuances.
6. Auto-bake API, NavigationRuntime integration и host opt-in/editor settings/
   inspector/overlay есть (раунды 29, 40, 43); NavMeshData pipeline — нет.
7. Часть хостовых GPU render target/camera plane путей VideoPlayer.

## Раунды 36–41

- 36: ui_probe italic visibleBounds; первый status/audit snapshot.
- 37: textured mesh particles (template UVs + emitter texture, per-texture batches).
- 38: UiAspectRatioFitter; VideoPlayer audio output/track metadata.
- 39: rich-text `<size=N>` mixed-size layout; UiTextInput.character_limit.
- 40: NavigationRuntime auto-bake integration; UiTextInput.line_type multiline.
- 41: animated GIF → sprite-sheet atlas (ImageAsset GIF decode).

- 42: матрица покрытия REA и актуализация статуса.
- 43: `NavMeshBakeElement` + editor/native/web opt-in auto-bake, baked overlay/diagnostics/checkpoint.

- 44: ParticleTrail3D `width_over_trail`/`color_over_trail`, `size_affects_width`,
  `size_affects_lifetime`, `inherit_particle_color`; legacy bits exact.

- 45: world-space NavLinkElement на baked navmesh (snap, cost/area/group, capacity,
  fingerprint/link_count).

- 46: HRTF profile (AudioHrtfProfileElement + per-ear FIR convolution, spatial_blend
  crossfade, checkpoint, legacy exact).

- 47: `RigidDamping3D` (linear/angular drag, exp decay до solver, все dynamic
  kinds, legacy exact).

- 48: `RigidGravityScale3D` (per-body gravityScale pre-step impulse, все dynamic
  kinds, legacy exact).

- 49: `AudioMixerDuckElement` sidechain ducking (activity by source group/
  descendants, attack/release envelope, target gain multiply, checkpoint).

- 50: `BoxTrigger2D` + `Scene2dTriggerTracker` (SAT overlap, Enter/Exit,
  checkpoint; API-only).

- 51: `AudioSampleProviderElement` процедурный waveform (sine/square/triangle/saw)
  источник с provider override и checkpoint.

- 52: 2D trigger host wiring (editor/native/web Play ticks, 3D→2D order,
  checkpoints/portable restore).

- 53: `AudioMicrophoneElement` + `push_microphone_pcm` host-injected PCM ring,
  sync clip/loop/restart, transient checkpoint.

- 54: HRTF `interpolate`: two-nearest angular-distance tap blend, zero-padded per-ear
  taps, checkpoint wire unchanged.
