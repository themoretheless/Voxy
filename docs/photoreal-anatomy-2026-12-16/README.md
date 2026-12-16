# Photoreal look-dev retry: labia and breasts (2026-12-16)

**Status: offline look-dev only — improved, but still not photorealism.**
Everything here was rendered with Blender 5.3 Alpha + Cycles (Metal GPU, Apple
M4 Max, 128 samples, adaptive sampling + denoise, AgX view transform) from meshes
exported out of Voxy. It is a reference/target for the anatomy renderer, not an
in-engine result and not a clinical or photographic validation.

## Files

| File | What it is |
| --- | --- |
| `comparison_labia.png` | in-engine prototype (before) vs Cycles look-dev (after) |
| `labia_before_inengine.png` | `female_render --pelvic-detail --pelvic-view vulva` before, 576×768 |
| `labia_cycles_lookdev.png` | new labia render, 1200×1800 + film post |
| `comparison_breasts.png` | in-engine prototype (before) vs Cycles look-dev (after) |
| `breasts_before_inengine.png` | `female_render --chest` with `nipple-cold.json` before, 576×768 |
| `breasts_cycles_cold.png` | new chest render, cold response, 1600×1200 + film post |
| `breasts_cycles_neutral.png` | same scene, neutral response (shows the cold morph) |

Reproduction scripts and exact commands are in
[`tools/photoreal-anatomy/`](../../tools/photoreal-anatomy/README.md).

## What was missing and what was added in this retry

| Gap from the previous attempt | Added here |
| --- | --- |
| No way to get Voxy anatomy meshes into a path tracer | `--export-json` export-only modes in `labia_tube_insertion.rs` and `female_render.rs`; JSON contains positions, normals, indices, tissue masks and areola/nipple metadata |
| Vulva shape read as smooth wax / exaggerated rosette | look-dev sculpt of the FemaleDemo 129×193 pelvic grid: flattened permanent prolapse/rosette and urethral/clitoral relief, soft introitus dimple, seamless surrounding skin skirt, subtle asymmetry; areola/nipple shapes remain the `FemaleDemo` morphs |
| Flat 3-point analytic lighting, no environment | Cycles path tracing with a CC0 studio HDRI (`assets/hdr/studio_small_03_1k.hdr`, Poly Haven "Studio Small 03") + large area softboxes, natural bounce and true soft shadows |
| Fake wrap SSS / no subsurface | Principled BSDF subsurface scattering with separate skin/mucosa weights and radii; wet clearcoat layer driven by wetness |
| No readable microdetail | procedural skin pores (Voronoi), fine wrinkles, mottling, faint vein bands; on areola: Montgomery gland bumps, radial fibre/pigment streaks, irregular pigmented border; on nipple: radial creases, darker centre, cold-morph geometry |
| 1024×768 single pass, no AA/DOF/post | 1200×1800 / 1600×1200, 128 samples + denoise, DOF on the chest scene, AgX, then deterministic bloom/vignette/grain/unsharp/grade (`post_process.py`) |

## Honest verdict

The after images are visibly more anatomical and photographic than the before
prototypes: readable skin/mucosa separation, pore/micro-wrinkle detail, wet
specular response, soft shadows, controlled composition and final-frame post.
They are **still CGI**, not photographs:

- **Geometry** is still not a scan/high-end sculpt. The vulva is a reinterpreted
  procedural 129×193 grid; the breasts are a smoothed CC0 mannequin. Fine real
  anatomy (monticulus/labia minora free edges, true areola/nipple shape, chest
  anatomy, vellus/pubic hair) is absent or approximate.
- **Textures** are 100% procedural — no photo-derived albedo/normal/roughness/SSS
  maps. The uniform pink/peach palette and waxy highlights remain the biggest
  tell.
- **Physiology** is not simulated here; SSS/scattering constants are artistic, not
  measured. The chest "cold" difference is the existing morph, not a thermo- or
  neuro-physiological model.
- **Known visible artifacts:** a thin crease line at the medial edge of both
  nipples in the chest scene (present in the source mesh/normals, visible in the
  wide render), a somewhat synthetic mucosal red, no hair/fuzz, and the labia
  render has no physical DOF (macro DOF was disabled because the pinhole camera
  model collapsed to sub-millimetre depth of field at this magnification).
- **Offline only:** Voxy's real-time `labia_*` / `female_render` paths were not
  upgraded to this material/lighting model; they still emit the prototype
  look. The same mesh export flags are the bridge for porting the target into
  `voxy_render` (HDR/IBL, SSS, shadows, textures) later.

## What true photorealism still needs

1. High-resolution anatomical scan/sculpt of vulva and breast/areola/nipple (or a
   licensed anatomical asset) — not a heightfield or base-mannequin morph.
2. Photo-derived PBR + SSS texture sets (albedo, normal, roughness, height,
   subsurface), with proper UVs; vellus/pubic hair groom.
3. A production path-traced/validated lighting + skin pipeline (or porting the
   SSS/IBL/soft-shadow parts into Voxy's HDR photoreal route) with
   reference-photo A/B acceptance.
4. Art direction/retouch and an explicit acceptance bar; current product is a
   look-dev target, not a finished photoreal asset.

## Verification notes

- `cargo build -p voxy_app --example labia_tube_insertion --example female_render` — passed.
- Normal (non-export) modes re-run after the changes: `labia_tube_insertion` snapshot PASS;
  `female_render --chest --no-surface-diffusion --body-preset ... --snapshot ...` PASS.
- `rustfmt --edition 2024 --check` on both modified examples — passed.
- Renders were produced by the scripts in `tools/photoreal-anatomy/`; image
  SHA-256 hashes are recorded in `report.json`.

## Reference folder analysis (2026-12-16)

A local reference folder (`/Users/themoretheless/pCloud Drive/nyash`) was inspected as an aggregate-only study: inventory, quality, provenance constraints, skin-tone/lighting statistics and its fit for this task. No reference images were copied or embedded. See [`reference-analysis.md`](reference-analysis.md) and [`reference_stats.json`](reference_stats.json).
