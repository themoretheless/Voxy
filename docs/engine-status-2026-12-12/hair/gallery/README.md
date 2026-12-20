# Procedural hair look-dev gallery (stylised, not photorealistic)

Deterministic offscreen Metal/wgpu **physically based look-dev** gallery of the hair preset library: 46 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, dynamics `motion`, motion profiles: `relaxed` (images for relaxed), framing `auto`. Rest views capture the canonical groom; motion profiles show the groom under real `FemaleDemo::advance` (relaxed idle gesture; authored in-place walk/jog gaits exist in the CLI but are not in the checked-in evidence — see limits); metrics, contact sheets, strips, provenance and this README are generated deterministically by `tools/render_hair_gallery.py`.

## Photorealism status and limits

- **Current output is stylised procedural look-dev on a CC0 mannequin — NOT photorealistic.** Hair uses a physically based fibre BSDF (Kajiya-Kay-style dual lobes, self-shadow AO, rim/sky light) and a Cosserat hair solver, but there is no photo-reference comparison, no real-photo validation and no measured photorealism claim. Treat contact sheets/strips as regression/look-dev evidence, not as evidence of photoreal quality; the sibling `rendering*` evidence carries BSDF calibration only.
- Residual visual defects seen in the round-32 review: dark hairline wedges and thick/dark fringe roots on some styles (hairline shaping is a procedural scalp-band tweak, not a per-hair follicle model); thin end hooks on some long styles; chunky braid/updo bundles (plaits read as bundled tubes, not individually woven strands); a flat studio grey background with the simple neutral CC0 bust (no HDRI, wardrobe, skin shading or scene); long flyaway strands on `high-ponytail`/`ponytail-wrap` at +0.5/+0.8 s; close-up is a cropped detail view. The library is a consistent stylised look, not production-grade realism.
- Walk/jog gait motion profiles are implemented and tested in the CLI/tests, but the checked-in evidence is `relaxed` only: a 46-preset walk run exceeded the round timebox and 120 Hz jog failed admission at ~0.47 s on the default groom; gait is a documented follow-up, not a validated result here.

## Provenance

- Generated: 2026-12-21T01:40:05+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `dc76adffdbd385e57aef9f24ff0311c7239c132d`; working tree at generation: dirty (1028 `git status --porcelain` lines, status sha256 `0f0a617fe1c50f11…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `30982dfd8ebc4ee0377ace4ddc545f5a52de580a37df7521ffd7d62760ed1070`.
- Render command: `target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --rest-sheet-width 1280 --mode both --framing auto --dynamics-ticks 24 --dynamics-dt 0.008333333333333333 --dynamics-mode motion --motion-start 1.8 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --motion-profile relaxed --motion-image-profiles relaxed --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `c9bb2063f8435db07b04a0d967128f5dd8ecde92656085fb9a8bed0748b222b3`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `582dbcf8789c0cb93e7618a5ae8846ab678aaffda7a027feda2d2794d59fd06a`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, `hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, `female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU resident fibres (`fiber_surface.rs`/`.wgsl`), `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`, `motion.rs`, `options.rs`, `outputs.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / `hair_gallery_compare.py`, and the parallel generation harness `render_hair_gallery_sharded.py`.
- Motion `relaxed` (relaxed_idle_clip): start 1.80 s, duration 1.00 s, 120 ticks x 0.00833 s; phases: +0.2s (t=2.00 s, tick 24), +0.5s (t=2.30 s, tick 60), +0.8s (t=2.60 s, tick 96), +1.0s (t=2.80 s, tick 120); gravity 9.81 m/s²; relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0); solver: FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled; stability is measured against the canonical rest groom; frames captured at all 4 views per phase, stored in the motion contact sheet and per-preset strips. CPU motion simulation total 416.7 s (host wall-clock sum over presets, parallel shards or single-process run; diagnostic only, not in deterministic metrics).
- Determinism: second render of a 6-preset determinism sample (`bob`, `curly`, `long-layers`, `braid`, `high-ponytail`, `french-braid`) compared 14 files (per-preset rest sheets, motion strips, metrics and thumbnails; global contact sheets/summary are compositions and were not re-rendered in the sample run): 7 files byte-identical, 6 PNG files within GPU pixel tolerance (5016 differing pixels across 3525048 pixels compared in those files, max channel delta 2/255; per-file stats in `provenance.json`), and no JSON file differs beyond tolerance. Numeric metrics are within tolerance (23 numeric field(s) differ, max delta 0.00133; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are byte-identical. Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; compact motion strips (240x135 body+hair downscales) allow up to 2% differing pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block averages by 1-2 levels; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; stability/continuity/guide values and geometry/parameter/file digests must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can jitter in thread reduction order over a 1 s concurrent run, which shifts a few body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). The residual is Metal/thread jitter on edge pixels between processes; tolerated deltas are listed in `provenance.json`.
- Parallel generation: this checked-in evidence was rendered by a single `hair_gallery` process (no sharding on 2026-12-21); the parallel harness `tools/render_hair_gallery_sharded.py` (sha256 `6f6b4caa01f38d57e48cec5e3821412466e5519a0ad613944d0f46111ec49446`) remains available for future runs and merges shards in preset order, validated via `--skip-render`. Earlier round-30 evidence was rendered in 4 shards + a concurrent sample (`bob, curly, long-layers, braid, high-ponytail, french-braid`); per-preset outputs, contact rows and metrics are identical between single and sharded runs.

## Files

- `sheets/<preset>.png` — 1280x720 per-preset rest 2x2 sheet (front, side, back, close-up; 640x360 per view, exact box downscale of the full-resolution 1920x1080 render). Sheets are compact for the preset-count/evidence-size budget; all metrics are computed on the full-resolution frames and `--layout split` stores full-resolution rest frames; `--rest-sheet-width 960` gives 960x540 sheets (480x270/view) and 1920 restores 960x540-per-view sheets. The round-32 checked-in evidence is the default 1280x720/640x360-per-view layout (1280 was the actual binary default; the harness's `--rest-sheet-width 960` flag was not forwarded to the binary by the refactored wrapper and is now forwarded by `run_rust_gallery`; provenance records the actual 1280).
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `motion/relaxed/contact-sheet.png` — deterministic `relaxed` motion contact sheet: rows = presets, columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at 480x270 (240x135 per view).
- `motion/relaxed/strips/<preset>.png` — compact `relaxed` motion strip: rows = views (front/side/back/close-up), columns = phases, 240x135 cells (1038x566). Full-resolution phase frames are rendered and measured but not stored individually to keep the evidence compact.
- `metrics.json` — per-view rest + dynamics/per-profile motion metrics, shared camera/framing data, per-phase stability, continuity and file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 6.7 MiB (7.1 MB), metrics/thumbnails/summary/provenance 4.3 MiB (4.5 MB), motion/relaxed/contact-sheet.png 7.1 MiB (7.5 MB), motion/relaxed/strips/ 7.1 MiB (7.4 MB), sheets/ 11.2 MiB (11.8 MB); total 36.5 MiB (38.3 MB). Contact sheets dominate (one rest sheet plus one motion contact sheet per image profile, 46 rows at 1920 wide); per-preset rest sheets are compact 1280x720 (640x360/view) and motion strips are small (1038x566); the actual round-32 sheets are 1280x720 (the `--rest-sheet-width 960` request was not forwarded by the wrapper; fixed for future runs).

## Method

- Each view renders the groom three times against the same flat studio background `RGB(93, 97, 105)`: one discarded warm-up combined body+hair pass, the captured normal body+hair pass, and a hair-only pass (body partitioned out); the hair-only pass feeds silhouette/coverage masks.
- A pixel is hair when it differs from the background corner by more than 8 in any channel (`hair_only` pass). All silhouette, coverage, luminance and highlight statistics use that exact mask on the normal pass.
- Luminance is linear relative luminance (`0.2126 R + 0.7152 G + 0.0722 B` after sRGB-to-linear) over hair-masked pixels; `highlight >= 0.5` and `>= 0.8` are linear luminance thresholds; `clipped` means any channel >= 250/255.
- Auto-framing (`--framing auto`) fits ONE camera per view and preset over the union of the canonical rest guides, settle guides (if enabled) and every captured phase of every enabled motion profile, plus the head/shoulder box, with a 12% fit margin. The same cameras are used for rest, settle and every image profile's phases (validated equal), so rest and phase frames are directly comparable; simulation-only profiles record the same camera plan for traceability but render no frames.
- Motion `relaxed`: each preset's groom is advanced with the real `FemaleDemo::advance` for 120 ticks x 0.00833 s = 1.00 s from relaxed-clip time 1.80 s, capturing 4 phases. The solver receives gravity, the built-in sinusoidal air drag, and the relaxed rig clip's motion: over 1.8..2.8 s the head yaws from ~+0.0476 rad (~+2.7°) to ~+0.0104 rad (~+0.6°), a ~2.1° turn toward centre; the right arm raises to its hold, and spine/chest sway plus shoulder/upper-arm gesture act on the body. Rest groom is canonical t=0.
  `relaxed` phases are rendered at full-resolution 4 views and scored for coverage/luminance/highlights/silhouette/framing; each phase uses the shared union camera plan so margins/deltas are comparable with rest.
- Stability over time is measured per phase against the profile baseline (canonical rest groom for relaxed; gait t=0 groom for walk/jog): root/tip/node displacement, guide arc length ratio, max radius from head center, min height and lateral extent, finiteness and admission. Fatal flags (root drift above the profile bound, node displacement > 0.75 m, guide ratio outside 0.5–1.6, radius > 1.05 m, min y < -0.35 m, lateral > 0.95/1.0 m, non-finite, not admitted) fail validation; `large_motion` (> 0.45 m node/tip displacement) is informational. Heuristics around the solver's own contact admission, not a body-surface intersection query.
- Continuity compares consecutive captured phases: mean node displacement between phases, decay ratio (last/first interval) and state `settling` (last <= 1.05x first), `active_motion` (still moving), `stagnant` (last interval < 0.5 mm) or `unstable` (explosion/fatal). Continuity state is a diagnostic; only `unstable` fails validation.
- Mask visibility caveat: the hair-only pass hides the body, so the mask also contains hair geometry that is occluded by the head/torso in the normal pass. For those pixels the mask over-reports coverage; silhouette/bbox/margins are therefore conservative upper bounds, while luminance/highlight statistics only use visible normal-pass pixels.
- Hair material: each preset's `roughness`, `cuticle`, `ao_strength` (vertex alpha exposure/AO), directional `self_shadow_strength` and the `Свет и цвет` controls (`tip_*_delta`, `highlight_strength`/`highlight_frequency`, `lowlight_strength`, `color_variation`) are composed into the BSDF constants (or `color.rgb`/`color.a` on the CPU groom path) and the hair pipeline is recompiled per preset, so those controls are live in this evidence. `roughness` maps to longitudinal/azimuthal lobe widths, dual scattering and energy compensation; `cuticle` to tilt, R/TRT gains, glint and cuticle absorption.

## Validation

**PASS** — all presets rendered, every rest file exists and is hashed; no empty, edge-clipped or frame-wide silhouette failures; no highlight clipping above 5.0%; all distinctness thresholds met; preset parameters match `hair-controls.json`; auto-framing checks pass; rest and settle/image-profile frames share identical cameras; every settle and motion phase (all profiles) is finite, admitted, without fatal flags; continuity states are valid; all image profiles have contact sheets and strips; simulation-only profiles carry no view metrics; determinism (if run) is within the documented tolerance.

Rest checks: exact sheet/split file layout, 64-char blake3 per view, framing margins (>= 16 px), projected head/shoulder box fill (>= 0.40), containment inside the frame and height-fraction sanity (0.20–0.99; only a weak fallback proxy). Motion checks per image profile: phase count/labels/ticks match the profile config, each phase's four views are scored with the same framing/margin/coverage rules, rest and phase cameras are identical, and a non-empty strip exists per preset. Simulation-only profiles: phase admission/finiteness/stability, continuity and empty view sets.

## Thresholds and margins

Distinctness is measured on 32x18 RGB rest thumbnails: mean absolute channel difference over all preset pairs, distinct-style pairs and same-style variant pairs (0..255 scale). Floors are asserted against the module defaults and reported margins are computed from the measured minima:

| Check | Floor | Measured minimum | Margin |
|---|---:|---:|---:|
| All pairs | 0.23 | 0.2824 | +0.0524 |
| Distinct styles | 0.23 | 0.2824 | +0.0524 |
| Same-style variants | 0.28 | 0.3021 | +0.0221 |

Closest pairs: `braided-crown`/`fishtail-crown` (0.2824), `chignon`/`low-twist` (0.3021), `low-bun`/`low-twist` (0.3152). The floors are `0.23/0.23/0.28`; margins are reported above and asserted in tests (>= 0.01 for all/style, >= 0.02 for variants). They are floors just below the measured minimums, not targets: if the closest pairs diverge, raise the floors; any near-duplicate preset still fails validation. Other gates: highlight clipping <= 0.05, mean hair luminance >= 0.006, hair coverage >= 0.004, rest minimum margin >= 16 px, head/shoulder box fill >= 0.40, height fraction 0.20–0.99.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.1047 | 0.0841 | 0.0853 | 0.1309 | 0.1005 | 0.3293 | 0.0010 | 0.00000 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.1008 | 0.0769 | 0.0964 | 0.2145 | 0.1471 | 0.3986 | 0.0000 | 0.00000 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.0974 | 0.0619 | 0.0928 | 0.2142 | 0.2029 | 0.4039 | 0.0009 | 0.00000 |
| `bob-with-bangs` | Каре с чёлкой | `bob` | 0.22 | 0.1076 | 0.0845 | 0.1012 | 0.1410 | 0.1352 | 0.3848 | 0.0011 | 0.00000 |
| `bob-with-curtain-bangs` | Каре с чёлкой-шторкой | `bob` | 0.23 | 0.1040 | 0.0755 | 0.1054 | 0.1303 | 0.1382 | 0.3776 | 0.0001 | 0.00000 |
| `bob` | Каре | `bob` | 0.21 | 0.1082 | 0.0942 | 0.0975 | 0.1487 | 0.1477 | 0.3871 | 0.0014 | 0.00000 |
| `braid` | Коса | `braid` | 0.52 | 0.0421 | 0.0341 | 0.0428 | 0.0730 | 0.2385 | 0.4112 | 0.0019 | 0.00001 |
| `braided-bun` | Коса-пучок | `braided-bun` | 0.46 | 0.0369 | 0.0407 | 0.0394 | 0.0513 | 0.1469 | 0.4119 | 0.0000 | 0.00000 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0476 | 0.0381 | 0.0354 | 0.0582 | 0.1144 | 0.4035 | 0.0000 | 0.00000 |
| `braided-half-up` | Полусобранная коса | `braided-half-up` | 0.56 | 0.1042 | 0.0689 | 0.0997 | 0.1853 | 0.1530 | 0.4081 | 0.0009 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.1034 | 0.0686 | 0.0946 | 0.1783 | 0.1523 | 0.4070 | 0.0005 | 0.00000 |
| `bubble-ponytail` | Пузырчатый хвост | `bubble-ponytail` | 0.46 | 0.0618 | 0.0486 | 0.0673 | 0.0826 | 0.2172 | 0.4143 | 0.0012 | 0.00000 |
| `chignon` | Шиньон | `chignon` | 0.48 | 0.0595 | 0.0482 | 0.0585 | 0.0752 | 0.1977 | 0.4104 | 0.0014 | 0.00001 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1191 | 0.0988 | 0.1011 | 0.1527 | 0.0940 | 0.3006 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0883 | 0.0494 | 0.0893 | 0.1689 | 0.2107 | 0.4055 | 0.0012 | 0.00000 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1202 | 0.0940 | 0.1091 | 0.1608 | 0.1469 | 0.3854 | 0.0013 | 0.00000 |
| `curly-pixie` | Кудрявый пикси | `curly` | 0.14 | 0.0686 | 0.0555 | 0.0571 | 0.0857 | 0.1487 | 0.3829 | 0.0011 | 0.00000 |
| `curly` | Кудри | `curly` | 0.34 | 0.1181 | 0.1020 | 0.1097 | 0.1587 | 0.1509 | 0.3931 | 0.0012 | 0.00000 |
| `dutch-braid` | Голландская коса | `dutch-braid` | 0.38 | 0.0548 | 0.0468 | 0.0553 | 0.0693 | 0.1868 | 0.4112 | 0.0014 | 0.00001 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0514 | 0.0412 | 0.0529 | 0.0845 | 0.2225 | 0.4052 | 0.0012 | 0.00001 |
| `fishtail-crown` | Корона-рыбий хвост | `fishtail-crown` | 0.42 | 0.0463 | 0.0369 | 0.0344 | 0.0580 | 0.1187 | 0.4035 | 0.0000 | 0.00000 |
| `french-braid` | Французская коса | `french-braid` | 0.42 | 0.0566 | 0.0468 | 0.0573 | 0.0731 | 0.1872 | 0.4109 | 0.0014 | 0.00000 |
| `half-up-bun` | Полусобранный пучок | `half-up-bun` | 0.52 | 0.1152 | 0.0797 | 0.1117 | 0.1984 | 0.1349 | 0.4026 | 0.0004 | 0.00000 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.1060 | 0.0741 | 0.1001 | 0.1876 | 0.1340 | 0.4039 | 0.0004 | 0.00000 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0477 | 0.0392 | 0.0529 | 0.0792 | 0.2550 | 0.4112 | 0.0012 | 0.00000 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0883 | 0.0494 | 0.0893 | 0.1688 | 0.2031 | 0.4052 | 0.0012 | 0.00000 |
| `lob` | Лоб | `lob` | 0.33 | 0.1305 | 0.1056 | 0.1255 | 0.1931 | 0.1222 | 0.3948 | 0.0002 | 0.00000 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0858 | 0.0396 | 0.0907 | 0.1586 | 0.2673 | 0.4055 | 0.0000 | 0.00000 |
| `long-layers` | Длинные каскадные пряди | `long-layered` | 0.60 | 0.0973 | 0.0680 | 0.0886 | 0.1876 | 0.1049 | 0.3807 | 0.0001 | 0.00000 |
| `loose-tendrils` | Пучок с локонами у лица | `loose-tendrils` | 0.46 | 0.0944 | 0.0811 | 0.0770 | 0.1288 | 0.1095 | 0.3843 | 0.0002 | 0.00000 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0562 | 0.0429 | 0.0534 | 0.0712 | 0.1919 | 0.4102 | 0.0015 | 0.00000 |
| `low-twist` | Низкий жгут | `chignon` | 0.44 | 0.0579 | 0.0453 | 0.0570 | 0.0740 | 0.1970 | 0.4109 | 0.0014 | 0.00000 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0773 | 0.0625 | 0.0675 | 0.0966 | 0.1497 | 0.3871 | 0.0016 | 0.00001 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0866 | 0.0485 | 0.0873 | 0.1668 | 0.2389 | 0.4073 | 0.0014 | 0.00000 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.1103 | 0.0709 | 0.1033 | 0.1769 | 0.1610 | 0.4179 | 0.0013 | 0.00000 |
| `ponytail-wrap` | Хвост с обмоткой | `high-ponytail` | 0.50 | 0.0528 | 0.0438 | 0.0580 | 0.0803 | 0.2396 | 0.4099 | 0.0011 | 0.00000 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.1092 | 0.0766 | 0.1034 | 0.1914 | 0.2035 | 0.4032 | 0.0011 | 0.00000 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.1057 | 0.0575 | 0.1079 | 0.1683 | 0.2324 | 0.4042 | 0.0011 | 0.00000 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0853 | 0.0472 | 0.0832 | 0.1640 | 0.2225 | 0.4035 | 0.0012 | 0.00000 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.0984 | 0.0625 | 0.0908 | 0.1727 | 0.1306 | 0.4059 | 0.0004 | 0.00000 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.1018 | 0.0670 | 0.0957 | 0.1908 | 0.1982 | 0.4035 | 0.0011 | 0.00000 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0630 | 0.0400 | 0.0417 | 0.0809 | 0.1066 | 0.4021 | 0.0000 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.1019 | 0.0668 | 0.0959 | 0.1910 | 0.2115 | 0.4039 | 0.0011 | 0.00000 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0722 | 0.0450 | 0.0730 | 0.1190 | 0.1422 | 0.4029 | 0.0002 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.1039 | 0.0890 | 0.0929 | 0.1414 | 0.1474 | 0.3871 | 0.0015 | 0.00000 |
| `wolf-cut` | Волчья стрижка | `wolf-cut` | 0.34 | 0.1309 | 0.0953 | 0.1199 | 0.1726 | 0.1792 | 0.3840 | 0.0012 | 0.00000 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |
|---|---|---|---:|---|---:|---:|---:|---|
| `afro-puff` | `610,109,1307,560` | 698 x 452 | 0.6883 | 627 x 406 | 0.6948 | 109 | 0.419 | — |
| `auburn-highlights` | `759,150,1171,835` | 413 x 686 | 0.7380 | 434 x 685 | 0.6727 | 150 | 0.635 | — |
| `beach-waves` | `762,130,1167,825` | 406 x 696 | 0.7151 | 420 x 685 | 0.6689 | 130 | 0.644 | — |
| `bob-with-bangs` | `721,188,1193,810` | 473 x 623 | 0.7572 | 518 x 600 | 0.6749 | 188 | 0.577 | — |
| `bob-with-curtain-bangs` | `730,197,1189,796` | 460 x 600 | 0.7814 | 506 x 628 | 0.6879 | 197 | 0.556 | — |
| `bob` | `717,188,1199,815` | 483 x 628 | 0.7394 | 518 x 578 | 0.6756 | 188 | 0.581 | — |
| `braid` | `817,189,1101,902` | 285 x 714 | 0.4294 | 273 x 777 | 0.4183 | 99 | 0.661 | — |
| `braided-bun` | `752,173,1167,477` | 416 x 305 | 0.6034 | 379 x 373 | 0.5786 | 109 | 0.282 | — |
| `braided-crown` | `696,169,1243,478` | 548 x 310 | 0.5816 | 491 x 260 | 0.5743 | 169 | 0.287 | — |
| `braided-half-up` | `771,134,1152,950` | 382 x 817 | 0.6921 | 368 x 871 | 0.6450 | 88 | 0.756 | — |
| `brown-to-blonde-ombre` | `772,153,1146,956` | 375 x 804 | 0.7112 | 343 x 816 | 0.7007 | 91 | 0.744 | — |
| `bubble-ponytail` | `762,179,1161,896` | 400 x 718 | 0.4460 | 371 x 808 | 0.4654 | 116 | 0.665 | — |
| `chignon` | `747,191,1168,636` | 422 x 446 | 0.6551 | 385 x 448 | 0.7032 | 191 | 0.413 | — |
| `coily-afro` | `594,122,1303,610` | 710 x 489 | 0.7114 | 627 x 465 | 0.7194 | 122 | 0.453 | — |
| `copper-red` | `749,162,1218,830` | 470 x 669 | 0.5825 | 484 x 637 | 0.6005 | 162 | 0.619 | — |
| `curly-fringe` | `710,165,1212,815` | 503 x 651 | 0.7613 | 494 x 629 | 0.7282 | 165 | 0.603 | — |
| `curly-pixie` | `706,169,1210,571` | 505 x 403 | 0.6993 | 473 x 376 | 0.6656 | 169 | 0.373 | — |
| `curly` | `707,188,1213,832` | 507 x 645 | 0.7492 | 481 x 633 | 0.7471 | 188 | 0.597 | — |
| `dutch-braid` | `742,195,1164,685` | 423 x 491 | 0.5476 | 414 x 503 | 0.5507 | 195 | 0.455 | — |
| `fishtail-braid` | `783,172,1130,879` | 348 x 708 | 0.4322 | 326 x 757 | 0.4446 | 131 | 0.656 | — |
| `fishtail-crown` | `694,186,1233,481` | 540 x 296 | 0.6002 | 477 x 265 | 0.5644 | 186 | 0.274 | — |
| `french-braid` | `747,196,1169,713` | 423 x 518 | 0.5357 | 399 x 528 | 0.5639 | 196 | 0.480 | — |
| `half-up-bun` | `754,96,1164,957` | 411 x 862 | 0.6744 | 375 x 904 | 0.6834 | 86 | 0.798 | — |
| `half-up` | `695,136,1076,951` | 382 x 816 | 0.7054 | 357 x 877 | 0.6627 | 88 | 0.756 | — |
| `high-ponytail` | `817,171,1101,913` | 285 x 743 | 0.4674 | 268 x 819 | 0.5001 | 99 | 0.688 | — |
| `jet-black` | `749,162,1218,830` | 470 x 669 | 0.5822 | 484 x 637 | 0.6003 | 162 | 0.619 | — |
| `lob` | `734,190,1193,975` | 460 x 786 | 0.7486 | 504 x 762 | 0.6777 | 104 | 0.728 | — |
| `long-curtain-bangs` | `800,146,1108,949` | 309 x 804 | 0.7162 | 340 x 827 | 0.6691 | 90 | 0.744 | — |
| `long-layers` | `788,140,1132,955` | 345 x 816 | 0.7167 | 332 x 825 | 0.6710 | 97 | 0.756 | — |
| `loose-tendrils` | `722,201,1182,835` | 461 x 635 | 0.6684 | 410 x 571 | 0.6822 | 201 | 0.588 | — |
| `low-bun` | `744,196,1164,616` | 421 x 421 | 0.6571 | 403 x 411 | 0.6687 | 196 | 0.390 | — |
| `low-twist` | `747,195,1165,643` | 419 x 449 | 0.6379 | 385 x 441 | 0.6958 | 195 | 0.416 | — |
| `pixie` | `648,170,1264,579` | 617 x 410 | 0.6333 | 575 x 405 | 0.6006 | 170 | 0.380 | — |
| `platinum-blonde` | `751,163,1213,801` | 463 x 639 | 0.6070 | 457 x 623 | 0.6357 | 163 | 0.592 | — |
| `platinum-roots` | `760,163,1166,949` | 407 x 787 | 0.7142 | 380 x 801 | 0.7039 | 94 | 0.729 | — |
| `ponytail-wrap` | `804,183,1115,896` | 312 x 714 | 0.4911 | 298 x 804 | 0.5020 | 101 | 0.661 | — |
| `salt-and-pepper` | `715,155,1198,937` | 484 x 783 | 0.5977 | 405 x 765 | 0.6920 | 121 | 0.725 | — |
| `side-swept-bangs` | `750,148,1177,955` | 428 x 808 | 0.6336 | 402 x 794 | 0.7012 | 96 | 0.748 | — |
| `silver-gray` | `751,162,1213,800` | 463 x 639 | 0.5981 | 449 x 621 | 0.6189 | 162 | 0.592 | — |
| `sleek-long` | `787,150,1144,961` | 358 x 812 | 0.7021 | 304 x 822 | 0.7537 | 88 | 0.752 | — |
| `soft-waves` | `735,157,1164,926` | 430 x 770 | 0.6374 | 369 x 769 | 0.6990 | 127 | 0.713 | — |
| `space-buns` | `654,101,1275,511` | 622 x 411 | 0.5109 | 489 x 313 | 0.5643 | 101 | 0.381 | — |
| `sun-kissed-balayage` | `742,154,1150,918` | 409 x 765 | 0.6751 | 369 x 775 | 0.6953 | 127 | 0.708 | — |
| `twin-tails` | `735,167,1225,929` | 491 x 763 | 0.3998 | 528 x 785 | 0.3650 | 105 | 0.706 | — |
| `wavy-bob` | `697,191,1216,768` | 520 x 578 | 0.7171 | 464 x 545 | 0.7620 | 191 | 0.535 | — |
| `wolf-cut` | `698,182,1229,901` | 532 x 720 | 0.7084 | 492 x 724 | 0.6979 | 158 | 0.667 | — |

All metrics are computed on full-resolution 1920x1080 frames before any downscale. Auto-framing changes scale between styles, so absolute pixel coverage/bbox values are not comparable across rows; rest and every image-profile phase within a row share one camera and are comparable.

## Motion and stability over time — `relaxed`

relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0). Profile mode `relaxed_idle_clip`, 120 ticks x 0.00833 s = 1.00 s, phases +0.2s, +0.5s, +0.8s, +1.0s.

| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|---|---|
| `afro-puff` | 4 | 0.0038–0.0061 / 0.0108 | 0.0373–0.0546 / 0.0780 | 0.0226–0.0301 / 0.0803 | 0.998–1.001 | 0.154 | 0.644 | settling | 0.0103->0.0031 (0.30) | — | 11926 / 99.4 |
| `auburn-highlights` | 4 | 0.0037–0.0060 / 0.0108 | 0.0785–0.0999 / 0.1482 | 0.0441–0.0540 / 0.1482 | 0.999–1.001 | 0.496 | 0.247 | settling | 0.0121->0.0056 (0.46) | — | 13966 / 116.4 |
| `beach-waves` | 4 | 0.0038–0.0061 / 0.0108 | 0.0543–0.0679 / 0.1585 | 0.0299–0.0370 / 0.1585 | 1.000–1.001 | 0.514 | 0.219 | settling | 0.0077->0.0037 (0.48) | — | 10119 / 84.3 |
| `bob-with-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0148–0.0197 / 0.1094 | 0.0104–0.0128 / 0.1094 | 0.999–1.001 | 0.252 | 0.496 | settling | 0.0024->0.0021 (0.87) | — | 8096 / 67.5 |
| `bob-with-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0107 | 0.0189–0.0248 / 0.1115 | 0.0119–0.0153 / 0.1115 | 0.998–1.001 | 0.249 | 0.518 | settling | 0.0041->0.0022 (0.53) | — | 6419 / 53.5 |
| `bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0118–0.0183 / 0.0462 | 0.0097–0.0120 / 0.0462 | 0.999–1.001 | 0.247 | 0.536 | active_motion | 0.0019->0.0023 (1.24) | — | 6270 / 52.2 |
| `braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0174–0.0203 / 0.0664 | 0.0085–0.0102 / 0.0664 | 0.997–1.005 | 0.410 | 0.333 | settling | 0.0030->0.0025 (0.84) | — | 8178 / 68.2 |
| `braided-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0801–0.1061 / 0.2716 | 0.0547–0.0724 / 0.2762 | 0.997–1.001 | 0.185 | 0.566 | settling | 0.0369->0.0038 (0.10) | — | 10875 / 90.6 |
| `braided-crown` | 4 | 0.0037–0.0060 / 0.0108 | 0.1398–0.2092 / 0.2810 | 0.0703–0.0950 / 0.2810 | 0.997–1.003 | 0.181 | 0.558 | settling | 0.0354->0.0056 (0.16) | — | 7066 / 58.9 |
| `braided-half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0202–0.0312 / 0.1500 | 0.0162–0.0211 / 0.1500 | 0.999–1.002 | 0.551 | 0.180 | settling | 0.0091->0.0027 (0.30) | — | 11160 / 93.0 |
| `brown-to-blonde-ombre` | 4 | 0.0037–0.0060 / 0.0106 | 0.0362–0.0404 / 0.1167 | 0.0184–0.0199 / 0.1167 | 1.000–1.005 | 0.556 | 0.176 | settling | 0.0105->0.0039 (0.37) | — | 11521 / 96.0 |
| `bubble-ponytail` | 4 | 0.0037–0.0060 / 0.0107 | 0.0414–0.0575 / 0.3034 | 0.0343–0.0398 / 0.3034 | 0.998–1.001 | 0.356 | 0.449 | settling | 0.0156->0.0030 (0.19) | — | 14660 / 122.2 |
| `chignon` | 4 | 0.0037–0.0060 / 0.0108 | 0.0796–0.0933 / 0.2047 | 0.0542–0.0608 / 0.2098 | 0.997–1.001 | 0.225 | 0.534 | settling | 0.0221->0.0031 (0.14) | — | 9252 / 77.1 |
| `coily-afro` | 4 | 0.0037–0.0060 / 0.0108 | 0.0407–0.0564 / 0.0776 | 0.0262–0.0338 / 0.0776 | 0.996–1.001 | 0.177 | 0.614 | settling | 0.0112->0.0048 (0.42) | — | 12475 / 104.0 |
| `copper-red` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 10032 / 83.6 |
| `curly-fringe` | 4 | 0.0038–0.0061 / 0.0108 | 0.0258–0.0287 / 0.1039 | 0.0172–0.0195 / 0.1039 | 0.997–1.000 | 0.281 | 0.478 | settling | 0.0052->0.0029 (0.56) | — | 9818 / 81.8 |
| `curly-pixie` | 4 | 0.0037–0.0060 / 0.0108 | 0.0157–0.0235 / 0.0577 | 0.0097–0.0144 / 0.0579 | 0.997–1.000 | 0.131 | 0.650 | settling | 0.0036->0.0015 (0.42) | — | 8526 / 71.0 |
| `curly` | 4 | 0.0037–0.0060 / 0.0108 | 0.0386–0.0426 / 0.1426 | 0.0258–0.0285 / 0.1472 | 0.997–1.000 | 0.280 | 0.492 | settling | 0.0078->0.0041 (0.52) | — | 8428 / 70.2 |
| `dutch-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0492–0.0715 / 0.2086 | 0.0294–0.0412 / 0.2086 | 0.998–1.001 | 0.182 | 0.571 | settling | 0.0177->0.0015 (0.09) | — | 10971 / 91.4 |
| `fishtail-braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0497–0.0681 / 0.1415 | 0.0426–0.0474 / 0.1415 | 0.997–1.002 | 0.384 | 0.364 | settling | 0.0179->0.0023 (0.13) | — | 7587 / 63.2 |
| `fishtail-crown` | 4 | 0.0037–0.0060 / 0.0107 | 0.1367–0.2093 / 0.2875 | 0.0694–0.0965 / 0.2875 | 0.999–1.001 | 0.184 | 0.551 | settling | 0.0375->0.0051 (0.14) | — | 9656 / 80.5 |
| `french-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0429–0.0679 / 0.2195 | 0.0275–0.0406 / 0.2195 | 0.997–1.001 | 0.199 | 0.554 | settling | 0.0181->0.0033 (0.18) | — | 21283 / 177.4 |
| `half-up-bun` | 4 | 0.0038–0.0061 / 0.0108 | 0.0249–0.0357 / 0.2143 | 0.0193–0.0253 / 0.2261 | 0.997–1.002 | 0.500 | 0.232 | settling | 0.0113->0.0022 (0.19) | — | 12735 / 106.1 |
| `half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0229–0.0321 / 0.3657 | 0.0201–0.0235 / 0.3657 | 0.999–1.001 | 0.549 | 0.183 | settling | 0.0121->0.0028 (0.23) | — | 16268 / 135.6 |
| `high-ponytail` | 4 | 0.0037–0.0060 / 0.0108 | 0.0093–0.0111 / 0.1275 | 0.0058–0.0068 / 0.1275 | 0.998–1.005 | 0.398 | 0.341 | settling | 0.0039->0.0030 (0.77) | — | 8507 / 70.9 |
| `jet-black` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 6966 / 58.0 |
| `lob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0109–0.0198 / 0.0544 | 0.0123–0.0154 / 0.0544 | 1.000–1.001 | 0.327 | 0.418 | settling | 0.0054->0.0016 (0.29) | — | 7082 / 59.0 |
| `long-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0108 | 0.0382–0.0458 / 0.1615 | 0.0206–0.0228 / 0.1615 | 0.996–1.001 | 0.594 | 0.138 | settling | 0.0087->0.0032 (0.37) | — | 8630 / 71.9 |
| `long-layers` | 4 | 0.0038–0.0061 / 0.0108 | 0.0368–0.0454 / 0.1386 | 0.0209–0.0224 / 0.1386 | 1.000–1.001 | 0.626 | 0.112 | settling | 0.0110->0.0038 (0.35) | — | 9665 / 80.5 |
| `loose-tendrils` | 4 | 0.0037–0.0060 / 0.0107 | 0.0360–0.0472 / 0.1949 | 0.0264–0.0327 / 0.1963 | 0.999–1.000 | 0.216 | 0.528 | settling | 0.0106->0.0022 (0.21) | — | 5938 / 49.5 |
| `low-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0802–0.0926 / 0.2244 | 0.0524–0.0572 / 0.2272 | 0.994–1.001 | 0.203 | 0.546 | settling | 0.0222->0.0040 (0.18) | — | 6431 / 53.6 |
| `low-twist` | 4 | 0.0038–0.0061 / 0.0108 | 0.0807–0.0924 / 0.2494 | 0.0532–0.0581 / 0.2494 | 0.998–1.002 | 0.240 | 0.534 | settling | 0.0202->0.0031 (0.15) | — | 6872 / 57.3 |
| `pixie` | 4 | 0.0038–0.0061 / 0.0107 | 0.0184–0.0272 / 0.0647 | 0.0104–0.0154 / 0.0647 | 1.000–1.000 | 0.143 | 0.642 | settling | 0.0031->0.0018 (0.59) | — | 8150 / 67.9 |
| `platinum-blonde` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 7073 / 58.9 |
| `platinum-roots` | 4 | 0.0037–0.0060 / 0.0108 | 0.0238–0.0343 / 0.1175 | 0.0156–0.0178 / 0.1175 | 1.000–1.001 | 0.494 | 0.246 | settling | 0.0092->0.0030 (0.33) | — | 7883 / 65.7 |
| `ponytail-wrap` | 4 | 0.0038–0.0061 / 0.0108 | 0.0083–0.0101 / 0.0668 | 0.0052–0.0063 / 0.0668 | 0.998–1.008 | 0.345 | 0.395 | settling | 0.0026->0.0023 (0.89) | — | 8065 / 67.2 |
| `salt-and-pepper` | 4 | 0.0038–0.0061 / 0.0108 | 0.0222–0.0266 / 0.1119 | 0.0151–0.0163 / 0.1412 | 1.000–1.001 | 0.427 | 0.315 | settling | 0.0060->0.0018 (0.29) | — | 6661 / 55.5 |
| `side-swept-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0307 / 0.1276 | 0.0151–0.0170 / 0.1276 | 0.999–1.001 | 0.432 | 0.303 | settling | 0.0062->0.0019 (0.30) | — | 7854 / 65.5 |
| `silver-gray` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 7011 / 58.4 |
| `sleek-long` | 4 | 0.0037–0.0060 / 0.0106 | 0.0401–0.0520 / 0.1093 | 0.0208–0.0226 / 0.1093 | 1.000–1.001 | 0.613 | 0.126 | settling | 0.0118->0.0039 (0.33) | — | 8309 / 69.2 |
| `soft-waves` | 4 | 0.0037–0.0060 / 0.0107 | 0.0288–0.0373 / 0.1298 | 0.0186–0.0196 / 0.1445 | 1.000–1.002 | 0.508 | 0.230 | settling | 0.0078->0.0023 (0.30) | — | 7078 / 59.0 |
| `space-buns` | 4 | 0.0038–0.0061 / 0.0108 | 0.0604–0.0638 / 0.2984 | 0.0428–0.0451 / 0.2984 | 0.998–1.005 | 0.192 | 0.542 | settling | 0.0157->0.0034 (0.21) | — | 7163 / 59.7 |
| `sun-kissed-balayage` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0367 / 0.1251 | 0.0187–0.0198 / 0.1422 | 1.000–1.002 | 0.526 | 0.210 | settling | 0.0081->0.0025 (0.31) | — | 6609 / 55.1 |
| `twin-tails` | 4 | 0.0038–0.0061 / 0.0108 | 0.0269–0.0334 / 0.2041 | 0.0222–0.0239 / 0.2041 | 0.999–1.008 | 0.409 | 0.346 | settling | 0.0096->0.0030 (0.32) | — | 6307 / 52.6 |
| `wavy-bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0146–0.0214 / 0.0552 | 0.0108–0.0131 / 0.0552 | 0.999–1.001 | 0.198 | 0.554 | settling | 0.0025->0.0017 (0.68) | — | 5281 / 44.0 |
| `wolf-cut` | 4 | 0.0038–0.0060 / 0.0108 | 0.0161–0.0208 / 0.0817 | 0.0128–0.0144 / 0.0817 | 0.998–1.000 | 0.296 | 0.464 | settling | 0.0044->0.0017 (0.38) | — | 5912 / 49.3 |

Stability columns report the range of per-phase means and the worst-phase maximum against the profile baseline (canonical rest for relaxed; gait t=0 groom for walk/jog; per-phase values in `metrics.json`/`summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are continuity heuristics (see Method). Motion ms / step ms are host wall-clock diagnostics (not in deterministic metrics), not real-time display FPS.
- Per-phase flags: none (no stability, visual or framing flags on any phase).

## Frames and motion deltas — `relaxed`

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |
|---|---|---:|---:|---|---|---:|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 109 | 0.419 | 151 | 0.405–0.415 | -0.0152->-0.0092 | -0.0022->-0.0009 |
| `auburn-highlights` | 1.28/1.40/1.35/0.79 | 150 | 0.635 | 70 | 0.752–0.797 | +0.0307->+0.0262 | -0.0145->-0.0268 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 130 | 0.644 | 83 | 0.760–0.796 | +0.0378->+0.0273 | -0.0032->+0.0037 |
| `bob-with-bangs` | 0.89/1.01/0.96/0.80 | 188 | 0.577 | 195 | 0.576–0.633 | -0.0013->-0.0015 | +0.0019->+0.0019 |
| `bob-with-curtain-bangs` | 0.89/1.01/0.96/0.81 | 197 | 0.556 | 203 | 0.556–0.557 | +0.0015->+0.0019 | -0.0007->-0.0006 |
| `bob` | 0.89/1.01/0.96/0.79 | 188 | 0.581 | 195 | 0.575–0.576 | -0.0031->-0.0035 | +0.0009->+0.0001 |
| `braid` | 1.12/1.24/1.19/0.82 | 99 | 0.661 | 90 | 0.675–0.678 | +0.0009->+0.0008 | +0.0041->+0.0032 |
| `braided-bun` | 0.89/1.01/0.96/0.82 | 109 | 0.282 | 156 | 0.400–0.522 | +0.0204->+0.0498 | +0.0562->+0.0478 |
| `braided-crown` | 0.89/1.01/0.96/0.81 | 169 | 0.287 | 195 | 0.430–0.529 | +0.0394->+0.0553 | -0.0492->-0.0571 |
| `braided-half-up` | 1.40/1.52/1.47/0.79 | 88 | 0.756 | 86 | 0.756–0.758 | +0.0033->+0.0068 | -0.0112->-0.0141 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 91 | 0.744 | 73 | 0.784–0.790 | +0.0178->+0.0186 | +0.0042->-0.0135 |
| `bubble-ponytail` | 0.91/1.03/0.98/0.81 | 116 | 0.665 | 100 | 0.668–0.675 | +0.0106->+0.0560 | +0.0119->-0.0015 |
| `chignon` | 0.89/1.01/0.96/0.81 | 191 | 0.413 | 192 | 0.560–0.567 | +0.0290->+0.0506 | +0.0080->-0.0111 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 122 | 0.453 | 158 | 0.471–0.481 | -0.0159->-0.0089 | -0.0120->-0.0123 |
| `copper-red` | 1.13/1.25/1.20/0.81 | 162 | 0.619 | 151 | 0.651–0.706 | +0.0007->+0.0036 | +0.0025->+0.0027 |
| `curly-fringe` | 0.89/1.01/0.96/0.79 | 165 | 0.603 | 129 | 0.648–0.679 | +0.0083->+0.0051 | +0.0129->+0.0141 |
| `curly-pixie` | 0.89/1.01/0.96/0.82 | 169 | 0.373 | 175 | 0.377–0.382 | -0.0021->-0.0015 | +0.0043->+0.0052 |
| `curly` | 0.89/1.01/0.96/0.81 | 188 | 0.597 | 169 | 0.634–0.641 | +0.0052->+0.0021 | -0.0040->-0.0031 |
| `dutch-braid` | 0.89/1.01/0.96/0.82 | 195 | 0.455 | 195 | 0.480–0.495 | +0.0141->+0.0273 | +0.0196->+0.0085 |
| `fishtail-braid` | 1.06/1.18/1.13/0.82 | 131 | 0.656 | 82 | 0.694–0.697 | +0.0227->+0.0388 | +0.0264->+0.0381 |
| `fishtail-crown` | 0.89/1.01/0.96/0.80 | 186 | 0.274 | 195 | 0.432–0.545 | +0.0406->+0.0594 | -0.0436->-0.0526 |
| `french-braid` | 0.89/1.01/0.96/0.81 | 196 | 0.480 | 192 | 0.506–0.531 | +0.0222->+0.0324 | +0.0047->+0.0041 |
| `half-up-bun` | 1.31/1.43/1.38/0.79 | 86 | 0.798 | 88 | 0.780–0.791 | +0.0037->+0.0066 | -0.0093->-0.0104 |
| `half-up` | 1.40/1.52/1.47/0.79 | 88 | 0.756 | 83 | 0.762–0.777 | +0.0043->+0.0079 | -0.0123->-0.0132 |
| `high-ponytail` | 1.11/1.23/1.18/0.82 | 99 | 0.688 | 93 | 0.689–0.698 | +0.0019->+0.0017 | +0.0052->+0.0057 |
| `jet-black` | 1.13/1.25/1.20/0.81 | 162 | 0.619 | 151 | 0.651–0.706 | +0.0006->+0.0032 | +0.0025->+0.0025 |
| `lob` | 0.97/1.09/1.04/0.79 | 104 | 0.728 | 92 | 0.734–0.739 | +0.0021->+0.0023 | -0.0183->-0.0243 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 90 | 0.744 | 81 | 0.743–0.746 | +0.0054->+0.0032 | -0.0116->-0.0090 |
| `long-layers` | 1.53/1.65/1.60/0.79 | 97 | 0.756 | 58 | 0.801–0.818 | +0.0183->+0.0200 | +0.0127->+0.0033 |
| `loose-tendrils` | 0.89/1.01/0.96/0.79 | 201 | 0.588 | 202 | 0.587–0.589 | +0.0101->+0.0097 | -0.0012->+0.0031 |
| `low-bun` | 0.89/1.01/0.96/0.80 | 196 | 0.390 | 196 | 0.520–0.569 | +0.0309->+0.0436 | +0.0012->-0.0143 |
| `low-twist` | 0.89/1.01/0.96/0.80 | 195 | 0.416 | 195 | 0.538–0.592 | +0.0302->+0.0485 | +0.0049->-0.0207 |
| `pixie` | 0.89/1.01/0.96/0.82 | 170 | 0.380 | 174 | 0.394–0.398 | -0.0033->-0.0009 | +0.0136->+0.0146 |
| `platinum-blonde` | 1.13/1.25/1.20/0.81 | 163 | 0.592 | 93 | 0.614–0.759 | +0.0004->+0.0035 | +0.0030->+0.0029 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 94 | 0.729 | 74 | 0.759–0.780 | +0.0151->+0.0172 | -0.0108->-0.0180 |
| `ponytail-wrap` | 1.01/1.13/1.08/0.82 | 101 | 0.661 | 88 | 0.663–0.673 | +0.0011->+0.0023 | +0.0056->+0.0053 |
| `salt-and-pepper` | 1.16/1.28/1.23/0.79 | 121 | 0.725 | 92 | 0.745–0.754 | +0.0103->+0.0134 | +0.0032->-0.0009 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 96 | 0.748 | 90 | 0.733–0.744 | +0.0084->+0.0050 | -0.0050->-0.0041 |
| `silver-gray` | 1.13/1.25/1.20/0.81 | 162 | 0.592 | 167 | 0.614–0.671 | -0.0005->+0.0013 | +0.0019->+0.0014 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 88 | 0.752 | 64 | 0.790–0.801 | +0.0189->+0.0184 | -0.0106->-0.0204 |
| `soft-waves` | 1.31/1.43/1.38/0.79 | 127 | 0.713 | 77 | 0.765–0.777 | +0.0163->+0.0211 | +0.0002->-0.0061 |
| `space-buns` | 0.89/1.01/0.96/0.81 | 101 | 0.381 | 132 | 0.474–0.626 | +0.0263->+0.0416 | -0.0221->-0.0244 |
| `sun-kissed-balayage` | 1.35/1.47/1.42/0.79 | 127 | 0.708 | 76 | 0.761–0.775 | +0.0177->+0.0200 | -0.0018->-0.0096 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 105 | 0.706 | 91 | 0.708–0.711 | +0.0321->+0.0316 | +0.0401->+0.0572 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 191 | 0.535 | 196 | 0.536–0.537 | -0.0045->-0.0052 | +0.0007->+0.0006 |
| `wolf-cut` | 0.89/1.01/0.96/0.80 | 158 | 0.667 | 104 | 0.669–0.686 | +0.0026->+0.0042 | +0.0033->+0.0055 |

Rest and every phase of every image profile share identical cameras (validated per preset), so margins, height fractions and coverage/luminance deltas are directly comparable within a row. Coverage deltas are phase minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. For gait profiles the rest frame is the canonical rest groom while phases are posed by the in-place gait, so coverage deltas also include body/head pose changes; stability/continuity use the gait t=0 baseline instead. Across different styles cameras differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and all four views are in `metrics.json`/`summary.json`.

## Distinctness

- Unique `style` archetypes: 29; presets: 46; pairs: 1035.
- Closest pair overall: `braided-crown` vs `fishtail-crown` — mean abs thumbnail diff 0.2824 (max 15.0).
- Closest distinct-style pair: `braided-crown` (`braided-crown`) vs `fishtail-crown` (`fishtail-crown`) — mean abs diff 0.2824.
- Closest same-style variant pair: `chignon` vs `low-twist` — mean abs diff 0.3021.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `braided-crown` / `fishtail-crown` | no | 0.2824 | 15.0 |
| `chignon` / `low-twist` | yes | 0.3021 | 24.0 |
| `low-bun` / `low-twist` | no | 0.3152 | 28.0 |
| `dutch-braid` / `french-braid` | no | 0.3231 | 27.0 |
| `chignon` / `low-bun` | no | 0.4076 | 28.0 |
| `braided-bun` / `dutch-braid` | no | 0.6212 | 74.0 |
| `braided-bun` / `french-braid` | no | 0.659 | 67.0 |
| `chignon` / `french-braid` | no | 0.6965 | 65.0 |

## Parameter audit

- Checked 46 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The rest contact sheet and per-preset 2x2 sheets, each image profile's motion contact sheet and strips are the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and measured; per-preset rest sheets are 1280x720 (per-view box downscale; `--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 per view, and motion strip cells are 240x135; `--layout split` writes full-resolution rest frames instead. Styles differ in length, silhouette, wave/curl texture, tied/braid construction, baby hairs, hairline shaping and pigment.
- Back views: the round-28 centre-back root-routing limitation (a narrow centre-back parting/bald line on some free styles) remains; free styles are reviewed closed at the back. Tied/braided styles include interleaved plait geometry (crown-tie gather + 3-strand back braids for french/dutch, braid/braided-crown ridges, fishtail herringbone, fishtail-crown around the head, bubble-ponytail segments, braided-half-up, coils and wrap bands for buns/updos); wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair BSDF, not a separate material). These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + motion contact sheets/strips): style silhouettes, lengths and textures are distinct; hairline shaping (widow's peak, part width, irregularity) and baby hairs add a soft/irregular fringe at the hairline and temples; colour presets read as gradients/highlights; directional self-shadow and AO lower root/inner/back exposure. Known limits are reviewed on the sheets: some front-drape or fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a sparser crown/tail than a real ponytail, and `braided-crown`/`fishtail-crown` read as thick crown bands/plait ridges overall. Long styles no longer clip the bottom edge thanks to union auto-framing. No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or motion frames. The `high-ponytail` and `ponytail-wrap` rows show long flyaway strands at +0.5/+0.8 s (node/tip displacement up to ~0.68/0.48 m); these read as attached, windblown flyaways flagged informational `large_motion`, not detached or exploded hair, but are worth improving for those two styles. This is a human visual review, not an automated penetration detector.
- Gait profiles (`walk`/`jog`) are implemented in the CLI (`--motion-profile relaxed,walk,jog`, `gait_hair_physics` opt-in hook in `FemaleDemo`) as real authored `Walk`/`Jog` skeletal cycles played **in place**: root translation is stripped (no world translation/locomotion path), the body is posed by the published skeletal pose (no elastic skin solve), and each hair tick is solved against that pose with roots following the published head matrix (initial guide roots/orientation aligned to the gait t=0 targets; collider rebased with zero surface velocity; baseline gait t=0, root-drift bound 0.25 m). However the checked-in round-32 evidence includes only `relaxed`: a 120-tick `walk` probe on the default groom admitted (`t=1.0 s`), but the full 46-preset `relaxed+walk` run exceeded the round timebox (gait hair retries on curly/braided grooms made it ~3× slower than relaxed), and `jog` at 120 Hz failed at tick 57 (~0.47 s, `hair axial strain exceeds admission limit`). Gait is therefore a documented follow-up; the 1 s window is not a long walk/run, a wind-tunnel or a collision/intrusion test, and stability/continuity remain guide-node heuristics around the solver's contact admission, not a body-surface intersection query. The `relaxed` profile is the round-30 idle-clip gesture (head turn + arm/shoulder raise) with gravity and built-in sinusoidal air; `FemaleDemo` has no separate wind-gust or head-nod control, so those are not claimed.
- Auto-framed front/side/back cameras are fitted to the union of rest+all profile phase hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Solver/generator slow tests (`cargo test --locked -p voxy_demos --lib --features slow-tests ... -- --ignored`) cover every preset's contact admission/settle and the opt-in `gait_hair_physics` hook (authored-gait hair stepping); the gallery itself is an end-to-end preset/evidence check, not a substitute for those solver tests.
- Distinctness thresholds are floors just below the measured minima (margins reported above), not targets; they are asserted in tests with minimum margins (0.01 all/style, 0.02 variants). Related styles/colour variants are the closest pairs; re-tune the floors if those pairs change.
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO, self-shadow and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and `female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render`. Directional self-shadow is produced by the generator in the exposure/AO stream (so it reaches both paths as AO); `self_shadow_strength=0` reproduces the round-30 AO. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.

- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --motion-profile relaxed --motion-image-profiles relaxed`.
- Reproduce (parallel, as generated): `python3 tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profile relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid`.
