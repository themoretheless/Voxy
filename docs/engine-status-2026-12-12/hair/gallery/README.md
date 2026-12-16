# Photoreal hairstyle gallery

Deterministic offscreen Metal/wgpu photoreal gallery of the hair preset library: 19 presets in 4 views (front, side, back, close-up) at 1920x1080, rendered at rest on the canonical `FemaleScene`/`FemaleDemo` groom with the shared physically based hair fibre BSDF (`hair_bsdf.wgsl` + `female_hair_material.wgsl`) and the native body material.

## Provenance

- Generated: 2026-12-16T21:34:16+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `152656204d27b96c6d61e0d5502c75ba2e03876f`; working tree at generation: dirty (101 `git status --porcelain` lines, status sha256 `b92d8f651170c934…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `c27b36f48bb7ae4bbe2462055fe8cc0c29f284956470fc331e666db4797678dd`.
- Build: `cargo build --locked -p voxy_app --example hair_gallery --release`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `c4a62b38f76df01a22885e60c7f22cf9396663b1ca05f88e13ea13ba6d3b7ece`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `0d2d1933a9b081f3c4761432a54c24cb2cb1a7906f877464774a0fc30ed79f55`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers `hair_generator.rs`, `hair_parameters.rs`, `female_hair.rs`, `hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`, `hair_gallery.rs`, `hair_gallery/sheet.rs` and `tools/render_hair_gallery.py`.
- Determinism: second full render compared 22 files: 13 byte-identical, 8 PNG files within GPU pixel tolerance (73 differing pixels across 25447680 pixels compared in those files, max channel delta 7/255; per-file stats in `provenance.json`), and 1 JSON file(s) within tolerance. Numeric metrics are identical after excluding per-file digests (`metrics_identical=True`). Thumbnails are byte-identical.

## Files

- `sheets/<preset>.png` — 1920x1080 per-preset 2x2 sheet: front, side, back and close-up, each an exact 2x2 box downscale (960x540) of the full-resolution 1920x1080 render. All metrics are computed on the full-resolution frames; use `--layout split` to store the full-resolution frames as separate PNGs.
- `contact-sheet.png` — deterministic contact sheet (rows = presets, columns = views).
- `metrics.json` — raw per-view metrics, file blake3 digests, adapter/target metadata.
- `thumbnails.json` — compact 32x18 RGB thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.

## Method

- Each view renders the groom three times against the same flat studio background `RGB(93, 97, 105)`: one discarded warm-up combined body+hair pass, the captured normal body+hair pass, and a hair-only pass (body partition hidden).
- A pixel is hair when it differs from the background corner by more than 8 in any channel (`hair_only` pass). All silhouette, coverage, luminance and highlight statistics use that exact mask on the normal pass.
- Luminance is linear relative luminance (`0.2126 R + 0.7152 G + 0.0722 B` after sRGB-to-linear) over hair-masked pixels; `highlight >= 0.5` and `>= 0.8` are linear luminance thresholds; `clipped` means any channel >= 254.
- Silhouette bbox is in pixels over the hair mask; `density = hair_pixels / bbox_area`; `frame_margin` is the minimum distance to any frame edge. View cameras are fixed: front/side/back frame head-to-hips (upper-body framing, `34°` vertical FOV; very long styles can reach the lower frame edge), close-up frames head and shoulders (`32°`).
- Mask visibility caveat: the hair-only pass hides the body, so the mask also contains hair geometry that is occluded by the head/torso in the normal pass. For those pixels the luminance/highlight sample comes from the normal pass (body/skin colour there). Coverage, silhouette and density therefore describe hair geometry visible without body occlusion, not final on-screen hair pixels; comparisons across presets remain consistent because every preset uses the same two passes.
- Distinctness compares 32x18 RGB thumbnails (60x60 box averages of each 1920x1080 frame) across all four views by mean absolute channel difference (0..255).
- Stored evidence layout: `sheet` (render target 1920x1080, 4x MSAA).
- Reproducibility: each view discards one warm-up combined body+hair pass before capture (the first combined draw after a Metal pipeline/geometry upload can differ in a few pixels). Mesh (vertex+index) and parameter blake3 digests plus numeric metrics are deterministic; a second full render is compared pixel-by-pixel and reported above.

## Validation

**PASS** — all presets rendered, every view file exists and is hashed, no empty, edge-clipped or frame-wide silhouette failures (informational bottom-edge length flags are listed per style and are not failures), no highlight clipping above 5.0%, all distinctness thresholds met, and preset parameters match `hair-controls.json`.

Thresholds: min all-pair thumbnail diff `0.35`, min distinct-style pair `0.35`, min same-style pigment-variant pair `0.8`; max clipped fraction `0.05`; min mean luminance `0.006`; min coverage `0.004`.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.1122 | 0.0959 | 0.1056 | 0.3327 | 0.1651 | 0.4252 | 0.0001 | 0.00001 |
| `bob` | Каре | `bob` | 0.21 | 0.0575 | 0.0537 | 0.0518 | 0.2482 | 0.1587 | 0.4113 | 0.0012 | 0.00003 |
| `braid` | Коса | `braid` | 0.55 | 0.0405 | 0.0370 | 0.0393 | 0.1514 | 0.2250 | 0.4419 | 0.0012 | 0.00002 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0211 | 0.0212 | 0.0165 | 0.0916 | 0.1383 | 0.4346 | 0.0000 | 0.00000 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.0628 | 0.0613 | 0.0526 | 0.2788 | 0.0991 | 0.3816 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0676 | 0.0347 | 0.0655 | 0.2507 | 0.2304 | 0.4365 | 0.0012 | 0.00003 |
| `curly` | Кудри | `curly` | 0.34 | 0.0723 | 0.0730 | 0.0637 | 0.3251 | 0.1194 | 0.4018 | 0.0000 | 0.00000 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.1336 | 0.1035 | 0.1229 | 0.2855 | 0.1464 | 0.4312 | 0.0004 | 0.00001 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0404 | 0.0383 | 0.0427 | 0.1388 | 0.2491 | 0.4422 | 0.0011 | 0.00002 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0675 | 0.0347 | 0.0655 | 0.2506 | 0.2160 | 0.4365 | 0.0012 | 0.00003 |
| `lob` | Лоб | `lob` | 0.33 | 0.0805 | 0.0739 | 0.0749 | 0.2948 | 0.1524 | 0.4320 | 0.0005 | 0.00001 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0326 | 0.0287 | 0.0286 | 0.1274 | 0.2012 | 0.4448 | 0.0014 | 0.00004 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0414 | 0.0384 | 0.0357 | 0.1730 | 0.1616 | 0.4295 | 0.0013 | 0.00002 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0675 | 0.0347 | 0.0655 | 0.2506 | 0.2877 | 0.4515 | 0.0019 | 0.00003 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.0923 | 0.0597 | 0.0934 | 0.2546 | 0.2406 | 0.4106 | 0.0011 | 0.00003 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0611 | 0.0332 | 0.0619 | 0.2190 | 0.2547 | 0.4378 | 0.0012 | 0.00003 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.1363 | 0.0968 | 0.1222 | 0.2623 | 0.1509 | 0.4349 | 0.0008 | 0.00002 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.1010 | 0.0851 | 0.0940 | 0.2943 | 0.1380 | 0.3939 | 0.0005 | 0.00001 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0591 | 0.0443 | 0.0596 | 0.1930 | 0.1660 | 0.4367 | 0.0004 | 0.00000 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Frame margin min px | Flags |
|---|---|---|---:|---|---:|---:|---|
| `beach-waves` | `740,142,1183,883` | 444 x 742 | 0.7064 | 440 x 738 | 0.6742 | 142 | — |
| `bob` | `783,149,1138,589` | 356 x 441 | 0.7589 | 354 x 416 | 0.7294 | 149 | — |
| `braid` | `791,145,1133,764` | 343 x 620 | 0.3945 | 330 x 644 | 0.3831 | 145 | — |
| `braided-crown` | `794,145,1133,339` | 340 x 195 | 0.6607 | 314 x 182 | 0.5986 | 145 | — |
| `coily-afro` | `716,96,1204,469` | 489 x 374 | 0.7125 | 453 x 346 | 0.6957 | 96 | — |
| `copper-red` | `783,166,1189,758` | 407 x 593 | 0.5804 | 410 x 549 | 0.6034 | 166 | — |
| `curly` | `760,133,1166,612` | 407 x 480 | 0.7675 | 385 x 478 | 0.7180 | 133 | — |
| `half-up` | `748,131,1176,1055` | 429 x 925 | 0.6982 | 387 x 935 | 0.7042 | 0 | length_at_frame_bottom:back |
| `high-ponytail` | `797,135,1123,842` | 327 x 708 | 0.3621 | 304 x 745 | 0.3913 | 135 | — |
| `jet-black` | `783,166,1189,758` | 407 x 593 | 0.5802 | 410 x 549 | 0.6031 | 166 | — |
| `lob` | `771,146,1147,754` | 377 x 609 | 0.7272 | 406 x 589 | 0.6495 | 146 | — |
| `low-bun` | `791,140,1125,476` | 335 x 337 | 0.5982 | 335 x 313 | 0.5655 | 140 | — |
| `pixie` | `748,131,1173,435` | 426 x 305 | 0.6600 | 405 x 301 | 0.6064 | 131 | — |
| `platinum-blonde` | `783,166,1189,758` | 407 x 593 | 0.5797 | 410 x 549 | 0.6033 | 166 | — |
| `side-swept-bangs` | `764,149,1156,896` | 393 x 748 | 0.6514 | 374 x 743 | 0.6972 | 149 | — |
| `silver-gray` | `783,166,1189,758` | 407 x 593 | 0.5251 | 408 x 548 | 0.5745 | 166 | — |
| `sleek-long` | `753,165,1165,1079` | 413 x 915 | 0.7478 | 360 x 906 | 0.7770 | 0 | length_at_frame_bottom:back, length_at_frame_bottom:front, length_at_frame_bottom:side |
| `soft-waves` | `755,152,1180,894` | 426 x 743 | 0.6616 | 403 x 709 | 0.6822 | 152 | — |
| `twin-tails` | `743,141,1166,838` | 424 x 698 | 0.4138 | 446 x 713 | 0.3889 | 141 | — |

## Distinctness

- Unique `style` archetypes: 16; presets: 19; pairs: 171.
- Closest pair overall: `braid` vs `low-bun` — mean abs thumbnail diff 0.4142 (max 50.0).
- Closest distinct-style pair: `braid` (`braid`) vs `low-bun` (`low-bun`) — mean abs diff 0.4142.
- Closest same-style variant pair: `platinum-blonde` vs `silver-gray` — mean abs diff 1.0227.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `braid` / `low-bun` | no | 0.4142 | 50.0 |
| `braided-crown` / `low-bun` | no | 0.9533 | 79.0 |
| `platinum-blonde` / `silver-gray` | yes | 1.0227 | 36.0 |
| `braid` / `braided-crown` | no | 1.0593 | 91.0 |
| `high-ponytail` / `low-bun` | no | 1.0942 | 71.0 |
| `braided-crown` / `high-ponytail` | no | 1.0975 | 57.0 |
| `braid` / `high-ponytail` | no | 1.1262 | 68.0 |
| `braided-crown` / `pixie` | no | 1.2036 | 73.0 |

## Parameter audit

- Checked 19 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The contact sheet and per-preset 2x2 sheets are the checked-in visual evidence (full-resolution 1920x1080 frames are rendered and measured; stored views are exact 2x2 downscales, and `--layout split` writes the full-resolution frames instead). Styles differ in length, silhouette, wave/curl texture and pigment.
- Back views: the pre-freeze centre-back bald gap was fixed by task-177 (centre-back root routing); free styles (`sleek-long`, `soft-waves`, `beach-waves`, `lob`, `side-swept-bangs`, `half-up`, `bob`, `curly`, `coily-afro`, `pixie`) are reviewed closed at the back. `high-ponytail` is a gathered crown tie with a tail and `braided-crown` reads as a thick braided crown band/cap rather than a fine multi-strand plait — both are truthful limitations of the current generator.
- Visual review notes (contact sheet + all 19 sheets reviewed): `soft-waves` close-up (and partly the front view) has front strands framing and partially covering the face / one eye; `curly`, `bob` and `low-bun` close-ups show a few loose strands over the forehead or cheek; `sleek-long` front shows the intended centre part near the crown; long styles (`sleek-long`, `half-up`) reach the lower frame edge as flagged. No exploded, detached or obviously body-penetrating hair is visible in the reviewed frames. This is a human visual review, not an automated penetration detector.
- Hair dynamics are not simulated in the gallery: presets are rendered at rest after the generator's initial contact resolution (the same groom state the live preview starts from). Settling, collisions, admission and representative-preset groom tests are `#[ignore]`d behind the `slow-tests` feature: `cargo test --locked -p voxy_demos --lib --features slow-tests hair -- --ignored`; the default `--lib hair` run covers the fast generator/parameter/BSDF tests.
- The fixed front/side/back cameras frame head-to-hips (upper-body framing), not the full body: very long styles may extend toward the lower frame edge; `length_at_frame_bottom` flags that explicitly and is informational, not a failure. The close-up is a detail crop: hair may run out of its frame by design, so frame/silhouette flags are only evaluated on front/side/back; close-up still contributes coverage, luminance, highlight and distinctness metrics.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.
- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism`.
