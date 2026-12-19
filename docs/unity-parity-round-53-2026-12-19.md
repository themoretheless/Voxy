# Unity parity, раунд 53: AudioMicrophone — host-injected PCM stream

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-52-2026-12-19.md](unity-parity-round-52-2026-12-19.md).
MCP-каталог 126 → **127** схем (`game.audio-microphone.v1`).

## AudioMicrophoneElement

- Новый serde-компонент `AudioMicrophoneElement` (`game.audio-microphone.v1`,
  deny_unknown_fields) на same-owner `AudioSource`: `device: Option<String>`
  (omitted when None; непустой, ≤1024 байта, без control chars),
  `sample_rate_hz: u32` 8000..=48000 default 48000, `buffer_seconds: f32`
  0.05..=2.0 default 0.25, `loop: bool` default true (Rust-поле `looping`,
  JSON-имя `loop`). Валидируется на всех владельцах (active/inactive);
  same-owner `AudioSource` обязателен; конфликты с
  `game.audio-sample-provider.v1` и `game.audio-random-container.v1`
  rejected (extraction + runtime preflight).
- Микрофон **переопределяет** `AudioSource.asset`: пустой asset разрешён,
  непустой валидируется и игнорируется, import recipe не эмитится (как у
  provider). Без микрофона/провайдера/контейнера пустой asset — прежняя
  legacy-ошибка. `AudioSource::valid()` не изменён; добавлен
  `AudioSource::valid_with_clip_source(bool)` (provider-совместимый
  `valid_with_sample_provider` остался alias-ом).
- `AudioSource.looping` для микрофона валидируется/чекпойнтится, но
  эффективный loop — `AudioMicrophoneElement.loop` (JSON `loop`): `loop=true`
  (default) зацикливает ring-buffer clip даже при `AudioSource.looping=false`;
  `loop=false` — one-shot. Локальный `set_source_looping` меняет живой mixer
  voice до ближайшего clip reload (как и прочие локальные override); authored
  источник истины для микрофона — его `loop`.
- Exports: `AudioMicrophoneElement`, `AUDIO_MICROPHONE_SCHEMA`,
  `AUDIO_MICROPHONE_SAMPLE_RATE_MIN_HZ/MAX_HZ`,
  `AUDIO_MICROPHONE_BUFFER_SECONDS_MIN/MAX`, `AUDIO_MICROPHONE_MAX_FRAMES`
  (96000), `AUDIO_MICROPHONE_MAX_DEVICE_LEN` (1024). Регистрация в
  `register_scene_presentation`.

## Runtime API и live-loopback семантика

- `SceneAudioRuntime::push_microphone_pcm(owner, samples: &[f32]) ->
  Result<(), GameplayError>` — host-fed mono PCM; **никакого capture-backend
  нет** (`device` — opaque host hint; getUserMedia/cpal не подключены).
- Строгая валидация: неизвестный owner → Err; owner без микрофона → Err;
  любой sample вне finite `[-1, 1]` → Err, push атомарный (буфер и revision не
  меняются). Пустой slice — accepted no-op. Сэмплы моно; при сборке клипа
  дублируются в L/R.
- Ring: `capacity = floor(buffer_seconds * sample_rate_hz)` (400..=96000).
  Append с вытеснением самых старых кадров; push длиннее capacity сохраняет
  только свои последние `capacity` кадров. Порядок — oldest→newest.
  `source_microphone_buffer_frames(owner) -> Option<usize>` (Some(0) для
  пустого microphone-owner'а, None для прочих).
- Каждый accepted non-empty push увеличивает per-owner stream revision. На
  `synchronize*`: если буфер непуст, весь ring превращается в stereo `Clip`
  (rate = `sample_rate_hz`; при другом mixer rate — `resample_filtered` с
  общим 480000-frame budget); если буфер пуст — clip/voice отсутствуют
  (тишина, независимо от `play_on_awake`).
- Изменённый stream revision = новая PCM-publication: следующий sync
  пересобирает clip и **перезапускает** voice с начала ring (не gapless, не
  splice; активный cursor сбрасывается; pending seek, записанный пока voice
  не было, применяется как обычно). Неизменённый буфер voice не трогает:
  cursor продолжается, loop крутится, one-shot доигрывает. `loop=false`:
  проигрывает ring один раз на publication и останавливается; новый push —
  новая publication (ранее стартовавший источник перезапускается, включая
  completed one-shot / explicit stop; never-started `play_on_awake:false`
  по-прежнему ждёт `play_source`). `play_source` на пустом буфере — Err
  (`missing audio clip for source`), т.к. clip ещё нет.
- Playback идёт обычным voice path: gain/mute, pitch/Doppler, spatial/pan,
  reverb, filters, priority/admission, seek/time, `AudioRange`, `play_source`/
  `stop_source`, `AudioSource` revisions. Provider/legacy не затронуты:
  `synchronize_published` не вызывает host revision/revision-resolve для
  микрофона; legacy asset продолжает вызывать их как раньше.
- Web: `clock_started` уже true при наличии любого `AudioSource` (из раунда
  51), поэтому mic-only сцена стартует clock; host push API в web Sound пока не
  подключён. Editor `AudioPlay`: mic-only сцена готовится без imported clips;
  тест `microphone_only_scene_plays_after_host_pcm_push_and_roundtrips`.

## Checkpoint

- PCM ring buffer и stream revision — transient, не сериализуются. В wire
  добавлено optional per-source `microphone` (descriptor); live microphone
  voices при capture получают synthetic identify key и затем удаляются из
  mixer wire; `voice: null`, `deferred: false`, `pending_seek_frame: null`,
  playback wire `stopped`.
- Restore: descriptor/revision валидируются (tamper → `invalid audio
  microphone checkpoint`), source восстанавливается silent, voice-less, с
  пустым буфером; `started` и `admission_order` сохраняются; следующий
  `push_microphone_pcm` + sync играет заново. Legacy wire (без `microphone`)
  byte-identical и по-прежнему резолвит клипы хостом.
- `checkpoint()` не требует host identify_clip для microphone clip;
  `prepare()` не требует resolve_clip для microphone source.

## Файлы и бюджеты

- `crates/voxy_gameplay/src/audio_scene/microphone.rs` — компонент, валидация,
  тесты (serde/defaults/bounds/owner/inactive/conflicts/override asset).
- `crates/voxy_gameplay/src/audio_runtime/microphone.rs` — ring buffer, push
  API, clip synth/resample, sync helpers; `audio_runtime/microphone_tests.rs`
  — 10 runtime/checkpoint тестов.
- `crates/voxy_gameplay/src/audio_runtime_checkpoint/microphone.rs` —
  transient capture/strip/validate helpers.
- Хуки: `audio_scene.rs` (module/validate/snapshot/import skip/playback_assets),
  `audio_runtime.rs` (SourceVoice/state/preflight/restart/should_start/clip/
  apply), `audio_runtime_checkpoint.rs`, `components.rs`, `sample_provider.rs`,
  `lib.rs`, `audio_play.rs`, MCP `schemas.rs` + `mod.rs`, `docs/voxy-mcp.md`,
  `tools/test_voxy_mcp.py`, `tools/test_author_routes.py`.
- Бюджет production lines: `audio_scene.rs` 1499→1385 после выноса
  `AudioSourceSnapshot`/`AudioListenerSnapshot` в `audio_scene/snapshot.rs`;
  `PreparedSource` вынесен в `audio_runtime/helpers.rs`, checkpoint-запись
  `Source` — в `audio_runtime_checkpoint/source_wire.rs`; `audio_runtime.rs`
  1487/1500, checkpoint 1445/1500.

## Тесты

- gameplay: `audio_scene::microphone` 3, `audio_runtime::microphone_tests` 11
  (push validation/empty/out-of-range/atomicity; ring capacity/wrap/oversized;
  clip length, mono duplication, gain, resample; loop/restart/cursor;
  one-shot; play_on_awake/play_source/stop/start; pan+spatial; checkpoint
  transient/tamper/legacy; started-state roundtrip; legacy source alongside
  microphone; range preflight).
- editor: `audio_microphone_schema_documents_fields_semantics_and_bounds`,
  `microphone_only_scene_plays_after_host_pcm_push_and_roundtrips`;
  count 127 в `schemas.rs` catalog roundtrip + `mcp/mod.rs`.
- Проверки: `cargo fmt --all -- --check`, clippy `-D warnings` для gameplay и
  editor (all targets), `voxy_depgraph` source-budget,
  `tools/check_engine_boundaries.py`.

## Проверка

- Temp: `voxy_gameplay --lib` **2004 passed**, `voxy_editor --lib` **887
  passed / 62 ignored**; `cargo fmt --all -- --check`; clippy `-D warnings`
  (`-p voxy_gameplay --all-targets`, `-p voxy_editor --all-targets`);
  `cargo test -p voxy_depgraph --test sources`; `cargo check -p voxy_web
  --target wasm32-unknown-unknown --lib --tests`;
  `python3 tools/check_engine_boundaries.py` — OK.
- Python MCP count-тесты (`tools/test_voxy_mcp.py`,
  `tools/test_author_routes.py`) не запускались (нужен собранный MCP
  binary); изменены только ожидания 126→127, `py_compile` OK.

## Ограничения

- Нет device backend: только host-injected PCM API; `device` — metadata/hint.
  Web/editor/native hosts пока не вызывают `push_microphone_pcm` автоматически.
- Не gapless: каждый принятый push (на следующем sync) перезапускает voice с
  начала ring; overlap/splice/continuous streaming нет. Ring — текущее окно
  последних `capacity` сэмплов, а не очередь новых.
- Пока PCM не запушен, clip отсутствует; `play_source` до первого sync после
  push возвращает ошибку. Буфер и stream revision переживают sync, но не
  checkpoint/restore; при удалении owner'а из snapshot буфер удаляется.
- Изменение `sample_rate_hz`/`buffer_seconds` переинтерпретирует/урезает уже
  накопленный ring (descriptor change → restart); менять их на лету посреди
  потока не рекомендуется.
- Проверка сцены с микрофоном не делает capture; device permissions,
  getUserMedia, cpal, thread/queue вызова push — вне объёма.

- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8375 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
