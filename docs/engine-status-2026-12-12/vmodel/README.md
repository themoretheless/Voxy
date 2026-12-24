# Browser player certified `.vmodel` LOD and WebGL morph evidence

The browser project-game player now supports static and skinned certified
`.vmodel` recipes, including skinned **morph-aware** certified LOD archives, and
runs morph-capable animated glTF/GLB models on both WebGPU and WebGL. When
compute skinning is unavailable (WebGL), morph evaluation and skinning run on
the CPU through the shared `ModelAsset::scene_meshes_frame` path; on WebGPU the
existing compute skinner path is unchanged. Non-LOD project state remains
byte-identical.

## Runtime / build

Final `web/pkg` rebuilt from the current tree with
`VOXY_WEB_PROFILE=dev VOXY_WASM_BINDGEN=/tmp/voxy-wasm-bindgen-0.2.127/bin/wasm-bindgen web/build.sh`:

- `web/pkg/voxy_web_bg.wasm`: 44,736,982 B, SHA-256
  `1e85c7dff28e7a9482f6882a510b100e506ee41bc9923e75520e74cc91aef0b8`
- `web/pkg/voxy_web.js`: 174,780 B, SHA-256
  `664985d4510474450a7d1866c234aa28cd1153b5fe99196d322da3c11f83db8a`
- Browser: `Google Chrome Canary.app` (`Chrome/161.0.8219.4`) and
  `Microsoft Edge.app` (`Edg/159.0.4402.55`), headless. The qualification
  shell runs inside an outer process sandbox, so the test launcher adds
  `--no-sandbox --disable-gpu-sandbox --disable-setuid-sandbox` for the
  disposable profile; `tools/test_web_browser.py` does the same only when
  `VOXY_WEB_NO_SANDBOX=1` is set.
- `Cargo.lock` stayed byte-identical (`cd3d22d7…`).
- `crates/voxy_web/Cargo.toml` gained host-unit-test dev-dependencies only
  (`glam`, `serde_json`, `voxy_animation`, `voxy_model`, `voxy_render`, all
  already in `Cargo.lock`) so `cargo test -p voxy_web --lib` can exercise the
  shared CPU morph helper. The wasm dependency set is unchanged.

## Static fixture

- Checked-in package (ready for commit; unignored by
  `!/docs/engine-status-2026-12-12/vmodel/browser-vmodel.vpak`):
  `browser-vmodel.vpak`, 497,538 bytes, SHA-256
  `7b7378f1f180a554a84f6aa1e48feba55de7a092589e4ac93b44d394b92b5116`.
- Source project: `project/`. Upstream fixture: `base.obj`, `proof.lod`,
  `model.vmodel` are byte-identical copies of
  `docs/engine-status-2026-11-11/lod-native-forced-retry/fixture/` (base 289
  vertices / 512 faces, two certified levels).
- Scene (`project/main.scene.json`): `vmodel-near` scale 4.0 at
  `[0.03,-2.0,-0.94]` and `vmodel-far` scale 0.14 at
  `[-1.87,-0.07,-0.0028]`, red lit material, sun light, orbit camera target
  `[0,0,0]`, distance 8.0, yaw 0.4, pitch 0.45; sidecars
  `base.obj.import.json` / `model.vmodel.import.json`.
- Package closure (`sources=8`): `project.voxy`, `assets.json`,
  `main.scene.json`, `model.vmodel`, `base.obj`, `proof.lod`,
  `base.obj.import.json`, `model.vmodel.import.json`.
- Regenerate deterministically:

```sh
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/vmodel/project \
  docs/engine-status-2026-12-12/vmodel/browser-vmodel.vpak
```

## Multi-scene fixture

`scenes/browser-scenes.vpak` combines the static, skinned, textured and part LOD
projects with two scenes for switching a light off. `scenes/make_fixture.py`
regenerates it byte for byte. The test walks the scenes in laps and fails when a
revisited scene looks different, selects other levels or uploads its models
again, and when a model keeps a light that was switched off:

```sh
python3 tools/test_web_scenes.py --output <new-folder>
```

## Skinned fixture

- Checked-in package (ready for commit; unignored by
  `!/docs/engine-status-2026-12-12/vmodel/skinned/browser-skinned-vmodel.vpak`):
  `browser-skinned-vmodel.vpak`, 18,546 bytes, SHA-256
  `d356385e8ed718f092d10bfc23e5af467e3fdcfdd0d62021970138d35d02f473`.
- Source project: `skinned/project/`. Base `base.glb` (1,696 B, SHA-256
  `ddbeb5b5…`) is a deterministic synthetic skinned GLB: 5 vertices, one
  joint, one skinned primitive, and one root translation animation `bob`
  (0 → 0.3 +Y over 1 s). Base geometry is a square (`[0,1,2],[0,2,3]`) plus
  one tiny extra triangle `[0,1,4]` with `E=(0.5,0,0.008)`; the coarse level
  drops that triangle (6 vs 9 indices). Certificate `proof.lod` (377 B,
  SHA-256 `cfea1d8d…`) is produced by the existing
  `voxy_model/examples/certify_skinned_lod` tool at depth 0;
  `skinned/make_fixture.py` regenerates `base.glb` and `proof.lod`
  byte-identically. `profile_skinned_lod` reports geometric bounds
  0.0080–0.0160 model units (bind-pose bound 0.00800000038).
- Scene (`skinned/project/main.scene.json`): two instances of skinned asset
  `mesh`: `vmodel-near` scale 4.0 at `[0.03,-2.0,-0.94]` and `vmodel-far`
  scale 0.8 at `[-2.2,-0.4,-0.016]`; red lit material; sun light with
  `editor.directional-shadow.v1`; both instances carry
  `editor.opaque-shadow-caster.v1` so skinned shadow casters use the selected
  geometry; camera target `[0,0,0]`, distance 8.0, yaw 0.4, pitch 0.45.
- Package closure (`sources=8`): regular project files plus `base.glb`,
  `proof.lod`, sidecars.
- Regenerate base/certificate and package:

```sh
python3 docs/engine-status-2026-12-12/vmodel/skinned/make_fixture.py
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/vmodel/skinned/project \
  docs/engine-status-2026-12-12/vmodel/skinned/browser-skinned-vmodel.vpak
```

### Static / skinned browser evidence

- Static Chrome: capture
  `1d336e56f5afe226b910c635a3d78dcb47fcec4aa3158a4b06b02c62b2247183`
  (29,582 B, 88,023 red pixels; near 87,949 px `(665,183,355,321)`, far
  74 px `(519,323,9,10)`); WebGPU and WebGL captures byte-identical.
- Static Edge: capture
  `3e41be5411278a4d9522ce3a1f38e9c39c8bee3a3ee442720521d63048ef9ceb`
  (29,891 B, 91,069 red pixels; near 90,993 px `(661,186,361,327)`, far
  76 px `(513,328,9,11)`); WebGPU and WebGL byte-identical.
- Skinned Chrome: `capture.png` `612a4047…` (46,735 B, 93,868 red; near
  91,432 px `(665,166,361,325)`, far 2,436 px `(498,295,52,60)`),
  `capture-posed.png` `e3d91dfe…` (48,585 B, 101,677 red; near 99,207 px
  `(666,126,372,336)`, far 2,470 px `(497,288,53,61)`); WebGPU/WebGL
  byte-identical; `poseMoved=true`.
- Skinned Edge: `capture.png` `e6257a61…` (48,201 B, 97,098 red; near
  94,579 px `(661,168,367,332)`, far 2,519 px `(491,300,54,61)`),
  `capture-posed.png` `b9da997f…` (50,742 B, 105,182 red; near 102,628 px
  `(662,128,379,342)`, far 2,554 px `(491,293,53,62)`); WebGPU/WebGL
  byte-identical; `poseMoved=true`.

## Morph glTF / WebGL CPU fallback

### Fallback path

- `model_upload.rs::upload_animated` creates a `SceneSkinner` when skinning or
  morphing is needed. On a backend where `SceneSkinner::new` returns
  `Unsupported` (WebGL), it now sets `cpu_fallback` for **any** model, including
  morph models. Models with `has_morph()` mark every primitive
  `PartGeometry::CpuMorph`; non-morph models keep the existing `Static` /
  `CpuSkin` behavior.
- `SampledProjectPose` keeps the complete sampled/blended `AnimatorFrame`
  alongside joints/weights. Clip animation, `ModelAnimation::morph_weights`
  overrides, clip transitions, root-motion extraction and retarget frames all
  flow through that frame.
- `morph_cpu.rs::bake_cpu_morph` evaluates one frame through
  `ModelAsset::scene_meshes_frame` (morph deltas before skinning, node
  transforms, deformed normals, primitive colors) and attaches material
  coordinates from the undeformed base skinned mesh, matching the shared
  skinning instance path.
- `model_upload/cpu_morph.rs::prepare_cpu_morph` runs before skinned LOD
  staging each frame. It rebakes active CPU-morph instances when the pose or
  clip override changes, uploads all new meshes first, commits them atomically,
  and refunds old geometry bytes so the 128 MiB model-geometry budget stays
  bounded. Binding, allocation and disposal match the existing CPU-skin path.
- `frame.rs` draws `CpuMorph` base/selected geometry and uses the same chosen
  geometry for shadow casters; `bindings.rs` reports no GPU skin instances for
  `CpuMorph` parts. WebGPU continues to use `SceneSkinner` + compute morph and
  skinning; existing GPU skin/morph regressions are unchanged.
- Clip-transition/override path is exercised on WebGL: fade start, mid-fade,
  rejected transition, interruption, and replay all preserve/move pixels
  identically to WebGPU. WebGL device-loss recovery is not a supported feature
  of this browser runtime (existing limitation); the WebGL cases assert a
  same-tick re-render is byte-identical instead, while WebGPU cases retain the
  real device-loss recovery assertions.
- Web has no project checkpoint/restore API; resource lifecycle is covered by
  load, clip transition, GPU recovery (WebGPU), same-tick replay (WebGL) and
  disposable browser profiles.

### Mixed morph fixture

- `morph/morph-mixed.vpak` (16,245 B, SHA-256 `0fbc4ad1…`) from
  `morph/project/`: `model.glb` (3,124 B, SHA-256 `fcbf36b8…`) generated by
  `morph/make_fixture.py`. Two mesh nodes under one root joint:
  - `Face`: skinned red triangle with POSITION and NORMAL morph targets;
  - `Rigid`: non-morph green triangle (unified palette adds a synthetic joint).
  `move` rotates the root 25° around Z, translates +0.35 Y and drives the Face
  weight 0 → 1.
- Scene: `owner-0` at `[-1.5,0,0]`, clip `move` speed 1, no explicit material
  (primitive colors red/green visible), camera target `[0,0.5,0]`, distance
  4.5, yaw 0, pitch 0.15.
- `project-animation.mjs` mode `morph-mixed` asserts both red and green
  primitives render, morph animation advances, and a paused-root `Face`
  weight override 0 vs 1 changes only the red morphing primitive: Chrome
  `zeroStats = {red: 8816, green: 8819}`, `oneStats = {red: 17119, green: 8819}`,
  changed pixels `{red: 22823, green: 0, total: 22823}` (Edge:
  `{red: 9102, green: 9104}` → `{red: 17715, green: 9104}`, changed
  `{red: 23599, green: 0}`).
- Captures are byte-identical between WebGPU and WebGL for every frame on both
  browsers: Chrome initial `5d0f44f2…`, posed `916c1217…`, weight-0
  `e562de33…`, weight-1 `d4f5af47…`, moving/recovered/replay `1d969f15…`;
  Edge initial `84af2134…`, posed `575242ee…`, weight-0 `e4c9e118…`,
  weight-1 `99d0731d…`, moving/recovered/replay `6a91378b…`.

### Existing morph fixtures reused

- `docs/engine-status-2026-11-11/web-project-package/animation/morph.vpak`
  (10,695 B, SHA-256 `20f48871…`): two instances of the skinned single-target
  morph fixture (`move` clip, one speed 1, one speed 0). Added WebGL scenario
  `webgl-animation-morph`; Chrome capture hashes initial `3c8ed883…`, posed
  `bd8aca33…`; Edge initial `c3fc6dd4…`, posed `fc0df33a…`; WebGL captures
  equal WebGPU byte-for-byte; WebGL same-tick replay equals posed; GPU recovery
  equals posed.
- `docs/engine-status-2026-11-11/web-project-package/animation/transitions/morph-transition.vpak`
  (13,236 B, SHA-256 `d46282bb…`): Walk → Run → Survey transitions on the morph
  model. Added `webgl-animation-morph-transition`; Chrome fade-start
  `1fad0995…`, fade-middle/rejected/interrupted/replay `e9102ec3…`, survey
  `ab9ec56d…`; Edge fade-start `43baca0b…`, middle `d2c0975f…`, survey
  `0d462ef5…`; identical between WebGPU and WebGL; event markers delivered on
  both backends.
- WebGL non-morph regression coverage was added and passes with captures equal
  to WebGPU: `webgl-animation-skin` and `webgl-animation-animated-gltf`
  (initial `3c8ed883…`, posed `e567af13…`), exercising the preserved `CpuSkin`
  and static animated paths.

### Unit tests (host)

`cargo test --locked -p voxy_web --lib` → 7 passed (current tree; was 5 at the morph-LOD round):

- `morph_cpu::tests::cpu_morph_evaluates_weights_normals_skinning_colors_and_material_coordinates`
  builds a deterministic two-mesh-node glTF in memory (skinned morph `Face` +
  non-morph rigid `Rigid`, root rotation + translation + weight channel) and
  checks: morph weights 0/0.5/1 and explicit weight override; morph before
  skinning with the palette transform; deformed normals; per-primitive colors;
  undeformed material coordinates; non-morph sibling isolation; primitive
  count/order.
- `morph_cpu::tests::cpu_morph_rejects_mismatched_frame_properties` rejects a
  frame missing the morph property schema.
- Existing `lod_admission_*` and `clamp_canvas_backing_size_*` tests remain.

## Morph-LOD `.vmodel` fixture

- `morph-lod/browser-morph-lod-vmodel.vpak` (20,429 B, SHA-256 `8f7968a1…`)
  from `morph-lod/project/`:
  - `base.glb` (2,192 B, SHA-256 `d49b141b…`) generated by
    `morph-lod/make_fixture.py`: single skinned primitive, base 9 indices /
    coarse square 6 indices, one constant `[0.12,0,0]` POSITION morph target,
    `bob` clip (root +0.3 Y, weight 0 → 1 over 1 s), morph node `Face`.
  - `proof.lod` (467 B, SHA-256 `9aa8e683…`) is a morph-aware archive
    (`VOXYMCD1`) now reproducible with the authoring CLI:
    `voxy_editor --certify-lod morph-lod/project/base.glb <coarse.indices>
    proof.lod --weight-bound 0.5` (see “LOD authoring CLI” below).
    `morph-lod/certify_proof.rs` remains the original reference program;
    the encoder path is `generate_subdivided_lod_witnesses(source,
    coarse_square, 0, 100)` + `encode_skinned_morph_lod_archive(mesh, &morph,
    &names, &[0.5], variants, MorphLodArchiveLimits { bytes:16 MiB,
    positions:65_536, levels:8, indices:1_572_864, cells:262_144, morphs:256,
    morph_vectors:1_500_000 })`. Certified level-1 error is 0.00800000038
    model units and the recorded weight bound is deliberately 0.5 while the
    clip reaches 1.0.
  - Scene: near scale 4.0 at `[0.03,-2.0,-0.94]`, far scale 0.8 at
    `[-2.2,-0.4,-0.016]`, red lit material, sun directional shadow + opaque
    shadow casters, camera target `[0,0,0]`, distance 8, yaw 0.4, pitch 0.45.
- Loader (`model_upload/lod.rs`): `.vmodel` recipe stays version 1
  `{"version":1,"base":"...glb","certificate":"proof.lod"}`; certificate magic
  selects the path. `model.has_morph()` → `morph_target_names(0)` +
  `morph_source(0)` + `decode_skinned_morph_lod_archive`; legacy
  `decode_skinned_lod_archive` remains for non-morph skinned bases. Bind-palette
  validation uses `prepare_morph` at authored defaults, or at zero weights when
  defaults exceed the certified bound (`MorphWeightOutOfBounds`), matching
  native.
- Runtime (`model_upload/skinned_lod.rs`, `frame.rs`): per-instance
  `prepare_morph(joints, world, &weights)` uses weights from the sampled/blended
  frame; `prepared.weights()` participates in `needs_prepare`; GPU levels use
  `SceneSkinner::create_lod_level` over the morphed base instance; WebGL CPU
  levels use `prepare_morph(joints, IDENTITY, weights).posed_scene_mesh(level,
  color)` with base material coordinates; selected geometry drives draw and
  shadows. `MorphWeightOutOfBounds` (or any prepare failure) clears optional
  levels and falls back to exact base geometry (LOD0), reporting
  `desired=0`, `selected=0`, empty level errors and base-only residency.
- Observed Chrome (first tick 11 / posed tick 35):
  - first: far coarse error 0.7798547185357978 px, desired/selected 1,
    resident `[true,true]`; near base, coarse error 6.183478051574942 px,
    desired/selected 0, resident `[true,false]`.
  - posed (weight ≈ 0.583 > bound 0.5): both desired/selected 0, errors `[]`,
    resident `[true,false]` — fallback to exact base.
  - captures `48157139b08e7c01aa6bb6a9a8a0ebf911b75d60107108759fd3208ba0caafb5`
    / `0b4ed6743d4fdaed3c576fa3eeaab0377cb79251351c070cb20d6b02117eb42b`;
    WebGPU and WebGL byte-identical; `poseMoved=true`.
- Observed Edge: first far 0.7932427888842108 px / near 6.289632232840634 px
  with the same selection/residency; posed fallback identical; captures
  `eae57fa4…` / `99952192…`, WebGPU and WebGL byte-identical.

## Model parts (`editor.model-part.v1`)

Static glTF/GLB and static `.vmodel` bases can select one imported node with
`editor.model-part.v1: {"node": <index>}`. Semantics are identical in the
browser player, editor preview/Play and native player:

- **Whole model** (component absent): combined mesh / certified static LOD /
  animated skinning + morph; unchanged from previous rounds.
- **Concrete node**: index into the imported glTF node array (after
  primitive expansion). A mesh-bearing node selects its base mesh, material,
  texture/sampling and transform; an in-range non-mesh node (glTF root,
  hierarchy/helper node produced by editor `expand_model`) draws nothing, so
  expanded hierarchies and prefab documents remain valid. The scene object's
  world transform replaces the glTF node's local/parent transform, matching
  editor expanded hierarchies and the native `select_model_part` convention.
  Selected parts use their per-part certified static LOD bundle when the
  `.vmodel` recipe supplies one (`parts`, see below), otherwise the base node
  geometry as the documented fallback.
- **Hierarchy container** `{"node": 4294967295}`: expanded-hierarchy container;
  it draws nothing itself and its child objects carry concrete part indices.
  Children use their own scene transforms (copied from the imported node local
  transform by `expand_model`).
- **Rejected**: out-of-range indices, concrete parts on animated/skinned/morph
  models (`animated models require a whole-model owner`) and parts on OBJ
  bases (`model part selection requires a glTF hierarchy`).
  Editor package validation, editor model reload, native project load and web
  project build use the same checks; `voxy_model::select_static_part` is the
  shared node-index resolver: in-range mesh nodes render as parts, in-range
  non-mesh nodes are valid no-ops, `u32::MAX` containers are valid and draw
  nothing, and only out-of-range indices reject.

### Part fixture and browser evidence

- Generator: `parts/make_fixture.py` (builds `parts/project/base.glb`,
  `coarse.indices`, scene/assets/recipe, then runs `voxy_editor --certify-lod`).
- `base.glb` (1,804 B, SHA-256 `0378b21d…`): nodes `root` (0, no mesh),
  `Left` (1, red quad + tiny extra triangle, translation -0.55), `Right`
  (2, green quad + tiny extra triangle, translation +0.55); coarse indices
  drop both tiny triangles (error 0.008 model units).
- `proof.lod` (722 B, SHA-256 `8eaa04dc…`), `model.vmodel` recipe v1;
  `coarse.indices` SHA-256 `306b954a…`.
- `parts/browser-model-parts.vpak` (19,069 B, SHA-256 `c52827f0…`, sources=6:
  `project.voxy`, `assets.json`, `main.scene.json`, `model.vmodel`,
  `base.glb`, `proof.lod`).
- Scene: `whole-near` (whole `.vmodel`, scale 4), `whole-far` (whole `.vmodel`,
  scale 0.6), `part-direct` (`.vmodel` node 2 green), `part-raw` (raw GLB node 1
  red), `hierarchy` container (`node=4294967295`) with `hier-left` (node 1 red)
  and `hier-right` (node 2 green), and `container-empty` (`node=4294967295`, no
  children).
- Chrome Canary 161.0.8219.4 (`parts/evidence/report.json`), WebGPU and WebGL
  captures byte-identical `c016c07e…` (4,342 B; red 116,065 px, green
  116,048 px; 4 red + 4 green components): `whole-near`/`whole-far` show both
  colors (near 91506 red + 91506 green; far 2070 + 2070); `part-direct`
  red=0/green=11,236; `part-raw` red=11,253/green=0; `hier-left`
  red=11,236/green=0; `hier-right` red=0/green=11,236; `container-empty`
  red=0/green=0. LOD telemetry contains only `whole-far` (desired/selected 1,
  coarse 0.4847 px) and `whole-near` (0/0, coarse 3.5394 px), shared residency
  `[true,true]`.
- Edge 159.0.4402.55 (`parts/evidence/edge/report.json`): WebGPU/WebGL
  byte-identical `5a2edebf…` (4,403 B; red/green 120,200 each; coarse errors
  3.6002 / 0.4930 px); all region and component assertions pass identically.
- Command:

```sh
python3 tools/test_web_model_parts.py --browser "$CHROME" --pkg web/pkg \
  --output docs/engine-status-2026-12-12/vmodel/parts/evidence
python3 tools/test_web_model_parts.py --browser "$EDGE" --pkg web/pkg \
  --output docs/engine-status-2026-12-12/vmodel/parts/evidence/edge

# Native real-adapter pixel check for the same parts package (ignored by default):
cargo test --locked -p voxy_native_player --lib offscreen_selected_model_parts -- --ignored
```

Editor/native coverage: `crates/voxy_editor/tests/model_parts.rs` exports a
valid part project (whole + direct + raw + container + child), runs
`HeadlessGame::play_project` and `open_package`, and rejects out-of-range,
animated/skinned/morph and OBJ parts; in-range non-mesh helper nodes are valid
no-ops and the `u32::MAX` container is valid.
`crates/voxy_native_player/src/render.rs` validates the same static/animated/
OBJ cases before upload and contains an ignored real-adapter pixel test,
`render::lod_tests::offscreen_selected_model_parts_render_only_selected_nodes`,
which loads `parts/browser-model-parts.vpak`, renders at 960×540 and asserts the
same per-region color isolation (direct vmodel/raw parts, hierarchy children,
empty container and whole certified-LOD instances). It passes locally on the
Metal adapter with
`cargo test --locked -p voxy_native_player --lib offscreen_selected_model_parts -- --ignored`.
`crates/voxy_model/src/project_gltf.rs` unit-tests `select_static_part`.

## Model textures for certified LOD and OBJ

Whole-model certified static `.vmodel` renders bind one texture to the shared
certified `SceneLodGeometry` bundle, so base (LOD0), every coarse level and the
static fallback all sample the same image and material:

1. **Explicit recipe texture**: `{"version":1,"base":"...","certificate":"...",
   "texture":"tex.png"}` resolves `tex.png` relative to the recipe source.
   The image is validated/decoded at import (`ImageAsset::decode`, 64 MiB
   source cap, 8192 px, 256 MiB decoded cap); sampling resolves through the
   recipe/base `.import.json` model-wide default (`DEFAULT_MATERIAL_KEY`). The
   explicit texture overrides any number of base materials and keeps LOD.
2. **Automatic base texture**: without a recipe `texture`, glTF/GLB bases are
   classified by `voxy_model::static_texture_binding`:
   - all mesh-bearing nodes untextured → white fallback (no binding);
   - all mesh-bearing nodes share one identical `(image, sampling, use_mips)`
     binding → auto-bound to the whole certified bundle;
   - mixed or multiple bindings → **grouped base fallback**: per-node base
     draws keep each node's texture/material with LOD0 geometry (no certified
     LOD), because one certified mesh cannot carry multiple textures. This is
     consistent in native (`multi_material` flag), web and editor
     (`whole_parts`); an explicit recipe `texture` is the way to keep LOD for a
     multi-material base.
3. **Raw static glTF/GLB** (no `.vmodel`): whole textured models use per-node
   grouped draws with node textures/transforms in native, web and editor
   (`ModelGraphics.whole_parts`); untextured models keep the single combined
   mesh fast path. Raw OBJ stays white; textured OBJ uses a `.vmodel` recipe
   with `texture` (OBJ `vt` UVs).

Missing or invalid explicit recipe/part textures reject at import/load; a
missing automatic base image rejects rather than silently misbinding. Binding
adds no geometry: budgets are unchanged, the editor reuses `ResidencyCache` for
image residency, and single-texture LOD remains one draw while grouped
multi-material models draw once per mesh node (shared by `geometry_key`).
Multi-material base fallback and missing/invalid texture rejection are covered
by native loader tests (`static_lod_recipe_retains_per_material_base_and_recipe_sidecars`,
`round27_textured_and_part_lod_fixtures_bind_expected_textures`).

### Textured fixture and evidence

- Generator: `textured/make_fixture.py` builds a 16×16 left-red/right-green
  PNG, an embedded-texture GLB and a UV OBJ with a tiny bottom tab dropped by
  the coarse indices (error 0.012 model units; 401 B certificates, levels
  `[9,6]`), plus `model.vmodel` (auto binding) and `obj.vmodel`
  (`"texture":"tex.png"`).
- `project/base.glb` SHA-256 `31e18470…`, `project/base.obj` `19f6a2f1…`,
  `project/tex.png` `8ad90c03…`, `project/proof.lod` = `project/obj.lod`
  `af81dea3…`.
- `textured/browser-textured-vmodel.vpak` (16,467 B, SHA-256 `5928d414…`,
  sources=10 including GLB/OBJ bases, both certificates, `tex.png`, both
  recipes and scene/assets).
- Scene: `gltf-near`/`obj-near` (scale 4, coarse error > 1.15 px) and
  `gltf-far`/`obj-far` (scale 0.5, coarse error ≤ 0.85 px).
- Chrome Canary 161.0.8219.4 (`textured/evidence/report.json`): WebGPU/WebGL
  byte-identical `8a42adc6…` (4,467 B; red 92,566 px, green 92,299 px); near
  coarse errors 4.5766 px, far coarse errors 0.5855 px; all four objects show
  left-red/right-green halves (base level near, coarse level far) with no
  cross-color leakage.
- Edge 159.0.4402.55 (`textured/evidence/edge/report.json`): WebGPU/WebGL
  byte-identical `90a117d7…` (4,525 B; red 95,685, green 95,335; errors
  4.6551 / 0.5955 px); identical region assertions.
- Commands:

```sh
python3 tools/test_web_model_bindings.py --mode textures \
  --browser "$CHROME" --pkg web/pkg --output docs/engine-status-2026-12-12/vmodel/textured/evidence
python3 tools/test_web_model_bindings.py --mode textures \
  --browser "$EDGE" --pkg web/pkg --output docs/engine-status-2026-12-12/vmodel/textured/evidence/edge
```

- Native real-adapter pixel test:
  `render::lod_tests::offscreen_textured_certified_lod_and_per_part_lod_keep_bindings`
  renders the textured and parts-lod packages at 960×540 and asserts the same
  left-red/right-green regions, LOD histories (`[Some(0),Some(0),Some(1),Some(1)]`)
  and per-part residency; it passes locally on Metal.

## Per-part static LOD

`voxy_editor --certify-lod BASE COARSE OUTPUT --part <node>` certifies one
static glTF/GLB node's local mesh (after the base `.import.json` sidecar) for
`editor.model-part.v1`; `COARSE` is an index list into that node's local mesh.
It rejects OBJ bases, animated/skinned/morph bases, out-of-range nodes and
non-mesh nodes (`model part N has no mesh`), re-verifies the archive and writes
atomically. A `.vmodel` recipe binds the results with optional `parts`:

```json
{"version":1,"base":"base.glb","certificate":"proof.lod",
 "parts":[{"node":1,"certificate":"left.lod"},
          {"node":2,"certificate":"right.lod","texture":"optional.png"}]}
```

Recipes validate duplicate/`u32::MAX` part nodes, empty paths and the 512-part
cap; each part archive identity is verified against the post-sidecar node mesh
at import/load; `texture` on a part overrides the node's base material texture.
Parts reuse the same static LOD policy (`target_pixels=1.0`,
`hysteresis=0.15`), history and base fallback as whole models:

- **Native/web**: every part model owns its own certified bundle, so each
  selected part streams/evicts levels independently. With the fixture below,
  `part-near` (scale 4) requests only LOD0, so its coarse level is evicted
  (`resident [true,false]`), while `part-far` (scale 0.8) requests LOD1 and
  keeps `[true,true]`. State LOD rows for part selections carry `"part": <node>`;
  whole-model rows are unchanged. A raw GLB/OBJ part or a node without a part
  certificate renders base node geometry with no LOD telemetry (the existing
  `parts/` fixture is the fallback evidence).
- **Editor**: per-part bundles are uploaded eagerly with all levels resident
  (`upload_certified_lod_mesh`), counted in the same geometry preflight/budget;
  selection/hysteresis and base fallback use `PartLodGraphics::for_view`. This
  is the documented bounded editor version: no per-part streaming/eviction
  (whole-model editor LOD streaming is unchanged).

### Per-part LOD fixture and evidence

- Generator: `parts-lod/make_fixture.py` reuses the parts `base.glb`
  (`0378b21d…`), writes `left.indices`/`right.indices` (coarse `[0,1,2,0,2,3]`),
  runs `--certify-lod --part 1/2`, a whole `proof.lod` (722 B, `8eaa04dc…`) and
  the two part certificates `left.lod`/`right.lod` (377 B each, `e52f23e3…`).
- `parts-lod/browser-parts-lod.vpak` (16,445 B, SHA-256 `acf205ce…`, sources=8:
  `project.voxy`, `assets.json`, `main.scene.json`, `model.vmodel`, `base.glb`,
  `proof.lod`, `left.lod`, `right.lod`).
- Scene: `part-near` (node 2 green, scale 4), `part-far` (node 1 red, scale 0.8)
  and `part-fallback` (raw GLB node 2 green, scale 4, no certificate).
- Chrome Canary 161.0.8219.4 (`parts-lod/evidence/report.json`): WebGPU/WebGL
  byte-identical `36b1c828…` (4,259 B; red 3,660, green 183,618); near coarse
  error 3.0678 px, far coarse error 0.6517 px; LOD instances exactly
  `part-near` (desired/selected 0/0, resident `[true,false]`, `part=2`) and
  `part-far` (1/1, `[true,true]`, `part=1`); `part-fallback` has no LOD row;
  region checks: `part-near`/`part-fallback` green-only, `part-far` red-only.
- Edge 159.0.4402.55 (`parts-lod/evidence/edge/report.json`): WebGPU/WebGL
  byte-identical `0dfaaf1a…` (4,330 B; red 3,782, green 189,728; errors
  3.1205 / 0.6629 px); identical telemetry/region assertions.
- Commands:

```sh
python3 tools/test_web_model_bindings.py --mode part-lod \
  --browser "$CHROME" --pkg web/pkg --output docs/engine-status-2026-12-12/vmodel/parts-lod/evidence
python3 tools/test_web_model_bindings.py --mode part-lod \
  --browser "$EDGE" --pkg web/pkg --output docs/engine-status-2026-12-12/vmodel/parts-lod/evidence/edge
```

- Native GPU pixel test: the same ignored
  `offscreen_textured_certified_lod_and_per_part_lod_keep_bindings` asserts the
  per-part LOD pixel isolation, model keys/residency
  (`("mesh",Some(1))` far coarse resident, `("mesh",Some(2))` near coarse
  evicted, `("raw",Some(2))` non-LOD) and history `[Some(0),Some(1)]`.
- Editor coverage: `crates/voxy_editor/tests/model_parts.rs`
  (`textured_and_per_part_lod_fixtures_export_and_play`) exports both new
  fixtures (closure includes `tex.png`/`left.lod`/`right.lod`) and opens them
  in Play/packaged mode; `asset_checkpoint` round-trips texture bindings and
  part certificates; `gpu_model` upload test asserts `whole_texture`,
  `whole_parts` and eager `part_lods` residency against the same fixtures.

## LOD authoring CLI (`voxy_editor --certify-lod`)

`voxy_editor --certify-lod BASE COARSE OUTPUT` certifies one coarse LOD level
from a base OBJ/glTF/GLB and a coarse OBJ variant (static OBJ bases) or a
whitespace-separated index-list file (all bases). It reuses the runtime witness
generators, archive encoders and decoders (`generate_indexed_lod_witnesses`,
`generate_subdivided_lod_witnesses`, `encode_lod_archive`,
`encode_skinned_morph_lod_archive`, `decode_*`), re-verifies the encoded bytes
and never writes on failure. The output is written atomically: a uniquely named
temporary file in the output directory is completely written and synced before
rename over the destination; write/sync/rename failures remove the temporary
file and preserve any existing output.

Options: `--kind static|skinned|morph` (auto-detected from the base),
`--search indexed|subdivided` (auto: indexed for static/skinned, subdivided for
morph), `--part N` (static glTF/GLB only: certify one node's local mesh),
`--depth N` (default 0), `--triangle-budget N` (default 4,000,000),
`--weight-bound F[,F...]` (morph; default authored `morph_weight_bounds()`),
`--limits bytes=…,positions=…,levels=…,indices=…,cells=…,morphs=…,morph_vectors=…`
(defaults match the editor/native archive limits). Errors are reported with
the failing stage (`witness generation`, `archive encoding`/`re-verification`,
`skeletal/morph LOD verification`, `morph LOD palette`, `part certificate`/
base identity). `--part` rejects OBJ bases, animated bases, out-of-range nodes
and non-mesh nodes; base `.import.json` geometry transforms apply before
identity checks exactly as in the importers.

```sh
cargo build --locked -p voxy_editor --bin voxy_editor

# Static certified OBJ (coarse variant remapped to base vertices)
target/debug/voxy_editor --certify-lod \
  docs/engine-status-2026-12-12/vmodel/project/base.obj \
  docs/engine-status-2026-12-12/vmodel/project/lod-1.obj \
  docs/engine-status-2026-12-12/vmodel/project/proof.lod \
  --kind static --search indexed --depth 1 --triangle-budget 1000000

# Skinned GLB (coarse index list)
target/debug/voxy_editor --certify-lod \
  docs/engine-status-2026-12-12/vmodel/skinned/project/base.glb \
  docs/engine-status-2026-12-12/vmodel/parts/project/coarse.indices /tmp/skinned.lod

# Morph-aware GLB (explicit 0.5 weight bound; authored bounds are the default)
target/debug/voxy_editor --certify-lod \
  docs/engine-status-2026-12-12/vmodel/morph-lod/project/base.glb \
  /tmp/morph.indices /tmp/morph.lod --weight-bound 0.5

# Per-part static certificate for editor.model-part.v1 node 1
target/debug/voxy_editor --certify-lod \
  docs/engine-status-2026-12-12/vmodel/parts-lod/project/base.glb \
  docs/engine-status-2026-12-12/vmodel/parts-lod/project/left.indices /tmp/left.lod \
  --kind static --part 1
```

`project/lod-1.obj` is the pinned meshopt probe output (`run_importer_probe.py`)
used as the static coarse variant (SHA-256 `a5354d5c…`); it is not referenced
by the package and does not change its closure. `project/proof.lod` (139,436 B,
SHA-256 `03adaece…`), `skinned/project/proof.lod` (377 B, `cfea1d8d…`),
`morph-lod/project/proof.lod` (467 B, `9aa8e683…`),
`parts/project/proof.lod` (722 B, `8eaa04dc…`),
`textured/project/proof.lod` = `obj.lod` (401 B, `af81dea3…`) and
`parts-lod/project/proof.lod` (722 B, `8eaa04dc…`) plus its per-part
`left.lod`/`right.lod` (377 B each, `e52f23e3…`) are reproduced
byte-identically by the CLI. `tools/test_model_lod_authoring.py` checks all
nine cases (including `--part 1/2`), deterministic reruns, invalid indices,
limit exhaustion, kind mismatch, non-mesh/OBJ/animated `--part` rejection;
evidence is in `authoring/report.json`.

## Existing regressions (final `web/pkg`, Chrome Canary)

- `evidence/regression-animated-gltf/report.json`: `webgpu-animation-animated-gltf` PASS
- `evidence/regression-webgl-dynamics/report.json`: `webgl-dynamics-assembly` PASS
- `evidence/regression-skin/report.json`: `webgpu-animation-skin` PASS
- `evidence/regression-morph/report.json`: `webgpu-animation-morph` PASS

## LOD selection math and observed levels

`voxy_render::LodPolicy::select_for_camera` computes, per instance/part:

- `projection = error_scale * pixels_per_world_unit`, where `error_scale` is
  the conservative world-scale bound of the view/model matrix (static) or of
  identity over world-space posed positions (skinned/morph-LOD), and
  `pixels_per_world_unit` is the conservative perspective pixel scale from the
  view-space AABB.
- `error(level) = level.object_error * projection`; morph-LOD archive levels
  carry the derived morph-aware envelope bound.
- With no previous level, the candidate is the coarsest level with
  `error <= target_pixels` (`target_pixels = 1.0`).
- With a previous level, refinement uses `target_pixels * (1 - hysteresis)
  = 0.85`; a previous level is retained while its error is
  `<= target_pixels * (1 + hysteresis) = 1.15`.

| fixture / browser | instance | first coarse error px | posed coarse error px | first selection/residency | posed selection/residency |
|---|---|---:|---:|---|---|
| static / Chrome | `vmodel-near` | 40.944037408687976 | same | 0 / `[true,true]` | 0 / `[true,true]` |
| static / Chrome | `vmodel-far` | 0.7740195288531946 | same | 1 / `[true,true]` | 1 / `[true,true]` |
| static / Edge | `vmodel-near` | 41.646939680286415 | same | 0 / `[true,true]` | 0 / `[true,true]` |
| static / Edge | `vmodel-far` | 0.7873074242227172 | same | 1 / `[true,true]` | 1 / `[true,true]` |
| skinned / Chrome | `vmodel-near` | 6.113810861176212 | 6.514996609244318 | 0 / `[true,false]` | 0 / `[true,false]` |
| skinned / Chrome | `vmodel-far` | 0.7796089777707431 | 0.7845639421133761 | 1 / `[true,true]` | 1 / `[true,true]` |
| skinned / Edge | `vmodel-near` | 6.218769038591615 | 6.6268420989888694 | 0 / `[true,false]` | 0 / `[true,false]` |
| skinned / Edge | `vmodel-far` | 0.7929928293915243 | 0.7980328575410645 | 1 / `[true,true]` | 1 / `[true,true]` |
| morph-LOD / Chrome | `vmodel-near` | 6.183478051574942 | — (fallback `[]`) | 0 / `[true,false]` | 0 / `[true,false]` |
| morph-LOD / Chrome | `vmodel-far` | 0.7798547185357978 | — (fallback `[]`) | 1 / `[true,true]` | 0 / `[true,false]` |
| morph-LOD / Edge | `vmodel-near` | 6.289632232840634 | — (fallback `[]`) | 0 / `[true,false]` | 0 / `[true,false]` |
| morph-LOD / Edge | `vmodel-far` | 0.7932427888842108 | — (fallback `[]`) | 1 / `[true,true]` | 0 / `[true,false]` |

- Static level 1 is a shared certified bundle: both instances keep it resident
  (`[true,true]`), while per-instance history selects base for near and coarse
  for far.
- Skinned and morph-LOD optional levels are per instance: far streams level 1
  (`[true,true]`) while near remains base-only (`[true,false]`). The skinned
  root-bob pose slightly changes the near/far coarse errors between first and
  posed ticks (both remain well above 1.15 px for near and below 0.85 px for
  far, so selections do not change).
- Morph-LOD at posed tick 35 has weights beyond the archive's 0.5 bound, so
  both instances deliberately fall back to exact base geometry.

The browser project-game state exposes this selection telemetry for LOD scenes
only under a top-level `lod` key; non-LOD state and static/skinned state shape
are unchanged:

```json
"lod": {
  "policy": {"target_pixels": 1.0, "hysteresis": 0.15},
  "instances": [
    {"object": "vmodel-far", "asset": "mesh", "desired": 1, "selected": 1,
     "level_errors_px": [0.0, 0.7796089777707431], "resident": [true, true]},
    {"object": "vmodel-near", "asset": "mesh", "desired": 0, "selected": 0,
     "level_errors_px": [0.0, 6.113810861176212], "resident": [true, false]}
  ]
}
```

`tools/test_web_vmodel.py` asserts policy `1.0/0.15`, near base, far coarse,
residency, error thresholds, and two-capture pose movement. Modes:
`static`, `skinned`, `morph-lod`. `morph-lod` mode additionally asserts the
first-frame coarse selection and the posed uncertified-weight fallback
(`desired=0`, `selected=0`, empty errors, `[true,false]`).

## Browser E2E commands

```sh
VM=docs/engine-status-2026-12-12/vmodel
CHROME="/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary"
EDGE="/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"

python3 tools/test_web_vmodel.py --browser "$CHROME" --output "$VM/evidence"
python3 tools/test_web_vmodel.py --browser "$EDGE" --output "$VM/evidence/edge"
python3 tools/test_web_vmodel.py --mode skinned --browser "$CHROME" --output "$VM/skinned/evidence"
python3 tools/test_web_vmodel.py --mode skinned --browser "$EDGE" --output "$VM/skinned/evidence/edge"
python3 tools/test_web_vmodel.py --mode morph-lod --browser "$CHROME" --output "$VM/morph-lod/evidence"
python3 tools/test_web_vmodel.py --mode morph-lod --browser "$EDGE" --output "$VM/morph-lod/evidence/edge"

VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/morph/evidence" \
  --case webgpu-animation-morph --case webgl-animation-morph \
  --case webgpu-animation-morph-transition --case webgl-animation-morph-transition \
  --case webgpu-animation-morph-mixed --case webgl-animation-morph-mixed \
  --case webgpu-animation-skin --case webgl-animation-skin \
  --case webgpu-animation-animated-gltf --case webgl-animation-animated-gltf
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$EDGE" --pkg web/pkg \
  --output "$VM/morph/evidence/edge" \
  --case webgpu-animation-morph --case webgl-animation-morph \
  --case webgpu-animation-morph-transition --case webgl-animation-morph-transition \
  --case webgpu-animation-morph-mixed --case webgl-animation-morph-mixed

# Existing static-vmodel regression reports:
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-animated-gltf" --case webgpu-animation-animated-gltf

# Model-part selection fixture (Chrome and Edge, WebGPU + WebGL):
python3 tools/test_web_model_parts.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/parts/evidence"
python3 tools/test_web_model_parts.py --browser "$EDGE" --pkg web/pkg \
  --output "$VM/parts/evidence/edge"

# Textured certified LOD fixture (GLB auto + OBJ recipe texture):
python3 tools/test_web_model_bindings.py --mode textures --browser "$CHROME" --pkg web/pkg \
  --output "$VM/textured/evidence"
python3 tools/test_web_model_bindings.py --mode textures --browser "$EDGE" --pkg web/pkg \
  --output "$VM/textured/evidence/edge"

# Per-part static LOD fixture:
python3 tools/test_web_model_bindings.py --mode part-lod --browser "$CHROME" --pkg web/pkg \
  --output "$VM/parts-lod/evidence"
python3 tools/test_web_model_bindings.py --mode part-lod --browser "$EDGE" --pkg web/pkg \
  --output "$VM/parts-lod/evidence/edge"

# Native real-adapter pixel checks (parts, textured LOD and per-part LOD):
cargo test --locked -p voxy_native_player --lib offscreen_selected_model_parts -- --ignored
cargo test --locked -p voxy_native_player --lib offscreen_textured_certified -- --ignored

# Deterministic LOD authoring reproduction (static/skinned/morph/parts):
python3 tools/test_model_lod_authoring.py --report "$VM/authoring/report.json"
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-webgl-dynamics" --case webgl-dynamics-assembly
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-skin" --case webgpu-animation-skin
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-morph" --case webgpu-animation-morph
```

Evidence reports are under `evidence/`, `evidence/edge/`, `skinned/evidence/`,
`skinned/evidence/edge/`, `morph/evidence/`, `morph/evidence/edge/`,
`morph-lod/evidence/`, `morph-lod/evidence/edge/`, `parts/evidence/`,
`parts/evidence/edge/`, `textured/evidence/`, `textured/evidence/edge/`,
`parts-lod/evidence/`, and `parts-lod/evidence/edge/`; decal evidence lives
under `evidence/decals/{chrome,edge}/report.json` (see `decals/README.md`); each
report carries the runtime hashes above.

## Residuals / limits

- **Morph glTF**: WebGL now supports morph-capable skinned and rigid primitives
  (including animated weights, `morph_weights` overrides, clip transitions,
  mixed morph/non-morph primitives and multiple primitives). WebGPU keeps its
  compute-skinned morph path unchanged.
- **Morph `.vmodel`**: skinned morph bases (including rigid morph-only bases
  promoted to the unified skinned palette) with a certified `VOXYMCD1` archive
  are supported on both WebGPU and WebGL. Legacy `VOXYLCD1` certificates bound
  to morph bases and morph certificates bound to non-morph bases are rejected
  by the decoders.
- Morph-LOD weights outside the certified archive bound (or mismatched/NaN
  weights) fall back to exact base geometry (LOD0); the fallback is visible in
  state telemetry as `desired=0`, empty errors, base-only residency, and is
  exercised by the fixture at tick 35.
- WebGL has no device-loss recovery path in this runtime (existing limitation):
  WebGPU recovery tests remain, WebGL cases assert byte-identical same-tick
  replay instead. Web has no project checkpoint/restore API.
- `editor.model-part.v1` is now honored for static glTF/GLB and static `.vmodel`
  bases in the browser player, editor preview/Play and native player, including
  expanded-hierarchy containers. Static parts use per-part certified LOD when
  the recipe supplies `parts` (native/web stream and evict each part bundle
  independently; editor loads all part levels eagerly under the geometry
  budget with no per-part eviction) and fall back to base node geometry
  otherwise. Per-part LOD is static-only: concrete parts on animated/skinned/
  morph bases and on OBJ bases still reject. Whole-model certified static/
  skinned/morph LOD remains unchanged. Invalid-part rejection is covered by
  shared `select_static_part` unit tests plus editor package/Play and native
  project-load tests rather than a separate invalid browser package.
  Candidate selection uses the single browser primary camera.
- Certified whole-model LOD binds one texture per bundle. Multi-material/mixed
  glTF bases without an explicit recipe `texture` cannot share one certified
  mesh, so whole renders use grouped per-node base draws (textures preserved,
  no certified LOD); an explicit recipe `texture` overrides all materials and
  keeps LOD. Raw OBJ without a `.vmodel` recipe stays untextured (white); OBJ
  material tint/base-color factors are not separately bound beyond vertex
  colors and the optional single texture. Per-part texture overrides use the
  same single-image binding (no per-material archives). The editor skips
  uploading the unused whole certified LOD bundle for grouped multi-material
  bases (only per-node base geometry and the combined selection outline are
  budgeted), while an explicit recipe `texture` keeps the whole LOD path.
- Native real-adapter pixel coverage is the two `#[ignore]`d tests
  `offscreen_selected_model_parts_render_only_selected_nodes` and
  `offscreen_textured_certified_lod_and_per_part_lod_keep_bindings` (both pass
  locally on Metal against the checked-in parts/textured/parts-lod `.vpak`s);
  GPU-less CI skips them, so browser E2E remains the default pixel gate.
- LOD authoring is exposed as the `voxy_editor --certify-lod` CLI (plus the
  public `voxy_editor::model_lod_certify` library API); there is no interactive
  GUI/MCP button for it, and producing a coarse variant/index list remains an
  upstream simplification step (e.g. the pinned meshopt probe for the static
  fixture). Existing `morph-lod/certify_proof.rs` and
  `skinned/make_fixture.py` remain as historical/reference producers and are
  reproduced byte-identically by the CLI.
- WebGL CPU fallback re-evaluates/bakes morph geometry per accepted pose/tick
  (bounded by the 128 MiB geometry budget and atomic old-geometry refund); it is
  intended for compatibility, not large-mesh performance. GPU compute skinning
  remains the WebGPU path.
- Browser qualification covers Chrome Canary 161.0.8219.4 and Microsoft Edge
  159.0.4402.55 on WebGPU and WebGL; Firefox and WebKit/Safari were not run.
- The static fixture's far instance is intentionally tiny (9x10/9x11 px) to keep
  its coarse error below 1 px; skinned far is ~52x60 px and morph-LOD far is
  ~52x60 px.
- Fixture `.vpak` files (`browser-vmodel.vpak`, `browser-skinned-vmodel.vpak`,
  `morph/morph-mixed.vpak`, `morph-lod/browser-morph-lod-vmodel.vpak`,
  `parts/browser-model-parts.vpak`, `textured/browser-textured-vmodel.vpak`,
  `parts-lod/browser-parts-lod.vpak`,
  `decals/browser-decals*.vpak`, `navigation/browser-navigation.vpak`) are
  versioned via `.gitignore` exceptions (decal E2E is documented in
  `decals/README.md`, dynamic navigation E2E in `navigation/README.md`);
  `web/pkg` remains gitignored.
