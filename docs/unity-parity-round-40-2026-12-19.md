# Unity parity, раунд 40: NavigationRuntime auto-bake, UiTextInput line_type (multiline)

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-39-2026-12-19.md](unity-parity-round-39-2026-12-19.md).
MCP-каталог остаётся **119** (новых authored-схем нет).

## Навигация: NavigationRuntime auto-bake integration

- `NavigationRuntime` builder/API: `with_bake_settings(NavMeshBakeSettings)`,
  `with_bake_from_group(settings, Option<String>)`, `with_auto_bake(Option<...>)`;
  `bake_settings()`, `bake_group()`, `bake_metadata()`, `navmesh_is_baked()`;
  `set_bake_settings`, `set_bake_from_group`, `set_bake_group` (next refresh);
  `from_scene_with_bake(scene, resolve, budget, settings, group)`; legacy
  `from_scene` unchanged (bake None = exact legacy).
- Bake path вызывает `SceneNavMesh::bake`/`bake_with_group` с MAX_CELLS,
  collider_capacity, staged SupportQueryBudget; bounds/areas/obstacles/agent
  profile/polygon budget flow через bake. Authored NavPolygonElement/
  NavMeshLinkElement игнорируются для baked routing и исключены из fingerprint
  (валидные правки → Unchanged); при bake None legacy hash stream unchanged.
  `EmptyNavMeshBake` с active NavMeshDestination → error (previous state
  retained); без navmesh destinations → None/no error. Ошибки map через
  NavigationRuntimeError::Scene; failed from_scene_with_bake не трогает budget.
- Fixed unchanged-scene fast path: `fingerprint_bake` cache — changed settings/
  group force rebuild даже при том же change_token; invalidate clears.
- Baked endpoints: polygon floor sampling vs body above floor →
  `snap_baked_endpoint` вертикально в пределах agent_height при XZ over allowed
  polygon; `navmesh_route_matches_destination` snap-aware; authored-mesh
  endpoint semantics не менялись. `NavigationRuntimeStatus` получил
  `navmesh_is_baked` + `bake_metadata` (derive PartialEq).
- `dynamic.rs` 1327 prod; fingerprint moved в `navigation/dynamic/
  fingerprint.rs` (411), existing tests moved в `dynamic/tests.rs` (1564),
  new 13 tests в `dynamic/bake_tests.rs`: flat room from_scene_with_bake +
  status, corridor/wall, agent radius gap close/reopen + settings rebuild,
  authored polygons/links ignored, geometry re-bake/update/preserve, all bake
  fields in fingerprint, group profile/missing group, atomic error preservation,
  grid+navmesh coexistence, Play-tick follower replan, legacy default/
  with_auto_bake(None) equivalence, baked-route adoption, budget errors.
  gameplay 1839 (navigation158), editor 861, native 159 temp.
- Ограничения: нет host wiring/UI (editor/native/web всё ещё legacy from_scene;
  no settings component/inspector/overlay/schema/Play diagnostics); с bake
  legacy OutOfBounds/Excluded destination errors → unreachable/dropped;
  snap tolerance = one agent height; no runtime-level area cost test (mesh-level
  covered).

## UI: UiTextInput.line_type (multiline)

- `UiTextInputLineType { SingleLine (default), MultiLineSubmit,
  MultiLineNewline }` snake_case; `UiTextInput.line_type` serde default skip
  SingleLine; exported. Multiline text/placeholder allow `\n` (other controls
  reject); single-line legacy valid exact; character_limit counts `\n` scalar;
  max_bytes unchanged; password mask one `*` per scalar incl `\n`.
  Newline input filtering: только multiline `standard` accepts `\n`; password
  strips; numeric/name/email/alphanumeric reject. Helpers `filter_insert_for_
  line_type`, `accept_insert_for_line_type`, `is_multiline`,
  `enter_inserts_newline`; `UiElement::valid_for_text_input(line_type)`.
- Editing: MultiLineNewline Enter → insert_text("\n") (filter→limit→bytes;
  no-op при limit/numeric); MultiLineSubmit/SingleLine Enter → existing blur
  path (`focus_text(None)`); no new submit event (text_focus clearing remains
  observable signal). Editor game_ui_input, native keyboard, web keyboard_input,
  accessibility precheck wired; newline paste/IME/accessibility persists for
  standard; read-only Enter consumed без edit; Tab unchanged. voxy_ui TextInput
  home/end теперь hard-line-aware; Left/Right cross `\n`. Runtime accessors
  `text_input_line_type`, `focused_text_input_line_type`,
  `focused_text_input_enter_inserts_newline`.
- Shaping: `voxy_text` `EditableParagraph`/`EditableTextLayout`/`EditableTextLine`
  + `TextFont::prepare_editable_multiline(_with_spacing)`: hard `\n` rows,
  greedy word-wrap at clip width (whitespace, else char-boundary; overlong word
  char-breaks), space/source cluster/fallback preservation, line/character
  spacing. `TextRun::editable_layout()` sidecar; `TextRunCheckpoint`/editor
  RunWire optional `editable` (legacy wire exact).
- Caret/click: `TextCaretLayout.lines: Vec<TextCaretLine>` (empty legacy),
  `caret_byte_at(x,y,text)`, `multiline_rects(cursor, selection, font_size)`,
  exported `TextCaretLine`, `MultilineCaretRects`; `SceneUiRuntime` pointer click
  passes [x,y]; editor/native/web caret+selection overlays draw per-row rects
  via shared helper (wrap/newline/empty-row/selection-to-clip-right); fallback
  click for multiline uses hard-newline + fixed-advance wrapping (LTR approx).
  rendered_line_count/archived_line_count use exact row count (best-fit/archive).
- Schema `game.ui-text-input.v1` summary rewritten; sample adds
  `"line_type":"multi_line_newline"`; catalog 119. 42 новых теста (gameplay18,
  editor6, web4, voxy_text9, app2, native1, player1, voxy_ui1; +42) — workspace
  8166 passed temp.
- Ограничения: no vertical scroll (whole value shaped/clipped; caret below clip
  не auto-scroll); UiTextOverflow ignored для editable (incl multiline);
  Home/End per hard newline, не wrapped row; no Up/Down caret movement; block
  alignment common-origin (not per-row center/end); per-row caret не full-bidi;
  fallback LTR 0.55em approximation; whole value under 1024-glyph field/8192
  total budget (no single-line window fallback); password multiline cannot gain
  newline через typing.

## Проверка

- Temp: navbake gameplay1839/editor861/native159; multiline full 8166.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8179 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
