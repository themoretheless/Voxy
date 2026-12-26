# Host-path verification: F2 prelit AO and composed hair hosts (task-184)

Offscreen Metal checks for the round-29 verifier findings F2 (prelit AO
transparency; `hair_render` BSDF wiring; composed female_render path). Commands
were run on the frozen tree at 2026-12-16T23:15–23:19+04:00 from debug examples;
images and `metrics.json` are stored here, outside the `rendering/` provenance
directory.

## `prelit/` — `female_render` default (prelit) AO on vs off

Command (`ao-on` / `ao-off` presets are `assets/characters/hair-presets/copper-red.json`
with `ao_strength` set to `1.0` / `0.0`, same geometry, colour and material):

```sh
target/debug/examples/female_render --snapshot ao-on.png  --hair-preset /tmp/hair-184-ao1.json
target/debug/examples/female_render --snapshot ao-off.png --hair-preset /tmp/hair-184-ao0.json
```

The default `female_render` path (no `--secondary-motion`, no `--gpu-hair-render`)
uses the combined mesh with `female_material.wgsl`. Its hair branch is now
`rgb = texel.rgb * color.rgb * mix(0.35, 1.0, clamp(color.a, 0, 1))`, **alpha =
1.0**: AO is opaque darkening, not transparency (the opaque pipeline uses
`BlendState::ALPHA_BLENDING`). Result (576x768):

- 2,573 pixels change by >3/255 (846 by >6, 439 by >8; max channel diff 30);
  all >3/255 changes lie inside `x 238..349, y 54..222` (hair/head; all nonzero
  diffs inside `x 233..413, y 53..656`), with zero changes outside the
  head+strand region.
- **100% of changed pixels are darker with AO on**; mean luma over changed
  pixels `AO-on 57.83` vs `AO-off 61.96` (delta `-4.13`, `-6.7%`).
- The previously reported failure mode (AO alpha blending toward the clear
  colour, making roots lighter/translucent) is gone: the pre-fix branch
  returned `texel*in.color` (alpha = AO) through `BlendState::ALPHA_BLENDING`.

Limitations of this path (documented in `docs/hair.md` and the gallery
README): the prelit hair branch has **no BSDF**, so `roughness`/`cuticle` do not
affect it; `color.rgb` includes generator gradient/highlight/lowlight/
variation, while AO is the `0.35..1.0` opaque approximation above. The
composed BSDF paths are the hair gallery, `hair_bsdf_evidence`,
`hair_render` (below), and `female_render --secondary-motion` (without
`--film`) / `--gpu-hair-render`.

## `hair-render/` — `hair_render` dedicated composed BSDF, material A/B

`hair_render` now partitions the mesh (`full_model_worker::partition_hair`),
uploads shared partitions, draws body + hair separately and sets the composed
`hair_material_shader(&model.hair_surface_material())` on the hair geometry
(same pattern as `female_render`'s secondary path). Commands:

```sh
target/debug/examples/hair_render --hair-preset /tmp/hair-184-r35.json --output rest_and_sim_r35.png
target/debug/examples/hair_render --hair-preset /tmp/hair-184-r80.json --output rest_and_sim_r80.png
```

Presets are `copper-red.json` with `cuticle = 0.5` and `roughness = 0.12`,
`0.35` (default) and `0.80` (identical geometry/colour; only the composed
material constants differ). Each PNG is rest (left) | simulated one second
(right), 576x768 per frame, `Rgba8Unorm`.

- `hair_render --hair-preset` now shows the full BSDF and honours
  roughness/cuticle (previously prelit, no material effect): 51,599 pixels
  differ by >6/255 between r=0.12 and r=0.80 (max diff 107).
- Mean luma on the material-affected hair mask (0..255): `r=0.12 21.20`
  (`-11.4%` vs default), `r=0.35 23.94` (`0.0%`), `r=0.80 22.22` (`-7.2%`);
  low-vs-high `+4.8%` — pixel-mean luminance is bounded (no high-r exposure
  boost) while 85% of changed pixels are darker at low roughness (sharper,
  narrower highlight peaks) and high roughness spreads the sheen.

## `female-render-secondary/` — composed path material A/B

`female_render --secondary-motion --snapshot` uses dedicated hair geometry +
composed `hair_material_shader` (no `--film`), 576x768, same two presets:

```sh
target/debug/examples/female_render --snapshot r12.png --secondary-motion --hair-preset /tmp/hair-184-r12.json
target/debug/examples/female_render --snapshot r80.png --secondary-motion --hair-preset /tmp/hair-184-r80.json
```

3,888 pixels change by >6/255 (max diff 93); mean luma on the changed hair
mask `r=0.12 60.65` vs `r=0.80 69.65` (`+14.8%`), 85.5% darker at low roughness.
This confirms the composed secondary path honours roughness while prelit does
not. (Default/film `female_render` and `hair_constructor` take the prelit path
above.)

## `female_render --film` / default and `hair_constructor`

`female_render` default (and `--film`) use the prelit path above — opaque AO
approximation, no roughness/cuticle. `hair_constructor` (`FemaleScene::animation()`)
also takes the prelit combined-mesh path by default: opaque AO darkening from
`female_material.wgsl`, no roughness/cuticle or BSDF. The live constructor is
a fast preview; the offscreen gallery renders every preset through the composed
BSDF (`hair_material_shader` + tangent/geometric hair material), and
`hair_bsdf_evidence`/`hair_render`/`female_render --secondary-motion` expose the
composed material offscreen.
