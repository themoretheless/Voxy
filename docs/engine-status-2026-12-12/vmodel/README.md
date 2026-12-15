# Browser player certified `.vmodel` LOD evidence

Static and skinned certified `.vmodel` recipes are supported by the browser
project-game player. Morph `.vmodel` bases remain explicitly rejected. Skinned
`.vmodel` runs on WebGPU (compute skinner) and WebGL (CPU-baked non-morph
fallback); both paths produce byte-identical captures for the fixture below.

## Static fixture

- Checked-in package (ready for commit; unignored by
  `!/docs/engine-status-2026-12-12/vmodel/browser-vmodel.vpak`):
  `browser-vmodel.vpak`, 497,538 bytes, SHA-256
  `7b7378f1f180a554a84f6aa1e48feba55de7a092589e4ac93b44d394b92b5116`.
- Reproducible source project: `project/`.
- Upstream fixture: `base.obj`, `proof.lod`, `model.vmodel` are byte-identical
  copies of `docs/engine-status-2026-11-11/lod-native-forced-retry/fixture/`
  (hashes `5c3f123f…`, `03adaece…`, `cebe545b…`; base 289 vertices / 512 faces,
  two certified levels).
- Scene (`project/main.scene.json`): `vmodel-near` scale 4.0 at
  `[0.03,-2.0,-0.94]` and `vmodel-far` scale 0.14 at `[-1.87,-0.07,-0.0028]`,
  red lit material, sun light, orbit camera target `[0,0,0]`, distance 8.0,
  yaw 0.4, pitch 0.45; sidecars `base.obj.import.json` /
  `model.vmodel.import.json`.
- Package closure (`sources=8`): `project.voxy`, `assets.json`,
  `main.scene.json`, `model.vmodel`, `base.obj`, `proof.lod`,
  `base.obj.import.json`, `model.vmodel.import.json`.
- Regenerate deterministically (output path must not exist; two builds produce
  the same SHA-256):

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
  `ddbeb5bd1efff21acf72e60255cb52971e82c575e38667329fc6c3e8d66309ed`) is a
  deterministic synthetic skinned GLB: 5 vertices, one joint, one skinned
  primitive, and one root translation animation `bob` (0 → 0.3 +Y over 1 s).
  The base geometry is a square (`[0,1,2],[0,2,3]`) plus one tiny extra
  triangle `[0,1,4]` with `E=(0.5,0,0.008)`; the coarse level drops that extra
  triangle (`[0,1,2],[0,2,3]`, 6 indices vs 9). Certificate `proof.lod`
  (377 B, SHA-256
  `cfea1d8d155ad6c8120c2d962b89bc56452d8f65765ef3f33a961198d9ffde98`) is
  produced by the existing `voxy_model/examples/certify_skinned_lod` tool with
  depth 0; `skinned/make_fixture.py` regenerates `base.glb` and `proof.lod`
  byte-identically. `profile_skinned_lod` reports geometric bounds 0.0080–0.0160
  model units across sampled poses/world scales (the bind-pose bound is
  0.00800000038).
- Scene (`skinned/project/main.scene.json`): two instances of skinned asset
  `mesh`: `vmodel-near` scale 4.0 at `[0.03,-2.0,-0.94]` and `vmodel-far`
  scale 0.8 at `[-2.2,-0.4,-0.016]`; red lit material; sun light with
  `editor.directional-shadow.v1`; both instances carry
  `editor.opaque-shadow-caster.v1` so skinned shadow casters use the selected
  geometry; camera target `[0,0,0]`, distance 8.0, yaw 0.4, pitch 0.45.
  Sidecars `base.glb.import.json` and `model.vmodel.import.json`.
- Package closure (`sources=8`): `project.voxy`, `assets.json`,
  `main.scene.json`, `model.vmodel`, `base.glb`, `proof.lod`,
  `base.glb.import.json`, `model.vmodel.import.json`.
- Regenerate base/certificate and package:

```sh
python3 docs/engine-status-2026-12-12/vmodel/skinned/make_fixture.py
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/vmodel/skinned/project \
  docs/engine-status-2026-12-12/vmodel/skinned/browser-skinned-vmodel.vpak
```

Native sanity checks (both packages) pass:
`target/debug/voxy_editor --package <vpak> --game-check` →
`GAME CHECK PASS ticks=120 objects=4 prefab_instances=0`.

## LOD selection math and observed levels

`voxy_render::LodPolicy::select` computes, per instance/part:

- `projection = error_scale * pixels_per_world_unit`, where
  `error_scale = sqrt(one_norm * inf_norm)` of `view * model` (static) or of the
  identity view over world-space posed positions (skinned), and
  `pixels_per_world_unit` is the conservative perspective pixel scale from the
  view-space AABB (`SceneCamera::lod_bounds` + `lod_pixel_scale`).
- `error(level) = level.object_error * projection`.
- With no previous level (`previous=None`), the candidate is the coarsest level
  with `error <= target_pixels` (`target_pixels = 1.0` here).
- With a previous level, candidate refinement uses
  `target_pixels * (1 - hysteresis) = 0.85`; if the candidate would refine and
  the previous level's error is `<= target_pixels * (1 + hysteresis) = 1.15`,
  the previous level is retained.

Coarse selection therefore requires coarse screen error **at most 1.0 px** on
first selection (and at most 1.15 px to retain hysteresis); an error above
1.0 px requests base geometry.

Static geometry checked independently: base AABB min `[0,0,-1.75e-8]`, max
`[1,1,0.2]`, eye ≈ `(2.8052,3.4797,6.6349)`, near/far centers 8.012 m/8.786 m,
certificate `object_error ≈ 0.04730966` model units.

| fixture / browser | instance | coarse error px | desired | selected | resident |
|---|---|---:|---:|---:|---|
| static / Chrome 1280x699 | `vmodel-near` | 40.944037408687976 | 0 | 0 | `[true, true]` |
| static / Chrome 1280x699 | `vmodel-far` | 0.7740195288531946 | 1 | 1 | `[true, true]` |
| static / Edge 1272x711 | `vmodel-near` | 41.646939680286415 | 0 | 0 | `[true, true]` |
| static / Edge 1272x711 | `vmodel-far` | 0.7873074242227172 | 1 | 1 | `[true, true]` |
| skinned / Chrome 1280x699 | `vmodel-near` | 6.113810861176212 | 0 | 0 | `[true, false]` |
| skinned / Chrome 1280x699 | `vmodel-far` | 0.7796089777707431 | 1 | 1 | `[true, true]` |
| skinned / Edge 1272x711 | `vmodel-near` | 6.218769038591615 | 0 | 0 | `[true, false]` |
| skinned / Edge 1272x711 | `vmodel-far` | 0.7929928293915243 | 1 | 1 | `[true, true]` |

- Static level 1 is a shared certified bundle: near and far both keep it
  resident (`[true,true]`), while per-instance history selects base for near and
  coarse for far.
- Skinned optional levels are per instance: far streams level 1 (`[true,true]`)
  while near remains base-only (`[true,false]`).
- In both fixtures near coarse error is far above 1.15 px (stays base) and far
  coarse error is below 0.85 px (stably coarse without hysteresis retention).

The browser project-game state exposes this selection telemetry for LOD scenes
only under a top-level `lod` key (non-LOD project state remains byte-identical):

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

`tools/test_web_vmodel.py` asserts policy `1.0/0.15`; near desired/selected 0
with coarse error above 1.15; far desired/selected 1 with coarse error in
`(0,0.85]`; static residency `[true,true]` for both; skinned residency
`[true,false]` near and `[true,true]` far. Skinned mode additionally validates
both pre-pose and posed `lod` states (`lodFirst` and `lod`) and requires the two
captures to differ and both contain two red components.

## Browser E2E

Tooling:

- `wasm-bindgen-cli 0.2.127` installed outside the repo with
  `CARGO_HOME=/tmp/voxy-cargo-home CARGO_TARGET_DIR=/tmp/voxy-wasm-bindgen-target
  cargo install --locked wasm-bindgen-cli --version 0.2.127 --root
  /tmp/voxy-wasm-bindgen-0.2.127`.
- Final `web/pkg` rebuilt from the current tree with
  `VOXY_WEB_PROFILE=dev VOXY_WASM_BINDGEN=/tmp/voxy-wasm-bindgen-0.2.127/bin/wasm-bindgen web/build.sh`:
  - `web/pkg/voxy_web_bg.wasm`: 40,190,631 B, SHA-256
    `e4c67358b8ca3c880eb0032af70da7b8d958b0a715c56a304b6190cd7b5a1b00`
  - `web/pkg/voxy_web.js`: 168,646 B, SHA-256
    `37e2598808744628c3654ec96ba9c37e7f9f39ecfde96642dfcea9d492e29463`
- Chromium: `Google Chrome Canary.app` (`Chrome/161.0.8218.0`) and
  `Microsoft Edge.app` (`Edg/159.4402.55`), headless. The qualification shell
  runs inside an outer process sandbox, so the test launcher adds
  `--no-sandbox --disable-gpu-sandbox --disable-setuid-sandbox` for the
  disposable profile; `tools/test_web_browser.py` does the same only when
  `VOXY_WEB_NO_SANDBOX=1` is set.
- `Cargo.lock` stayed byte-identical (`cd3d22d7…`).

Run:

```sh
python3 tools/test_web_vmodel.py \
  --browser "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary" \
  --output docs/engine-status-2026-12-12/vmodel/evidence
python3 tools/test_web_vmodel.py \
  --browser "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
  --output docs/engine-status-2026-12-12/vmodel/evidence/edge
python3 tools/test_web_vmodel.py --mode skinned \
  --browser "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary" \
  --output docs/engine-status-2026-12-12/vmodel/skinned/evidence
python3 tools/test_web_vmodel.py --mode skinned \
  --browser "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
  --output docs/engine-status-2026-12-12/vmodel/skinned/evidence/edge
```

`tools/test_web_vmodel.py` serves `web/game.html` and `web/pkg`, loads the
`.vpak` through the real file input, drives fixed ticks through
`advance_project_frame`, asserts status/backend/camera/models and the `lod`
telemetry, captures the canvas and validates PNG pixels. `web/tests/project-vmodel.mjs`
runs inside the page via the shared CDP harness (`web/tests/project-browser.mjs`);
skinned mode drives 12 frames, captures, then drives 24 more frames (35 ticks
total) and captures again, asserting the pose changed and both frames contain
the near/far model components.

### Static evidence

- Chrome Canary, WebGPU (`BrowserWebGpu`, 1280x699): PASS; capture
  `evidence/webgpu/capture.png` SHA-256
  `1d336e56f5afe226b910c635a3d78dcb47fcec4aa3158a4b06b02c62b2247183`
  (29,582 B), 88,023 red pixels; components near 87,949 px `(665,183,355,321)`,
  far 74 px `(519,323,9,10)`.
- Chrome Canary, WebGL (`Gl`): PASS; capture byte-identical to WebGPU.
- Edge, WebGPU/WebGL: PASS; capture `evidence/edge/webgpu/capture.png` SHA-256
  `3e41be5411278a4d9522ce3a1f38e9c39c8bee3a3ee442720521d63048ef9ceb`
  (29,891 B), 91,069 red pixels; components near 90,993 px `(661,186,361,327)`,
  far 76 px `(513,328,9,11)`; WebGL byte-identical.

### Skinned evidence

- Chrome Canary 1280x699, WebGPU and WebGL: PASS; WebGPU and WebGL captures are
  byte-identical (`skinned/evidence/webgpu` / `webgl`):
  - pre-pose capture `capture.png` SHA-256
    `612a4047b5e1f77357909740cb1d107dd86ad438013eb49398c99540420b5e6f`
    (46,735 B), 93,868 red pixels; components near 91,432 px `(665,166,361,325)`,
    far 2,436 px `(498,295,52,60)`.
  - posed capture `capture-posed.png` SHA-256
    `e3d91dfe75fe48b0e030f0b9c6e685fc0be1cfb70fa584b16d970a4898ab34ca`
    (48,585 B), 101,677 red pixels; components near 99,207 px `(666,126,372,336)`,
    far 2,470 px `(497,288,53,61)`.
  - `ticks` 11 → 35, `poseMoved=true`, `lodFirst == lod`: near base
    `[true,false]`, far coarse `[true,true]`.
- Edge 1272x711, WebGPU and WebGL: PASS; WebGPU and WebGL captures are
  byte-identical (`skinned/evidence/edge/webgpu` / `webgl`):
  - pre-pose capture `e6257a61dbf3816ca36cac58dd47c1105d2c5653fe76eebb652a9c80dd0ce49d`
    (48,201 B), 97,098 red pixels; components near 94,579 px `(661,168,367,332)`,
    far 2,519 px `(491,300,54,61)`.
  - posed capture `b9da997f1c27cfa14e917589b188499dcbde17b35018468dff2262667df7057a`
    (50,742 B), 105,182 red pixels; components near 102,628 px `(662,128,379,342)`,
    far 2,554 px `(491,293,53,62)`.
  - WebGPU/WebGL identical; `lodFirst == lod`: near base `[true,false]`, far
    coarse `[true,true]`.
- Skinned WebGL uses CPU-baked base and selected level geometry (no compute
  skinner); matching captures against WebGPU demonstrate GPU/CPU deformation and
  selected-geometry parity for both poses. Shadow casters use the same selected
  base/coarse geometry on both backends.

### Existing browser regressions (same `web/pkg`, Chrome Canary)

- `evidence/regression-animated-gltf/report.json`:
  `webgpu-animation-animated-gltf` PASS.
- `evidence/regression-webgl-dynamics/report.json`:
  `webgl-dynamics-assembly` PASS.
- `evidence/regression-skin/report.json`: `webgpu-animation-skin` PASS (GPU
  skinned animation unchanged).
- `evidence/regression-morph/report.json`: `webgpu-animation-morph` PASS (GPU
  morph animation unchanged).
- `animated-gltf` and `webgl-dynamics` state and capture hashes are unchanged
  from the previous build; non-LOD project state remains byte-identical.

## Residuals / limits

- **Morph `.vmodel`** bases remain explicitly rejected with
  `morph LOD needs a morph-aware error certificate`; static and skinned bases
  only. Existing GPU morph animation is unaffected (regression passes); morph
  animation on WebGL still requires compute skinning (existing residual).
- Skinned `.vmodel` requires one skinned primitive and no morph; multi-primitive,
  non-skinned, invalid certificate/base-identity/source-mismatch combinations
  are rejected without affecting existing models.
- Whole-model certified LOD only: combined static mesh (or single skinned
  primitive); `editor.model-part.v1` node/texture selection is not supported in
  the browser player.
- Skinned LOD telemetry is exposed through `project_game_state()` for LOD
  scenes; it reports the last selection pass and per-instance selected/resident
  levels. Static and skinned fixtures in the same scene share the unified
  128 MiB model-geometry budget; static optional levels are per-bundle and
  skinned optional levels are per-instance.
- Skinned WebGL fallback bakes base and selected level geometry per pose/tick;
  it is intended for compatibility, not large meshes. GPU compute skinning
  remains the WebGPU path.
- Browser execution was verified on Chrome Canary and Microsoft Edge (WebGPU +
  WebGL); Firefox and WebKit/Safari were not run.
- The static fixture's far instance is intentionally small (9x10/9x11 px) because
  its coarse error must stay below the 1 px target; the skinned fixture's far
  instance is larger (~52x60 px) because its certificate error is smaller
  (≈0.008 model units).
- The two fixture `.vpak` files are currently untracked but unignored via the
  `.gitignore` exceptions above; they and the project/evidence files are ready
  for the lead to commit. `web/pkg` is gitignored and remains a local dev build.
