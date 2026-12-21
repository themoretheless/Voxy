# Procedural hair look-dev gallery (stylised, not photorealistic)

Deterministic offscreen Metal/wgpu **physically based look-dev** gallery of the hair preset library: 46 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, dynamics `motion`, motion profiles: `relaxed` (images for relaxed), framing `auto`. Rest views capture the canonical groom; motion profiles show the groom under real `FemaleDemo::advance` (relaxed idle gesture; authored in-place walk/jog gaits exist in the CLI but are not in the checked-in evidence — see limits); metrics, contact sheets, strips, provenance and this README are generated deterministically by `tools/render_hair_gallery.py`.

## Photorealism status and limits

- **Current output is stylised procedural look-dev on a CC0 mannequin — NOT photorealistic.** Hair uses a physically based fibre BSDF (Kajiya-Kay-style dual lobes, self-shadow AO, rim/sky light) and a Cosserat hair solver, but there is no photo-reference comparison, no real-photo validation and no measured photorealism claim. Treat contact sheets/strips as regression/look-dev evidence, not as evidence of photoreal quality; the sibling `rendering*` evidence carries BSDF calibration only.
- Residual visual defects in the round-44 ribbon review: round-35 multi-filament breakup, tamed tips, round-39 skin-shader fix, round-40 crown/whorl stubble+shadow, round-41 seam/front stubble + 700 baby-hair wisps + hairline shadow, round-42 60 thinner strips/guide + nested 60-LOD and round-43 1,950 long scalp wisps remain. Round 44 adds a fourth real-geometry layer: **1,500 mid-guide/end-anchored escape strands** (500 fringe/front t 0.25–0.75 on hairline/temple/front guides, 500 mid t 0.40–0.80, 500 ends t 0.80–0.98 on long guides ≥0.16 m; length 15–45 mm, radius 0.04–0.11 mm, 3–6 segments, bend/curl/sag, swept along/away guide + outward, lighter pigment ×0.78 & exposure 0.55–0.85, tapered, static seed), anchored at the guide arc t and **following the CURRENT solved guide point** (guide-point interpolation in samples(); `Stub.attach_t`; root path t=0 unchanged; rest guide polylines passed to sampling). Budget: escape 16,520 verts; stubble section 83,188→99,708; total 2,372,748 (+0.70%); indices 6,879,024 (+0.59%); escape 0.70% of total verts; 56-frame runtime 56.9 s / 30-frame 40.1 s (r43 39.2 s). Quick A/B vs v10: chignon-macro-end edge 0.03612→0.03968 (+9.9%), Laplacian +10.1%, coverage 77.95→81.31%; chignon-macro-braid +2.7%/+2.9%; braid-macro-braid +11.2%/+11.1%, coverage 80.99→82.02%; braid-macro-end +16.2%/+15.0%; soft-waves-macro-end +8.9%/+8.7%; curly-macro-end +1.4%/+1.3%; back: braid-back +8.3%, chignon-back +2.0% (cov 85.7→86.72%), curly-side +3.4% (cov 92.68→93.17%). Hairline/parting/crown ROIs unchanged (pink 56.76/53.62/26.15/30.38/0.11/4.35); dark guard unchanged chignon `<0.10` 771, braid 120 (runs 9/2 px); closeup MAD/255 0.006–0.54 (hair-only). Remaining gaps: front/fringe escape strands mostly inside the fringe bundle (hairline ROI unchanged; fringe gain subtle/occluded); soft-waves/curly macro-braid gains small; wisps/escape are still thin ribbon strips, not full fibres; bounded layers; lower-front part still warm/pinkish; braid still three plaited bundles (not woven); crown patches on chignon/bubble-ponytail/sleek-long; some fringe roots still chunky; some flyaways remain straight; some tips catch a light edge at grazing angles; thin end hooks; chunky braid/updo bundles; the simple neutral CC0 mannequin with no HDRI/wardrobe/advanced skin shading and no DOF; long flyaway strands on `high-ponytail`/`ponytail-wrap` at +0.5/+0.8 s; and the cropped close-up remain. The library is a consistent stylised look, not production-grade realism.
- Walk/jog gait motion profiles are implemented and tested in the CLI/tests, but the checked-in evidence is `relaxed` only: a 46-preset walk run exceeded the round timebox and 120 Hz jog failed admission at ~0.47 s on the default groom; gait is a documented follow-up, not a validated result here.

## Provenance

- Generated: 2026-12-21T09:28:07+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `d389a8ddcdc5759231dcdaf9e2bb585534170a49`; working tree at generation: dirty (733 `git status --porcelain` lines, status sha256 `28aa3bbc20c686c2…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `96be45462c54aa9e99d5154cd7a869501aa254b47ce8560cab279d9518245c84`.
- Build: `cargo build --locked --release -p voxy_app --example hair_gallery`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --rest-sheet-width 960 --mode both --dynamics-mode motion --motion-start 1.8 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --motion-profile relaxed --motion-image-profiles relaxed --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `75ab5c27829b234b06019ea9e7b7d66888c5ff47d6750a2bb38bc921aa8fc8ef`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `582dbcf8789c0cb93e7618a5ae8846ab678aaffda7a027feda2d2794d59fd06a`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, `hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, `female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU resident fibres (`fiber_surface.rs`/`.wgsl`), `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`, `motion.rs`, `options.rs`, `outputs.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / `hair_gallery_compare.py`, and the parallel generation harness `render_hair_gallery_sharded.py`.
- Motion `relaxed` (relaxed_idle_clip): start 1.80 s, duration 1.00 s, 120 ticks x 0.00833 s; phases: +0.2s (t=2.00 s, tick 24), +0.5s (t=2.30 s, tick 60), +0.8s (t=2.60 s, tick 96), +1.0s (t=2.80 s, tick 120); gravity 9.81 m/s²; relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0); solver: FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled; stability is measured against the canonical rest groom; frames captured at all 4 views per phase, stored in the motion contact sheet and per-preset strips. CPU motion simulation total 860.1 s (host wall-clock sum over presets, parallel shards or single-process run; diagnostic only, not in deterministic metrics).
- Determinism: second render of a 6-preset determinism sample (`bob`, `curly`, `long-layers`, `braid`, `high-ponytail`, `french-braid`) compared 14 files (per-preset rest sheets, motion strips, metrics and thumbnails; global contact sheets/summary are compositions and were not re-rendered in the sample run): 7 files byte-identical, 6 PNG files within GPU pixel tolerance (4912 differing pixels across 3525048 pixels compared in those files, max channel delta 2/255; per-file stats in `provenance.json`), and no JSON file differs beyond tolerance. Numeric metrics are within tolerance (20 numeric field(s) differ, max delta 0.0003; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are byte-identical. Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; compact motion strips (240x135 body+hair downscales) allow up to 2% differing pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block averages by 1-2 levels; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; stability/continuity/guide values and geometry/parameter/file digests must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can jitter in thread reduction order over a 1 s concurrent run, which shifts a few body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). The residual is Metal/thread jitter on edge pixels between processes; tolerated deltas are listed in `provenance.json`.
- Parallel generation: evidence was rendered by `tools/render_hair_gallery_sharded.py` (sha256 `ee8000683b14df5fbea2648ef268decff13309af04ea7ad905e3e34ae39f1b66`) in 4 contiguous preset shards plus a concurrent determinism sample (`bob, curly, long-layers, braid, high-ponytail, french-braid`), then merged in preset order (metrics/thumbnails/sheets/strips copied, contact sheets stacked row-wise, provenance merged) and validated via the tool's `--skip-render` path. Command: `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`. Per-preset outputs, contact rows and metrics are identical to a single run; the one-shot command below reproduces the same outputs.

## Files

- `sheets/<preset>.png` — 960x540 per-preset rest 2x2 sheet (front, side, back, close-up; 480x270 per view, exact box downscale of the full-resolution 1920x1080 render). Sheets are compact for the preset-count/evidence-size budget; all metrics are computed on the full-resolution frames and `--layout split` stores full-resolution rest frames; `--rest-sheet-width 960` gives 960x540 sheets (480x270/view) and 1920 restores 960x540-per-view sheets. The round-44 checked-in evidence uses the compact 960x540/480x270-per-view layout: the sharded harness defaults to 960 and now forwards `--rest-sheet-width` to every shard and to the determinism sample. Earlier round-32/33 evidence was 1280x720 because the sample/shard rest-sheet-width was not forwarded (a forwarding bug, now fixed); provenance records the actual 960.
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `motion/relaxed/contact-sheet.png` — deterministic `relaxed` motion contact sheet: rows = presets, columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at 480x270 (240x135 per view).
- `motion/relaxed/strips/<preset>.png` — compact `relaxed` motion strip: rows = views (front/side/back/close-up), columns = phases, 240x135 cells (1038x566). Full-resolution phase frames are rendered and measured but not stored individually to keep the evidence compact.
- `metrics.json` — per-view rest + dynamics/per-profile motion metrics, shared camera/framing data, per-phase stability, continuity and file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 9.3 MiB (9.8 MB), metrics/thumbnails/summary/provenance 4.3 MiB (4.5 MB), motion/relaxed/contact-sheet.png 8.3 MiB (8.7 MB), motion/relaxed/strips/ 6.9 MiB (7.3 MB), sheets/ 6.8 MiB (7.1 MB); total 35.7 MiB (37.5 MB). Contact sheets dominate (one rest sheet plus one motion contact sheet per image profile, 46 rows at 1920 wide); per-preset rest sheets are compact 960x540 (480x270/view) and motion strips are small (1038x566); the checked-in round-44 sheets are compact 960x540/480x270-per-view (earlier 1280-wide sheets came from the harness forwarding bug now fixed).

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
| All pairs | 0.22 | 0.2316 | +0.0116 |
| Distinct styles | 0.22 | 0.2501 | +0.0301 |
| Same-style variants | 0.21 | 0.2316 | +0.0216 |

Closest pairs: `chignon`/`low-twist` (0.2316), `braided-crown`/`fishtail-crown` (0.2501), `low-bun`/`low-twist` (0.2721). The floors are `0.22/0.22/0.21`; margins are reported above and asserted in tests (>= 0.01 for all/style, >= 0.02 for variants). They are floors just below the measured minimums, not targets: if the closest pairs diverge, raise the floors; any near-duplicate preset still fails validation. Other gates: highlight clipping <= 0.05, mean hair luminance >= 0.006, hair coverage >= 0.004, rest minimum margin >= 16 px, head/shoulder box fill >= 0.40, height fraction 0.20–0.99.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.0992 | 0.0797 | 0.0801 | 0.1250 | 0.1026 | 0.2969 | 0.0007 | 0.00000 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.0875 | 0.0707 | 0.0860 | 0.2137 | 0.1500 | 0.3986 | 0.0000 | 0.00000 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.0847 | 0.0574 | 0.0821 | 0.2134 | 0.2035 | 0.4039 | 0.0009 | 0.00000 |
| `bob-with-bangs` | Каре с чёлкой | `bob` | 0.22 | 0.0983 | 0.0764 | 0.0903 | 0.1290 | 0.1445 | 0.3860 | 0.0015 | 0.00000 |
| `bob-with-curtain-bangs` | Каре с чёлкой-шторкой | `bob` | 0.23 | 0.0955 | 0.0692 | 0.0939 | 0.1210 | 0.1462 | 0.3816 | 0.0005 | 0.00000 |
| `bob` | Каре | `bob` | 0.21 | 0.0984 | 0.0846 | 0.0873 | 0.1363 | 0.1560 | 0.3880 | 0.0015 | 0.00000 |
| `braid` | Коса | `braid` | 0.52 | 0.0390 | 0.0319 | 0.0405 | 0.0708 | 0.2542 | 0.4087 | 0.0014 | 0.00001 |
| `braided-bun` | Коса-пучок | `braided-bun` | 0.46 | 0.0359 | 0.0400 | 0.0384 | 0.0501 | 0.1662 | 0.4104 | 0.0000 | 0.00000 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0467 | 0.0372 | 0.0344 | 0.0570 | 0.1232 | 0.4021 | 0.0000 | 0.00000 |
| `braided-half-up` | Полусобранная коса | `braided-half-up` | 0.56 | 0.0910 | 0.0645 | 0.0895 | 0.1846 | 0.1716 | 0.4078 | 0.0009 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.0915 | 0.0648 | 0.0852 | 0.1775 | 0.1653 | 0.4066 | 0.0004 | 0.00000 |
| `bubble-ponytail` | Пузырчатый хвост | `bubble-ponytail` | 0.46 | 0.0557 | 0.0472 | 0.0615 | 0.0756 | 0.2173 | 0.4154 | 0.0013 | 0.00000 |
| `chignon` | Шиньон | `chignon` | 0.48 | 0.0582 | 0.0473 | 0.0576 | 0.0743 | 0.2092 | 0.4091 | 0.0014 | 0.00001 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1122 | 0.0927 | 0.0946 | 0.1445 | 0.0985 | 0.3194 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0774 | 0.0447 | 0.0767 | 0.1536 | 0.1978 | 0.4021 | 0.0013 | 0.00000 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1092 | 0.0846 | 0.0971 | 0.1462 | 0.1457 | 0.3870 | 0.0014 | 0.00000 |
| `curly-pixie` | Кудрявый пикси | `curly` | 0.14 | 0.0628 | 0.0510 | 0.0520 | 0.0790 | 0.1463 | 0.3795 | 0.0011 | 0.00000 |
| `curly` | Кудри | `curly` | 0.34 | 0.1077 | 0.0915 | 0.0978 | 0.1447 | 0.1515 | 0.3945 | 0.0013 | 0.00000 |
| `dutch-braid` | Голландская коса | `dutch-braid` | 0.38 | 0.0511 | 0.0446 | 0.0518 | 0.0651 | 0.1956 | 0.4104 | 0.0015 | 0.00001 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0475 | 0.0391 | 0.0495 | 0.0819 | 0.2238 | 0.4052 | 0.0012 | 0.00001 |
| `fishtail-crown` | Корона-рыбий хвост | `fishtail-crown` | 0.42 | 0.0454 | 0.0359 | 0.0332 | 0.0566 | 0.1258 | 0.4024 | 0.0000 | 0.00000 |
| `french-braid` | Французская коса | `french-braid` | 0.42 | 0.0529 | 0.0447 | 0.0533 | 0.0691 | 0.1985 | 0.4104 | 0.0015 | 0.00000 |
| `half-up-bun` | Полусобранный пучок | `half-up-bun` | 0.52 | 0.1027 | 0.0751 | 0.1011 | 0.1980 | 0.1536 | 0.4026 | 0.0004 | 0.00000 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.0931 | 0.0700 | 0.0900 | 0.1870 | 0.1558 | 0.4039 | 0.0004 | 0.00000 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0395 | 0.0345 | 0.0424 | 0.0740 | 0.2507 | 0.4109 | 0.0013 | 0.00000 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0771 | 0.0447 | 0.0767 | 0.1532 | 0.1915 | 0.4024 | 0.0013 | 0.00000 |
| `lob` | Лоб | `lob` | 0.33 | 0.1188 | 0.1000 | 0.1123 | 0.1886 | 0.1289 | 0.3843 | 0.0002 | 0.00000 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0730 | 0.0370 | 0.0812 | 0.1576 | 0.2661 | 0.4052 | 0.0000 | 0.00000 |
| `long-layers` | Длинные каскадные пряди | `long-layered` | 0.60 | 0.0843 | 0.0634 | 0.0788 | 0.1869 | 0.1332 | 0.3807 | 0.0001 | 0.00000 |
| `loose-tendrils` | Пучок с локонами у лица | `loose-tendrils` | 0.46 | 0.0894 | 0.0761 | 0.0714 | 0.1231 | 0.1180 | 0.3843 | 0.0003 | 0.00000 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0550 | 0.0421 | 0.0528 | 0.0703 | 0.2044 | 0.4104 | 0.0015 | 0.00000 |
| `low-twist` | Низкий жгут | `chignon` | 0.44 | 0.0568 | 0.0450 | 0.0561 | 0.0733 | 0.2089 | 0.4126 | 0.0014 | 0.00000 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0714 | 0.0583 | 0.0627 | 0.0904 | 0.1519 | 0.3846 | 0.0012 | 0.00000 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0751 | 0.0441 | 0.0749 | 0.1507 | 0.2213 | 0.4035 | 0.0014 | 0.00000 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.0978 | 0.0688 | 0.0935 | 0.1761 | 0.1797 | 0.4123 | 0.0009 | 0.00000 |
| `ponytail-wrap` | Хвост с обмоткой | `high-ponytail` | 0.50 | 0.0438 | 0.0392 | 0.0470 | 0.0715 | 0.2394 | 0.4104 | 0.0012 | 0.00000 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.0916 | 0.0676 | 0.0866 | 0.1844 | 0.2029 | 0.4026 | 0.0011 | 0.00000 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.0920 | 0.0549 | 0.0978 | 0.1683 | 0.2264 | 0.4039 | 0.0012 | 0.00000 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0711 | 0.0421 | 0.0704 | 0.1443 | 0.2094 | 0.4032 | 0.0014 | 0.00000 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.0870 | 0.0593 | 0.0809 | 0.1729 | 0.1549 | 0.4066 | 0.0004 | 0.00000 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.0850 | 0.0587 | 0.0801 | 0.1868 | 0.2109 | 0.4026 | 0.0011 | 0.00000 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0609 | 0.0390 | 0.0400 | 0.0789 | 0.1150 | 0.4000 | 0.0000 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.0860 | 0.0586 | 0.0819 | 0.1889 | 0.2194 | 0.4039 | 0.0011 | 0.00000 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0649 | 0.0424 | 0.0668 | 0.1161 | 0.1359 | 0.4022 | 0.0001 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.0941 | 0.0796 | 0.0832 | 0.1296 | 0.1576 | 0.3880 | 0.0016 | 0.00000 |
| `wolf-cut` | Волчья стрижка | `wolf-cut` | 0.34 | 0.1226 | 0.0899 | 0.1099 | 0.1641 | 0.1756 | 0.3843 | 0.0012 | 0.00000 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |
|---|---|---|---:|---|---:|---:|---:|---|
| `afro-puff` | `611,101,1307,593` | 697 x 493 | 0.5984 | 627 x 455 | 0.5821 | 101 | 0.456 | — |
| `auburn-highlights` | `758,151,1168,826` | 411 x 676 | 0.6533 | 431 x 651 | 0.6357 | 151 | 0.626 | — |
| `beach-waves` | `765,127,1161,810` | 397 x 684 | 0.6470 | 415 x 678 | 0.6052 | 127 | 0.633 | — |
| `bob-with-bangs` | `691,186,1217,837` | 527 x 652 | 0.5930 | 480 x 676 | 0.5774 | 186 | 0.604 | — |
| `bob-with-curtain-bangs` | `722,180,1195,822` | 474 x 643 | 0.6497 | 509 x 678 | 0.5641 | 176 | 0.595 | — |
| `bob` | `699,178,1222,843` | 524 x 666 | 0.5846 | 484 x 640 | 0.5841 | 178 | 0.617 | — |
| `braid` | `817,182,1101,865` | 285 x 684 | 0.4144 | 275 x 766 | 0.3986 | 113 | 0.633 | — |
| `braided-bun` | `752,162,1166,477` | 415 x 316 | 0.5677 | 379 x 388 | 0.5414 | 94 | 0.293 | — |
| `braided-crown` | `675,156,1251,488` | 577 x 333 | 0.5044 | 505 x 276 | 0.5123 | 156 | 0.308 | — |
| `braided-half-up` | `772,134,1151,932` | 380 x 799 | 0.6213 | 367 x 832 | 0.6080 | 121 | 0.740 | — |
| `brown-to-blonde-ombre` | `759,153,1155,958` | 397 x 806 | 0.5930 | 343 x 778 | 0.6623 | 121 | 0.746 | — |
| `bubble-ponytail` | `762,182,1161,914` | 400 x 733 | 0.3939 | 377 x 847 | 0.3994 | 76 | 0.679 | — |
| `chignon` | `747,192,1168,654` | 422 x 463 | 0.6178 | 385 x 461 | 0.6733 | 192 | 0.429 | — |
| `coily-afro` | `595,109,1319,629` | 725 x 521 | 0.6157 | 649 x 474 | 0.6375 | 109 | 0.482 | — |
| `copper-red` | `736,139,1166,776` | 431 x 638 | 0.5836 | 429 x 628 | 0.5903 | 139 | 0.591 | — |
| `curly-fringe` | `663,156,1273,867` | 611 x 712 | 0.5206 | 558 x 654 | 0.5519 | 156 | 0.659 | — |
| `curly-pixie` | `709,169,1210,559` | 502 x 391 | 0.6631 | 470 x 363 | 0.6323 | 169 | 0.362 | — |
| `curly` | `669,188,1244,844` | 576 x 657 | 0.5899 | 544 x 657 | 0.5676 | 188 | 0.608 | — |
| `dutch-braid` | `743,194,1164,703` | 422 x 510 | 0.4925 | 414 x 526 | 0.4933 | 194 | 0.472 | — |
| `fishtail-braid` | `784,172,1130,871` | 347 x 700 | 0.4059 | 326 x 766 | 0.4110 | 121 | 0.648 | — |
| `fishtail-crown` | `671,175,1233,478` | 563 x 304 | 0.5498 | 512 x 262 | 0.5137 | 175 | 0.281 | — |
| `french-braid` | `747,196,1169,740` | 423 x 545 | 0.4762 | 399 x 570 | 0.4858 | 196 | 0.505 | — |
| `half-up-bun` | `749,97,1173,962` | 425 x 866 | 0.5783 | 392 x 884 | 0.6050 | 80 | 0.802 | — |
| `half-up` | `684,136,1082,917` | 399 x 782 | 0.6190 | 358 x 840 | 0.6208 | 115 | 0.724 | — |
| `high-ponytail` | `815,168,1108,917` | 294 x 750 | 0.3719 | 267 x 809 | 0.4072 | 127 | 0.694 | — |
| `jet-black` | `742,134,1165,775` | 424 x 642 | 0.5871 | 419 x 645 | 0.5882 | 134 | 0.594 | — |
| `lob` | `729,191,1202,992` | 474 x 802 | 0.6479 | 530 x 743 | 0.5913 | 87 | 0.743 | — |
| `long-curtain-bangs` | `800,139,1107,927` | 308 x 789 | 0.6231 | 342 x 781 | 0.6304 | 136 | 0.731 | — |
| `long-layers` | `784,141,1141,908` | 358 x 768 | 0.6360 | 333 x 776 | 0.6319 | 141 | 0.711 | — |
| `loose-tendrils` | `718,202,1207,845` | 490 x 644 | 0.5874 | 429 x 561 | 0.6154 | 202 | 0.596 | — |
| `low-bun` | `744,196,1164,631` | 421 x 436 | 0.6209 | 404 x 437 | 0.6205 | 196 | 0.404 | — |
| `low-twist` | `747,195,1165,653` | 419 x 459 | 0.6129 | 390 x 460 | 0.6489 | 195 | 0.425 | — |
| `pixie` | `648,170,1264,564` | 617 x 395 | 0.6075 | 577 x 390 | 0.5781 | 170 | 0.366 | — |
| `platinum-blonde` | `727,134,1163,766` | 437 x 633 | 0.5627 | 437 x 638 | 0.5574 | 134 | 0.586 | — |
| `platinum-roots` | `747,164,1177,962` | 431 x 799 | 0.5886 | 380 x 808 | 0.6317 | 86 | 0.740 | — |
| `ponytail-wrap` | `801,152,1121,904` | 321 x 753 | 0.3761 | 296 x 832 | 0.3956 | 112 | 0.697 | — |
| `salt-and-pepper` | `729,137,1169,952` | 441 x 816 | 0.5280 | 468 x 781 | 0.4915 | 104 | 0.756 | — |
| `side-swept-bangs` | `716,148,1192,967` | 477 x 820 | 0.4878 | 429 x 779 | 0.6066 | 111 | 0.759 | — |
| `silver-gray` | `736,136,1157,766` | 422 x 631 | 0.5539 | 427 x 621 | 0.5506 | 136 | 0.584 | — |
| `sleek-long` | `778,148,1144,958` | 367 x 811 | 0.6062 | 304 x 827 | 0.6669 | 83 | 0.751 | — |
| `soft-waves` | `747,129,1151,922` | 405 x 794 | 0.5480 | 378 x 782 | 0.5620 | 122 | 0.735 | — |
| `space-buns` | `647,102,1276,511` | 630 x 410 | 0.4889 | 497 x 310 | 0.5388 | 102 | 0.380 | — |
| `sun-kissed-balayage` | `759,131,1151,911` | 393 x 781 | 0.5809 | 372 x 799 | 0.5712 | 116 | 0.723 | — |
| `twin-tails` | `726,167,1230,927` | 505 x 761 | 0.3503 | 548 x 787 | 0.3212 | 102 | 0.705 | — |
| `wavy-bob` | `682,170,1234,832` | 553 x 663 | 0.5324 | 492 x 600 | 0.5846 | 170 | 0.614 | — |
| `wolf-cut` | `674,163,1235,922` | 562 x 760 | 0.5952 | 501 x 740 | 0.6144 | 142 | 0.704 | — |

All metrics are computed on full-resolution 1920x1080 frames before any downscale. Auto-framing changes scale between styles, so absolute pixel coverage/bbox values are not comparable across rows; rest and every image-profile phase within a row share one camera and are comparable.

## Motion and stability over time — `relaxed`

relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0). Profile mode `relaxed_idle_clip`, 120 ticks x 0.00833 s = 1.00 s, phases +0.2s, +0.5s, +0.8s, +1.0s.

| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|---|---|
| `afro-puff` | 4 | 0.0038–0.0061 / 0.0108 | 0.0373–0.0546 / 0.0780 | 0.0226–0.0301 / 0.0803 | 0.998–1.001 | 0.154 | 0.644 | settling | 0.0103->0.0031 (0.30) | — | 19090 / 159.1 |
| `auburn-highlights` | 4 | 0.0037–0.0060 / 0.0108 | 0.0785–0.0999 / 0.1482 | 0.0441–0.0540 / 0.1482 | 0.999–1.001 | 0.496 | 0.247 | settling | 0.0121->0.0056 (0.46) | — | 20529 / 171.1 |
| `beach-waves` | 4 | 0.0038–0.0061 / 0.0108 | 0.0543–0.0679 / 0.1585 | 0.0299–0.0370 / 0.1585 | 1.000–1.001 | 0.514 | 0.219 | settling | 0.0077->0.0037 (0.48) | — | 20727 / 172.7 |
| `bob-with-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0148–0.0197 / 0.1094 | 0.0104–0.0128 / 0.1094 | 0.999–1.001 | 0.252 | 0.496 | settling | 0.0024->0.0021 (0.87) | — | 19163 / 159.7 |
| `bob-with-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0107 | 0.0189–0.0248 / 0.1115 | 0.0119–0.0153 / 0.1115 | 0.998–1.001 | 0.249 | 0.518 | settling | 0.0041->0.0022 (0.53) | — | 16599 / 138.3 |
| `bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0118–0.0183 / 0.0462 | 0.0097–0.0120 / 0.0462 | 0.999–1.001 | 0.247 | 0.536 | active_motion | 0.0019->0.0023 (1.24) | — | 17131 / 142.8 |
| `braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0174–0.0203 / 0.0664 | 0.0085–0.0102 / 0.0664 | 0.997–1.005 | 0.410 | 0.333 | settling | 0.0030->0.0025 (0.84) | — | 26438 / 220.3 |
| `braided-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0801–0.1061 / 0.2716 | 0.0547–0.0724 / 0.2762 | 0.997–1.001 | 0.185 | 0.566 | settling | 0.0369->0.0038 (0.10) | — | 24558 / 204.7 |
| `braided-crown` | 4 | 0.0037–0.0060 / 0.0108 | 0.1398–0.2092 / 0.2810 | 0.0703–0.0950 / 0.2810 | 0.997–1.003 | 0.181 | 0.558 | settling | 0.0354->0.0056 (0.16) | — | 12280 / 102.3 |
| `braided-half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0202–0.0312 / 0.1500 | 0.0162–0.0211 / 0.1500 | 0.999–1.002 | 0.551 | 0.180 | settling | 0.0091->0.0027 (0.30) | — | 15108 / 125.9 |
| `brown-to-blonde-ombre` | 4 | 0.0037–0.0060 / 0.0106 | 0.0362–0.0404 / 0.1167 | 0.0184–0.0199 / 0.1167 | 1.000–1.005 | 0.556 | 0.176 | settling | 0.0105->0.0039 (0.37) | — | 18009 / 150.1 |
| `bubble-ponytail` | 4 | 0.0037–0.0060 / 0.0107 | 0.0414–0.0575 / 0.3034 | 0.0343–0.0398 / 0.3034 | 0.998–1.001 | 0.356 | 0.449 | settling | 0.0156->0.0030 (0.19) | — | 13101 / 109.2 |
| `chignon` | 4 | 0.0037–0.0060 / 0.0108 | 0.0796–0.0933 / 0.2047 | 0.0542–0.0608 / 0.2098 | 0.997–1.001 | 0.225 | 0.534 | settling | 0.0221->0.0031 (0.14) | — | 19367 / 161.4 |
| `coily-afro` | 4 | 0.0037–0.0060 / 0.0108 | 0.0407–0.0564 / 0.0776 | 0.0262–0.0338 / 0.0776 | 0.996–1.001 | 0.177 | 0.614 | settling | 0.0112->0.0048 (0.42) | — | 23803 / 198.4 |
| `copper-red` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 19180 / 159.8 |
| `curly-fringe` | 4 | 0.0038–0.0061 / 0.0108 | 0.0258–0.0287 / 0.1039 | 0.0172–0.0195 / 0.1039 | 0.997–1.000 | 0.281 | 0.478 | settling | 0.0052->0.0029 (0.56) | — | 20230 / 168.6 |
| `curly-pixie` | 4 | 0.0037–0.0060 / 0.0108 | 0.0157–0.0235 / 0.0577 | 0.0097–0.0144 / 0.0579 | 0.997–1.000 | 0.131 | 0.650 | settling | 0.0036->0.0015 (0.42) | — | 17146 / 142.9 |
| `curly` | 4 | 0.0037–0.0060 / 0.0108 | 0.0386–0.0426 / 0.1426 | 0.0258–0.0285 / 0.1472 | 0.997–1.000 | 0.280 | 0.492 | settling | 0.0078->0.0041 (0.52) | — | 19878 / 165.7 |
| `dutch-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0492–0.0715 / 0.2086 | 0.0294–0.0412 / 0.2086 | 0.998–1.001 | 0.182 | 0.571 | settling | 0.0177->0.0015 (0.09) | — | 32385 / 269.9 |
| `fishtail-braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0497–0.0681 / 0.1415 | 0.0426–0.0474 / 0.1415 | 0.997–1.002 | 0.384 | 0.364 | settling | 0.0179->0.0023 (0.13) | — | 13243 / 110.4 |
| `fishtail-crown` | 4 | 0.0037–0.0060 / 0.0107 | 0.1367–0.2093 / 0.2875 | 0.0694–0.0965 / 0.2875 | 0.999–1.001 | 0.184 | 0.551 | settling | 0.0375->0.0051 (0.14) | — | 13126 / 109.4 |
| `french-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0429–0.0679 / 0.2195 | 0.0275–0.0406 / 0.2195 | 0.997–1.001 | 0.199 | 0.554 | settling | 0.0181->0.0033 (0.18) | — | 33218 / 276.8 |
| `half-up-bun` | 4 | 0.0038–0.0061 / 0.0108 | 0.0249–0.0357 / 0.2143 | 0.0193–0.0253 / 0.2261 | 0.997–1.002 | 0.500 | 0.232 | settling | 0.0113->0.0022 (0.19) | — | 25932 / 216.1 |
| `half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0229–0.0321 / 0.3657 | 0.0201–0.0235 / 0.3657 | 0.999–1.001 | 0.549 | 0.183 | settling | 0.0121->0.0028 (0.23) | — | 42657 / 355.5 |
| `high-ponytail` | 4 | 0.0037–0.0060 / 0.0108 | 0.0093–0.0111 / 0.1275 | 0.0058–0.0068 / 0.1275 | 0.998–1.005 | 0.398 | 0.341 | settling | 0.0039->0.0030 (0.77) | — | 25020 / 208.5 |
| `jet-black` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 17527 / 146.1 |
| `lob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0109–0.0198 / 0.0544 | 0.0123–0.0154 / 0.0544 | 1.000–1.001 | 0.327 | 0.418 | settling | 0.0054->0.0016 (0.29) | — | 19008 / 158.4 |
| `long-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0108 | 0.0382–0.0458 / 0.1615 | 0.0206–0.0228 / 0.1615 | 0.996–1.001 | 0.594 | 0.138 | settling | 0.0087->0.0032 (0.37) | — | 24188 / 201.6 |
| `long-layers` | 4 | 0.0038–0.0061 / 0.0108 | 0.0368–0.0454 / 0.1386 | 0.0209–0.0224 / 0.1386 | 1.000–1.001 | 0.626 | 0.112 | settling | 0.0110->0.0038 (0.35) | — | 18185 / 151.6 |
| `loose-tendrils` | 4 | 0.0037–0.0060 / 0.0107 | 0.0360–0.0472 / 0.1949 | 0.0264–0.0327 / 0.1963 | 0.999–1.000 | 0.216 | 0.528 | settling | 0.0106->0.0022 (0.21) | — | 9626 / 80.2 |
| `low-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0802–0.0926 / 0.2244 | 0.0524–0.0572 / 0.2272 | 0.994–1.001 | 0.203 | 0.546 | settling | 0.0222->0.0040 (0.18) | — | 11956 / 99.6 |
| `low-twist` | 4 | 0.0038–0.0061 / 0.0108 | 0.0807–0.0924 / 0.2494 | 0.0532–0.0581 / 0.2494 | 0.998–1.002 | 0.240 | 0.534 | settling | 0.0202->0.0031 (0.15) | — | 15544 / 129.5 |
| `pixie` | 4 | 0.0038–0.0061 / 0.0107 | 0.0184–0.0272 / 0.0647 | 0.0104–0.0154 / 0.0647 | 1.000–1.000 | 0.143 | 0.642 | settling | 0.0031->0.0018 (0.59) | — | 17726 / 147.7 |
| `platinum-blonde` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 15824 / 131.9 |
| `platinum-roots` | 4 | 0.0037–0.0060 / 0.0108 | 0.0238–0.0343 / 0.1175 | 0.0156–0.0178 / 0.1175 | 1.000–1.001 | 0.494 | 0.246 | settling | 0.0092->0.0030 (0.33) | — | 16927 / 141.1 |
| `ponytail-wrap` | 4 | 0.0038–0.0061 / 0.0108 | 0.0083–0.0101 / 0.0668 | 0.0052–0.0063 / 0.0668 | 0.998–1.008 | 0.345 | 0.395 | settling | 0.0026->0.0023 (0.89) | — | 18954 / 157.9 |
| `salt-and-pepper` | 4 | 0.0038–0.0061 / 0.0108 | 0.0222–0.0266 / 0.1119 | 0.0151–0.0163 / 0.1412 | 1.000–1.001 | 0.427 | 0.315 | settling | 0.0060->0.0018 (0.29) | — | 15731 / 131.1 |
| `side-swept-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0307 / 0.1276 | 0.0151–0.0170 / 0.1276 | 0.999–1.001 | 0.432 | 0.303 | settling | 0.0062->0.0019 (0.30) | — | 17574 / 146.4 |
| `silver-gray` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 16177 / 134.8 |
| `sleek-long` | 4 | 0.0037–0.0060 / 0.0106 | 0.0401–0.0520 / 0.1093 | 0.0208–0.0226 / 0.1093 | 1.000–1.001 | 0.613 | 0.126 | settling | 0.0118->0.0039 (0.33) | — | 21935 / 182.8 |
| `soft-waves` | 4 | 0.0037–0.0060 / 0.0107 | 0.0288–0.0373 / 0.1298 | 0.0186–0.0196 / 0.1445 | 1.000–1.002 | 0.508 | 0.230 | settling | 0.0078->0.0023 (0.30) | — | 16705 / 139.2 |
| `space-buns` | 4 | 0.0038–0.0061 / 0.0108 | 0.0604–0.0638 / 0.2984 | 0.0428–0.0451 / 0.2984 | 0.998–1.005 | 0.192 | 0.542 | settling | 0.0157->0.0034 (0.21) | — | 13982 / 116.5 |
| `sun-kissed-balayage` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0367 / 0.1251 | 0.0187–0.0198 / 0.1422 | 1.000–1.002 | 0.526 | 0.210 | settling | 0.0081->0.0025 (0.31) | — | 14661 / 122.2 |
| `twin-tails` | 4 | 0.0038–0.0061 / 0.0108 | 0.0269–0.0334 / 0.2041 | 0.0222–0.0239 / 0.2041 | 0.999–1.008 | 0.409 | 0.346 | settling | 0.0096->0.0030 (0.32) | — | 15050 / 125.4 |
| `wavy-bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0146–0.0214 / 0.0552 | 0.0108–0.0131 / 0.0552 | 0.999–1.001 | 0.198 | 0.554 | settling | 0.0025->0.0017 (0.68) | — | 8336 / 69.5 |
| `wolf-cut` | 4 | 0.0038–0.0060 / 0.0108 | 0.0161–0.0208 / 0.0817 | 0.0128–0.0144 / 0.0817 | 0.998–1.000 | 0.296 | 0.464 | settling | 0.0044->0.0017 (0.38) | — | 6544 / 54.5 |

Stability columns report the range of per-phase means and the worst-phase maximum against the profile baseline (canonical rest for relaxed; gait t=0 groom for walk/jog; per-phase values in `metrics.json`/`summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are continuity heuristics (see Method). Motion ms / step ms are host wall-clock diagnostics (not in deterministic metrics), not real-time display FPS.
- Per-phase flags: none (no stability, visual or framing flags on any phase).

## Frames and motion deltas — `relaxed`

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |
|---|---|---:|---:|---|---|---:|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 101 | 0.456 | 140 | 0.443–0.447 | -0.0131->-0.0084 | -0.0018->-0.0002 |
| `auburn-highlights` | 1.28/1.40/1.35/0.79 | 151 | 0.626 | 103 | 0.708–0.748 | +0.0256->+0.0224 | -0.0056->-0.0176 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 127 | 0.633 | 89 | 0.743–0.769 | +0.0296->+0.0229 | +0.0046->+0.0103 |
| `bob-with-bangs` | 0.89/1.01/0.96/0.80 | 186 | 0.604 | 183 | 0.605–0.611 | -0.0018->-0.0021 | +0.0031->+0.0030 |
| `bob-with-curtain-bangs` | 0.89/1.01/0.96/0.81 | 176 | 0.595 | 166 | 0.594–0.598 | +0.0014->+0.0017 | -0.0006->-0.0001 |
| `bob` | 0.89/1.01/0.96/0.79 | 178 | 0.617 | 178 | 0.605–0.615 | -0.0029->-0.0033 | +0.0019->+0.0015 |
| `braid` | 1.12/1.24/1.19/0.82 | 113 | 0.633 | 110 | 0.653–0.664 | +0.0005->+0.0006 | +0.0045->+0.0038 |
| `braided-bun` | 0.89/1.01/0.96/0.82 | 94 | 0.293 | 146 | 0.393–0.519 | +0.0202->+0.0486 | +0.0503->+0.0370 |
| `braided-crown` | 0.89/1.01/0.96/0.81 | 156 | 0.308 | 194 | 0.421–0.517 | +0.0354->+0.0512 | -0.0536->-0.0610 |
| `braided-half-up` | 1.40/1.52/1.47/0.79 | 121 | 0.740 | 117 | 0.740–0.750 | +0.0040->+0.0065 | -0.0086->-0.0116 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 121 | 0.746 | 75 | 0.780–0.788 | +0.0141->+0.0150 | -0.0040->-0.0107 |
| `bubble-ponytail` | 0.91/1.03/0.98/0.81 | 76 | 0.679 | 65 | 0.672–0.691 | +0.0110->+0.0440 | +0.0123->-0.0102 |
| `chignon` | 0.89/1.01/0.96/0.81 | 192 | 0.429 | 192 | 0.556–0.561 | +0.0280->+0.0459 | +0.0029->-0.0170 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 109 | 0.482 | 158 | 0.489–0.497 | -0.0146->-0.0086 | -0.0119->-0.0112 |
| `copper-red` | 1.13/1.25/1.20/0.81 | 139 | 0.591 | 138 | 0.584–0.594 | +0.0000->+0.0014 | +0.0050->+0.0027 |
| `curly-fringe` | 0.89/1.01/0.96/0.79 | 156 | 0.659 | 125 | 0.695–0.721 | +0.0067->+0.0047 | +0.0103->+0.0118 |
| `curly-pixie` | 0.89/1.01/0.96/0.82 | 169 | 0.362 | 176 | 0.370–0.373 | -0.0010->-0.0005 | +0.0085->+0.0083 |
| `curly` | 0.89/1.01/0.96/0.81 | 188 | 0.608 | 135 | 0.650–0.659 | +0.0037->+0.0016 | -0.0058->-0.0043 |
| `dutch-braid` | 0.89/1.01/0.96/0.82 | 194 | 0.472 | 195 | 0.480–0.495 | +0.0114->+0.0240 | +0.0233->+0.0132 |
| `fishtail-braid` | 1.06/1.18/1.13/0.82 | 121 | 0.648 | 55 | 0.686–0.698 | +0.0212->+0.0338 | +0.0238->+0.0322 |
| `fishtail-crown` | 0.89/1.01/0.96/0.80 | 175 | 0.281 | 195 | 0.417–0.528 | +0.0363->+0.0546 | -0.0498->-0.0562 |
| `french-braid` | 0.89/1.01/0.96/0.81 | 196 | 0.505 | 192 | 0.519–0.549 | +0.0184->+0.0278 | +0.0080->+0.0069 |
| `half-up-bun` | 1.31/1.43/1.38/0.79 | 80 | 0.802 | 97 | 0.785–0.789 | +0.0039->+0.0061 | -0.0077->-0.0088 |
| `half-up` | 1.40/1.52/1.47/0.79 | 115 | 0.724 | 87 | 0.728–0.750 | +0.0053->+0.0071 | -0.0080->-0.0087 |
| `high-ponytail` | 1.11/1.23/1.18/0.82 | 127 | 0.694 | 95 | 0.691–0.701 | +0.0011->+0.0010 | +0.0057->+0.0059 |
| `jet-black` | 1.13/1.25/1.20/0.81 | 134 | 0.594 | 136 | 0.590–0.594 | +0.0000->+0.0013 | +0.0050->+0.0028 |
| `lob` | 0.97/1.09/1.04/0.79 | 87 | 0.743 | 77 | 0.742–0.752 | +0.0005->+0.0004 | -0.0197->-0.0231 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 136 | 0.731 | 106 | 0.714–0.729 | +0.0062->+0.0034 | -0.0110->-0.0100 |
| `long-layers` | 1.53/1.65/1.60/0.79 | 141 | 0.711 | 119 | 0.748–0.760 | +0.0134->+0.0152 | +0.0035->-0.0006 |
| `loose-tendrils` | 0.89/1.01/0.96/0.79 | 202 | 0.596 | 202 | 0.592–0.609 | +0.0088->+0.0092 | -0.0000->+0.0051 |
| `low-bun` | 0.89/1.01/0.96/0.80 | 196 | 0.404 | 196 | 0.527–0.579 | +0.0301->+0.0409 | -0.0020->-0.0174 |
| `low-twist` | 0.89/1.01/0.96/0.80 | 195 | 0.425 | 190 | 0.552–0.643 | +0.0281->+0.0440 | +0.0019->-0.0242 |
| `pixie` | 0.89/1.01/0.96/0.82 | 170 | 0.366 | 174 | 0.374–0.380 | -0.0028->-0.0008 | +0.0139->+0.0141 |
| `platinum-blonde` | 1.13/1.25/1.20/0.81 | 134 | 0.586 | 136 | 0.583–0.593 | +0.0005->+0.0016 | +0.0065->+0.0046 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 86 | 0.740 | 59 | 0.769–0.794 | +0.0150->+0.0154 | -0.0113->-0.0167 |
| `ponytail-wrap` | 1.01/1.13/1.08/0.82 | 112 | 0.697 | 98 | 0.690–0.704 | +0.0005->+0.0013 | +0.0050->+0.0046 |
| `salt-and-pepper` | 1.16/1.28/1.23/0.79 | 104 | 0.756 | 73 | 0.768–0.783 | +0.0069->+0.0091 | +0.0073->+0.0039 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 111 | 0.759 | 89 | 0.757–0.773 | +0.0055->+0.0046 | -0.0074->-0.0057 |
| `silver-gray` | 1.13/1.25/1.20/0.81 | 136 | 0.584 | 141 | 0.581–0.584 | +0.0000->+0.0009 | +0.0060->+0.0041 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 83 | 0.751 | 69 | 0.778–0.792 | +0.0133->+0.0137 | -0.0155->-0.0169 |
| `soft-waves` | 1.31/1.43/1.38/0.79 | 122 | 0.735 | 85 | 0.761–0.786 | +0.0119->+0.0158 | +0.0030->-0.0009 |
| `space-buns` | 0.89/1.01/0.96/0.81 | 102 | 0.380 | 132 | 0.474–0.636 | +0.0256->+0.0398 | -0.0240->-0.0262 |
| `sun-kissed-balayage` | 1.35/1.47/1.42/0.79 | 116 | 0.723 | 80 | 0.757–0.781 | +0.0127->+0.0153 | -0.0005->-0.0053 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 102 | 0.705 | 82 | 0.708–0.723 | +0.0242->+0.0234 | +0.0314->+0.0450 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 170 | 0.614 | 177 | 0.592–0.609 | -0.0029->-0.0036 | +0.0016->+0.0016 |
| `wolf-cut` | 0.89/1.01/0.96/0.80 | 142 | 0.704 | 91 | 0.716–0.750 | +0.0016->+0.0027 | +0.0030->+0.0048 |

Rest and every phase of every image profile share identical cameras (validated per preset), so margins, height fractions and coverage/luminance deltas are directly comparable within a row. Coverage deltas are phase minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. For gait profiles the rest frame is the canonical rest groom while phases are posed by the in-place gait, so coverage deltas also include body/head pose changes; stability/continuity use the gait t=0 baseline instead. Across different styles cameras differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and all four views are in `metrics.json`/`summary.json`.

## Distinctness

- Unique `style` archetypes: 29; presets: 46; pairs: 1035.
- Closest pair overall: `chignon` vs `low-twist` — mean abs thumbnail diff 0.2316 (max 20.0).
- Closest distinct-style pair: `braided-crown` (`braided-crown`) vs `fishtail-crown` (`fishtail-crown`) — mean abs diff 0.2501.
- Closest same-style variant pair: `chignon` vs `low-twist` — mean abs diff 0.2316.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `chignon` / `low-twist` | yes | 0.2316 | 20.0 |
| `braided-crown` / `fishtail-crown` | no | 0.2501 | 13.0 |
| `low-bun` / `low-twist` | no | 0.2721 | 23.0 |
| `dutch-braid` / `french-braid` | no | 0.2736 | 23.0 |
| `chignon` / `low-bun` | no | 0.3519 | 23.0 |
| `braided-bun` / `dutch-braid` | no | 0.5639 | 69.0 |
| `braided-bun` / `french-braid` | no | 0.5907 | 64.0 |
| `chignon` / `french-braid` | no | 0.6036 | 50.0 |

## Parameter audit

- Checked 46 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The rest contact sheet and per-preset 2x2 sheets, each image profile's motion contact sheet and strips are the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and measured; per-preset rest sheets are 960x540 (per-view box downscale; `--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 per view, and motion strip cells are 240x135; `--layout split` writes full-resolution rest frames instead. Styles differ in length, silhouette, wave/curl texture, tied/braid construction, baby hairs, hairline shaping and pigment.
- Back views: the round-28 centre-back root-routing limitation (a narrow centre-back parting/bald line on some free styles) remains; free styles are reviewed closed at the back. Tied/braided styles include interleaved plait geometry (crown-tie gather + 3-strand back braids for french/dutch, braid/braided-crown ridges, fishtail herringbone, fishtail-crown around the head, bubble-ponytail segments, braided-half-up, coils and wrap bands for buns/updos); wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair BSDF, not a separate material). These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + motion contact sheets/strips): style silhouettes, lengths and textures are distinct; hairline shaping (widow's peak, part width, irregularity) and baby hairs add a soft/irregular fringe at the hairline and temples; round-35 multi-filament ribbons add sub-fibre lobes with thin gaps and soft edges; round-37 tamed trims; round-38 soft tip alpha fade; round-39 skin-shader fix of the dark parting zigzag; round-40 denser crown/whorl stubble + scalp root-shadow tint; round-41 whorl cluster-bias fix, denser seam/front stubble, 700 baby-hair wisps and extended hairline/temple/part shadow; round-42 60 strips/guide, thinner strips (0.848×), nested 60-LOD; round-43 1,950 long scalp wisps (hairline/temple 1,050, parting seam 500, crown/whorl 400) — hairline edge +6–8%, pink −1.6/−3.3%; round-44 **1,500 mid-guide/end-anchored escape strands** that follow the current solved guide point (fringe/front 500 t 0.25–0.75, mid 500 t 0.40–0.80, ends 500 t 0.80–0.98; 15–45 mm, r 0.04–0.11 mm, 3–6 segments, lighter, tapered, guide-attached) — macro-end/back now show clearly more fine loose curved strands breaking the silhouette (chignon-macro-end edge +9.9%/Laplacian +10.1%, coverage 77.95→81.31%; braid-macro-braid +11.2%/+11.1%; braid-macro-end +16.2%/+15.0%; braid-back +8.3%; curly-side +3.4%), while hairline/parting/crown ROIs and the dark guard (771/120) are unchanged. Remaining visual gaps: front/fringe escapes mostly hidden inside the fringe bundle (hairline unchanged); soft-waves/curly macro-braid gains small; escape/wisp layers are thin ribbon strips, not full fibres; lower-front part still warm/pinkish; crown mean luma roughly flat; baby wisps subtle; stubble sparse on a bald reading; braid still three plaited bundles (not truly woven); crown patches on chignon/bubble-ponytail/sleek-long; some fringe roots still chunky; some flyaways remain straight; some grazing-angle tip glow; and `high-ponytail`/`ponytail-wrap` long flyaway strands at +0.5/+0.8 s. Known limits are reviewed on the sheets: some front-drape or fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a sparser crown/tail than a real ponytail, and `braided-crown`/`fishtail-crown` read as thick crown bands/plait ridges overall. Long styles no longer clip the bottom edge thanks to union auto-framing. No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or motion frames. The `high-ponytail` and `ponytail-wrap` rows show long flyaway strands at +0.5/+0.8 s (node/tip displacement up to ~0.68/0.48 m); these read as attached, windblown flyaways flagged informational `large_motion`, not detached or exploded hair, but are worth improving for those two styles. This is a human visual review, not an automated penetration detector.
- Gait profiles (`walk`/`jog`) are implemented in the CLI (`--motion-profile relaxed,walk,jog`, `gait_hair_physics` opt-in hook in `FemaleDemo`) as real authored `Walk`/`Jog` skeletal cycles played **in place**: root translation is stripped (no world translation/locomotion path), the body is posed by the published skeletal pose (no elastic skin solve), and each hair tick is solved against that pose with roots following the published head matrix (initial guide roots/orientation aligned to the gait t=0 targets; collider rebased with zero surface velocity; baseline gait t=0, root-drift bound 0.25 m). However the checked-in round-44 evidence includes only `relaxed`: a 120-tick `walk` probe on the default groom admitted (`t=1.0 s`), but the full 46-preset `relaxed+walk` run exceeded the round timebox (gait hair retries on curly/braided grooms made it ~3× slower than relaxed), and `jog` at 120 Hz failed at tick 57 (~0.47 s, `hair axial strain exceeds admission limit`). Gait is therefore a documented follow-up; the 1 s window is not a long walk/run, a wind-tunnel or a collision/intrusion test, and stability/continuity remain guide-node heuristics around the solver's contact admission, not a body-surface intersection query. The `relaxed` profile is the round-30 idle-clip gesture (head turn + arm/shoulder raise) with gravity and built-in sinusoidal air; `FemaleDemo` has no separate wind-gust or head-nod control, so those are not claimed.
- Auto-framed front/side/back cameras are fitted to the union of rest+all profile phase hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Solver/generator slow tests (`cargo test --locked -p voxy_demos --lib --features slow-tests ... -- --ignored`) cover every preset's contact admission/settle and the opt-in `gait_hair_physics` hook (authored-gait hair stepping); the gallery itself is an end-to-end preset/evidence check, not a substitute for those solver tests.
- Distinctness thresholds are floors just below the measured minima (margins reported above), not targets; they are asserted in tests with minimum margins (0.01 all/style, 0.02 variants). Related styles/colour variants are the closest pairs; re-tune the floors if those pairs change.
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO, self-shadow and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and `female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render`. Directional self-shadow is produced by the generator in the exposure/AO stream (so it reaches both paths as AO); `self_shadow_strength=0` reproduces the round-30 AO. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.

- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism --rest-sheet-width 960 --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --motion-profile relaxed --motion-image-profiles relaxed`.
- Reproduce (parallel, as generated): `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`.
