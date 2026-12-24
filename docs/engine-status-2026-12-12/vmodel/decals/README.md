# Browser decal textures, trigger-exit, limits and checkpoint compatibility

This evidence covers textured decals end-to-end in the browser project player
(Chrome Canary and Edge, WebGPU and WebGL): per-texture grouping, UV
orientation, untextured/missing/invalid-image/oversized-dimension white
fallbacks, trigger-enter spawning, trigger-exit despawn vs
`despawn_on_exit: false`, fade/timer expiry, texture count/byte limits with
clean failure and recovery, per-package texture replacement, and legacy
checkpoint/slot compatibility. A movement-driven scenario additionally walks a
`CharacterBody` through real trigger volumes with keyboard input and verifies
enter spawn, in-volume fade expiry/suppression, exit despawn and keep behavior.

## Asset/key contract and limits

- `Decal3D.texture: Option<String>` (and the nested
  `TriggerDecal3D.decal.texture`) is an optional **logical asset key** resolved
  through the project `assets.json` manifest (`AssetLocations::source`).
  For direct/no-manifest editor projects the key is a project-relative source
  path.
- `None` draws the white fallback texture with authored quad UVs/vertex color.
- A key that is syntactically invalid (empty, >1024 UTF-8 bytes, or containing
  control characters) is rejected by `Decal3D::valid()` / editor validation.
- Valid keys whose asset is absent, unreadable, undecodable, or rejected by
  image limits render through the white fallback. Limits: 16 MiB source, 4096
  px per dimension, 64 MiB scene/view byte budget, at most 64 distinct decal
  texture keys. Exceeding the count or scene byte budget is a bounded load
  error (`decal texture count budget exceeded` /
  `decal texture byte budget exceeded`), not a panic or fallback.
- **Budget semantics are aligned across editor/native/web**: scene bytes charge
  the exact uploaded RGBA8 mip-chain size (base level plus every mip level from
  `ImageAsset::mip_chain`), so `MAX_DECAL_TEXTURE_PIXEL_BYTES` is conservative
  with respect to GPU mip memory. For example, 4096x2048 costs 44,739,244 bytes
  per texture; two such textures exceed the 64 MiB budget. The shared
  arithmetic is covered by `voxy_presentation::decals` host tests plus editor/native
  GPU cache tests.
- Grouping is identical in all three hosts: global far-to-near sort, merging
  **adjacent** quads with the same raw texture key into one draw; untextured
  and fallback quads draw on the white texture. Quad UVs are `[0,1]` with `u`
  along local +X and `v` toward local -Y; linear mip sampling with default
  clamp.
- Editor/native caches key entries by source path plus a cheap stat stamp
  (length + mtime for directories, precomputed digest for `.vpak` sources).
  Unchanged frames do no source hashing/reads; changed files reload; missing,
  invalid and over-budget mapped entries stay cached as `None` until the stamp
  changes. A key absent from `assets.json` is skipped without file I/O and
  re-resolved when the manifest stamp changes.
- The browser player's `DecalGraphics` table is immutable per scene/package:
  textures are decoded/uploaded when a package or scene is opened, invalid or
  over-limit entries are skipped (fallback) or fail the load (count/byte
  budgets), and opening another package/scene replaces the table and releases
  the previous textures. Browsers load immutable `.vpak` packages and have no
  live filesystem watcher; hot reload is an editor/native directory-project
  feature, while web hot replacement is re-packaging/reloading the game
  (verified by the limits/recovery case below).

## Fixtures

`make_fixture.py` deterministically generates five projects; the packages are
checked in and unignored in `.gitignore`:

| Package | Purpose | Bytes | SHA-256 |
|---|---|---|---|
| `browser-decals.vpak` | basic textures/UV/fallback/expiry | 19,711 | `24675ca98c32395f8a6e1a09b814b091d8fa2cce29afb5a5aeceb5200b4fb769` |
| `browser-decals-exit.vpak` | trigger-exit, keep, fade/expiry, oversized fallback | 29,120 | `26b66e27d61f68fbf2ada1b97e26578efc13871d7299657b0508eeeb615509d6` |
| `browser-decals-over-budget.vpak` | 65 distinct texture keys | 171,234 | `06ab4a47d79461df9e64094e94f216aa82cb6bb9f445439c571a215b6df83b47` |
| `browser-decals-byte-budget.vpak` | two 4096x2048 textures (2x44.7 MiB mip chains) | 231,617 | `180a0d9036280fcbcbfa89902c8a84c6a5839e411d6277f86318907bb6973c65` |
| `browser-decals-walk.vpak` | walking `CharacterBody` movement through trigger stations | 21,069 | `2f55626f2f551773f60829e6785730014452b8e384ba53dc5c39925eb3a2b193` |

Regenerate and package:

```sh
python3 docs/engine-status-2026-12-12/vmodel/decals/make_fixture.py
rm -f docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/vmodel/decals/project \
  docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak
for name in exit over-budget byte-budget walk; do
  rm -f "docs/engine-status-2026-12-12/vmodel/decals/browser-decals-${name}.vpak"
  target/debug/voxy_editor --build-project \
    "docs/engine-status-2026-12-12/vmodel/decals/browser-decals-${name}-project" \
    "docs/engine-status-2026-12-12/vmodel/decals/browser-decals-${name}.vpak"
done
```

- **Basic** (`project/`): `burn` (8x8 TL red / TR green / BL blue / BR yellow
  texture), `soot` (magenta), `untextured` (yellow vertex color), `missing`
  (unbound key -> blue white-fallback), `broken` (mapped invalid bytes ->
  green white-fallback), `trigger` with `despawn_on_exit: true` and a 0.75 s
  finite cyan decal overlapped by a static `collider`.
- **Exit** (`browser-decals-exit-project/`): camera plus `missing` (blue
  white-fallback) and `oversized` (mapped 4097x1 PNG rejected by the 4096 px
  limit -> green white-fallback); four trigger/collider pairs on the top row:
  - `hold-trigger` stays overlapped forever; 0.75 s fading cyan decal expires
    and remains present while suppressed.
  - `exit-textured-trigger` (`despawn_on_exit: true`, 10 s cyan texture) and
    `exit-untextured-trigger` (`despawn_on_exit: true`, 10 s yellow untextured)
    carry `game.switch.v1` actor switches that disable their collider's
    `game.group.v1` on Enter. Tick 2 therefore produces a real
    `TriggerPhase::Exit`, and `SceneDecals::remove_triggered` removes their
    runtime nodes.
  - `exit-keep-trigger` (`despawn_on_exit: false`, 10 s non-fading magenta
    texture) also exits on tick 2, but its decal remains visible.
- **Over-budget** (`browser-decals-over-budget-project/`): 65 decals mapped to
  65 distinct texture keys (`textures/tex-00.png`..`tex-64.png`) -> load fails
  on the 64-key count budget.
- **Byte-budget** (`browser-decals-byte-budget-project/`): two decals mapped
  to 4096x2048 solid PNGs (`big-a.png`, `big-b.png`, 44,739,244 mip-chain bytes
  each) -> first upload succeeds, cross-texture total exceeds 64 MiB -> load
  fails on the byte budget.
- **Walk** (`browser-decals-walk-project/`): `floor` is a static `BoxCollider`
  on collision layer 1/2, `player` is a `CharacterBody` on layer 2/5, and all
  triggers are on layer 4/2, so trigger queries include the walking actor but
  exclude the floor. `player` starts at `[-4, 0.4, 0]`; holding `KeyD` walks it
  along `+X` across three stations:
  - Station 1 (`x=-2.5`): blue untextured 0.5 s fading decal at `y=0.2` plus
    cyan textured 10 s decal at `y=0.9`, both `despawn_on_exit: true`. The
    player pauses inside, the blue decal expires/suppresses, and walking out
    removes both runtime nodes (including the suppressed one).
  - Station 2 (`x=0`, `y=0.5`): untextured yellow 10 s `despawn_on_exit: true`
    decal; removed when the player walks out.
  - Station 3 (`x=2.5`, `y=0.5`): textured magenta 10 s `despawn_on_exit: false`
    decal; remains visible after the player walks past the exit boundary.

## Browser E2E

Build the wasm package and run all four cases headless (no main-screen
window). The final evidence below was generated against `web/pkg` with
`voxy_web_bg.wasm` SHA-256
`1e85c7dff28e7a9482f6882a510b100e506ee41bc9923e75520e74cc91aef0b8` and
`voxy_web.js` SHA-256
`664985d4510474450a7d1866c234aa28cd1153b5fe99196d322da3c11f83db8a`:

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

`--cases basic,exit,limits,walk` (default all) selects cases. Evidence layout:
`evidence/decals/{chrome,edge}/report.json`, plus per-backend
`{webgpu,webgl}/` basic `initial.png`/`late.png`/`state.json`,
`{webgpu,webgl}/exit/enter.png`/`after.png`/`late.png`/`state.json`, and
`{webgpu,webgl}/limits/recovery-basic.png`/`recovery-exit.png`/`state.json`,
`{webgpu,webgl}/walk/enter.png`/`faded.png`/`after-exit.png`/
`untextured.png`/`keep.png`/`keep-exit.png`/`state.json`, with test/browser
logs next to each capture set.

Results (Chrome Canary `161.0.8219.4`, Edge `159.0.4402.55`; WebGPU and WebGL
captures are byte-identical per browser for every case):

- **Basic**: Chrome initial capture `97d381de…` and Edge `ef24b732…` match the
  prior evidence; burn quadrants, soot, untextured, missing and broken
  fallbacks all pass; trigger expiry changes 34,782 px (Chrome, bbox
  `[593,382 187x186]`) / 35,721 px (Edge, bbox `[589,389 189x189]`) only in
  the trigger region; the expired runtime node stays in `state.json` while
  suppressed; WebGPU/WebGL byte-identical.
- **Exit**: ticks `enter:1`, `after:2`, `late:62`; runtime decals
  `4 -> 2 -> 2` with IDs `runtime-decal-000000..3` (hold, exit-textured,
  exit-untextured, exit-keep). Enter colliders: hold active, three exit
  colliders inactive. Hold fade luma `170 -> 168`; late state retains the
  suppressed hold node and the live keep node. Capture hashes: Chrome enter
  `dc6ce64f…`, after `ff4dd15f…`, late `6b0decec…`; Edge enter `8c9d12d3…`,
  after `4f772f0a…`, late `023edb27…`. Enter->after changes 84,168 px (Chrome)
  / 86,870 px (Edge) with **0** changed pixels outside hold/exit regions;
  after->late changes 28,056 px / 29,070 px with **0** outside the hold region.
  `missing` stays blue and `oversized` stays green in all three captures.
- **Limits**: count-budget and byte-budget packages both fail with status
  `Could not open <file>. decal texture count/byte budget exceeded`; the page
  then recovers by loading `browser-decals.vpak` (1 runtime decal, full basic
  pixel checks) and `browser-decals-exit.vpak` (4 runtime decals, full exit
  pixel checks), with 248,598 px (Chrome) / 257,328 px (Edge) changed by the
  package replacement. This also exercises per-package `DecalGraphics`
  replacement/release after a failed load left no stale scene.
- **Walk**: `KeyD` movement drives a real `CharacterBody` through station 1
  (enter tick 12 at `x=-3.4`, pause; blue 0.5 s decal expires/suppresses by
  tick 57 while still inside; exit at tick 94 at `x=-1.55` removes both
  runtime nodes), station 2 (untextured yellow enters tick 107 at `x=-0.9` and
  exits cleanly), and station 3 (magenta enters tick 157 at `x=1.6`; player
  passes the exit boundary to `x=3.65` at tick 201, but the
  `despawn_on_exit: false` decal remains). Runtime IDs are
  `runtime-decal-000000/1` for station 1, `000002` for station 2 and `000003`
  for station 3. Enter/faded captures show blue 2,116 px and cyan 2,162 px;
  faded shows the blue decal gone while the cyan decal remains; after-exit
  shows both removed; untextured/keep show yellow/magenta 4,096 px regions.
  Changed pixels: enter->faded 7,260 (Chrome) / 7,626 (Edge) only in allowed
  regions; faded->after-exit 3,660 / 3,844; after-exit->untextured 7,056 /
  7,396; untextured->keep 14,112 / 14,706; keep->keep-exit **0** changed
  pixels on both browsers (keep and keep-exit captures are byte-identical).
  WebGPU/WebGL captures are byte-identical per browser.

## Editor/native hot reload and texture-cache tests

- Editor GPU cache test
  `cargo test --locked -p voxy_editor --lib editor_decal_texture_cache_loads_reloads_evicts_and_bounds -- --ignored`
  covers direct and manifest resolution, no-rehash/no-read unchanged frames,
  cached invalid/oversized/missing entries, changed-file and changed-manifest
  reloads, eviction when the referenced texture key changes, 64-key budget and
  cross-texture mip-chain byte-budget error.
- Native GPU offscreen test
  `cargo test --locked -p voxy_native_player --lib offscreen_textured_decals_and_fallbacks_render_pixels -- --ignored`
  covers decoded/uploaded textures, burn quadrant orientation,
  missing/invalid/oversized fallbacks, unchanged-frame no-rehash reuse,
  changed-file reload, runtime texture-key change eviction, a mapped-missing
  file appearing later (one stat change reloads it), mip-chain byte accounting
  and cross-texture budget error.
- Web host tests (`cargo test -p voxy_web --lib`) cover grouped mesh ordering,
  interleaved texture groups, mip-chain byte arithmetic and cross-texture
  budget rejection.

## Legacy slot and checkpoint compatibility

- `Slot.decals` is optional (`#[serde(default, skip_serializing_if)]`). Slots
  with the field preserve per-owner timers, paused/expired/cleared suppression,
  trigger-to-decal bindings, and runtime-trigger decal identities through the
  scene snapshot.
- A **legacy slot without `decals`** rebuilds `SceneDecals` from the scene
  descriptors: finite timers start fresh at full lifetime, prior
  expired/cleared suppression state is not restored, and trigger bindings are
  empty (so `despawn_on_exit` does not remove a restored runtime decal). This
  is the documented compatibility behavior; it is covered by:
  - native slot regression
    `native_slot_roundtrip_preserves_decal_timers_trigger_bindings_and_legacy_absence`
    (captures an expired/suppressed original, verifies the checkpoint preserves
    both suppressed entries and trigger exit still removes the suppressed
    runtime decal after restore, asserts post-exit restore does not resurrect
    it, and finally asserts fresh `2.0`/`1.0` timers and `remove_triggered == 0`
    after legacy restore);
  - editor Play regression
    `legacy_play_checkpoint_without_decals_rebuilds_descriptors` (fresh timers
    `2.0`/`1.0`, textures preserved, `remove_triggered == 0`);
  - editor Play `play_checkpoint_preserves_decal_timers_and_runtime_trigger_bindings`
    for runtime IDs, mid-fade timers, trigger despawn, suppression/expiry and
    descriptor-revival durability;
  - post-exit restore regressions proving despawn-on-exit does **not**
    resurrect the runtime decal node or its trigger binding:
    `native_slot_roundtrip_preserves_decal_timers_trigger_bindings_and_legacy_absence`
    (saves after `remove_triggered` and re-restores),
    `play_checkpoint_after_trigger_exit_despawn_does_not_resurrect_runtime_decal`,
    and portable-slot
    `portable_slot_after_trigger_exit_despawn_does_not_resurrect_runtime_decal`
    (walks enter/exit via trigger switch, restores post-exit slot and continues
    ticking without a resurrection);
  - gameplay `SceneDecalsCheckpoint` tests for roundtrip, suppression,
    trigger bindings, tamper/capacity/identity rejection and legacy absence.
- Browser sessions have no persistent slot format; web runtime state and
  expiry/exit behavior are covered by the E2E cases above.

## Residual gaps

- Browser live filesystem hot reload does not exist by design: the project
  player consumes immutable `.vpak` packages, so replacing a texture requires
  re-packaging/reloading the game (or opening another scene/package), which
  rebuilds `DecalGraphics` and releases the old table. Stat-based hot reload is
  covered for editor/native directory projects.
- The walking E2E drives an invisible `CharacterBody` (movement asserted from
  state translations; decal pixels are the visual evidence) through trigger
  volumes using `KeyD`; the round-24 deterministic `SceneSwitch` collider
  disable scenario remains as a separate exit case and both exercise the real
  `TriggerTracker` exit → `despawn_on_exit` path.
- Browser E2E covers oversized **dimension** fallback (4097 px) and invalid
  image bytes; a >16 MiB **source** fallback is covered by the shared read/limit
  and editor/native cache paths rather than a committed browser fixture.
- Web `DecalGraphics` does not rebuild per frame if a runtime decal's texture
  key changes (the web player exposes no runtime decal-authoring mutation);
  a new scene/package rebuilds the table. Editor/native rebuild on stat change.
- Browser budget E2E uses the real 64 MiB constant; editor/native GPU tests use
  a small test budget override with the same mip-chain arithmetic.
