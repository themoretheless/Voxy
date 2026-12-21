# Procedural hair look-dev gallery (stylised, not photorealistic)

Deterministic offscreen Metal/wgpu **physically based look-dev** gallery of the hair preset library: 46 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, dynamics `motion`, motion profiles: `relaxed` (images for relaxed), framing `auto`. Rest views capture the canonical groom; motion profiles show the groom under real `FemaleDemo::advance` (relaxed idle gesture; authored in-place walk/jog gaits exist in the CLI but are not in the checked-in evidence — see limits); metrics, contact sheets, strips, provenance and this README are generated deterministically by `tools/render_hair_gallery.py`.

## Photorealism status and limits

- **Current output is stylised procedural look-dev on a CC0 mannequin — NOT photorealistic.** Hair uses a physically based fibre BSDF (Kajiya-Kay-style dual lobes, self-shadow AO, rim/sky light) and a Cosserat hair solver, but there is no photo-reference comparison, no real-photo validation and no measured photorealism claim. Treat contact sheets/strips as regression/look-dev evidence, not as evidence of photoreal quality; the sibling `rendering*` evidence carries BSDF calibration only.
- Residual visual defects in the round-38 ribbon review: round-35 multi-filament breakup, round-36/37 scalp/follicle stubble (5,600 clustered dark rootlets, 1.2–6 mm, 5–55°, 1–4 segments), tamed tips and narrower fringe roots remain. Round 38 adds a soft tip alpha/coverage fade (`1−0.85·smoothstep(0.90,1.0,arc)`), which removes hard stacked tabs but recedes visible ends (hair-mask coverage −8.7% on `soft-waves-macro-end`, −5.8% on `braid-macro-end`; ends ~7% frame height shorter), and six-sub-fibre gathered/braid math with wider lane phase/gap and highlight variation — visually subtle (v4→v5 macro MAD 0.97/255, 4.1% px >8; the braid still reads as a twisted ribbon bundle of three plaited bundles, not woven strands). The round-38 attempt to mitigate the dark crossing stroke (seam width boost retired, seam exposure lift `+0.55·seam·(1−ramp(t/0.10))`, seam root radius ×0.45) is NOT confirmed by the shipped v5 frames: core `<0.10` luma px chignon-macro-part 3572→4367 (+22%), braid-macro-part 2289→2778 (+21%), chignon-crown 470→526; broad `<0.20` 13229→10848 (crown 3640→2477); the same angular dark polyline remains (braid v5 thicker/longer) — the thick dark crossing arc is an unresolved defect and its true cause is unconfirmed/open. Flyaway restraint reduces input amplitude/direction but the visual change is subtle (v4→v5 macro MAD 0.93/255, 1.49% px >8; long straight criss-cross strips remain essentially unchanged; wisp displacement can reach ~1.38× amplitude). Remaining gaps: 5,600 stubs is a bounded rootlet layer, not millions of fibres — skin still shows between stubs and the widest partings remain more open than a dense real hairline; crown/whorl stubble is mostly hidden; thick dark crossing arc at the chignon/braid front parting (unresolved); braid still three plaited bundles (not woven); dark crown patches remain on `chignon`, `bubble-ponytail` and `sleek-long`; some fringe roots are still chunky; some flyaways remain straight; some tips still catch a light edge at grazing angles; thin end hooks, chunky braid/updo bundles, the simple neutral CC0 mannequin with no HDRI/wardrobe/advanced skin shading and no DOF, long flyaway strands on `high-ponytail`/`ponytail-wrap` at +0.5/+0.8 s, and the cropped close-up remain. The library is a consistent stylised look, not production-grade realism.
- Walk/jog gait motion profiles are implemented and tested in the CLI/tests, but the checked-in evidence is `relaxed` only: a 46-preset walk run exceeded the round timebox and 120 Hz jog failed admission at ~0.47 s on the default groom; gait is a documented follow-up, not a validated result here.

## Provenance

- Generated: 2026-12-21T05:31:20+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `bff0c94d17de67b636e1e93bc2c5eaa451658d7d`; working tree at generation: dirty (729 `git status --porcelain` lines, status sha256 `482036490a131c29…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `54dbe3689c10c441c7e247dc2951cab912c0b8404977b0c34499865d1a9f8672`.
- Build: `cargo build --locked --release -p voxy_app --example hair_gallery`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --rest-sheet-width 960 --mode both --dynamics-mode motion --motion-start 1.8 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --motion-profile relaxed --motion-image-profiles relaxed --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `816d7adcc23162a77e51398a726d8a10836c386ca35414d6a970eb5ac402c96e`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `582dbcf8789c0cb93e7618a5ae8846ab678aaffda7a027feda2d2794d59fd06a`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, `hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, `female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU resident fibres (`fiber_surface.rs`/`.wgsl`), `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`, `motion.rs`, `options.rs`, `outputs.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / `hair_gallery_compare.py`, and the parallel generation harness `render_hair_gallery_sharded.py`.
- Motion `relaxed` (relaxed_idle_clip): start 1.80 s, duration 1.00 s, 120 ticks x 0.00833 s; phases: +0.2s (t=2.00 s, tick 24), +0.5s (t=2.30 s, tick 60), +0.8s (t=2.60 s, tick 96), +1.0s (t=2.80 s, tick 120); gravity 9.81 m/s²; relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0); solver: FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled; stability is measured against the canonical rest groom; frames captured at all 4 views per phase, stored in the motion contact sheet and per-preset strips. CPU motion simulation total 849.6 s (host wall-clock sum over presets, parallel shards or single-process run; diagnostic only, not in deterministic metrics).
- Determinism: second render of a 6-preset determinism sample (`bob`, `curly`, `long-layers`, `braid`, `high-ponytail`, `french-braid`) compared 14 files (per-preset rest sheets, motion strips, metrics and thumbnails; global contact sheets/summary are compositions and were not re-rendered in the sample run): 7 files byte-identical, 6 PNG files within GPU pixel tolerance (5041 differing pixels across 3525048 pixels compared in those files, max channel delta 2/255; per-file stats in `provenance.json`), and no JSON file differs beyond tolerance. Numeric metrics are within tolerance (17 numeric field(s) differ, max delta 0.00059; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are byte-identical. Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; compact motion strips (240x135 body+hair downscales) allow up to 2% differing pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block averages by 1-2 levels; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; stability/continuity/guide values and geometry/parameter/file digests must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can jitter in thread reduction order over a 1 s concurrent run, which shifts a few body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). The residual is Metal/thread jitter on edge pixels between processes; tolerated deltas are listed in `provenance.json`.
- Parallel generation: evidence was rendered by `tools/render_hair_gallery_sharded.py` (sha256 `ee8000683b14df5fbea2648ef268decff13309af04ea7ad905e3e34ae39f1b66`) in 4 contiguous preset shards plus a concurrent determinism sample (`bob, curly, long-layers, braid, high-ponytail, french-braid`), then merged in preset order (metrics/thumbnails/sheets/strips copied, contact sheets stacked row-wise, provenance merged) and validated via the tool's `--skip-render` path. Command: `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`. Per-preset outputs, contact rows and metrics are identical to a single run; the one-shot command below reproduces the same outputs.

## Files

- `sheets/<preset>.png` — 960x540 per-preset rest 2x2 sheet (front, side, back, close-up; 480x270 per view, exact box downscale of the full-resolution 1920x1080 render). Sheets are compact for the preset-count/evidence-size budget; all metrics are computed on the full-resolution frames and `--layout split` stores full-resolution rest frames; `--rest-sheet-width 960` gives 960x540 sheets (480x270/view) and 1920 restores 960x540-per-view sheets. The round-38 checked-in evidence uses the compact 960x540/480x270-per-view layout: the sharded harness defaults to 960 and now forwards `--rest-sheet-width` to every shard and to the determinism sample. Earlier round-32/33 evidence was 1280x720 because the sample/shard rest-sheet-width was not forwarded (a forwarding bug, now fixed); provenance records the actual 960.
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `motion/relaxed/contact-sheet.png` — deterministic `relaxed` motion contact sheet: rows = presets, columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at 480x270 (240x135 per view).
- `motion/relaxed/strips/<preset>.png` — compact `relaxed` motion strip: rows = views (front/side/back/close-up), columns = phases, 240x135 cells (1038x566). Full-resolution phase frames are rendered and measured but not stored individually to keep the evidence compact.
- `metrics.json` — per-view rest + dynamics/per-profile motion metrics, shared camera/framing data, per-phase stability, continuity and file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 9.2 MiB (9.6 MB), metrics/thumbnails/summary/provenance 4.3 MiB (4.5 MB), motion/relaxed/contact-sheet.png 8.2 MiB (8.6 MB), motion/relaxed/strips/ 6.9 MiB (7.2 MB), sheets/ 6.7 MiB (7.0 MB); total 35.3 MiB (37.0 MB). Contact sheets dominate (one rest sheet plus one motion contact sheet per image profile, 46 rows at 1920 wide); per-preset rest sheets are compact 960x540 (480x270/view) and motion strips are small (1038x566); the checked-in round-38 sheets are compact 960x540/480x270-per-view (earlier 1280-wide sheets came from the harness forwarding bug now fixed).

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
| All pairs | 0.22 | 0.2435 | +0.0235 |
| Distinct styles | 0.22 | 0.2658 | +0.0458 |
| Same-style variants | 0.22 | 0.2435 | +0.0235 |

Closest pairs: `chignon`/`low-twist` (0.2435), `braided-crown`/`fishtail-crown` (0.2658), `dutch-braid`/`french-braid` (0.2779). The floors are `0.22/0.22/0.22`; margins are reported above and asserted in tests (>= 0.01 for all/style, >= 0.02 for variants). They are floors just below the measured minimums, not targets: if the closest pairs diverge, raise the floors; any near-duplicate preset still fails validation. Other gates: highlight clipping <= 0.05, mean hair luminance >= 0.006, hair coverage >= 0.004, rest minimum margin >= 16 px, head/shoulder box fill >= 0.40, height fraction 0.20–0.99.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.0984 | 0.0791 | 0.0795 | 0.1238 | 0.1007 | 0.2977 | 0.0007 | 0.00000 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.0881 | 0.0704 | 0.0862 | 0.2133 | 0.1412 | 0.3986 | 0.0000 | 0.00000 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.0851 | 0.0569 | 0.0824 | 0.2124 | 0.1949 | 0.4039 | 0.0010 | 0.00000 |
| `bob-with-bangs` | Каре с чёлкой | `bob` | 0.22 | 0.0971 | 0.0759 | 0.0898 | 0.1275 | 0.1370 | 0.3867 | 0.0015 | 0.00000 |
| `bob-with-curtain-bangs` | Каре с чёлкой-шторкой | `bob` | 0.23 | 0.0942 | 0.0688 | 0.0934 | 0.1194 | 0.1384 | 0.3816 | 0.0006 | 0.00000 |
| `bob` | Каре | `bob` | 0.21 | 0.0969 | 0.0841 | 0.0863 | 0.1342 | 0.1488 | 0.3885 | 0.0015 | 0.00000 |
| `braid` | Коса | `braid` | 0.52 | 0.0383 | 0.0312 | 0.0398 | 0.0693 | 0.2432 | 0.4102 | 0.0013 | 0.00001 |
| `braided-bun` | Коса-пучок | `braided-bun` | 0.46 | 0.0358 | 0.0395 | 0.0377 | 0.0495 | 0.1532 | 0.4109 | 0.0000 | 0.00000 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0460 | 0.0367 | 0.0340 | 0.0561 | 0.1153 | 0.4031 | 0.0000 | 0.00000 |
| `braided-half-up` | Полусобранная коса | `braided-half-up` | 0.56 | 0.0914 | 0.0640 | 0.0895 | 0.1839 | 0.1619 | 0.4078 | 0.0009 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.0914 | 0.0643 | 0.0853 | 0.1768 | 0.1528 | 0.4059 | 0.0004 | 0.00000 |
| `bubble-ponytail` | Пузырчатый хвост | `bubble-ponytail` | 0.46 | 0.0559 | 0.0460 | 0.0607 | 0.0754 | 0.2103 | 0.4154 | 0.0012 | 0.00000 |
| `chignon` | Шиньон | `chignon` | 0.48 | 0.0580 | 0.0469 | 0.0571 | 0.0739 | 0.2018 | 0.4104 | 0.0014 | 0.00001 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1115 | 0.0920 | 0.0941 | 0.1434 | 0.0972 | 0.3228 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0757 | 0.0440 | 0.0759 | 0.1499 | 0.1934 | 0.4035 | 0.0013 | 0.00000 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1081 | 0.0836 | 0.0961 | 0.1444 | 0.1439 | 0.3871 | 0.0014 | 0.00000 |
| `curly-pixie` | Кудрявый пикси | `curly` | 0.14 | 0.0623 | 0.0510 | 0.0519 | 0.0787 | 0.1432 | 0.3795 | 0.0011 | 0.00000 |
| `curly` | Кудри | `curly` | 0.34 | 0.1067 | 0.0905 | 0.0972 | 0.1431 | 0.1475 | 0.3945 | 0.0014 | 0.00000 |
| `dutch-braid` | Голландская коса | `dutch-braid` | 0.38 | 0.0511 | 0.0440 | 0.0513 | 0.0649 | 0.1867 | 0.4119 | 0.0015 | 0.00001 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0476 | 0.0387 | 0.0493 | 0.0819 | 0.2174 | 0.4052 | 0.0012 | 0.00001 |
| `fishtail-crown` | Корона-рыбий хвост | `fishtail-crown` | 0.42 | 0.0446 | 0.0356 | 0.0328 | 0.0559 | 0.1193 | 0.4021 | 0.0000 | 0.00000 |
| `french-braid` | Французская коса | `french-braid` | 0.42 | 0.0528 | 0.0441 | 0.0529 | 0.0689 | 0.1901 | 0.4112 | 0.0015 | 0.00000 |
| `half-up-bun` | Полусобранный пучок | `half-up-bun` | 0.52 | 0.1026 | 0.0745 | 0.1011 | 0.1968 | 0.1428 | 0.4026 | 0.0004 | 0.00000 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.0932 | 0.0696 | 0.0901 | 0.1859 | 0.1432 | 0.4039 | 0.0004 | 0.00000 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0394 | 0.0341 | 0.0425 | 0.0734 | 0.2412 | 0.4104 | 0.0013 | 0.00000 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0755 | 0.0440 | 0.0759 | 0.1498 | 0.1870 | 0.4035 | 0.0013 | 0.00000 |
| `lob` | Лоб | `lob` | 0.33 | 0.1181 | 0.0995 | 0.1121 | 0.1874 | 0.1233 | 0.3842 | 0.0002 | 0.00000 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0739 | 0.0367 | 0.0812 | 0.1567 | 0.2632 | 0.4055 | 0.0000 | 0.00000 |
| `long-layers` | Длинные каскадные пряди | `long-layered` | 0.60 | 0.0846 | 0.0631 | 0.0787 | 0.1865 | 0.1137 | 0.3807 | 0.0001 | 0.00000 |
| `loose-tendrils` | Пучок с локонами у лица | `loose-tendrils` | 0.46 | 0.0876 | 0.0755 | 0.0709 | 0.1204 | 0.1140 | 0.3849 | 0.0003 | 0.00000 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0549 | 0.0417 | 0.0525 | 0.0702 | 0.1962 | 0.4102 | 0.0015 | 0.00000 |
| `low-twist` | Низкий жгут | `chignon` | 0.44 | 0.0565 | 0.0441 | 0.0556 | 0.0727 | 0.2014 | 0.4112 | 0.0014 | 0.00000 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0709 | 0.0579 | 0.0623 | 0.0899 | 0.1471 | 0.3846 | 0.0013 | 0.00000 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0734 | 0.0433 | 0.0740 | 0.1468 | 0.2183 | 0.4049 | 0.0015 | 0.00000 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.0981 | 0.0679 | 0.0936 | 0.1756 | 0.1653 | 0.4131 | 0.0010 | 0.00000 |
| `ponytail-wrap` | Хвост с обмоткой | `high-ponytail` | 0.50 | 0.0436 | 0.0387 | 0.0471 | 0.0709 | 0.2290 | 0.4104 | 0.0013 | 0.00000 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.0920 | 0.0677 | 0.0874 | 0.1837 | 0.1944 | 0.4026 | 0.0011 | 0.00000 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.0926 | 0.0542 | 0.0972 | 0.1669 | 0.2231 | 0.4039 | 0.0012 | 0.00000 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0708 | 0.0418 | 0.0705 | 0.1429 | 0.2057 | 0.4035 | 0.0014 | 0.00000 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.0868 | 0.0586 | 0.0807 | 0.1719 | 0.1388 | 0.4055 | 0.0004 | 0.00000 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.0848 | 0.0584 | 0.0801 | 0.1851 | 0.2020 | 0.4035 | 0.0011 | 0.00000 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0601 | 0.0387 | 0.0397 | 0.0780 | 0.1066 | 0.4003 | 0.0000 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.0857 | 0.0582 | 0.0820 | 0.1874 | 0.2107 | 0.4039 | 0.0011 | 0.00000 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0646 | 0.0421 | 0.0660 | 0.1147 | 0.1297 | 0.4021 | 0.0001 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.0930 | 0.0789 | 0.0825 | 0.1276 | 0.1510 | 0.3880 | 0.0016 | 0.00000 |
| `wolf-cut` | Волчья стрижка | `wolf-cut` | 0.34 | 0.1213 | 0.0888 | 0.1094 | 0.1623 | 0.1732 | 0.3848 | 0.0013 | 0.00000 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |
|---|---|---|---:|---|---:|---:|---:|---|
| `afro-puff` | `610,109,1307,547` | 698 x 439 | 0.6656 | 627 x 394 | 0.6671 | 109 | 0.406 | — |
| `auburn-highlights` | `762,150,1162,790` | 401 x 641 | 0.7108 | 428 x 651 | 0.6417 | 150 | 0.594 | — |
| `beach-waves` | `770,131,1161,778` | 392 x 648 | 0.6950 | 415 x 653 | 0.6305 | 131 | 0.600 | — |
| `bob-with-bangs` | `722,189,1193,778` | 472 x 590 | 0.7228 | 460 x 568 | 0.7129 | 189 | 0.546 | — |
| `bob-with-curtain-bangs` | `738,197,1183,770` | 446 x 574 | 0.7632 | 485 x 589 | 0.6778 | 197 | 0.531 | — |
| `bob` | `717,189,1199,787` | 483 x 599 | 0.6946 | 439 x 552 | 0.7388 | 189 | 0.555 | — |
| `braid` | `818,190,1100,865` | 283 x 676 | 0.4147 | 271 x 739 | 0.4118 | 134 | 0.626 | — |
| `braided-bun` | `752,181,1166,477` | 415 x 297 | 0.6027 | 379 x 371 | 0.5558 | 111 | 0.275 | — |
| `braided-crown` | `696,170,1243,477` | 548 x 308 | 0.5650 | 490 x 260 | 0.5528 | 170 | 0.285 | — |
| `braided-half-up` | `772,134,1151,907` | 380 x 774 | 0.6445 | 367 x 819 | 0.6173 | 121 | 0.717 | — |
| `brown-to-blonde-ombre` | `774,153,1145,909` | 372 x 757 | 0.6732 | 342 x 769 | 0.6727 | 138 | 0.701 | — |
| `bubble-ponytail` | `762,182,1161,849` | 400 x 668 | 0.4339 | 371 x 761 | 0.4460 | 158 | 0.619 | — |
| `chignon` | `747,192,1168,636` | 422 x 445 | 0.6402 | 385 x 448 | 0.6867 | 192 | 0.412 | — |
| `coily-afro` | `595,122,1303,595` | 709 x 474 | 0.6879 | 625 x 441 | 0.7078 | 122 | 0.439 | — |
| `copper-red` | `760,164,1166,742` | 407 x 579 | 0.6660 | 392 x 586 | 0.6853 | 164 | 0.536 | — |
| `curly-fringe` | `712,165,1212,779` | 501 x 615 | 0.7274 | 475 x 590 | 0.7114 | 165 | 0.569 | — |
| `curly-pixie` | `709,169,1210,551` | 502 x 383 | 0.6722 | 470 x 357 | 0.6420 | 169 | 0.355 | — |
| `curly` | `711,188,1213,798` | 503 x 611 | 0.7198 | 477 x 601 | 0.7029 | 188 | 0.566 | — |
| `dutch-braid` | `742,195,1164,655` | 423 x 461 | 0.5431 | 414 x 471 | 0.5452 | 195 | 0.427 | — |
| `fishtail-braid` | `784,172,1130,848` | 347 x 677 | 0.4205 | 326 x 713 | 0.4396 | 172 | 0.627 | — |
| `fishtail-crown` | `695,186,1233,478` | 539 x 293 | 0.5851 | 476 x 262 | 0.5460 | 186 | 0.271 | — |
| `french-braid` | `747,196,1169,687` | 423 x 492 | 0.5266 | 399 x 497 | 0.5532 | 196 | 0.456 | — |
| `half-up-bun` | `759,97,1162,911` | 404 x 815 | 0.6461 | 374 x 859 | 0.6523 | 86 | 0.755 | — |
| `half-up` | `695,136,1075,905` | 381 x 770 | 0.6587 | 357 x 827 | 0.6332 | 115 | 0.713 | — |
| `high-ponytail` | `818,174,1101,849` | 284 x 676 | 0.4258 | 267 x 762 | 0.4331 | 154 | 0.626 | — |
| `jet-black` | `760,164,1166,742` | 407 x 579 | 0.6647 | 392 x 581 | 0.6912 | 164 | 0.536 | — |
| `lob` | `735,191,1185,936` | 451 x 746 | 0.7281 | 490 x 725 | 0.6541 | 141 | 0.691 | — |
| `long-curtain-bangs` | `800,146,1107,902` | 308 x 757 | 0.6570 | 340 x 783 | 0.6323 | 134 | 0.701 | — |
| `long-layers` | `788,141,1130,908` | 343 x 768 | 0.6658 | 332 x 781 | 0.6295 | 141 | 0.711 | — |
| `loose-tendrils` | `722,201,1182,808` | 461 x 608 | 0.6484 | 410 x 550 | 0.6524 | 201 | 0.563 | — |
| `low-bun` | `744,196,1164,616` | 421 x 421 | 0.6418 | 403 x 411 | 0.6570 | 196 | 0.390 | — |
| `low-twist` | `748,195,1165,635` | 418 x 441 | 0.6357 | 385 x 434 | 0.6896 | 195 | 0.408 | — |
| `pixie` | `648,170,1264,564` | 617 x 395 | 0.6036 | 575 x 390 | 0.5759 | 170 | 0.366 | — |
| `platinum-blonde` | `765,165,1165,737` | 401 x 573 | 0.6623 | 381 x 581 | 0.6930 | 165 | 0.531 | — |
| `platinum-roots` | `766,164,1163,907` | 398 x 744 | 0.6866 | 380 x 757 | 0.6747 | 137 | 0.689 | — |
| `ponytail-wrap` | `804,184,1115,838` | 312 x 655 | 0.4425 | 296 x 737 | 0.4481 | 168 | 0.606 | — |
| `salt-and-pepper` | `727,155,1160,885` | 434 x 731 | 0.6010 | 394 x 718 | 0.6407 | 155 | 0.677 | — |
| `side-swept-bangs` | `754,148,1166,914` | 413 x 767 | 0.6062 | 400 x 750 | 0.6722 | 140 | 0.710 | — |
| `silver-gray` | `764,165,1150,738` | 387 x 574 | 0.6612 | 379 x 571 | 0.6760 | 165 | 0.531 | — |
| `sleek-long` | `790,150,1144,914` | 355 x 765 | 0.6627 | 304 x 769 | 0.7158 | 141 | 0.708 | — |
| `soft-waves` | `747,158,1148,882` | 402 x 725 | 0.6035 | 358 x 702 | 0.6606 | 158 | 0.671 | — |
| `space-buns` | `654,102,1275,511` | 622 x 410 | 0.4886 | 488 x 311 | 0.5430 | 102 | 0.380 | — |
| `sun-kissed-balayage` | `760,156,1144,868` | 385 x 713 | 0.6473 | 360 x 711 | 0.6645 | 156 | 0.660 | — |
| `twin-tails` | `736,167,1225,895` | 490 x 729 | 0.3747 | 528 x 739 | 0.3507 | 150 | 0.675 | — |
| `wavy-bob` | `698,191,1216,740` | 519 x 550 | 0.6752 | 464 x 513 | 0.7186 | 191 | 0.509 | — |
| `wolf-cut` | `699,182,1228,864` | 530 x 683 | 0.6947 | 475 x 693 | 0.6890 | 182 | 0.632 | — |

All metrics are computed on full-resolution 1920x1080 frames before any downscale. Auto-framing changes scale between styles, so absolute pixel coverage/bbox values are not comparable across rows; rest and every image-profile phase within a row share one camera and are comparable.

## Motion and stability over time — `relaxed`

relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0). Profile mode `relaxed_idle_clip`, 120 ticks x 0.00833 s = 1.00 s, phases +0.2s, +0.5s, +0.8s, +1.0s.

| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|---|---|
| `afro-puff` | 4 | 0.0038–0.0061 / 0.0108 | 0.0373–0.0546 / 0.0780 | 0.0226–0.0301 / 0.0803 | 0.998–1.001 | 0.154 | 0.644 | settling | 0.0103->0.0031 (0.30) | — | 16158 / 134.7 |
| `auburn-highlights` | 4 | 0.0037–0.0060 / 0.0108 | 0.0785–0.0999 / 0.1482 | 0.0441–0.0540 / 0.1482 | 0.999–1.001 | 0.496 | 0.247 | settling | 0.0121->0.0056 (0.46) | — | 20318 / 169.3 |
| `beach-waves` | 4 | 0.0038–0.0061 / 0.0108 | 0.0543–0.0679 / 0.1585 | 0.0299–0.0370 / 0.1585 | 1.000–1.001 | 0.514 | 0.219 | settling | 0.0077->0.0037 (0.48) | — | 20598 / 171.7 |
| `bob-with-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0148–0.0197 / 0.1094 | 0.0104–0.0128 / 0.1094 | 0.999–1.001 | 0.252 | 0.496 | settling | 0.0024->0.0021 (0.87) | — | 17686 / 147.4 |
| `bob-with-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0107 | 0.0189–0.0248 / 0.1115 | 0.0119–0.0153 / 0.1115 | 0.998–1.001 | 0.249 | 0.518 | settling | 0.0041->0.0022 (0.53) | — | 16324 / 136.0 |
| `bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0118–0.0183 / 0.0462 | 0.0097–0.0120 / 0.0462 | 0.999–1.001 | 0.247 | 0.536 | active_motion | 0.0019->0.0023 (1.24) | — | 19297 / 160.8 |
| `braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0174–0.0203 / 0.0664 | 0.0085–0.0102 / 0.0664 | 0.997–1.005 | 0.410 | 0.333 | settling | 0.0030->0.0025 (0.84) | — | 26804 / 223.4 |
| `braided-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0801–0.1061 / 0.2716 | 0.0547–0.0724 / 0.2762 | 0.997–1.001 | 0.185 | 0.566 | settling | 0.0369->0.0038 (0.10) | — | 24757 / 206.3 |
| `braided-crown` | 4 | 0.0037–0.0060 / 0.0108 | 0.1398–0.2092 / 0.2810 | 0.0703–0.0950 / 0.2810 | 0.997–1.003 | 0.181 | 0.558 | settling | 0.0354->0.0056 (0.16) | — | 14295 / 119.1 |
| `braided-half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0202–0.0312 / 0.1500 | 0.0162–0.0211 / 0.1500 | 0.999–1.002 | 0.551 | 0.180 | settling | 0.0091->0.0027 (0.30) | — | 15023 / 125.2 |
| `brown-to-blonde-ombre` | 4 | 0.0037–0.0060 / 0.0106 | 0.0362–0.0404 / 0.1167 | 0.0184–0.0199 / 0.1167 | 1.000–1.005 | 0.556 | 0.176 | settling | 0.0105->0.0039 (0.37) | — | 16060 / 133.8 |
| `bubble-ponytail` | 4 | 0.0037–0.0060 / 0.0107 | 0.0414–0.0575 / 0.3034 | 0.0343–0.0398 / 0.3034 | 0.998–1.001 | 0.356 | 0.449 | settling | 0.0156->0.0030 (0.19) | — | 11242 / 93.7 |
| `chignon` | 4 | 0.0037–0.0060 / 0.0108 | 0.0796–0.0933 / 0.2047 | 0.0542–0.0608 / 0.2098 | 0.997–1.001 | 0.225 | 0.534 | settling | 0.0221->0.0031 (0.14) | — | 16538 / 137.8 |
| `coily-afro` | 4 | 0.0037–0.0060 / 0.0108 | 0.0407–0.0564 / 0.0776 | 0.0262–0.0338 / 0.0776 | 0.996–1.001 | 0.177 | 0.614 | settling | 0.0112->0.0048 (0.42) | — | 24129 / 201.1 |
| `copper-red` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 19096 / 159.1 |
| `curly-fringe` | 4 | 0.0038–0.0061 / 0.0108 | 0.0258–0.0287 / 0.1039 | 0.0172–0.0195 / 0.1039 | 0.997–1.000 | 0.281 | 0.478 | settling | 0.0052->0.0029 (0.56) | — | 18803 / 156.7 |
| `curly-pixie` | 4 | 0.0037–0.0060 / 0.0108 | 0.0157–0.0235 / 0.0577 | 0.0097–0.0144 / 0.0579 | 0.997–1.000 | 0.131 | 0.650 | settling | 0.0036->0.0015 (0.42) | — | 16544 / 137.9 |
| `curly` | 4 | 0.0037–0.0060 / 0.0108 | 0.0386–0.0426 / 0.1426 | 0.0258–0.0285 / 0.1472 | 0.997–1.000 | 0.280 | 0.492 | settling | 0.0078->0.0041 (0.52) | — | 21889 / 182.4 |
| `dutch-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0492–0.0715 / 0.2086 | 0.0294–0.0412 / 0.2086 | 0.998–1.001 | 0.182 | 0.571 | settling | 0.0177->0.0015 (0.09) | — | 34737 / 289.5 |
| `fishtail-braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0497–0.0681 / 0.1415 | 0.0426–0.0474 / 0.1415 | 0.997–1.002 | 0.384 | 0.364 | settling | 0.0179->0.0023 (0.13) | — | 15334 / 127.8 |
| `fishtail-crown` | 4 | 0.0037–0.0060 / 0.0107 | 0.1367–0.2093 / 0.2875 | 0.0694–0.0965 / 0.2875 | 0.999–1.001 | 0.184 | 0.551 | settling | 0.0375->0.0051 (0.14) | — | 15579 / 129.8 |
| `french-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0429–0.0679 / 0.2195 | 0.0275–0.0406 / 0.2195 | 0.997–1.001 | 0.199 | 0.554 | settling | 0.0181->0.0033 (0.18) | — | 31108 / 259.2 |
| `half-up-bun` | 4 | 0.0038–0.0061 / 0.0108 | 0.0249–0.0357 / 0.2143 | 0.0193–0.0253 / 0.2261 | 0.997–1.002 | 0.500 | 0.232 | settling | 0.0113->0.0022 (0.19) | — | 22406 / 186.7 |
| `half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0229–0.0321 / 0.3657 | 0.0201–0.0235 / 0.3657 | 0.999–1.001 | 0.549 | 0.183 | settling | 0.0121->0.0028 (0.23) | — | 43002 / 358.4 |
| `high-ponytail` | 4 | 0.0037–0.0060 / 0.0108 | 0.0093–0.0111 / 0.1275 | 0.0058–0.0068 / 0.1275 | 0.998–1.005 | 0.398 | 0.341 | settling | 0.0039->0.0030 (0.77) | — | 22668 / 188.9 |
| `jet-black` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 17150 / 142.9 |
| `lob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0109–0.0198 / 0.0544 | 0.0123–0.0154 / 0.0544 | 1.000–1.001 | 0.327 | 0.418 | settling | 0.0054->0.0016 (0.29) | — | 20496 / 170.8 |
| `long-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0108 | 0.0382–0.0458 / 0.1615 | 0.0206–0.0228 / 0.1615 | 0.996–1.001 | 0.594 | 0.138 | settling | 0.0087->0.0032 (0.37) | — | 22765 / 189.7 |
| `long-layers` | 4 | 0.0038–0.0061 / 0.0108 | 0.0368–0.0454 / 0.1386 | 0.0209–0.0224 / 0.1386 | 1.000–1.001 | 0.626 | 0.112 | settling | 0.0110->0.0038 (0.35) | — | 16675 / 139.0 |
| `loose-tendrils` | 4 | 0.0037–0.0060 / 0.0107 | 0.0360–0.0472 / 0.1949 | 0.0264–0.0327 / 0.1963 | 0.999–1.000 | 0.216 | 0.528 | settling | 0.0106->0.0022 (0.21) | — | 10319 / 86.0 |
| `low-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0802–0.0926 / 0.2244 | 0.0524–0.0572 / 0.2272 | 0.994–1.001 | 0.203 | 0.546 | settling | 0.0222->0.0040 (0.18) | — | 15206 / 126.7 |
| `low-twist` | 4 | 0.0038–0.0061 / 0.0108 | 0.0807–0.0924 / 0.2494 | 0.0532–0.0581 / 0.2494 | 0.998–1.002 | 0.240 | 0.534 | settling | 0.0202->0.0031 (0.15) | — | 15899 / 132.5 |
| `pixie` | 4 | 0.0038–0.0061 / 0.0107 | 0.0184–0.0272 / 0.0647 | 0.0104–0.0154 / 0.0647 | 1.000–1.000 | 0.143 | 0.642 | settling | 0.0031->0.0018 (0.59) | — | 15314 / 127.6 |
| `platinum-blonde` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 17525 / 146.0 |
| `platinum-roots` | 4 | 0.0037–0.0060 / 0.0108 | 0.0238–0.0343 / 0.1175 | 0.0156–0.0178 / 0.1175 | 1.000–1.001 | 0.494 | 0.246 | settling | 0.0092->0.0030 (0.33) | — | 18512 / 154.3 |
| `ponytail-wrap` | 4 | 0.0038–0.0061 / 0.0108 | 0.0083–0.0101 / 0.0668 | 0.0052–0.0063 / 0.0668 | 0.998–1.008 | 0.345 | 0.395 | settling | 0.0026->0.0023 (0.89) | — | 18696 / 155.8 |
| `salt-and-pepper` | 4 | 0.0038–0.0061 / 0.0108 | 0.0222–0.0266 / 0.1119 | 0.0151–0.0163 / 0.1412 | 1.000–1.001 | 0.427 | 0.315 | settling | 0.0060->0.0018 (0.29) | — | 14291 / 119.1 |
| `side-swept-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0307 / 0.1276 | 0.0151–0.0170 / 0.1276 | 0.999–1.001 | 0.432 | 0.303 | settling | 0.0062->0.0019 (0.30) | — | 16802 / 140.0 |
| `silver-gray` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 13999 / 116.7 |
| `sleek-long` | 4 | 0.0037–0.0060 / 0.0106 | 0.0401–0.0520 / 0.1093 | 0.0208–0.0226 / 0.1093 | 1.000–1.001 | 0.613 | 0.126 | settling | 0.0118->0.0039 (0.33) | — | 22165 / 184.7 |
| `soft-waves` | 4 | 0.0037–0.0060 / 0.0107 | 0.0288–0.0373 / 0.1298 | 0.0186–0.0196 / 0.1445 | 1.000–1.002 | 0.508 | 0.230 | settling | 0.0078->0.0023 (0.30) | — | 16079 / 134.0 |
| `space-buns` | 4 | 0.0038–0.0061 / 0.0108 | 0.0604–0.0638 / 0.2984 | 0.0428–0.0451 / 0.2984 | 0.998–1.005 | 0.192 | 0.542 | settling | 0.0157->0.0034 (0.21) | — | 16272 / 135.6 |
| `sun-kissed-balayage` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0367 / 0.1251 | 0.0187–0.0198 / 0.1422 | 1.000–1.002 | 0.526 | 0.210 | settling | 0.0081->0.0025 (0.31) | — | 15490 / 129.1 |
| `twin-tails` | 4 | 0.0038–0.0061 / 0.0108 | 0.0269–0.0334 / 0.2041 | 0.0222–0.0239 / 0.2041 | 0.999–1.008 | 0.409 | 0.346 | settling | 0.0096->0.0030 (0.32) | — | 12735 / 106.1 |
| `wavy-bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0146–0.0214 / 0.0552 | 0.0108–0.0131 / 0.0552 | 0.999–1.001 | 0.198 | 0.554 | settling | 0.0025->0.0017 (0.68) | — | 6959 / 58.0 |
| `wolf-cut` | 4 | 0.0038–0.0060 / 0.0108 | 0.0161–0.0208 / 0.0817 | 0.0128–0.0144 / 0.0817 | 0.998–1.000 | 0.296 | 0.464 | settling | 0.0044->0.0017 (0.38) | — | 5903 / 49.2 |

Stability columns report the range of per-phase means and the worst-phase maximum against the profile baseline (canonical rest for relaxed; gait t=0 groom for walk/jog; per-phase values in `metrics.json`/`summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are continuity heuristics (see Method). Motion ms / step ms are host wall-clock diagnostics (not in deterministic metrics), not real-time display FPS.
- Per-phase flags: none (no stability, visual or framing flags on any phase).

## Frames and motion deltas — `relaxed`

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |
|---|---|---:|---:|---|---|---:|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 109 | 0.406 | 152 | 0.399–0.404 | -0.0128->-0.0081 | -0.0038->-0.0007 |
| `auburn-highlights` | 1.28/1.40/1.35/0.79 | 150 | 0.594 | 111 | 0.705–0.742 | +0.0255->+0.0221 | -0.0095->-0.0210 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 131 | 0.600 | 123 | 0.726–0.760 | +0.0299->+0.0231 | +0.0068->+0.0135 |
| `bob-with-bangs` | 0.89/1.01/0.96/0.80 | 189 | 0.546 | 196 | 0.541–0.550 | -0.0017->-0.0021 | +0.0017->+0.0016 |
| `bob-with-curtain-bangs` | 0.89/1.01/0.96/0.81 | 197 | 0.531 | 204 | 0.528–0.531 | +0.0014->+0.0016 | -0.0023->-0.0021 |
| `bob` | 0.89/1.01/0.96/0.79 | 189 | 0.555 | 196 | 0.545–0.550 | -0.0027->-0.0030 | +0.0011->+0.0006 |
| `braid` | 1.12/1.24/1.19/0.82 | 134 | 0.626 | 127 | 0.644–0.653 | +0.0006->+0.0006 | +0.0049->+0.0041 |
| `braided-bun` | 0.89/1.01/0.96/0.82 | 111 | 0.275 | 158 | 0.394–0.519 | +0.0202->+0.0486 | +0.0549->+0.0442 |
| `braided-crown` | 0.89/1.01/0.96/0.81 | 170 | 0.285 | 195 | 0.415–0.506 | +0.0357->+0.0515 | -0.0528->-0.0576 |
| `braided-half-up` | 1.40/1.52/1.47/0.79 | 121 | 0.717 | 121 | 0.714–0.721 | +0.0037->+0.0065 | -0.0085->-0.0116 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 138 | 0.701 | 120 | 0.741–0.746 | +0.0142->+0.0149 | -0.0011->-0.0100 |
| `bubble-ponytail` | 0.91/1.03/0.98/0.81 | 158 | 0.619 | 140 | 0.623–0.632 | +0.0108->+0.0446 | +0.0133->-0.0077 |
| `chignon` | 0.89/1.01/0.96/0.81 | 192 | 0.412 | 192 | 0.556–0.561 | +0.0279->+0.0461 | +0.0054->-0.0144 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 122 | 0.439 | 158 | 0.460–0.469 | -0.0143->-0.0084 | -0.0154->-0.0134 |
| `copper-red` | 1.13/1.25/1.20/0.81 | 164 | 0.536 | 167 | 0.541–0.548 | -0.0003->+0.0009 | +0.0049->+0.0023 |
| `curly-fringe` | 0.89/1.01/0.96/0.79 | 165 | 0.569 | 180 | 0.619–0.640 | +0.0065->+0.0044 | +0.0086->+0.0098 |
| `curly-pixie` | 0.89/1.01/0.96/0.82 | 169 | 0.355 | 175 | 0.362–0.364 | -0.0011->-0.0006 | +0.0064->+0.0066 |
| `curly` | 0.89/1.01/0.96/0.81 | 188 | 0.566 | 201 | 0.603–0.606 | +0.0040->+0.0017 | -0.0087->-0.0080 |
| `dutch-braid` | 0.89/1.01/0.96/0.82 | 195 | 0.427 | 195 | 0.457–0.476 | +0.0115->+0.0239 | +0.0246->+0.0156 |
| `fishtail-braid` | 1.06/1.18/1.13/0.82 | 172 | 0.627 | 126 | 0.662–0.669 | +0.0212->+0.0343 | +0.0263->+0.0357 |
| `fishtail-crown` | 0.89/1.01/0.96/0.80 | 186 | 0.271 | 195 | 0.410–0.507 | +0.0367->+0.0550 | -0.0493->-0.0538 |
| `french-braid` | 0.89/1.01/0.96/0.81 | 196 | 0.456 | 192 | 0.478–0.514 | +0.0186->+0.0279 | +0.0094->+0.0091 |
| `half-up-bun` | 1.31/1.43/1.38/0.79 | 86 | 0.755 | 103 | 0.736–0.744 | +0.0039->+0.0060 | -0.0073->-0.0085 |
| `half-up` | 1.40/1.52/1.47/0.79 | 115 | 0.713 | 87 | 0.715–0.728 | +0.0052->+0.0071 | -0.0076->-0.0090 |
| `high-ponytail` | 1.11/1.23/1.18/0.82 | 154 | 0.626 | 152 | 0.631–0.645 | +0.0012->+0.0010 | +0.0063->+0.0061 |
| `jet-black` | 1.13/1.25/1.20/0.81 | 164 | 0.536 | 167 | 0.537–0.548 | -0.0003->+0.0010 | +0.0048->+0.0026 |
| `lob` | 0.97/1.09/1.04/0.79 | 141 | 0.691 | 125 | 0.700–0.707 | +0.0012->+0.0009 | -0.0205->-0.0241 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 134 | 0.701 | 129 | 0.693–0.704 | +0.0059->+0.0031 | -0.0115->-0.0109 |
| `long-layers` | 1.53/1.65/1.60/0.79 | 141 | 0.711 | 123 | 0.755–0.756 | +0.0138->+0.0156 | +0.0090->+0.0041 |
| `loose-tendrils` | 0.89/1.01/0.96/0.79 | 201 | 0.563 | 202 | 0.560–0.567 | +0.0092->+0.0095 | -0.0005->+0.0050 |
| `low-bun` | 0.89/1.01/0.96/0.80 | 196 | 0.390 | 196 | 0.517–0.554 | +0.0298->+0.0409 | +0.0007->-0.0150 |
| `low-twist` | 0.89/1.01/0.96/0.80 | 195 | 0.408 | 196 | 0.527–0.579 | +0.0283->+0.0443 | +0.0045->-0.0214 |
| `pixie` | 0.89/1.01/0.96/0.82 | 170 | 0.366 | 174 | 0.374–0.380 | -0.0025->-0.0007 | +0.0142->+0.0143 |
| `platinum-blonde` | 1.13/1.25/1.20/0.81 | 165 | 0.531 | 167 | 0.536–0.541 | +0.0001->+0.0013 | +0.0062->+0.0041 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 137 | 0.689 | 122 | 0.718–0.734 | +0.0148->+0.0155 | -0.0093->-0.0144 |
| `ponytail-wrap` | 1.01/1.13/1.08/0.82 | 168 | 0.606 | 155 | 0.602–0.620 | +0.0004->+0.0012 | +0.0054->+0.0052 |
| `salt-and-pepper` | 1.16/1.28/1.23/0.79 | 155 | 0.677 | 139 | 0.700–0.710 | +0.0073->+0.0096 | +0.0080->+0.0035 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 140 | 0.710 | 131 | 0.703–0.711 | +0.0060->+0.0045 | -0.0073->-0.0057 |
| `silver-gray` | 1.13/1.25/1.20/0.81 | 165 | 0.531 | 168 | 0.535–0.543 | -0.0003->+0.0006 | +0.0058->+0.0037 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 141 | 0.708 | 120 | 0.739–0.747 | +0.0140->+0.0138 | -0.0114->-0.0152 |
| `soft-waves` | 1.31/1.43/1.38/0.79 | 158 | 0.671 | 137 | 0.713–0.723 | +0.0122->+0.0160 | +0.0051->+0.0021 |
| `space-buns` | 0.89/1.01/0.96/0.81 | 102 | 0.380 | 132 | 0.469–0.618 | +0.0255->+0.0395 | -0.0215->-0.0234 |
| `sun-kissed-balayage` | 1.35/1.47/1.42/0.79 | 156 | 0.660 | 139 | 0.711–0.721 | +0.0129->+0.0155 | +0.0018->-0.0022 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 150 | 0.675 | 136 | 0.669–0.682 | +0.0246->+0.0238 | +0.0349->+0.0483 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 191 | 0.509 | 196 | 0.508–0.510 | -0.0031->-0.0037 | +0.0002->+0.0001 |
| `wolf-cut` | 0.89/1.01/0.96/0.80 | 182 | 0.632 | 146 | 0.631–0.649 | +0.0019->+0.0030 | +0.0026->+0.0044 |

Rest and every phase of every image profile share identical cameras (validated per preset), so margins, height fractions and coverage/luminance deltas are directly comparable within a row. Coverage deltas are phase minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. For gait profiles the rest frame is the canonical rest groom while phases are posed by the in-place gait, so coverage deltas also include body/head pose changes; stability/continuity use the gait t=0 baseline instead. Across different styles cameras differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and all four views are in `metrics.json`/`summary.json`.

## Distinctness

- Unique `style` archetypes: 29; presets: 46; pairs: 1035.
- Closest pair overall: `chignon` vs `low-twist` — mean abs thumbnail diff 0.2435 (max 21.0).
- Closest distinct-style pair: `braided-crown` (`braided-crown`) vs `fishtail-crown` (`fishtail-crown`) — mean abs diff 0.2658.
- Closest same-style variant pair: `chignon` vs `low-twist` — mean abs diff 0.2435.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `chignon` / `low-twist` | yes | 0.2435 | 21.0 |
| `braided-crown` / `fishtail-crown` | no | 0.2658 | 14.0 |
| `dutch-braid` / `french-braid` | no | 0.2779 | 23.0 |
| `low-bun` / `low-twist` | no | 0.2873 | 25.0 |
| `chignon` / `low-bun` | no | 0.365 | 25.0 |
| `braided-bun` / `dutch-braid` | no | 0.5751 | 70.0 |
| `braided-bun` / `french-braid` | no | 0.6062 | 64.0 |
| `chignon` / `french-braid` | no | 0.6134 | 51.0 |

## Parameter audit

- Checked 46 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The rest contact sheet and per-preset 2x2 sheets, each image profile's motion contact sheet and strips are the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and measured; per-preset rest sheets are 960x540 (per-view box downscale; `--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 per view, and motion strip cells are 240x135; `--layout split` writes full-resolution rest frames instead. Styles differ in length, silhouette, wave/curl texture, tied/braid construction, baby hairs, hairline shaping and pigment.
- Back views: the round-28 centre-back root-routing limitation (a narrow centre-back parting/bald line on some free styles) remains; free styles are reviewed closed at the back. Tied/braided styles include interleaved plait geometry (crown-tie gather + 3-strand back braids for french/dutch, braid/braided-crown ridges, fishtail herringbone, fishtail-crown around the head, bubble-ponytail segments, braided-half-up, coils and wrap bands for buns/updos); wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair BSDF, not a separate material). These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + motion contact sheets/strips): style silhouettes, lengths and textures are distinct; hairline shaping (widow's peak, part width, irregularity) and baby hairs add a soft/irregular fringe at the hairline and temples; round-35 multi-filament ribbons add 2/3/4 sub-fibre lobes with thin gaps, per-filament exposure/tint/tangent jitter and soft edges (seed hashes only rest pigment, so the pattern is identical across poses/frames), plus rootlet lobes, dark follicle stipple and a gathered crown/tie root-width boost; round-36/37 scalp/follicle stubble geometry (5,600 short dark rootlet stubs in 1–3 clusters, 1.2–6 mm, 0.11–0.5 mm, 5–55°, 1–4 segments, concentrated at the parting seam and crown/whorl, attached to posed guide roots as tiny ribbon strips) fills the bare parting centre of chignon/bubble-ponytail/sleek-long; round-37 tamed trims (±19% tip width, darker tip pigment/exposure) and narrowed short-fringe roots (feather 0.26, cap 0.86); round-38 adds a soft tip alpha fade over the last 10% of arc (ends fade; coverage trade-off −8.7%/−5.8%, visible ends ~7% shorter), six-sub-fibre gathered/braid math (subtle: v4→v5 MAD 0.97/255, 4.1% px >8; still a twisted ribbon bundle), an attempted seam-stroke mitigation (seam width boost retired + seam exposure lift + seam root thinning) that the shipped v5 frames do NOT show as a reduction — dark core px increased (+22% chignon-macro-part, +21% braid-macro-part) and the thick dark crossing arc remains unresolved — and flyaway restraint (input amplitude/direction reduced; visual change subtle, MAD 0.93/255, straight criss-cross strips remain). Remaining visual gaps: stubble is sparse (skin still shows between stubs; widest partings more open than a dense real hairline), crown/whorl stubble mostly hidden, thick dark crossing arc at the chignon/braid front parting (unresolved), braid still three plaited bundles (not truly woven), crown patches on chignon/bubble-ponytail/sleek-long, sparse flyaways, some grazing-angle tip glow, and `high-ponytail`/`ponytail-wrap` long flyaway strands at +0.5/+0.8 s. Known limits are reviewed on the sheets: some front-drape or fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a sparser crown/tail than a real ponytail, and `braided-crown`/`fishtail-crown` read as thick crown bands/plait ridges overall. Long styles no longer clip the bottom edge thanks to union auto-framing. No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or motion frames. The `high-ponytail` and `ponytail-wrap` rows show long flyaway strands at +0.5/+0.8 s (node/tip displacement up to ~0.68/0.48 m); these read as attached, windblown flyaways flagged informational `large_motion`, not detached or exploded hair, but are worth improving for those two styles. This is a human visual review, not an automated penetration detector.
- Gait profiles (`walk`/`jog`) are implemented in the CLI (`--motion-profile relaxed,walk,jog`, `gait_hair_physics` opt-in hook in `FemaleDemo`) as real authored `Walk`/`Jog` skeletal cycles played **in place**: root translation is stripped (no world translation/locomotion path), the body is posed by the published skeletal pose (no elastic skin solve), and each hair tick is solved against that pose with roots following the published head matrix (initial guide roots/orientation aligned to the gait t=0 targets; collider rebased with zero surface velocity; baseline gait t=0, root-drift bound 0.25 m). However the checked-in round-38 evidence includes only `relaxed`: a 120-tick `walk` probe on the default groom admitted (`t=1.0 s`), but the full 46-preset `relaxed+walk` run exceeded the round timebox (gait hair retries on curly/braided grooms made it ~3× slower than relaxed), and `jog` at 120 Hz failed at tick 57 (~0.47 s, `hair axial strain exceeds admission limit`). Gait is therefore a documented follow-up; the 1 s window is not a long walk/run, a wind-tunnel or a collision/intrusion test, and stability/continuity remain guide-node heuristics around the solver's contact admission, not a body-surface intersection query. The `relaxed` profile is the round-30 idle-clip gesture (head turn + arm/shoulder raise) with gravity and built-in sinusoidal air; `FemaleDemo` has no separate wind-gust or head-nod control, so those are not claimed.
- Auto-framed front/side/back cameras are fitted to the union of rest+all profile phase hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Solver/generator slow tests (`cargo test --locked -p voxy_demos --lib --features slow-tests ... -- --ignored`) cover every preset's contact admission/settle and the opt-in `gait_hair_physics` hook (authored-gait hair stepping); the gallery itself is an end-to-end preset/evidence check, not a substitute for those solver tests.
- Distinctness thresholds are floors just below the measured minima (margins reported above), not targets; they are asserted in tests with minimum margins (0.01 all/style, 0.02 variants). Related styles/colour variants are the closest pairs; re-tune the floors if those pairs change.
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO, self-shadow and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and `female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render`. Directional self-shadow is produced by the generator in the exposure/AO stream (so it reaches both paths as AO); `self_shadow_strength=0` reproduces the round-30 AO. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.

- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism --rest-sheet-width 960 --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --motion-profile relaxed --motion-image-profiles relaxed`.
- Reproduce (parallel, as generated): `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`.
