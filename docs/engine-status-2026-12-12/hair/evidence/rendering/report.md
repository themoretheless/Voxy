# Hair BSDF old-vs-new Metal evidence

Adapter: `AdapterInfo { name: "Apple M4 Max", vendor: 0, device: 0, device_type: IntegratedGpu, device_pci_bus_id: "", driver: "", driver_info: "", backend: Metal, subgroup_min_size: 4, subgroup_max_size: 64, transient_saves_memory: Some(true), limit_bucket: None }` · resolution 1920x1080 · MSAA 4 · full-density character groom.

Each row compares the legacy pre-BSDF material against the shared physically based hair BSDF (`hair_bsdf.wgsl`) on the same mesh, camera, body shader and key light. `base` uses the geometric arc tangent; `tangent` uses the explicit solved material director. The legacy baseline shaders hardcode output alpha `1.0` (opaque), so they ignore vertex `color.a` AO and the opaque pipeline's alpha blending never changes old RGB; the round-29 pre-fix run's old PNGs were alpha-blended by AO and were regenerated. For non-default materials the BSDF constants are injected by `hair_material_shader` / `hair_material_tangent_shader` from the active `HairSurfaceMaterial` (see `docs/hair.md`).

Luminance is Rec.709 on sRGB-encoded pixels (0..1), measured on visible hair pixels: pixels where the full render differs from a body-only pass with the same body shader, camera and clear colour, so hair hidden behind the head is excluded. `PSNR` is computed over all RGB pixels of the frame. `changed` is the fraction of visible-hair pixels whose max channel differs by more than 8/255.

Saved images (trimmed to bound evidence size): `front_old_base`/`front_new_base` for every old-vs-new config; `side_new_base`/`back_new_base` for canonical; material-A/B `new_base` front states; lighting-A/B `new_base` for rim (front/side/back/closeup, both states) and sky (front, both states); self-shadow `new_base` front states; prelit front states. Tangent metrics are computed for every old-vs-new view but tangent images are only written with `--save-all`. Metrics are computed for every view/config/state regardless of which images are saved; `--save-all` writes every pass.

Provenance (git base + dirty hash, binary/source/input SHA-256, command, output manifest) is written to `provenance.json` next to this report.

## canonical

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `defaults`; material roughness=0.35, cuticle=0.50, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2184 | 0.2088 | 0.96x | 0.4875 | 0.4959 | 0.6118 | 0.6109 | 0.000% / 0.000% | 34.13 | 0.0672 | 84.2% |
| front | tangent | 0.1904 | 0.2078 | 1.09x | 0.4864 | 0.5015 | 0.6109 | 0.6109 | 0.000% / 0.000% | 36.87 | 0.0435 | 69.1% |
| side | base | 0.1999 | 0.1943 | 0.97x | 0.4113 | 0.4524 | 0.6376 | 0.6469 | 0.000% / 0.000% | 33.41 | 0.0656 | 85.3% |
| side | tangent | 0.1640 | 0.1893 | 1.15x | 0.4096 | 0.4612 | 0.6432 | 0.6469 | 0.000% / 0.000% | 34.70 | 0.0498 | 77.8% |
| back | base | 0.1672 | 0.1659 | 0.99x | 0.3046 | 0.3946 | 0.6063 | 0.6023 | 0.000% / 0.000% | 30.20 | 0.0538 | 92.0% |
| back | tangent | 0.1529 | 0.1582 | 1.03x | 0.3068 | 0.3926 | 0.6035 | 0.6080 | 0.000% / 0.000% | 31.05 | 0.0464 | 83.4% |

## bob-with-curtain-bangs

Framing: camera distance 0.684 m, hair bounds `y 0.516..0.851 m` (`x -0.142..0.123`, `z -0.101..0.173`), 2479680 hair vertices / 2676072 mesh vertices; parameters `assets/characters/hair-presets/bob-with-curtain-bangs.json`; material roughness=0.30, cuticle=0.58, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2558 | 0.2682 | 1.05x | 0.5202 | 0.5813 | 0.8829 | 0.8865 | 0.000% / 0.000% | 32.56 | 0.0559 | 74.8% |
| front | tangent | 0.2410 | 0.2693 | 1.12x | 0.5199 | 0.5878 | 0.8829 | 0.8865 | 0.000% / 0.000% | 33.52 | 0.0456 | 62.6% |
| side | base | 0.2333 | 0.2815 | 1.21x | 0.4090 | 0.5749 | 0.6163 | 0.6859 | 0.000% / 0.000% | 25.30 | 0.1101 | 88.0% |
| side | tangent | 0.1975 | 0.2782 | 1.41x | 0.4023 | 0.5856 | 0.6163 | 0.7035 | 0.000% / 0.000% | 25.64 | 0.0954 | 81.3% |
| back | base | 0.1958 | 0.2009 | 1.03x | 0.3194 | 0.4865 | 0.5631 | 0.7509 | 0.000% / 0.000% | 27.07 | 0.0654 | 86.7% |
| back | tangent | 0.1795 | 0.1887 | 1.05x | 0.3185 | 0.4845 | 0.5438 | 0.7358 | 0.000% / 0.000% | 27.80 | 0.0569 | 79.6% |

## soft-waves

Framing: camera distance 0.950 m, hair bounds `y 0.344..0.847 m` (`x -0.144..0.160`, `z -0.112..0.181`), 2338560 hair vertices / 2534952 mesh vertices; parameters `assets/characters/hair-presets/soft-waves.json`; material roughness=0.32, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2786 | 0.3199 | 1.15x | 0.5799 | 0.5916 | 0.6297 | 0.6661 | 0.000% / 0.000% | 31.19 | 0.0661 | 78.7% |
| front | tangent | 0.2676 | 0.3126 | 1.17x | 0.5788 | 0.5910 | 0.6314 | 0.6586 | 0.000% / 0.000% | 32.74 | 0.0558 | 76.2% |
| side | base | 0.2307 | 0.2795 | 1.21x | 0.4950 | 0.5513 | 0.6323 | 0.6703 | 0.000% / 0.000% | 28.57 | 0.0771 | 86.6% |
| side | tangent | 0.2088 | 0.2519 | 1.21x | 0.4950 | 0.5595 | 0.6404 | 0.6703 | 0.000% / 0.000% | 28.99 | 0.0688 | 82.9% |
| back | base | 0.1931 | 0.2544 | 1.32x | 0.3169 | 0.4757 | 0.5567 | 0.6621 | 0.000% / 0.000% | 26.49 | 0.0815 | 93.5% |
| back | tangent | 0.1809 | 0.2323 | 1.28x | 0.3163 | 0.4618 | 0.5558 | 0.7049 | 0.000% / 0.000% | 27.59 | 0.0702 | 90.5% |

## braid

Framing: camera distance 0.787 m, hair bounds `y 0.457..0.849 m` (`x -0.126..0.118`, `z -0.145..0.160`), 2273040 hair vertices / 2469432 mesh vertices; parameters `assets/characters/hair-presets/braid.json`; material roughness=0.34, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2186 | 0.2160 | 0.99x | 0.5515 | 0.5597 | 0.6238 | 0.6619 | 0.000% / 0.000% | 39.20 | 0.0413 | 73.4% |
| front | tangent | 0.2119 | 0.2189 | 1.03x | 0.5515 | 0.5589 | 0.6308 | 0.6580 | 0.000% / 0.000% | 40.13 | 0.0390 | 72.0% |
| side | base | 0.2085 | 0.2214 | 1.06x | 0.3567 | 0.4436 | 0.6039 | 0.6224 | 0.000% / 0.000% | 34.04 | 0.0467 | 73.8% |
| side | tangent | 0.1803 | 0.2120 | 1.18x | 0.3457 | 0.4432 | 0.6151 | 0.6224 | 0.000% / 0.000% | 34.12 | 0.0499 | 78.0% |
| back | base | 0.1972 | 0.3395 | 1.72x | 0.3256 | 0.5436 | 0.5289 | 0.7021 | 0.000% / 0.000% | 24.33 | 0.1406 | 94.0% |
| back | tangent | 0.2018 | 0.3365 | 1.67x | 0.3452 | 0.5613 | 0.5298 | 0.7251 | 0.000% / 0.000% | 24.40 | 0.1365 | 93.0% |

## braided-crown

Framing: camera distance 0.556 m, hair bounds `y 0.687..0.851 m` (`x -0.134..0.139`, `z -0.105..0.209`), 1552320 hair vertices / 1748712 mesh vertices; parameters `assets/characters/hair-presets/braided-crown.json`; material roughness=0.34, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2361 | 0.2617 | 1.11x | 0.5261 | 0.5774 | 0.7056 | 0.7047 | 0.000% / 0.000% | 30.49 | 0.0677 | 78.3% |
| front | tangent | 0.2335 | 0.2654 | 1.14x | 0.5272 | 0.5891 | 0.7056 | 0.7087 | 0.000% / 0.000% | 32.26 | 0.0544 | 72.4% |
| side | base | 0.2278 | 0.2708 | 1.19x | 0.4085 | 0.5213 | 0.6219 | 0.6759 | 0.000% / 0.000% | 27.92 | 0.0879 | 86.3% |
| side | tangent | 0.2004 | 0.2791 | 1.39x | 0.3921 | 0.5320 | 0.6219 | 0.6579 | 0.000% / 0.000% | 27.46 | 0.0898 | 84.5% |
| back | base | 0.1896 | 0.2515 | 1.33x | 0.3194 | 0.5139 | 0.4790 | 0.7061 | 0.000% / 0.000% | 27.65 | 0.0892 | 84.3% |
| back | tangent | 0.1855 | 0.2461 | 1.33x | 0.3238 | 0.5264 | 0.4855 | 0.7285 | 0.000% / 0.000% | 27.75 | 0.0855 | 80.7% |

## chignon

Framing: camera distance 0.556 m, hair bounds `y 0.609..0.855 m` (`x -0.124..0.122`, `z -0.149..0.164`), 1940400 hair vertices / 2136792 mesh vertices; parameters `assets/characters/hair-presets/chignon.json`; material roughness=0.34, cuticle=0.56, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2411 | 0.2348 | 0.97x | 0.5134 | 0.5177 | 0.6283 | 0.6340 | 0.000% / 0.000% | 34.53 | 0.0444 | 72.5% |
| front | tangent | 0.2313 | 0.2389 | 1.03x | 0.5157 | 0.5182 | 0.6283 | 0.6308 | 0.000% / 0.000% | 35.98 | 0.0405 | 71.9% |
| side | base | 0.2409 | 0.2543 | 1.06x | 0.3892 | 0.4965 | 0.6075 | 0.6756 | 0.000% / 0.000% | 30.79 | 0.0505 | 71.7% |
| side | tangent | 0.2059 | 0.2458 | 1.19x | 0.3796 | 0.4970 | 0.6075 | 0.6143 | 0.000% / 0.000% | 30.77 | 0.0534 | 74.7% |
| back | base | 0.2156 | 0.3392 | 1.57x | 0.3238 | 0.5702 | 0.4774 | 0.7288 | 0.000% / 0.000% | 22.19 | 0.1239 | 86.8% |
| back | tangent | 0.2107 | 0.3432 | 1.63x | 0.3337 | 0.5893 | 0.4774 | 0.7288 | 0.000% / 0.000% | 21.84 | 0.1298 | 86.1% |

## bubble-ponytail

Framing: camera distance 0.816 m, hair bounds `y 0.451..0.860 m` (`x -0.115..0.119`, `z -0.105..0.153`), 1869840 hair vertices / 2066232 mesh vertices; parameters `assets/characters/hair-presets/bubble-ponytail.json`; material roughness=0.30, cuticle=0.60, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2379 | 0.2349 | 0.99x | 0.5202 | 0.5224 | 0.6258 | 0.6684 | 0.000% / 0.000% | 37.88 | 0.0534 | 75.9% |
| front | tangent | 0.2310 | 0.2280 | 0.99x | 0.5188 | 0.5294 | 0.6221 | 0.6613 | 0.000% / 0.000% | 40.58 | 0.0405 | 74.3% |
| side | base | 0.2318 | 0.2358 | 1.02x | 0.3757 | 0.4401 | 0.6151 | 0.6308 | 0.000% / 0.000% | 34.34 | 0.0534 | 77.4% |
| side | tangent | 0.2038 | 0.2343 | 1.15x | 0.3777 | 0.4539 | 0.6112 | 0.6196 | 0.000% / 0.000% | 35.02 | 0.0452 | 67.6% |
| back | base | 0.2006 | 0.2331 | 1.16x | 0.3471 | 0.4737 | 0.4914 | 0.6943 | 0.000% / 0.000% | 30.59 | 0.0592 | 75.5% |
| back | tangent | 0.1901 | 0.2252 | 1.18x | 0.3457 | 0.4776 | 0.4914 | 0.7590 | 0.000% / 0.000% | 30.97 | 0.0556 | 65.8% |

## loose-tendrils

Framing: camera distance 0.666 m, hair bounds `y 0.525..0.849 m` (`x -0.120..0.118`, `z -0.151..0.176`), 2232720 hair vertices / 2429112 mesh vertices; parameters `assets/characters/hair-presets/loose-tendrils.json`; material roughness=0.33, cuticle=0.57, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2740 | 0.2702 | 0.99x | 0.5558 | 0.5712 | 0.7753 | 0.7473 | 0.000% / 0.000% | 29.27 | 0.0619 | 78.4% |
| front | tangent | 0.2394 | 0.2691 | 1.12x | 0.5510 | 0.5730 | 0.7470 | 0.7473 | 0.000% / 0.000% | 32.38 | 0.0376 | 48.4% |
| side | base | 0.2376 | 0.2470 | 1.04x | 0.4121 | 0.5068 | 0.6406 | 0.6446 | 0.000% / 0.000% | 27.69 | 0.0662 | 82.2% |
| side | tangent | 0.2091 | 0.2416 | 1.16x | 0.3967 | 0.5194 | 0.6367 | 0.6896 | 0.000% / 0.000% | 27.94 | 0.0567 | 66.6% |
| back | base | 0.2139 | 0.3065 | 1.43x | 0.3247 | 0.5621 | 0.5648 | 0.7358 | 0.000% / 0.000% | 25.38 | 0.1000 | 81.5% |
| back | tangent | 0.2086 | 0.3060 | 1.47x | 0.3272 | 0.5643 | 0.5648 | 0.7092 | 0.000% / 0.000% | 25.32 | 0.0994 | 75.1% |

## wolf-cut

Framing: camera distance 0.751 m, hair bounds `y 0.484..0.856 m` (`x -0.140..0.132`, `z -0.105..0.184`), 2338560 hair vertices / 2534952 mesh vertices; parameters `assets/characters/hair-presets/wolf-cut.json`; material roughness=0.36, cuticle=0.52, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2920 | 0.3411 | 1.17x | 0.5675 | 0.5805 | 0.6654 | 0.6803 | 0.000% / 0.000% | 30.96 | 0.0640 | 81.2% |
| front | tangent | 0.2882 | 0.3411 | 1.18x | 0.5653 | 0.5829 | 0.6654 | 0.7035 | 0.000% / 0.000% | 31.86 | 0.0588 | 79.7% |
| side | base | 0.2724 | 0.3217 | 1.18x | 0.5068 | 0.5757 | 0.6292 | 0.7008 | 0.000% / 0.000% | 27.22 | 0.0795 | 85.4% |
| side | tangent | 0.2477 | 0.3007 | 1.21x | 0.5015 | 0.5796 | 0.6328 | 0.7176 | 0.000% / 0.000% | 27.24 | 0.0767 | 81.8% |
| back | base | 0.2369 | 0.3129 | 1.32x | 0.3298 | 0.5310 | 0.5592 | 0.7246 | 0.000% / 0.000% | 25.30 | 0.0905 | 91.7% |
| back | tangent | 0.2266 | 0.2944 | 1.30x | 0.3467 | 0.5337 | 0.5664 | 0.6940 | 0.000% / 0.000% | 26.03 | 0.0806 | 88.6% |

## brown-to-blonde-ombre

Framing: camera distance 0.950 m, hair bounds `y 0.178..0.843 m` (`x -0.142..0.145`, `z -0.112..0.191`), 2414160 hair vertices / 2610552 mesh vertices; parameters `assets/characters/hair-presets/brown-to-blonde-ombre.json`; material roughness=0.22, cuticle=0.65, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.3431 | 0.3178 | 0.93x | 0.5799 | 0.6192 | 0.7398 | 0.7686 | 0.000% / 0.000% | 29.31 | 0.0682 | 85.3% |
| front | tangent | 0.3023 | 0.3081 | 1.02x | 0.5757 | 0.6482 | 0.7358 | 0.7450 | 0.000% / 0.000% | 33.06 | 0.0316 | 37.6% |
| side | base | 0.2736 | 0.2766 | 1.01x | 0.5031 | 0.6518 | 0.6292 | 0.8152 | 0.000% / 0.000% | 28.82 | 0.0688 | 87.1% |
| side | tangent | 0.2413 | 0.2634 | 1.09x | 0.5006 | 0.6494 | 0.6314 | 0.8188 | 0.000% / 0.000% | 30.10 | 0.0512 | 69.2% |
| back | base | 0.2719 | 0.2484 | 0.91x | 0.3891 | 0.4589 | 0.5990 | 0.7798 | 0.000% / 0.000% | 28.74 | 0.0606 | 94.2% |
| back | tangent | 0.2550 | 0.2358 | 0.92x | 0.3778 | 0.4086 | 0.5945 | 0.7988 | 0.000% / 0.000% | 30.32 | 0.0495 | 87.0% |

## Material control A/B

Each pair renders the same canonical-groom geometry with the composed hair material; only roughness, cuticle or AO strength changes. `old` is the legacy shader, which hardcodes opaque alpha `1.0` and ignores both `HairSurfaceMaterial` and vertex AO, so old low-vs-high (or on-vs-off) frames match in mean (mean abs diff `0.0000`, 0% of pixels changed by >8/255, PSNR >= 92 dB) apart from at most a few pixels of legacy run-to-run nondeterminism (up to ~13/255; the legacy tangent comes from screen-space derivatives; see Scope and limits; old-state PSNR >= 88 dB). `new` uses `hair_material_shader_with_params` / `hair_material_shader` with the material constants injected into `hair_bsdf.wgsl`. `roughness` scales longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation (R gain × `clamp(0.105/long, 0.08, 2.2)`, TT/TRT gain × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`) plus an extra softening attenuation `(r/0.35)^-0.55` for `r > default`, so pixel-mean luminance stays bounded while highlights sharpen at low r and broaden at high r; `cuticle` scales tilt, R/TRT gains, glint strength and cuticle absorption path; `ao` compares `HAIR_AO_STRENGTH = 1` (vertex `color.a` exposure) with `0`. Luminance/PSNR definitions match the main table.

| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| roughness | front | identical | 0.178 | 0.212 | +0.034 | 34.92 | 0.0627 | 82.5% | 32.8 dB | 37.3 dB |
| roughness | side | identical | 0.157 | 0.190 | +0.033 | 34.42 | 0.0608 | 83.0% | 31.7 dB | 36.4 dB |
| cuticle | front | identical | 0.194 | 0.229 | +0.035 | 38.29 | 0.0366 | 50.9% | 34.4 dB | 33.8 dB |
| cuticle | side | 97.38 dB | 0.176 | 0.218 | +0.043 | 36.28 | 0.0435 | 64.2% | 34.4 dB | 32.2 dB |
| ao | front | identical | 0.209 | 0.268 | +0.059 | 35.67 | 0.0583 | 88.7% | 34.1 dB | 32.8 dB |

Saved images: `material-*/front_new_base.png` for each A/B state (side-view metrics are computed but images not saved); old-baseline A/B frames are computed in memory and not saved to keep the evidence size down.

## Lighting A/B: back/rim light + sky gradient (task-192)

Task-192 adds an injectable back/rim light (`HAIR_RIM_GAIN`, `HAIR_RIM_DIR` = (0.3495, 0.5493, -0.7590) toward a light behind the character above-right, `HAIR_RIM_RADIANCE` = (0.80, 0.88, 1.02), `HAIR_RIM_GLOW` = 0.55, `HAIR_RIM_POWER` = 2.0) and a calibrated horizon->zenith sky gradient (`HAIR_SKY_HORIZON` = (0.12, 0.125, 0.15), `HAIR_SKY_ZENITH` = (0.40, 0.50, 0.68), `HAIR_SKY_GRADIENT` = 1.5, `HAIR_SKY_GAIN` = 0.80) to `hair_bsdf.wgsl` and its CPU mirror. The rim term reuses the Marschner R/TT/TRT profiles for the rim light (transmission-weighted: R × 0.30, TT/TRT × full gains; no elliptical glint) plus a broad forward-scattered translucent glow `(tint·0.85+0.02)·rim_radiance·glow·back·veil·(0.35+0.65·cosθi·cosθo)` with `back = pow(0.5−0.5·dot(l,v), power)`; it is multiplied by `HAIR_RIM_GAIN` and the same vertex exposure/AO as the key path, so task-191 directional self-shadow dims backlit strands too. `rim` pair = rim off (round-30 key-only) -> on (default); `sky` pair = legacy linear fill (0.10,0.11,0.13)->(0.46,0.52,0.62), gain 1.0 -> calibrated gradient with the default rim on both states. `closeup` is a new head/hair three-quarter close-up view. CPU view-sphere calibration sweep (512 directions, default tangent/colour/exposure 1): round-30 key+legacy-sky mean luma 0.0641, peak 0.2435 -> new default mean 0.0758, peak 0.2584 (+18.2% mean, still far below the 0.94/0.98 shoulder bound); backlit view rim on/off 0.0669/0.0369 (+81%), front toward-rim 0.0265/0.0259 (+2.3%) -> the gain is concentrated on backlit strands. New default constants and the rim/sky ordering are unit-tested (`rim_backlight_and_sky_gradient_are_calibrated_and_bounded`); default material composer remains byte-identical to `FEMALE_HAIR_MATERIAL_SHADER`.

| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| rim | front | identical | 0.176 | 0.209 | +0.032 | 40.34 | 0.0317 | 31.9% | 33.7 dB | 34.1 dB |
| rim | side | identical | 0.175 | 0.194 | +0.019 | 43.89 | 0.0186 | 22.0% | 32.7 dB | 33.4 dB |
| rim | back | identical | 0.152 | 0.166 | +0.013 | 41.34 | 0.0142 | 19.1% | 30.0 dB | 30.2 dB |
| rim | closeup | identical | 0.174 | 0.212 | +0.038 | 36.72 | 0.0358 | 38.9% | 31.0 dB | 30.9 dB |
| sky | front | identical | 0.215 | 0.209 | -0.006 | 55.62 | 0.0060 | 0.0% | 34.4 dB | 34.1 dB |
| sky | closeup | identical | 0.218 | 0.212 | -0.006 | 53.88 | 0.0059 | 0.0% | 31.1 dB | 30.9 dB |

Saved images: `lighting-*/<view>_new_base.png` for rim (front/side/back/closeup, both states) and sky (front/closeup, both states); old-baseline frames are in memory only. `new_base` = composed BSDF with the state's lighting constants.

## Directional self-shadow A/B (task-191)

Task-191 bakes a deterministic analytic key-light self-shadow (root facing, under-layer and clump shadow side; outer flyaways exempt; oriented to the BSDF key direction (-0.4, 0.7, 0.6); not a light-space grid) into the per-fibre exposure/AO stream; `self_shadow_strength` 0..1 (default 1.0) scales it and 0 reproduces the round-30 AO producer bit-exactly. The BSDF consumes the result through vertex `color.a` (`ao = 1 − HAIR_AO_STRENGTH·(1 − a)`, multiplying key direct/diffuse/ambient/multiple and the task-192 rim term, and deepening the dual-scattering path); no separate shader self-shadow term is needed. Each pair is the same groom with `self_shadow_strength` 0 (off, round-30 AO) -> 1 (on, default), new lighting on both states, rendered at front/side/back with the front `new_base` images saved.

| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| self-shadow-canonical | front | identical | 0.250 | 0.209 | -0.041 | 38.77 | 0.0405 | 66.8% | 33.9 dB | 34.1 dB |
| self-shadow-canonical | side | 106.53 dB | 0.244 | 0.194 | -0.050 | 36.75 | 0.0491 | 84.0% | 32.5 dB | 33.4 dB |
| self-shadow-canonical | back | 106.53 dB | 0.213 | 0.166 | -0.047 | 32.93 | 0.0467 | 83.0% | 28.7 dB | 30.2 dB |
| self-shadow-soft-waves | front | 87.89 dB | 0.339 | 0.314 | -0.025 | 39.19 | 0.0250 | 38.9% | 30.1 dB | 31.4 dB |
| self-shadow-soft-waves | side | identical | 0.311 | 0.270 | -0.042 | 34.00 | 0.0407 | 60.0% | 27.3 dB | 28.8 dB |
| self-shadow-soft-waves | back | 93.28 dB | 0.285 | 0.245 | -0.040 | 32.61 | 0.0396 | 60.2% | 25.0 dB | 26.8 dB |
| self-shadow-brown-to-blonde-ombre | front | identical | 0.329 | 0.315 | -0.013 | 41.93 | 0.0131 | 12.6% | 29.6 dB | 29.2 dB |
| self-shadow-brown-to-blonde-ombre | side | identical | 0.298 | 0.271 | -0.026 | 36.42 | 0.0261 | 37.8% | 28.7 dB | 28.7 dB |
| self-shadow-brown-to-blonde-ombre | back | 110.05 dB | 0.275 | 0.242 | -0.033 | 33.94 | 0.0325 | 54.7% | 29.8 dB | 28.3 dB |
| self-shadow-braid | front | identical | 0.234 | 0.216 | -0.018 | 45.52 | 0.0180 | 24.9% | 39.5 dB | 39.2 dB |
| self-shadow-braid | side | 116.07 dB | 0.242 | 0.221 | -0.021 | 40.53 | 0.0204 | 30.9% | 33.6 dB | 34.0 dB |
| self-shadow-braid | back | 101.92 dB | 0.375 | 0.339 | -0.036 | 34.44 | 0.0348 | 44.9% | 22.9 dB | 24.3 dB |
| self-shadow-wolf-cut | front | identical | 0.360 | 0.337 | -0.023 | 38.17 | 0.0222 | 32.6% | 29.9 dB | 31.0 dB |
| self-shadow-wolf-cut | side | 79.50 dB | 0.351 | 0.316 | -0.035 | 33.48 | 0.0345 | 49.1% | 26.3 dB | 27.2 dB |
| self-shadow-wolf-cut | back | 113.06 dB | 0.343 | 0.307 | -0.036 | 31.71 | 0.0355 | 45.6% | 24.0 dB | 25.4 dB |

Saved images: `selfshadow-<groom>-{off,on}/front_new_base.png`; side/back metrics are computed without saved images.

## Prelit host material A/B (task-188)

Combined-mesh prelit path (`female_material.wgsl`, also used by `hair_constructor`/`FemaleScene::animation` and default `female_render`/`--film`): opaque AO darkening plus a cheap normal-based analytic sheen/gloss driven by roughness/cuticle and a cuticle colour shift. Default material (r=0.35, c=0.50, ao=1) returns the pre-task-188 expression byte-for-byte. Metrics are over pixels that differ between the two states (all hair; body is unchanged), Rec.709 sRGB luminance, clipped = channel >= 250/255.

| pair | states | mean luma A | mean luma B | Δ luma | PSNR dB | mean abs diff | changed | max diff | clipped A / B |
|---|---|---|---|---|---|---|---|---|---|
| prelit-roughness | low → high | 0.157 | 0.190 | +0.034 (+21.5%) | 39.24 | 0.0388 | 65.7% | 41 | 0.0% / 0.0% |
| prelit-cuticle | low → high | 0.163 | 0.180 | +0.018 (+10.8%) | 42.42 | 0.0223 | 27.2% | 37 | 0.0% / 0.0% |
| prelit-ao | on → off | 0.154 | 0.180 | +0.026 (+17.0%) | 43.08 | 0.0253 | 51.7% | 24 | 0.0% / 0.0% |

Saved images: `prelit/<pair>_<state>.png` (front view, combined mesh). `female_render` default and `--film` snapshots with the same presets are in `evidence/prelit-hosts/`.

## Scope and limits

- The render is a real Metal offscreen draw of the actual full-density groom (60 render followers per guide) at 1920x1080; it is not a strand ray tracer.
- The BSDF is a Marschner/d'Eon/Zinke-inspired single-scattering plus dual-scattering approximation. Roughness/cuticle mapping, cuticle tilt, eccentricity and per-fibre pigment variation are stylised parameters, not measured BCSDF calibration.
- `roughness` maps to longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation: R gain × `clamp(0.105/long, 0.08, 2.2)` (its azimuthal `|c|` shape is roughness-independent), TT/TRT gains × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`; for `r > default` both are multiplied by `(r/0.35)^-0.55`, a deliberate softening attenuation because a broad unit-peak sheen covers more pixels (without it r=0.80 rendered ~40% brighter in mean pixel luminance). Integrated view-sphere energy is ~1.0x default at r=0.12..0.35 and ~0.69x at r=0.80 / ~0.65x at r=1.0; rendered pixel-mean luminance stays bounded (hair close-up: r=0.12 -11.4%, r=0.80 -7.2%, low-vs-high +4.8%), so high roughness does not act as an exposure boost. `cuticle` maps to tilt, R/TRT gains, glint strength and cuticle absorption path; default controls (0.35/0.50) reproduce round-28 constants. The A/B table shows the per-control response.
- Self-shadowing uses the per-fibre vertex exposure/AO stream (`color.a`): root/back/low/inner AO plus task-191 directional key-light self-shadow (analytic key-light occlusion: root facing, under-layer/clump shadow side, flyaways exempt; `self_shadow_strength` 1 default, 0 = round-30 AO bit-exactly) and the dual-scattering optical depth. The BSDF consumes `ao` on every term, including the task-192 rim/back light; there is no per-strand ray-traced shadow or deep multiple-scattering transport. The GPU-resident scatter path (`VOXY_RESIDENT_HAIR`/`--gpu-hair-render`) receives the same per-fibre exposure refreshed every tick (task-192 fix for the stale initial-pose exposure) and guide-level gradient/highlight colour; see `evidence/gpu-resident/` and `docs/hair.md` (per-fibre hue reduction on non-default colour presets; large grooms split into <=96 MiB chunks).
- Legacy baseline = the pre-BSDF two-lobe Karis-style shader kept in `hair_bsdf_evidence/legacy_*.wgsl`; it emits opaque alpha `1.0` (ignoring vertex AO) and the same mesh, camera, body shader, clear colour and key light are used for both. The round-28 old PNGs are the reference opaque baseline; round-29 pre-fix old PNGs (alpha-blended by AO) were discarded and regenerated.
- Legacy-baseline determinism: the legacy shader derives its tangent from screen-space derivatives (`dpdx`/`dpdy`) of position and arc, which is run-to-run nondeterministic at a few edge/overlap pixels on Metal; two identical canonical runs at 256x256 differed in 9 pixels (max 6/255), and old-vs-old A/B states differ only on a few pixels (mean abs diff 0.0000, 0% >8/255; PSNR >= 88 dB, max channel difference up to ~13/255 in this run). The new BSDF renders are byte-identical across runs (256x256 repeated run). Old-vs-round-28 old PNGs differ in 13,961 pixels / 30,986 channels (max 49/255), concentrated where AO<1 / strands overlap, while mean luminance matches round-28 to five decimals (0.21838); the pre-fix alpha-blended old PNGs differed in 100,561 pixels / 245,295 channels (max 100/255).
- Prelit hosts (`hair_constructor`/`FemaleScene::animation`, default `female_render`, `--film`) use `female_material.wgsl` with the same composer constants: opaque AO + cheap normal-based analytic roughness/cuticle sheen/gloss and cuticle tint (default material early-returns byte-identically). That is not the full BSDF; see the prelit section above and `evidence/prelit-hosts/` for `female_render`/`--film`/`--face` snapshots.
- Lighting (task-192): the rim/back light is a second, transmission-weighted Marschner R/TT/TRT evaluation plus a broad forward-scattered translucent glow (no glint, no shadow-map light); it is not a second measured key light. The sky gradient is a horizon->zenith hemisphere fill; `HAIR_SKY_GRADIENT`/`HAIR_SKY_GAIN`/horizon/zenith are calibrated constants. The CPU view-sphere calibration sweep and the A/B tables above show the default mean-luma change and the backlit bias; no clipping was observed (shoulder clamps at 0.98).
- Metrics are display-referred (sRGB RGBA8) on the fixed evidence scene; they establish the change and boundedness, not perceptual parity with a photograph.
