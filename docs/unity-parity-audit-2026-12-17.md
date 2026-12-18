# Аудит: чего не хватает сделанному в Voxy для паритета с Unity

> **Статус:** аудит отражает состояние до раундов Unity parity. После раундов 1–35 большинство пунктов закрыто; актуальный снимок — [unity-parity-status-2026-12-18.md](unity-parity-status-2026-12-18.md).

Дата: 17 декабря 2026 года. Аудит только фиксирует разрыв, код в этом раунде
не менялся. Сравнение — с установленным Unity 6000.7.0f1 (REA-инвентаризация
`UnityEngine.ParticleSystemModule` — 125 типов, 34 вложенных типа-модуля;
`UnityEngine.AudioModule` — 97 публичных типов; `UnityEngine.AIModule` — 32;
`UnityEngine.VideoModule` — 18; исходники встроенных пакетов
`com.unity.ugui` и `com.unity.localization`). Возможности Voxy взяты из
`crates/voxy_gameplay`, `voxy_audio`, `voxy_navigation` и UI/видео рантаймов.

Короткий вывод: ни одна из областей пока не является полным паритетом.
Лучше всего покрыты локализация (базовые строковые таблицы) и UI-картинки
(Sliced 9-slice); самые большие разрывы — у частиц (система кривых, модули,
рендер) и навигации (агенты, уклонение, запекание NavMesh).

## 1. Частицы

### Что уже есть

- Эмиссия: constant `rate`, `initial_burst`, `enabled`, `name`, глобальные
  `paused`, `burst`, `set_enabled`.
- Стартовые параметры: скорость, `spread`, `direction`/`cone_angle`,
  `lifetime`, `size`, `color`, `color_end`, `size_end`, `color_jitter`,
  `size_jitter`, `gravity`, `damping`; точки/сфера/коробка.
- Вращение: `rotation_min/max` и `angular_velocity_min/max` (только вокруг
  оси взгляда в билборде), сохраняется в нативном/редакторском рендере.
- Модули: `ForceField` (sphere/box/cylinder/torus; strength in/out, falloff,
  directed, vortex, repulsive, fixed, energy conservation), `Collider`
  (те же 4 формы, hollow/kill/restitution/friction), `Noise` (статичный
  value-noise в локальном пространстве: strength, frequency, scroll, seed,
  octaves).
- Суб-эмиттеры: birth/death, цель по имени, count, max_depth,
  inherit_velocity.
- Трейлы: `enabled`, `lifetime`, `min_vertex_distance`, `max_points`,
  линейные width/alpha start/end; рендер в editor/native.
- Простая симуляция CPU, детерминированный RNG; глобальный лимит capacity.

### Чего не хватает для Unity ParticleSystem

**Старт и эмиссия.** Нет `duration`, `loop`, `prewarm`, `startDelay`,
эмиссии по расстоянию (`rateOverDistance`), списка Burst (несколько
временных залпов), `simulationSpace` (Local/World/Custom), `simulationSpeed`,
`useUnscaledTime`, `scalingMode`, `playOnAwake`, per-emitter `maxParticles`,
`stopAction`, `ringBufferMode`/`ringBufferLoopRange`, `cullingMode`,
`emitterVelocityMode`. Нет `MinMaxCurve`/`MinMaxGradient`: стартовые
lifetime/speed/size/color/rotation — скаляры или линейные start→end, а не
кривые/случайные интервалы; нет 3D-размера, 3D-стартового вращения,
`flipRotation`, отдельной оси-зависимой скорости.

**Shape Module.** Только Point/Sphere/Box. В Unity есть Cone, Hemisphere,
Circle, Donut, Rectangle, Mesh, SkinnedMeshRenderer, SpriteRenderer и
свойства thickness/arc/angle/length/random direction/rotation/scale/
texture sampling/position/rotation/scale; ничего из этого нет.

**Модули, которых нет или которые неполны.**
- `VelocityOverLifetime`: нет linear/orbital/radial/speed modifier.
- `LimitVelocityOverLifetime`: нет limit/drag/dampen/separate axes.
- `InheritVelocity`: нет (inherit_velocity есть только у суб-эмиттеров).
- `ForceOverLifetime`, `ExternalForces`, `Lights`, `CustomData`: нет.
- `ColorOverLifetime`: только линейный переход `color → color_end`, нет
  градиента/кривой/alpha-keys. `ColorBySpeed`: нет.
- `SizeOverLifetime`: только линейный `size → size_end`, нет кривых и
  раздельных осей. `SizeBySpeed`: нет.
- `RotationOverLifetime`: только один Z-угол + постоянная angular velocity;
  нет кривых, отдельных X/Y/Z, `RotationBySpeed`: нет.
- `Noise`: нет времени/scrollSpeed (scroll — статический сдвиг), damping,
  octave multiplier/scale/quality, remap, separate axes, position/rotation/
  size amount. Это неполный аналог NoiseModule.
- `Collision`: только аналитические формы эмиттера, без коллайдеров мира,
  плоскостей, collision-слоёв, bounce/dampen/lifetimeLoss/minKillSpeed,
  `sendCollisionMessages`, colliderForce, quality/voxelSize, dynamic
  colliders, interior collisions. `ParticleSystemForceField` в Unity —
  другой, более широкий набор (gravity, drag, rotation attraction, vector
  field, start/end range, length и др.), у нас только ортогональный
  аналитический subset.
- `TriggerModule` (inside/outside/enter/exit, коллайдеры, probability): нет.
- `SubEmitters`: только birth/death, без collision-типа, вероятности
  emit probability и наследования rotation/size/etc.; цель — имя эмиттера.
- `TrailModule`: нет textureMode/textureScale, worldSpace, dieWithParticles
  как настройки, sizeAffectsWidth/sizeAffectsLifetime, inheritParticleColor,
  width/color-over-trail кривых, ribbonCount, shadowBias,
  splitSubEmitterRibbons, attachRibbonsToTransform, generateLightingData;
  лента исчезает вместе с частицей, рендер без UV/текстуры.
- `TextureSheetAnimationModule` (tilesX/Y, fps, mode, startFrame,
  cycleCount, rowMode, flipU/V, sprites): полностью отсутствует.
- `LifetimeByEmitterSpeedModule`, `ColliderData` и particle jobs/API для
  чтения/записи частиц (`GetParticles/SetParticles`, EmitParams): нет.

**События.** Нет `OnParticleCollision`, `OnParticleTrigger`, collision
messages/frame-ready событий частиц.

**Рендер.** Частицы — только одноцветные `UiQuad`-билборды без текстур,
материалов, render modes (stretch/velocity/horizontal/vertical billboard,
mesh, sprite), mesh renderer, sorting/alignment, trail material, fog/
lighting/shadow bias, GPU instancing; `ParticleSystemRenderer` как таковой
отсутствует. В web рендера частиц нет вообще.

## 2. Аудио

### Что уже есть

- Источник: `asset`, import settings, `bus`, `gain`, `looping`, `spatial`,
  `near`/`far`, `reverb_send`; конус (`AudioCone`), диапазон
  (`AudioRange`), громкость/fade, pitch (runtime API), pause/seek/stop,
  фильтры `LowPass`, `HighPass`, `Distortion`, `Echo`, `Chorus`.
- Listener: atmosphere temperature/humidity/pressure + позиционная пространственная
  обработка (ITD, head shadow, pinna, occlusion, Doppler, air absorption).
- Пространственный реверб: `AudioReverb` (room_size/absorption/wet/damping/
  pre_delay/falloff), 16 шин с gain, ramp/fade; audio checkpoint.
- Фильтры: biquad low/high-pass, tanh distortion, feedback echo с
  ограниченным хвостом, chorus с модуляцией и hint латерализации.

### Чего не хватает для Unity AudioModule

- **Фильтры:** нет `AudioReverbFilter` (preset, dry/room/roomHF/decayTime/
  decayHFRatio/reflections/reverb/diffusion/density и др.) как отдельного
  per-source фильтра; `AudioReverb` — это зонный реверб с другой моделью.
  `AudioChorusFilter`: нет `feedback`, трёх wetMix (`wetMix1/2/3`);
  `AudioLowPassFilter`: нет `customCutoffCurve`; echo ограничен 1000 ms
  (Unity 5000) и decay ≤0.99; ширина/диапазоны параметров уже, чем в Unity.
- **Микшер:** нет `AudioMixer`, `AudioMixerGroup`, `AudioMixerSnapshot`,
  routing групп, snapshots/transitions, exposed parameters; у Voxy только
  плоские шины с gain/ramp.
- **AudioSource:** нет authored `pitch`, `time`/`timeSamples`, `panStereo`,
  `spatialBlend`, `spatialize`/`spatializePostEffects`, `reverbZoneMix`,
  `bypassEffects`/`bypassListenerEffects`/`bypassReverbZones`, `dopplerLevel`,
  `spread`, `priority`, `mute`, rolloff modes (`AudioRolloffMode` + curve),
  `minVolume`/`maxVolume`, `rolloffFactor`, `velocityUpdateMode`,
  outputAudioMixerGroup, generator/resource, `ignoreListenerVolume/Pause`,
  `playOnAwake`.
- **AudioListener:** есть только atmosphere; нет `volume`, `pause`,
  `velocityUpdateMode`.
- **AudioReverbZone:** Voxy-модель не покрывает preset/поля Unity (room,
  roomHF, roomLF, decayTime/HFRatio, reflections/delay, reverb/delay,
  HFReference, LFReference, diffusion, density, minDistance/maxDistance,
  roomRolloffFactor); зоны Voxy — это AABB комнаты, а не сферический
  пресет-зон.
- **Нет:** `AudioRandomContainer`, `AudioSampleProvider`, `Microphone`,
  `WebCamTexture`, `AudioSpatializer`/HRTF-плагинов, Playables-интеграции
  (`AudioClipPlayable`/AudioMixerPlayable), `OnAudioFilterRead`,
  `AudioSettings`, streamed/async `AudioClip.LoadAudioData`. Аудио-«range»
  — расширение Voxy, прямого аналога в Unity нет (там это делается через
  time/loop).

## 3. Навигация

### Что уже есть

- Сеточная (heightfield/grid) и полигональная навигация: `NpcDestination`,
  `NpcNavMeshDestination`, `NavPolygonElement`, `NavLinkElement`,
  `NavBoundsElement`, `NavGroupElement` (height/climb/slope/radius),
  `NavAreaElement` (AABB, cost 0.1..100, area_filter allow-list),
  `NavigationFollower`, динамический replan/fingerprint v3.
- Детерминированный путь с учётом стоимости областей, фильтрации,
  границ; цели в исключённой области отклоняются.

### Чего не хватает для Unity NavMesh

- **NavMeshAgent** практически отсутствует: `NavigationFollower` ведёт
  waypoint-курсор и двигает CharacterBody со скоростью тела; нет authored
  `speed`, `acceleration`, `angularSpeed`, `stoppingDistance`, `autoBraking`,
  `autoRepath`, `autoTraverseOffMeshLink`, `radius`, `height`, `baseOffset`,
  `avoidancePriority`, `obstacleAvoidanceType`, `areaMask`/`walkableMask`,
  `agentTypeID`, `updatePosition`/`updateRotation`/`updateUpAxis`, статусов
  `pathPending/pathStatus/velocity/desiredVelocity/steeringTarget/
  remainingDistance/isOnNavMesh/isStopped`.
- Нет локального **avoidance** (RVO/obstacle avoidance, prediction time,
  pathfindingIterationsPerFrame), нет `NavMeshObstacle` (carving, shape,
  center/size, radius/height, carveOnlyStationary, carvingMoveThreshold,
  carvingTimeToStationary, velocity).
- Нет `NavMeshBuildSettings` и полноценного запекания: agentRadius/Height/
  Slope/Climb, ledgeDropHeight, maxJumpAcrossDistance, minRegionArea,
  overrideVoxelSize/voxelSize, overrideTileSize/tileSize, maxJobWorkers,
  buildHeightMesh; Voxy-группы только параметризуют grid-инфляцию и
  clearance. Автоматического NavMesh из коллайдеров сцены, NavMeshData/
  NavMeshDataInstance, NavMeshBuilder, agent types нет.
- `NavMeshLinkData` шире нашего `NavLinkElement`: нет width, area,
  agentTypeID; `NavMeshLinkInstance`, `OffMeshLink` (activated, occupied,
  costOverride, biDirectional, navMeshLayer, area, autoUpdatePositions) —
  нет. `NavMeshQueryFilter` (costs, areaMask, agentTypeID) не реализован:
  есть только allow-list `area_filter` и глобальная стоимость области,
  без per-query cost overrides и масок агентов.
- Нет low-level API (`NavMeshQuery`, `NavMeshWorld`, `PolygonId`,
  `NavMeshLocation`, `Raycast/SamplePosition/CalculatePath`-аналогов в
  объёме Unity), `NavMeshModifier`/build markup, debug settings.
- Плюсы Voxy, которых нет в этом виде у Unity: детерминированный
  fingerprint/replan, AABB-bounds, area costs как объёмы; их не терять.

## 4. UI-изображения и 9-slice

### Есть

`UiImage { texture, uv_min/uv_max, borders[4], tint }` — Sliced-режим
9-slice, UV-обрезка, clip, tint, текстура через asset key/path.

### Чего не хватает для Unity UGUI `Image`/`RawImage`

- Нет `Image.Type`: Simple / Sliced / **Tiled** / **Filled**. У нас только
  Sliced (при нулевых borders — stretch).
- Нет `FillMethod` (Horizontal, Vertical, Radial90, Radial180, Radial360),
  `fillOrigin`, `fillAmount`, `fillClockwise` — прогресс-бар/радиальный
  fill через картинку невозможен.
- Нет `preserveAspect`, `fillCenter`, `pixelsPerUnitMultiplier`,
  `useSpriteMesh`, `alphaHitTestMinimumThreshold`.
- Нет спрайтов/атласов как Unity `Sprite` (пиксели на юнит, border на
  спрайте, `overrideSprite`, `sprite`+material), нет material/shader и
  `maskable`/`raycastTarget`-семантики Image; нет CanvasGroup (alpha,
  interactable, blocksRaycasts, ignoreParentGroups) и Canvas/Scaler как
  отдельного слоя.
- Нет анимации/переходов по Image (кроме VideoPlayer, подменяющего
  texture).

## 5. Локализация

### Есть

Одна `LocalizationTable` (default/fallback locale, entries с переводами),
`LocalizationLocale`, `UiLocalizedText` с `{name}` и экранированием;
BCP47-подобная валидация, лимиты, snapshot-резолвинг для `UiElement.text`
и производной accessibility-строки.

### Чего не хватает для `com.unity.localization`

- Нет **Smart Format**: плюрализация, пол/select, условные форматы,
  вложенные плейсхолдеры, форматирование чисел/дат, списки, persistent
  variables. У нас только плоская подстановка строк.
- Нет `AssetTable`: локализованных `Sprite`/`Texture`/`AudioClip`/
  `GameObject`, компонентов `LocalizeStringEvent`, `LocalizeSpriteEvent`,
  `LocalizeTextureEvent`, `LocalizeAudioClipEvent`, `LocalizeStringListEvent`,
  `LocalizedGameObjectEvent`.
- Нет `LocalizationSettings`/locales provider/startup selectors:
  автоматического выбора системного языка, preload behavior, событий
  смены локали, async operations; выбор локали — только компонент сцены.
- Нет `StringTableCollection`/`SharedTableData`/TableReference/ключей-
  идентификаторов как отдельных таблиц, `DetailedLocalizationTable`,
  метаданных/комментариев, pseudo-localization, property variants/tracked
  objects, Addressables-загрузки таблиц.
- Не локализуются `UiTextInput.text`, `UiTooltip.text`,
  `UiDropdown.options`, `UiInputHints` и произвольные accessibility-строки;
  нет plural rules для русского/арабского и т.п.
- Только одна активная таблица и один locale на сцену; нет нескольких
  таблиц/коллекций и вложенных таблиц.

## 6. VideoPlayer

### Есть

`VideoPlayerElement` — image-sequence: frames[] (≤240 ключей текстур), fps
0.1..120, loop, autoplay, start_frame, name; `SceneVideoRuntime` с
play/pause/stop/seek(frame)/frame/state, плавным временем кадра,
обновлением `UiImage.texture`, обработкой replaced/disabled/removed,
web-preload. API checkpoint есть, но хостовые checkpoint'ы (editor
PlaySession/native Slot) его пока не сохраняют.

### Чего не хватает для UnityEngine.Video.VideoPlayer

- Нет декодирования контейнеров/кодеков (mp4/webm/mov), `VideoClip`,
  `VideoSource.Url/VideoClip`, URL/стриминга, подготовки `isPrepared`/
  `waitForFirstFrame`, размера/длительности/pixelAspect, alpha/sRGB.
- Нет `renderMode` (RenderTexture / Material / APIOnly / Camera),
  `targetCamera`, `targetTexture`, `targetMaterialRenderer/Property`,
  `aspectRatio`, `targetCameraAlpha`, `targetCamera3DLayout`.
- Нет `timeUpdateMode` (DSP/GameTime/UnscaledGameTime/Capture), `time`,
  `clockTime`, `playbackSpeed`, `timeSource`/`timeReference`/
  `externalReferenceTime`, `skipOnDrop`, `frameCount`/`frameRate` как
  метаданных клипа, `sendFrameReadyEvents`.
- Нет аудиодорожек: `audioTrackCount`, `controlledAudioTrackCount`,
  `audioOutputMode`, `directAudioVolume`.
- Нет событий готовности/конца, `isPlaying`/`isPaused` как authored
  состояния полностью (есть во внутреннем state), `step` вперёд, `url`.
- Нет сохранения состояния видео в editor/native checkpoint (см. выше).

## 7. Трейлы/ленты частиц

Есть линейные width/alpha и lifetime; нет `mode` (ribbon), `ratio`,
`textureMode`/`textureScale`, локального/мирового пространства,
`dieWithParticles` как настройки (сейчас всегда умирают с частицей),
`sizeAffectsWidth`, `sizeAffectsLifetime`, `inheritParticleColor`,
`colorOverTrail`, `widthOverTrail` (кривые), `ribbonCount`, `shadowBias`,
`splitSubEmitterRibbons`, `attachRibbonsToTransform`,
`generateLightingData`, UV/текстуры; лента — усреднённые билборд-квад-сегменты,
без плавных соединений и без web-рендера.

## 8. Прочие ранее сделанные вещи

- `AudioRange` — расширение Voxy (в Unity прямого компонента нет);
  использует `AudioSource.time/timeSamples`/loop-механику Unity, которую
  Voxy реализовал по-своему.
- `SceneStreamZone` (группы сцены по расстоянию) — это не Unity
  SceneManager/Addressables: нет аддитивных сцен, асинхронной загрузки
  ассетов/префабов, activation callbacks; потоковый только уже загруженный
  SceneDocument.
- Nav areas/bounds/groups — полезные расширения, но `NavMeshBuildSettings`,
  `NavMeshAgent`, avoidance, obstacle carving, agent types и automatic
  navigation-mesh bake остаются главными пробелами (см. раздел 3).

## 9. Что делать следующим, по приоритету

1. **Частицы — система кривых/градиентов и модулей.** Ввести `MinMaxCurve`/
   `MinMaxGradient`-представление и добавить VelocityOverLifetime,
   Color/SizeOverLifetime, RotationOverLifetime, LimitVelocity, Force/
   InheritVelocity, Color/Size/RotationBySpeed, Lights, CustomData; затем
   TextureSheetAnimation и текстурированный/мешевый ParticleSystemRenderer.
   Это самый большой разрыв с Unity.
2. **Навигация — агент и запекание.** NavMeshAgent-параметры (speed,
   acceleration, angularSpeed, stoppingDistance, autoBraking/repath,
   radius/height/areaMask), local avoidance, NavMeshObstacle carving,
   NavMeshBuildSettings + baked NavMesh из коллайдеров, NavMeshLinkData
   width/area/agentType, query-filter costs/areaMask.
3. **Аудио — микшер и фильтры.** AudioReverbFilter, AudioMixerGroup/
   Snapshot, полные параметры AudioSource (pitch, rolloff mode, spread,
   priority, mute, spatialBlend), AudioListener volume/pause, chorus
   feedback/wetMix1-3, custom cutoff curve, увеличенные limits echo.
4. **Видео.** Декодер (FFmpeg/платформенный backend) и VideoClip/URL,
   время/скорость/aspect/рендер-цели/аудио-треки/события; либо явно
   оставить image-sequence как отдельный облегчённый путь и добавить
   checkpoint хозяев.
5. **UI Image.** Режимы Tiled/Filled, fillAmount/FillMethod/fillOrigin,
   preserveAspect, fillCenter, pixelsPerUnitMultiplier, спрайты/атласы,
   CanvasGroup.
6. **Локализация.** SmartFormat/pluralization, localized assets/
   component localizers, автоматический выбор языка/события смены,
   коллекции таблиц; расширить охват на tooltip/dropdown/input hints/
   text input.
7. **Трейлы.** Кривые width/color, texture/UV, sizeAffectsWidth/Lifetime,
   inheritParticleColor, dieWithParticles, ribbonCount, local space;
   web-рендер частиц.

### Быстрые победы (малый объём)

- AudioChorus feedback + wetMix1-3, customCutoffCurve low-pass, echo
  пределы; AudioListener volume/pause; authored AudioSource pitch/mute/
  rolloff mode.
- UI Image preserveAspect/fillCenter/fillAmount.
- Localization: плюрализация/SmartFormat-минимум, локализация tooltip/
  dropdown/input hints, событие смены locale.
- VideoPlayer: time-based seek + playbackSpeed + aspectRatio + end/ready
  events + checkpoint хостов.
- Трейлы: width/color кривые, textureScale/UV, dieWithParticles,
  sizeAffectsWidth.
- Частицы: duration/loop/prewarm/startDelay, rateOverDistance, список
  Burst, simulationSpace/speed, MinMaxCurve для размера/цвета/скорости.
