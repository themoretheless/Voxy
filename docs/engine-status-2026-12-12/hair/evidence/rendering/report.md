# Hair BSDF old-vs-new Metal evidence

Adapter: `AdapterInfo { name: "Apple M4 Max", vendor: 0, device: 0, device_type: IntegratedGpu, device_pci_bus_id: "", driver: "", driver_info: "", backend: Metal, subgroup_min_size: 4, subgroup_max_size: 64, transient_saves_memory: Some(true), limit_bucket: None }` · resolution 1920x1080 · MSAA 4 · full-density character groom.

Each row compares the legacy pre-BSDF material against the shared physically based hair BSDF (`hair_bsdf.wgsl`) on the same mesh, camera, body shader and key light. `base` uses the geometric arc tangent; `tangent` uses the explicit solved material director. The legacy baseline shaders hardcode output alpha `1.0` (opaque), so they ignore vertex `color.a` AO and the opaque pipeline's alpha blending never changes old RGB; the round-29 pre-fix run's old PNGs were alpha-blended by AO and were regenerated. For non-default materials the BSDF constants are injected by `hair_material_shader` / `hair_material_tangent_shader` from the active `HairSurfaceMaterial` (see `docs/hair.md`).

Luminance is Rec.709 on sRGB-encoded pixels (0..1), measured on visible hair pixels: pixels where the full render differs from a body-only pass with the same body shader, camera and clear colour, so hair hidden behind the head is excluded. `PSNR` is computed over all RGB pixels of the frame. `changed` is the fraction of visible-hair pixels whose max channel differs by more than 8/255.

Saved images: `old_base`/`new_base` for every view and config, plus both tangent variants for the canonical front view. Tangent metrics are computed for every view and config regardless of which images are saved; `--save-all` writes every pass. Material-control A/B images are saved as `<material-label>/<view>_new_base.png`.

Provenance (git base + dirty hash, binary/source/input SHA-256, command, output manifest) is written to `provenance.json` next to this report.

## canonical

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `defaults`; material roughness=0.35, cuticle=0.50, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2184 | 0.2208 | 1.01x | 0.4875 | 0.5139 | 0.6118 | 0.6194 | 0.000% / 0.000% | 35.24 | 0.0528 | 63.8% |
| front | tangent | 0.1904 | 0.2196 | 1.15x | 0.4864 | 0.5214 | 0.6109 | 0.6124 | 0.000% / 0.000% | 36.99 | 0.0346 | 36.3% |
| side | base | 0.1999 | 0.2291 | 1.15x | 0.4113 | 0.4908 | 0.6376 | 0.6625 | 0.000% / 0.000% | 32.86 | 0.0627 | 69.6% |
| side | tangent | 0.1640 | 0.2205 | 1.34x | 0.4096 | 0.4996 | 0.6432 | 0.6589 | 0.000% / 0.000% | 33.02 | 0.0579 | 60.1% |
| back | base | 0.1672 | 0.2063 | 1.23x | 0.3046 | 0.4476 | 0.6063 | 0.6316 | 0.000% / 0.000% | 29.21 | 0.0476 | 41.6% |
| back | tangent | 0.1529 | 0.1949 | 1.27x | 0.3068 | 0.4402 | 0.6035 | 0.6514 | 0.000% / 0.000% | 30.03 | 0.0435 | 37.9% |

## bob

Framing: camera distance 0.636 m, hair bounds `y 0.537..0.845 m` (`x -0.133..0.126`, `z -0.099..0.180`), 2373840 hair vertices / 2570232 mesh vertices; parameters `assets/characters/hair-presets/bob.json`; material roughness=0.30, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2387 | 0.2180 | 0.91x | 0.5112 | 0.5469 | 0.6373 | 0.6597 | 0.000% / 0.000% | 31.92 | 0.0496 | 60.3% |
| front | tangent | 0.2144 | 0.2241 | 1.05x | 0.5026 | 0.5559 | 0.6370 | 0.6605 | 0.000% / 0.000% | 34.83 | 0.0260 | 24.2% |
| side | base | 0.2183 | 0.2312 | 1.06x | 0.4132 | 0.5675 | 0.6088 | 0.7019 | 0.000% / 0.000% | 24.97 | 0.0845 | 73.6% |
| side | tangent | 0.1713 | 0.2282 | 1.33x | 0.4043 | 0.5757 | 0.5973 | 0.7120 | 0.000% / 0.000% | 25.59 | 0.0564 | 26.6% |
| back | base | 0.1747 | 0.2116 | 1.21x | 0.3161 | 0.5021 | 0.5466 | 0.7439 | 0.000% / 0.000% | 26.72 | 0.0493 | 38.6% |
| back | tangent | 0.1603 | 0.1968 | 1.23x | 0.3144 | 0.4967 | 0.5477 | 0.7436 | 0.000% / 0.000% | 27.70 | 0.0414 | 28.1% |

## curly

Framing: camera distance 0.718 m, hair bounds `y 0.511..0.864 m` (`x -0.144..0.146`, `z -0.121..0.197`), 2479680 hair vertices / 2676072 mesh vertices; parameters `assets/characters/hair-presets/curly.json`; material roughness=0.42, cuticle=0.45, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2501 | 0.2820 | 1.13x | 0.5401 | 0.5502 | 0.6585 | 0.6585 | 0.000% / 0.000% | 28.61 | 0.0607 | 68.3% |
| front | tangent | 0.2455 | 0.2858 | 1.16x | 0.5373 | 0.5525 | 0.6585 | 0.6585 | 0.000% / 0.000% | 31.16 | 0.0435 | 51.2% |
| side | base | 0.2430 | 0.3365 | 1.38x | 0.4437 | 0.5061 | 0.6093 | 0.6381 | 0.000% / 0.000% | 24.76 | 0.0960 | 86.2% |
| side | tangent | 0.2255 | 0.3393 | 1.50x | 0.4409 | 0.5186 | 0.6093 | 0.6381 | 0.000% / 0.000% | 23.75 | 0.1089 | 83.4% |
| back | base | 0.1978 | 0.2620 | 1.32x | 0.3227 | 0.4528 | 0.5836 | 0.6363 | 0.000% / 0.000% | 26.60 | 0.0675 | 67.0% |
| back | tangent | 0.1855 | 0.2376 | 1.28x | 0.3250 | 0.4489 | 0.5836 | 0.6200 | 0.000% / 0.000% | 27.96 | 0.0553 | 58.3% |

## copper-red

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `assets/characters/hair-presets/copper-red.json`; material roughness=0.30, cuticle=0.60, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2762 | 0.2710 | 0.98x | 0.5025 | 0.5678 | 0.6179 | 0.6673 | 0.000% / 0.000% | 34.97 | 0.0548 | 74.3% |
| front | tangent | 0.2513 | 0.2692 | 1.07x | 0.4986 | 0.5785 | 0.6134 | 0.6712 | 0.000% / 0.000% | 36.89 | 0.0329 | 36.7% |
| side | base | 0.2597 | 0.2797 | 1.08x | 0.4269 | 0.5608 | 0.6418 | 0.6875 | 0.000% / 0.000% | 32.32 | 0.0689 | 89.5% |
| side | tangent | 0.2240 | 0.2695 | 1.20x | 0.4227 | 0.5717 | 0.6505 | 0.6793 | 0.000% / 0.000% | 32.96 | 0.0518 | 54.0% |
| back | base | 0.2339 | 0.2590 | 1.11x | 0.3253 | 0.5308 | 0.6132 | 0.7220 | 0.000% / 0.000% | 28.65 | 0.0534 | 82.6% |
| back | tangent | 0.2159 | 0.2455 | 1.14x | 0.3216 | 0.5284 | 0.6096 | 0.7528 | 0.000% / 0.000% | 29.99 | 0.0401 | 41.9% |

## jet-black

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `assets/characters/hair-presets/jet-black.json`; material roughness=0.24, cuticle=0.68, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.1995 | 0.1859 | 0.93x | 0.4841 | 0.5650 | 0.6109 | 0.6677 | 0.000% / 0.000% | 33.31 | 0.0647 | 65.4% |
| front | tangent | 0.1696 | 0.1811 | 1.07x | 0.4822 | 0.5814 | 0.6109 | 0.6674 | 0.000% / 0.000% | 35.39 | 0.0347 | 26.5% |
| side | base | 0.1802 | 0.1947 | 1.08x | 0.4071 | 0.5404 | 0.6340 | 0.7506 | 0.000% / 0.000% | 31.44 | 0.0731 | 72.2% |
| side | tangent | 0.1432 | 0.1841 | 1.29x | 0.4060 | 0.5710 | 0.6424 | 0.7276 | 0.000% / 0.000% | 32.13 | 0.0483 | 31.9% |
| back | base | 0.1434 | 0.1752 | 1.22x | 0.2961 | 0.4943 | 0.6063 | 0.7865 | 0.000% / 0.000% | 28.07 | 0.0490 | 36.7% |
| back | tangent | 0.1304 | 0.1587 | 1.22x | 0.3021 | 0.4822 | 0.6026 | 0.7971 | 0.000% / 0.000% | 29.58 | 0.0347 | 20.7% |

## platinum-blonde

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `assets/characters/hair-presets/platinum-blonde.json`; material roughness=0.24, cuticle=0.70, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.5103 | 0.4732 | 0.93x | 0.6018 | 0.7058 | 0.6611 | 0.7881 | 0.000% / 0.000% | 36.09 | 0.0546 | 79.1% |
| front | tangent | 0.4896 | 0.4718 | 0.96x | 0.6062 | 0.7262 | 0.6505 | 0.7909 | 0.000% / 0.000% | 38.38 | 0.0355 | 46.2% |
| side | base | 0.4968 | 0.4734 | 0.95x | 0.5703 | 0.7200 | 0.6785 | 0.8439 | 0.000% / 0.000% | 33.06 | 0.0717 | 87.4% |
| side | tangent | 0.4541 | 0.4653 | 1.02x | 0.5589 | 0.7330 | 0.6855 | 0.8778 | 0.000% / 0.000% | 34.87 | 0.0414 | 39.7% |
| back | base | 0.4885 | 0.4619 | 0.95x | 0.5463 | 0.7127 | 0.6415 | 0.9003 | 0.000% / 0.000% | 29.39 | 0.0642 | 90.7% |
| back | tangent | 0.4549 | 0.4509 | 0.99x | 0.5183 | 0.7019 | 0.6379 | 0.9000 | 0.000% / 0.000% | 32.05 | 0.0366 | 48.3% |

## fishtail-braid

Framing: camera distance 0.906 m, hair bounds `y 0.390..0.848 m` (`x -0.121..0.125`, `z -0.135..0.157`), 2126880 hair vertices / 2323272 mesh vertices; parameters `assets/characters/hair-presets/fishtail-braid.json`; material roughness=0.35, cuticle=0.50, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2163 | 0.1902 | 0.88x | 0.5026 | 0.4986 | 0.6154 | 0.6210 | 0.000% / 0.000% | 40.70 | 0.0411 | 68.7% |
| front | tangent | 0.2096 | 0.1948 | 0.93x | 0.5040 | 0.5026 | 0.6300 | 0.6370 | 0.000% / 0.000% | 43.77 | 0.0283 | 57.7% |
| side | base | 0.2145 | 0.2310 | 1.08x | 0.3488 | 0.4416 | 0.6042 | 0.6185 | 0.000% / 0.000% | 35.38 | 0.0453 | 60.0% |
| side | tangent | 0.1879 | 0.2100 | 1.12x | 0.3352 | 0.4281 | 0.6115 | 0.6221 | 0.000% / 0.000% | 37.44 | 0.0313 | 32.4% |
| back | base | 0.2022 | 0.3613 | 1.79x | 0.3281 | 0.5464 | 0.4547 | 0.6758 | 0.000% / 0.000% | 25.27 | 0.1524 | 88.2% |
| back | tangent | 0.2028 | 0.3497 | 1.72x | 0.3419 | 0.5612 | 0.4511 | 0.7170 | 0.000% / 0.000% | 25.63 | 0.1406 | 82.7% |

## brown-to-blonde-ombre

Framing: camera distance 0.950 m, hair bounds `y 0.175..0.840 m` (`x -0.138..0.137`, `z -0.111..0.192`), 2152080 hair vertices / 2348472 mesh vertices; parameters `assets/characters/hair-presets/brown-to-blonde-ombre.json`; material roughness=0.22, cuticle=0.65, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.3374 | 0.3119 | 0.92x | 0.5762 | 0.6242 | 0.7445 | 0.7563 | 0.000% / 0.000% | 29.24 | 0.0705 | 85.5% |
| front | tangent | 0.2954 | 0.3011 | 1.02x | 0.5712 | 0.6620 | 0.7437 | 0.7476 | 0.000% / 0.000% | 33.18 | 0.0282 | 26.3% |
| side | base | 0.2659 | 0.2815 | 1.06x | 0.4706 | 0.6661 | 0.6253 | 0.8163 | 0.000% / 0.000% | 28.72 | 0.0656 | 76.3% |
| side | tangent | 0.2334 | 0.2667 | 1.14x | 0.4650 | 0.6673 | 0.6222 | 0.8124 | 0.000% / 0.000% | 29.96 | 0.0405 | 29.7% |
| back | base | 0.2679 | 0.2681 | 1.00x | 0.3828 | 0.4925 | 0.5953 | 0.7685 | 0.000% / 0.000% | 30.75 | 0.0376 | 62.7% |
| back | tangent | 0.2513 | 0.2537 | 1.01x | 0.3722 | 0.4447 | 0.5909 | 0.7915 | 0.000% / 0.000% | 33.84 | 0.0220 | 25.9% |

## Material control A/B

Each pair renders the same canonical-groom geometry with the composed hair material; only roughness, cuticle or AO strength changes. `old` is the legacy shader, which hardcodes opaque alpha `1.0` and ignores both `HairSurfaceMaterial` and vertex AO, so old low-vs-high (or on-vs-off) frames match in mean (mean abs diff `0.0000`, 0% of pixels changed by >8/255, PSNR >= 92 dB) apart from at most a few pixels of legacy run-to-run nondeterminism (up to ~13/255; the legacy tangent comes from screen-space derivatives; see Scope and limits; old-state PSNR >= 88 dB). `new` uses `hair_material_shader_with_params` / `hair_material_shader` with the material constants injected into `hair_bsdf.wgsl`. `roughness` scales longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation (R gain × `clamp(0.105/long, 0.08, 2.2)`, TT/TRT gain × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`) plus an extra softening attenuation `(r/0.35)^-0.55` for `r > default`, so pixel-mean luminance stays bounded while highlights sharpen at low r and broaden at high r; `cuticle` scales tilt, R/TRT gains, glint strength and cuticle absorption path; `ao` compares `HAIR_AO_STRENGTH = 1` (vertex `color.a` exposure) with `0`. Luminance/PSNR definitions match the main table.

| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| roughness | front | identical | 0.192 | 0.236 | +0.044 | 33.47 | 0.0750 | 83.3% | 33.4 dB | 39.5 dB |
| roughness | side | identical | 0.193 | 0.231 | +0.038 | 33.28 | 0.0707 | 86.5% | 32.3 dB | 36.7 dB |
| cuticle | front | 100.39 dB | 0.204 | 0.245 | +0.041 | 36.61 | 0.0439 | 58.5% | 36.2 dB | 34.0 dB |
| cuticle | side | identical | 0.211 | 0.255 | +0.044 | 35.45 | 0.0450 | 59.2% | 35.1 dB | 30.9 dB |
| ao | front | 99.26 dB | 0.221 | 0.237 | +0.016 | 46.07 | 0.0155 | 12.1% | 35.2 dB | 34.5 dB |

Saved images: `material-*/<view>_new_base.png` for each A/B state; old-baseline A/B frames are computed in memory (identical across states) and not saved to keep the evidence size down.

## Scope and limits

- The render is a real Metal offscreen draw of the actual full-density groom (60 render followers per guide) at 1920x1080; it is not a strand ray tracer.
- The BSDF is a Marschner/d'Eon/Zinke-inspired single-scattering plus dual-scattering approximation. Roughness/cuticle mapping, cuticle tilt, eccentricity and per-fibre pigment variation are stylised parameters, not measured BCSDF calibration.
- `roughness` maps to longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation: R gain × `clamp(0.105/long, 0.08, 2.2)` (its azimuthal `|c|` shape is roughness-independent), TT/TRT gains × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`; for `r > default` both are multiplied by `(r/0.35)^-0.55`, a deliberate softening attenuation because a broad unit-peak sheen covers more pixels (without it r=0.80 rendered ~40% brighter in mean pixel luminance). Integrated view-sphere energy is ~1.0x default at r=0.12..0.35 and ~0.69x at r=0.80 / ~0.65x at r=1.0; rendered pixel-mean luminance stays bounded (hair close-up: r=0.12 -11.4%, r=0.80 -7.2%, low-vs-high +4.8%), so high roughness does not act as an exposure boost. `cuticle` maps to tilt, R/TRT gains, glint strength and cuticle absorption path; default controls (0.35/0.50) reproduce round-28 constants. The A/B table shows the per-control response.
- Self-shadowing is approximated by vertex exposure/AO (`color.a`, emitted by the CPU append stream in `[0.15, 1.0]`) and dual-scattering optical depth; the resident GPU scatter path (`VOXY_RESIDENT_HAIR`/`--gpu-hair-render`) still emits `color.a = 1.0`, so AO is not applied there. There is no per-strand ray-traced shadow or deep multiple-scattering transport.
- Legacy baseline = the pre-BSDF two-lobe Karis-style shader kept in `hair_bsdf_evidence/legacy_*.wgsl`; it emits opaque alpha `1.0` (ignoring vertex AO) and the same mesh, camera, body shader, clear colour and key light are used for both. The round-28 old PNGs are the reference opaque baseline; round-29 pre-fix old PNGs (alpha-blended by AO) were discarded and regenerated.
- Legacy-baseline determinism: the legacy shader derives its tangent from screen-space derivatives (`dpdx`/`dpdy`) of position and arc, which is run-to-run nondeterministic at a few edge/overlap pixels on Metal; two identical canonical runs at 256x256 differed in 9 pixels (max 6/255), and old-vs-old A/B states differ only on a few pixels (mean abs diff 0.0000, 0% >8/255; PSNR >= 88 dB, max channel difference up to ~13/255 in this run). The new BSDF renders are byte-identical across runs (256x256 repeated run). Old-vs-round-28 old PNGs differ in 13,961 pixels / 30,986 channels (max 49/255), concentrated where AO<1 / strands overlap, while mean luminance matches round-28 to five decimals (0.21838); the pre-fix alpha-blended old PNGs differed in 100,561 pixels / 245,295 channels (max 100/255).
- Metrics are display-referred (sRGB RGBA8) on the fixed evidence scene; they establish the change and boundedness, not perceptual parity with a photograph.
