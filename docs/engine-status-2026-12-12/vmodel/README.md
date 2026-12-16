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

- `web/pkg/voxy_web_bg.wasm`: 44,051,354 B, SHA-256
  `f78c77984b401b679bace76bd783e91e7ecab83bf1082e370644b6c558867d2a`
- `web/pkg/voxy_web.js`: 171,945 B, SHA-256
  `9a35cae5892a946642d6902a6ca13538ece8f17eac08d6a5a83454dfc2d64dfb`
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
    (`VOXYMCD1`) encoded through the public morph API:
    `morph-lod/certify_proof.rs` is the reference program (copy it to a
    temporary `voxy_model` example to rerun; it is not part of the crate);
    `generate_subdivided_lod_witnesses(source, coarse_square, 0, 100)` +
    `encode_skinned_morph_lod_archive(mesh, &morph, &names, &[0.5], variants,
    MorphLodArchiveLimits { bytes:16 MiB, positions:65_536, levels:8,
    indices:1_572_864, cells:262_144, morphs:256, morph_vectors:1_500_000 })`.
    Certified level-1 error is 0.00800000038 model units and the recorded
    weight bound is deliberately 0.5 while the clip reaches 1.0.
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
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-webgl-dynamics" --case webgl-dynamics-assembly
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-skin" --case webgpu-animation-skin
VOXY_WEB_NO_SANDBOX=1 python3 tools/test_web_browser.py --browser "$CHROME" --pkg web/pkg \
  --output "$VM/evidence/regression-morph" --case webgpu-animation-morph
```

Evidence reports are under `evidence/`, `evidence/edge/`, `skinned/evidence/`,
`skinned/evidence/edge/`, `morph/evidence/`, `morph/evidence/edge/`,
`morph-lod/evidence/`, and `morph-lod/evidence/edge/`; decal evidence lives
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
- Whole-model LOD only; `editor.model-part.v1` selection remains unsupported.
  Candidate selection uses the single browser primary camera.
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
  `decals/browser-decals*.vpak`, `navigation/browser-navigation.vpak`) are
  versioned via `.gitignore` exceptions (decal E2E is documented in
  `decals/README.md`, dynamic navigation E2E in `navigation/README.md`);
  `web/pkg` remains gitignored.
