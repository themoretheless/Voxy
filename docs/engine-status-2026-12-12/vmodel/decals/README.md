# Browser decal textures and rendering evidence

This fixture covers textured decals end-to-end in the browser project player:
per-texture grouping, UV orientation, untextured/missing/invalid-image white
fallback, trigger-spawned runtime decals, and finite lifetime expiry.

## Asset/key contract

- `Decal3D.texture: Option<String>` (and the nested
  `TriggerDecal3D.decal.texture`) is an optional **logical asset key** resolved
  through the project `assets.json` manifest (`AssetLocations::source`).
  For direct/no-manifest editor projects the key is treated as a project-relative
  source path.
- `None` draws the white fallback texture with authored quad UVs/vertex color.
- A key that is syntactically invalid (empty, >1024 UTF-8 bytes, or containing
  control characters) is rejected by `Decal3D::valid()` / editor validation.
- A syntactically valid key whose asset is absent, whose file cannot be decoded,
  or whose bytes are not PNG/JPEG renders through the white fallback. Decal
  rendering stays usable. Editor/native caches key entries by source path plus a
  cheap stat stamp (file length + modification time for directories; the
  precomputed package digest for `.vpak` sources), so unchanged frames do no
  source hashing/reads and missing/invalid mapped files are not retried until
  that stamp changes. A key absent from `assets.json` is skipped without file
  I/O and re-resolved only when the manifest stamp changes (editor/native);
  the web player's per-scene `DecalGraphics` table is immutable and unresolved
  once per scene/package load.
- Image limits: 16 MiB source, 4096 px per dimension, at most 64 distinct decal
  texture keys, and a 64 MiB scene/view byte budget. Editor/native caches charge
  the exact uploaded RGBA8 mip-chain size (base level plus every mip level from
  `ImageAsset::mip_chain`), so the budget is conservative with respect to GPU
  mip memory. The web player charges decoded base RGBA8 bytes only; aligning it
  would require a wasm/evidence rebuild and is a documented residual. Exceeding
  the count or byte budget is a bounded error.
- Texture sampling is linear with mipmapping and clamp-to-edge; quad UVs remain
  `[0,1]` with `u` increasing along local +X and `v` increasing toward local -Y.

## Fixture

- Generator: `make_fixture.py` (deterministic PNGs + scene + manifest).
- Project: `project/`; built package: `browser-decals.vpak` (19,711 B, SHA-256
  `24675ca98c32395f8a6e1a09b814b091d8fa2cce29afb5a5aeceb5200b4fb769`).
- Scene objects: `burn` (8x8 TL red / TR green / BL blue / BR yellow texture),
  `soot` (solid magenta), `untextured` (yellow vertex color), `missing`
  (unbound key `decal-missing`, blue vertex color), `broken` (manifest maps
  `decal-broken` to invalid image bytes, green vertex color), `trigger`
  (`BoxTrigger` + `TriggerDecal3D` with cyan 0.75 s lifetime) overlapped by a
  static `BoxCollider` so the first tick spawns a runtime decal.
- Regenerate:

```sh
python3 docs/engine-status-2026-12-12/vmodel/decals/make_fixture.py
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/vmodel/decals/project \
  docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak
```

## Browser E2E

The wasm player build and both headless browsers were run with
`tools/test_web_decals.py`; each backend passes:

```sh
VOXY_WEB_PROFILE=dev VOXY_WASM_BINDGEN=/tmp/voxy-wasm-bindgen-0.2.127/bin/wasm-bindgen web/build.sh
python3 tools/test_web_decals.py \
  --browser "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary" \
  --backends webgpu,webgl \
  --output docs/engine-status-2026-12-12/vmodel/evidence/decals/chrome
python3 tools/test_web_decals.py \
  --browser "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
  --backends webgpu,webgl \
  --output docs/engine-status-2026-12-12/vmodel/evidence/decals/edge
```

- Runtime evidence: `evidence/decals/{chrome,edge}/report.json` with per-backend
  `{webgpu,webgl}/state.json`, `{webgpu,webgl}/initial.png`,
  `{webgpu,webgl}/late.png`, and test/browser logs under
  `{webgpu,webgl}/`.
- Chrome Canary `161.0.8219.4` and Edge `159.0.4402.55`: both WebGPU and WebGL
  render the four burn quadrants in the expected screen quadrants, magenta soot,
  yellow untextured, blue missing-texture fallback, green invalid-image
  fallback and a cyan trigger-spawned decal. Initial and late captures differ
  only in the trigger decal region after its 0.75 s lifetime expires
  (Chrome: 34,782 changed pixels, bbox `[593,382 187x186]`; Edge: 35,721 changed
  pixels, bbox `[589,389 189x189]`). WebGPU and WebGL captures are byte-identical
  per browser.
- `state.json` confirms authored textures and the promoted
  `runtime-decal-000000` node (`texture: "decal-trigger"`, `lifetime: 0.75`).

## Native/editor verification

- Native GPU offscreen (ignored by default, run explicitly):
  `cargo test --locked -p voxy_native_player --lib offscreen_textured_decals_and_fallbacks_render_pixels -- --ignored`
  checks two uploaded textures, invalid/missing white fallbacks, burn quadrant
  UV orientation, unchanged-frame no-rehash/no-read reuse, texture-file reload
  on a later frame, mip-chain byte accounting and the cross-texture byte-budget
  error.
- Editor GPU cache test:
  `cargo test --locked -p voxy_editor --lib editor_decal_texture_cache_loads_reloads_evicts_and_bounds -- --ignored`
  checks manifest/direct resolution, no-rehash/no-read fast paths for unchanged
  sources/manifest and cached invalid/missing entries, changed-file and
  changed-manifest reloads, invalid-image fallback, white-fallback identity,
  eviction, the 64-key budget and the cross-texture byte-budget error.
- Host tests cover grouping/sort preservation (`voxy_web::decal_cpu`,
  `voxy_native_player::render::decal`, `voxy_editor::app::decals`), texture
  descriptor validation, legacy JSON defaults, MCP schema/validation,
  authoring undo/save/load and existing checkpoint/slot roundtrips.

## Residual gap

Browser E2E verifies trigger **enter** spawn, runtime identity promotion,
texture/color/lifetime rendering and fade/expiry suppression. Trigger **exit**
despawn (`despawn_on_exit`) is covered by the shared gameplay/editor/native
unit tests, not by a moving-body browser scenario.

Web decal texture accounting currently checks decoded base RGBA8 bytes rather
than the mip-chain total used by editor/native; changing it requires rebuilding
`web/pkg` and the browser evidence.
