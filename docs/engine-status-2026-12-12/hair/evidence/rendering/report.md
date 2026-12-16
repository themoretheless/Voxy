# Hair BSDF old-vs-new Metal evidence

Adapter: `AdapterInfo { name: "Apple M4 Max", vendor: 0, device: 0, device_type: IntegratedGpu, device_pci_bus_id: "", driver: "", driver_info: "", backend: Metal, subgroup_min_size: 4, subgroup_max_size: 64, transient_saves_memory: Some(true), limit_bucket: None }` · resolution 1920x1080 · MSAA 4 · full-density character groom.

Each row compares the legacy pre-BSDF material against the shared physically based hair BSDF (`hair_bsdf.wgsl`) on the same mesh, camera, body shader and key light. `base` uses the geometric arc tangent; `tangent` uses the explicit solved material director.

Luminance is Rec.709 on sRGB-encoded pixels (0..1), measured on visible hair pixels: pixels where the full render differs from a body-only pass with the same body shader, camera and clear colour, so hair hidden behind the head is excluded. `PSNR` is computed over all RGB pixels of the frame. `changed` is the fraction of visible-hair pixels whose max channel differs by more than 8/255.

Saved images: `old_base`/`new_base` for every view and config, plus both tangent variants for the canonical front view. Tangent metrics are computed for every view and config regardless of which images are saved; `--save-all` writes every pass.

Provenance (git base + dirty hash, binary/source/input SHA-256, command, output manifest) is written to `provenance.json` next to this report.

## canonical

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `defaults`.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2184 | 0.2366 | 1.08x | 0.4875 | 0.5374 | 0.6118 | 0.6281 | 0.000% / 0.000% | 34.52 | 0.0560 | 62.1% |
| front | tangent | 0.1904 | 0.2351 | 1.23x | 0.4864 | 0.5450 | 0.6109 | 0.6202 | 0.000% / 0.000% | 35.48 | 0.0448 | 45.5% |
| side | base | 0.2000 | 0.2455 | 1.23x | 0.4113 | 0.5125 | 0.6376 | 0.6709 | 0.000% / 0.000% | 31.94 | 0.0680 | 68.1% |
| side | tangent | 0.1641 | 0.2360 | 1.44x | 0.4096 | 0.5211 | 0.6432 | 0.6676 | 0.000% / 0.000% | 31.82 | 0.0712 | 75.0% |
| back | base | 0.1672 | 0.2253 | 1.35x | 0.3046 | 0.4918 | 0.6063 | 0.6943 | 0.000% / 0.000% | 27.60 | 0.0589 | 44.3% |
| back | tangent | 0.1530 | 0.2129 | 1.39x | 0.3068 | 0.4902 | 0.6035 | 0.7058 | 0.000% / 0.000% | 28.21 | 0.0594 | 54.2% |

## bob

Framing: camera distance 0.636 m, hair bounds `y 0.537..0.845 m` (`x -0.133..0.126`, `z -0.099..0.180`), 2373840 hair vertices / 2570232 mesh vertices; parameters `assets/characters/hair-presets/bob.json`.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2387 | 0.2345 | 0.98x | 0.5112 | 0.5471 | 0.6373 | 0.6566 | 0.000% / 0.000% | 31.97 | 0.0466 | 52.7% |
| front | tangent | 0.2143 | 0.2416 | 1.13x | 0.5026 | 0.5510 | 0.6370 | 0.6566 | 0.000% / 0.000% | 33.93 | 0.0323 | 26.9% |
| side | base | 0.2184 | 0.2455 | 1.12x | 0.4132 | 0.5381 | 0.6088 | 0.6470 | 0.000% / 0.000% | 25.51 | 0.0783 | 68.6% |
| side | tangent | 0.1713 | 0.2415 | 1.41x | 0.4043 | 0.5498 | 0.5973 | 0.6548 | 0.000% / 0.000% | 25.71 | 0.0673 | 45.2% |
| back | base | 0.1747 | 0.2317 | 1.33x | 0.3161 | 0.5082 | 0.5466 | 0.7061 | 0.000% / 0.000% | 25.89 | 0.0576 | 36.9% |
| back | tangent | 0.1603 | 0.2182 | 1.36x | 0.3144 | 0.5046 | 0.5477 | 0.6979 | 0.000% / 0.000% | 26.39 | 0.0574 | 38.8% |

## curly

Framing: camera distance 0.718 m, hair bounds `y 0.511..0.864 m` (`x -0.144..0.146`, `z -0.121..0.197`), 2479680 hair vertices / 2676072 mesh vertices; parameters `assets/characters/hair-presets/curly.json`.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2503 | 0.2892 | 1.16x | 0.5400 | 0.5670 | 0.6585 | 0.6585 | 0.000% / 0.000% | 27.32 | 0.0679 | 66.0% |
| front | tangent | 0.2455 | 0.2940 | 1.20x | 0.5373 | 0.5738 | 0.6585 | 0.6636 | 0.000% / 0.000% | 29.29 | 0.0511 | 46.8% |
| side | base | 0.2430 | 0.3677 | 1.51x | 0.4437 | 0.5650 | 0.6093 | 0.6809 | 0.000% / 0.000% | 22.53 | 0.1237 | 86.4% |
| side | tangent | 0.2254 | 0.3685 | 1.63x | 0.4407 | 0.5811 | 0.6093 | 0.6879 | 0.000% / 0.000% | 21.71 | 0.1359 | 82.5% |
| back | base | 0.1978 | 0.2786 | 1.41x | 0.3225 | 0.5232 | 0.5836 | 0.7192 | 0.000% / 0.000% | 24.61 | 0.0813 | 60.6% |
| back | tangent | 0.1855 | 0.2483 | 1.34x | 0.3250 | 0.5193 | 0.5836 | 0.7145 | 0.000% / 0.000% | 26.22 | 0.0632 | 52.5% |

## copper-red

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `assets/characters/hair-presets/copper-red.json`.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2761 | 0.2971 | 1.08x | 0.5025 | 0.5731 | 0.6179 | 0.6462 | 0.000% / 0.000% | 34.92 | 0.0538 | 64.6% |
| front | tangent | 0.2513 | 0.2962 | 1.18x | 0.4986 | 0.5815 | 0.6134 | 0.6465 | 0.000% / 0.000% | 35.67 | 0.0446 | 51.1% |
| side | base | 0.2598 | 0.3076 | 1.18x | 0.4269 | 0.5653 | 0.6418 | 0.6919 | 0.000% / 0.000% | 32.01 | 0.0679 | 73.9% |
| side | tangent | 0.2240 | 0.2976 | 1.33x | 0.4227 | 0.5718 | 0.6505 | 0.6807 | 0.000% / 0.000% | 31.86 | 0.0721 | 81.5% |
| back | base | 0.2339 | 0.2892 | 1.24x | 0.3253 | 0.5515 | 0.6132 | 0.7276 | 0.000% / 0.000% | 27.60 | 0.0591 | 54.1% |
| back | tangent | 0.2159 | 0.2771 | 1.28x | 0.3216 | 0.5603 | 0.6096 | 0.7251 | 0.000% / 0.000% | 28.11 | 0.0604 | 64.6% |

## jet-black

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `assets/characters/hair-presets/jet-black.json`.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.1995 | 0.2173 | 1.09x | 0.4844 | 0.5284 | 0.6109 | 0.6278 | 0.000% / 0.000% | 34.18 | 0.0585 | 63.5% |
| front | tangent | 0.1696 | 0.2156 | 1.27x | 0.4822 | 0.5359 | 0.6109 | 0.6194 | 0.000% / 0.000% | 35.22 | 0.0464 | 47.8% |
| side | base | 0.1803 | 0.2264 | 1.26x | 0.4071 | 0.5018 | 0.6340 | 0.6592 | 0.000% / 0.000% | 31.72 | 0.0703 | 68.7% |
| side | tangent | 0.1432 | 0.2168 | 1.51x | 0.4060 | 0.5103 | 0.6424 | 0.6578 | 0.000% / 0.000% | 31.62 | 0.0733 | 78.0% |
| back | base | 0.1434 | 0.2050 | 1.43x | 0.2961 | 0.4797 | 0.6063 | 0.7052 | 0.000% / 0.000% | 27.34 | 0.0622 | 47.0% |
| back | tangent | 0.1304 | 0.1923 | 1.47x | 0.3021 | 0.4744 | 0.6026 | 0.7092 | 0.000% / 0.000% | 28.01 | 0.0617 | 59.3% |

## platinum-blonde

Framing: camera distance 0.842 m, hair bounds `y 0.411..0.834 m` (`x -0.131..0.168`, `z -0.133..0.162`), 2363760 hair vertices / 2560152 mesh vertices; parameters `assets/characters/hair-presets/platinum-blonde.json`.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.5103 | 0.5210 | 1.02x | 0.6018 | 0.7139 | 0.6611 | 0.7758 | 0.000% / 0.000% | 38.04 | 0.0396 | 55.6% |
| front | tangent | 0.4896 | 0.5212 | 1.06x | 0.6062 | 0.7262 | 0.6505 | 0.7831 | 0.000% / 0.000% | 38.62 | 0.0339 | 31.2% |
| side | base | 0.4968 | 0.5239 | 1.05x | 0.5703 | 0.7331 | 0.6785 | 0.8360 | 0.000% / 0.000% | 33.86 | 0.0562 | 61.4% |
| side | tangent | 0.4540 | 0.5148 | 1.13x | 0.5589 | 0.7469 | 0.6855 | 0.8363 | 0.000% / 0.000% | 33.52 | 0.0621 | 68.4% |
| back | base | 0.4885 | 0.5158 | 1.06x | 0.5463 | 0.7324 | 0.6415 | 0.8512 | 0.000% / 0.000% | 29.62 | 0.0440 | 35.8% |
| back | tangent | 0.4549 | 0.5071 | 1.11x | 0.5183 | 0.7404 | 0.6379 | 0.8514 | 0.000% / 0.000% | 29.41 | 0.0526 | 42.7% |

## Scope and limits

- The render is a real Metal offscreen draw of the actual full-density groom (60 render followers per guide) at 1920x1080; it is not a strand ray tracer.
- The BSDF is a Marschner/d'Eon/Zinke-inspired single-scattering plus dual-scattering approximation. Cuticle tilt, roughness, eccentricity and per-fibre pigment variation are stylised parameters, not measured BCSDF calibration.
- Self-shadowing is approximated by the vertex exposure/AO channel and the dual-scattering optical depth; there is no per-strand ray-traced shadow or deep multiple-scattering transport.
- Legacy baseline = the pre-BSDF two-lobe Karis-style shader kept in `hair_bsdf_evidence/legacy_*.wgsl`; the same mesh, camera, body shader, clear colour and key light are used for both.
- Metrics are display-referred (sRGB RGBA8) on the fixed evidence scene; they establish the change and boundedness, not perceptual parity with a photograph.
