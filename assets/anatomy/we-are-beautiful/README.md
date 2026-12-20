# We Are Beautiful — CC0 anatomy surface scans

Offline look-dev base geometry for the photoreal anatomy pass (2026-12-20).
Three surface scans were downloaded from Wikimedia Commons; all three are
published by the **We Are Beautiful** project under **CC0 1.0 Public Domain
Dedication** (license metadata: `LicenseShortName: CC0`, `UsageTerms: Creative
Commons Zero, Public Domain Dedication`). No attribution is required; this file
records provenance and exact bytes for reproducibility.

| Local file | Commons file | Description (Commons) | Bytes | SHA-256 |
| --- | --- | --- | ---: | --- |
| `865997-VSNN-1_surface.stl` | [We Are Beautiful – 865997-VSNN-1 – surface.stl](https://commons.wikimedia.org/wiki/File:We_Are_Beautiful_%E2%80%93_865997-VSNN-1_%E2%80%93_surface.stl) | a vulva model of a female who is standing (surface version) | 1,776,584 | `10a0466ac7e22e07a642c1e537050ea0a9b41a999dd2a67e73779a6364e5998f` |
| `289574-VLNN-1_surface.stl` | [We Are Beautiful – 289574-VLNN-1 – surface.stl](https://commons.wikimedia.org/wiki/File:We_Are_Beautiful_%E2%80%93_289574-VLNN-1_%E2%80%93_surface.stl) | a vulva model of a female who is lying down (surface version) | 2,846,934 | `eb6fbbe5676d26ddbd7cde4cbdf72a1adc404f579c207f560dda1051f58fe9e0` |
| `865997-BSNN-1_surface.stl` | [We Are Beautiful – 865997-BSNN-1 – surface.stl](https://commons.wikimedia.org/wiki/File:We_Are_Beautiful_%E2%80%93_865997-BSNN-1_%E2%80%93_surface.stl) | a breast model of a female who is standing (surface version) | 4,842,484 | `1e763e25983c8b7e984081db0dac63a05e52bb7e3dfb7bedb8b532a3f35c27c6` |

Retrieved 2026-12-20 via `upload.wikimedia.org` with
`tools/photoreal-anatomy/fetch_we_are_beautiful_scans.py --fetch`
(the script verifies sizes and SHA-256 before writing).

## What these are / are not

- Real surface photogrammetry-style scans of adult anatomy; geometry detail is
  genuine, not procedural. They are **surface patches** (open meshes with cut
  borders), not watertight bodies and not textured scans: STL carries positions
  only (no UVs, no albedo/roughness/SSS maps, no textures).
- They are a licensed base geometry source for offline Blender/Cycles look-dev
  (`docs/photoreal-anatomy-2026-12-16/`). They do **not** by themselves make a
  photoreal image and they are not an in-engine Voxy asset.
- `865997-*` are from the same standing participant (breast + vulva), which is
  convenient if the two scans are combined in one look-dev pass.

## Handy facts for script authors

- STL is binary little-endian; triangle counts: VSNN 35,530, VLNN 56,937,
  BSNN 96,848.
- Raw bounding boxes (scan units): VSNN 120.0 × 120.1 × 117.4; VLNN
  138.7 × 80.0 × 46.3; BSNN 90.0 × 90.0 × 31.8. Millimetre-scale after
  ×0.001 (VSNN) / ×0.001 (VLNN) / ×0.0028 (BSNN, chest-sized fit) — see the
  scene/prep scripts for the exact transform used per pass.
- Scan axes for VSNN: frontal view is from **+X** (world Z up); for VLNN and
  BSNN the frontal view is from **−Z** (world Y up). `prep_scan_probe.py`
  applies the corresponding rotation.
- Do not commit photo-derived textures here unless their license is also
  cleared; these STL files contain no photographs.

## Model manifests (upstream CC0)

The upstream repo also ships small JSON manifests (CC0, same source):

| Local file | SHA-256 | Notes |
| --- | --- | --- |
| `865997-VSNN-1-manifest.json` | `8d7b19dc0f798951a8418d9fe46fd99e5bb835414e3d7520c25ceeece515900f` | tags: `piercing-clitoral-hood`; natural, standing, 2019-09, released 2020-09-19 |
| `865997-BSNN-1-manifest.json` | `56dc0e0c5fe21b0d60b5e182e3affea364cfcf9f3b0319983141d64307ddbd4c` | tags: `nipple-piercing` |

They confirm that the raised ornament on the BSNN viewer-right nipple is a
nipple piercing (not an artifact). We keep the geometry untouched and render it
as skin/scar — no metal mask exists in our pipeline. The same repo has only
STL + manifest + flat purple `screenshot.jpg`; no UV/PBR/SSS textures.
