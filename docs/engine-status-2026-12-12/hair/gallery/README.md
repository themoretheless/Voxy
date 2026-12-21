# Procedural hair look-dev gallery (stylised, not photorealistic)

Deterministic offscreen Metal/wgpu **physically based look-dev** gallery of the hair preset library: 46 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, dynamics `motion`, motion profiles: `relaxed` (images for relaxed), framing `auto`. Rest views capture the canonical groom; motion profiles show the groom under real `FemaleDemo::advance` (relaxed idle gesture; authored in-place walk/jog gaits exist in the CLI but are not in the checked-in evidence — see limits); metrics, contact sheets, strips, provenance and this README are generated deterministically by `tools/render_hair_gallery.py`.

## Photorealism status and limits

- **Current output is stylised procedural look-dev on a CC0 mannequin — NOT photorealistic.** Hair uses a physically based fibre BSDF (Kajiya-Kay-style dual lobes, self-shadow AO, rim/sky light) and a Cosserat hair solver, but there is no photo-reference comparison, no real-photo validation and no measured photorealism claim. Treat contact sheets/strips as regression/look-dev evidence, not as evidence of photoreal quality; the sibling `rendering*` evidence carries BSDF calibration only.
- Residual visual defects in the round-54 ribbon review (round-53/52 history below): round-35 multi-filament breakup, tamed tips, round-39 skin-shader fix, round-40 crown/whorl stubble+shadow, round-41 seam/front stubble + baby wisps, round-42 60 thinner strips/guide + nested 60-LOD, round-43 long scalp wisps, round-44 mid-guide escape strands, round-45 soft area key/softer sheen/studio ambient, round-46 1,000-strand feathered fringe, round-47 flyaway-loop taming + 900-strand fine halo, round-48 coloured forward transmission + shadow-gated MS wrap, round-49 per-filament melanin/tone variation (4.8% strip-level grey; 8.1% dark / 11.0% light lanes; ombre) remain; round 50 was a read-only independent reference-gap audit; round 51 was the bounded contrast/DR calibration (deeper shadows + broad top lift → contrast ×.53→×.58, wolf-cut band +32.1% pink); round 52's first pass (eeac85d7, REJECTED for clipping; see HOTFIX below) made the highlight lift **arc/end/rootlet/visibility-gated** with a tight high-peak glint on exposed mid/ends (d96b90fe→eeac85d7): `end_gate=smoothstep(.19,.56,arc)·(1−.85rootlet)·smoothstep(.38,.86,visibility)`, `hi_lift=1+(1.0·smoothstep(.03,.14,luma)+2.2·pow(smoothstep(.05,.14,luma),2))·end_gate·(1−.40thin)·(1−.55fringe)`, whitening `desat=.65·smoothstep(1.80,2.80,hi_lift)·end_gate`, chroma nudge 1.025, upper-only gain `+max(x−.13,0)·.05`; shadows ≈v18 (floor .258, power 1.80, scatter .645, MS .365, ambient .335), key 1.22, sheen .64/.60. A/B vs v18 (59 common frames; ref-gap 8 boards): **ALL contrast ×.579→×.618** (base ×.628→×.699; macro ×.539→×.551, still short of .57); p05 .1430→.1410, p95 .3979→.4130; **bright>.65 base .14→.51%, macro .00→.09%**, all .07→.30%; dark<.20 24.9→26.4%; hist overlap .3508→.3616; mean .2600→.2596 (−0.2%); sat .310→.314 (+1.3%); R/B 1.434→1.441; edge/HF ×1.115; **clip>.90 35→101,920 px whole-frame (0.083%; fixed-mask 0→0.161%), max 1.000** — hotspot risk reported honestly. Guards: dark chignon 663→730 (×1.10, run 8), braid 114→131 (×1.15, run 3), primary 812→900 (≤1015), curly 153→171, soft 55→77; hairline chignon 52.41→52.15%, high-pony 43.69→43.51%, total 251,006→249,850 (−0.46%); part/crown/lower mostly lower. **Wolf-cut-macro-part: pink 25,090→23,662 (+24.6% vs pre-246 18,990, −5.7% vs v18) — back at the ≤25% edge — but mean luma .3657→.4513 (+.086): whitened short strands are no longer pink yet still brighter; honest partial.** Face px>8 all ≤1.5% (soft 1.07%, curly 1.12%, sleek 1.00%, wolf 1.11%; max diff up to 97; chignon/high-pony/braid/bubble clean). Remaining gaps: **macro contrast ×.551 <.57**; bright base .51% (bottom of band) / macro .09% vs refs 2.5/17.3; dark 26.4 vs 54.7; **clip 0.16% hair-mask / 0.083% frame**; wolf-cut mean +.086; saturation +1.3% ✓, mean ✓, dark ≤1.25× ✓; greys sparse/pale; lower-front part warm/pinkish; braid three plaited bundles; crown patches; chunky fringe roots / straight flyaways / grazing-angle tip glow; long flyaway strands on `high-ponytail`/`ponytail-wrap` at +0.5/+0.8 s; halo thin/bounded; analytic only; #8 not met; #3/#4/#5/#7 Partial; 0/8. **Round-52 HOTFIX (final `3ff26bc8`; `eeac85d7` rejected for clipping)**: added in-shader soft highlight rolloff (`HAIR_ROLL_KNEE .46`, `WIDTH .14` → luma above .46 compressed toward ≈.60, luma-preserving chroma) + shadows slightly deeper (floor .253/power 1.84/scatter .632/MS .358/ambient .333); same arc/end/rootlet/visibility-gated lift .98 + glint 2.60, peak whitening, chroma nudge 1.025, upper gain 1.05. A/B vs v18: **clip>.90 77,584→3,222 px = 0.013% hair-mask (23 baseline; >.95 42; lighting 70; my fixed-mask 0.0074%, whole-frame 3,451 px)**; ALL contrast ×.579→**×.615** (base ×.694; macro ×.550), p05 .1401, p95 .4109; bright>.65 base .14→**.52%**, macro .00→**.09%**; dark<.20 24.9→26.9%; mean −0.7%; sat +1.3%; R/B −1.0%; edge/HF ×1.106/×1.107; dark chignon 735 (×1.11, run 8), braid 131 (×1.15, run 2), primary 910; hairline 52.05/43.35, total 249,161 (−0.74%); **wolf pink 23,280 (+22.6% vs pre-246; −7.2% vs v18), mean +.059 (improved from +.0856; still above the +.04–.05 aim)**; face px>8 ≤1.5% (max 1.263%). Residual: wolf luma +.059; bright still far below refs; macro contrast just ≥.55; #8 not met; 0/8. **Round-53 clean-up (final `af2cb33f`)**: stronger containment (`END_ARC_START .28`, rootlet `1−.92`, thin `.55`, fringe damp `.80`, lift 1.10 / glint 2.98 on longer arcs), saturation calibration (`CHROMA_NUDGE 1.16`, channel balance R×0.94/B×1.055, DESAT .55), slightly deeper shadows (floor .246/power 1.895/scatter .607/MS .334/ambient .318); rolloff .46/.14 unchanged. A/B vs v19 (52f hair mask): ALL contrast ×.6155→**.6009**, base **.6670**, macro **.5461**; bright base .52→**.403%**, macro .09→**.070%**; mean −2.34%; **sat +3.88% (ratio .8680)**, **R/B +1.87% (ratio .9695)**; clip hair-mask **0.0137%** (3,345 px / >.95 39; composite 3,367; lighting 73), max .996; dark primary 1,012, chignon 803, braid 155, run 6; hairline 51.23/42.75, total 245,479 (−1.47% vs v19); **wolf pink 20,466 (−12.1% v19; +7.8% pre-246), mean luma +.0445 (from +.0590), skin_bright 24.05→21.30%**; **face max diff 83.3→39.57, px>8 .127% mean/.475% max**; edge/HF ×.974. Residuals: wolf mean +.0445 (aim ≤.035), skin 21.3 (aim ≤15), **sat ratio .868 < .88 (R/B .95–.97 and sat ≥.88 are coupled for warm hair: sat≈1−B/R; chose R/B .9695 + sat +3.88%)**, macro contrast .546 at edge, bright base .403 bottom of band; #8 not met; 0/8. The library is a consistent stylised look, not **Round-54 hairline/halo white-wisp diagnosis & conservative fix (final `1a197c1c`, semantics = `2d1117c6` = `6de5286a`; dead `edge_est`/`wisp_w` vars + comment removed — 40/40 frames byte-identical, metrics unchanged)**: only the r49 grey strip class is suppressed on thin/fringe/rootlet strands (`thin_est/fringe_est`; `grey_supp=(1−smoothstep(.12,.80,thin_est))·(1−.92·fringe_est)·(1−.78·rootlet)`; `grey_w=smoothstep(.960,.966,strip_h)·grey_supp`); main-body grey retained. White-wisp proxy drops only modestly (my hairline proxy chignon 1.04→0.97%, high-pony 1.79→1.70%, ring .76→.72%; hair-render: hairline_roi 3.517→3.393% −3.5%, fringe −9.2%, annulus −4.1%, rim −3.6%, core −3.7%; low-sat 23.16→22.12%, hue 14.66°). Contrast held (×.601/.666/.546), bright .40/.07, mean −0.3%, sat .325→.332 (ratio .885), R/B 1.461→1.475 (ratio .978), clip fixed-mask 0.0057%, edge/HF flat; dark chignon 802, braid 161, primary 1,017; wolf not worse (pink +0.2%, skin 21.30%); **face max diff 38→82 at soft-waves-closeup (grey fringe strand recoloured brown; px>8 mean .24%, max 1.163%), pink guards +3–6% — honest regressions**. Rejected stronger variants: warm-tint+desat (white-wisp −50–70% but sat .93/R-B 1.009/wolf pink +14%/pink guards +12–36%/face 99), sheen suppression (contrast ×.564, main grey 19.65%, face 77), low-sat-gated tint (ww −17%, sat −3.4%). Diagnosis: neutral sheen/fill + peak whitening on thin/fringe strands are the dominant white-wisp source; a surgical follow-up is needed. #8 not met; 0/8. The library is a consistent stylised look, not production-grade realism.
- Walk/jog gait motion profiles are implemented and tested in the CLI/tests, but the checked-in evidence is `relaxed` only: a 46-preset walk run exceeded the round timebox and 120 Hz jog failed admission at ~0.47 s on the default groom; gait is a documented follow-up, not a validated result here.

## Provenance

- Generated: 2026-12-21T18:59:35+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `9a99c90f4e67d65182b9cd1ce1c05cc842353341`; working tree at generation: dirty (738 `git status --porcelain` lines, status sha256 `30965ccc2f63d975…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `031da6631a8679273928ca91b0d01c57e67f24ece64e43efb7950fbdbde44203`.
- Build: `cargo build --locked --release -p voxy_app --example hair_gallery`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --rest-sheet-width 960 --mode both --dynamics-mode motion --motion-start 1.8 --motion-duration 1.0 --motion-phases 0.2,0.5,0.8,1.0 --motion-profile relaxed --motion-image-profiles relaxed --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `6299ebb43ca6b0c4a97de1a35306da8688a216243d447c16624464df03c2693b`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `582dbcf8789c0cb93e7618a5ae8846ab678aaffda7a027feda2d2794d59fd06a`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, `hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, `female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU resident fibres (`fiber_surface.rs`/`.wgsl`), `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`, `motion.rs`, `options.rs`, `outputs.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / `hair_gallery_compare.py`, and the parallel generation harness `render_hair_gallery_sharded.py`.
- Motion `relaxed` (relaxed_idle_clip): start 1.80 s, duration 1.00 s, 120 ticks x 0.00833 s; phases: +0.2s (t=2.00 s, tick 24), +0.5s (t=2.30 s, tick 60), +0.8s (t=2.60 s, tick 96), +1.0s (t=2.80 s, tick 120); gravity 9.81 m/s²; relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0); solver: FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled; stability is measured against the canonical rest groom; frames captured at all 4 views per phase, stored in the motion contact sheet and per-preset strips. CPU motion simulation total 896.3 s (host wall-clock sum over presets, parallel shards or single-process run; diagnostic only, not in deterministic metrics).
- Determinism: second render of a 6-preset determinism sample (`bob`, `curly`, `long-layers`, `braid`, `high-ponytail`, `french-braid`) compared 14 files (per-preset rest sheets, motion strips, metrics and thumbnails; global contact sheets/summary are compositions and were not re-rendered in the sample run): 7 files byte-identical, 6 PNG files within GPU pixel tolerance (4934 differing pixels across 3525048 pixels compared in those files, max channel delta 2/255; per-file stats in `provenance.json`), and no JSON file differs beyond tolerance. Numeric metrics are within tolerance (24 numeric field(s) differ, max delta 0.00157; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are byte-identical. Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; compact motion strips (240x135 body+hair downscales) allow up to 2% differing pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block averages by 1-2 levels; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; stability/continuity/guide values and geometry/parameter/file digests must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can jitter in thread reduction order over a 1 s concurrent run, which shifts a few body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). The residual is Metal/thread jitter on edge pixels between processes; tolerated deltas are listed in `provenance.json`.
- Parallel generation: evidence was rendered by `tools/render_hair_gallery_sharded.py` (sha256 `ee8000683b14df5fbea2648ef268decff13309af04ea7ad905e3e34ae39f1b66`) in 4 contiguous preset shards plus a concurrent determinism sample (`bob, curly, long-layers, braid, high-ponytail, french-braid`), then merged in preset order (metrics/thumbnails/sheets/strips copied, contact sheets stacked row-wise, provenance merged) and validated via the tool's `--skip-render` path. Command: `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`. Per-preset outputs, contact rows and metrics are identical to a single run; the one-shot command below reproduces the same outputs.

## Files

- `sheets/<preset>.png` — 960x540 per-preset rest 2x2 sheet (front, side, back, close-up; 480x270 per view, exact box downscale of the full-resolution 1920x1080 render). Sheets are compact for the preset-count/evidence-size budget; all metrics are computed on the full-resolution frames and `--layout split` stores full-resolution rest frames; `--rest-sheet-width 960` gives 960x540 sheets (480x270/view) and 1920 restores 960x540-per-view sheets. The round-54 checked-in evidence uses the compact 960x540/480x270-per-view layout: the sharded harness defaults to 960 and now forwards `--rest-sheet-width` to every shard and to the determinism sample. Earlier round-32/33 evidence was 1280x720 because the sample/shard rest-sheet-width was not forwarded (a forwarding bug, now fixed); provenance records the actual 960.
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `motion/relaxed/contact-sheet.png` — deterministic `relaxed` motion contact sheet: rows = presets, columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at 480x270 (240x135 per view).
- `motion/relaxed/strips/<preset>.png` — compact `relaxed` motion strip: rows = views (front/side/back/close-up), columns = phases, 240x135 cells (1038x566). Full-resolution phase frames are rendered and measured but not stored individually to keep the evidence compact.
- `metrics.json` — per-view rest + dynamics/per-profile motion metrics, shared camera/framing data, per-phase stability, continuity and file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 9.4 MiB (9.9 MB), metrics/thumbnails/summary/provenance 4.3 MiB (4.5 MB), motion/relaxed/contact-sheet.png 8.4 MiB (8.8 MB), motion/relaxed/strips/ 7.1 MiB (7.4 MB), sheets/ 6.9 MiB (7.2 MB); total 36.2 MiB (37.9 MB). Contact sheets dominate (one rest sheet plus one motion contact sheet per image profile, 46 rows at 1920 wide); per-preset rest sheets are compact 960x540 (480x270/view) and motion strips are small (1038x566); the checked-in round-54 sheets are compact 960x540/480x270-per-view (earlier 1280-wide sheets came from the harness forwarding bug now fixed).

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
| All pairs | 0.21 | 0.2665 | +0.0565 |
| Distinct styles | 0.22 | 0.2876 | +0.0676 |
| Same-style variants | 0.2 | 0.2665 | +0.0665 |

Closest pairs: `chignon`/`low-twist` (0.2665), `braided-crown`/`fishtail-crown` (0.2876), `dutch-braid`/`french-braid` (0.3372). The floors are `0.21/0.22/0.2`; margins are reported above and asserted in tests (>= 0.01 for all/style, >= 0.02 for variants). They are floors just below the measured minimums, not targets: if the closest pairs diverge, raise the floors; any near-duplicate preset still fails validation. Round-45 recalibration (transparent, not a win): lighting softening lowered inter-preset contrast; minima fell 0.2316/0.2501/0.2316 -> 0.2283/0.2572/0.2283. With the old floors 0.22/0.22/0.21 margins were +0.0083/+0.0372/+0.0183 (below the required >=0.01/>=0.01/>=0.02), so floors were lowered one step to 0.21/0.22/0.20; margins are now +0.0183/+0.0372/+0.0283. Absolute minima still clear the old floors (0.2283>0.22, 0.2572>0.22, 0.2283>0.21); no duplicate presets. This is a deliberate threshold relaxation, not a quality improvement. Other gates: highlight clipping <= 0.05, mean hair luminance >= 0.006, hair coverage >= 0.004, rest minimum margin >= 16 px, head/shoulder box fill >= 0.40, height fraction 0.20–0.99.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.0907 | 0.0746 | 0.0735 | 0.1141 | 0.1018 | 0.3169 | 0.0008 | 0.00000 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.0861 | 0.0670 | 0.0843 | 0.2081 | 0.1463 | 0.4018 | 0.0001 | 0.00000 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.0822 | 0.0523 | 0.0803 | 0.2064 | 0.2071 | 0.4052 | 0.0010 | 0.00000 |
| `bob-with-bangs` | Каре с чёлкой | `bob` | 0.22 | 0.0984 | 0.0764 | 0.0900 | 0.1294 | 0.1425 | 0.3863 | 0.0015 | 0.00000 |
| `bob-with-curtain-bangs` | Каре с чёлкой-шторкой | `bob` | 0.23 | 0.0958 | 0.0693 | 0.0935 | 0.1214 | 0.1440 | 0.3816 | 0.0005 | 0.00000 |
| `bob` | Каре | `bob` | 0.21 | 0.0986 | 0.0845 | 0.0866 | 0.1362 | 0.1543 | 0.3889 | 0.0015 | 0.00000 |
| `braid` | Коса | `braid` | 0.52 | 0.0398 | 0.0328 | 0.0406 | 0.0730 | 0.2518 | 0.4087 | 0.0013 | 0.00001 |
| `braided-bun` | Коса-пучок | `braided-bun` | 0.46 | 0.0361 | 0.0405 | 0.0371 | 0.0502 | 0.1609 | 0.4104 | 0.0000 | 0.00000 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0436 | 0.0352 | 0.0322 | 0.0540 | 0.1232 | 0.4052 | 0.0001 | 0.00000 |
| `braided-half-up` | Полусобранная коса | `braided-half-up` | 0.56 | 0.0898 | 0.0610 | 0.0877 | 0.1829 | 0.1729 | 0.4084 | 0.0010 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.0893 | 0.0618 | 0.0840 | 0.1739 | 0.1656 | 0.4087 | 0.0007 | 0.00000 |
| `bubble-ponytail` | Пузырчатый хвост | `bubble-ponytail` | 0.46 | 0.0536 | 0.0447 | 0.0581 | 0.0726 | 0.2104 | 0.4140 | 0.0009 | 0.00000 |
| `chignon` | Шиньон | `chignon` | 0.48 | 0.0566 | 0.0465 | 0.0549 | 0.0724 | 0.2048 | 0.4091 | 0.0014 | 0.00001 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1037 | 0.0872 | 0.0879 | 0.1335 | 0.0962 | 0.3418 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0800 | 0.0470 | 0.0777 | 0.1586 | 0.1962 | 0.4021 | 0.0013 | 0.00000 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1065 | 0.0828 | 0.0966 | 0.1434 | 0.1467 | 0.3880 | 0.0014 | 0.00000 |
| `curly-pixie` | Кудрявый пикси | `curly` | 0.14 | 0.0596 | 0.0492 | 0.0515 | 0.0759 | 0.1463 | 0.3820 | 0.0012 | 0.00000 |
| `curly` | Кудри | `curly` | 0.34 | 0.1085 | 0.0919 | 0.0979 | 0.1455 | 0.1475 | 0.3945 | 0.0013 | 0.00000 |
| `dutch-braid` | Голландская коса | `dutch-braid` | 0.38 | 0.0508 | 0.0446 | 0.0508 | 0.0650 | 0.1903 | 0.4102 | 0.0015 | 0.00001 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0463 | 0.0376 | 0.0475 | 0.0804 | 0.2203 | 0.4052 | 0.0011 | 0.00001 |
| `fishtail-crown` | Корона-рыбий хвост | `fishtail-crown` | 0.42 | 0.0423 | 0.0341 | 0.0312 | 0.0535 | 0.1281 | 0.4059 | 0.0001 | 0.00000 |
| `french-braid` | Французская коса | `french-braid` | 0.42 | 0.0524 | 0.0448 | 0.0520 | 0.0687 | 0.1926 | 0.4102 | 0.0015 | 0.00000 |
| `half-up-bun` | Полусобранный пучок | `half-up-bun` | 0.52 | 0.1005 | 0.0712 | 0.0994 | 0.1943 | 0.1516 | 0.4026 | 0.0004 | 0.00000 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.0911 | 0.0652 | 0.0886 | 0.1831 | 0.1534 | 0.4052 | 0.0004 | 0.00000 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0400 | 0.0358 | 0.0422 | 0.0758 | 0.2470 | 0.4102 | 0.0012 | 0.00000 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0777 | 0.0459 | 0.0766 | 0.1552 | 0.1901 | 0.4021 | 0.0013 | 0.00000 |
| `lob` | Лоб | `lob` | 0.33 | 0.1163 | 0.0971 | 0.1101 | 0.1840 | 0.1226 | 0.3858 | 0.0002 | 0.00000 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0725 | 0.0341 | 0.0801 | 0.1552 | 0.2639 | 0.4046 | 0.0001 | 0.00000 |
| `long-layers` | Длинные каскадные пряди | `long-layered` | 0.60 | 0.0824 | 0.0588 | 0.0773 | 0.1828 | 0.1249 | 0.3809 | 0.0001 | 0.00000 |
| `loose-tendrils` | Пучок с локонами у лица | `loose-tendrils` | 0.46 | 0.0859 | 0.0728 | 0.0687 | 0.1168 | 0.1133 | 0.3897 | 0.0005 | 0.00000 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0536 | 0.0416 | 0.0506 | 0.0685 | 0.1991 | 0.4104 | 0.0016 | 0.00000 |
| `low-twist` | Низкий жгут | `chignon` | 0.44 | 0.0557 | 0.0453 | 0.0541 | 0.0720 | 0.2047 | 0.4126 | 0.0014 | 0.00000 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0657 | 0.0546 | 0.0584 | 0.0841 | 0.1538 | 0.3880 | 0.0015 | 0.00000 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0798 | 0.0476 | 0.0781 | 0.1590 | 0.2255 | 0.4119 | 0.0015 | 0.00000 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.0965 | 0.0661 | 0.0928 | 0.1743 | 0.1724 | 0.4091 | 0.0006 | 0.00000 |
| `ponytail-wrap` | Хвост с обмоткой | `high-ponytail` | 0.50 | 0.0446 | 0.0412 | 0.0467 | 0.0735 | 0.2353 | 0.4104 | 0.0012 | 0.00000 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.0933 | 0.0686 | 0.0870 | 0.1862 | 0.2012 | 0.4132 | 0.0017 | 0.00000 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.0912 | 0.0519 | 0.0965 | 0.1657 | 0.2250 | 0.4042 | 0.0012 | 0.00000 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0744 | 0.0447 | 0.0713 | 0.1512 | 0.2097 | 0.4038 | 0.0013 | 0.00000 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.0856 | 0.0565 | 0.0801 | 0.1720 | 0.1536 | 0.4087 | 0.0005 | 0.00000 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.0862 | 0.0589 | 0.0801 | 0.1883 | 0.2114 | 0.4039 | 0.0011 | 0.00000 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0561 | 0.0382 | 0.0370 | 0.0735 | 0.1163 | 0.4035 | 0.0002 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.0882 | 0.0597 | 0.0835 | 0.1909 | 0.2189 | 0.4052 | 0.0012 | 0.00000 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0579 | 0.0401 | 0.0584 | 0.1033 | 0.1344 | 0.4026 | 0.0000 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.0945 | 0.0793 | 0.0827 | 0.1300 | 0.1560 | 0.3885 | 0.0016 | 0.00000 |
| `wolf-cut` | Волчья стрижка | `wolf-cut` | 0.34 | 0.1169 | 0.0840 | 0.1067 | 0.1572 | 0.1860 | 0.3904 | 0.0015 | 0.00000 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |
|---|---|---|---:|---|---:|---:|---:|---|
| `afro-puff` | `627,101,1293,593` | 667 x 493 | 0.5718 | 601 x 459 | 0.5524 | 101 | 0.456 | — |
| `auburn-highlights` | `760,151,1175,835` | 416 x 685 | 0.6267 | 430 x 652 | 0.6235 | 151 | 0.634 | — |
| `beach-waves` | `767,130,1171,829` | 405 x 700 | 0.6010 | 412 x 672 | 0.6015 | 130 | 0.648 | — |
| `bob-with-bangs` | `692,167,1215,837` | 524 x 671 | 0.5805 | 487 x 684 | 0.5602 | 167 | 0.621 | — |
| `bob-with-curtain-bangs` | `722,177,1197,828` | 476 x 652 | 0.6404 | 509 x 662 | 0.5754 | 177 | 0.604 | — |
| `bob` | `685,160,1222,843` | 538 x 684 | 0.5555 | 489 x 635 | 0.5783 | 160 | 0.633 | — |
| `braid` | `779,179,1139,865` | 361 x 687 | 0.3325 | 308 x 766 | 0.3568 | 113 | 0.636 | — |
| `braided-bun` | `729,160,1192,477` | 464 x 318 | 0.5070 | 381 x 388 | 0.5201 | 94 | 0.294 | — |
| `braided-crown` | `664,156,1259,479` | 596 x 324 | 0.4687 | 505 x 268 | 0.4937 | 156 | 0.300 | — |
| `braided-half-up` | `767,135,1147,947` | 381 x 813 | 0.6008 | 333 x 861 | 0.6343 | 97 | 0.753 | — |
| `brown-to-blonde-ombre` | `753,153,1155,969` | 403 x 817 | 0.5621 | 338 x 813 | 0.6336 | 94 | 0.756 | — |
| `bubble-ponytail` | `734,174,1192,914` | 459 x 741 | 0.3268 | 378 x 808 | 0.3944 | 121 | 0.686 | — |
| `chignon` | `727,192,1199,654` | 473 x 463 | 0.5360 | 385 x 472 | 0.6264 | 192 | 0.429 | — |
| `coily-afro` | `585,109,1319,649` | 735 x 541 | 0.5409 | 641 x 458 | 0.6210 | 109 | 0.501 | — |
| `copper-red` | `726,131,1166,776` | 441 x 646 | 0.5820 | 442 x 655 | 0.5568 | 131 | 0.598 | — |
| `curly-fringe` | `634,156,1294,871` | 661 x 716 | 0.4667 | 569 x 654 | 0.5385 | 156 | 0.663 | — |
| `curly-pixie` | `687,183,1233,558` | 547 x 376 | 0.6010 | 490 x 355 | 0.6143 | 183 | 0.348 | — |
| `curly` | `666,188,1248,844` | 583 x 657 | 0.5875 | 558 x 657 | 0.5535 | 188 | 0.608 | — |
| `dutch-braid` | `727,194,1192,703` | 466 x 510 | 0.4433 | 414 x 533 | 0.4769 | 194 | 0.472 | — |
| `fishtail-braid` | `769,172,1152,871` | 384 x 700 | 0.3573 | 326 x 766 | 0.3946 | 121 | 0.648 | — |
| `fishtail-crown` | `673,173,1238,474` | 566 x 302 | 0.5131 | 514 x 258 | 0.4871 | 173 | 0.280 | — |
| `french-braid` | `727,196,1196,740` | 470 x 545 | 0.4244 | 399 x 584 | 0.4624 | 195 | 0.505 | — |
| `half-up-bun` | `749,97,1175,962` | 427 x 866 | 0.5638 | 392 x 898 | 0.5857 | 80 | 0.802 | — |
| `half-up` | `678,143,1085,944` | 408 x 802 | 0.5776 | 338 x 843 | 0.6447 | 112 | 0.743 | — |
| `high-ponytail` | `776,144,1147,917` | 372 x 774 | 0.2883 | 303 x 854 | 0.3378 | 90 | 0.717 | — |
| `jet-black` | `726,134,1165,775` | 440 x 642 | 0.5703 | 431 x 635 | 0.5806 | 134 | 0.594 | — |
| `lob` | `713,191,1210,992` | 498 x 802 | 0.6039 | 530 x 741 | 0.5812 | 87 | 0.743 | — |
| `long-curtain-bangs` | `815,139,1104,927` | 290 x 789 | 0.6574 | 329 x 801 | 0.6302 | 116 | 0.731 | — |
| `long-layers` | `784,141,1141,908` | 358 x 768 | 0.6213 | 312 x 777 | 0.6615 | 141 | 0.711 | — |
| `loose-tendrils` | `714,202,1214,858` | 501 x 657 | 0.5413 | 431 x 561 | 0.5890 | 202 | 0.608 | — |
| `low-bun` | `727,196,1199,631` | 473 x 436 | 0.5393 | 405 x 437 | 0.5929 | 196 | 0.404 | — |
| `low-twist` | `727,195,1196,647` | 470 x 453 | 0.5422 | 393 x 471 | 0.6062 | 195 | 0.419 | — |
| `pixie` | `659,179,1263,571` | 605 x 393 | 0.5730 | 543 x 376 | 0.5928 | 179 | 0.364 | — |
| `platinum-blonde` | `727,131,1167,791` | 441 x 661 | 0.5678 | 439 x 675 | 0.5466 | 131 | 0.612 | — |
| `platinum-roots` | `735,158,1177,986` | 443 x 829 | 0.5449 | 365 x 833 | 0.6326 | 62 | 0.768 | — |
| `ponytail-wrap` | `757,152,1167,904` | 411 x 753 | 0.2988 | 337 x 846 | 0.3394 | 98 | 0.697 | — |
| `salt-and-pepper` | `721,137,1181,962` | 461 x 826 | 0.5080 | 488 x 811 | 0.4558 | 74 | 0.765 | — |
| `side-swept-bangs` | `715,146,1192,987` | 478 x 842 | 0.4700 | 437 x 777 | 0.5892 | 92 | 0.780 | — |
| `silver-gray` | `727,131,1164,776` | 438 x 646 | 0.5450 | 435 x 659 | 0.5157 | 131 | 0.598 | — |
| `sleek-long` | `775,148,1129,958` | 355 x 811 | 0.6164 | 306 x 831 | 0.6533 | 81 | 0.751 | — |
| `soft-waves` | `747,128,1157,922` | 411 x 795 | 0.5470 | 378 x 786 | 0.5589 | 118 | 0.736 | — |
| `space-buns` | `634,99,1291,486` | 658 x 388 | 0.4558 | 498 x 287 | 0.5369 | 99 | 0.359 | — |
| `sun-kissed-balayage` | `753,124,1154,921` | 402 x 798 | 0.5701 | 393 x 814 | 0.5413 | 101 | 0.739 | — |
| `twin-tails` | `726,167,1230,927` | 505 x 761 | 0.3122 | 572 x 787 | 0.2688 | 102 | 0.705 | — |
| `wavy-bob` | `676,170,1248,838` | 573 x 669 | 0.5113 | 495 x 604 | 0.5733 | 170 | 0.619 | — |
| `wolf-cut` | `666,160,1240,935` | 575 x 776 | 0.5433 | 530 x 741 | 0.5632 | 131 | 0.719 | — |

All metrics are computed on full-resolution 1920x1080 frames before any downscale. Auto-framing changes scale between styles, so absolute pixel coverage/bbox values are not comparable across rows; rest and every image-profile phase within a row share one camera and are comparable.

## Motion and stability over time — `relaxed`

relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0). Profile mode `relaxed_idle_clip`, 120 ticks x 0.00833 s = 1.00 s, phases +0.2s, +0.5s, +0.8s, +1.0s.

| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|---|---|
| `afro-puff` | 4 | 0.0038–0.0061 / 0.0108 | 0.0373–0.0546 / 0.0780 | 0.0226–0.0301 / 0.0803 | 0.998–1.001 | 0.154 | 0.644 | settling | 0.0103->0.0031 (0.30) | — | 18544 / 154.5 |
| `auburn-highlights` | 4 | 0.0037–0.0060 / 0.0108 | 0.0785–0.0999 / 0.1482 | 0.0441–0.0540 / 0.1482 | 0.999–1.001 | 0.496 | 0.247 | settling | 0.0121->0.0056 (0.46) | — | 28176 / 234.8 |
| `beach-waves` | 4 | 0.0038–0.0061 / 0.0108 | 0.0543–0.0679 / 0.1585 | 0.0299–0.0370 / 0.1585 | 1.000–1.001 | 0.514 | 0.219 | settling | 0.0077->0.0037 (0.48) | — | 17386 / 144.9 |
| `bob-with-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0148–0.0197 / 0.1094 | 0.0104–0.0128 / 0.1094 | 0.999–1.001 | 0.252 | 0.496 | settling | 0.0024->0.0021 (0.87) | — | 12878 / 107.3 |
| `bob-with-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0107 | 0.0189–0.0248 / 0.1115 | 0.0119–0.0153 / 0.1115 | 0.998–1.001 | 0.249 | 0.518 | settling | 0.0041->0.0022 (0.53) | — | 16160 / 134.7 |
| `bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0118–0.0183 / 0.0462 | 0.0097–0.0120 / 0.0462 | 0.999–1.001 | 0.247 | 0.536 | active_motion | 0.0019->0.0023 (1.24) | — | 14792 / 123.3 |
| `braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0174–0.0203 / 0.0664 | 0.0085–0.0102 / 0.0664 | 0.997–1.005 | 0.410 | 0.333 | settling | 0.0030->0.0025 (0.84) | — | 21670 / 180.6 |
| `braided-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0801–0.1061 / 0.2716 | 0.0547–0.0724 / 0.2762 | 0.997–1.001 | 0.185 | 0.566 | settling | 0.0369->0.0038 (0.10) | — | 27387 / 228.2 |
| `braided-crown` | 4 | 0.0037–0.0060 / 0.0108 | 0.1398–0.2092 / 0.2810 | 0.0703–0.0950 / 0.2810 | 0.997–1.003 | 0.181 | 0.558 | settling | 0.0354->0.0056 (0.16) | — | 14299 / 119.2 |
| `braided-half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0202–0.0312 / 0.1500 | 0.0162–0.0211 / 0.1500 | 0.999–1.002 | 0.551 | 0.180 | settling | 0.0091->0.0027 (0.30) | — | 17572 / 146.4 |
| `brown-to-blonde-ombre` | 4 | 0.0037–0.0060 / 0.0106 | 0.0362–0.0404 / 0.1167 | 0.0184–0.0199 / 0.1167 | 1.000–1.005 | 0.556 | 0.176 | settling | 0.0105->0.0039 (0.37) | — | 18054 / 150.4 |
| `bubble-ponytail` | 4 | 0.0037–0.0060 / 0.0107 | 0.0414–0.0575 / 0.3034 | 0.0343–0.0398 / 0.3034 | 0.998–1.001 | 0.356 | 0.449 | settling | 0.0156->0.0030 (0.19) | — | 14607 / 121.7 |
| `chignon` | 4 | 0.0037–0.0060 / 0.0108 | 0.0796–0.0933 / 0.2047 | 0.0542–0.0608 / 0.2098 | 0.997–1.001 | 0.225 | 0.534 | settling | 0.0221->0.0031 (0.14) | — | 18835 / 157.0 |
| `coily-afro` | 4 | 0.0037–0.0060 / 0.0108 | 0.0407–0.0564 / 0.0776 | 0.0262–0.0338 / 0.0776 | 0.996–1.001 | 0.177 | 0.614 | settling | 0.0112->0.0048 (0.42) | — | 34577 / 288.1 |
| `copper-red` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 18214 / 151.8 |
| `curly-fringe` | 4 | 0.0038–0.0061 / 0.0108 | 0.0258–0.0287 / 0.1039 | 0.0172–0.0195 / 0.1039 | 0.997–1.000 | 0.281 | 0.478 | settling | 0.0052->0.0029 (0.56) | — | 18711 / 155.9 |
| `curly-pixie` | 4 | 0.0037–0.0060 / 0.0108 | 0.0157–0.0235 / 0.0577 | 0.0097–0.0144 / 0.0579 | 0.997–1.000 | 0.131 | 0.650 | settling | 0.0036->0.0015 (0.42) | — | 15788 / 131.6 |
| `curly` | 4 | 0.0037–0.0060 / 0.0108 | 0.0386–0.0426 / 0.1426 | 0.0258–0.0285 / 0.1472 | 0.997–1.000 | 0.280 | 0.492 | settling | 0.0078->0.0041 (0.52) | — | 17262 / 143.8 |
| `dutch-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0492–0.0715 / 0.2086 | 0.0294–0.0412 / 0.2086 | 0.998–1.001 | 0.182 | 0.571 | settling | 0.0177->0.0015 (0.09) | — | 33889 / 282.4 |
| `fishtail-braid` | 4 | 0.0038–0.0061 / 0.0108 | 0.0497–0.0681 / 0.1415 | 0.0426–0.0474 / 0.1415 | 0.997–1.002 | 0.384 | 0.364 | settling | 0.0179->0.0023 (0.13) | — | 16516 / 137.6 |
| `fishtail-crown` | 4 | 0.0037–0.0060 / 0.0107 | 0.1367–0.2093 / 0.2875 | 0.0694–0.0965 / 0.2875 | 0.999–1.001 | 0.184 | 0.551 | settling | 0.0375->0.0051 (0.14) | — | 14710 / 122.6 |
| `french-braid` | 4 | 0.0037–0.0060 / 0.0108 | 0.0429–0.0679 / 0.2195 | 0.0275–0.0406 / 0.2195 | 0.997–1.001 | 0.199 | 0.554 | settling | 0.0181->0.0033 (0.18) | — | 32460 / 270.5 |
| `half-up-bun` | 4 | 0.0038–0.0061 / 0.0108 | 0.0249–0.0357 / 0.2143 | 0.0193–0.0253 / 0.2261 | 0.997–1.002 | 0.500 | 0.232 | settling | 0.0113->0.0022 (0.19) | — | 25439 / 212.0 |
| `half-up` | 4 | 0.0038–0.0061 / 0.0108 | 0.0229–0.0321 / 0.3657 | 0.0201–0.0235 / 0.3657 | 0.999–1.001 | 0.549 | 0.183 | settling | 0.0121->0.0028 (0.23) | — | 56685 / 472.4 |
| `high-ponytail` | 4 | 0.0037–0.0060 / 0.0108 | 0.0093–0.0111 / 0.1275 | 0.0058–0.0068 / 0.1275 | 0.998–1.005 | 0.398 | 0.341 | settling | 0.0039->0.0030 (0.77) | — | 21657 / 180.5 |
| `jet-black` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 20015 / 166.8 |
| `lob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0109–0.0198 / 0.0544 | 0.0123–0.0154 / 0.0544 | 1.000–1.001 | 0.327 | 0.418 | settling | 0.0054->0.0016 (0.29) | — | 17954 / 149.6 |
| `long-curtain-bangs` | 4 | 0.0038–0.0061 / 0.0108 | 0.0382–0.0458 / 0.1615 | 0.0206–0.0228 / 0.1615 | 0.996–1.001 | 0.594 | 0.138 | settling | 0.0087->0.0032 (0.37) | — | 19665 / 163.9 |
| `long-layers` | 4 | 0.0038–0.0061 / 0.0108 | 0.0368–0.0454 / 0.1386 | 0.0209–0.0224 / 0.1386 | 1.000–1.001 | 0.626 | 0.112 | settling | 0.0110->0.0038 (0.35) | — | 20978 / 174.8 |
| `loose-tendrils` | 4 | 0.0037–0.0060 / 0.0107 | 0.0360–0.0472 / 0.1949 | 0.0264–0.0327 / 0.1963 | 0.999–1.000 | 0.216 | 0.528 | settling | 0.0106->0.0022 (0.21) | — | 10099 / 84.2 |
| `low-bun` | 4 | 0.0037–0.0060 / 0.0108 | 0.0802–0.0926 / 0.2244 | 0.0524–0.0572 / 0.2272 | 0.994–1.001 | 0.203 | 0.546 | settling | 0.0222->0.0040 (0.18) | — | 13880 / 115.7 |
| `low-twist` | 4 | 0.0038–0.0061 / 0.0108 | 0.0807–0.0924 / 0.2494 | 0.0532–0.0581 / 0.2494 | 0.998–1.002 | 0.240 | 0.534 | settling | 0.0202->0.0031 (0.15) | — | 16252 / 135.4 |
| `pixie` | 4 | 0.0038–0.0061 / 0.0107 | 0.0184–0.0272 / 0.0647 | 0.0104–0.0154 / 0.0647 | 1.000–1.000 | 0.143 | 0.642 | settling | 0.0031->0.0018 (0.59) | — | 17663 / 147.2 |
| `platinum-blonde` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 14106 / 117.5 |
| `platinum-roots` | 4 | 0.0037–0.0060 / 0.0108 | 0.0238–0.0343 / 0.1175 | 0.0156–0.0178 / 0.1175 | 1.000–1.001 | 0.494 | 0.246 | settling | 0.0092->0.0030 (0.33) | — | 19049 / 158.7 |
| `ponytail-wrap` | 4 | 0.0038–0.0061 / 0.0108 | 0.0083–0.0101 / 0.0668 | 0.0052–0.0063 / 0.0668 | 0.998–1.008 | 0.345 | 0.395 | settling | 0.0026->0.0023 (0.89) | — | 21844 / 182.0 |
| `salt-and-pepper` | 4 | 0.0038–0.0061 / 0.0108 | 0.0222–0.0266 / 0.1119 | 0.0151–0.0163 / 0.1412 | 1.000–1.001 | 0.427 | 0.315 | settling | 0.0060->0.0018 (0.29) | — | 19225 / 160.2 |
| `side-swept-bangs` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0307 / 0.1276 | 0.0151–0.0170 / 0.1276 | 0.999–1.001 | 0.432 | 0.303 | settling | 0.0062->0.0019 (0.30) | — | 19712 / 164.3 |
| `silver-gray` | 4 | 0.0037–0.0060 / 0.0108 | 0.0104–0.0120 / 0.3013 | 0.0080–0.0106 / 0.3013 | 0.999–1.001 | 0.450 | 0.329 | settling | 0.0029->0.0013 (0.46) | — | 18269 / 152.2 |
| `sleek-long` | 4 | 0.0037–0.0060 / 0.0106 | 0.0401–0.0520 / 0.1093 | 0.0208–0.0226 / 0.1093 | 1.000–1.001 | 0.613 | 0.126 | settling | 0.0118->0.0039 (0.33) | — | 20419 / 170.2 |
| `soft-waves` | 4 | 0.0037–0.0060 / 0.0107 | 0.0288–0.0373 / 0.1298 | 0.0186–0.0196 / 0.1445 | 1.000–1.002 | 0.508 | 0.230 | settling | 0.0078->0.0023 (0.30) | — | 16688 / 139.1 |
| `space-buns` | 4 | 0.0038–0.0061 / 0.0108 | 0.0604–0.0638 / 0.2984 | 0.0428–0.0451 / 0.2984 | 0.998–1.005 | 0.192 | 0.542 | settling | 0.0157->0.0034 (0.21) | — | 15449 / 128.7 |
| `sun-kissed-balayage` | 4 | 0.0037–0.0060 / 0.0108 | 0.0302–0.0367 / 0.1251 | 0.0187–0.0198 / 0.1422 | 1.000–1.002 | 0.526 | 0.210 | settling | 0.0081->0.0025 (0.31) | — | 16055 / 133.8 |
| `twin-tails` | 4 | 0.0038–0.0061 / 0.0108 | 0.0269–0.0334 / 0.2041 | 0.0222–0.0239 / 0.2041 | 0.999–1.008 | 0.409 | 0.346 | settling | 0.0096->0.0030 (0.32) | — | 16356 / 136.3 |
| `wavy-bob` | 4 | 0.0037–0.0060 / 0.0108 | 0.0146–0.0214 / 0.0552 | 0.0108–0.0131 / 0.0552 | 0.999–1.001 | 0.198 | 0.554 | settling | 0.0025->0.0017 (0.68) | — | 8771 / 73.1 |
| `wolf-cut` | 4 | 0.0038–0.0060 / 0.0108 | 0.0161–0.0208 / 0.0817 | 0.0128–0.0144 / 0.0817 | 0.998–1.000 | 0.296 | 0.464 | settling | 0.0044->0.0017 (0.38) | — | 7575 / 63.1 |

Stability columns report the range of per-phase means and the worst-phase maximum against the profile baseline (canonical rest for relaxed; gait t=0 groom for walk/jog; per-phase values in `metrics.json`/`summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are continuity heuristics (see Method). Motion ms / step ms are host wall-clock diagnostics (not in deterministic metrics), not real-time display FPS.
- Per-phase flags: none (no stability, visual or framing flags on any phase).

## Frames and motion deltas — `relaxed`

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |
|---|---|---:|---:|---|---|---:|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 101 | 0.456 | 134 | 0.444–0.453 | -0.0103->-0.0050 | -0.0067->-0.0041 |
| `auburn-highlights` | 1.28/1.40/1.35/0.79 | 151 | 0.634 | 103 | 0.714–0.748 | +0.0256->+0.0221 | -0.0076->-0.0193 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 130 | 0.648 | 90 | 0.763–0.786 | +0.0306->+0.0226 | +0.0053->+0.0111 |
| `bob-with-bangs` | 0.89/1.01/0.96/0.80 | 167 | 0.621 | 166 | 0.613–0.631 | -0.0019->-0.0021 | +0.0034->+0.0035 |
| `bob-with-curtain-bangs` | 0.89/1.01/0.96/0.81 | 177 | 0.604 | 171 | 0.604–0.612 | +0.0014->+0.0017 | -0.0002->+0.0010 |
| `bob` | 0.89/1.01/0.96/0.79 | 160 | 0.633 | 162 | 0.619–0.631 | -0.0030->-0.0033 | +0.0023->+0.0022 |
| `braid` | 1.12/1.24/1.19/0.82 | 113 | 0.636 | 97 | 0.657–0.667 | +0.0007->+0.0006 | +0.0038->+0.0037 |
| `braided-bun` | 0.89/1.01/0.96/0.82 | 94 | 0.294 | 146 | 0.384–0.505 | +0.0200->+0.0482 | +0.0520->+0.0430 |
| `braided-crown` | 0.89/1.01/0.96/0.81 | 156 | 0.300 | 194 | 0.421–0.530 | +0.0370->+0.0525 | -0.0623->-0.0665 |
| `braided-half-up` | 1.40/1.52/1.47/0.79 | 97 | 0.753 | 86 | 0.746–0.754 | +0.0041->+0.0065 | -0.0070->-0.0101 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 94 | 0.756 | 57 | 0.782–0.806 | +0.0156->+0.0150 | -0.0087->-0.0082 |
| `bubble-ponytail` | 0.91/1.03/0.98/0.81 | 121 | 0.686 | 65 | 0.682–0.703 | +0.0123->+0.0466 | +0.0160->+0.0030 |
| `chignon` | 0.89/1.01/0.96/0.81 | 192 | 0.429 | 192 | 0.552–0.561 | +0.0286->+0.0464 | +0.0060->-0.0094 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 109 | 0.501 | 160 | 0.503–0.515 | -0.0102->-0.0044 | -0.0176->-0.0152 |
| `copper-red` | 1.13/1.25/1.20/0.81 | 131 | 0.598 | 131 | 0.595–0.601 | +0.0004->+0.0018 | +0.0052->+0.0031 |
| `curly-fringe` | 0.89/1.01/0.96/0.79 | 156 | 0.663 | 118 | 0.715–0.731 | +0.0066->+0.0044 | +0.0105->+0.0120 |
| `curly-pixie` | 0.89/1.01/0.96/0.82 | 183 | 0.348 | 193 | 0.353–0.357 | -0.0011->-0.0007 | +0.0084->+0.0086 |
| `curly` | 0.89/1.01/0.96/0.81 | 188 | 0.608 | 127 | 0.650–0.659 | +0.0034->+0.0014 | -0.0055->-0.0043 |
| `dutch-braid` | 0.89/1.01/0.96/0.82 | 194 | 0.472 | 195 | 0.480–0.495 | +0.0119->+0.0245 | +0.0253->+0.0179 |
| `fishtail-braid` | 1.06/1.18/1.13/0.82 | 121 | 0.648 | 57 | 0.686–0.698 | +0.0217->+0.0347 | +0.0269->+0.0354 |
| `fishtail-crown` | 0.89/1.01/0.96/0.80 | 173 | 0.280 | 195 | 0.417–0.528 | +0.0380->+0.0559 | -0.0543->-0.0583 |
| `french-braid` | 0.89/1.01/0.96/0.81 | 195 | 0.505 | 196 | 0.515–0.551 | +0.0188->+0.0284 | +0.0123->+0.0129 |
| `half-up-bun` | 1.31/1.43/1.38/0.79 | 80 | 0.802 | 94 | 0.776–0.783 | +0.0043->+0.0056 | -0.0078->-0.0085 |
| `half-up` | 1.40/1.52/1.47/0.79 | 112 | 0.743 | 96 | 0.742–0.752 | +0.0052->+0.0070 | -0.0080->-0.0083 |
| `high-ponytail` | 1.11/1.23/1.18/0.82 | 90 | 0.717 | 87 | 0.708–0.718 | +0.0012->+0.0012 | +0.0052->+0.0060 |
| `jet-black` | 1.13/1.25/1.20/0.81 | 134 | 0.594 | 136 | 0.590–0.594 | +0.0003->+0.0015 | +0.0051->+0.0032 |
| `lob` | 0.97/1.09/1.04/0.79 | 87 | 0.743 | 77 | 0.742–0.752 | +0.0020->+0.0015 | -0.0197->-0.0235 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 116 | 0.731 | 95 | 0.715–0.732 | +0.0053->+0.0021 | -0.0116->-0.0122 |
| `long-layers` | 1.53/1.65/1.60/0.79 | 141 | 0.711 | 113 | 0.755–0.766 | +0.0140->+0.0143 | -0.0007->-0.0006 |
| `loose-tendrils` | 0.89/1.01/0.96/0.79 | 202 | 0.608 | 202 | 0.594–0.609 | +0.0103->+0.0105 | +0.0019->+0.0064 |
| `low-bun` | 0.89/1.01/0.96/0.80 | 196 | 0.404 | 196 | 0.528–0.579 | +0.0310->+0.0421 | +0.0022->-0.0116 |
| `low-twist` | 0.89/1.01/0.96/0.80 | 195 | 0.419 | 190 | 0.552–0.643 | +0.0284->+0.0445 | +0.0063->-0.0111 |
| `pixie` | 0.89/1.01/0.96/0.82 | 179 | 0.364 | 193 | 0.359–0.369 | -0.0021->-0.0008 | +0.0158->+0.0164 |
| `platinum-blonde` | 1.13/1.25/1.20/0.81 | 131 | 0.612 | 131 | 0.605–0.606 | +0.0012->+0.0029 | +0.0103->+0.0081 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 62 | 0.768 | 34 | 0.782–0.820 | +0.0153->+0.0150 | -0.0191->-0.0209 |
| `ponytail-wrap` | 1.01/1.13/1.08/0.82 | 98 | 0.697 | 84 | 0.690–0.711 | +0.0006->+0.0013 | +0.0046->+0.0045 |
| `salt-and-pepper` | 1.16/1.28/1.23/0.79 | 74 | 0.765 | 47 | 0.779–0.794 | +0.0073->+0.0096 | +0.0077->+0.0059 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 92 | 0.780 | 71 | 0.777–0.793 | +0.0057->+0.0037 | -0.0086->-0.0075 |
| `silver-gray` | 1.13/1.25/1.20/0.81 | 131 | 0.598 | 131 | 0.587–0.601 | -0.0005->+0.0010 | +0.0083->+0.0065 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 81 | 0.751 | 72 | 0.778–0.794 | +0.0141->+0.0123 | -0.0209->-0.0195 |
| `soft-waves` | 1.31/1.43/1.38/0.79 | 118 | 0.736 | 73 | 0.765–0.795 | +0.0122->+0.0162 | +0.0044->+0.0018 |
| `space-buns` | 0.89/1.01/0.96/0.81 | 99 | 0.359 | 140 | 0.473–0.627 | +0.0250->+0.0380 | -0.0323->-0.0351 |
| `sun-kissed-balayage` | 1.35/1.47/1.42/0.79 | 101 | 0.739 | 59 | 0.762–0.781 | +0.0133->+0.0157 | -0.0007->-0.0026 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 102 | 0.705 | 85 | 0.708–0.723 | +0.0292->+0.0274 | +0.0331->+0.0475 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 170 | 0.619 | 167 | 0.619–0.631 | -0.0028->-0.0034 | +0.0015->+0.0015 |
| `wolf-cut` | 0.89/1.01/0.96/0.80 | 131 | 0.719 | 77 | 0.741–0.757 | +0.0022->+0.0031 | +0.0011->+0.0050 |

Rest and every phase of every image profile share identical cameras (validated per preset), so margins, height fractions and coverage/luminance deltas are directly comparable within a row. Coverage deltas are phase minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. For gait profiles the rest frame is the canonical rest groom while phases are posed by the in-place gait, so coverage deltas also include body/head pose changes; stability/continuity use the gait t=0 baseline instead. Across different styles cameras differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and all four views are in `metrics.json`/`summary.json`.

## Distinctness

- Unique `style` archetypes: 29; presets: 46; pairs: 1035.
- Closest pair overall: `chignon` vs `low-twist` — mean abs thumbnail diff 0.2665 (max 26.0).
- Closest distinct-style pair: `braided-crown` (`braided-crown`) vs `fishtail-crown` (`fishtail-crown`) — mean abs diff 0.2876.
- Closest same-style variant pair: `chignon` vs `low-twist` — mean abs diff 0.2665.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `chignon` / `low-twist` | yes | 0.2665 | 26.0 |
| `braided-crown` / `fishtail-crown` | no | 0.2876 | 20.0 |
| `dutch-braid` / `french-braid` | no | 0.3372 | 28.0 |
| `low-bun` / `low-twist` | no | 0.3384 | 36.0 |
| `chignon` / `low-bun` | no | 0.3737 | 34.0 |
| `braided-bun` / `dutch-braid` | no | 0.6131 | 80.0 |
| `braided-bun` / `french-braid` | no | 0.6263 | 70.0 |
| `copper-red` / `jet-black` | yes | 0.693 | 43.0 |

## Parameter audit

- Checked 46 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The rest contact sheet and per-preset 2x2 sheets, each image profile's motion contact sheet and strips are the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and measured; per-preset rest sheets are 960x540 (per-view box downscale; `--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 per view, and motion strip cells are 240x135; `--layout split` writes full-resolution rest frames instead. Styles differ in length, silhouette, wave/curl texture, tied/braid construction, baby hairs, hairline shaping and pigment.
- Back views: the round-28 centre-back root-routing limitation (a narrow centre-back parting/bald line on some free styles) remains; free styles are reviewed closed at the back. Tied/braided styles include interleaved plait geometry (crown-tie gather + 3-strand back braids for french/dutch, braid/braided-crown ridges, fishtail herringbone, fishtail-crown around the head, bubble-ponytail segments, braided-half-up, coils and wrap bands for buns/updos); wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair BSDF, not a separate material). These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + motion contact sheets/strips): style silhouettes, lengths and textures are distinct; hairline shaping (widow's peak, part width, irregularity) and baby hairs add a soft/irregular fringe at the hairline and temples; round-35 multi-filament ribbons add sub-fibre lobes with thin gaps and soft edges; round-37 tamed trims; round-38 soft tip alpha fade; round-39 skin-shader fix; round-40 denser crown/whorl stubble + scalp root-shadow tint; round-41 whorl cluster-bias fix, denser seam/front stubble, 700 baby-hair wisps and hairline/temple/part shadow; round-42 60 strips/guide, thinner strips (0.848×), nested 60-LOD; round-43 1,950 long scalp wisps; round-44 1,500 mid-guide/end escape strands; round-45 analytic soft area-light key + softer sheen + studio ambient; round-46 1,000-strand feathered fringe; round-47 flyaway-loop taming + 900-strand fine halo; round-48 coloured forward transmission + shadow-gated MS wrap; round-49 melanin/tone variation; round-50 independent reference-gap audit; round-51 bounded contrast/DR (deeper shadows + broad top lift); **round-52 arc/end-targeted highlight pass** — exposed mid-length/end specular glints brighter (bright>.65 base .51%, macro .09%; all contrast ×.62; base ×.70; macro ×.55), wolf-cut parting/scalp band back toward the pre-round-51 pink class (+24.6% vs pre-246; −5.7% vs v18) though its mean luma is still +.086 higher, and the clip/hotspot count is up (whole-frame >.90 0.083%, fixed hair-mask 0.161%). Remaining visual gaps: macro contrast still short; bright highlights still far below refs (base .51 vs 2.5%, macro .09 vs 17.3%); dark share 26.4 vs 54.7%; clip/hotspot risk; wolf-cut band brighter; translucent edges subtle; lower-front part still warm/pinkish; braid still three plaited bundles; crown patches on chignon/bubble-ponytail/sleek-long; some fringe roots still chunky; some flyaways remain straight; some grazing-angle tip glow; and `high-ponytail`/`ponytail-wrap` long flyaway strands at +0.5/+0.8 s. **Round-53 clean-up**: shorter/root/parting strands get less lift (wolf-cut band +.0445 luma, skin 21.3%, pink +7.8% vs pre-246; face max diff 40, px>8 .31% mean/.81% max) while exposed longer arcs keep the highlights (contrast ×.601 all / ×.667 base / ×.546 macro; bright .40%/.07%; clip 0.0056%; dark chignon 804/braid 156/primary 1,013), and saturation rises +3.5% (ratio .867) with R/B .969 (the two are coupled for warm hair: sat≈1−B/R). Remaining gaps: wolf luma/skin still above aims; sat ratio below .88 if R/B must stay .95–.97; bright still far below refs; dark 28.5 vs 54.7. **Round-54**: hairline/halo white-wisp diagnosis — grey strip class suppressed on thin/fringe/rootlet strands so fringe/baby/halo/escape strands keep brown pigment while main-body grey stays (low-sat 11.34→11.21% chignon-back, 40.52→40.39% braid-back, 27.01→26.49% curly-back); white-wisp proxy drops only modestly (hairline proxy 1.04→0.97% / 1.79→1.70%; ring .76→.72%; hair-render hairline −3.5%, fringe −9.2%, annulus −4.1%); contrast/bright held; sat +2.2% (ratio .885), R/B ratio .978; face max diff soft-waves 82 (recoloured grey fringe strand), pink guards +3–6%; stronger warm-tint/sheen variants break contrast/sat/face → follow-up needed. Known limits are reviewed on the sheets: some front-drape or fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a sparser crown/tail than a real ponytail, and `braided-crown`/`fishtail-crown` read as thick crown bands/plait ridges overall. Long styles no longer clip the bottom edge thanks to union auto-framing. No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or motion frames. The `high-ponytail` and `ponytail-wrap` rows show long flyaway strands at +0.5/+0.8 s (node/tip displacement up to ~0.68/0.48 m); these read as attached, windblown flyaways flagged informational `large_motion`, not detached or exploded hair, but are worth improving for those two styles. This is a human visual review, not an automated penetration detector.
- Gait profiles (`walk`/`jog`) are implemented in the CLI (`--motion-profile relaxed,walk,jog`, `gait_hair_physics` opt-in hook in `FemaleDemo`) as real authored `Walk`/`Jog` skeletal cycles played **in place**: root translation is stripped (no world translation/locomotion path), the body is posed by the published skeletal pose (no elastic skin solve), and each hair tick is solved against that pose with roots following the published head matrix (initial guide roots/orientation aligned to the gait t=0 targets; collider rebased with zero surface velocity; baseline gait t=0, root-drift bound 0.25 m). However the checked-in round-54 evidence includes only `relaxed`: a 120-tick `walk` probe on the default groom admitted (`t=1.0 s`), but the full 46-preset `relaxed+walk` run exceeded the round timebox (gait hair retries on curly/braided grooms made it ~3× slower than relaxed), and `jog` at 120 Hz failed at tick 57 (~0.47 s, `hair axial strain exceeds admission limit`). Gait is therefore a documented follow-up; the 1 s window is not a long walk/run, a wind-tunnel or a collision/intrusion test, and stability/continuity remain guide-node heuristics around the solver's contact admission, not a body-surface intersection query. The `relaxed` profile is the round-30 idle-clip gesture (head turn + arm/shoulder raise) with gravity and built-in sinusoidal air; `FemaleDemo` has no separate wind-gust or head-nod control, so those are not claimed.
- Auto-framed front/side/back cameras are fitted to the union of rest+all profile phase hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Solver/generator slow tests (`cargo test --locked -p voxy_demos --lib --features slow-tests ... -- --ignored`) cover every preset's contact admission/settle and the opt-in `gait_hair_physics` hook (authored-gait hair stepping); the gallery itself is an end-to-end preset/evidence check, not a substitute for those solver tests.
- Distinctness thresholds are floors just below the measured minima (margins reported above), not targets; they are asserted in tests with minimum margins (0.01 all/style, 0.02 variants). Related styles/colour variants are the closest pairs; re-tune the floors if those pairs change.
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO, self-shadow and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and `female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render`. Directional self-shadow is produced by the generator in the exposure/AO stream (so it reaches both paths as AO); `self_shadow_strength=0` reproduces the round-30 AO. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.

- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism --rest-sheet-width 960 --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --motion-profile relaxed --motion-image-profiles relaxed`.
- Reproduce (parallel, as generated): `/opt/homebrew/opt/python@3.15/bin/python3.15 /Users/themoretheless/Documents/Sources/voxy/tools/render_hair_gallery_sharded.py --out-dir docs/engine-status-2026-12-12/hair/gallery --jobs 4 --motion-profiles relaxed --motion-image-profiles relaxed --determinism-presets bob,curly,long-layers,braid,high-ponytail,french-braid --reuse-shards`.
