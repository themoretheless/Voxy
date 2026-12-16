# Photoreal hairstyle gallery

Deterministic offscreen Metal/wgpu photoreal gallery of the hair preset library: 38 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, dynamics `motion`, framing `auto`. Rest views capture the canonical groom; multi-phase motion: the real `FemaleDemo` is advanced for 1.0 s from clip time 1.8 s, capturing 4 phases under gravity, built-in air, head turn and arm/shoulder gesture. Hair is rendered with the shared physically based fibre BSDF composed for each preset's `HairSurfaceMaterial` (`hair_bsdf.wgsl` constants injected into `female_hair_material.wgsl`: roughness, cuticle, AO/exposure, colour variation) and the native body material.

## Provenance

- Generated: 2026-12-17T03:05:01+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `7636fcd2eddfafb9430d20d679d00b3610c88d91`; working tree at generation: dirty (508 `git status --porcelain` lines, status sha256 `2ae17383f245e4a8…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `02f77fd4da92d3b61af2d3bbb53d6a2a325ce749543a74d15983cebce1f60b92`.
- Build: `cargo build --locked --release -p voxy_app --example hair_gallery`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --mode both --dynamics-mode motion --motion-start 1.8 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `8d9c14e9c1e6fab53d9fcc0cc44fa22e966281f70e7f5ab550819ecef014b7e3`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `3a5b470e683f78264ce7c6973a5bcd7d384dbc5738d67c8de4c0f8530ef0fc5a`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, `hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, `female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU resident fibres (`fiber_surface.rs`/`.wgsl`), `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`, `motion.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / `hair_gallery_compare.py`, and the parallel generation harness `render_hair_gallery_sharded.py`.
- Motion: start 1.80 s, duration 1.00 s, 120 ticks x 0.00833 s; phases: +0.2s (t=2.00 s, tick 24), +0.5s (t=2.30 s, tick 60), +0.8s (t=2.60 s, tick 96), +1.0s (t=2.80 s, tick 120); gravity 9.81 m/s²; air: built-in sinusoidal air drag [0.05*sin(1.7t), 0, 0.02*sin(2.3t)] m/s (gentle; no separate gust API); motion: relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0). CPU motion simulation total 1549.7 s (per-style timings in `provenance.json`, never in deterministic metrics).
- Determinism: second render of a 6-preset determinism sample (`bob`, `curly`, `long-layers`, `braid`, `high-ponytail`, `french-braid`) compared 14 files (per-preset rest sheets, motion strips, metrics and thumbnails; global contact sheets/summary are compositions and were not re-rendered in the sample run): 6 files byte-identical, 7 PNG files within GPU pixel tolerance (5113 differing pixels across 4446648 pixels compared in those files, max channel delta 2/255; per-file stats in `provenance.json`), and no JSON file differs beyond tolerance. Numeric metrics are within tolerance (35 numeric field(s) differ, max delta 0.0036; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are byte-identical. Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; compact motion strips (240x135 body+hair downscales) allow up to 2% differing pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block averages by 1-2 levels; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; stability/continuity/guide values and geometry/parameter/file digests must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can jitter in thread reduction order over a 1 s concurrent run, which shifts a few body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). The residual is Metal/thread jitter on edge pixels between processes; tolerated deltas are listed in `provenance.json`.
- Parallel generation: evidence was rendered by `tools/render_hair_gallery_sharded.py` (sha256 `acf8e11a667176ac1889af55bff1347b7f89eedb32205aaa6757c936d931e4c6`) in 4 contiguous preset shards plus a concurrent determinism sample (`bob, curly, long-layers, braid, high-ponytail, french-braid`), then merged in preset order (metrics/thumbnails/sheets/strips copied, contact sheets stacked row-wise, provenance merged) and validated via the tool's `--skip-render` path. Command: `python3 tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid`. Per-preset outputs, contact rows and metrics are identical to a single run; the one-shot command below reproduces the same outputs.

## Files

- `sheets/<preset>.png` — 1280x720 per-preset rest 2x2 sheet (front, side, back, close-up; 640x360 per view, exact box downscale of the full-resolution 1920x1080 render). Sheets are compact for the 38-preset 30–40 MB budget; all metrics are computed on the full-resolution frames and `--layout split` stores full-resolution rest frames; `--rest-sheet-width 1920` restores 960x540-per-view sheets.
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `motion/contact-sheet.png` — deterministic motion contact sheet: rows = presets, columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at 480x270 (240x135 per view).
- `motion/strips/<preset>.png` — compact per-preset motion strip: rows = views (front/side/back/close-up), columns = phases, 240x135 cells (1038x566). Full-resolution phase frames are rendered and measured but not stored individually to keep the evidence compact.
- `metrics.json` — per-view rest + dynamics/motion metrics, shared camera/framing data, per-phase stability, continuity and file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 7.9 MiB (8.3 MB), metrics/thumbnails/summary/provenance 3.4 MiB (3.6 MB), motion/contact-sheet.png 7.3 MiB (7.6 MB), motion/strips/ 6.2 MiB (6.5 MB), sheets/ 10.1 MiB (10.6 MB); total 34.9 MiB (36.6 MB). Contact sheets dominate (two 38-row 1920-wide sheets: rest and motion); per-preset rest sheets are compact 1280x720 (640x360/view) and motion strips are small (1038x566).

## Method

- Each view renders the groom three times against the same flat studio background `RGB(93, 97, 105)`: one discarded warm-up combined body+hair pass, the captured normal body+hair pass, and a hair-only pass (body partition hidden).
- A pixel is hair when it differs from the background corner by more than 8 in any channel (`hair_only` pass). All silhouette, coverage, luminance and highlight statistics use that exact mask on the normal pass.
- Luminance is linear relative luminance (`0.2126 R + 0.7152 G + 0.0722 B` after sRGB-to-linear) over hair-masked pixels; `highlight >= 0.5` and `>= 0.8` are linear luminance thresholds; `clipped` means any channel >= 254.
- Auto-framing: each preset/view gets one camera fitted analytically to the **union** of rest and all captured dynamic guide-node bounds (settle and/or every motion phase; plus a conservative head/shoulder box `x +-0.24, y 0.46..0.88, z -0.15..0.16` for front/side/back, or the head box + near-head hair for the close-up) with a 12% margin. The identical camera plan is used for the rest render, every settle/motion capture, both contact sheets and the motion-delta tables (validated: rest `cameras` must equal dynamics/motion `cameras`); `--mode rest` fits rest guides only. Front/side/back use `34°` vertical FOV and never clip long styles. Fill is checked two ways: (a) the primary check projects the head/shoulder box through the recorded camera and requires all corners inside the frame (max |NDC| <= 0.99) and the box to fill >= 0.4 of frame height; (b) the hair-only bbox height fraction is only a weak proxy that rejects genuinely tiny/empty frames (>= 0.2, <= 0.99) — short updos such as `braided-crown`/`space-buns` can have a small hair-only bbox while the head/shoulder box fills the frame. Cameras are per style, so raw coverage/bbox pixels are not comparable across styles; rest and every dynamics/motion phase share identical cameras and are directly comparable within a style.
- Silhouette bbox is in pixels over the hair mask; `density = hair_pixels / bbox_area`; `frame_margin` is the minimum distance to any frame edge (front/side/back only; the close-up is a detail crop and is exempt from frame-margin/fill checks).
- Motion: each preset's frozen groom is advanced with the real `FemaleDemo::advance` for 120 ticks x 0.00833 s = 1.00 s from relaxed-clip time 1.80 s, capturing 4 phases (full-resolution front/side/back/close-up each). The solver receives gravity, the built-in gentle sinusoidal air drag and the relaxed rig clip's motion: over 1.8..2.8 s the head yaws from ~+0.0476 rad (~+2.7°) to ~+0.0104 rad (~+0.6°), a ~2.1° turn toward centre; the right arm raises to its hold, and spine/chest sway plus shoulder/upper-arm gesture move the upper body; the rest groom is canonical t=0 (head yaw 0). There is no separate wind-gust or head-nod API in `FemaleDemo`: the built-in air is a gentle oscillation (max 0.05 m/s x, 0.02 m/s z), not a gust, and the motion is the relaxed idle clip, not a walk/jump. Cameras are fitted to the union of rest and all phase guide bounds and shared with the rest capture.
- Stability over time is measured per phase against the canonical rest groom: root/tip/node displacement, guide arc length ratio, max radius from head center, min height and lateral extent, finiteness and admission. `exploded`/fatal flags (root drift > 6 cm, node motion > 75 cm, stretch ratio outside 0.5–1.6, radius > 1.05 m, y < -0.35 m, |x| > 0.95 m or |z| > 1 m, non-finite, not admitted) fail validation; `large_motion` (> 45 cm, e.g. long tied tails) is informational. Continuity between consecutive phases reports mean/max node displacement; `decay_ratio = last_interval / first_interval`, and state is `settling` (last <= 1.05x first), `stagnant` (last mean < 0.5 mm), `active_motion` otherwise, or `unstable` when any fatal flag fired. These are heuristics around the solver's own contact admission, not a body-surface intersection query. Visual review of the motion contact sheet / strips complements them; 1 s is not a long walk or wind-tunnel test.
- Hair material: each preset's `roughness`, `cuticle`, `ao_strength` (vertex alpha exposure/AO) and the `Свет и цвет` controls (`tip_*_delta`, `highlight_strength`/`highlight_frequency`, `lowlight_strength`, `color_variation`) are composed into the BSDF constants (or `color.rgb`/`color.a` on the CPU groom path) and the hair pipeline is recompiled per preset, so those controls are live in this evidence. AO alpha spans 0.15–1.0 (roots/inner/back layers darker, flyaways ~1.0); `roughness` maps to longitudinal/azimuthal lobe widths, dual scattering and energy compensation; `cuticle` to tilt, R/TRT gains, glint and cuticle absorption.
- Mask visibility caveat: the hair-only pass hides the body, so the mask also contains hair geometry that is occluded by the head/torso in the normal pass. For those pixels the luminance/highlight sample comes from the normal pass (body/skin colour there). Coverage, silhouette and density therefore describe hair geometry visible without body occlusion, not final on-screen hair pixels; comparisons across presets remain consistent because every preset uses the same two passes.
- Distinctness compares 32x18 RGB rest thumbnails (60x60 box averages of each 1920x1080 frame) across all four views by mean absolute channel difference (0..255).
- Stored evidence layout: `sheet` (render target 1920x1080, 4x MSAA).
- Reproducibility: each view discards one warm-up combined body+hair pass before capture (the first combined draw after a Metal pipeline/geometry upload can differ in a few pixels). Mesh (vertex+index) and parameter blake3 digests plus numeric metrics are deterministic; a second render is compared pixel-by-pixel and reported above.

## Validation

**PASS** — all presets rendered, every rest file exists and is hashed; no empty, edge-clipped or frame-wide silhouette failures; no highlight clipping above 5.0%; all distinctness thresholds met; preset parameters match `hair-controls.json`; auto-framing checks passed for every rest/dynamics/motion front/side/back view (margin >= 16 px, head/shoulder box inside frame and fill >= 0.4, weak hair-only height proxy 0.2–0.99); rest and dynamics/motion captures share identical cameras for every view; motion: all presets admitted, every phase finite/within stability bounds with no fatal flags, valid continuity states, motion contact sheet and strips present.

Thresholds: min all-pair thumbnail diff `0.35`, min distinct-style pair `0.35`, min same-style pigment-variant pair `0.8`; max clipped fraction `0.05`; min mean luminance `0.006`; min coverage `0.004`; auto-framing margin >= `16` px, head/shoulder box fill >= `0.4` (inside frame), weak hair-only height proxy `0.2`–`0.99`.
Measured minimums: all pairs `dutch-braid`/`french-braid` 0.4193, distinct styles `dutch-braid`/`french-braid` 0.4193, same-style variants `platinum-blonde`/`silver-gray` 0.852. Thresholds sit just below these measured minimums: margins all-pair +0.0693, distinct-style +0.0693, variant +0.0520. The floors are `0.35/0.35/0.8` (the same as round-28): with the 38-preset round-30 library the closest pair is `dutch-braid`/`french-braid` (crown gather + 3-strand back braid tails, ~0.419) and the closest pigment variants are `platinum-blonde`/`silver-gray` (~0.852), so no floor had to be lowered; margins are reported here. If the closest pairs diverge, raise the floors; any near-duplicate preset still fails validation.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.1098 | 0.0881 | 0.0900 | 0.1383 | 0.0937 | 0.3568 | 0.0007 | 0.00000 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.1073 | 0.0818 | 0.1018 | 0.2291 | 0.1567 | 0.4241 | 0.0001 | 0.00001 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.1022 | 0.0684 | 0.0976 | 0.2251 | 0.2044 | 0.4148 | 0.0007 | 0.00002 |
| `bob-with-bangs` | Каре с чёлкой | `bob` | 0.22 | 0.1150 | 0.0841 | 0.1100 | 0.1538 | 0.1599 | 0.4306 | 0.0011 | 0.00002 |
| `bob` | Каре | `bob` | 0.21 | 0.1174 | 0.0947 | 0.1063 | 0.1601 | 0.1547 | 0.4159 | 0.0010 | 0.00002 |
| `braid` | Коса | `braid` | 0.52 | 0.0694 | 0.0552 | 0.0733 | 0.0960 | 0.2132 | 0.4375 | 0.0008 | 0.00002 |
| `braided-bun` | Коса-пучок | `braided-bun` | 0.46 | 0.0418 | 0.0432 | 0.0440 | 0.0585 | 0.1503 | 0.4456 | 0.0000 | 0.00000 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0503 | 0.0410 | 0.0386 | 0.0632 | 0.1299 | 0.4309 | 0.0000 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.1092 | 0.0733 | 0.1001 | 0.1943 | 0.1647 | 0.4323 | 0.0006 | 0.00001 |
| `chignon` | Шиньон | `chignon` | 0.48 | 0.0705 | 0.0540 | 0.0673 | 0.0866 | 0.1898 | 0.4419 | 0.0009 | 0.00002 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1268 | 0.1049 | 0.1076 | 0.1636 | 0.0864 | 0.3131 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0861 | 0.0385 | 0.0850 | 0.1615 | 0.2253 | 0.4335 | 0.0010 | 0.00002 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1406 | 0.1113 | 0.1283 | 0.1908 | 0.1463 | 0.4057 | 0.0009 | 0.00002 |
| `curly-pixie` | Кудрявый пикси | `curly` | 0.14 | 0.0800 | 0.0655 | 0.0693 | 0.1029 | 0.1456 | 0.4145 | 0.0011 | 0.00001 |
| `curly` | Кудри | `curly` | 0.34 | 0.1472 | 0.1270 | 0.1312 | 0.2015 | 0.1081 | 0.3939 | 0.0000 | 0.00000 |
| `dutch-braid` | Голландская коса | `dutch-braid` | 0.38 | 0.0593 | 0.0482 | 0.0590 | 0.0750 | 0.1973 | 0.4430 | 0.0010 | 0.00002 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0559 | 0.0456 | 0.0563 | 0.0923 | 0.2208 | 0.4378 | 0.0010 | 0.00001 |
| `french-braid` | Французская коса | `french-braid` | 0.42 | 0.0576 | 0.0486 | 0.0592 | 0.0777 | 0.2008 | 0.4433 | 0.0010 | 0.00002 |
| `half-up-bun` | Полусобранный пучок | `half-up-bun` | 0.52 | 0.1236 | 0.0859 | 0.1186 | 0.2151 | 0.1402 | 0.4255 | 0.0002 | 0.00001 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.1125 | 0.0777 | 0.1058 | 0.2010 | 0.1427 | 0.4281 | 0.0002 | 0.00001 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0525 | 0.0427 | 0.0480 | 0.0895 | 0.2331 | 0.4360 | 0.0008 | 0.00003 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0861 | 0.0385 | 0.0850 | 0.1615 | 0.2124 | 0.4335 | 0.0010 | 0.00002 |
| `lob` | Лоб | `lob` | 0.33 | 0.1411 | 0.1105 | 0.1333 | 0.2070 | 0.1412 | 0.4295 | 0.0004 | 0.00001 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0889 | 0.0431 | 0.0945 | 0.1683 | 0.2661 | 0.4309 | 0.0000 | 0.00000 |
| `long-layers` | Длинные каскадные пряди | `long-layered` | 0.60 | 0.1047 | 0.0747 | 0.0949 | 0.2076 | 0.1165 | 0.3948 | 0.0001 | 0.00001 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0619 | 0.0478 | 0.0574 | 0.0773 | 0.1920 | 0.4422 | 0.0012 | 0.00002 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0820 | 0.0661 | 0.0725 | 0.1030 | 0.1505 | 0.4201 | 0.0012 | 0.00002 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0857 | 0.0384 | 0.0847 | 0.1611 | 0.2706 | 0.4464 | 0.0021 | 0.00002 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.1156 | 0.0762 | 0.1084 | 0.1908 | 0.1817 | 0.4346 | 0.0007 | 0.00001 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.1249 | 0.0856 | 0.1214 | 0.2028 | 0.2121 | 0.4144 | 0.0008 | 0.00001 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.1091 | 0.0619 | 0.1122 | 0.1767 | 0.2386 | 0.4137 | 0.0009 | 0.00002 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0795 | 0.0374 | 0.0816 | 0.1469 | 0.2536 | 0.4349 | 0.0007 | 0.00001 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.1021 | 0.0642 | 0.0952 | 0.1875 | 0.1454 | 0.4323 | 0.0006 | 0.00001 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.1152 | 0.0741 | 0.1114 | 0.2021 | 0.2039 | 0.4148 | 0.0008 | 0.00001 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0671 | 0.0430 | 0.0443 | 0.0887 | 0.1224 | 0.4378 | 0.0000 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.1167 | 0.0754 | 0.1130 | 0.2054 | 0.2254 | 0.4148 | 0.0008 | 0.00002 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0788 | 0.0496 | 0.0808 | 0.1279 | 0.1586 | 0.4338 | 0.0003 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.1157 | 0.0936 | 0.1039 | 0.1592 | 0.1606 | 0.4148 | 0.0010 | 0.00002 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |
|---|---|---|---:|---|---:|---:|---:|---|
| `afro-puff` | `604,88,1307,577` | 704 x 490 | 0.6602 | 642 x 448 | 0.6487 | 88 | 0.454 | — |
| `auburn-highlights` | `742,131,1185,843` | 444 x 713 | 0.7026 | 438 x 724 | 0.6656 | 131 | 0.660 | — |
| `beach-waves` | `749,129,1176,836` | 428 x 708 | 0.6992 | 427 x 703 | 0.6742 | 129 | 0.656 | — |
| `bob-with-bangs` | `708,168,1206,823` | 499 x 656 | 0.7286 | 525 x 630 | 0.6894 | 168 | 0.607 | — |
| `bob` | `709,171,1214,826` | 506 x 656 | 0.7337 | 496 x 628 | 0.7079 | 171 | 0.607 | — |
| `braid` | `730,182,1180,858` | 451 x 677 | 0.4715 | 430 x 750 | 0.4711 | 146 | 0.627 | — |
| `braided-bun` | `735,161,1206,489` | 472 x 329 | 0.5582 | 431 x 389 | 0.5436 | 96 | 0.305 | — |
| `braided-crown` | `688,164,1249,512` | 562 x 349 | 0.5319 | 499 x 319 | 0.5033 | 164 | 0.323 | — |
| `brown-to-blonde-ombre` | `765,141,1154,961` | 390 x 821 | 0.7074 | 340 x 837 | 0.7297 | 88 | 0.760 | — |
| `chignon` | `710,174,1205,647` | 496 x 474 | 0.6218 | 465 x 480 | 0.6252 | 174 | 0.439 | — |
| `coily-afro` | `602,100,1310,626` | 709 x 527 | 0.7037 | 643 x 505 | 0.6871 | 100 | 0.488 | — |
| `copper-red` | `760,169,1221,843` | 462 x 675 | 0.5723 | 469 x 626 | 0.6003 | 169 | 0.625 | — |
| `curly-fringe` | `671,156,1258,862` | 588 x 707 | 0.7015 | 543 x 674 | 0.7272 | 156 | 0.655 | — |
| `curly-pixie` | `675,158,1254,596` | 580 x 439 | 0.6512 | 526 x 423 | 0.6457 | 158 | 0.406 | — |
| `curly` | `669,153,1260,854` | 592 x 702 | 0.7343 | 559 x 701 | 0.6943 | 153 | 0.650 | — |
| `dutch-braid` | `691,176,1204,698` | 514 x 523 | 0.4573 | 472 x 545 | 0.4759 | 176 | 0.484 | — |
| `fishtail-braid` | `762,150,1150,878` | 389 x 729 | 0.4087 | 369 x 788 | 0.4016 | 122 | 0.675 | — |
| `french-braid` | `723,179,1221,726` | 499 x 548 | 0.4366 | 471 x 563 | 0.4629 | 179 | 0.507 | — |
| `half-up-bun` | `741,83,1174,964` | 434 x 882 | 0.6693 | 382 x 922 | 0.6985 | 74 | 0.817 | — |
| `half-up` | `766,116,1158,956` | 393 x 841 | 0.7058 | 357 x 881 | 0.6973 | 84 | 0.779 | — |
| `high-ponytail` | `882,137,1255,906` | 374 x 770 | 0.3781 | 323 x 756 | 0.4078 | 137 | 0.713 | — |
| `jet-black` | `760,169,1221,843` | 462 x 675 | 0.5722 | 469 x 626 | 0.6001 | 169 | 0.625 | — |
| `lob` | `715,164,1212,981` | 498 x 818 | 0.7183 | 548 x 791 | 0.6376 | 98 | 0.757 | — |
| `long-curtain-bangs` | `802,129,1108,952` | 307 x 824 | 0.7288 | 340 x 843 | 0.6836 | 90 | 0.763 | — |
| `long-layers` | `778,117,1145,958` | 368 x 842 | 0.7004 | 335 x 850 | 0.6910 | 96 | 0.780 | — |
| `low-bun` | `722,165,1192,619` | 471 x 455 | 0.5985 | 442 x 450 | 0.5981 | 165 | 0.421 | — |
| `pixie` | `653,150,1267,585` | 615 x 436 | 0.6342 | 577 x 426 | 0.6115 | 150 | 0.404 | — |
| `platinum-blonde` | `760,169,1220,842` | 461 x 674 | 0.5719 | 469 x 626 | 0.5981 | 169 | 0.624 | — |
| `platinum-roots` | `759,153,1168,955` | 410 x 803 | 0.7278 | 370 x 818 | 0.7426 | 95 | 0.744 | — |
| `salt-and-pepper` | `720,147,1197,955` | 478 x 809 | 0.6698 | 547 x 763 | 0.6030 | 124 | 0.749 | — |
| `side-swept-bangs` | `744,147,1176,964` | 433 x 818 | 0.6389 | 413 x 815 | 0.6914 | 93 | 0.757 | — |
| `silver-gray` | `760,170,1220,842` | 461 x 673 | 0.5315 | 469 x 625 | 0.5771 | 170 | 0.623 | — |
| `sleek-long` | `785,140,1133,966` | 349 x 827 | 0.7336 | 308 x 841 | 0.7623 | 91 | 0.766 | — |
| `soft-waves` | `728,145,1183,948` | 456 x 804 | 0.6515 | 450 x 766 | 0.6704 | 131 | 0.744 | — |
| `space-buns` | `661,98,1275,499` | 615 x 402 | 0.5630 | 494 x 309 | 0.6016 | 98 | 0.372 | — |
| `sun-kissed-balayage` | `723,143,1200,943` | 478 x 801 | 0.6318 | 436 x 770 | 0.6978 | 136 | 0.742 | — |
| `twin-tails` | `706,143,1203,927` | 498 x 785 | 0.4179 | 528 x 811 | 0.3914 | 95 | 0.727 | — |
| `wavy-bob` | `686,176,1236,781` | 551 x 606 | 0.7186 | 490 x 584 | 0.7526 | 176 | 0.561 | — |

## Motion and stability over time

| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|---|---|
| `afro-puff` | 4 | 0.0038–0.0061 / 0.0117 | 0.0372–0.0546 / 0.0781 | 0.0226–0.0301 / 0.0803 | 0.997–1.001 | 0.154 | 0.644 | settling | 0.0104->0.0031 (0.30) | — | 34350 / 286.2 |
| `auburn-highlights` | 4 | 0.0037–0.0059 / 0.0108 | 0.0786–0.0996 / 0.1482 | 0.0439–0.0537 / 0.1482 | 0.999–1.001 | 0.499 | 0.247 | settling | 0.0119->0.0057 (0.48) | — | 37280 / 310.7 |
| `beach-waves` | 4 | 0.0037–0.0059 / 0.0117 | 0.0567–0.0705 / 0.1565 | 0.0311–0.0384 / 0.1565 | 0.999–1.001 | 0.514 | 0.220 | settling | 0.0081->0.0042 (0.52) | — | 33557 / 279.6 |
| `bob-with-bangs` | 4 | 0.0037–0.0060 / 0.0117 | 0.0149–0.0196 / 0.1089 | 0.0104–0.0128 / 0.1089 | 0.999–1.000 | 0.252 | 0.496 | settling | 0.0024->0.0021 (0.89) | — | 23776 / 198.1 |
| `bob` | 4 | 0.0037–0.0060 / 0.0117 | 0.0119–0.0184 / 0.0462 | 0.0097–0.0121 / 0.0462 | 0.999–1.001 | 0.247 | 0.536 | active_motion | 0.0019->0.0023 (1.26) | — | 19258 / 160.5 |
| `braid` | 4 | 0.0038–0.0061 / 0.0117 | 0.0552–0.0774 / 0.1607 | 0.0426–0.0484 / 0.1627 | 0.987–1.001 | 0.325 | 0.427 | settling | 0.0184->0.0019 (0.10) | — | 80588 / 671.6 |
| `braided-bun` | 4 | 0.0037–0.0060 / 0.0117 | 0.0892–0.1159 / 0.2748 | 0.0598–0.0770 / 0.2780 | 0.996–1.003 | 0.192 | 0.559 | settling | 0.0350->0.0049 (0.14) | — | 44622 / 371.9 |
| `braided-crown` | 4 | 0.0037–0.0060 / 0.0117 | 0.1399–0.2092 / 0.2799 | 0.0703–0.0950 / 0.2799 | 0.998–1.002 | 0.179 | 0.557 | settling | 0.0355->0.0054 (0.15) | — | 21080 / 175.7 |
| `brown-to-blonde-ombre` | 4 | 0.0037–0.0060 / 0.0117 | 0.0367–0.0403 / 0.1160 | 0.0183–0.0202 / 0.1160 | 0.999–1.001 | 0.556 | 0.176 | settling | 0.0105->0.0036 (0.34) | — | 35884 / 299.0 |
| `chignon` | 4 | 0.0037–0.0060 / 0.0117 | 0.0815–0.0909 / 0.2039 | 0.0547–0.0591 / 0.2082 | 0.996–1.000 | 0.229 | 0.528 | settling | 0.0206->0.0028 (0.14) | — | 56669 / 472.2 |
| `coily-afro` | 4 | 0.0037–0.0060 / 0.0108 | 0.0407–0.0564 / 0.0776 | 0.0262–0.0338 / 0.0776 | 0.996–1.001 | 0.177 | 0.614 | settling | 0.0112->0.0048 (0.42) | — | 38918 / 324.3 |
| `copper-red` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 22505 / 187.5 |
| `curly-fringe` | 4 | 0.0038–0.0061 / 0.0117 | 0.0258–0.0287 / 0.1037 | 0.0172–0.0195 / 0.1037 | 0.997–1.000 | 0.281 | 0.478 | settling | 0.0052->0.0029 (0.55) | — | 29343 / 244.5 |
| `curly-pixie` | 4 | 0.0037–0.0059 / 0.0117 | 0.0158–0.0238 / 0.0589 | 0.0098–0.0145 / 0.0601 | 0.998–1.000 | 0.131 | 0.650 | settling | 0.0037->0.0015 (0.41) | — | 19578 / 163.2 |
| `curly` | 4 | 0.0037–0.0060 / 0.0117 | 0.0385–0.0425 / 0.1440 | 0.0258–0.0285 / 0.1468 | 0.997–1.001 | 0.281 | 0.490 | settling | 0.0077->0.0040 (0.51) | — | 45983 / 383.2 |
| `dutch-braid` | 4 | 0.0037–0.0060 / 0.0117 | 0.0531–0.0781 / 0.2153 | 0.0316–0.0448 / 0.2247 | 0.999–1.001 | 0.178 | 0.568 | settling | 0.0198->0.0016 (0.08) | — | 68953 / 574.6 |
| `fishtail-braid` | 4 | 0.0037–0.0060 / 0.0117 | 0.0500–0.0704 / 0.1413 | 0.0422–0.0472 / 0.1413 | 0.997–1.001 | 0.385 | 0.359 | settling | 0.0182->0.0026 (0.14) | — | 58219 / 485.2 |
| `french-braid` | 4 | 0.0037–0.0060 / 0.0117 | 0.0467–0.0755 / 0.2175 | 0.0301–0.0447 / 0.2175 | 0.995–1.002 | 0.197 | 0.559 | settling | 0.0206->0.0026 (0.13) | — | 110280 / 919.0 |
| `half-up-bun` | 4 | 0.0037–0.0060 / 0.0117 | 0.0278–0.0404 / 0.2516 | 0.0209–0.0286 / 0.2554 | 0.996–1.001 | 0.500 | 0.232 | settling | 0.0138->0.0020 (0.15) | — | 61200 / 510.0 |
| `half-up` | 4 | 0.0037–0.0060 / 0.0117 | 0.0247–0.0323 / 0.2519 | 0.0212–0.0239 / 0.2519 | 0.999–1.001 | 0.549 | 0.183 | settling | 0.0108->0.0028 (0.26) | — | 101756 / 848.0 |
| `high-ponytail` | 4 | 0.0037–0.0060 / 0.0117 | 0.0446–0.0652 / 0.5255 | 0.0359–0.0478 / 0.5255 | 0.998–1.003 | 0.474 | 0.272 | settling | 0.0267->0.0094 (0.35) | large_motion | 121450 / 1012.1 |
| `jet-black` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 20951 / 174.6 |
| `lob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0108–0.0194 / 0.0544 | 0.0121–0.0151 / 0.0544 | 1.000–1.001 | 0.328 | 0.418 | settling | 0.0053->0.0015 (0.29) | — | 19745 / 164.5 |
| `long-curtain-bangs` | 4 | 0.0037–0.0060 / 0.0117 | 0.0379–0.0462 / 0.1603 | 0.0204–0.0229 / 0.1603 | 0.998–1.002 | 0.595 | 0.138 | settling | 0.0086->0.0032 (0.37) | — | 21157 / 176.3 |
| `long-layers` | 4 | 0.0037–0.0060 / 0.0117 | 0.0369–0.0447 / 0.1300 | 0.0206–0.0223 / 0.1300 | 1.000–1.001 | 0.628 | 0.112 | settling | 0.0107->0.0038 (0.35) | — | 24406 / 203.4 |
| `low-bun` | 4 | 0.0037–0.0060 / 0.0117 | 0.0820–0.0898 / 0.2509 | 0.0527–0.0550 / 0.2509 | 0.998–1.001 | 0.211 | 0.519 | settling | 0.0205->0.0033 (0.16) | — | 58749 / 489.6 |
| `pixie` | 4 | 0.0037–0.0060 / 0.0117 | 0.0185–0.0273 / 0.0649 | 0.0104–0.0154 / 0.0649 | 1.000–1.000 | 0.143 | 0.642 | settling | 0.0031->0.0019 (0.59) | — | 25669 / 213.9 |
| `platinum-blonde` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 22431 / 186.9 |
| `platinum-roots` | 4 | 0.0036–0.0059 / 0.0106 | 0.0243–0.0350 / 0.1184 | 0.0156–0.0179 / 0.1184 | 1.000–1.001 | 0.494 | 0.246 | settling | 0.0093->0.0029 (0.31) | — | 30126 / 251.1 |
| `salt-and-pepper` | 4 | 0.0037–0.0060 / 0.0117 | 0.0221–0.0248 / 0.0673 | 0.0147–0.0158 / 0.0673 | 1.000–1.001 | 0.376 | 0.376 | settling | 0.0056->0.0020 (0.36) | — | 25533 / 212.8 |
| `side-swept-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0305–0.0312 / 0.1352 | 0.0153–0.0172 / 0.1352 | 0.999–1.002 | 0.432 | 0.303 | settling | 0.0063->0.0018 (0.28) | — | 32402 / 270.0 |
| `silver-gray` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 20388 / 169.9 |
| `sleek-long` | 4 | 0.0036–0.0059 / 0.0105 | 0.0412–0.0531 / 0.1091 | 0.0211–0.0229 / 0.1091 | 1.000–1.001 | 0.612 | 0.126 | settling | 0.0120->0.0039 (0.32) | — | 30954 / 257.9 |
| `soft-waves` | 4 | 0.0037–0.0059 / 0.0117 | 0.0304–0.0334 / 0.1269 | 0.0182–0.0193 / 0.1269 | 0.999–1.002 | 0.446 | 0.300 | settling | 0.0072->0.0032 (0.44) | — | 26299 / 219.2 |
| `space-buns` | 4 | 0.0037–0.0060 / 0.0117 | 0.0606–0.0639 / 0.2727 | 0.0432–0.0452 / 0.2881 | 0.999–1.001 | 0.191 | 0.551 | settling | 0.0155->0.0038 (0.25) | — | 53770 / 448.1 |
| `sun-kissed-balayage` | 4 | 0.0037–0.0059 / 0.0117 | 0.0320–0.0354 / 0.2372 | 0.0186–0.0200 / 0.2372 | 0.999–1.001 | 0.461 | 0.286 | settling | 0.0074->0.0032 (0.43) | — | 30202 / 251.7 |
| `twin-tails` | 4 | 0.0037–0.0060 / 0.0117 | 0.0257–0.0340 / 0.2339 | 0.0220–0.0242 / 0.2339 | 0.999–1.004 | 0.410 | 0.345 | settling | 0.0099->0.0031 (0.31) | — | 25811 / 215.1 |
| `wavy-bob` | 4 | 0.0037–0.0060 / 0.0117 | 0.0149–0.0217 / 0.0566 | 0.0109–0.0132 / 0.0566 | 0.998–1.001 | 0.196 | 0.554 | settling | 0.0026->0.0017 (0.65) | — | 15813 / 131.8 |

Stability columns report the range of per-phase means and the worst-phase maximum against the canonical rest groom (per-phase values are in `metrics.json` / `summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are continuity heuristics (see Method). Motion ms / step ms are host wall-clock diagnostics (not in deterministic metrics), not real-time display FPS.
- Per-phase flags: `high-ponytail` +0.8s: large_motion. These combine stability (`large_motion` is informational; fatal flags would fail validation) and visual/framing flags; every unflagged phase is clean.

## Frames and motion deltas

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |
|---|---|---:|---:|---:|---|---|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 88 | 0.454 | 119 | 0.448–0.466 | -0.0120->-0.0061 | -0.0013->-0.0019 |
| `auburn-highlights` | 1.28/1.40/1.35/0.80 | 131 | 0.660 | 45 | 0.771–0.827 | +0.0336->+0.0297 | -0.0139->-0.0249 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 129 | 0.656 | 72 | 0.776–0.812 | +0.0385->+0.0307 | -0.0023->+0.0004 |
| `bob-with-bangs` | 0.89/1.01/0.96/0.80 | 168 | 0.607 | 171 | 0.609–0.671 | +0.0005->+0.0006 | +0.0027->+0.0033 |
| `bob` | 0.89/1.01/0.96/0.79 | 171 | 0.607 | 174 | 0.605–0.605 | -0.0024->-0.0024 | +0.0017->+0.0002 |
| `braid` | 0.95/1.07/1.02/0.81 | 146 | 0.627 | 81 | 0.684–0.687 | +0.0241->+0.0493 | +0.0047->+0.0092 |
| `braided-bun` | 0.89/1.01/0.96/0.81 | 96 | 0.305 | 153 | 0.462–0.555 | +0.0304->+0.0549 | +0.0568->+0.0380 |
| `braided-crown` | 0.89/1.01/0.96/0.81 | 164 | 0.323 | 174 | 0.466–0.567 | +0.0401->+0.0553 | -0.0579->-0.0699 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 88 | 0.760 | 65 | 0.802–0.809 | +0.0180->+0.0193 | +0.0047->-0.0164 |
| `chignon` | 0.89/1.01/0.96/0.81 | 174 | 0.439 | 175 | 0.587–0.597 | +0.0352->+0.0594 | -0.0015->-0.0206 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 100 | 0.488 | 125 | 0.518–0.524 | -0.0118->-0.0050 | -0.0117->-0.0121 |
| `copper-red` | 1.13/1.25/1.20/0.81 | 169 | 0.625 | 80 | 0.681–0.767 | +0.0032->+0.0068 | +0.0048->-0.0022 |
| `curly-fringe` | 0.89/1.01/0.96/0.79 | 156 | 0.655 | 105 | 0.705–0.712 | +0.0089->+0.0070 | +0.0122->+0.0120 |
| `curly-pixie` | 0.89/1.01/0.96/0.82 | 158 | 0.406 | 165 | 0.416–0.418 | -0.0020->-0.0009 | +0.0052->+0.0061 |
| `curly` | 0.89/1.01/0.96/0.81 | 153 | 0.650 | 128 | 0.696–0.712 | +0.0046->+0.0033 | -0.0152->-0.0172 |
| `dutch-braid` | 0.89/1.01/0.96/0.82 | 176 | 0.484 | 175 | 0.507–0.528 | +0.0201->+0.0297 | +0.0053->-0.0003 |
| `fishtail-braid` | 1.07/1.19/1.14/0.82 | 122 | 0.675 | 75 | 0.709–0.720 | +0.0245->+0.0431 | +0.0009->+0.0299 |
| `french-braid` | 0.89/1.01/0.96/0.80 | 179 | 0.507 | 178 | 0.533–0.551 | +0.0170->+0.0367 | +0.0118->-0.0054 |
| `half-up-bun` | 1.30/1.42/1.37/0.79 | 74 | 0.817 | 82 | 0.785–0.796 | +0.0035->+0.0066 | -0.0103->-0.0093 |
| `half-up` | 1.40/1.52/1.47/0.79 | 84 | 0.779 | 78 | 0.782–0.786 | +0.0045->+0.0076 | -0.0120->-0.0096 |
| `high-ponytail` | 1.16/1.27/1.33/0.86 | 137 | 0.713 | 29 | 0.780–0.873 | +0.0345->+0.0601 | -0.0021->+0.0250 |
| `jet-black` | 1.13/1.25/1.20/0.81 | 169 | 0.625 | 80 | 0.681–0.767 | +0.0032->+0.0067 | +0.0051->-0.0033 |
| `lob` | 0.97/1.09/1.04/0.79 | 98 | 0.757 | 86 | 0.755–0.764 | +0.0004->+0.0007 | -0.0215->-0.0274 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 90 | 0.763 | 78 | 0.763–0.767 | +0.0061->+0.0045 | -0.0119->-0.0086 |
| `long-layers` | 1.53/1.65/1.60/0.79 | 96 | 0.780 | 55 | 0.822–0.838 | +0.0188->+0.0203 | +0.0133->-0.0008 |
| `low-bun` | 0.89/1.01/0.96/0.80 | 165 | 0.421 | 167 | 0.584–0.646 | +0.0330->+0.0516 | -0.0091->-0.0224 |
| `pixie` | 0.89/1.01/0.96/0.82 | 150 | 0.404 | 154 | 0.422–0.431 | -0.0026->+0.0001 | +0.0125->+0.0154 |
| `platinum-blonde` | 1.13/1.25/1.20/0.81 | 169 | 0.624 | 80 | 0.681–0.767 | +0.0033->+0.0067 | +0.0067->+0.0022 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 95 | 0.744 | 73 | 0.770–0.788 | +0.0141->+0.0160 | -0.0098->-0.0188 |
| `salt-and-pepper` | 1.04/1.16/1.11/0.79 | 124 | 0.749 | 74 | 0.789–0.794 | +0.0152->+0.0144 | -0.0006->+0.0008 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 93 | 0.757 | 88 | 0.759–0.772 | +0.0089->+0.0074 | -0.0089->-0.0083 |
| `silver-gray` | 1.13/1.25/1.20/0.81 | 170 | 0.623 | 80 | 0.680–0.767 | +0.0037->+0.0063 | +0.0036->-0.0020 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 91 | 0.766 | 58 | 0.805–0.816 | +0.0188->+0.0194 | -0.0107->-0.0246 |
| `soft-waves` | 1.18/1.30/1.25/0.79 | 131 | 0.744 | 77 | 0.784–0.791 | +0.0273->+0.0217 | -0.0221->+0.0004 |
| `space-buns` | 0.89/1.01/0.96/0.80 | 98 | 0.372 | 136 | 0.456–0.604 | +0.0215->+0.0396 | -0.0216->-0.0222 |
| `sun-kissed-balayage` | 1.21/1.33/1.28/0.79 | 136 | 0.742 | 57 | 0.799–0.813 | +0.0329->+0.0242 | -0.0193->-0.0017 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 95 | 0.727 | 90 | 0.730–0.733 | +0.0265->+0.0317 | +0.0222->+0.0380 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 176 | 0.561 | 178 | 0.562–0.566 | -0.0033->-0.0041 | +0.0009->+0.0015 |

Rest and every motion phase share identical cameras (validated per preset), so margins, height fractions and coverage/luminance deltas are directly comparable within a row. Coverage deltas are phase minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. Across different styles cameras differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and all four views are in `metrics.json`/`summary.json`.

## Distinctness

- Unique `style` archetypes: 24; presets: 38; pairs: 703.
- Closest pair overall: `dutch-braid` vs `french-braid` — mean abs thumbnail diff 0.4193 (max 39.0).
- Closest distinct-style pair: `dutch-braid` (`dutch-braid`) vs `french-braid` (`french-braid`) — mean abs diff 0.4193.
- Closest same-style variant pair: `platinum-blonde` vs `silver-gray` — mean abs diff 0.852.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `dutch-braid` / `french-braid` | no | 0.4193 | 39.0 |
| `chignon` / `low-bun` | no | 0.4268 | 24.0 |
| `braided-bun` / `french-braid` | no | 0.6775 | 70.0 |
| `braided-bun` / `dutch-braid` | no | 0.7044 | 78.0 |
| `platinum-blonde` / `silver-gray` | yes | 0.852 | 32.0 |
| `chignon` / `dutch-braid` | no | 0.9928 | 81.0 |
| `french-braid` / `low-bun` | no | 1.0321 | 80.0 |
| `chignon` / `french-braid` | no | 1.0385 | 85.0 |

## Parameter audit

- Checked 38 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The rest contact sheet and per-preset 2x2 sheets, motion contact sheet and strips are the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and measured; per-preset rest sheets are 1280x720 (640x360 per view, exact 3x box downscale; `--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 per view, and motion strip cells are 240x135; `--layout split` writes full-resolution rest frames instead. Styles differ in length, silhouette, wave/curl texture, tied/braid construction, baby hairs and pigment.
- Back views: the round-28 centre-back bald gap remains fixed (centre-back root routing); free styles are reviewed closed at the back. Tied/braided styles now include interleaved plait geometry (french/dutch braids along the scalp, 3-strand braid/braided-crown ridges, fishtail herringbone, braided-bun/chignon/half-up-bun/two-buns coils and wrap bands); wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair BSDF, not a separate material). These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + motion contact sheet/strips for all 38 presets in 24 archetypes): style silhouettes, lengths and textures are distinct; hairline baby hairs add a soft fringe at the hairline/temples; the colour presets read as gradients/highlights; AO lowers root/inner/back exposure. Known limits are reviewed on the sheets: some front-drape or fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a sparser crown/tail than a real ponytail, and `braided-crown` reads as a thick crown band/plait ridge overall. Long styles no longer clip the bottom edge thanks to union auto-framing (hair reaches the frame margin, not the edge). No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or motion frames. This is a human visual review, not an automated penetration detector.
- Motion is a 1.0 s continuous advance (gravity + gentle built-in air + relaxed-clip head turn ~2.7°->~0.6° (≈2.1° turn), arm/shoulder gesture, spine/chest sway), not a walk, jump, wind-tunnel or long-duration simulation; `FemaleDemo` has no separate wind-gust or head-nod control, so those are not claimed. Per-style long-run settling, collisions and admission remain covered by the Rust groom tests. Slow tests are `#[ignore]`d behind the `slow-tests` feature: `cargo test --locked -p voxy_demos --lib --features slow-tests hair -- --ignored`; the default `--lib hair` run covers the fast generator/parameter/BSDF tests.
- Auto-framed front/side/back cameras are fitted to the union of rest+dynamic hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Distinctness thresholds are floors just below the measured minimums (margins reported above), not targets: `dutch-braid`/`french-braid` (0.4193) and `platinum-blonde`/`silver-gray` (0.8520) are the closest pairs, so the floors stay at round-28's 0.35/0.35/0.8. Re-tune if those pairs change; the committed-evidence test asserts the thresholds equal the module defaults and that the measured margins are at least 0.01 (all/style) and 0.02 (variant).
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and `female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render`. The GPU-resident scatter path now carries per-fibre AO/colour parity with the CPU groom (task-187); `female_render`'s prelit path remains an approximation. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.
- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid`.
- Reproduce (parallel, as generated): `python3 tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid`.
