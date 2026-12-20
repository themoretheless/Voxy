# Prelit host material A/B evidence — task-188 (round 30)

Offscreen Metal checks for the prelit hair material response now wired into
`hair_constructor`/`FemaleScene::animation`, default `female_render` and
`female_render --film`. The prelit path draws the combined body+hair mesh with
`female_material.wgsl`; the Rust composer (`voxy_demos::female_prelit_shader` /
`female_prelit_shader_with_params`) injects the same `HairMaterial` constants as
the composed BSDF into a marked `MATERIAL CONSTANTS` block.

**Round-32 refresh (task-191/192):** recaptured on the frozen 46-preset tree.
The A/B presets pin `self_shadow_strength = 0` (and new hairline controls at
defaults) so the prelit material response is isolated and the round-30 identity
holds (`default` reproduces `226fcf36…`); with the task-191 default
`self_shadow_strength = 1` the per-fibre exposure/AO now also carries
directional self-shadow, which the prelit opaque-AO branch consumes through
`color.a`. That default self-shadow AO is evidenced in
`evidence/rendering/` (self-shadow A/B) and `evidence/gpu-resident/`. The
task-192 rim/back-light and sky-gradient constants are BSDF constants; the
prelit approximation does not use them (it remains opaque AO + analytic
roughness/cuticle sheen, not the full BSDF).

## Prelit formula (opaque, alpha = 1.0)

Inside the `uv.x == -7` hair branch of `female_material.wgsl`:

- Opaque AO: `prelit_ao = mix(0.35, 1, clamp(color.a, 0, 1))`; `HAIR_AO_STRENGTH < 1`
  replaces the alpha with `clamp(1 - strength*(1 - color.a), 0, 1)` (strength 0
  disables AO darkening).
- Base: `base_hair = texel.rgb * color.rgb`; cuticle strength shifts it
  slightly (`c_shift = HAIR_CUTICLE_TILT/-0.052 - 1`, warm for stronger,
  cool for weaker cuticle); default `c_shift = 0` multiplies by exactly 1.
- Analytic normal-based anisotropic sheen (cheap, no BSDF):
  `r_norm = HAIR_LONG_ROUGHNESS/0.105`, `c_norm = HAIR_CUTICLE_TILT/-0.052`,
  `r_shift = r_norm - 1`, `c_shift = c_norm - 1`,
  `sheen_weight = clamp(0.85*|r_shift| + 1.15*|c_shift|, 0, 1)`;
  `gloss = pow(max(dot(normalize(n + 0.42*c_shift*y), normalize(key + v)), 0), clamp(22*pow(r_norm, -1.35), 4, 90))`
  with key `(-0.4, 0.70 + 0.55*c_shift, 0.60)`; roughness gain `1 -> 1.40` for
  smoother fibres and `1 -> 0.22` for rougher fibres (broad sheen attenuated so
  the preview does not wash out); cuticle gain `1 -> 0.95` (strong) /
  `1 -> 0.62` (weak); per-arc modulation `0.86 + 0.14*cos(2*uv.y*2π + hash(color))`;
  `sheen_gain = 0.42 * sheen_weight * rough_gain * cuticle_gain * arc_mod`,
  `ao_sheen = 0.25 + 0.75*prelit_ao`; tinted warm/cool by cuticle.
- Final: `min(base*prelit_ao + sheen_tint*gloss*sheen_gain*ao_sheen, 0.94)` with
  alpha `1.0` (clamped linear 0.94 → sRGB < 250/255, so no clipped pixels).
- **Default material** (`roughness=0.35`, `cuticle=0.50`, `ao=1`) has
  `sheen_weight = 0`, `r_shift = c_shift = 0` and takes an early return:
  `base_hair * mix(0.35, 1, clamp(color.a, 0, 1))` — byte-identical to the
  pre-task-188 prelit expression. The composer also returns
  `female_material.wgsl` verbatim for the default `HairMaterial`.
- This is **not** the full fibre BSDF: no R/TRT lobes, dual scattering, glint
  or cuticle absorption. Full BSDF remains in `hair_render --hair-preset`,
  `female_render --secondary-motion` (no `--film`) / `--gpu-hair-render`,
  the gallery and `hair_bsdf_evidence`.

Wired hosts: `female_scene/gpu.rs` composes the prelit shader for the combined
mesh (`hair_constructor`/`FemaleScene::animation`, default `female_render`) and
`sync_hair_material` recompiles it when the derived `HairMaterial` changes;
`female_render.rs` composes for its default and `--film` prelit paths.
Dedicated/secondary/gpu-resident paths keep the composed BSDF/body shader.

## Captures

All PNGs are Metal offscreen, 576x768, `Rgba8Unorm`, release
`target/release/examples/female_render`, `--hair-preset presets/<name>.json`,
`--snapshot <path>`; `film/` adds `--film`, `face/` adds `--face`. Presets are
`copper-red.json` with `cuticle=0.5` and the roughness/AO shown in the file
names (`default` = r=0.35, c=0.50, ao=1; `r12` = r=0.12; `r80` = r=0.80;
`c10` = c=0.10; `c90` = c=0.90; `ao0` = ao_strength 0).

```sh
target/release/examples/female_render --snapshot default.png --hair-preset presets/default.json
target/release/examples/female_render --film --snapshot film-default.png --hair-preset presets/default.json
target/release/examples/female_render --face --snapshot face-default.png --hair-preset presets/default.json
# ... same for r12, r80, c10, c90, ao0
```

Default byte-identity: `default-identity/` captures the pre-change debug
`female_render` output (`pre-task188-capture.png`, copper-red r=0.30/c=0.60/ao=1
through the old flat prelit formula) and the new default-material capture
(`new-default-capture.png`, r=0.35/c=0.50/ao=1): both files SHA-256
`226fcf36977475d5…`, 0 differing channels. Round-32 release
`default/default.png` (self_shadow_strength=0 pinned) differs from the
pre-change capture on only 3 channels at 1/255 (`0908084f…` vs `226fcf36…`;
build-profile FP after task-191 regenerated the groom) — materially the same
image. The round-30 final rebuild was byte-identical; earlier intermediate
round-32 rebuilds differed by 8-9 channels at 1/255, resolved. Release
captures are used for all metrics.

## Metrics (`metrics.json`)

Mask = pixels whose max channel differs from the default capture by >3/255
(union over the four non-default states; all hair; body unchanged). Luma is
Rec.709 on sRGB 0..255; clipped = any channel ≥ 250/255. Default path
(576x768, mask 4,061 px; `--film` mask 4,062; `--face` closer view mask 73,446):

| state | default mean luma | Δ vs default | changed >3 | changed >8 | max diff | max channel | clipped |
|---|---|---|---|---|---|---|---|
| default (r0.35 c0.50 ao1) | 58.62 | 0% | 0 | 0 | 0 | 125 | 0 |
| r=0.12 | 61.46 | +4.9% | 850 | 663 | 110 | 163 | 0 |
| r=0.80 | 70.37 | +20.1% | 2,557 | 2,248 | 68 | 142 | 0 |
| c=0.10 | 62.67 | +6.9% | 2,478 | 1,206 | 83 | 144 | 0 |
| c=0.90 | 70.02 | +19.4% | 2,434 | 1,539 | 92 | 160 | 0 |
| ao=0 | 61.76 | +5.4% | 2,573 | 439 | 30 | 127 | 0 |

- `--film`: r12 +4.7% / r80 +20.1% / c10 +6.7% / c90 +19.4% / ao0 +5.4%,
  max diff 112, max channel 165, 0 clipped. Hair pixels unchanged between
  prelit default and `--film` default (film affects 123 body-only pixels).
- `--face` (closer, 73,446-px mask): r12 +3.8% (6,350 px >3, 5,233 >8), r80
  +15.3% (44,892 >3, 38,071 >8), c10 +4.0% (39,037 >3, 10,829 >8), c90 +11.8%
  (44,174 >3, 21,892 >8), ao0 +5.0% (45,898 >3, 6,525 >8); max diff 116, max
  channel 172, 0 clipped.
- Pair A/B deltas (default path): roughness low→high `+18.6%` (3,126 affected
  px, max diff 44), cuticle low→high `+11.3%` (4,214 px, max 39), AO on→off
  `+5.3%` (4,209 px, max 30); `--film` and `--face` pairs in `metrics.json`.
- Cuticle also shifts the warm/cool balance: mean R/B on the default mask
  `5.42` default; `c=0.90` `3.34` vs `c=0.10` `3.64` and `r=0.80` `2.88`
  (warm/cool tint plus neutral sheen); `--face` shows the same ordering.
- Trend: low roughness adds a tighter/brighter gloss (fewer pixels, larger
  per-pixel change), high roughness spreads a broad sheen but is attenuated
  (mean +20%, not the +70% of an unattenuated sheen); strong cuticle adds warm
  sheen/gloss, weak cuticle adds less sheen plus a cooler tint; AO off lifts
  occluded roots/under-layers. No pixel reaches the clipping threshold.

## Provenance

`provenance.json` (`voxy.hair.prelit-hosts.provenance.v1`) records generated
UTC, commands, git head + filtered status/diff (external anatomy/HDR WIP paths
filtered), the `female_render` release binary hash, preset JSON hashes,
relevant source hashes and every output file (PNG/metrics/README/presets) with
SHA-256. Staleness: re-hash sources/binary/outputs and compare.
