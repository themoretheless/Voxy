# Hair studio look-dev closeups + honest reference board (task-195, round 34)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise. They are not a
> photoreal human-hair result, there is no photograph-reference validation, and the
> studio backdrop/tone/vignette/grain is image-space presentation only: it does not
> change hair geometry, shading, AO/self-shadow or physics and adds no detail.
> The acceptance rubric, per-criterion status and observed defects are in
> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is here

- `frames/<preset>-<view>.jpg` — 50 studio frames, 1920x1080, 4x MSAA,
  JPEG quality 93, rendered offscreen on Metal with the frozen ribbon path
  (`mesh_with_hair_ribbons` + `female_hair::ribbon_shader`) and hair BSDF.
- `contact-sheet.jpg` — 10 presets x 5 views grid.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders
  (clear 0.11/0.12/0.14 linear, no post) for the same presets in `back` and `closeup`.
- `ab-sheet.jpg` — flat vs studio pairs side by side (back, closeup).
- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards
  (render left, licensed Pexels photograph right, mismatch note printed).
- `references/` — the four downloaded Pexels JPEGs + `CREDITS.md` (author, URL,
  license, per-board mismatch notes). Third-party reference inputs, not Voxy output.
- `metrics.json` — per-frame cameras, hair-mask statistics, flat/studio A/B, whole-frame
  statistics, reference image statistics, determinism check, post parameters.
- `summary.json`, `provenance.json` — aggregates and SHA-256 provenance manifest.
- `README.md` — this file.

## Presets and views

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

| view | framing | body/head in frame |
|---|---|---|
| `back` | full hair from behind, hair-only studio frame | no (hair only) |
| `side` | tight profile head/hair close-up | yes (head, no torso) |
| `crown` | high-angle crown/hairline/parting close-up | yes (head top/forehead) |
| `detail` | close 3/4-back on the braid/ponytail/lower hair | no (hair only) |
| `closeup` | 3/4 front head/hair close-up | yes (head/neck) |

`back` and `detail` are rendered **hair-only** (the mannequin body/head is hidden)
so the frame is about the hair, not the naked mannequin; `side`, `crown` and
`closeup` include the head so the hairline, face, skin and eye limitations are
visible honestly. No full-body framing is used. Cameras are fitted from the
rest-pose guide positions (see `metrics.json` `camera` entries).

## Studio presentation and A/B vs flat grey

The flat-grey baseline is the untouched render. The studio version applies, in
image space only: (1) a procedural warm charcoal backdrop gradient with an overhead
studio pool and a subtle cool floor rim, composited through a soft coverage mask
derived from distance to the flat clear colour; (2) a gentle linear-light filmic
tone/contrast/saturation curve (exposure 1.10, contrast 1.06 around 0.18, saturation
1.04, soft shoulder 0.12, warm balance 1.02/1.00/0.985); (3) a soft vignette (0.22);
(4) deterministic uniform low-amplitude grain (2.0/255, splitmix-style hash of x,y,seed 1592594996).
There is **no** sharpening, cloning, texture synthesis, AI upscaling, added strands or
depth-of-field blur (the backdrop is already a smooth synthetic gradient; subject-side
defocus was not applied).

Aggregate A/B over the 20 flat/studio pairs (hair mask):

- mean hair-mask luma shift: **-0.47%**
- edge-energy ratio studio/flat: **1.114**
- high-frequency-energy ratio studio/flat: **1.102**

The ratios stay close to 1 because the post is a global tone/vignette/light grain
treatment; it does not create hair structure. Per-pair values are in `metrics.json`.

Whole-frame hair-mask diagnostics range over the studio frames:

- mean luma 0.174–0.396 (0..1, Rec.709 display-referred)
- edge energy 0.0152–0.0411
- high-frequency energy 0.0106–0.0275
- 8x8 local contrast 0.0243–0.0562

These are descriptive image statistics, not perceptual scores and not evidence of
photorealism. The hair mask comes from a hair-only render vs the flat clear colour;
reference statistics are whole-image (face/background/model included) and are not
directly comparable.

## Reference board — licensed, not a calibrated match

| board | render frame | reference | author | source | license |
|---|---|---|---|---|---|
| braid | `braid-detail` | `references/braid-kelvin-garba-31473242.jpg` | Kelvin Garba | https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/ | Pexels License |
| soft-waves | `soft-waves-detail` | `references/waves-alexander-mass-31052908.jpg` | Alexander Mass | https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/ | Pexels License |
| curly | `curly-closeup` | `references/curly-pietro-henricky-34244334.jpg` | Pietro Henricky | https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/ | Pexels License |
| chignon | `chignon-crown` | `references/updo-abubakar-mamman-38552575.jpg` | abubakar mamman | https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/ | Pexels License |

All four photographs are from Pexels (Pexels License: free to use, attribution not
required, credited here); see `references/CREDITS.md` for the full table and the
per-board mismatch notes. Pose, lighting, lens, depth of field, hair type, colour,
styling and post-processing differ from the renders; the boards are qualitative
rubric prompts, **not** a calibrated match, similarity score or photorealism claim.

## Determinism

First frame `braid-back` re-rendered at the end of the same process: flat bytes
identical = **True**, studio bytes identical = **True**
(after one warm-up pass). Deterministic post (fixed hash grain; no RNG/time).
The Python tests additionally re-run a small 480x270 subset twice in separate
processes and compare frame bytes.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py            # full evidence run (sips needed for refs)
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py              # evidence/provenance/docs tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 34 lookdev/ribbon/BSDF sources,
  10 preset inputs, 5 reference/credits inputs and 85 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair staleness
  is checked from the per-file `sources`/`outputs` hashes.
- Round-34 lookdev was built on the FROZEN task-196 ribbon sources (hair_ribbons.rs
  f7d6eab9…, hair_ribbons.wgsl eb51ef71…, curves 4ff1e450…, emit 618ccdad…, follower 3a58e7a1…;
  docs/hair-ribbons.md 637bb2f4… — includes the task-195 studio look-dev addendum appended after task-196 completion).
  The full 46-preset gallery rebuild is task-196's own evidence; this directory is the
  selected studio look-dev refresh.
- Evidence size: **20.41 MiB** (21,404,663 bytes; budget 20–35 MiB).
- Files are JPEG (frames quality 93; sheets 92; reference boards 91) because low-amplitude
  grain makes lossless PNG much larger; the frames are the rendered evidence, not lossless masters.

## Known limitations / gaps

- Not photorealistic; see `docs/hair-photorealism.md` for the criterion-by-criterion
  status and the concrete observed defects (root cap/hairline, flyaway density, curl
  structure, skin/eyes, lighting/depth, reference mismatch).
- Studio backdrop/tone is presentation only; it cannot fix geometry/BSDF limitations.
- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;
  no perceptual similarity metric or user study was run.
- Depth-of-field/background blur is not implemented (optional in the brief); no
  synthetic bokeh/bloom/sharpening was added.
- `back`/`detail` hide the body and `side`/`crown`/`closeup` crop tight, so these
  are hair-focused look-dev views, not full-character beauty shots.
