# Procedural hair look-dev gallery (stylised, not photorealistic)

Deterministic offscreen Metal/wgpu **physically based look-dev** gallery of the hair preset library: 46 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, dynamics `motion`, motion profiles: `relaxed` (images for relaxed), framing `auto`. Rest views capture the canonical groom; motion profiles show the groom under real `FemaleDemo::advance` (relaxed idle gesture; authored in-place walk/jog gaits exist in the CLI but are not in the checked-in evidence — see limits); metrics, contact sheets, strips, provenance and this README are generated deterministically by `tools/render_hair_gallery.py`.

## Photorealism status and limits

- **Current output is stylised procedural look-dev on a CC0 mannequin — NOT photorealistic.** Hair uses a physically based fibre BSDF (Kajiya-Kay-style dual lobes, self-shadow AO, rim/sky light) and a Cosserat hair solver, but there is no photo-reference comparison, no real-photo validation and no measured photorealism claim. Treat contact sheets/strips as regression/look-dev evidence, not as evidence of photoreal quality; the sibling `rendering*` evidence carries BSDF calibration only.
- Residual visual defects in the round-36 ribbon review: round-35 multi-filament breakup (2/3/4 sub-fibres with thin gaps, per-filament exposure/tint/tangent/normal jitter, soft edges) and rootlet stipple remain, and round-36 adds a dedicated scalp/follicle stubble layer (3,400 short dark rootlet stubs sampled on the actual scalp mesh, concentrated on the parting seam and crown/whorl, attached to posed guide roots and emitted as tiny ribbon strips). The bare parting centre of `chignon`/`bubble-ponytail`/`sleek-long` now reads as stippled follicle stubble/short rootlets instead of clean pink scalp. Remaining gaps: 3,400 stubs is a bounded rootlet layer, not millions of fibres, so skin still shows between stubs and the widest partings remain more open than a real dense hairline; crown/whorl stubble is sparse and mostly hidden; dark crown patches remain on `chignon`, `bubble-ponytail` and `sleek-long`; some fringe roots are still chunky; flyaways are sparse; the staggered/split tips can read as pale, frosted or forked ribbons at the ends (`soft-waves-detail`, `curly-detail`) rather than real split ends; thin end hooks on some long styles; chunky braid/updo bundles (plaits read as bundled tubes, not individually woven strands); the studio look is a simple neutral CC0 mannequin with no HDRI, wardrobe, advanced skin shading or depth of field; long flyaway strands on `high-ponytail`/`ponytail-wrap` at +0.5/+0.8 s; close-up is a cropped detail view. The library is a consistent stylised look, not production-grade realism.
- Walk/jog gait motion profiles are implemented and tested in the CLI/tests, but the checked-in evidence is `relaxed` only: a 46-preset walk run exceeded the round timebox and 120 Hz jog failed admission at ~0.47 s on the default groom; gait is a documented follow-up, not a validated result here.

## Provenance

- Generated: 2026-12-21T04:25:51+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `7af9993ac8c9f1a0c35ad44d573b07f087ac3243`; working tree at generation: dirty (695 `git status --porcelain` lines, status sha256 `39e5a8f4990d1148…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `0da7c701f135a291a8b7829f8d6abcd78104a38324ba0e0b9f20bdbd439ad366`.
- Build: `cargo build --locked --release -p voxy_app --example hair_gallery`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --rest-sheet-width 960 --mode both --dynamics-mode motion --motion-start 1.8 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --motion-profile relaxed --motion-image-profiles relaxed --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `ee80d651a0a141c29caedce6a451bfe30da3ec21abe36813ef83a153fa21d591`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `582dbcf8789c0cb93e7618a5ae8846ab678aaffda7a027feda2d2794d59fd06a`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, `hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, `female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU resident fibres (`fiber_surface.rs`/`.wgsl`), `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`, `motion.rs`, `options.rs`, `outputs.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / `hair_gallery_compare.py`, and the parallel generation harness `render_hair_gallery_sharded.py`.
- Motion `relaxed` (relaxed_idle_clip): start 1.80 s, duration 1.00 s, 120 ticks x 0.00833 s; phases: +0.2s (t=2.00 s, tick 24), +0.5s (t=2.30 s, tick 60), +0.8s (t=2.60 s, tick 96), +1.0s (t=2.80 s, tick 120); gravity 9.81 m/s²; relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0); solver: FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled; stability is measured against the canonical rest groom; frames captured at all 4 views per phase, stored in the motion contact sheet and per-preset strips. CPU motion simulation total 842.7 s (host wall-clock sum over presets, parallel shards or single-process run; diagnostic only, not in deterministic metrics).
- Determinism: second render of a 6-preset determinism sample (`bob`, `curly`, `long-layers`, `braid`, `high-ponytail`, `french-braid`) compared 14 files (per-preset rest sheets, motion strips, metrics and thumbnails; global contact sheets/summary are compositions and were not re-rendered in the sample run): 7 files byte-identical, 6 PNG files within GPU pixel tolerance (5014 differing pixels across 3525048 pixels compared in those files, max channel delta 2/255; per-file stats in `provenance.json`), and no JSON file differs beyond tolerance. Numeric metrics are within tolerance (26 numeric field(s) differ, max delta 0.00362; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are byte-identical. Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; compact motion strips (240x135 body+hair downscales) allow up to 2% differing pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block averages by 1-2 levels; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; stability/continuity/guide values and geometry/parameter/file digests must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can jitter in thread reduction order over a 1 s concurrent run, which shifts a few body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). The residual is Metal/thread jitter on edge pixels between processes; tolerated deltas are listed in `provenance.json`.
- Parallel generation: evidence was rendered by `tools/render_hair_gallery_sharded.py` (sha256 `ee8000683b14df5fbea2648ef268decff13309af04ea7ad905e3e34ae39f1b66`) in 4 contiguous preset shards plus a concurrent determinism sample (`bob, curly, long-layers, braid, high-ponytail, french-braid`), then merged in preset order (metrics/thumbnails/sheets/strips copied, contact sheets stacked row-wise, provenance merged) and validated via the tool's `--skip-render` path. Command: `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`. Per-preset outputs, contact rows and metrics are identical to a single run; the one-shot command below reproduces the same outputs.

## Files

- `sheets/<preset>.png` — 960x540 per-preset rest 2x2 sheet (front, side, back, close-up; 480x270 per view, exact box downscale of the full-resolution 1920x1080 render). Sheets are compact for the preset-count/evidence-size budget; all metrics are computed on the full-resolution frames and `--layout split` stores full-resolution rest frames; `--rest-sheet-width 960` gives 960x540 sheets (480x270/view) and 1920 restores 960x540-per-view sheets. The round-36 checked-in evidence uses the compact 960x540/480x270-per-view layout: the sharded harness defaults to 960 and now forwards `--rest-sheet-width` to every shard and to the determinism sample. Earlier round-32/33 evidence was 1280x720 because the sample/shard rest-sheet-width was not forwarded (a forwarding bug, now fixed); provenance records the actual 960.
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `motion/relaxed/contact-sheet.png` — deterministic `relaxed` motion contact sheet: rows = presets, columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at 480x270 (240x135 per view).
- `motion/relaxed/strips/<preset>.png` — compact `relaxed` motion strip: rows = views (front/side/back/close-up), columns = phases, 240x135 cells (1038x566). Full-resolution phase frames are rendered and measured but not stored individually to keep the evidence compact.
- `metrics.json` — per-view rest + dynamics/per-profile motion metrics, shared camera/framing data, per-phase stability, continuity and file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 9.2 MiB (9.6 MB), metrics/thumbnails/summary/provenance 4.3 MiB (4.5 MB), motion/relaxed/contact-sheet.png 8.3 MiB (8.7 MB), motion/relaxed/strips/ 6.9 MiB (7.2 MB), sheets/ 6.7 MiB (7.0 MB); total 35.3 MiB (37.1 MB). Contact sheets dominate (one rest sheet plus one motion contact sheet per image profile, 46 rows at 1920 wide); per-preset rest sheets are compact 960x540 (480x270/view) and motion strips are small (1038x566); the checked-in round-36 sheets are compact 960x540/480x270-per-view (earlier 1280-wide sheets came from the harness forwarding bug now fixed).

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
| All pairs | 0.22 | 0.2455 | +0.0255 |
| Distinct styles | 0.22 | 0.2674 | +0.0474 |
| Same-style variants | 0.22 | 0.2455 | +0.0255 |

Closest pairs: `chignon`/`low-twist` (0.2455), `braided-crown`/`fishtail-crown` (0.2674), `dutch-braid`/`french-braid` (0.2788). The floors are `0.22/0.22/0.22`; margins are reported above and asserted in tests (>= 0.01 for all/style, >= 0.02 for variants). They are floors just below the measured minimums, not targets: if the closest pairs diverge, raise the floors; any near-duplicate preset still fails validation. Other gates: highlight clipping <= 0.05, mean hair luminance >= 0.006, hair coverage >= 0.004, rest minimum margin >= 16 px, head/shoulder box fill >= 0.40, height fraction 0.20–0.99.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.0985 | 0.0791 | 0.0797 | 0.1239 | 0.1011 | 0.2987 | 0.0007 | 0.00000 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.0892 | 0.0708 | 0.0864 | 0.2133 | 0.1436 | 0.3986 | 0.0000 | 0.00000 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.0858 | 0.0573 | 0.0826 | 0.2124 | 0.1962 | 0.4039 | 0.0010 | 0.00000 |
| `bob-with-bangs` | Каре с чёлкой | `bob` | 0.22 | 0.0965 | 0.0757 | 0.0892 | 0.1267 | 0.1358 | 0.3867 | 0.0015 | 0.00000 |
| `bob-with-curtain-bangs` | Каре с чёлкой-шторкой | `bob` | 0.23 | 0.0937 | 0.0687 | 0.0926 | 0.1187 | 0.1368 | 0.3816 | 0.0006 | 0.00000 |
| `bob` | Каре | `bob` | 0.21 | 0.0964 | 0.0836 | 0.0858 | 0.1335 | 0.1484 | 0.3883 | 0.0015 | 0.00000 |
| `braid` | Коса | `braid` | 0.52 | 0.0390 | 0.0317 | 0.0407 | 0.0697 | 0.2439 | 0.4102 | 0.0013 | 0.00001 |
| `braided-bun` | Коса-пучок | `braided-bun` | 0.46 | 0.0358 | 0.0397 | 0.0375 | 0.0494 | 0.1519 | 0.4109 | 0.0000 | 0.00000 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0458 | 0.0366 | 0.0339 | 0.0560 | 0.1150 | 0.4035 | 0.0000 | 0.00000 |
| `braided-half-up` | Полусобранная коса | `braided-half-up` | 0.56 | 0.0925 | 0.0656 | 0.0898 | 0.1840 | 0.1643 | 0.4078 | 0.0009 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.0923 | 0.0663 | 0.0855 | 0.1769 | 0.1538 | 0.4059 | 0.0004 | 0.00000 |
| `bubble-ponytail` | Пузырчатый хвост | `bubble-ponytail` | 0.46 | 0.0572 | 0.0473 | 0.0614 | 0.0765 | 0.2126 | 0.4154 | 0.0012 | 0.00000 |
| `chignon` | Шиньон | `chignon` | 0.48 | 0.0581 | 0.0470 | 0.0570 | 0.0738 | 0.2005 | 0.4104 | 0.0014 | 0.00001 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1117 | 0.0920 | 0.0941 | 0.1433 | 0.0975 | 0.3232 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0750 | 0.0440 | 0.0751 | 0.1488 | 0.1917 | 0.4035 | 0.0013 | 0.00000 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1075 | 0.0830 | 0.0954 | 0.1437 | 0.1449 | 0.3871 | 0.0014 | 0.00000 |
| `curly-pixie` | Кудрявый пикси | `curly` | 0.14 | 0.0621 | 0.0508 | 0.0518 | 0.0785 | 0.1438 | 0.3795 | 0.0011 | 0.00000 |
| `curly` | Кудри | `curly` | 0.34 | 0.1062 | 0.0900 | 0.0967 | 0.1426 | 0.1479 | 0.3945 | 0.0014 | 0.00000 |
| `dutch-braid` | Голландская коса | `dutch-braid` | 0.38 | 0.0517 | 0.0448 | 0.0515 | 0.0655 | 0.1866 | 0.4112 | 0.0015 | 0.00001 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0483 | 0.0397 | 0.0496 | 0.0823 | 0.2176 | 0.4052 | 0.0012 | 0.00001 |
| `fishtail-crown` | Корона-рыбий хвост | `fishtail-crown` | 0.42 | 0.0444 | 0.0355 | 0.0327 | 0.0557 | 0.1190 | 0.4021 | 0.0000 | 0.00000 |
| `french-braid` | Французская коса | `french-braid` | 0.42 | 0.0534 | 0.0449 | 0.0534 | 0.0693 | 0.1900 | 0.4109 | 0.0015 | 0.00000 |
| `half-up-bun` | Полусобранный пучок | `half-up-bun` | 0.52 | 0.1029 | 0.0762 | 0.1010 | 0.1967 | 0.1438 | 0.4026 | 0.0004 | 0.00000 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.0945 | 0.0717 | 0.0903 | 0.1858 | 0.1458 | 0.4039 | 0.0004 | 0.00000 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0397 | 0.0353 | 0.0431 | 0.0740 | 0.2409 | 0.4104 | 0.0013 | 0.00000 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0748 | 0.0440 | 0.0752 | 0.1488 | 0.1849 | 0.4035 | 0.0013 | 0.00000 |
| `lob` | Лоб | `lob` | 0.33 | 0.1190 | 0.0995 | 0.1130 | 0.1877 | 0.1249 | 0.3851 | 0.0002 | 0.00000 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0752 | 0.0376 | 0.0813 | 0.1567 | 0.2640 | 0.4055 | 0.0001 | 0.00000 |
| `long-layers` | Длинные каскадные пряди | `long-layered` | 0.60 | 0.0852 | 0.0647 | 0.0788 | 0.1865 | 0.1150 | 0.3807 | 0.0001 | 0.00000 |
| `loose-tendrils` | Пучок с локонами у лица | `loose-tendrils` | 0.46 | 0.0882 | 0.0760 | 0.0716 | 0.1211 | 0.1150 | 0.3846 | 0.0003 | 0.00000 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0550 | 0.0418 | 0.0525 | 0.0701 | 0.1950 | 0.4102 | 0.0015 | 0.00000 |
| `low-twist` | Низкий жгут | `chignon` | 0.44 | 0.0566 | 0.0441 | 0.0554 | 0.0726 | 0.2000 | 0.4112 | 0.0014 | 0.00000 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0712 | 0.0580 | 0.0626 | 0.0902 | 0.1485 | 0.3850 | 0.0012 | 0.00000 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0725 | 0.0432 | 0.0730 | 0.1454 | 0.2175 | 0.4052 | 0.0015 | 0.00000 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.0991 | 0.0696 | 0.0938 | 0.1756 | 0.1667 | 0.4131 | 0.0010 | 0.00000 |
| `ponytail-wrap` | Хвост с обмоткой | `high-ponytail` | 0.50 | 0.0444 | 0.0401 | 0.0478 | 0.0722 | 0.2289 | 0.4104 | 0.0012 | 0.00000 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.0906 | 0.0673 | 0.0857 | 0.1839 | 0.1933 | 0.4026 | 0.0011 | 0.00000 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.0931 | 0.0551 | 0.0972 | 0.1669 | 0.2233 | 0.4039 | 0.0012 | 0.00000 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0701 | 0.0418 | 0.0692 | 0.1416 | 0.2035 | 0.4035 | 0.0014 | 0.00000 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.0877 | 0.0603 | 0.0811 | 0.1719 | 0.1393 | 0.4055 | 0.0004 | 0.00000 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.0842 | 0.0584 | 0.0793 | 0.1858 | 0.2016 | 0.4038 | 0.0011 | 0.00000 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0599 | 0.0386 | 0.0397 | 0.0778 | 0.1056 | 0.4004 | 0.0000 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.0854 | 0.0585 | 0.0814 | 0.1880 | 0.2113 | 0.4039 | 0.0011 | 0.00000 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0656 | 0.0432 | 0.0667 | 0.1153 | 0.1328 | 0.4021 | 0.0002 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.0926 | 0.0785 | 0.0821 | 0.1271 | 0.1504 | 0.3883 | 0.0016 | 0.00000 |
| `wolf-cut` | Волчья стрижка | `wolf-cut` | 0.34 | 0.1209 | 0.0884 | 0.1094 | 0.1618 | 0.1745 | 0.3848 | 0.0013 | 0.00000 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |
|---|---|---|---:|---|---:|---:|---:|---|
| `afro-puff` | `611,109,1307,547` | 697 x 439 | 0.6678 | 627 x 397 | 0.6641 | 109 | 0.406 | — |
| `auburn-highlights` | `763,150,1161,797` | 399 x 648 | 0.7157 | 424 x 668 | 0.6324 | 150 | 0.600 | — |
| `beach-waves` | `771,131,1158,798` | 388 x 668 | 0.6863 | 413 x 662 | 0.6262 | 131 | 0.619 | — |
| `bob-with-bangs` | `722,189,1193,787` | 472 x 599 | 0.7075 | 487 x 577 | 0.6581 | 189 | 0.555 | — |
| `bob-with-curtain-bangs` | `736,197,1182,771` | 447 x 575 | 0.7562 | 483 x 603 | 0.6595 | 197 | 0.532 | — |
| `bob` | `717,189,1199,790` | 483 x 602 | 0.6871 | 490 x 558 | 0.6510 | 189 | 0.557 | — |
| `braid` | `818,190,1100,892` | 283 x 703 | 0.4060 | 271 x 768 | 0.4053 | 105 | 0.651 | — |
| `braided-bun` | `752,183,1166,477` | 415 x 295 | 0.6064 | 379 x 370 | 0.5545 | 112 | 0.273 | — |
| `braided-crown` | `696,171,1243,477` | 548 x 307 | 0.5643 | 490 x 260 | 0.5514 | 171 | 0.284 | — |
| `braided-half-up` | `772,134,1150,921` | 379 x 788 | 0.6420 | 367 x 835 | 0.6075 | 121 | 0.730 | — |
| `brown-to-blonde-ombre` | `775,153,1145,926` | 371 x 774 | 0.6666 | 342 x 785 | 0.6601 | 122 | 0.717 | — |
| `bubble-ponytail` | `762,183,1160,871` | 399 x 689 | 0.4311 | 371 x 785 | 0.4374 | 137 | 0.638 | — |
| `chignon` | `747,192,1168,636` | 422 x 445 | 0.6419 | 385 x 448 | 0.6849 | 192 | 0.412 | — |
| `coily-afro` | `595,122,1303,605` | 709 x 484 | 0.6747 | 624 x 444 | 0.7046 | 122 | 0.448 | — |
| `copper-red` | `760,164,1185,748` | 426 x 585 | 0.6241 | 445 x 592 | 0.5915 | 164 | 0.542 | — |
| `curly-fringe` | `712,165,1212,787` | 501 x 623 | 0.7143 | 475 x 599 | 0.6955 | 165 | 0.577 | — |
| `curly-pixie` | `711,169,1211,553` | 501 x 385 | 0.6675 | 470 x 359 | 0.6364 | 169 | 0.356 | — |
| `curly` | `710,188,1213,800` | 504 x 613 | 0.7125 | 483 x 604 | 0.6871 | 188 | 0.568 | — |
| `dutch-braid` | `742,195,1164,664` | 423 x 470 | 0.5397 | 414 x 488 | 0.5284 | 195 | 0.435 | — |
| `fishtail-braid` | `784,172,1130,856` | 347 x 685 | 0.4211 | 326 x 728 | 0.4332 | 159 | 0.634 | — |
| `fishtail-crown` | `695,187,1233,476` | 539 x 290 | 0.5891 | 475 x 260 | 0.5499 | 187 | 0.269 | — |
| `french-braid` | `747,196,1169,692` | 423 x 497 | 0.5265 | 399 x 507 | 0.5472 | 196 | 0.460 | — |
| `half-up-bun` | `761,97,1161,920` | 401 x 824 | 0.6456 | 374 x 878 | 0.6378 | 87 | 0.763 | — |
| `half-up` | `695,136,1074,924` | 380 x 789 | 0.6535 | 357 x 844 | 0.6218 | 115 | 0.731 | — |
| `high-ponytail` | `818,174,1101,860` | 284 x 687 | 0.4224 | 267 x 770 | 0.4344 | 146 | 0.636 | — |
| `jet-black` | `760,163,1185,748` | 426 x 586 | 0.6215 | 434 x 592 | 0.6067 | 163 | 0.543 | — |
| `lob` | `735,191,1185,953` | 451 x 763 | 0.7173 | 488 x 743 | 0.6461 | 123 | 0.706 | — |
| `long-curtain-bangs` | `800,146,1108,929` | 309 x 784 | 0.6436 | 340 x 797 | 0.6219 | 120 | 0.726 | — |
| `long-layers` | `788,141,1129,923` | 342 x 783 | 0.6598 | 331 x 783 | 0.6306 | 139 | 0.725 | — |
| `loose-tendrils` | `723,201,1182,816` | 460 x 616 | 0.6455 | 410 x 558 | 0.6494 | 201 | 0.570 | — |
| `low-bun` | `744,196,1164,616` | 421 x 421 | 0.6438 | 403 x 411 | 0.6570 | 196 | 0.390 | — |
| `low-twist` | `747,195,1165,631` | 419 x 437 | 0.6408 | 385 x 434 | 0.6869 | 195 | 0.405 | — |
| `pixie` | `648,170,1264,571` | 617 x 402 | 0.5948 | 575 x 395 | 0.5716 | 170 | 0.372 | — |
| `platinum-blonde` | `763,165,1185,748` | 423 x 584 | 0.6088 | 421 x 582 | 0.6177 | 165 | 0.541 | — |
| `platinum-roots` | `769,163,1161,925` | 393 x 763 | 0.6853 | 380 x 770 | 0.6650 | 124 | 0.706 | — |
| `ponytail-wrap` | `804,184,1115,844` | 312 x 661 | 0.4462 | 296 x 756 | 0.4430 | 149 | 0.612 | — |
| `salt-and-pepper` | `723,155,1176,904` | 454 x 750 | 0.5520 | 393 x 721 | 0.6268 | 155 | 0.694 | — |
| `side-swept-bangs` | `755,148,1170,926` | 416 x 779 | 0.5959 | 398 x 750 | 0.6750 | 140 | 0.721 | — |
| `silver-gray` | `763,165,1184,748` | 422 x 584 | 0.5898 | 389 x 583 | 0.6328 | 165 | 0.541 | — |
| `sleek-long` | `790,150,1144,927` | 355 x 778 | 0.6584 | 304 x 782 | 0.7070 | 128 | 0.720 | — |
| `soft-waves` | `749,158,1148,870` | 400 x 713 | 0.6120 | 357 x 718 | 0.6418 | 158 | 0.660 | — |
| `space-buns` | `654,102,1274,511` | 621 x 410 | 0.4882 | 488 x 311 | 0.5420 | 102 | 0.380 | — |
| `sun-kissed-balayage` | `761,155,1145,879` | 385 x 725 | 0.6344 | 360 x 713 | 0.6577 | 155 | 0.671 | — |
| `twin-tails` | `736,167,1225,906` | 490 x 740 | 0.3754 | 528 x 759 | 0.3453 | 130 | 0.685 | — |
| `wavy-bob` | `698,191,1216,744` | 519 x 554 | 0.6681 | 464 x 525 | 0.6986 | 191 | 0.513 | — |
| `wolf-cut` | `699,182,1228,874` | 530 x 693 | 0.6825 | 478 x 696 | 0.6819 | 182 | 0.642 | — |

All metrics are computed on full-resolution 1920x1080 frames before any downscale. Auto-framing changes scale between styles, so absolute pixel coverage/bbox values are not comparable across rows; rest and every image-profile phase within a row share one camera and are comparable.

## Motion and stability over time — `relaxed`

relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0). Profile mode `relaxed_idle_clip`, 120 ticks x 0.00833 s = 1.00 s, phases +0.2s, +0.5s, +0.8s, +1.0s.

| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|---|---|
| `afro-puff` | 4 | 0.0038–0.0061 / 0.0108 | 0.0373–0.0546 / 0.0780 | 0.0226–0.0301 / 0.0803 | 0.998–1.001 | 0.154 | 0.644 | settling | 0.0103->0.0031 (0.30) | — | 15869 / 132.2 |
| `auburn-highlights` | 4 | 0.0037–0.0060 / 0.0108 | 0.0785–0.0999 / 0.1482 | 0.0441–0.0540 / 0.1482 | 0.999–1.001 | 0.496 | 0.247 | settling | 0.0121->0.0056 (0.46) | — | 19286 / 160.7 |
| `beach-waves` | 4 | 0.0038–0.0061 / 0.0108 | 0.0543–0.0679 / 0.1585 | 0.0299–0.0370 / 0.1585 | 1.000–1.001 | 0.514 | 0.219 | settling | 0.0077->0.0037 (0.48) | — | 20381 / 169.8 |
| `bob-with-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0148–0.0197 / 0.1094 | 0.0104–0.0128 / 0.1094 | 0.999–1.001 | 0.252 | 0.496 | settling | 0.0024->0.0021 (0.87) | — | 16833 / 140.3 |
| `bob-with-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0107 | 0.0189–0.0248 / 0.1115 | 0.0119–0.0153 / 0.1115 | 0.998–1.001 | 0.249 | 0.518 | settling | 0.0041->0.0022 (0.53) | — | 16222 / 135.2 |
| `bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0118–0.0183 / 0.0462 | 0.0097–0.0120 / 0.0462 | 0.999–1.001 | 0.247 | 0.536 | active_motion | 0.0019->0.0023 (1.24) | — | 16116 / 134.3 |
| `braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0174–0.0203 / 0.0664 | 0.0085–0.0102 / 0.0664 | 0.997–1.005 | 0.410 | 0.333 | settling | 0.0030->0.0025 (0.84) | — | 21899 / 182.5 |
| `braided-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0801–0.1061 / 0.2716 | 0.0547–0.0724 / 0.2762 | 0.997–1.001 | 0.185 | 0.566 | settling | 0.0369->0.0038 (0.10) | — | 26347 / 219.6 |
| `braided-crown` | 4 | 0.0037–0.0060 / 0.0108 | 0.1398–0.2092 / 0.2810 | 0.0703–0.0950 / 0.2810 | 0.997–1.003 | 0.181 | 0.558 | settling | 0.0354->0.0056 (0.16) | — | 11919 / 99.3 |
| `braided-half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0202–0.0312 / 0.1500 | 0.0162–0.0211 / 0.1500 | 0.999–1.002 | 0.551 | 0.180 | settling | 0.0091->0.0027 (0.30) | — | 15938 / 132.8 |
| `brown-to-blonde-ombre` | 4 | 0.0037–0.0060 / 0.0106 | 0.0362–0.0404 / 0.1167 | 0.0184–0.0199 / 0.1167 | 1.000–1.005 | 0.556 | 0.176 | settling | 0.0105->0.0039 (0.37) | — | 19003 / 158.4 |
| `bubble-ponytail` | 4 | 0.0037–0.0060 / 0.0107 | 0.0414–0.0575 / 0.3034 | 0.0343–0.0398 / 0.3034 | 0.998–1.001 | 0.356 | 0.449 | settling | 0.0156->0.0030 (0.19) | — | 12152 / 101.3 |
| `chignon` | 4 | 0.0037–0.0060 / 0.0108 | 0.0796–0.0933 / 0.2047 | 0.0542–0.0608 / 0.2098 | 0.997–1.001 | 0.225 | 0.534 | settling | 0.0221->0.0031 (0.14) | — | 16997 / 141.6 |
| `coily-afro` | 4 | 0.0037–0.0060 / 0.0108 | 0.0407–0.0564 / 0.0776 | 0.0262–0.0338 / 0.0776 | 0.996–1.001 | 0.177 | 0.614 | settling | 0.0112->0.0048 (0.42) | — | 23997 / 200.0 |
| `copper-red` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 18940 / 157.8 |
| `curly-fringe` | 4 | 0.0038–0.0061 / 0.0108 | 0.0258–0.0287 / 0.1039 | 0.0172–0.0195 / 0.1039 | 0.997–1.000 | 0.281 | 0.478 | settling | 0.0052->0.0029 (0.56) | — | 17924 / 149.4 |
| `curly-pixie` | 4 | 0.0037–0.0060 / 0.0108 | 0.0157–0.0235 / 0.0577 | 0.0097–0.0144 / 0.0579 | 0.997–1.000 | 0.131 | 0.650 | settling | 0.0036->0.0015 (0.42) | — | 16049 / 133.7 |
| `curly` | 4 | 0.0037–0.0060 / 0.0108 | 0.0386–0.0426 / 0.1426 | 0.0258–0.0285 / 0.1472 | 0.997–1.000 | 0.280 | 0.492 | settling | 0.0078->0.0041 (0.52) | — | 21582 / 179.8 |
| `dutch-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0492–0.0715 / 0.2086 | 0.0294–0.0412 / 0.2086 | 0.998–1.001 | 0.182 | 0.571 | settling | 0.0177->0.0015 (0.09) | — | 35685 / 297.4 |
| `fishtail-braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0497–0.0681 / 0.1415 | 0.0426–0.0474 / 0.1415 | 0.997–1.002 | 0.384 | 0.364 | settling | 0.0179->0.0023 (0.13) | — | 13938 / 116.2 |
| `fishtail-crown` | 4 | 0.0037–0.0060 / 0.0107 | 0.1367–0.2093 / 0.2875 | 0.0694–0.0965 / 0.2875 | 0.999–1.001 | 0.184 | 0.551 | settling | 0.0375->0.0051 (0.14) | — | 15877 / 132.3 |
| `french-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0429–0.0679 / 0.2195 | 0.0275–0.0406 / 0.2195 | 0.997–1.001 | 0.199 | 0.554 | settling | 0.0181->0.0033 (0.18) | — | 31488 / 262.4 |
| `half-up-bun` | 4 | 0.0038–0.0061 / 0.0108 | 0.0249–0.0357 / 0.2143 | 0.0193–0.0253 / 0.2261 | 0.997–1.002 | 0.500 | 0.232 | settling | 0.0113->0.0022 (0.19) | — | 23097 / 192.5 |
| `half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0229–0.0321 / 0.3657 | 0.0201–0.0235 / 0.3657 | 0.999–1.001 | 0.549 | 0.183 | settling | 0.0121->0.0028 (0.23) | — | 42444 / 353.7 |
| `high-ponytail` | 4 | 0.0037–0.0060 / 0.0108 | 0.0093–0.0111 / 0.1275 | 0.0058–0.0068 / 0.1275 | 0.998–1.005 | 0.398 | 0.341 | settling | 0.0039->0.0030 (0.77) | — | 22283 / 185.7 |
| `jet-black` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 16834 / 140.3 |
| `lob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0109–0.0198 / 0.0544 | 0.0123–0.0154 / 0.0544 | 1.000–1.001 | 0.327 | 0.418 | settling | 0.0054->0.0016 (0.29) | — | 20115 / 167.6 |
| `long-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0108 | 0.0382–0.0458 / 0.1615 | 0.0206–0.0228 / 0.1615 | 0.996–1.001 | 0.594 | 0.138 | settling | 0.0087->0.0032 (0.37) | — | 23666 / 197.2 |
| `long-layers` | 4 | 0.0038–0.0061 / 0.0108 | 0.0368–0.0454 / 0.1386 | 0.0209–0.0224 / 0.1386 | 1.000–1.001 | 0.626 | 0.112 | settling | 0.0110->0.0038 (0.35) | — | 17076 / 142.3 |
| `loose-tendrils` | 4 | 0.0037–0.0060 / 0.0107 | 0.0360–0.0472 / 0.1949 | 0.0264–0.0327 / 0.1963 | 0.999–1.000 | 0.216 | 0.528 | settling | 0.0106->0.0022 (0.21) | — | 11061 / 92.2 |
| `low-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0802–0.0926 / 0.2244 | 0.0524–0.0572 / 0.2272 | 0.994–1.001 | 0.203 | 0.546 | settling | 0.0222->0.0040 (0.18) | — | 16238 / 135.3 |
| `low-twist` | 4 | 0.0038–0.0061 / 0.0108 | 0.0807–0.0924 / 0.2494 | 0.0532–0.0581 / 0.2494 | 0.998–1.002 | 0.240 | 0.534 | settling | 0.0202->0.0031 (0.15) | — | 18134 / 151.1 |
| `pixie` | 4 | 0.0038–0.0061 / 0.0107 | 0.0184–0.0272 / 0.0647 | 0.0104–0.0154 / 0.0647 | 1.000–1.000 | 0.143 | 0.642 | settling | 0.0031->0.0018 (0.59) | — | 15418 / 128.5 |
| `platinum-blonde` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 16497 / 137.5 |
| `platinum-roots` | 4 | 0.0037–0.0060 / 0.0108 | 0.0238–0.0343 / 0.1175 | 0.0156–0.0178 / 0.1175 | 1.000–1.001 | 0.494 | 0.246 | settling | 0.0092->0.0030 (0.33) | — | 18275 / 152.3 |
| `ponytail-wrap` | 4 | 0.0038–0.0061 / 0.0108 | 0.0083–0.0101 / 0.0668 | 0.0052–0.0063 / 0.0668 | 0.998–1.008 | 0.345 | 0.395 | settling | 0.0026->0.0023 (0.89) | — | 19275 / 160.6 |
| `salt-and-pepper` | 4 | 0.0038–0.0061 / 0.0108 | 0.0222–0.0266 / 0.1119 | 0.0151–0.0163 / 0.1412 | 1.000–1.001 | 0.427 | 0.315 | settling | 0.0060->0.0018 (0.29) | — | 15056 / 125.5 |
| `side-swept-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0307 / 0.1276 | 0.0151–0.0170 / 0.1276 | 0.999–1.001 | 0.432 | 0.303 | settling | 0.0062->0.0019 (0.30) | — | 16579 / 138.2 |
| `silver-gray` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 16239 / 135.3 |
| `sleek-long` | 4 | 0.0037–0.0060 / 0.0106 | 0.0401–0.0520 / 0.1093 | 0.0208–0.0226 / 0.1093 | 1.000–1.001 | 0.613 | 0.126 | settling | 0.0118->0.0039 (0.33) | — | 21015 / 175.1 |
| `soft-waves` | 4 | 0.0037–0.0060 / 0.0107 | 0.0288–0.0373 / 0.1298 | 0.0186–0.0196 / 0.1445 | 1.000–1.002 | 0.508 | 0.230 | settling | 0.0078->0.0023 (0.30) | — | 15042 / 125.3 |
| `space-buns` | 4 | 0.0038–0.0061 / 0.0108 | 0.0604–0.0638 / 0.2984 | 0.0428–0.0451 / 0.2984 | 0.998–1.005 | 0.192 | 0.542 | settling | 0.0157->0.0034 (0.21) | — | 15253 / 127.1 |
| `sun-kissed-balayage` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0367 / 0.1251 | 0.0187–0.0198 / 0.1422 | 1.000–1.002 | 0.526 | 0.210 | settling | 0.0081->0.0025 (0.31) | — | 14049 / 117.1 |
| `twin-tails` | 4 | 0.0038–0.0061 / 0.0108 | 0.0269–0.0334 / 0.2041 | 0.0222–0.0239 / 0.2041 | 0.999–1.008 | 0.409 | 0.346 | settling | 0.0096->0.0030 (0.32) | — | 11563 / 96.3 |
| `wavy-bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0146–0.0214 / 0.0552 | 0.0108–0.0131 / 0.0552 | 0.999–1.001 | 0.198 | 0.554 | settling | 0.0025->0.0017 (0.68) | — | 7122 / 59.4 |
| `wolf-cut` | 4 | 0.0038–0.0060 / 0.0108 | 0.0161–0.0208 / 0.0817 | 0.0128–0.0144 / 0.0817 | 0.998–1.000 | 0.296 | 0.464 | settling | 0.0044->0.0017 (0.38) | — | 5880 / 49.0 |

Stability columns report the range of per-phase means and the worst-phase maximum against the profile baseline (canonical rest for relaxed; gait t=0 groom for walk/jog; per-phase values in `metrics.json`/`summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are continuity heuristics (see Method). Motion ms / step ms are host wall-clock diagnostics (not in deterministic metrics), not real-time display FPS.
- Per-phase flags: none (no stability, visual or framing flags on any phase).

## Frames and motion deltas — `relaxed`

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |
|---|---|---:|---:|---|---|---:|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 109 | 0.406 | 152 | 0.400–0.404 | -0.0128->-0.0081 | -0.0034->-0.0003 |
| `auburn-highlights` | 1.28/1.40/1.35/0.79 | 150 | 0.600 | 102 | 0.718–0.756 | +0.0258->+0.0220 | -0.0105->-0.0206 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 131 | 0.619 | 118 | 0.735–0.768 | +0.0302->+0.0232 | +0.0057->+0.0137 |
| `bob-with-bangs` | 0.89/1.01/0.96/0.80 | 189 | 0.555 | 196 | 0.550–0.606 | -0.0014->-0.0019 | +0.0019->+0.0018 |
| `bob-with-curtain-bangs` | 0.89/1.01/0.96/0.81 | 197 | 0.532 | 204 | 0.531–0.534 | +0.0015->+0.0016 | -0.0023->-0.0019 |
| `bob` | 0.89/1.01/0.96/0.79 | 189 | 0.557 | 196 | 0.555–0.561 | -0.0025->-0.0028 | +0.0011->+0.0006 |
| `braid` | 1.12/1.24/1.19/0.82 | 105 | 0.651 | 98 | 0.667–0.671 | +0.0007->+0.0007 | +0.0049->+0.0038 |
| `braided-bun` | 0.89/1.01/0.96/0.82 | 112 | 0.273 | 158 | 0.390–0.517 | +0.0205->+0.0483 | +0.0553->+0.0449 |
| `braided-crown` | 0.89/1.01/0.96/0.81 | 171 | 0.284 | 195 | 0.411–0.513 | +0.0357->+0.0518 | -0.0530->-0.0566 |
| `braided-half-up` | 1.40/1.52/1.47/0.79 | 121 | 0.730 | 108 | 0.731–0.737 | +0.0037->+0.0064 | -0.0086->-0.0118 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 122 | 0.717 | 96 | 0.759–0.769 | +0.0155->+0.0161 | +0.0007->-0.0080 |
| `bubble-ponytail` | 0.91/1.03/0.98/0.81 | 137 | 0.638 | 122 | 0.647–0.656 | +0.0113->+0.0476 | +0.0135->-0.0065 |
| `chignon` | 0.89/1.01/0.96/0.81 | 192 | 0.412 | 192 | 0.553–0.557 | +0.0276->+0.0460 | +0.0055->-0.0145 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 122 | 0.448 | 158 | 0.462–0.472 | -0.0142->-0.0085 | -0.0147->-0.0129 |
| `copper-red` | 1.13/1.25/1.20/0.81 | 164 | 0.542 | 167 | 0.586–0.620 | -0.0003->+0.0010 | +0.0050->+0.0029 |
| `curly-fringe` | 0.89/1.01/0.96/0.79 | 165 | 0.577 | 180 | 0.622–0.634 | +0.0059->+0.0041 | +0.0078->+0.0088 |
| `curly-pixie` | 0.89/1.01/0.96/0.82 | 169 | 0.356 | 175 | 0.362–0.367 | -0.0011->-0.0006 | +0.0061->+0.0065 |
| `curly` | 0.89/1.01/0.96/0.81 | 188 | 0.568 | 199 | 0.606–0.615 | +0.0037->+0.0017 | -0.0093->-0.0083 |
| `dutch-braid` | 0.89/1.01/0.96/0.82 | 195 | 0.435 | 195 | 0.467–0.489 | +0.0122->+0.0241 | +0.0240->+0.0153 |
| `fishtail-braid` | 1.06/1.18/1.13/0.82 | 159 | 0.634 | 107 | 0.671–0.679 | +0.0215->+0.0349 | +0.0268->+0.0364 |
| `fishtail-crown` | 0.89/1.01/0.96/0.80 | 187 | 0.269 | 195 | 0.418–0.523 | +0.0366->+0.0553 | -0.0491->-0.0525 |
| `french-braid` | 0.89/1.01/0.96/0.81 | 196 | 0.460 | 192 | 0.498–0.517 | +0.0200->+0.0285 | +0.0086->+0.0084 |
| `half-up-bun` | 1.31/1.43/1.38/0.79 | 87 | 0.763 | 103 | 0.750–0.759 | +0.0039->+0.0062 | -0.0069->-0.0077 |
| `half-up` | 1.40/1.52/1.47/0.79 | 115 | 0.731 | 87 | 0.724–0.752 | +0.0046->+0.0070 | -0.0084->-0.0091 |
| `high-ponytail` | 1.11/1.23/1.18/0.82 | 146 | 0.636 | 142 | 0.642–0.655 | +0.0013->+0.0010 | +0.0065->+0.0061 |
| `jet-black` | 1.13/1.25/1.20/0.81 | 163 | 0.543 | 167 | 0.586–0.610 | -0.0003->+0.0011 | +0.0051->+0.0032 |
| `lob` | 0.97/1.09/1.04/0.79 | 123 | 0.706 | 116 | 0.709–0.712 | +0.0012->+0.0010 | -0.0198->-0.0232 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 120 | 0.726 | 107 | 0.707–0.718 | +0.0050->+0.0027 | -0.0127->-0.0113 |
| `long-layers` | 1.53/1.65/1.60/0.79 | 139 | 0.725 | 92 | 0.769–0.785 | +0.0142->+0.0158 | +0.0088->+0.0046 |
| `loose-tendrils` | 0.89/1.01/0.96/0.79 | 201 | 0.570 | 202 | 0.569–0.571 | +0.0090->+0.0092 | -0.0004->+0.0050 |
| `low-bun` | 0.89/1.01/0.96/0.80 | 196 | 0.390 | 196 | 0.515–0.550 | +0.0302->+0.0405 | +0.0003->-0.0146 |
| `low-twist` | 0.89/1.01/0.96/0.80 | 195 | 0.405 | 196 | 0.524–0.574 | +0.0287->+0.0442 | +0.0039->-0.0208 |
| `pixie` | 0.89/1.01/0.96/0.82 | 170 | 0.372 | 174 | 0.377–0.383 | -0.0022->-0.0005 | +0.0138->+0.0139 |
| `platinum-blonde` | 1.13/1.25/1.20/0.81 | 165 | 0.541 | 167 | 0.551–0.673 | +0.0001->+0.0012 | +0.0061->+0.0043 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 124 | 0.706 | 107 | 0.736–0.747 | +0.0142->+0.0159 | -0.0098->-0.0140 |
| `ponytail-wrap` | 1.01/1.13/1.08/0.82 | 149 | 0.612 | 135 | 0.619–0.634 | +0.0005->+0.0012 | +0.0052->+0.0047 |
| `salt-and-pepper` | 1.16/1.28/1.23/0.79 | 155 | 0.694 | 129 | 0.697–0.720 | +0.0073->+0.0092 | +0.0078->+0.0034 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 140 | 0.721 | 114 | 0.706–0.719 | +0.0065->+0.0048 | -0.0064->-0.0048 |
| `silver-gray` | 1.13/1.25/1.20/0.81 | 165 | 0.541 | 167 | 0.541–0.576 | -0.0004->+0.0005 | +0.0060->+0.0040 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 128 | 0.720 | 101 | 0.760–0.767 | +0.0147->+0.0146 | -0.0092->-0.0129 |
| `soft-waves` | 1.31/1.43/1.38/0.79 | 158 | 0.660 | 130 | 0.719–0.731 | +0.0118->+0.0154 | +0.0052->+0.0021 |
| `space-buns` | 0.89/1.01/0.96/0.81 | 102 | 0.380 | 132 | 0.468–0.616 | +0.0253->+0.0393 | -0.0212->-0.0224 |
| `sun-kissed-balayage` | 1.35/1.47/1.42/0.79 | 155 | 0.671 | 133 | 0.712–0.730 | +0.0125->+0.0149 | +0.0015->-0.0022 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 130 | 0.685 | 113 | 0.687–0.690 | +0.0253->+0.0249 | +0.0345->+0.0491 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 191 | 0.513 | 196 | 0.515–0.524 | -0.0030->-0.0037 | +0.0004->+0.0001 |
| `wolf-cut` | 0.89/1.01/0.96/0.80 | 182 | 0.642 | 135 | 0.647–0.663 | +0.0021->+0.0033 | +0.0020->+0.0042 |

Rest and every phase of every image profile share identical cameras (validated per preset), so margins, height fractions and coverage/luminance deltas are directly comparable within a row. Coverage deltas are phase minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. For gait profiles the rest frame is the canonical rest groom while phases are posed by the in-place gait, so coverage deltas also include body/head pose changes; stability/continuity use the gait t=0 baseline instead. Across different styles cameras differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and all four views are in `metrics.json`/`summary.json`.

## Distinctness

- Unique `style` archetypes: 29; presets: 46; pairs: 1035.
- Closest pair overall: `chignon` vs `low-twist` — mean abs thumbnail diff 0.2455 (max 21.0).
- Closest distinct-style pair: `braided-crown` (`braided-crown`) vs `fishtail-crown` (`fishtail-crown`) — mean abs diff 0.2674.
- Closest same-style variant pair: `chignon` vs `low-twist` — mean abs diff 0.2455.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `chignon` / `low-twist` | yes | 0.2455 | 21.0 |
| `braided-crown` / `fishtail-crown` | no | 0.2674 | 14.0 |
| `dutch-braid` / `french-braid` | no | 0.2788 | 23.0 |
| `low-bun` / `low-twist` | no | 0.2867 | 26.0 |
| `chignon` / `low-bun` | no | 0.3682 | 25.0 |
| `braided-bun` / `dutch-braid` | no | 0.5694 | 70.0 |
| `braided-bun` / `french-braid` | no | 0.6081 | 63.0 |
| `chignon` / `french-braid` | no | 0.6163 | 51.0 |

## Parameter audit

- Checked 46 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The rest contact sheet and per-preset 2x2 sheets, each image profile's motion contact sheet and strips are the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and measured; per-preset rest sheets are 960x540 (per-view box downscale; `--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 per view, and motion strip cells are 240x135; `--layout split` writes full-resolution rest frames instead. Styles differ in length, silhouette, wave/curl texture, tied/braid construction, baby hairs, hairline shaping and pigment.
- Back views: the round-28 centre-back root-routing limitation (a narrow centre-back parting/bald line on some free styles) remains; free styles are reviewed closed at the back. Tied/braided styles include interleaved plait geometry (crown-tie gather + 3-strand back braids for french/dutch, braid/braided-crown ridges, fishtail herringbone, fishtail-crown around the head, bubble-ponytail segments, braided-half-up, coils and wrap bands for buns/updos); wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair BSDF, not a separate material). These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + motion contact sheets/strips): style silhouettes, lengths and textures are distinct; hairline shaping (widow's peak, part width, irregularity) and baby hairs add a soft/irregular fringe at the hairline and temples; round-35 multi-filament ribbons add 2/3/4 sub-fibre lobes with thin gaps, per-filament exposure/tint/tangent jitter and soft edges (seed hashes only rest pigment, so the pattern is identical across poses/frames), plus rootlet lobes, dark follicle stipple and a capped additive root-only seam/crown width boost (total root width factor capped at 1.0); round-36 scalp/follicle stubble geometry (3,400 short dark rootlet stubs sampled on the actual scalp mesh, concentrated at the parting seam and crown/whorl, attached to posed guide roots, emitted as tiny ribbon strips through the same MSAA/paired-upload path) fills the bare parting centre of chignon/bubble-ponytail/sleek-long with stippled rootlets instead of clean pink scalp; round-34 root feathering, up to 3 thin flyaway wisps per guide from `flyaways`/`frizz`, and staggered split-tip trims/widths remain; colour presets read as gradients/highlights; directional self-shadow and AO lower root/inner/back exposure (with the ribbon-only root exposure lift). Remaining visual gaps: stubble is sparse (skin still shows between stubs; the widest partings are more open than a dense real hairline), crown/whorl stubble is mostly hidden, crown patches on chignon/bubble-ponytail/sleek-long, sparse flyaways, pale/forked-looking split tips on some loose styles, and `high-ponytail`/`ponytail-wrap` long flyaway strands at +0.5/+0.8 s. Known limits are reviewed on the sheets: some front-drape or fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a sparser crown/tail than a real ponytail, and `braided-crown`/`fishtail-crown` read as thick crown bands/plait ridges overall. Long styles no longer clip the bottom edge thanks to union auto-framing. No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or motion frames. The `high-ponytail` and `ponytail-wrap` rows show long flyaway strands at +0.5/+0.8 s (node/tip displacement up to ~0.68/0.48 m); these read as attached, windblown flyaways flagged informational `large_motion`, not detached or exploded hair, but are worth improving for those two styles. This is a human visual review, not an automated penetration detector.
- Gait profiles (`walk`/`jog`) are implemented in the CLI (`--motion-profile relaxed,walk,jog`, `gait_hair_physics` opt-in hook in `FemaleDemo`) as real authored `Walk`/`Jog` skeletal cycles played **in place**: root translation is stripped (no world translation/locomotion path), the body is posed by the published skeletal pose (no elastic skin solve), and each hair tick is solved against that pose with roots following the published head matrix (initial guide roots/orientation aligned to the gait t=0 targets; collider rebased with zero surface velocity; baseline gait t=0, root-drift bound 0.25 m). However the checked-in round-36 evidence includes only `relaxed`: a 120-tick `walk` probe on the default groom admitted (`t=1.0 s`), but the full 46-preset `relaxed+walk` run exceeded the round timebox (gait hair retries on curly/braided grooms made it ~3× slower than relaxed), and `jog` at 120 Hz failed at tick 57 (~0.47 s, `hair axial strain exceeds admission limit`). Gait is therefore a documented follow-up; the 1 s window is not a long walk/run, a wind-tunnel or a collision/intrusion test, and stability/continuity remain guide-node heuristics around the solver's contact admission, not a body-surface intersection query. The `relaxed` profile is the round-30 idle-clip gesture (head turn + arm/shoulder raise) with gravity and built-in sinusoidal air; `FemaleDemo` has no separate wind-gust or head-nod control, so those are not claimed.
- Auto-framed front/side/back cameras are fitted to the union of rest+all profile phase hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Solver/generator slow tests (`cargo test --locked -p voxy_demos --lib --features slow-tests ... -- --ignored`) cover every preset's contact admission/settle and the opt-in `gait_hair_physics` hook (authored-gait hair stepping); the gallery itself is an end-to-end preset/evidence check, not a substitute for those solver tests.
- Distinctness thresholds are floors just below the measured minima (margins reported above), not targets; they are asserted in tests with minimum margins (0.01 all/style, 0.02 variants). Related styles/colour variants are the closest pairs; re-tune the floors if those pairs change.
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO, self-shadow and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and `female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render`. Directional self-shadow is produced by the generator in the exposure/AO stream (so it reaches both paths as AO); `self_shadow_strength=0` reproduces the round-30 AO. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.

- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism --rest-sheet-width 960 --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --motion-profile relaxed --motion-image-profiles relaxed`.
- Reproduce (parallel, as generated): `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`.
