# Unity parity, раунд 41: animated GIF → sprite-sheet atlas (video codec slice)

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-40-2026-12-19.md](unity-parity-round-40-2026-12-19.md).
MCP-каталог остаётся **119** (новых authored-схем нет).

## GIF decoding в ImageAsset

- `voxy_render::ImageAsset::decode` теперь detects GIF87a/GIF89a и декодирует
  **все кадры** в один RGBA8 atlas; PNG/JPEG путь byte-identical. Новый
  `image_asset/gif_atlas.rs` (419 prod) — two-pass bounded decode: logical
  screen dims, frame cap, max frame pixels, any Previous disposal; indexed
  pixels + sub-rect/transparency compositing на canvas; disposal Keep/Any,
  Background (clean frame rect → transparent), Previous (restore snapshot).
  Background colour index GIF игнорируется → transparent (image-crate/browser-
  compatible, documented).
- Auto grid: columns=ceil(sqrt(n)), rows=ceil(n/columns), row-major top-left;
  trailing cells RGBA0. 1→1x1, 5→3x2, 7→3x3, 240→16x15. **MAX_GIF_FRAMES=240**
  (совпадает с VideoSpriteSheet 16x16/frame_count≤240 → любой accepted grid
  sheet-representable).
- Limits: source_bytes, dimension для logical screen и обеих atlas осей,
  pixel_bytes peak = atlas + canvas + max indexed frame + restore snapshot;
  превышение → LimitExceeded; битый/truncated/out-of-screen/no frames →
  `ImageAssetError::Gif(String)`. PNG/JPEG unchanged.
- Новые exports: `GifAtlasInfo { frame_count, columns, rows, frame_width,
  frame_height, delays_cs }` + `frame_delay_cs`, `total_duration_cs`,
  `average_frames_per_second`; `MAX_GIF_FRAMES`; free `decode_gif_atlas(bytes,
  limits)`; `ImageAsset::decode_gif_atlas`, `ImageAsset::gif() ->
  Option<&GifAtlasInfo>`. Private gif field: checkpoint v1 wire unchanged
  (width/height/rgba only; restored gif()==None), from_rgba/PNG/JPEG/mip levels
  >0 → None; mip level0 keeps metadata.
- Dependency: `gif 0.14.2` в voxy_render (+color_quant; weezl уже был);
  dev-dep в editor/native/web для тестовой GIF-кодировки; Cargo.lock updated.
- Hosts: editor `ui_live/images.rs` shared `decode_ui_image`, native
  `render/ui_images.rs`, web `game_ui.rs` — используют `ImageAsset::decode` →
  GIF atlas доступен автоматически; тесты: editor 3-frame 2x2 GIF → 4x4
  atlas, sheet 2x2 frame_count3 20fps, step 0.05 → UV [0.5,0,1,0.5], cell
  center green, source_size [2,2], preload key; native same; web wasm-gated test
  (wasm check). Editor schema test + video schema summary docs: GIF sheet
  workflow (texture=`ui/clip.gif`, columns/rows/frame_count per auto grid,
  frames_per_second; source_size=frame dims; delays metadata only).
- Docs: video.rs + ui_runtime/video/sheet.rs rustdoc, game.video-player.v1
  summary, docs/engine-development.md PNG/JPEG/GIF section, status doc Видео.
- 20 новых тестов: gif_atlas 14 (single 1x1/pixels, 5→3x2, 7→3x3/trailing
  transparent, transparency keep, Background rect clear, Previous restore,
  limits exact boundaries source_bytes/dimension/atlas/pixel_bytes incl
  Previous, 240 accepted/241 rejected, GIF87a/corrupt/truncated/bad PNG-to-
  helper/no frames/out-of-screen, delays/average fps, auto-grid formula, all
  1..=240 grids fit sheet 16x16), image_asset 2 (metadata/mips/checkpoint/
  helpers, from_rgba/png none), editor 2, native 1, web 1 (wasm).
  Full workspace 8198 passed temp (+19; baseline 8179); render440, editor869,
  gameplay1857, native161.
- Ограничения: cap240 (не256; sheet-aligned); GIF background index ignored →
  transparent; per-frame delays metadata only (player constant fps; use
  average_frames_per_second); no GIF encoder/APNG/WebP/video containers;
  metadata not checkpointed; cell = logical screen (sub-rect composited); все
  ImageAsset::decode callers (decals/particles/gltf) теперь принимают GIF
  atlases (documented). Новый untracked gif_atlas.rs включён при интеграции.

## Проверка

- Temp: full workspace 8198 passed / 0 failed / 433 ignored; clippy/fmt/wasm/
  depgraph/boundaries OK (--offline).
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8198 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
