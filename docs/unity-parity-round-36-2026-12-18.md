# Unity parity, раунд 36: ui_probe italic bounds, статус-аудит после 35 раундов

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-35-2026-12-18.md](unity-parity-round-35-2026-12-18.md).
MCP-каталог остаётся **118** (новых authored-схем нет).

## Editor diagnostics: ui_probe учитывает italic shear

- В `voxy_render::ui_overlay` Sutherland–Hodgman clip sheared glyph quad
  вынесен в общий `clip_sheared_ui_glyph_quad(...) -> Option<UiGlyphClip>`
  (`points()`, `bounds()`, `is_clipped()`); `push_sheared_ui_glyph` использует
  тот же helper (идентичная float math/reject threshold); zero-shear путь не
  изменён. Экспорт через `voxy_render` root.
- `voxy_editor::ui_draw::main_glyph_visibility(...)`: shear==0 → точная legacy
  `glyph_geometry` arithmetic; italic → shared sheared clip. `glyph_geometry`
  использует общий `glyph_rect`.
- `ui_probe::text::metrics`: `fullyClipped`, `partlyClipped`, `visibleBounds`
  теперь из `main_glyph_visibility`; `glyphs` остаётся shaped count; `clip`/
  `advance`/`editable` без изменений; `layout.rs::text_clipped` автоматически
  следует исправленным counts. `visibleBounds` по-прежнему только main-pass
  glyph geometry (bold copies/shadow/outline/decorations не включались и не
  добавляются).
- 6 новых тестов: italic bounds включают top shear (равны emitted main-pass
  mesh bounds); clipped top/left italic counts+bounds; shear-only sliver, где
  legacy geometry fully clipped; shear добавляет cropped glyph, где legacy
  fully visible; non-italic oracle bit-identical (full/clipped/`<b>`); shared
  clip polygon/bounds/clipped flag. editor ui_probe 12; editor full 919
  (lib 850), render 424 temp.
- Ограничения: no GPU/offscreen/wasm; round33 doc note про legacy unsheared
  `visibleBounds` теперь исправлена этим раундом.

## Статус-аудит

- Добавлен [unity-parity-status-2026-12-18.md](unity-parity-status-2026-12-18.md):
  снимок покрытия после 35 раундов по областям (частицы, аудио, навигация, UI,
  локализация, видео, хосты), оставшиеся ограничения и явно не сделанные
  крупные пункты (video codecs, Microphone/WebCam/HRTF, GPU particles, nav bake
  runtime интеграция и т.д.).
- В старый [unity-parity-audit-2026-12-17.md](unity-parity-audit-2026-12-17.md)
  добавлен баннер: аудит устарел, актуальный снимок — status-файл.
- MCP-каталог 118; test count на момент снимка — 8036 passed / 433 ignored
  (до правок этого раунда).

## Проверка

- Temp: editor ui_probe 12, editor full 919 (lib 850), render 424; clippy/fmt/
  depgraph/boundaries OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8042 passed, 0 failed,
  433 ignored**.
