# Hair studio look-dev v6 — dark-stroke fix evidence, dark-pixel diagnostics, crown macro views (task-211, round 39)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 39 (v6) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp), rebuilds on the
> frozen **task-210** sources (body/skin UV/atlas + eye-branch fix that removes the thick
> dark zigzag at the parting — it was NOT hair; hair sources unchanged), adds **objective
> dark-stroke ROI diagnostics** (before v5/ vs after
> v6) and **2 new crown macro frames** (`macro-crown`, head-included top view for
> `sleek-long` and `bubble-ponytail`, exposing the remaining crown patches). Round-38
> source polish (soft tip alpha, 6-sub-fibre braid, flyaway restraint) is unchanged from
> the corrected round-38 notes; the 4+4 reference boards are unchanged. Round-38 v5
> evidence is kept in `v5/`; `v5-v6-sheet.jpg` is a **JPEG-domain source-change
> before/after, not a post A/B**. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v6 (round 39)

- **Dark-stroke root cause + fix (task-210; NOT hair — body/skin UV/atlas + eye-branch
  fix + contact cap)**: the thick dark zigzag at the forehead/parting was NOT hair. With
  ALL ribbons+stubble hidden (`R39_HIDE=all`) it persisted on the bald body scalp; the
  cause is the skin shader's iris branch + atlas sampling on mixed scalp/face UV-boundary
  triangles (UV interpolation between scalp verts uv 0,0 and face-atlas boundary verts
  sweeps through the iris/eye UV rectangle u0.1–0.3, v0.004–0.044 → eye branch → dark
  iris texels), with `shade_face` contact shading on top (disabling it alone: <0.10
  chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band persists). Fix: flat
  `eye_patch` vertex guard on the eye branch + clamped `skin_texel` fallback in
  `female_material.wgsl`; contact absorption cap 20/96 in `hair_ribbons/density.rs`;
  **hair geometry unchanged**. Measurement table below; rubric states remaining px.
- **Objective dark-stroke diagnostics** in `metrics.json` (`dark_stroke`) and
  `summary.json`: fixed pixel ROIs at 1920x1080 around the forehead/parting band, luma
  = Rec.709 on display-referred sRGB 0..1, dark pixel counts `<0.10`, `<0.12` and broad
  `<0.20`, mean luma, before = round-38 v5 JPEG frames in `v5/`, after = round-39 v6
  decoded JPEG frames in `frames/` (BOTH before and after JPEG-decoded; no raw/JPEG mixed
  domain), reduction % = (before-after)/before*100. Primary stroke keys: chignon-macro-part,
  braid-macro-part, chignon-crown; soft-waves/wolf-cut/curly macro-part ROIs use the same
  normalized lower-left forehead band (they also contain stubble/hair, so secondary).
- **2 crown macro views** (`macro-crown`, 24 deg, head-included top view of the
  crown/whorl): `sleek-long-macro-crown` and `bubble-ponytail-macro-crown` expose the
  remaining crown patches/scalp. Rendered on a head-box fit; new `crown-contact-sheet.jpg`.
- **Counts**: 67 frames = 50 base + 15 macro (5 presets x 3) + 2 crown macro;
  20 flat A/B; 20 round-38 v5 before-frames in `v5/` plus 6 v5 dark-stroke diagnostic
  frames (26 v5 JPEGs); 12 depth/CoC maps (6 keys incl. both crown macros);
  8 reference boards (4 base + 4 macro Pexels close-ups, unchanged); contact / A/B /
  v5-v6 / macro-contact / crown-contact sheets.
- **Round-38 source polish is unchanged from the corrected round-38 notes** (visual
  effects were modest; verifier38 measurements): soft tip alpha **works** but recedes
  visible ends (hair-mask coverage −8.7% soft-waves-macro-end / −5.8% braid-macro-end;
  ends recede ~7% frame height); 6-sub-fibre braid **subtle** (hair MAD 0.97/255, 4.1%
  px >8; still twisted ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; long straight criss-cross strips remain essentially unchanged; displacement
  can reach ~1.38× amplitude); the round-38 dark-stroke mitigation attempt was not visibly reduced —
  the shipped frames do not show the claimed reduction and the dark core was at least as dark/wide as v4 (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38)
  — superseded by the task-210 body-UV/eye-branch root-cause fix measured here. Stubble v2
  is unchanged: 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter **±0.55 mm/axis
  primary (≈±0.78 mm radial)** / **±2.25 mm/axis mates (≈±3.18 mm radial)** + 0.04–0.38 mm
  normal lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4
  (60 mm); crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m²; 38,924 verts / 83,172 indices ≈2.1%. The still-visible
  pink band of scalp has dashes over it; skin shows between rootlets. The 6-sub-fibre braid
  and flyaway restraint have a subtle visual effect: the visual change is subtle at review
  scale (hair MAD 0.97/255 / 0.93/255; 4.1% / 1.49% px >8); the braid is still a twisted
  ribbon bundle and the long straight criss-cross strips remain essentially unchanged.
- **v5-before in `v5/` + `v5-v6-sheet.jpg`**: round-38 v5 frames (task-207 sources,
  q93) are paired with the new v6 frames; post parameters are identical, base v5 is
  q93 and v6 base is q91 (macro q83), so this is a **JPEG-domain source-change
  comparison**, not a post A/B and not a DOF proof.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/67 frames report
  blurred hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`)
  blur only the empty clear-colour gradient (no real backdrop); `macro-part`,
  `macro-crown` and base head/backdrop views have a real backdrop. `macro-part`
  non-hair subject blur is 0–149 px (head/scalp essentially sharp); `macro-crown` is
  head-included so the far head rim/torso is defocused.
- **No new post parameters, no new material/lighting changes, no fake detail**: no
  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;
  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–38.

## Dark-stroke diagnostics (objective, before v5 vs after v6)

**Cause (task-210 A/B)**: NOT hair. Root cause (task-210 A/B, confirmed): the dark zigzag is the SKIN SHADER's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles. With ALL ribbons+stubble hidden (R39_HIDE=all) the raw body still shows the pure-black angular band; UV interpolation between procedural scalp verts (uv 0,0) and face-atlas boundary verts (e.g. uv~0.28,0.06) sweeps through the iris/eye UV rectangle (u0.1-0.3, v0.004-0.044), so the shader took the eye/iris branch and sampled dark iris texels; contact shading added on top (disabling shade_face alone dropped ROI <0.10: chignon 4367->2834 (-35%), braid 2778->1135 (-59%), band persists). The old hair cross-seam generator block was irrelevant for chignon (byte-identical when disabled) and worsened braid. Round-39 FIX (2 files, no hair geometry change): (1) female_material.wgsl - flat eye_patch vertex output (1 only when the VERTEX uv is in eye range); eye branch now requires eye_patch>0.5; clamped skin_texel fallback (uv 0.06-0.46 / 0.06-0.94) for the mixed boundary branch so boundary triangles sample forehead skin tint, never iris/padding. (2) hair_ribbons/density.rs - contact absorption helper capped at 20/96 loss units: packed hair_visibility = 1 - loss/128, so new floor = 1 - 20/128 = 0.84375. Previously dense seam-root contact could push loss to the top of the 96-unit range -> old hair_visibility >= 1 - 96/128 = 0.25 (the earlier ~0.06 quote was the unreachable 1 - 120/128 clamp value and was wrong). Attribution: body skin UV/atlas boundary + eye-branch fix + contact cap, NOT hair geometry.

**Attribution**: the dark zigzag is a body skin/UV/atlas-boundary artifact at the mannequin scalp/hairline (non-hair; contact shading adds on top); the round-39 fix is the body/skin shader iris-branch eye_patch guard + clamped skin_texel fallback (female_material.wgsl) and the contact-absorption cap 20/96 in hair_ribbons/density.rs (task-210), NOT in hair ribbons; any dark-pixel reduction is attributed to that body/skin fix, not to a hair change

ROIs (1920x1080): chignon-macro-part x560–920,y880–1070; braid-macro-part
x520–900,y860–1030 (these two match the verifier38 macro-part ROI); chignon-crown
x740–960,y700–830 (diagonal seam-line band); soft-waves/wolf-cut/curly macro-part
x518–922,y864–1058 (same normalized lower-left forehead band; ROI also contains
stubble/hair, secondary). Luma = Rec.709 display-referred 0..1. `before` = v5 JPEG in
`v5/`, `after` = decoded v6 JPEG in `frames/` (both JPEG domain; no mixed raw/JPEG).

| key | primary | ROI px | <0.10 v5→v6 | <0.12 v5→v6 | <0.20 v5→v6 | mean luma v5→v6 | <0.10 reduction |
|---|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 68400 | 4366→813 | 5909→1715 | 10847→5538 | 0.3472→0.4651 | −81.4% |
| braid-macro-part | yes | 64600 | 2777→132 | 3538→366 | 6608→2826 | 0.3095→0.4567 | −95.2% |
| chignon-crown | yes | 28600 | 942→23 | 1373→131 | 2892→1228 | 0.3717→0.4834 | −97.6% |
| soft-waves-macro-part | no | 78376 | 639→66 | 909→238 | 16563→11099 | 0.2557→0.3077 | −89.7% |
| wolf-cut-macro-part | no | 78376 | 96→20 | 161→48 | 1782→1627 | 0.3313→0.3398 | −79.2% |
| curly-macro-part | no | 78376 | 1532→209 | 2254→579 | 21876→14013 | 0.262→0.3509 | −86.4% |

**Primary-ROI totals**: <0.10 dark px 8085→968 (−88.0%);
<0.12 10820→2212 (−79.6%); <0.20 20347→9592 (−52.9%);
mean luma 0.3365→0.465 (brighter; mean-luma change -38.2%).

**Measured verdict (v5→v6)**: v5->v6 primary-ROI dark<0.10 px 88.0% lower (substantial reduction); dark<0.20 52.9% lower; mean luma 0.3365->0.4650.

## Crown macro views (new: `macro-crown`)

`sleek-long-macro-crown` and `bubble-ponytail-macro-crown`: 24 deg, head-included
top view of the crown/whorl (camera ~0.65 m, fitted on a wider crown head box);
`crown-contact-sheet.jpg` shows both. They make the remaining crown patches visible:
scalp shows through the crown/whorl in both presets (stubble dashes only partially
cover it), the pre-existing dark zigzag is gone (a faint tonal step at the bald
scalp/hairline boundary remains), the hairline/parting silhouette is still circular,
and the mannequin scalp/skin reads as synthetic. See the rubric (criterion 2)
for the honest read; no crown-patch fix is claimed.

## What is here

- `frames/<preset>-<view>.jpg` — **67 v6 frames** (50 base + 15 macro +
  2 crown macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91 (macro/crown q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v6 pairs (back, closeup).
- `v5/<preset>-<view>.jpg` — 20 round-38 v5 flat frames (task-207 sources, q93) plus 6
  v5 dark-stroke diagnostic frames (chignon-macro-part, braid-macro-part, chignon-crown,
  soft-waves-macro-part, wolf-cut-macro-part, curly-macro-part); `v5-v6-sheet.jpg` =
  round-38 v5 vs round-39 v6 pairs (JPEG-domain source-change comparison; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — 6 keys: braid-closeup, braid-macro-braid, soft-waves-macro-end, chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v6 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v6 A/B, v5→v6
  source-change, `dark_stroke` ROI diagnostics (before/after/reduction), macro/crown
  aggregates, DOF proof, bloom/halation, determinism, post params, face path + skin
  verification, reference records. `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views / reference mapping

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`
(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),
`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,
wolf-cut): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip
cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).
Crown macro: `macro-crown` (head-included top view of crown/whorl) for `sleek-long`
and `bubble-ponytail`. Macro/crown cameras 0.27–0.72 m at 24 deg; macro-part/crown
head-included, macro-braid/end hair-only.

Reference boards (unchanged from round 38): base = braid-detail, soft-waves-detail,
curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,
chignon-macro-part, soft-waves-macro-end.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v6** over the 20 flat pairs: mean hair-mask luma shift **+0.67%**,
  edge ratio **1.062**, HF ratio **1.059** (grain + bloom + tone;
  no sharpening or added structure).
- **v5 → v6** (round-38 v5 JPEG evidence on task-207 sources vs round-39 v6 on task-210
  sources; **JPEG-domain source-change comparison, NOT a post A/B**): hair mean-luma
  change **+2.17%**, hair edge ratio **1.069**, HF ratio
  **1.087**, hair mean abs diff 4.40/255 (range
  2.45–10.34); background mean abs diff
  0.47/255, background edge ratio 1.813, HF ratio
  1.500. Deltas include the task-210 source fix and the 1-step
  q93→q91 JPEG change; they are not evidence that v6 post is better.
- **DOF integrity**: 67/67 frames report 0 hair pixels blurred; 1503185
  pixels/frame blurred on average; 560395 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 202232; macro-part
  non-hair subject blur range [0, 149] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 67 v6 frames (Rec.709, 0..1):

- mean luma 0.180–0.441 (aggregate 0.275)
- edge energy 0.0288–0.0756 (aggregate 0.0451)
- high-frequency energy 0.0211–0.0519 (aggregate 0.0315)
- 8x8 local contrast 0.0363–0.0747 (aggregate 0.0505)
- macro+crown frames (17): hair pixels mean 841759; mean luma 0.258; edge 0.0466; HF 0.0321
- crown macro (2): hair pixels mean 413897; mean luma 0.282; edge 0.0631

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference boards — licensed photographs, NOT calibrated matches

| board | kind | render frame | reference | author | source |
|---|---|---|---|---|---|
| braid | base | `braid-detail` | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/ |
| soft-waves | base | `soft-waves-detail` | `waves-alexander-mass-31052908.jpg` | Alexander Mass | https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/ |
| curly | base | `curly-closeup` | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/ |
| chignon | base | `chignon-crown` | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/ |
| macro-braid | macro | `braid-macro-braid` | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | https://www.pexels.com/photo/elegant-bridal-hairstyle-with-pearl-accessories-29858713/ |
| macro-curly | macro | `curly-macro-braid` | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | https://www.pexels.com/photo/close-up-portrait-of-woman-with-curly-hair-35721587/ |
| macro-part | macro | `chignon-macro-part` | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | https://www.pexels.com/photo/a-young-woman-having-her-hair-braided-15576674/ |
| macro-end | macro | `soft-waves-macro-end` | `waves-rdne-stock-project-6923472.jpg` | RDNE Stock project | https://www.pexels.com/fr-fr/photo/6923472/ |

All 8 photos are Pexels License (credited; see `references/CREDITS.md` for titles, EXIF
notes and per-board mismatch notes). Every board is **not calibrated:** different
person, hair type, lighting, lens, depth of field and post; no similarity/perceptual
score. The macro pairs are closer in framing but still qualitative prompts; the
`macro-part` reference is a braiding-at-the-roots photo (hands), `macro-curly` is a
face-included portrait; mismatch notes say so on the boards.

## Best available face path + skin microdetail verification

- Generated eyes: active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes
- Complexion: active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)
- Brows/lashes: active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)
- Skin: female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)
- **Skin microdetail verification**: verified ACTIVE in round 37 (not tint-only): female_material.wgsl (loaded via female_eyes::MATERIAL_SHADER) samples the atlas parameter half at material_uv = uv + (0.5,0): parameters.r = roughness (clamped 0.15..0.9, fed to skin_area_highlight GGX), parameters.g = oil/sebum coverage, parameters.b = microheight (0.5 + height/0.002) sampled by filtered_microheight(±x/±y) and converted to a normal gradient; atlas_for_parameters packs roughness/sebum/microheight in that half from FaceParameters (defaults skin_pores=1.0, skin_makeup=1.0). So pore/microheight/roughness data already reaches the body shader; no new wiring was needed and no material edits or post-space pores were added. Limits: atlas resolution + analytic skin BSDF; skin still reads as a smooth mannequin (criterion 6)

## Determinism

First frame `braid-back` re-rendered at the end of the same process (generated eyes +
1x depth pass active): flat identical = **True**, v6 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 42 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 147 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-39 lookdev was built on the FROZEN task-210 sources (see provenance for hashes:
  hair_ribbons.rs 6244ab16…, hair_generator.rs 18f30811…,
  hair_scalp.rs 207ad01b…, hair_ribbons.wgsl c5c71dec…,
  docs/hair-ribbons.md 08749f01… — includes the round-36/37/38/39 lookdev addenda).
  The full 46-preset gallery rebuild is task-210's own evidence; this directory is the
  selected studio look-dev refresh. task-210 gallery minima 0.2393 / 0.2642 / 0.2393;
  **variant floor changed 0.22→0.21** (margin +0.0293), all/style floors 0.22 (margins
  +0.0193 / +0.0442); validation PASS, determinism 0 mismatches within the documented
  gallery tolerance, 0 flags, 35.4 MiB.
- Evidence size: **38.17 MiB** (40,020,288 bytes; budget
  37–40 MiB, task-211 target <= ~40 MiB, prefer 37–39).
- Files are JPEG (base frames q91, macro/crown frames q83, sheets q92, reference boards q91,
  DOF diagnostics q90); round-38 `v5/` evidence was q93, so the v5→v6 comparison also
  includes this two-step base quality change. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-39 source fix/crown macros
  cannot make the geometry, optics or head photographic.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros blur only the
  clear-colour gradient; macro-part head/scalp essentially sharp (0–149 px); crown macro
  is head-included (far head rim/torso defocused).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–38.
- **Macro/crown views are honest close-ups, not a fix**: they expose the stubble dashes,
  strand striping, pale tips, fringe roots, the still-visible pink band of scalp with
  dashes over it, remaining crown patches (`macro-crown`), and mannequin skin. The
  pre-existing **dark crossing ribbon stroke** — actually a body skin UV/atlas + eye-branch
  artifact, not hair — is fixed by task-210 (see dark-stroke table/rubric); a faint tonal
  step at the bald scalp/hairline boundary remains. `macro-end` on chignon frames the
  tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
