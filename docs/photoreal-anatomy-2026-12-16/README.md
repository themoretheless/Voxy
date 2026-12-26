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

## Reference-informed procedural pass (selected refs)

After inspecting the user's `nyash` reference folder, six adult, non-identifying reference crops were selected (local only, **no photo pixels copied**): four vulva/labia and two breast/areola references. Their traits were translated into procedural generation: 1200 short pubic-hair curves (Blender Hair Curves), perineal hyperpigmentation + procedural moles, mild labia/areola asymmetry, softer rose-brown areola/nipple palette with reduced radial streaking, and reference-matched grading. New renders: [`labia_reference_lookdev.png`](labia_reference_lookdev.png), [`breasts_reference_cold.png`](breasts_reference_cold.png), [`breasts_reference_neutral.png`](breasts_reference_neutral.png), with before/after sheets [`comparison_labia_reference.png`](comparison_labia_reference.png) and [`comparison_breasts_reference.png`](comparison_breasts_reference.png). Details, criteria and honest limits: [`reference-selection.md`](reference-selection.md).

## Pass 2 — further toward photorealism

A second procedural pass builds on the reference traits without any photo pixels: reshaped vulva folds/introitus/hood, three-layer procedural hair (pubic + stubble + vellus) and 16 droplets, denser microrelief/sheen/wetness, areola mound + Montgomery shader bumps + 42 freckles, room-HDRI bokeh, softer reference-calibrated lighting, and optical post (CA, subtle distortion, halation, clarity, grain). New files: [`comparison_labia_photoreal.png`](comparison_labia_photoreal.png), [`comparison_breasts_photoreal.png`](comparison_breasts_photoreal.png), [`labia_photoreal_pass.png`](labia_photoreal_pass.png), [`breasts_photoreal_cold.png`](breasts_photoreal_cold.png), [`breasts_photoreal_neutral.png`](breasts_photoreal_neutral.png), plus 100% crops. Details, numbers and honest limits: [`photoreal-pass-2.md`](photoreal-pass-2.md). Status remains **offline look-dev, improved but not photorealistic**.

## Pass 3 — resting vulva + areola crease fix

Pass 3 reworks the vulva into a resting/partially closed state (minora adducted toward the midline, flattened balloon-like relief, narrower prepuce, pale rose mucosa, reduced hair, shifted framing) and removes the thin medial areola crease on the chest (root cause: radial streak bump step at the areola boundary; fixed by an edge fade). New files: [`comparison_labia_photoreal_pass3.png`](comparison_labia_photoreal_pass3.png), [`comparison_breasts_photoreal_pass3.png`](comparison_breasts_photoreal_pass3.png), [`labia_photoreal_pass3.png`](labia_photoreal_pass3.png), [`breasts_photoreal_pass3_cold.png`](breasts_photoreal_pass3_cold.png), [`breasts_photoreal_pass3_neutral.png`](breasts_photoreal_pass3_neutral.png), 100% crops. Details, numbers and limits: [`photoreal-pass-3.md`](photoreal-pass-3.md). Status remains **offline look-dev, improved but not photorealistic**.

## Pass 4 — labia petals/cleft + cleaner chest fuzz

Pass 4 adds readable labia minora petals and a narrow midline cleft, shortens the prepuce by 22%, lightens perineal pigment, and adds a subtle peripheral macro blur; on the chest the vellus coat is reduced and shortened. New files: [`comparison_labia_photoreal_pass4.png`](comparison_labia_photoreal_pass4.png), [`comparison_breasts_photoreal_pass4.png`](comparison_breasts_photoreal_pass4.png), [`labia_photoreal_pass4.png`](labia_photoreal_pass4.png), [`breasts_photoreal_pass4_cold.png`](breasts_photoreal_pass4_cold.png), [`breasts_photoreal_pass4_neutral.png`](breasts_photoreal_pass4_neutral.png), 100% crops. Details, numbers and remaining gaps: [`photoreal-pass-4.md`](photoreal-pass-4.md). Status remains **offline look-dev, improved but not photorealistic**.

## Pass 5 — hair grooming + stubble/creases

Pass 5 reworks the vulva hair into clumped curls plus scattered singles (2400 pubic, lower-side concentration), 900 stubble strands with 190 baked follicle dots, 850 vellus, and adds soft inguinal creases on the outer skin. Shape/palette/post stay from pass 4; chest unchanged from pass 4. A full-body context experiment (body + sculpted patch, camera below) was built as WIP but is not in final renders because the patch perimeter and anal region need stitching/blending. New files: [`labia_photoreal_pass5.png`](labia_photoreal_pass5.png), [`comparison_labia_photoreal_pass5.png`](comparison_labia_photoreal_pass5.png), [`detail_labia_photoreal_pass5.png`](detail_labia_photoreal_pass5.png); details in [`photoreal-pass-5.md`](photoreal-pass-5.md). Status remains **offline look-dev, not photorealistic**.

## Pass 6 — chest portrait + areola border + body-context WIP

Pass 6 adds a 4:5 portrait chest composition (1400×1750, closer framing, room bokeh), softens and irregularizes the areola border, strengthens subcutaneous veins, and mutes/flattens the anal region outside the close-up vulva frame. Full-body context tooling (body-only mesh + transparent patch overlay + feathered composite) was built as WIP: the patch-boundary pad/pale strip remains because the patch is a separate flat manifold over the curved body, so it is not in final renders. New files: [`breasts_photoreal_pass6_portrait.png`](breasts_photoreal_pass6_portrait.png), [`comparison_breasts_photoreal_pass6.png`](comparison_breasts_photoreal_pass6.png), [`detail_breasts_photoreal_pass6.png`](detail_breasts_photoreal_pass6.png); details in [`photoreal-pass-6.md`](photoreal-pass-6.md). Status remains **offline look-dev, not photorealistic**.

## Pass 7 — hair/droplet polish + body-context collar WIP

Pass 7 evens out the pubic hair (fewer clumps, more scattered singles, a few long flyaways), enlarges and adds droplets (22), and investigates a body-conforming transition collar over the full body. The collar experiment exposed that the sculpted patch normals are inward (+Y) and that the body pelvis sampling (357 verts) is too sparse; the collar still shows a strip/pale pad and dark gaps, so it remains WIP and is not in final renders. New files: [`labia_photoreal_pass7.png`](labia_photoreal_pass7.png), [`comparison_labia_photoreal_pass7.png`](comparison_labia_photoreal_pass7.png), [`detail_labia_photoreal_pass7.png`](detail_labia_photoreal_pass7.png); details in [`photoreal-pass-7.md`](photoreal-pass-7.md). Status remains **offline look-dev, not photorealistic**.

## Pass 8 — Random Walk Skin SSS + collar experiment conclusion

Pass 8 switches the skin shader to `RANDOM_WALK_SKIN` (more physiological subsurface scattering) and calibrates SSS weight/radius for vulva and chest: vulva dry SSS weight 0.075, radius (2.9, 0.9, 0.5) mm; chest SSS weight 0.13. The body-context collar experiment is concluded: a rasterized 0.6 mm body heightfield makes the collar conform, but the base body's thighs protrude far in front of the flat vulva patch, so the collar becomes wings/flaps; proper relief transfer onto the body or true stitching is required. New files: [`labia_photoreal_pass8.png`](labia_photoreal_pass8.png), [`breasts_photoreal_pass8_portrait.png`](breasts_photoreal_pass8_portrait.png), comparisons and 100% crops; details in [`photoreal-pass-8.md`](photoreal-pass-8.md). Status remains **offline look-dev, not photorealistic**.

## Pass 9 — chest striae/moles + relief-transfer WIP

Pass 9 adds soft stretch marks (two wavy pale band families on the lower/outer breast quadrants, baked as a `striae` vertex attribute and mixed in the shader) and two extra moles (7 total) to the chest portrait. The vulva relief-transfer experiment is documented as WIP: bmesh local refinement of the body pelvis (29,387 verts / 58,241 tris) plus heightfield displacement onto the body tears into cliffs/gaps because the base pelvis/thighs protrude 40–90 mm in front of the flat vulva patch; a wider deformation of the base body or retopology/scan is needed. New files: [`breasts_photoreal_pass9_portrait.png`](breasts_photoreal_pass9_portrait.png), [`comparison_breasts_photoreal_pass9.png`](comparison_breasts_photoreal_pass9.png), [`detail_breasts_photoreal_pass9.png`](detail_breasts_photoreal_pass9.png); details in [`photoreal-pass-9.md`](photoreal-pass-9.md). Status remains **offline look-dev, not photorealistic**.

## Pass 10 — chest vellus grooming + 3D relief-transfer WIP

Pass 10 grooms the chest vellus (3300→2400, areola 180, terminal 65; shorter, finer, more curl, concentrated on the breasts) so the sternum/upper chest are cleaner and the fuzz reads naturally. The vulva relief-transfer experiment was extended to a 58k-vertex / 115k-triangle locally refined body and 3D-distance weighting (28/50 mm ring): the 2D "column collapse" is fixed, but deep black creases remain at the groin because the base body is a deep cleft (thigh columns span 6–8 cm in y at the same x,z); a base-body retopology/deformation or a scan/asset is required. New files: [`breasts_photoreal_pass10_portrait.png`](breasts_photoreal_pass10_portrait.png), [`comparison_breasts_photoreal_pass10.png`](comparison_breasts_photoreal_pass10.png), [`detail_breasts_photoreal_pass10.png`](detail_breasts_photoreal_pass10.png); details in [`photoreal-pass-10.md`](photoreal-pass-10.md). Status remains **offline look-dev, not photorealistic**.

## Pass 11 — softer outer-skin microrelief

Pass 11 reduces the vulva outer-skin bump stack (wrinkle 0.36→0.30, pores 0.40→0.24, cells 0.40→0.24, grain 0.32→0.22, sparse pores 0.48→0.28; distances reduced proportionally), removing the "leathery" look while keeping folds/follicles/mucosa/hair. New files: [`labia_photoreal_pass11.png`](labia_photoreal_pass11.png), [`comparison_labia_photoreal_pass11.png`](comparison_labia_photoreal_pass11.png), [`detail_labia_photoreal_pass11.png`](detail_labia_photoreal_pass11.png); details in [`photoreal-pass-11.md`](photoreal-pass-11.md). Status remains **offline look-dev, not photorealistic**.

## Pass 12 — areola/nipple refinement + atan2 seam fix

Pass 12 lightens the areola and nipple to a rose tone, adds a ~1.5 mm procedural nipple mound, and fixes a dark medial streak seam on the areola: the radial streak pattern was computed from an interpolated `areola_angle = atan2(...)` vertex attribute, whose ±π branch cut caused a line from the nipple toward the center; it is now precomputed as `areola_streak = 0.5*(cos23·ang + cos11·ang)`. New files: [`breasts_photoreal_pass12_portrait.png`](breasts_photoreal_pass12_portrait.png), [`comparison_breasts_photoreal_pass12.png`](comparison_breasts_photoreal_pass12.png), [`detail_breasts_photoreal_pass12.png`](detail_breasts_photoreal_pass12.png); details in [`photoreal-pass-12.md`](photoreal-pass-12.md). Status remains **offline look-dev, not photorealistic**.

## Pass 13 — mons pubis hair + shadow-ring composite WIP

Pass 13 restores sparse pubic hair on the mons pubis and upper sides (mons zone weight 0.16→0.62, total 2400 unchanged), framing the hood; the pass 11 soft microrelief is retained. A shadow-ring composite approach for full-body context was tested (body-only pass + transparent patch overlay + feathered mask + dark ring/edge darkening): it hides the seam partially but leaves a pale oval because the patch is lit differently and flat; rejected for final. New files: [`labia_photoreal_pass13.png`](labia_photoreal_pass13.png), [`comparison_labia_photoreal_pass13.png`](comparison_labia_photoreal_pass13.png), [`detail_labia_photoreal_pass13.png`](detail_labia_photoreal_pass13.png); details in [`photoreal-pass-13.md`](photoreal-pass-13.md). Status remains **offline look-dev, not photorealistic**.

## Pass 14 — smaller hood, exposed clitoral glans

Pass 14 reshapes the upper vulva: the prepuce is narrower (x −20%), shorter (z −36%), pushed inward 1.45 mm, with softer transverse folds, and the clitoral glans protrudes 0.92 mm so a small pink glans is visible under the hood. Mons hair (pass 13) and soft outer-skin microrelief (pass 11) are retained. New files: [`labia_photoreal_pass14.png`](labia_photoreal_pass14.png), [`comparison_labia_photoreal_pass14.png`](comparison_labia_photoreal_pass14.png), [`detail_labia_photoreal_pass14.png`](detail_labia_photoreal_pass14.png); details in [`photoreal-pass-14.md`](photoreal-pass-14.md). Status remains **offline look-dev, not photorealistic**.

## Pass 15 — outer-labia/mons volume + crease shading

Pass 15 adds soft outer-labia fullness (1.10 mm), gentle mons pubis convexity (1.35 mm) and tone shading in the interlabial sulcus (10%) and outer groin crease (9%), so the outer skin stops reading as a flat board. Pass 14 hood/glans, pass 13 mons hair and pass 11 soft microrelief are retained. New files: [`labia_photoreal_pass15.png`](labia_photoreal_pass15.png), [`comparison_labia_photoreal_pass15.png`](comparison_labia_photoreal_pass15.png), [`detail_labia_photoreal_pass15.png`](detail_labia_photoreal_pass15.png); details in [`photoreal-pass-15.md`](photoreal-pass-15.md). Status remains **offline look-dev, not photorealistic**.

## Pass 16 — frilled minora free edges

Pass 16 gives the labia minora free edges irregular frills/lobes (0.32–0.34 mm folds, 0.18 mm slow wave) and a 16% rose edge tint, so the petals stop reading as smooth balloons; pass 15 outer volume/crease shading, pass 14 hood/glans, pass 13 mons hair and pass 11 soft microrelief are retained. New files: [`labia_photoreal_pass16.png`](labia_photoreal_pass16.png), [`comparison_labia_photoreal_pass16.png`](comparison_labia_photoreal_pass16.png), [`detail_labia_photoreal_pass16.png`](detail_labia_photoreal_pass16.png); details in [`photoreal-pass-16.md`](photoreal-pass-16.md). Status remains **offline look-dev, not photorealistic**.

## Pass 17 — window-lit chest portrait (alternative lighting)

Pass 17 adds an alternative lighting study for the chest portrait: a left/back window-like key (13 W, warm), weaker cool fill, stronger rim and deeper shadows (env 0.060, scene exposure 0.17; grade exposure 1.02, contrast 1.10, sat 0.92, vignette 0.23). Median/luma move closer to the broad reference range (0.729/0.573/0.502, luma 0.613 vs 0.78/0.61/0.53, 0.650 for the soft frontal pass 12), with deeper under-breast/flank shadows but lower p90 highlights (0.685). Both lighting variants are kept. New files: [`breasts_photoreal_pass17_window.png`](breasts_photoreal_pass17_window.png), [`comparison_breasts_photoreal_pass17.png`](comparison_breasts_photoreal_pass17.png), [`detail_breasts_photoreal_pass17.png`](detail_breasts_photoreal_pass17.png); details in [`photoreal-pass-17.md`](photoreal-pass-17.md). Status remains **offline look-dev, not photorealistic**.

## Pass 18 — areola/nipple macro study

Pass 18 adds a 1400×1400 macro close-up of the right areola/nipple (existing `--view close --right`, 85 mm, f/3.4) under the pass 17 window lighting, showing the nipple mound, radial streaks, Montgomery bumps, vellus and skin microrelief. No new geometry/material; it closes the "macro detail" gap relative to reference B2 but also makes the procedural areola/nipple limitations visible. New files: [`breasts_photoreal_pass18_areola_macro.png`](breasts_photoreal_pass18_areola_macro.png), [`comparison_breasts_photoreal_pass18.png`](comparison_breasts_photoreal_pass18.png); details in [`photoreal-pass-18.md`](photoreal-pass-18.md). Status remains **offline look-dev, not photorealistic**.

## Pass 19 — side/window-lit vulva close-up (alternative)

Pass 19 adds an alternative side/window lighting for the vulva close-up (key from left side at (-0.160, -0.125, 0.115), fill 0.085 W, env 0.095, scene exposure 0.43; grade exposure 1.09, contrast 1.11, vignette 0.25): deeper fold/right-side shadows, richer skin; metrics land close to the broad reference range (0.729/0.533/0.443, sat 0.379, luma 0.578, p10/p90 0.357/0.770). The soft pass 16 is kept as primary. New files: [`labia_photoreal_pass19_side_window.png`](labia_photoreal_pass19_side_window.png), [`comparison_labia_photoreal_pass19.png`](comparison_labia_photoreal_pass19.png); details in [`photoreal-pass-19.md`](photoreal-pass-19.md). Status remains **offline look-dev, not photorealistic**.

## Pass 20 — wet gloss + current best set

Pass 20 strengthens the wet coat on the mucosa (coat weight 0.66→0.82; coat roughness 0.39−0.27·wet → 0.36−0.28·wet) and assembles `current-best-set_pass20.png` from the four current best images: labia soft key (pass 20), labia side/window key (pass 19), chest window portrait (pass 17), areola macro (pass 18). New files: [`labia_photoreal_pass20.png`](labia_photoreal_pass20.png), [`comparison_labia_photoreal_pass20.png`](comparison_labia_photoreal_pass20.png), [`current-best-set_pass20.png`](current-best-set_pass20.png); details in [`photoreal-pass-20.md`](photoreal-pass-20.md). Status remains **offline look-dev, not photorealistic**.

## Pass 21 — refined areola/nipple macro

Pass 21 strengthens Montgomery glands in the macro (gland_fac 0.58→0.74, Voronoi scale 420→380, bump 0.86→1.02, brighter gland color) and adds radial nipple creases (`streak_n · a_nipple · 0.65`, using the seam-free precomputed streak attribute). Same macro camera/window light as pass 18. New files: [`breasts_photoreal_pass21_areola_macro.png`](breasts_photoreal_pass21_areola_macro.png), [`comparison_breasts_photoreal_pass21.png`](comparison_breasts_photoreal_pass21.png); details in [`photoreal-pass-21.md`](photoreal-pass-21.md). Status remains **offline look-dev, not photorealistic**.

## Pass 22 — refreshed chest portrait + updated best set

Pass 22 re-renders the window-lit chest portrait with the pass 21 areola/nipple material (glands 0.74, Voronoi 380, bump 1.02, radial nipple creases) and updates the current-best contact sheet (`current-best-set_pass22.png`: labia pass 20, labia pass 19, chest pass 22, chest macro pass 21). New files: [`breasts_photoreal_pass22_window.png`](breasts_photoreal_pass22_window.png), [`comparison_breasts_photoreal_pass22.png`](comparison_breasts_photoreal_pass22.png), [`current-best-set_pass22.png`](current-best-set_pass22.png); details in [`photoreal-pass-22.md`](photoreal-pass-22.md). Status remains **offline look-dev, not photorealistic**.

## Pass 23 — outer-skin moles + larger droplets

Pass 23 adds six small moles/freckles on the outer vulva skin (baked into tone) and enlarges/adds droplets (24, radius 0.30–1.32 mm), on top of pass 20 wet gloss and pass 16 soft light. New files: [`labia_photoreal_pass23.png`](labia_photoreal_pass23.png), [`comparison_labia_photoreal_pass23.png`](comparison_labia_photoreal_pass23.png), [`detail_labia_photoreal_pass23.png`](detail_labia_photoreal_pass23.png); details in [`photoreal-pass-23.md`](photoreal-pass-23.md). Status remains **offline look-dev, not photorealistic**.

## Pass 24 — restored droplets + mons hair (documentation correction)

Pass 24 corrects two earlier discrepancies: `add_droplets` had been absent from `female_pelvis_scene.py` since pass 5 (pass 5–23 renders had only specular/wet coat, not droplets), and the pass 13 mons-pubic-hair weight edit had not matched the scene line (effective weight stayed 0.16 through pass 23). Pass 24 restores 18 procedural transmission droplets (r 0.22–1.00 mm) and applies `w_mons`=0.62 (2400 pubic hairs total), and adds correction notes to `photoreal-pass-7/13/20/23.md`. New files: [`labia_photoreal_pass24.png`](labia_photoreal_pass24.png), [`comparison_labia_photoreal_pass24.png`](comparison_labia_photoreal_pass24.png), [`detail_labia_photoreal_pass24.png`](detail_labia_photoreal_pass24.png), [`current-best-set_pass24.png`](current-best-set_pass24.png); details in [`photoreal-pass-24.md`](photoreal-pass-24.md). Status remains **offline look-dev, not photorealistic**.

## Pass 25 — side/window labia with real droplets/mons + surround experiment

Pass 25 refreshes the side/window vulva close-up with pass 24's actual droplets (18) and mons hair (0.62); metrics 0.729/0.533/0.447, sat 0.378, luma 0.581, p10/p90 0.361/0.770. A procedural pelvis/thigh surround (`make_vulva_surround.py`, 229k verts/457k tris) was tested and rejected: without real pelvis/leg anatomy it reads as a soft featureless sheet. New files: [`labia_photoreal_pass25_side_window.png`](labia_photoreal_pass25_side_window.png), [`comparison_labia_photoreal_pass25.png`](comparison_labia_photoreal_pass25.png), [`current-best-set_pass25.png`](current-best-set_pass25.png); details in [`photoreal-pass-25.md`](photoreal-pass-25.md). Status remains **offline look-dev, not photorealistic**.

## Pass 26 — soft chest portrait refreshed with current areola material

Pass 26 re-renders the soft frontal chest portrait (`female_chest_soft_scene.py`, pass 12 soft lights/grade) with the pass 21 areola/nipple material, so both lighting variants (soft pass 26, window pass 22) are now consistent; soft keeps the wider tonal range (p90 0.782 vs 0.685). New files: [`breasts_photoreal_pass26_soft.png`](breasts_photoreal_pass26_soft.png), [`comparison_breasts_photoreal_pass26.png`](comparison_breasts_photoreal_pass26.png); details in [`photoreal-pass-26.md`](photoreal-pass-26.md). Status remains **offline look-dev, not photorealistic**.

## Pass 27 — macro DOF f/8 for the vulva close-ups

Pass 27 enables real macro depth of field (`--dof --fstop 8`, focus at the vulva) in both the soft (pass 24) and side/window (pass 25) vulva scenes: outer skin/hair soften while the mucosa/petals stay sharp, reducing the flat-board feel; stats 0.769/0.584/0.502 (soft, p10/p90 0.418/0.759) and 0.729/0.537/0.447 (side, 0.365/0.771). New files: [`labia_photoreal_pass27_soft_dof.png`](labia_photoreal_pass27_soft_dof.png), [`labia_photoreal_pass27_side_dof.png`](labia_photoreal_pass27_side_dof.png), [`comparison_labia_photoreal_pass27.png`](comparison_labia_photoreal_pass27.png), [`current-best-set_pass27.png`](current-best-set_pass27.png); details in [`photoreal-pass-27.md`](photoreal-pass-27.md). Status remains **offline look-dev, not photorealistic**.

## Pass 28 — tighter window chest portrait + asset-path check

Pass 28 tightens the window chest portrait (eye 0.040/0.350/0.440, target 0/0.350/0.140, lens 40, f/3.4) so the breasts fill more of the frame (closer to reference close-ups); pass 21 material retained. A brief CC0 asset search found no suitable anatomical scan (MakeHuman simplified genitals, Meshy stylized body, CC BY-SA medical schematics; see [`photoreal-pass-28.md`](photoreal-pass-28.md)). New files: [`breasts_photoreal_pass28_tight.png`](breasts_photoreal_pass28_tight.png), [`comparison_breasts_photoreal_pass28.png`](comparison_breasts_photoreal_pass28.png), [`current-best-set_pass28.png`](current-best-set_pass28.png); details in [`photoreal-pass-28.md`](photoreal-pass-28.md). Status remains **offline look-dev, not photorealistic**.

## Pass 29 — mild 3/4 oblique macro of the vulva

Pass 29 adds an alternate mild 3/4 oblique macro (eye 0.050/-0.152/0.050, target 0/-0.060/0.032, lens 62, f/8 DOF) that stays inside the patch so board edges are not visible; it shows hood/petal depth and outer-lip volume, with soft pass 24 light/material/droplets/mons. Metrics 0.761/0.576/0.498, sat 0.341, luma 0.621, p10/p90 0.446/0.752. New files: [`labia_photoreal_pass29_oblique.png`](labia_photoreal_pass29_oblique.png), [`comparison_labia_photoreal_pass29.png`](comparison_labia_photoreal_pass29.png), [`detail_labia_photoreal_pass29.png`](detail_labia_photoreal_pass29.png); details in [`photoreal-pass-29.md`](photoreal-pass-29.md). Status remains **offline look-dev, not photorealistic**.

## Статус: цель заблокирована нехваткой базовой анатомии/PBR-ассетов

После 99 проходов цель «фотореализм» **не достигнута** и заблокирована конкретным условием: в рамках ограничений «генерация с нуля / без фото-пикселей» нет пригодной базовой анатомии и PBR/SSS-данных. Вульва — процедурный скульпт (реальный микрорельеф pass 81/93, головка/капюшон 84, асимметрия/rugae 86, тонкий край 87, плоские капли 91), грудь — CC0-манекен (реальный скульпт соска/ареолы 78–80), кожа/волосы/капли процедурные; подходящего CC0-анатомического скана не найдено. Подробности, доказательства и варианты разблокировки — в [`BLOCKER.md`](BLOCKER.md); текущий лучший сет — [`current-best-set_pass94.png`](current-best-set_pass94.png) (вульва pass 94 soft + side, грудь pass 80 soft + 3/4); сводка — [`BEST-OF.md`](BEST-OF.md) и [`best-of_pass94.png`](best-of_pass94.png); body-context WIP — [`body_context_pass85_portrait.png`](body_context_pass85_portrait.png); что изменилось после критики кропа соска — [`PROGRESS-SINCE-CRITIQUE.md`](PROGRESS-SINCE-CRITIQUE.md). Pass 30–95: body-context (refined-тело, складка «губа/бедро», портретный кадр), 3/4-грудь, складки/микрорельеф ареолы, трещины/лобуляция соска, микрорельеф мукозы, влажное макро; pass 78–87 — реальная геометрия соска/ареолы + пересчёт нормалей, калибровка ареолы, микрорельеф вульвы, головка/капюшон/уздечка, асимметрия/rugae/тонкий край; pass 89–95 — косой ракурс, плоские капли, сильнее папиллы, плотнее волос, сводные листы «до/после» — улучшения в пределах процентов; качественного скачка нет, условие не изменилось.

## Pass 30 — stronger chest veins

Pass 30 raises the chest vein factor 0.29→0.42 on the tight window portrait (pass 28 camera/light/grade, pass 21 material), so bluish subcutaneous veins on the breast/flank read more clearly (0.725/0.573/0.502, luma 0.610, p10/p90 0.394/0.675). New files: [`breasts_photoreal_pass30_veins.png`](breasts_photoreal_pass30_veins.png), [`comparison_breasts_photoreal_pass30.png`](comparison_breasts_photoreal_pass30.png), [`current-best-set_pass30.png`](current-best-set_pass30.png); details in [`photoreal-pass-30.md`](photoreal-pass-30.md). Blocker unchanged (`BLOCKER.md`); status remains **offline look-dev, not photorealistic**.

## Pass 31 — mild natural breast asymmetry

Pass 31 adds a mild natural asymmetry to the chest geometry (left breast fuller/lower: x −1.6 mm, y −2.6 mm, normal +1.8 mm; right smaller/higher: x +0.8 mm, y +1.2 mm, normal −0.8 mm; Gaussian y=0.325, σ=0.080), reducing the mirrored-mannequin look; pass 30 veins 0.42, tight window camera, pass 21 material retained. Metrics 0.725/0.569/0.502, sat 0.317, luma 0.609, p10/p90 0.397/0.674. New files: [`breasts_photoreal_pass31_asym.png`](breasts_photoreal_pass31_asym.png), [`comparison_breasts_photoreal_pass31.png`](comparison_breasts_photoreal_pass31.png), [`current-best-set_pass31.png`](current-best-set_pass31.png); details in [`photoreal-pass-31.md`](photoreal-pass-31.md). Blocker unchanged (`BLOCKER.md`); status remains **offline look-dev, not photorealistic**.

## Pass 32 — finer/smoother pubic hair

Pass 32 increases pubic hair curve resolution and reduces thickness: 12 segments (13 points) vs 8, root radius 0.047 mm vs 0.052, taper 0.86 vs 0.80; stubble 4 segments vs 3. Combined with pass 27's f/8 DOF, soft light and pass 24 droplets/mons. Metrics 0.773/0.588/0.506, sat 0.335, luma 0.632, p10/p90 0.424/0.760. New files: [`labia_photoreal_pass32_hair.png`](labia_photoreal_pass32_hair.png), [`comparison_labia_photoreal_pass32.png`](comparison_labia_photoreal_pass32.png), [`current-best-set_pass32.png`](current-best-set_pass32.png); details in [`photoreal-pass-32.md`](photoreal-pass-32.md). Blocker unchanged (`BLOCKER.md`); status remains **offline look-dev, not photorealistic**.

## Pass 33 — soft chest portrait refreshed with current geometry/veins

Pass 33 re-renders the soft frontal chest portrait with the current mesh (pass 31 asymmetry), veins 0.42 (pass 30), tight lens-40 camera (pass 28) and pass 21 material, so soft and window portraits are consistent; soft keeps the wider tonal range (p90 0.772). Metrics 0.784/0.612/0.533, sat 0.322, luma 0.653, p10/p90 0.441/0.772. New files: [`breasts_photoreal_pass33_soft.png`](breasts_photoreal_pass33_soft.png), [`comparison_breasts_photoreal_pass33.png`](comparison_breasts_photoreal_pass33.png), [`current-best-set_pass33.png`](current-best-set_pass33.png); details in [`photoreal-pass-33.md`](photoreal-pass-33.md). Blocker unchanged (`BLOCKER.md`); status remains **offline look-dev, not photorealistic**.

## Pass 34 — consistent set: side vulva + areola macro refreshed

Pass 34 refreshes the remaining two variants on the current state: side/window vulva with pass 32 finer hair, pass 24 droplets/mons and DOF f/8 (0.733/0.537/0.451, sat 0.376, luma 0.583, p10/p90 0.369/0.773); areola macro with pass 31 asymmetric mesh, pass 30 veins 0.42 and pass 21 material (0.690/0.529/0.459, sat 0.330, luma 0.567, p10/p90 0.262/0.689). Current-best set [`current-best-set_pass34.png`](current-best-set_pass34.png) now uses all-current geometry/hair/veins/DOF. New files: [`labia_photoreal_pass34_side.png`](labia_photoreal_pass34_side.png), [`breasts_photoreal_pass34_areola_macro.png`](breasts_photoreal_pass34_areola_macro.png), [`comparison_pass34_refresh.png`](comparison_pass34_refresh.png); details in [`photoreal-pass-34.md`](photoreal-pass-34.md). Blocker unchanged (`BLOCKER.md`); status remains **offline look-dev, not photorealistic**.

## Pass 35 — integrated body-context WIP (10 mm edge band fitted to body surface)

Pass 35 revisits full-body context after "сам думай": exact boundary-to-body-surface distance is only median 0.2 mm / p90 0.6 mm / max 1.7 mm, so the patch already touches the body rim. The outer 10 mm band of the patch is blended onto the nearest body-triangle surface and tucked 0.8 mm under it (normals/tone/wet/rough blended; patch outer tone matched to body), giving a combined body+patch mesh (38,127 verts/75,079 tris) rendered with body camera/lights, DOF f/8, pubic 2400 + vellus 2600 incl. body. Result: vulva on real thighs/mons without wings or black creases; residual thin seam lines (right/left), slightly rosier/lighter patch area, small vulva; WIP not in the best set. New files: [`body_context_pass35_fit.png`](body_context_pass35_fit.png), [`comparison_body_context_pass35.png`](comparison_body_context_pass35.png); details in [`photoreal-pass-35.md`](photoreal-pass-35.md). Status remains **offline look-dev, not photorealistic**; blocker softened (path found) but seam/tone/base geometry work remains.

## Pass 36 — body-context fit v2 (body-like outer normals, deeper tuck, boundary vellus)

Pass 36 refines the integrated body-context WIP: outer patch normals are blended to the nearest body normal field (22,837 verts), band is 12 mm, the edge is tucked 1.5 mm under the body, body-tone match kept, boundary vellus weight added (3200 total) and a soft groin-crease shadow (13% tone, +0.06 roughness) applied along the side boundaries. The rosy strip is weaker and the skin is lit as part of the body, but a thin right-side seam remains; WIP, not in the best set. Metrics 0.663/0.502/0.416, sat 0.370, luma 0.541, p10/p90 0.351/0.655. New files: [`body_context_pass36_fit_v2.png`](body_context_pass36_fit_v2.png), [`comparison_body_context_pass36.png`](comparison_body_context_pass36.png); details in [`photoreal-pass-36.md`](photoreal-pass-36.md). Status remains **offline look-dev, not photorealistic**.

## Pass 37 — body-context WIP: local right-seam retouch

Pass 37 applies a local post retouch to the pass 36 body-context render: the thin right-side seam (x≈977 px, rows 320–899) is healed by horizontal interpolation across ±14 px with a feathered mask (σ≈5 px) plus masked 1.2 px blur; geometry/hair outside the band untouched. The dark line is essentially gone; residual pale right zone and slight tonal boundary remain. WIP, not in the best set. New files: [`body_context_pass37_retouched.png`](body_context_pass37_retouched.png), [`comparison_body_context_pass37.png`](comparison_body_context_pass37.png), [`detail_body_context_pass37_seam.png`](detail_body_context_pass37_seam.png); details in [`photoreal-pass-37.md`](photoreal-pass-37.md). Status remains **offline look-dev, not photorealistic**.

## Pass 38 — body-context v3 (local body tone, more vellus, tighter frame, seam retouch)

Pass 38 refines the integrated body-context WIP: body vertices near the vulva get a local rosy/mottled tone and the right band is darkened/warmed to match; camera tightens to lens 68 (eye 0.016, −0.282, 0.058; target 0, −0.055, 0.032); vellus 3600 incl. a right-band weight; seam retouched at x≈1002. Right band is warmer and more integrated, vulva larger; residual pale/smooth right zone remains. WIP, not in best set. Metrics 0.655/0.494/0.404, sat 0.395, luma 0.534, p10/p90 0.317/0.635. New files: [`body_context_pass38_fit_v3.png`](body_context_pass38_fit_v3.png), [`comparison_body_context_pass38.png`](comparison_body_context_pass38.png); details in [`photoreal-pass-38.md`](photoreal-pass-38.md). Status remains **offline look-dev, not photorealistic**.

## Pass 39 — body-context balanced light

Pass 39 removes the pass 38 light imbalance (dark left thigh / pale right band): key becomes softer and more central (−0.18, −0.18, 0.32; 1.6×0.62 W), fill 0.11 W, a mild front fill (0.00, −0.27, 0.08; 0.17 W, 0.25 m) lifts the left thigh and centre, rim 0.40 W, env 0.08, exposure 0.46; seam retouched at x≈995. Left/right body tones are closer, the right band reads less as a patch, vulva reads as part of the body under diffuse light; residual pale/smooth right zone remains. WIP, not in best set; pass 38 remains the dramatic alternate. Metrics 0.675/0.502/0.420, sat 0.389, luma 0.542, p10/p90 0.391/0.668. New files: [`body_context_pass39_balanced.png`](body_context_pass39_balanced.png), [`comparison_body_context_pass39.png`](comparison_body_context_pass39.png); details in [`photoreal-pass-39.md`](photoreal-pass-39.md). Status remains **offline look-dev, not photorealistic**.

## Pass 40 — tighter body-context frame (lens 80)

Pass 40 tightens the body-context frame: lens 68→80, eye (0.012, −0.276, 0.054), target (0, −0.055, 0.032), so the vulva occupies ~37% of frame width instead of ~28%; pass 39 balanced light and pass 38 geometry/tone/vellus retained; seam retouched at x≈1050. Vulva reads larger within mons/thighs/hair; residual pale/smooth right zone remains. WIP, not in best set. Metrics 0.671/0.486/0.404, sat 0.410, luma 0.529, p10/p90 0.385/0.658. New files: [`body_context_pass40_tight.png`](body_context_pass40_tight.png), [`comparison_body_context_pass40.png`](comparison_body_context_pass40.png); details in [`photoreal-pass-40.md`](photoreal-pass-40.md). Status remains **offline look-dev, not photorealistic**.

## Pass 41 — body-context: stray body hair + darker/mottled right band

Pass 41 spreads sparse terminal/stubble hair onto the mons and inner thighs around the patch (w_body_stray; +0.12 into pubic, +0.65 into stubble), darkens/warms and mottles the right band further (−0.036/−0.032/−0.034 + bmottle ±2.6%), and retouches the seam at x≈1052. The patch/body boundary reads less as a patch; residual pale/smooth right zone remains. WIP, not in best set. Metrics 0.667/0.482/0.396, sat 0.418, luma 0.526, p10/p90 0.381/0.648. New files: [`body_context_pass41_bodyhair.png`](body_context_pass41_bodyhair.png), [`comparison_body_context_pass41.png`](comparison_body_context_pass41.png); details in [`photoreal-pass-41.md`](photoreal-pass-41.md). Status remains **offline look-dev, not photorealistic**.

## Pass 42 — 3/4 oblique body-context

Pass 42 moves the body-context camera to a slight 3/4 angle: eye (0.045, −0.272, 0.062), target (0, −0.055, 0.030), lens 80, f/8; pass 41 tone/hair/geometry retained; seam retouched at x≈1045. The vulva reads more three-dimensional, the pale right band recedes with perspective, body hair ties the patch to the body; best body-context WIP so far. Residual smoother/lighter right edge; not in best set. Metrics 0.667/0.494/0.396, sat 0.424, luma 0.539, p10/p90 0.365/0.664. New files: [`body_context_pass42_oblique.png`](body_context_pass42_oblique.png), [`comparison_body_context_pass42.png`](comparison_body_context_pass42.png); details in [`photoreal-pass-42.md`](photoreal-pass-42.md). Status remains **offline look-dev, not photorealistic**.

## Pass 43 — 3/4 body-context with lateral window light

Pass 43 lights the pass 42 3/4 body-context from the side: key (−0.30, −0.13, 0.19) 1.75×0.62 W, fill 0.10 W, front 0.22 W, rim 0.50 W, env 0.065, exposure 0.48; seam retouched at x≈1042. The left thigh falls into soft shadow, the vulva reads more three-dimensional, and the frame is more contrasty/photographic; upper-right zone remains lighter/smoother. WIP, not in best set; pass 42/43 are the two best body-context WIPs (balanced vs lateral light). Metrics 0.686/0.510/0.420, sat 0.406, luma 0.553, p10/p90 0.386/0.676. New files: [`body_context_pass43_side_lit.png`](body_context_pass43_side_lit.png), [`comparison_body_context_pass43.png`](comparison_body_context_pass43.png); details in [`photoreal-pass-43.md`](photoreal-pass-43.md). Status remains **offline look-dev, not photorealistic**.

## Pass 44 — 3/4 chest studies (portrait + areola focus)

Pass 44 adds new 3/4 chest angles: a soft 3/4 portrait (eye 0.175, 0.342, 0.405; target 0.025, 0.345, 0.140; lens 55; f/3.4) with the right breast/areola in frame and the left falling into DOF blur; and a tighter 3/4 areola-focused frame (eye 0.175, 0.350, 0.400; target 0.075, 0.355, 0.152; lens 62; f/3.4) centred on the right areola (mesh centre ≈ 0.080, 0.359, 0.157). Both 1400×1750, 192 spp, window light/grade pass 17, mesh/material pass 31/21. The 3/4 areola frame is the most photographic chest image so far and enters the current-best set; areola still reads as a shader disc, base is a CC0 mannequin. Metrics: portrait 0.686/0.541/0.475 (sat 0.321, luma 0.577, p10/p90 0.352/0.661); areola 0.675/0.522/0.451 (sat 0.320, luma 0.558, p10/p90 0.322/0.677). New files: [`breasts_photoreal_pass44_threequarter.png`](breasts_photoreal_pass44_threequarter.png), [`breasts_photoreal_pass44_areola.png`](breasts_photoreal_pass44_areola.png), [`comparison_breasts_photoreal_pass44.png`](comparison_breasts_photoreal_pass44.png), [`current-best-set_pass44.png`](current-best-set_pass44.png); details in [`photoreal-pass-44.md`](photoreal-pass-44.md). Status remains **offline look-dev, not photorealistic**.

## Pass 45 — warped irregular areola folds

Pass 45 replaces the regular radial areola streaks with warped, irregular folds: `ang_w = ang + 0.46sin(4ang+2.2r) + 0.28sin(7ang−3.1r+0.7) + 0.17sin(11ang+5r+1.9)`, second family `+0.8sin(3ang)`, radial envelope `0.50+0.50tanh((r−0.32)/0.34)` (weaker near the nipple, stronger toward the rim); chest mesh rebuilt, same 3/4 areola camera/window light/material as pass 44. The areola reads less like a shader disc; 3/4 areola remains the best chest frame. Metrics 0.675/0.522/0.451, sat 0.320, luma 0.558, p10/p90 0.323/0.677. New files: [`breasts_photoreal_pass45_areola_folds.png`](breasts_photoreal_pass45_areola_folds.png), [`comparison_breasts_photoreal_pass45.png`](comparison_breasts_photoreal_pass45.png), [`detail_areola_pass45_folds.png`](detail_areola_pass45_folds.png), [`current-best-set_pass45.png`](current-best-set_pass45.png); details in [`photoreal-pass-45.md`](photoreal-pass-45.md). Status remains **offline look-dev, not photorealistic**.

## Pass 46 — clitoral hood / glans macro

Pass 46 adds a new macro view of the clitoral hood and glans: eye (0.008, −0.150, 0.054), target (0, −0.060, 0.044), lens 70, f/13 DOF, 1200×1800, 192 spp; soft light pass 27; grade exp 0.98, contrast 1.13, sat 1.04, vignette 0.28 (first grade at exp 1.065 was overexposed). Shows the frilled hood edge, glans, upper minora folds, droplets and vellus; the hood edge reads as a regular ruffled skirt and the mons top is heavily blurred, so it is an additional detail view, not in the best set. Metrics 0.749/0.596/0.529, sat 0.288, luma 0.632, p10/p90 0.434/0.747. New files: [`labia_photoreal_pass46_hood_macro.png`](labia_photoreal_pass46_hood_macro.png), [`comparison_labia_photoreal_pass46.png`](comparison_labia_photoreal_pass46.png); details in [`photoreal-pass-46.md`](photoreal-pass-46.md). Status remains **offline look-dev, not photorealistic**.

## Pass 47 — hood rim softened + irregular folds

Pass 47 removes the regular ruffled fan at the hood rim seen in pass 46: `sculpt_vulva.py` blends the rim region (`hood_rim`, z≈48 mm, |x|<3–5.8 mm) 62% toward a σ=2.6 blur and adds irregular warped folds; `female_vulva_natural/full` rebuilt. Hood macro camera/grade from pass 46. The hood edge reads as soft irregular skin folds; mons top still heavily blurred; not in best set. Metrics 0.753/0.600/0.533, sat 0.287, luma 0.636, p10/p90 0.436/0.748. New files: [`labia_photoreal_pass47_hood_soft.png`](labia_photoreal_pass47_hood_soft.png), [`comparison_labia_photoreal_pass47.png`](comparison_labia_photoreal_pass47.png), [`detail_hood_pass47_soft.png`](detail_hood_pass47_soft.png); details in [`photoreal-pass-47.md`](photoreal-pass-47.md). Status remains **offline look-dev, not photorealistic**.

## Pass 48 — reframed hood + upper minora macro

Pass 48 reframes the pass 47 hood macro: eye (0.008, −0.152, 0.046), target (0, −0.060, 0.038), lens 74, f/13 DOF, 1200×1800 (z≈23–53 mm) — the hood/glans sit at the top, upper minora folds, droplets and vellus fill the frame, and the mons top no longer dominates; pass 47 sculpt and pass 27 soft light/grade 46/47 retained. Balanced macro; pale minora ruffle edges still read procedural; not in best set. Metrics 0.706/0.533/0.463, sat 0.346, luma 0.578, p10/p90 0.395/0.695. New files: [`labia_photoreal_pass48_upper_macro.png`](labia_photoreal_pass48_upper_macro.png), [`comparison_labia_photoreal_pass48.png`](comparison_labia_photoreal_pass48.png); details in [`photoreal-pass-48.md`](photoreal-pass-48.md). Status remains **offline look-dev, not photorealistic**.

## Pass 49 — softer, irregular minora free edges

Pass 49 softens the free-edge frills of the labia minora: phases are warped in X and Z (`ph1/2/3` with 1.7/2.0/0.85-frequency warps) and amplitudes drop from 0.34/0.32/0.18 to 0.27/0.27/0.14 mm; `female_vulva_natural/full` rebuilt. In the pass 48 upper macro the pale ruffle edges no longer read as a repeating sine wave; folds read as wet mucosa. Not in best set. Metrics 0.706/0.533/0.459, sat 0.346, luma 0.577, p10/p90 0.393/0.695. New files: [`labia_photoreal_pass49_soft_edges.png`](labia_photoreal_pass49_soft_edges.png), [`comparison_labia_photoreal_pass49.png`](comparison_labia_photoreal_pass49.png); details in [`photoreal-pass-49.md`](photoreal-pass-49.md). Status remains **offline look-dev, not photorealistic**.

## Pass 50 — body-context rebuilt on the pass 49 sculpt

Pass 50 rebuilds the 3/4 body-context on the current sculpt: `make_vulva_bridge.py` re-run from pass 49 `female_vulva_natural.json` (soft hood rim, irregular minora edges) + body skin (band 12 mm, tuck 1.5 mm, body-like outer normals, body tone/mottle, stray body hair; 38,127 verts/75,079 tris). Pass 43 camera/lateral light retained; seam retouched at x≈1044.5. Body-context is consistent with the macro sculpt again; residual lighter upper-right zone; WIP. Metrics 0.686/0.510/0.420, sat 0.406, luma 0.553, p10/p90 0.386/0.676. New files: [`body_context_pass50_current.png`](body_context_pass50_current.png), [`comparison_body_context_pass50.png`](comparison_body_context_pass50.png), [`detail_body_context_pass50_vulva.png`](detail_body_context_pass50_vulva.png); details in [`photoreal-pass-50.md`](photoreal-pass-50.md). Status remains **offline look-dev, not photorealistic**.

## Pass 51 — left 3/4 areola/nipple (nipple reads more projected)

Pass 51 mirrors the 3/4 areola view to the left breast: eye (−0.175, 0.350, 0.400), target (−0.075, 0.355, 0.152), lens 62, f/3.4 (left areola centre ≈ −0.080, 0.359, 0.157); mesh/material pass 31/45/21; window light/grade pass 17. Because the left areola/nipple are slightly larger and the angle catches the nipple in profile, the nipple reads much more projected; the frame is the most photographic chest image so far and enters the current-best set (pass 45 right-side frame remains an alternate). Metrics 0.737/0.592/0.525, sat 0.277, luma 0.626, p10/p90 0.512/0.737. New files: [`breasts_photoreal_pass51_left_areola.png`](breasts_photoreal_pass51_left_areola.png), [`comparison_breasts_photoreal_pass51.png`](comparison_breasts_photoreal_pass51.png), [`current-best-set_pass51.png`](current-best-set_pass51.png); details in [`photoreal-pass-51.md`](photoreal-pass-51.md). Status remains **offline look-dev, not photorealistic**.

## Pass 52 — nipple micro-crack network (Voronoi)

Pass 52 adds irregular micro-cracks to the nipple: Voronoi `DISTANCE_TO_EDGE` (3D, scale 1550), ramp 0→1 at 0.045, ×a_nipple ×0.90 added to `nip_bump`; bump strength 0.82→0.96, distance 0.0006→0.00065. Same left 3/4 camera/window light/material as pass 51 (1400×1750, 192 spp). The highlight is less plastic and the surface reads as living skin in the 100% crop; nipple remains an ellipsoid with shader detail; pass 52 replaces pass 51 in the best set. Metrics 0.737/0.588/0.525, sat 0.277, luma 0.625, p10/p90 0.512/0.737. New files: [`breasts_photoreal_pass52_nipple_cracks.png`](breasts_photoreal_pass52_nipple_cracks.png), [`comparison_breasts_photoreal_pass52.png`](comparison_breasts_photoreal_pass52.png), [`detail_nipple_pass52.png`](detail_nipple_pass52.png), [`current-best-set_pass52.png`](current-best-set_pass52.png); details in [`photoreal-pass-52.md`](photoreal-pass-52.md). Status remains **offline look-dev, not photorealistic**.

## Pass 53 — closer left areola/nipple 3/4 macro

Pass 53 moves the left 3/4 camera closer: eye (−0.150, 0.350, 0.390), target (−0.078, 0.358, 0.155), lens 75, f/4.0, 1400×1750, 192 spp; mesh/material pass 31/45/21/52; window light/grade pass 17. The larger areola/nipple frame shows the Voronoi nipple micro-cracks, Montgomery bumps, warped areola folds and vellus; less breast context than pass 52, so it is an alternate (best set keeps pass 52). Metrics 0.729/0.584/0.522, sat 0.279, luma 0.621, p10/p90 0.482/0.717. New files: [`breasts_photoreal_pass53_areola_macro.png`](breasts_photoreal_pass53_areola_macro.png), [`comparison_breasts_photoreal_pass53.png`](comparison_breasts_photoreal_pass53.png); details in [`photoreal-pass-53.md`](photoreal-pass-53.md). Status remains **offline look-dev, not photorealistic**.

## Pass 54 — best-of sheet + consolidated status

Pass 54 adds a best-of overview: [`best-of_pass54.png`](best-of_pass54.png) (8 tiles: vulva soft/side/upper macro/hood macro, body-context WIP, chest frontal/left 3/4/closer macro) and [`BEST-OF.md`](BEST-OF.md) with metrics, what improved across passes 29–53, honest limitations and reproduction notes. Best set unchanged: [`current-best-set_pass52.png`](current-best-set_pass52.png). Status remains **offline look-dev, not photorealistic**.

## Pass 55 — nipple tip lobulation + central dimple

Pass 55 changes the nipple geometry: `prepare_female.py` adds a mild 3-lobe tip lobulation (±0.17 mm) and a gentle central dimple (−0.30 mm) about the areola centres (±0.08, 0.36); chest mesh rebuilt. Left 3/4 camera/window light/grade and Voronoi cracks from pass 52. The nipple tip reads less like a perfect ball in the 100% crop; replaced pass 52 in the best set. Metrics 0.737/0.588/0.525, sat 0.277, luma 0.625, p10/p90 0.512/0.737. New files: [`breasts_photoreal_pass55_nipple_shape.png`](breasts_photoreal_pass55_nipple_shape.png), [`comparison_breasts_photoreal_pass55.png`](comparison_breasts_photoreal_pass55.png), [`detail_nipple_pass55.png`](detail_nipple_pass55.png), [`current-best-set_pass55.png`](current-best-set_pass55.png); details in [`photoreal-pass-55.md`](photoreal-pass-55.md). Status remains **offline look-dev, not photorealistic**.

## Pass 56 — closer areola macro with lobulated nipple

Pass 56 re-renders the pass 53 closer 3/4 areola macro on the pass 55 chest mesh (nipple tip lobulation + central dimple): same camera (eye −0.150, 0.350, 0.390; target −0.078, 0.358, 0.155; lens 75; f/4.0), window light/grade pass 17, 1400×1750, 192 spp. The nipple reads less like a ball in the macro; alternate to pass 55 (not in current best set). Metrics 0.729/0.584/0.522, sat 0.279, luma 0.621, p10/p90 0.482/0.717. New files: [`breasts_photoreal_pass56_areola_macro.png`](breasts_photoreal_pass56_areola_macro.png), [`comparison_breasts_photoreal_pass56.png`](comparison_breasts_photoreal_pass56.png); details in [`photoreal-pass-56.md`](photoreal-pass-56.md). Status remains **offline look-dev, not photorealistic**.

## Pass 57 — mucosal micro-cobble microrelief

Pass 57 adds a fine mucosal microrelief in wet zones: Voronoi F1 (3D, scale 2600), ramp 0→1 at 0.38, ×a_wet ×0.90, `bump_muc` strength 0.26 / distance 0.00042, inserted between the wrinkle and pore bumps. In the pass 48 upper macro the mucosa reads slightly more granular/wet instead of smooth plastic; effect is subtle. Not in best set. Metrics 0.706/0.533/0.459, sat 0.346, luma 0.577, p10/p90 0.392/0.695. New files: [`labia_photoreal_pass57_mucosa.png`](labia_photoreal_pass57_mucosa.png), [`comparison_labia_photoreal_pass57.png`](comparison_labia_photoreal_pass57.png), [`detail_mucosa_pass57.png`](detail_mucosa_pass57.png); details in [`photoreal-pass-57.md`](photoreal-pass-57.md). Status remains **offline look-dev, not photorealistic**.

## Pass 58 — soft DOF close-up refreshed on current sculpt/material

Pass 58 re-renders the pass 27/32 soft DOF close-up on the current state: pass 49 mesh (soft hood rim, irregular minora), pass 57 mucosa micro-cobble, pass 32 hair, pass 24 droplets, pass 27 soft light; camera eye (0.030, −0.1615, 0.0406), target (0, −0.0605, 0.030), lens 55, f/8, 1200×1800, 192 spp. Best close-up is consistent again with the current sculpt; replaced pass 32 in the best set. Metrics 0.773/0.588/0.510, sat 0.333, luma 0.635, p10/p90 0.427/0.761. New files: [`labia_photoreal_pass58_current_soft.png`](labia_photoreal_pass58_current_soft.png), [`comparison_labia_photoreal_pass58.png`](comparison_labia_photoreal_pass58.png), [`current-best-set_pass58.png`](current-best-set_pass58.png); details in [`photoreal-pass-58.md`](photoreal-pass-58.md). Status remains **offline look-dev, not photorealistic**.

## Pass 59 — side/window variant refreshed on current sculpt/material

Pass 59 rebuilds the side/window DOF close-up from the current scene (pass 57 material, pass 49 sculpt, pass 32 hair, pass 24 droplets) with the pass 19 side light/grade; eye (0.030, −0.1615, 0.0406), target (0, −0.0605, 0.030), lens 55, f/8, 1200×1800, 192 spp. Both close-up variants are now consistent with the current sculpt; pass 59 replaced pass 34 in the best set. Metrics 0.733/0.537/0.451, sat 0.376, luma 0.584, p10/p90 0.367/0.772. New files: [`labia_photoreal_pass59_side_current.png`](labia_photoreal_pass59_side_current.png), [`comparison_labia_photoreal_pass59.png`](comparison_labia_photoreal_pass59.png), [`current-best-set_pass59.png`](current-best-set_pass59.png); details in [`photoreal-pass-59.md`](photoreal-pass-59.md). Status remains **offline look-dev, not photorealistic**.

## Pass 60 — best-of refresh (passes 55–59)

Pass 60 refreshes the overview: [`best-of_pass60.png`](best-of_pass60.png) and [`BEST-OF.md`](BEST-OF.md) now point at the current best frames — vulva pass 58 (soft, current sculpt/material) + pass 59 (side), upper macro pass 49, hood macro pass 47, body-context pass 50 (WIP), chest pass 33 (frontal), pass 55 (left 3/4 with lobulated nipple), pass 56 (closer macro). Best set: [`current-best-set_pass59.png`](current-best-set_pass59.png). Status remains **offline look-dev, not photorealistic**; blocker unchanged (`BLOCKER.md`).

## Pass 61 — fine areola skin microrelief

Pass 61 adds fine irregular wrinkles to the areola skin: noise 1050/detail 5/rough 0.62/distortion 0.5, ramp 0.36→0.66, ×a_areola ×0.75, `bump_af` strength 0.34 / distance 0.00038 inserted between the Montgomery/crease bump and the nipple bump. Left 3/4 camera/window light/grade from pass 52 (1400×1750, 192 spp). The areola reads less like a painted radial disc in the 100% crop; replaced pass 55 in the best set. Metrics 0.737/0.588/0.525, sat 0.277, luma 0.625, p10/p90 0.512/0.737. New files: [`breasts_photoreal_pass61_areola_texture.png`](breasts_photoreal_pass61_areola_texture.png), [`comparison_breasts_photoreal_pass61.png`](comparison_breasts_photoreal_pass61.png), [`detail_areola_pass61.png`](detail_areola_pass61.png), [`current-best-set_pass61.png`](current-best-set_pass61.png); details in [`photoreal-pass-61.md`](photoreal-pass-61.md). Status remains **offline look-dev, not photorealistic**.

## Pass 62 — body-context light shifted left

Pass 62 shifts the body-context lighting left: front fill (−0.06, −0.27, 0.08) 0.22 W, fill 0.055 W, key (−0.32, −0.12, 0.18) 1.8×0.62 W, rim 0.45 W, env 0.060, exposure 0.50; pass 50/43 camera/geometry/hair; seam retouched at x≈1046. The left thigh/mons are better lit and the right band stands out less; residual lighter/smoother right zone; WIP not in best set. Metrics 0.667/0.498/0.408, sat 0.414, luma 0.543, p10/p90 0.344/0.669. New files: [`body_context_pass62_light.png`](body_context_pass62_light.png), [`comparison_body_context_pass62.png`](comparison_body_context_pass62.png); details in [`photoreal-pass-62.md`](photoreal-pass-62.md). Status remains **offline look-dev, not photorealistic**.

## Pass 63 — best-of refresh (passes 58–62)

Pass 63 updates the overview for the current best frames: [`best-of_pass63.png`](best-of_pass63.png) and [`BEST-OF.md`](BEST-OF.md) now feature vulva pass 58 (soft) + pass 59 (side), upper macro pass 49, hood macro pass 47, body-context pass 62 (WIP, light shifted left), chest pass 33 (frontal), pass 61 (left 3/4 with areola microrelief), pass 56 (closer macro); best set [`current-best-set_pass61.png`](current-best-set_pass61.png). Status remains **offline look-dev, not photorealistic**; blocker unchanged.

## Pass 65 — body-context on refined body (58k verts) + body freckles/mottle

Pass 65 rebuilds the body-context on the refined body mesh (58,003 verts / 115,473 tris): `make_vulva_bridge_refined.py` fits the 12 mm patch band to the refined surface (grid-accelerated nearest triangle; 16,040 band verts; median 1.0 mm), tucks 1.5 mm, blends outer normals to body (k=6, σ=4.5 mm), and adds body tone mottling, 34 freckles/blemishes and 10 reddish spots near the vulva plus right-band darkening; combined mesh 82,900 verts / 164,625 tris. Pass 62 light/camera; seam retouched at x≈1035. The skin around the vulva is richer (mottle/freckles, finer geometry); right zone still lighter/smoother; WIP not in best set. Metrics 0.671/0.506/0.416, sat 0.409, luma 0.547, p10/p90 0.344/0.673. New files: [`body_context_pass65_refined.png`](body_context_pass65_refined.png), [`comparison_body_context_pass65.png`](comparison_body_context_pass65.png); details in [`photoreal-pass-65.md`](photoreal-pass-65.md). Status remains **offline look-dev, not photorealistic**.

## Pass 66 — best-of refresh (pass 65) + cut-face experiment abandoned

Pass 66 refreshes the overview for the pass 65 refined-body body-context: [`best-of_pass66.png`](best-of_pass66.png), [`BEST-OF.md`](BEST-OF.md). Cutting refined body faces under the patch (all-inside R, y>−0.09; 16,001 faces) was tested and abandoned — the tucked patch band leaves visible holes/background where body faces are removed; `make_vulva_bridge_refined.py` is kept at the pass 65 no-cut version. Best set unchanged: [`current-best-set_pass61.png`](current-best-set_pass61.png). Status remains **offline look-dev, not photorealistic**.

## Pass 67 — soft labia-majora/thigh crease on the body

Pass 67 adds a soft vertical fold to the refined body at the labia-majora/inner-thigh boundary: `line_x = 0.0245 + 0.003·sin((z−0.005)·85)`, Gaussian width 3.5 mm, z 0–64 mm, inward +1.8 mm plus an outer bulge −0.6 mm at +6 mm (right 1.0 / left 0.78), with crease shading (8.5/10.5/11.5% darkening +0.010 R); normals are recomputed after deformation and the 12 mm patch band is fitted to the deformed surface. Pass 62/65 light/camera; seam retouched at x≈1036. The flat pale right band now reads as a natural shaded fold with a soft outer ridge; residual procedural crease / CC0 body / post retouch; WIP not in best set. Metrics 0.671/0.502/0.412, sat 0.413, luma 0.544, p10/p90 0.343/0.669. New files: [`body_context_pass67_crease.png`](body_context_pass67_crease.png), [`comparison_body_context_pass67.png`](comparison_body_context_pass67.png); details in [`photoreal-pass-67.md`](photoreal-pass-67.md). Status remains **offline look-dev, not photorealistic**.

## Pass 68 — best-of refresh (pass 67)

Pass 68 updates the overview for the pass 67 crease body-context: [`best-of_pass68.png`](best-of_pass68.png), [`BEST-OF.md`](BEST-OF.md) (body-context row now pass 67: refined body + soft labia-majora/thigh crease). Best set unchanged: [`current-best-set_pass61.png`](current-best-set_pass61.png). Status remains **offline look-dev, not photorealistic**.

## Pass 69 — soft frontal chest refreshed on current mesh/material

Pass 69 rebuilds `female_chest_soft_scene.py` from the current chest scene (pass 61 material: veins 0.42, warped areola folds, Voronoi nipple cracks, lobulated nipple + dimple, areola microrelief) + pass 12 soft light (key 11 W/0.40 m, fill 0.70 W, rim 4.2 W, bounce 0.38 W, env 0.075, exposure 0.10); camera eye (0.040, 0.350, 0.440), target (0, 0.350, 0.140), lens 40, f/3.4; 1400×1750, 192 spp; soft grade. Frontal soft portrait is consistent again with the current chest state; replaced pass 33 in the best set. Metrics 0.780/0.608/0.529, sat 0.323, luma 0.650, p10/p90 0.437/0.770. New files: [`breasts_photoreal_pass69_soft_current.png`](breasts_photoreal_pass69_soft_current.png), [`comparison_breasts_photoreal_pass69.png`](comparison_breasts_photoreal_pass69.png), [`current-best-set_pass69.png`](current-best-set_pass69.png); details in [`photoreal-pass-69.md`](photoreal-pass-69.md). Status remains **offline look-dev, not photorealistic**.

## Pass 70 — best-of refresh (pass 69)

Pass 70 updates the overview for the pass 69 soft frontal chest: [`best-of_pass70.png`](best-of_pass70.png), [`BEST-OF.md`](BEST-OF.md); best set [`current-best-set_pass69.png`](current-best-set_pass69.png) (vulva pass 58 + 59, chest pass 69 + 61). Status remains **offline look-dev, not photorealistic**.

## Pass 71 — right 3/4 areola refreshed on current material

Pass 71 re-renders the pass 45 right 3/4 areola on the current mesh/material: eye (0.175, 0.350, 0.400), target (0.075, 0.355, 0.152), lens 62, f/3.4, 1400×1750, 192 spp, window light/grade pass 17. Right areola is smaller (×0.965) and the right nipple reads less projected than the left; both 3/4 sides are now consistent with the current state (pass 61 left, pass 71 right). Alternate to pass 61; not in best set. Metrics 0.675/0.518/0.451, sat 0.320, luma 0.557, p10/p90 0.323/0.677. New files: [`breasts_photoreal_pass71_right_areola.png`](breasts_photoreal_pass71_right_areola.png), [`comparison_breasts_photoreal_pass71.png`](comparison_breasts_photoreal_pass71.png); details in [`photoreal-pass-71.md`](photoreal-pass-71.md). Status remains **offline look-dev, not photorealistic**.

## Pass 72 — 3/4 chest portrait refreshed on current material

Pass 72 re-renders the pass 44 3/4 chest portrait on the current mesh/material: eye (0.175, 0.342, 0.405), target (0.025, 0.345, 0.140), lens 55, f/3.4, 1400×1750, 192 spp, window light/grade pass 17. Right breast/areola in focus, left in DOF blur; both 3/4 areolae now show the current warped folds, Voronoi cracks, lobulated nipple and areola microrelief. Alternate; not in best set. Metrics 0.686/0.541/0.475, sat 0.321, luma 0.577, p10/p90 0.352/0.661. New files: [`breasts_photoreal_pass72_threequarter_current.png`](breasts_photoreal_pass72_threequarter_current.png), [`comparison_breasts_photoreal_pass72.png`](comparison_breasts_photoreal_pass72.png); details in [`photoreal-pass-72.md`](photoreal-pass-72.md). Status remains **offline look-dev, not photorealistic**.

## Pass 73 — verification & consistency audit

Pass 73 adds [`tools/photoreal-anatomy/verify.py`](../../tools/photoreal-anatomy/verify.py) and [`VERIFY.md`](VERIFY.md): it checks artifact hashes, required files, current-best-set existence, script compilation, absence of reference images in the repo, and that scripts never access the reference folder. Result: **0 errors, 4 warnings** (the warnings are documentation mentions of the reference provenance path only). Counts in BLOCKER/README were refreshed to 72 passes / 288 artifacts; BEST-OF header to pass 73 (alternates pass 71/72 added). Status remains **offline look-dev, not photorealistic**; blocker unchanged.

## Pass 74 — wet folds/introitus macro

Pass 74 adds a wet macro of the mucosal folds and introitus: eye (0.016, −0.148, 0.034), target (0, −0.058, 0.026), lens 66, f/16 DOF, 1200×1800, 192 spp; pass 57 material (mucosa micro-cobble, wet coat, 18 droplets); grade exp 0.98, contrast 1.13, sat 1.04, vignette 0.28. Darker/rosier detail frame showing folds, urethral dimple, introitus, droplets and wet highlights; alternate detail, not in best set. Metrics 0.643/0.455/0.384, sat 0.397, luma 0.502, p10/p90 0.340/0.627. New files: [`labia_photoreal_pass74_wet_macro.png`](labia_photoreal_pass74_wet_macro.png), [`comparison_labia_photoreal_pass74.png`](comparison_labia_photoreal_pass74.png); details in [`photoreal-pass-74.md`](photoreal-pass-74.md). Status remains **offline look-dev, not photorealistic**.

## Pass 75 — portrait body-context (1200×1600)

Pass 75 renders the 3/4 body-context in portrait format: 1200×1600, lens 72, eye (0.045, −0.272, 0.062), target (0, −0.055, 0.030), f/8; the vulva occupies ~59% of frame width with thighs, mons, the soft labia-majora/thigh fold, freckles/mottle and hair framing it. Seam retouched with the adapted `retouch_body_seam_v4.py` (rows 360–1240, search x 830–920, median x≈872). Residual procedural crease/CC0 body/post retouch; WIP not in best set. Metrics 0.667/0.490/0.408, sat 0.400, luma 0.530, p10/p90 0.329/0.644. New files: [`body_context_pass75_portrait.png`](body_context_pass75_portrait.png), [`comparison_body_context_pass75.png`](comparison_body_context_pass75.png); details in [`photoreal-pass-75.md`](photoreal-pass-75.md). Status remains **offline look-dev, not photorealistic**.

## Pass 76 — best-of refresh (pass 75)

Pass 76 updates the overview for the pass 75 portrait body-context: [`best-of_pass76.png`](best-of_pass76.png), [`BEST-OF.md`](BEST-OF.md) (body-context row → pass 75 portrait, ~59% frame width; alternates include pass 74 wet macro and pass 67 landscape). Best set unchanged: [`current-best-set_pass69.png`](current-best-set_pass69.png). Status remains **offline look-dev, not photorealistic**.

## Pass 78 — nipple/areola rework after user crop critique

The user's 146-px nipple crop was honestly judged **not realistic**: a smooth wax ball. Root-cause in code: `make_chest` never recomputed normals after displacement (`N2 = N`), so earlier lobulation/dimple did not shade; relief was too small/noisy; nipple roughness was 0.235 with a broken coat mix and specular 0.5. Pass 78 adds real sculpted geometry (3 tip lobules ±0.90 mm, clefts −0.80 mm, 7 side folds ±0.44 mm, asymmetric bulge, central cleft −1.10 mm + rim, base groove −0.58 mm, 5 lobules, 8 papules; areola 17 ridges ±0.30 mm, 10 Montgomery nodules +0.34–0.55 mm), recomputes + gently smooths vertex normals from the displaced mesh, fixes material (roughness skin 0.44 / areola 0.37 / nipple 0.375; coat 0.048 + 0.085·areola + 0.060·nipple, rough 0.30; spec 0.38; cracks 0.72; colour mottle), and re-renders the left 3/4, a new grazing macro and the soft frontal frame. In the 146-px crop the nipple is no longer a smooth ball (cleft/lobes, irregular silhouette, mottle), but remains procedural; grazing macro shows a hard rim highlight. New best set: [`current-best-set_pass78.png`](current-best-set_pass78.png). Files: `breasts_photoreal_pass78_sculpt_34.png`, `breasts_photoreal_pass78_grazing.png`, `breasts_photoreal_pass78_soft_frontal.png`, `comparison_nipple_pass78_146px.png`, `comparison_nipple_pass78_crops.png`, `comparison_breasts_photoreal_pass78*.png`; details in [`photoreal-pass-78.md`](photoreal-pass-78.md). Status remains **offline look-dev, not photorealistic**.

## Pass 79 — nipple rework refinement (softer grazing light, gentler shape)

Pass 79 refines pass 78: asymmetric bulge 0.34→0.22 mm, cleft grooves 0.80→0.64 mm, base groove 0.58→0.48 mm, normal smoothing 0.52/0.48; nipple roughness 0.395, spec 0.34, coat add 0.030; a dedicated softer/lower key (`female_chest_graze_scene.py`: key −0.55, 0.36, 0.64; 9.5 W / 0.62 m; fill 0.85; bounce 0.42; exposure 0.22) for the grazing macro; 3/4, grazing and soft frontal re-rendered. Grazing highlight is softer/greyer, the wedge is gentler; the top edge still reads light and everything remains procedural. New best set: [`current-best-set_pass79.png`](current-best-set_pass79.png). Files: [`breasts_photoreal_pass79_sculpt_34.png`](breasts_photoreal_pass79_sculpt_34.png), [`breasts_photoreal_pass79_grazing_soft.png`](breasts_photoreal_pass79_grazing_soft.png), [`breasts_photoreal_pass79_soft_frontal.png`](breasts_photoreal_pass79_soft_frontal.png), [`comparison_nipple_pass79_146px.png`](comparison_nipple_pass79_146px.png), [`comparison_breasts_photoreal_pass79.png`](comparison_breasts_photoreal_pass79.png); details in [`photoreal-pass-79.md`](photoreal-pass-79.md). Status remains **offline look-dev, not photorealistic**.

## Pass 80 — areola pigmentation calibration

After the pass 78/79 geometry rework the areola read too blotchy ("rash"): dark Montgomery dots, strong mottle, dark outer rim. Pass 80 calibrates the shader: `mont_fac` 0.50→0.20 with a lighter tone (0.72, 0.50, 0.42); colour mottle noise 560→360 and amplitude 0.91–1.07; radial outer rim 0.66/0.55/0.50→0.78/0.67/0.61; gland dots 0.74→0.56. Soft frontal, 3/4 and grazing re-rendered (1400×1750, 192 spp). Soft frontal 0.784/0.604/0.525 (sat 0.330, luma 0.646, 0.434–0.763); 3/4 0.737/0.584/0.522; grazing 0.733/0.569/0.506. New best set: [`current-best-set_pass80.png`](current-best-set_pass80.png); comparisons [`comparison_areola_pass80.png`](comparison_areola_pass80.png), [`comparison_breasts_photoreal_pass80.png`](comparison_breasts_photoreal_pass80.png); details in [`photoreal-pass-80.md`](photoreal-pass-80.md). Status remains **offline look-dev, not photorealistic**.

## Pass 81 — real vulva mucosal microrelief

Pass 81 applies the pass 78–80 approach to the vulva (real sculpted geometry + recomputed normals): glans clitoris cobblestone (24 bumps 0.05–0.11 mm), vestibular papillae (68 bumps 0.06–0.14 mm), inner-labia longitudinal ridges 0.075 mm, hood/prepuce wrinkles 0.070 mm, outer-labia crepe 0.055 mm — on the 193×129 sculpt grid. Both close-ups re-rendered: soft (pass 58 camera/grade) and side/window (pass 59 scene/grade), 1200×1800, 192 spp. Soft 0.773/0.588/0.510; side 0.733/0.537/0.451. New best set: [`current-best-set_pass81.png`](current-best-set_pass81.png); comparisons [`comparison_labia_photoreal_pass81.png`](comparison_labia_photoreal_pass81.png), [`comparison_labia_photoreal_pass81_side.png`](comparison_labia_photoreal_pass81_side.png), [`comparison_labia_micro_pass81.png`](comparison_labia_micro_pass81.png) (100% crop); details in [`photoreal-pass-81.md`](photoreal-pass-81.md). Status remains **offline look-dev, not photorealistic**.

## Pass 82 — body-context refreshed on pass 81 vulva sculpt

Pass 82 rebuilds the body bridge (82,900 verts / 164,625 tris = refined body 58,003v + pass 81 vulva patch with mucosal microrelief) and re-renders the 1200×1600 portrait body-context (lens 72, f/8, pass 62 light); seam retouched with v4 at median x≈871. Metrics unchanged: 0.667/0.490/0.408, sat 0.400, luma 0.530, 0.330–0.644. WIP: seam post-retouched, procedural fold, CC0 body; not in best set. New files: [`body_context_pass82_portrait.png`](body_context_pass82_portrait.png), [`comparison_body_context_pass82.png`](comparison_body_context_pass82.png); details in [`photoreal-pass-82.md`](photoreal-pass-82.md). Status remains **offline look-dev, not photorealistic**.

## Pass 83 — best-of refresh after pass 78–82

Pass 83 updates the overview: [`best-of_pass83.png`](best-of_pass83.png) and [`BEST-OF.md`](BEST-OF.md) now show vulva pass 81 (soft + side), body-context pass 82 (on pass 81 sculpt), chest pass 80 (soft frontal + left 3/4 + grazing nipple macro); best set remains [`current-best-set_pass81.png`](current-best-set_pass81.png). Details in [`photoreal-pass-83.md`](photoreal-pass-83.md). Status remains **offline look-dev, not photorealistic**.

## Pass 84 — sharper glans, coronal sulcus, hood arch, frenulum, minora edge

Pass 84 sharpens the vulva macro-form after pass 81: glans exposure +0.55 mm (distinct button), coronal sulcus ring +0.40 mm, hood/prepuce arch +0.42 mm, hood–glans groove +0.30 mm, frenulum folds −0.30 mm, extra minora free-edge fold −0.10 mm, sulcus +0.16 mm, outer-labia crepe −0.030 mm. Soft and side close-ups re-rendered (1200×1800, 192 spp): soft 0.773/0.584/0.506; side 0.729/0.533/0.447. New best set [`current-best-set_pass84.png`](current-best-set_pass84.png); comparisons [`comparison_vulva_glans_pass84.png`](comparison_vulva_glans_pass84.png), [`comparison_labia_photoreal_pass84.png`](comparison_labia_photoreal_pass84.png), [`comparison_labia_photoreal_pass84_side.png`](comparison_labia_photoreal_pass84_side.png); details in [`photoreal-pass-84.md`](photoreal-pass-84.md). Status remains **offline look-dev, not photorealistic**.

## Pass 85 — body-context on pass 84 sculpt + best-of refresh

Pass 85 rebuilds the body bridge on the pass 84 vulva sculpt (82,900 verts / 164,625 tris) and re-renders the 1200×1600 portrait body-context (lens 72, f/8; seam retouched x≈871): 0.667/0.490/0.408. It also refreshes [`best-of_pass85.png`](best-of_pass85.png) and [`BEST-OF.md`](BEST-OF.md) with vulva pass 84 (soft + side), body-context pass 85 and chest pass 80 (soft, 3/4, grazing). New files: [`body_context_pass85_portrait.png`](body_context_pass85_portrait.png), [`comparison_body_context_pass85.png`](comparison_body_context_pass85.png); details in [`photoreal-pass-85.md`](photoreal-pass-85.md). Status remains **offline look-dev, not photorealistic**.

## Pass 86 — minora asymmetry, stronger rugae, finer hood folds

Pass 86 adds natural asymmetry (left labium minus fuller +0.28 mm / right slightly flatter −0.16 mm), stronger longitudinal rugae on the inner labia (+0.050 mm modulated by Z) and finer asymmetric transverse hood-rim folds (0.085 mm). Soft and side close-ups re-rendered (1200×1800, 192 spp): soft 0.769/0.584/0.502; side 0.729/0.533/0.447. New best set [`current-best-set_pass86.png`](current-best-set_pass86.png); comparisons [`comparison_labia_mid_pass86.jpg`](comparison_labia_mid_pass86.jpg), [`comparison_labia_top_pass86.jpg`](comparison_labia_top_pass86.jpg), [`comparison_labia_photoreal_pass86.png`](comparison_labia_photoreal_pass86.png), [`comparison_labia_photoreal_pass86_side.png`](comparison_labia_photoreal_pass86_side.png); details in [`photoreal-pass-86.md`](photoreal-pass-86.md). Status remains **offline look-dev, not photorealistic**.

## Pass 87 — thinner, irregularly fringed minora free edges

Pass 87 compresses the minora edge band toward the midline by 8.5% and adds an irregular fringe/notch modulation (±0.13 mm X, −0.06 mm Y) along z — the pale free edge reads thinner and less tubular. Soft and side close-ups re-rendered (1200×1800, 192 spp): soft 0.773/0.584/0.506; side 0.729/0.533/0.447. New best set [`current-best-set_pass87.png`](current-best-set_pass87.png); comparisons [`comparison_labia_edge_pass87.jpg`](comparison_labia_edge_pass87.jpg), [`comparison_labia_photoreal_pass87.png`](comparison_labia_photoreal_pass87.png), [`comparison_labia_photoreal_pass87_side.png`](comparison_labia_photoreal_pass87_side.png); details in [`photoreal-pass-87.md`](photoreal-pass-87.md). Status remains **offline look-dev, not photorealistic**.

## Pass 89 — oblique 3/4 vulva close-up refreshed on current sculpt

Pass 89 re-renders the pass 29 oblique 3/4 vulva close-up on the pass 87 sculpt (eye 0.050, −0.152, 0.050; target 0, −0.060, 0.032; lens 62, f/8 DOF; 1200×1800, 192 spp; pass 24 light/grade; pass 57 material). Metrics 0.765/0.576/0.498, sat 0.340, luma 0.623, 0.448–0.752. It shows volume/depth of the vulva, glans under the hood, folds and wet mucosa; alternate close-up (not in best set; added to BEST-OF alternatives). New files: [`labia_photoreal_pass89_oblique.png`](labia_photoreal_pass89_oblique.png), [`comparison_labia_photoreal_pass89.png`](comparison_labia_photoreal_pass89.png); details in [`photoreal-pass-89.md`](photoreal-pass-89.md). Status remains **offline look-dev, not photorealistic**.

## Pass 90 — best-of refreshed after pass 84–89

[`best-of_pass90.png`](best-of_pass90.png) and [`BEST-OF.md`](BEST-OF.md) now show vulva pass 87 soft/side, oblique pass 89, body-context pass 85 and chest pass 80 soft/3-4/grazing; best set remains [`current-best-set_pass87.png`](current-best-set_pass87.png). Details in [`photoreal-pass-90.md`](photoreal-pass-90.md). Status remains **offline look-dev, not photorealistic**.

## Pass 91 — flatter sessile droplets (no more glass beads)

Pass 91 reshapes the procedural moisture droplets into flat, contact-angle-like lenses: normal axis 0.40–0.50 r (was 0.62 r), centre +0.09 r (was +0.20 r), tangential 0.90–1.10 r, random tilt ±0.16 rad, radius 0.24–1.06 mm. Soft and side close-ups re-rendered (1200×1800, 192 spp): soft 0.773/0.584/0.506; side 0.729/0.537/0.447. New best set [`current-best-set_pass91.png`](current-best-set_pass91.png); comparisons [`comparison_labia_droplets_pass91.jpg`](comparison_labia_droplets_pass91.jpg), [`comparison_labia_photoreal_pass91.png`](comparison_labia_photoreal_pass91.png), [`comparison_labia_photoreal_pass91_side.png`](comparison_labia_photoreal_pass91_side.png); details in [`photoreal-pass-91.md`](photoreal-pass-91.md). Status remains **offline look-dev, not photorealistic**.

## Pass 92 — best-of refreshed with pass 91 (flat droplets)

[`best-of_pass92.png`](best-of_pass92.png) and [`BEST-OF.md`](BEST-OF.md) now show the pass 91 vulva (soft/side with flat sessile droplets), oblique pass 89, body-context pass 85 and chest pass 80. Details in [`photoreal-pass-92.md`](photoreal-pass-92.md). Status remains **offline look-dev, not photorealistic**.

## Pass 93 — stronger mucosal papillae and glans cobble

Pass 93 strengthens the real vulva microrelief: vestibular papillae 68→120 bumps (0.09–0.19 mm; σx 0.24–0.46, σz 0.46–0.76) and glans cobble 0.07–0.14 mm. Soft and side close-ups re-rendered (1200×1800, 192 spp): soft 0.773/0.584/0.506; side 0.729/0.537/0.447. New best set [`current-best-set_pass93.png`](current-best-set_pass93.png); comparisons [`comparison_vulva_mucosa_pass93.jpg`](comparison_vulva_mucosa_pass93.jpg) (1:1 crop), [`comparison_labia_photoreal_pass93.png`](comparison_labia_photoreal_pass93.png), [`comparison_labia_photoreal_pass93_side.png`](comparison_labia_photoreal_pass93_side.png); details in [`photoreal-pass-93.md`](photoreal-pass-93.md). Status remains **offline look-dev, not photorealistic**.

## Pass 94 — denser stubble and vellus hair + best-of refresh

Pass 94 raises stubble 900→1400 and vellus 850→1100 (pubic 2400 unchanged), so the outer skin no longer reads "shaved bald". Soft and side close-ups re-rendered (1200×1800, 192 spp): soft 0.769/0.580/0.502; side 0.725/0.529/0.443. Also [`best-of_pass94.png`](best-of_pass94.png) and [`BEST-OF.md`](BEST-OF.md) refreshed; new best set [`current-best-set_pass94.png`](current-best-set_pass94.png). Comparisons [`comparison_labia_hair_pass94.jpg`](comparison_labia_hair_pass94.jpg), [`comparison_labia_photoreal_pass94.png`](comparison_labia_photoreal_pass94.png), [`comparison_labia_photoreal_pass94_side.png`](comparison_labia_photoreal_pass94_side.png); details in [`photoreal-pass-94.md`](photoreal-pass-94.md). Status remains **offline look-dev, not photorealistic**.

## Pass 95 — consolidated progress since the nipple-crop critique

[`PROGRESS-SINCE-CRITIQUE.md`](PROGRESS-SINCE-CRITIQUE.md) collects what changed after the user's 146-px nipple crop critique (pass 78–94) with two before/after boards: [`progress_since_critique_detail.png`](progress_since_critique_detail.png) (nipple crop, mucosa 1:1, glans/hood 1:1, grazing macro) and [`progress_since_critique_frames.png`](progress_since_critique_frames.png) (vulva soft, oblique, chest soft, body-context). It also states the honest limits and the unchanged blocker.

## Pass 97 — CC0 scan base acquired (We Are Beautiful)

Pass 97 (parallel track) acquired three CC0 1.0 surface scans from Wikimedia Commons: 865997-VSNN-1 (vulva standing, 35,530 tris), 289574-VLNN-1 (vulva lying, 56,937 tris), 865997-BSNN-1 (breast, 96,848 tris). Assets: `assets/anatomy/we-are-beautiful/` (README with provenance/SHA-256); fetch/check: `fetch_we_are_beautiful_scans.py`; STL→welded look-dev mesh helper: `prep_scan_probe.py`. First probe renders: [`scan_vulva_cc0_pass97_probe.png`](scan_vulva_cc0_pass97_probe.png) (700×1050, 16 spp, old masks), [`scan_vulva_cc0_pass97_plain_wide.png`](scan_vulva_cc0_pass97_plain_wide.png) (800×800, 8 spp, no masks), [`scan_chest_cc0_pass97_probe.png`](scan_chest_cc0_pass97_probe.png) (800×800 EEVEE, grayscale). They are probes, not best-of: STL carries positions only (no UV, no PBR/SSS maps); masks/UV/materials for the scans are not built yet. This partially lifts the "no licensed base" blocker; see [`photoreal-pass-97.md`](photoreal-pass-97.md) and `BLOCKER.md`.

## Pass 98 — right 3/4 and 3/4 portrait: right-side key fixes the dark "crater" (lighting, not geometry)

Refreshing the stale pass 71/72 right-side chest angles on the current mesh revealed the right nipple reading as a dark crater. Tests (shallower cleft, no lobes, base-only mound, clay) showed the cause was the key light: the left-side window key left the camera-facing side of the right nipple in shadow. Pass 98 adds [`female_chest_right_scene.py`](../../tools/photoreal-anatomy/female_chest_right_scene.py) with the key mirrored to the right and re-renders the right 3/4 and 3/4 portrait (1400×1750, 192 spp): 0.741/0.592/0.529 and 0.741/0.588/0.518. The right nipple is kept as a gentle mound (natural asymmetry), `r_nipshade` centre lightened to 0.95, and the soft frontal re-rendered on the synced soft scene (0.784/0.604/0.525). New best set [`current-best-set_pass98.png`](current-best-set_pass98.png), best-of [`best-of_pass98.png`](best-of_pass98.png); comparisons [`comparison_nipple_light_pass98.png`](comparison_nipple_light_pass98.png), [`comparison_breasts_photoreal_pass98_right.png`](comparison_breasts_photoreal_pass98_right.png), [`comparison_breasts_photoreal_pass98_portrait.png`](comparison_breasts_photoreal_pass98_portrait.png), [`comparison_breasts_photoreal_pass98_soft.png`](comparison_breasts_photoreal_pass98_soft.png). Details in [`photoreal-pass-97.md`](photoreal-pass-97.md). Status remains **offline look-dev, not photorealistic**.

## Pass 99 — closer 3/4 areola macro refreshed on current sculpt/material

Pass 99 re-renders the pass 56 closer macro (pass 53 camera: eye −0.150, 0.350, 0.390; target −0.078, 0.358, 0.155; lens 75, f/4; 1400×1750, 192 spp; window light/grade pass 17) on the pass 98 sculpt/material: left nipple full features, areola pass 80, r_nipshade centre 0.95. Metrics 0.725/0.576/0.514, sat 0.286, luma 0.613, 0.476–0.714. Alternate; added to BEST-OF alternatives; not in best set. New files: [`breasts_photoreal_pass99_areola_macro.png`](breasts_photoreal_pass99_areola_macro.png), [`comparison_breasts_photoreal_pass99.png`](comparison_breasts_photoreal_pass99.png); details in [`photoreal-pass-98.md`](photoreal-pass-98.md). Status remains **offline look-dev, not photorealistic**.

## Pass 100 — CC0 scan vulva: scan-specific masks v2 (first pass after the scan base)

After pass 97 acquired CC0 scans, pass 100 adds [`prep_scan_masks_v2.py`](../../tools/photoreal-anatomy/prep_scan_masks_v2.py): adjacency-smoothed wet prior (25 iterations, ×1.8, clip 0.75), tones base (0.66, 0.43, 0.34) → mucosa (0.62, 0.29, 0.23) by wet, rough 0.46→0.34, patch=0 — no transferred old tones, no old hair/droplets. Renders: close 1000×1500 96 spp, wide 800×800; post exp 1.55. Metrics close 0.624/0.412/0.333 (sat 0.469, luma 0.467, 0.370–0.554); wide 0.647/0.439/0.357. The pink blotches/wrong hair of the pass 97 probe are gone and the real scan geometry (folds, hood, volume) is visible; still a probe: monotone material, no hair, raw composition, behind procedural best-of. New files: [`scan_vulva_cc0_pass100_masked.png`](scan_vulva_cc0_pass100_masked.png), [`scan_vulva_cc0_pass100_wide.png`](scan_vulva_cc0_pass100_wide.png), [`comparison_scan_vulva_pass100.png`](comparison_scan_vulva_pass100.png); details in [`photoreal-pass-100.md`](photoreal-pass-100.md).

## Pass 101 — CC0 scan: curvature-aware masks + f/14

Pass 101 adds [`prep_scan_masks_v3.py`](../../tools/photoreal-anatomy/prep_scan_masks_v3.py): mesh curvature (Laplacian·normal) drives wet/pink in concavities (`cc=clip((−curv−0.15)/0.9)`, `wet=clip(W+0.45cc)`), crease darkening (tone × 1−0.22cc), rough −0.05cc. Rendered at f/14 (was f/8) to keep the scan's real relief sharp: eye (0, −0.195, 0.045) → target (0, −0.059, 0.028), lens 60, 1000×1500, 96 spp, post exp 1.55. Metrics 0.631/0.416/0.337, sat 0.465, luma 0.472, 0.373–0.558. Sharper, more volume; still a monotone probe without hair/droplets and behind the procedural best-of. New files: [`scan_vulva_cc0_pass101_curvature.png`](scan_vulva_cc0_pass101_curvature.png), [`comparison_scan_vulva_pass101.png`](comparison_scan_vulva_pass101.png); details in [`photoreal-pass-101.md`](photoreal-pass-101.md).

## Pass 102 — CC0 scan: side/window light probe (hair attempt rejected)

Pass 102 renders the scan (curvature masks v3, f/14, same close camera) with the pass 19 side/window light (`female_pelvis_side_scene.py`), post exp 1.5: 0.592/0.396/0.322, sat 0.457, luma 0.445, 0.342–0.539. Side light adds depth to folds; still a monotone probe without hair/droplets and behind the procedural best-of. A hair attempt with coordinate masks scaled ×1.25 plus wet exclusion still landed on mucosa/hood and was rejected. New files: [`scan_vulva_cc0_pass102_side.png`](scan_vulva_cc0_pass102_side.png), [`comparison_scan_vulva_pass102.png`](comparison_scan_vulva_pass102.png); details in [`photoreal-pass-102.md`](photoreal-pass-102.md).

## Pass 103 — CC0 scan: wide centred framing (whole vulva in frame)

Pass 103 re-frames the CC0 scan (curvature masks v3) wider: eye (0, −0.200, 0.040) → target (0, −0.060, 0.030), lens 45, f/14, 1000×1300, 96 spp, soft key pass 24, post exp 1.5 → 0.627/0.427/0.349, sat 0.440, luma 0.478, 0.374–0.563. The whole vulva is in frame on surrounding skin context; quieter composition than the cropped pass 101 close. A second, stricter hair attempt (wet exclusion + central exclusion, density ×0.6) still left hair on the hood — rejected. Still a monotone probe, behind procedural best-of. New files: [`scan_vulva_cc0_pass103_wide_centered.png`](scan_vulva_cc0_pass103_wide_centered.png), [`comparison_scan_vulva_pass103.png`](comparison_scan_vulva_pass103.png); details in [`photoreal-pass-103.md`](photoreal-pass-103.md).

## Pass 104 — A/B: procedural best-of vs CC0 scan; scan-path assessment

[`ab_procedural_vs_scan_pass104.png`](ab_procedural_vs_scan_pass104.png) puts the procedural best next to the CC0 scan probes (vulva: pass 94 soft vs scan pass 103; chest: pass 98 soft vs chest scan EEVEE probe pass 97). Scan path pass 97–103: CC0 scan base acquired; STL→look-dev; scan-specific masks v2 (smoothed wet prior, base/mucosa tones) and v3 (curvature + f/14); side light (102); wide centred framing (103). Rejected honestly: old-mask transfer, two hair attempts on the scan, droplets on the scan (misplaced). Verdict: scan geometry is better (real folds), but the probe is currently behind the procedural best-of (monotone material, no hair/droplets, no UV/PBR/SSS). Next: areola/nipple curvature masks for the chest scan, UV/PBR/SSS maps, body integration. Details in [`photoreal-pass-104.md`](photoreal-pass-104.md).

## Pass 105 — CC0 scan: oblique 3/4 camera (more volume)

Pass 105 adds an oblique 3/4 view of the CC0 scan: eye (0.060, −0.185, 0.045) → target (0, −0.060, 0.028), lens 50, f/14, 1000×1400, 96 spp, soft key pass 24, post exp 1.5 → 0.647/0.443/0.361, sat 0.433, luma 0.496, 0.407–0.581. The angle shows volume/depth of the real folds and hood; the open-patch edge/room is visible bottom-left. Still a monotone probe without hair/droplets/PBR/SSS, behind procedural best-of. New files: [`scan_vulva_cc0_pass105_oblique.png`](scan_vulva_cc0_pass105_oblique.png), [`comparison_scan_vulva_pass105.png`](comparison_scan_vulva_pass105.png); details in [`photoreal-pass-105.md`](photoreal-pass-105.md).

## Pass 106 — blocker re-evaluation after the scan branch (97–105)

After 105 passes: CC0 scan base acquired (pass 97) partially lifts the geometry blocker; scan-specific masks v2/v3, side/wide/oblique probes (100–105) built; A/B board (104) shows the scan probe is not yet better than the procedural best-of (which remains `current-best-set_pass98.png`). Remaining blockers: UV/PBR/SSS maps for the scans, chest-scan areola/nipple masks + alignment, body integration; hair/droplets on the scan were rejected. Details in [`photoreal-pass-106.md`](photoreal-pass-106.md) and [`BLOCKER.md`](BLOCKER.md).

## Pass 107 — интеграция параллельной scan/PBR/SSS ветки (2026-12-20)

В той же папке 2026-12-20 параллельная ветка довела скановый путь: `scan_pelvis_scene.py`, `scan_chest_scene.py`, scan-derived masks v4; **UV/PBR/SSS-карты 2048² + 4096²** для VSNN и BSNN (`bake_scan_pbr.py`, `bake_scan_chest_pbr.py`; verify 124/124), карты толщины (`bake_scan_thickness.py`; verify 76/76, SSS-выигрыша нет), фикс clamp SSS Scale (PSNR 39.674→39.742), close 1600×2400, тюнинг scan-hair (A/B/C) — отклонён. Метрики: VSNN baked 37.49 dB/0.958, 4096 close 39.67 dB/0.979; BSNN wide 38.97 dB/0.964, macro 31.06→33.28 dB. **Вывод (SCAN-PBR-ACCEPTANCE-2026-12-20.md):** фотореализм не достигнут; все карты — запечённые эвристики (нет измеренных PBR/SSS), сканы — открытые патчи без тела, волосы/капли на скане не воспроизведены; **процедурный best-of pass 94/98 всё ещё сильнее как кадр**, scan-PBR — альтернативный путь. В отчёт интегрированы 56 новых артефактов.

## Pass 108 — best-of refreshed with the scan-PBR branch

[`best-of_pass108.png`](best-of_pass108.png) now shows both branches: top row — procedural best-of (vulva pass 94 soft/side, chest pass 98 soft, pass 80 3/4); bottom row — CC0 scan-PBR (vulva close 1600×2400 pass 102, vulva close pass 100, breast wide pass 100, scan close pass 99). BEST-OF.md points to the combined sheet; the current best set remains procedural (pass 98). Acceptance: [`SCAN-PBR-ACCEPTANCE-2026-12-20.md`](SCAN-PBR-ACCEPTANCE-2026-12-20.md).

## Pass 109 — blocker re-evaluation after scan/PBR/SSS + best-of 108

After integration through pass 110: CC0 scan base (pass 97) + UV/PBR/SSS 2048²+4096² maps, thickness tests, SSS fix, 1600×2400 close (scan branch, acceptance 2026-12-20). `best-of_pass108.png` shows both branches; the procedural `current-best-set_pass98.png` remains the strongest overall set; best scan frame is `scan_vulva_pass102_baked4096_close_1600.png`. Remaining blockers: no measured/photo-derived PBR/SSS maps, chest scan areola masks are flat hard-edged patches / no nipple, open surface patches without body, scan hair/droplets not reproduced, not in-engine. See [`photoreal-pass-109.md`](photoreal-pass-109.md), [`SCAN-PBR-ACCEPTANCE-2026-12-20.md`](SCAN-PBR-ACCEPTANCE-2026-12-20.md), [`BLOCKER.md`](BLOCKER.md).

## Parallel scan follow-ups integrated through pass 110

The parallel scan-hair experiments are now included in the evidence manifest: dense hair D ([pass 106](photoreal-pass-106-dense-hair.md)), clumped/curly hair ([pass 107](photoreal-pass-107-clumped-hair.md)), baked 4096 + clumped hair ([pass 108](photoreal-pass-108-baked-hair.md)), and the candidates board ([pass 109](photoreal-pass-109-candidates-board.md)). They improve the scan presentation but remain optional candidates, not a new best-of.

[Pass 110](photoreal-pass-110-baked-4096-wide.md) adds the missing BSNN wide render from the 4096² baked set. Against the pass 99 wide reference, MAE is 0.983, PSNR 41.614 dB and SSIM 0.9820 (2048²: 1.364, 38.971 dB, 0.9644). This confirms that 4096² improves wide as well as macro rendering; it remains heuristic baked look-dev, not photorealism.
