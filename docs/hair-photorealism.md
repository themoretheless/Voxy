# Hair photorealism: honest acceptance rubric, current status and reference board

**Status (round 34, task-195; fixed-ribbon rerun after task-196's root-exposure-lift fix): the current hair result is stylised studio look-dev on a
synthetic mannequin, NOT photorealistic.** It is not a photoreal human-hair render, no
photograph-reference validation has been performed, and the studio presentation
(backdrop gradient, gentle filmic tone, vignette, low-amplitude grain) is image-space
only: it does not change hair geometry, BSDF, AO/self-shadow or physics and adds no
detail. This document says what photorealism would require, where the current result
actually stands, and which licensed reference photographs it is (and is not) being
compared against. The plan is to stop calling this work "photoreal" — the historical
preset/section names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(50 studio frames = 10 presets × 5 hair-focused views at 1920×1080 4× MSAA on Metal,
20 flat-grey A/B captures, contact sheet, A/B sheet, 4 reference boards, metrics and
provenance). Reference photos and credits: `.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow) but is far from a photographic match. No perceptual similarity metric,
user study or calibrated capture was run, so there is **no perceptual score** here and
none should be inferred from the descriptive diagnostics in §4.

The studio look-dev images are the most favourable presentation the current renderer
has: hair-focused framing (hair-only `back`/`detail`; tight head/hair `side`,
`crown`, `closeup`), warm studio backdrop, filmic tone, vignette and subtle grain.
They intentionally hide the mannequin's body and most of the room. Flat-grey A/B
captures (`ab-flat/`, `ab-sheet.jpg`) show what the presentation adds; nothing else.

## 2. Acceptance rubric — current status

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-34 look-dev frames | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Not met** | Hair is a modest set of ribbon strips along ~450–500 guides (48/60 followers, ~3.9k vertices/guide). At close-up the braid reads as smooth interleaved tubes with painted-looking longitudinal stripes; no split ends or individual tip fibres are resolved; `curly` reads as clumped ribbon bands rather than discrete ringlets; high-frequency structure is mostly ribbon shading, not fibres. Task-196's thin flyaway wisps help the silhouette but are too few and too smooth; the tip trim (1.2–9.7% short / 2.0–17.5% long, flyaway up to 33.25%) only staggers strip lengths and widths. | Real strand-level geometry (or convincing deep enough layered cards) at 10^5–10^6 fibres, per-strand thickness/taper/curl noise, true split ends, fibre-level anti-aliasing and LOD; order-of-magnitude more groom detail and memory/GPU budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — major gap** | Task-196 root feathering plus the root-exposure-lift fix (roots are lightened toward exposure 1: 0.50→0.65 for a typical dark regular root, 0.10 weight for baby wisps; exact past the fade) removed the earlier dense *dark* cap and made thin wisps visible. The `crown` views now expose the opposite problem: bright smooth pink mannequin-scalp gaps and an abrupt geometric parting seam (`chignon`, `bubble-ponytail`, `sleek-long`), with no follicles, root emergence or gradual density falloff; some crown baby/flyaway wisps read as pale/blonde against the brown hair; fringe roots remain chunky and patchy (`wolf-cut`, `bob`); the hairline edge at the forehead/temple is sharply cut and the hairline silhouette is too circular. Scalp/parting realism is not solved — the fix traded a dark cap for exposed, unconvincing scalp. | Groomed hairline with irregular density/angle variation, dedicated baby-hair cards/strands, scalp/skin solution for partings, per-root emergence and soft shadowing from roots; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak** | Task-196 adds 1–3 thin low-opacity flyaway wisps per guide where `flyaways`/`frizz` > 0. In the frames the halo is still sparse and most edge strands are smooth, long and ribbon-like; the overall silhouette is a clean smooth mass with a few delicate loops; no real frizz cloud, no light-catching translucent strays, and flying hairs are clearly the same ribbon shader at lower opacity. At the ends, task-196's tapered/split-looking tips read as pale, frosted, forked ribbons (especially `soft-waves-detail`, `curly-detail`) rather than split ends with individual fibres; at the crown the added wisps are pale against brown hair and do not form a fine halo. | Many more flyaways (hundreds per head) with genuine fibre curvature/torsion and varying opacity; better hair-vs-background light interaction; grooming by style; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + task-191 analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF: the braid has dark interstices and a soft sheen, but shadows read as painted darkening; rim/back light is a broad analytic glow, not thin light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck, no translucency through the wisp tips. | Ray-traced/deep shadow maps or stochastic fibre shadowing, proper multiple-scattering model (e.g. dual-scattering with correct energy), transmission through thin fibres, contact shadows and AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial** | The BSDF has pigment/melanin absorption, two specular lobes and per-fibre variation, the palette is recognisable, and the root-exposure-lift fix brightens dark roots toward the surrounding hair instead of darkening them. But highlights are broad smooth bands; `soft-waves` ends fade to a pale, washed-out grey-blonde; `salt-and-pepper` reads as speckled noise rather than a distribution; dark hair loses all internal detail; several presets share a similar plastic sheen; no visible cuticle flake/roughness breakup. | Per-fibre pigment and highlight variation, more accurate cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched hair colour and lighting, hair-card detail at the highlight streak scale. |
| 6 | **Head, skin and eyes** (head/skin/eyes) | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met** | The head is a synthetic mannequin: waxy, overly smooth skin with visible texture seams and red/blue blotches; eyes are flat, bright and staring; brows/lashes are sparse dark cards; the mouth is a simple seam; facial proportions/expression read as uncanny. `closeup`/`crown`/`side` expose this immediately. The body is not rendered in `back`/`detail` and is cropped out elsewhere precisely because it is not presentable. | Photoreal human head/skin (pores, SSS, eyebrows/lashes, eyes with refraction/highlights, expression), face/hair groom integration (baby hairs, sideburns, brows/lashes), then full-character presentation with clothing; a real scan/model pipeline. |
| 7 | **Composition, lighting and DOF** (composition/lighting) | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation only** | The new look-dev setup frames hair/head tightly (no full-body framing; `back`/`detail` are hair-only; `side`/`crown`/`closeup` are tight head views) and applies a synthetic studio backdrop gradient, gentle filmic tone, vignette and deterministic 2/255 grain. Lighting is still the fixed analytic key/rim/sky trio with no studio softboxes, no bounce, no shadows cast onto backdrop/skin; depth of field is **not** implemented (no subject-side blur/bokeh); the backdrop is procedural, not a photographed studio; grain is uniform, not sensor-realistic. Presentation cannot make the geometry/physics photographic. | Real studio HDRI/area-light rig with soft shadows and bounce, lens model with aperture/DOF/bokeh, real or matched backdrop, calibrated exposure/tone-mapping; keep post clearly separated from render evidence. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a match)** | The four reference boards pair a render with a Pexels photo of a *different* person, hair type, length, colour, pose, lighting, lens and background (see §3 and `references/CREDITS.md`). They are qualitative prompts to expose gaps, explicitly **not a calibrated match**, with no perceptual/similarity score. Nobody has rated these images as photorealistic; this document asserts the opposite. | Matched-capability captures: same style, pose, colour, lighting and lens between render and reference; calibrated photometric comparison; a pre-registered perceptual study (e.g. 2AFC real-vs-render) with expert/naive raters; iteration against measured gaps. |

**Bottom line: 0 of 8 criteria are met; strand detail, head/skin/eyes and reference
match are not met at all; hairline, flyaways, shadow/translucency, colour and
lighting/DOF are partial with major gaps.** The studio look-dev raises the
presentation quality and makes the comparison honest; it does not change the verdict.

## 3. Reference board — licensed photographs, qualitative only

The four boards are in `.../lookdev/reference-boards/`. Each board has the studio
render on the left, the licensed photograph on the right, captions naming both, and a
printed mismatch note. Originals, license and per-board notes: `.../lookdev/references/CREDITS.md`.

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference is box braids with beads in an updo, warm daylight, shallow DOF; render is one smooth low rope braid, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon in studio light; different texture/pose/colour. |

All four are covered by the [Pexels License](https://www.pexels.com/license/) (free to
use; attribution not required, credited here). One file carries an inherited EXIF
`artist` tag (`www.renatocardosofotografo.com.br` on the waves photo); the Pexels-listed
author is Alexander Mass and that is the credit used — see `references/CREDITS.md`. They are **not** Voxy output and must
not be presented as such. **These are not calibrated matches:** pose, lighting, lens,
depth of field, hair type, colour, styling and post differ in every pair. The boards
are there to make the rubric concrete and to prevent an easy overclaim; they are not
a similarity score, a perceptual validation, or evidence of photorealism.

What the pairings make obvious at a glance: real hair has fine fibre separation,
irregular flyaway halos, light transport inside the mass and a believable head/skin
context; the renders have smooth ribbon masses, sparse wisps, a plastic sheen and a
mannequin head. The studio post does not change that.

## 4. Descriptive diagnostics (not a perceptual score)

`.../lookdev/metrics.json` records, per frame, display-referred statistics over the
hair mask (from a hair-only render vs the flat clear colour): mean/percentile Rec.709
luma, mean RGB, saturation, edge energy (mean absolute luminance gradient), high-
frequency energy (mean |luma − 3×3 mean|), 8×8 local contrast, silhouette/edge pixels,
clipped fraction. A/B pairs include the flat vs studio deltas.

- Hair-mask **studio** statistics over the 50 fixed-ribbon frames (Rec.709, 0..1): mean luma
  0.174–0.396 (aggregate 0.266); edge energy 0.0152–0.0411 (aggregate 0.0242);
  high-frequency energy 0.0106–0.0275 (aggregate 0.0174); 8×8 local contrast
  0.0243–0.0562 (aggregate 0.0368).
- **A/B flat→studio** over the 20 pairs: mean hair-mask luma shift −4.02%..+2.18%
  (aggregate −0.47%); edge-energy ratio 1.068–1.161 (aggregate 1.114);
  high-frequency-energy ratio 1.056–1.148 (aggregate 1.102). The ~10% increase is
  the uniform 2/255 grain; there is no sharpening or texture synthesis, and the
  studio post does not add hair structure.
- **Reference whole-image** statistics (face/background/lens included, so NOT
  directly comparable to hair-mask render stats): mean luma 0.196–0.587; edge
  energy 0.0043–0.0084; high-frequency energy 0.0018–0.0046; 8×8 local contrast
  0.0130–0.0184. Directionally, the reference photographs are much
  softer (shallow depth of field, lens/sensor softness, softer hair light) than
  the crisp ribbon renders; our frames have more edge/high-frequency energy than
  the photos, which is structure, not realism. The whole-image masking caveat
  (references include smooth background/face, renders use the hair mask) means
  this is a qualitative signal only, not a perceptual score.
- **Reference** diagnostics are whole-image statistics (they include the face,
  background and photographed lighting) and are not directly comparable to hair-mask
  render statistics; they are recorded only for context. No perceptual metric
  (LPIPS/FID/user study) was computed, and none of these numbers can establish
  photorealism. Higher edge energy is not "more realistic"; it only describes
  structure in the image.
- Flat-grey baseline (`ab-flat/`) is the untouched render; studio frames are the same
  pixels after the image-space presentation. Neither changes geometry or shading.

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres or a layered-card system
   with true fibre silhouette, taper, split ends, flyaways, frizz and hairline baby
   hairs; proper groom authoring and LOD.
2. **Physically credible light transport**: deep/ray-traced self-shadow, multiple
   scattering, fibre transmission, contact shadows on skin/backdrop; studio area
   lights/HDRI.
3. **Photoreal head and skin**: real skin micro-detail/SSS, eyes, brows/lashes,
   natural expression; hairline/parting solved together with the scalp; clothing and
   full-character composition.
4. **Camera/colour pipeline**: lens/aperture/DOF/bokeh, calibrated exposure and
   tone-mapping; real studio backdrop; sensor-realistic grain.
5. **Matched reference validation**: capture references matching style/pose/lighting/
   camera; then a pre-registered perceptual study and explicit target thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Reproduce

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py            # render + reference boards + README/summary/provenance
python3 tools/test_hair_lookdev.py              # manifest, docs, determinism rerun
```

Round-34 lookdev was built on the FROZEN task-196 ribbon sources, including the
root-exposure-lift fix (hair_ribbons.rs f7d6eab9…, hair_ribbons.wgsl eb51ef71…,
curves 4ff1e450…, emit 618ccdad…, follower 3a58e7a1…; docs/hair-ribbons.md
637bb2f4693207d5fc24e4f077bf0feb1db612803aaa1b11b80164fe9e93f8c6 at final refresh; task-196's fixed-tree gallery validated with measured minima
0.2812/0.2815 against floors 0.24/0.24/0.25); see the lookdev `provenance.json` for source/output
hashes and scope (anatomy/HDR-only filtering; round-34 hair files incl. gallery
tools/docs count as hair; whole-tree hashes include non-hair external entries,
are not hair-only, and may go stale after concurrent edits — refresh with
`--refresh-only`).
