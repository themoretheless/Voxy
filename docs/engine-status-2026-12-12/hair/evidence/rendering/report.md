# Hair BSDF old-vs-new Metal evidence

Adapter: `AdapterInfo { name: "Apple M4 Max", vendor: 0, device: 0, device_type: IntegratedGpu, device_pci_bus_id: "", driver: "", driver_info: "", backend: Metal, subgroup_min_size: 4, subgroup_max_size: 64, transient_saves_memory: Some(true), limit_bucket: None }` · resolution 1920x1080 · MSAA 4 · full-density character groom.

Each row compares the legacy pre-BSDF material against the shared physically based hair BSDF (`hair_bsdf.wgsl`) on the same mesh, camera, body shader and key light. `base` uses the geometric arc tangent; `tangent` uses the explicit solved material director. The legacy baseline shaders hardcode output alpha `1.0` (opaque), so they ignore vertex `color.a` AO and the opaque pipeline's alpha blending never changes old RGB; the round-29 pre-fix run's old PNGs were alpha-blended by AO and were regenerated. For non-default materials the BSDF constants are injected by `hair_material_shader` / `hair_material_tangent_shader` from the active `HairSurfaceMaterial` (see `docs/hair.md`).

Luminance is Rec.709 on sRGB-encoded pixels (0..1), measured on visible hair pixels: pixels where the full render differs from a body-only pass with the same body shader, camera and clear colour, so hair hidden behind the head is excluded. `PSNR` is computed over all RGB pixels of the frame. `changed` is the fraction of visible-hair pixels whose max channel differs by more than 8/255.

Saved images (trimmed to bound evidence size): `front_old_base`/`front_new_base` for every config; `side_new_base`/`back_new_base` for canonical and the key style set (`bob-with-bangs`, `soft-waves`, `braid`, `braided-crown`, `french-braid`, `dutch-braid`, `braided-bun`, `chignon`); both tangent variants for canonical front; material-A/B `new_base` front states; prelit front states. Metrics are computed for every view/config/state regardless of which images are saved; `--save-all` writes every pass.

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

## bob-with-bangs

Framing: camera distance 0.661 m, hair bounds `y 0.530..0.852 m` (`x -0.130..0.134`, `z -0.093..0.172`), 2530080 hair vertices / 2726472 mesh vertices; parameters `assets/characters/hair-presets/bob-with-bangs.json`; material roughness=0.28, cuticle=0.60, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2519 | 0.2349 | 0.93x | 0.5230 | 0.5752 | 0.6232 | 0.6824 | 0.000% / 0.000% | 32.20 | 0.0512 | 64.1% |
| front | tangent | 0.2284 | 0.2364 | 1.03x | 0.5210 | 0.5825 | 0.6232 | 0.6824 | 0.000% / 0.000% | 34.15 | 0.0305 | 30.6% |
| side | base | 0.2297 | 0.2697 | 1.17x | 0.4295 | 0.5928 | 0.6045 | 0.6977 | 0.000% / 0.000% | 24.17 | 0.1048 | 80.6% |
| side | tangent | 0.1881 | 0.2664 | 1.42x | 0.4191 | 0.6025 | 0.5970 | 0.7215 | 0.000% / 0.000% | 24.56 | 0.0764 | 32.7% |
| back | base | 0.1880 | 0.2233 | 1.19x | 0.3192 | 0.5130 | 0.5468 | 0.7826 | 0.000% / 0.000% | 26.79 | 0.0505 | 41.7% |
| back | tangent | 0.1730 | 0.2077 | 1.20x | 0.3177 | 0.5094 | 0.5474 | 0.7638 | 0.000% / 0.000% | 27.81 | 0.0408 | 27.2% |

## soft-waves

Framing: camera distance 0.950 m, hair bounds `y 0.343..0.849 m` (`x -0.147..0.147`, `z -0.111..0.182`), 2399040 hair vertices / 2595432 mesh vertices; parameters `assets/characters/hair-presets/soft-waves.json`; material roughness=0.32, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2808 | 0.3157 | 1.12x | 0.5788 | 0.5945 | 0.6269 | 0.6544 | 0.000% / 0.000% | 30.77 | 0.0666 | 70.2% |
| front | tangent | 0.2706 | 0.3120 | 1.15x | 0.5788 | 0.5953 | 0.6253 | 0.6572 | 0.000% / 0.000% | 32.53 | 0.0509 | 52.6% |
| side | base | 0.2286 | 0.3004 | 1.31x | 0.4900 | 0.5653 | 0.6339 | 0.6966 | 0.000% / 0.000% | 27.52 | 0.0872 | 79.1% |
| side | tangent | 0.2061 | 0.2683 | 1.30x | 0.4900 | 0.5740 | 0.6452 | 0.6734 | 0.000% / 0.000% | 28.31 | 0.0669 | 52.1% |
| back | base | 0.1931 | 0.2767 | 1.43x | 0.3197 | 0.5036 | 0.5970 | 0.6510 | 0.000% / 0.000% | 25.34 | 0.0887 | 73.4% |
| back | tangent | 0.1809 | 0.2489 | 1.38x | 0.3192 | 0.4923 | 0.5763 | 0.6803 | 0.000% / 0.000% | 26.78 | 0.0701 | 58.7% |

## high-ponytail

Framing: camera distance 0.950 m, hair bounds `y 0.338..0.873 m` (`x -0.119..0.123`, `z -0.108..0.169`), 2545200 hair vertices / 2741592 mesh vertices; parameters `assets/characters/hair-presets/high-ponytail.json`; material roughness=0.28, cuticle=0.60, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2261 | 0.2160 | 0.96x | 0.5353 | 0.5572 | 0.6261 | 0.6535 | 0.000% / 0.000% | 37.98 | 0.0539 | 73.0% |
| front | tangent | 0.2210 | 0.2019 | 0.91x | 0.5342 | 0.5589 | 0.6235 | 0.6594 | 0.000% / 0.000% | 41.39 | 0.0378 | 71.2% |
| side | base | 0.2083 | 0.2295 | 1.10x | 0.3738 | 0.4500 | 0.6031 | 0.6148 | 0.000% / 0.000% | 34.44 | 0.0585 | 70.3% |
| side | tangent | 0.1806 | 0.2284 | 1.26x | 0.3779 | 0.4723 | 0.6031 | 0.6207 | 0.000% / 0.000% | 34.44 | 0.0502 | 46.5% |
| back | base | 0.1814 | 0.2236 | 1.23x | 0.3287 | 0.4624 | 0.4709 | 0.7162 | 0.000% / 0.000% | 31.51 | 0.0488 | 42.1% |
| back | tangent | 0.1720 | 0.2136 | 1.24x | 0.3281 | 0.4626 | 0.4709 | 0.7366 | 0.000% / 0.000% | 32.10 | 0.0453 | 38.8% |

## braid

Framing: camera distance 0.787 m, hair bounds `y 0.457..0.849 m` (`x -0.126..0.118`, `z -0.145..0.166`), 2273040 hair vertices / 2469432 mesh vertices; parameters `assets/characters/hair-presets/braid.json`; material roughness=0.34, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2189 | 0.1957 | 0.89x | 0.5496 | 0.5594 | 0.6431 | 0.6613 | 0.000% / 0.000% | 38.82 | 0.0431 | 69.7% |
| front | tangent | 0.2123 | 0.1997 | 0.94x | 0.5510 | 0.5614 | 0.6347 | 0.6577 | 0.000% / 0.000% | 41.75 | 0.0298 | 59.2% |
| side | base | 0.2085 | 0.2185 | 1.05x | 0.3571 | 0.4599 | 0.6039 | 0.6056 | 0.000% / 0.000% | 33.82 | 0.0453 | 62.8% |
| side | tangent | 0.1804 | 0.2050 | 1.14x | 0.3460 | 0.4635 | 0.6151 | 0.6221 | 0.000% / 0.000% | 34.98 | 0.0343 | 34.0% |
| back | base | 0.1972 | 0.3749 | 1.90x | 0.3256 | 0.5635 | 0.5289 | 0.7030 | 0.000% / 0.000% | 22.91 | 0.1703 | 90.9% |
| back | tangent | 0.2018 | 0.3705 | 1.84x | 0.3452 | 0.5817 | 0.5298 | 0.7327 | 0.000% / 0.000% | 23.09 | 0.1612 | 86.9% |

## braided-crown

Framing: camera distance 0.556 m, hair bounds `y 0.685..0.851 m` (`x -0.134..0.139`, `z -0.105..0.209`), 1552320 hair vertices / 1748712 mesh vertices; parameters `assets/characters/hair-presets/braided-crown.json`; material roughness=0.34, cuticle=0.55, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2363 | 0.2496 | 1.06x | 0.5230 | 0.5735 | 0.7092 | 0.7084 | 0.000% / 0.000% | 30.60 | 0.0624 | 63.0% |
| front | tangent | 0.2336 | 0.2567 | 1.10x | 0.5269 | 0.5832 | 0.7092 | 0.7084 | 0.000% / 0.000% | 32.79 | 0.0439 | 44.8% |
| side | base | 0.2278 | 0.2991 | 1.31x | 0.4107 | 0.5420 | 0.6219 | 0.6557 | 0.000% / 0.000% | 27.14 | 0.0934 | 82.4% |
| side | tangent | 0.2006 | 0.3068 | 1.53x | 0.3933 | 0.5529 | 0.6219 | 0.6803 | 0.000% / 0.000% | 26.22 | 0.1014 | 74.6% |
| back | base | 0.1896 | 0.2789 | 1.47x | 0.3194 | 0.5238 | 0.4558 | 0.7246 | 0.000% / 0.000% | 27.22 | 0.0920 | 75.3% |
| back | tangent | 0.1855 | 0.2726 | 1.47x | 0.3231 | 0.5346 | 0.4639 | 0.7257 | 0.000% / 0.000% | 27.27 | 0.0891 | 70.8% |

## french-braid

Framing: camera distance 0.598 m, hair bounds `y 0.564..0.851 m` (`x -0.117..0.134`, `z -0.116..0.161`), 1935360 hair vertices / 2131752 mesh vertices; parameters `assets/characters/hair-presets/french-braid.json`; material roughness=0.33, cuticle=0.58, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2417 | 0.2117 | 0.88x | 0.5151 | 0.5265 | 0.6236 | 0.6485 | 0.000% / 0.000% | 34.20 | 0.0598 | 77.8% |
| front | tangent | 0.2285 | 0.2065 | 0.90x | 0.5140 | 0.5301 | 0.6247 | 0.6485 | 0.000% / 0.000% | 38.38 | 0.0379 | 72.6% |
| side | base | 0.2228 | 0.2516 | 1.13x | 0.3880 | 0.4671 | 0.6106 | 0.6375 | 0.000% / 0.000% | 32.00 | 0.0506 | 62.2% |
| side | tangent | 0.2032 | 0.2493 | 1.23x | 0.3852 | 0.4776 | 0.6168 | 0.6403 | 0.000% / 0.000% | 31.52 | 0.0506 | 51.1% |
| back | base | 0.2005 | 0.3553 | 1.77x | 0.3315 | 0.5646 | 0.4989 | 0.7248 | 0.000% / 0.000% | 22.52 | 0.1495 | 85.2% |
| back | tangent | 0.2090 | 0.3535 | 1.69x | 0.3477 | 0.5773 | 0.4989 | 0.7002 | 0.000% / 0.000% | 22.78 | 0.1407 | 80.7% |

## dutch-braid

Framing: camera distance 0.581 m, hair bounds `y 0.578..0.855 m` (`x -0.135..0.119`, `z -0.116..0.161`), 1935360 hair vertices / 2131752 mesh vertices; parameters `assets/characters/hair-presets/dutch-braid.json`; material roughness=0.34, cuticle=0.56, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2500 | 0.2269 | 0.91x | 0.5154 | 0.5335 | 0.6244 | 0.6426 | 0.000% / 0.000% | 33.61 | 0.0584 | 75.3% |
| front | tangent | 0.2396 | 0.2233 | 0.93x | 0.5118 | 0.5356 | 0.6247 | 0.6454 | 0.000% / 0.000% | 37.52 | 0.0377 | 68.0% |
| side | base | 0.2312 | 0.2556 | 1.11x | 0.3922 | 0.4740 | 0.6087 | 0.6454 | 0.000% / 0.000% | 32.18 | 0.0475 | 59.8% |
| side | tangent | 0.2119 | 0.2558 | 1.21x | 0.3889 | 0.4853 | 0.6140 | 0.6490 | 0.000% / 0.000% | 31.55 | 0.0492 | 51.0% |
| back | base | 0.2127 | 0.3752 | 1.76x | 0.3329 | 0.5713 | 0.4961 | 0.7416 | 0.000% / 0.000% | 22.03 | 0.1565 | 87.2% |
| back | tangent | 0.2223 | 0.3802 | 1.71x | 0.3522 | 0.5891 | 0.4961 | 0.7568 | 0.000% / 0.000% | 22.08 | 0.1528 | 84.5% |

## braided-bun

Framing: camera distance 0.556 m, hair bounds `y 0.698..0.884 m` (`x -0.112..0.121`, `z -0.142..0.161`), 1940400 hair vertices / 2136792 mesh vertices; parameters `assets/characters/hair-presets/braided-bun.json`; material roughness=0.33, cuticle=0.58, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2370 | 0.2072 | 0.87x | 0.5051 | 0.5070 | 0.6269 | 0.6307 | 0.000% / 0.000% | 32.17 | 0.0624 | 78.0% |
| front | tangent | 0.2217 | 0.2056 | 0.93x | 0.5039 | 0.5144 | 0.6247 | 0.6406 | 0.000% / 0.000% | 36.55 | 0.0373 | 67.8% |
| side | base | 0.2247 | 0.2420 | 1.08x | 0.3950 | 0.4612 | 0.6230 | 0.6148 | 0.000% / 0.000% | 31.42 | 0.0521 | 64.7% |
| side | tangent | 0.1996 | 0.2341 | 1.17x | 0.3880 | 0.4659 | 0.6042 | 0.6230 | 0.000% / 0.000% | 32.08 | 0.0434 | 48.0% |
| back | base | 0.1975 | 0.3400 | 1.72x | 0.3185 | 0.5483 | 0.4956 | 0.7228 | 0.000% / 0.000% | 24.14 | 0.1384 | 89.6% |
| back | tangent | 0.1895 | 0.3484 | 1.84x | 0.3236 | 0.5639 | 0.4925 | 0.7192 | 0.000% / 0.000% | 23.44 | 0.1516 | 91.2% |

## half-up-bun

Framing: camera distance 0.950 m, hair bounds `y 0.231..0.906 m` (`x -0.149..0.145`, `z -0.113..0.188`), 2061360 hair vertices / 2257752 mesh vertices; parameters `assets/characters/hair-presets/half-up-bun.json`; material roughness=0.32, cuticle=0.58, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2858 | 0.2739 | 0.96x | 0.5765 | 0.5824 | 0.8938 | 0.8821 | 0.000% / 0.000% | 29.87 | 0.0611 | 78.8% |
| front | tangent | 0.2442 | 0.2640 | 1.08x | 0.5718 | 0.5827 | 0.8821 | 0.8823 | 0.000% / 0.000% | 33.53 | 0.0310 | 37.0% |
| side | base | 0.2275 | 0.2534 | 1.11x | 0.4519 | 0.5597 | 0.6365 | 0.6715 | 0.000% / 0.000% | 29.59 | 0.0534 | 58.3% |
| side | tangent | 0.1995 | 0.2428 | 1.22x | 0.4477 | 0.5639 | 0.6337 | 0.6751 | 0.000% / 0.000% | 29.95 | 0.0476 | 46.6% |
| back | base | 0.1963 | 0.2174 | 1.11x | 0.3185 | 0.4430 | 0.6942 | 0.7457 | 0.000% / 0.000% | 30.68 | 0.0359 | 44.0% |
| back | tangent | 0.1833 | 0.2070 | 1.13x | 0.3157 | 0.4424 | 0.6942 | 0.7488 | 0.000% / 0.000% | 31.52 | 0.0306 | 31.0% |

## chignon

Framing: camera distance 0.556 m, hair bounds `y 0.609..0.855 m` (`x -0.124..0.122`, `z -0.149..0.164`), 1940400 hair vertices / 2136792 mesh vertices; parameters `assets/characters/hair-presets/chignon.json`; material roughness=0.34, cuticle=0.56, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.2415 | 0.2125 | 0.88x | 0.5154 | 0.5309 | 0.6244 | 0.6345 | 0.000% / 0.000% | 33.58 | 0.0528 | 76.7% |
| front | tangent | 0.2317 | 0.2172 | 0.94x | 0.5165 | 0.5369 | 0.6247 | 0.6387 | 0.000% / 0.000% | 37.16 | 0.0333 | 61.4% |
| side | base | 0.2409 | 0.2487 | 1.03x | 0.3893 | 0.5034 | 0.6075 | 0.6793 | 0.000% / 0.000% | 30.44 | 0.0532 | 70.6% |
| side | tangent | 0.2060 | 0.2357 | 1.14x | 0.3805 | 0.5018 | 0.6075 | 0.6372 | 0.000% / 0.000% | 31.24 | 0.0417 | 42.8% |
| back | base | 0.2156 | 0.3534 | 1.64x | 0.3238 | 0.5822 | 0.4774 | 0.7327 | 0.000% / 0.000% | 21.62 | 0.1329 | 81.5% |
| back | tangent | 0.2107 | 0.3558 | 1.69x | 0.3337 | 0.5988 | 0.4774 | 0.7297 | 0.000% / 0.000% | 21.29 | 0.1380 | 80.3% |

## brown-to-blonde-ombre

Framing: camera distance 0.950 m, hair bounds `y 0.178..0.843 m` (`x -0.142..0.145`, `z -0.110..0.190`), 2409120 hair vertices / 2605512 mesh vertices; parameters `assets/characters/hair-presets/brown-to-blonde-ombre.json`; material roughness=0.22, cuticle=0.65, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.3424 | 0.3173 | 0.93x | 0.5773 | 0.6306 | 0.7445 | 0.7483 | 0.000% / 0.000% | 29.12 | 0.0702 | 85.2% |
| front | tangent | 0.3015 | 0.3077 | 1.02x | 0.5729 | 0.6659 | 0.7358 | 0.7578 | 0.000% / 0.000% | 32.91 | 0.0288 | 27.0% |
| side | base | 0.2727 | 0.2895 | 1.06x | 0.4970 | 0.6714 | 0.6295 | 0.8037 | 0.000% / 0.000% | 28.48 | 0.0671 | 77.6% |
| side | tangent | 0.2404 | 0.2750 | 1.14x | 0.4933 | 0.6715 | 0.6306 | 0.8158 | 0.000% / 0.000% | 29.66 | 0.0420 | 30.0% |
| back | base | 0.2719 | 0.2724 | 1.00x | 0.3901 | 0.4916 | 0.5998 | 0.7607 | 0.000% / 0.000% | 30.94 | 0.0366 | 59.6% |
| back | tangent | 0.2551 | 0.2580 | 1.01x | 0.3783 | 0.4424 | 0.5917 | 0.8055 | 0.000% / 0.000% | 34.04 | 0.0211 | 23.3% |

## salt-and-pepper

Framing: camera distance 0.889 m, hair bounds `y 0.405..0.854 m` (`x -0.156..0.155`, `z -0.109..0.180`), 2257920 hair vertices / 2454312 mesh vertices; parameters `assets/characters/hair-presets/salt-and-pepper.json`; material roughness=0.36, cuticle=0.50, ao_strength=1.00.

| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| front | base | 0.3701 | 0.3913 | 1.06x | 0.5964 | 0.6104 | 0.6485 | 0.6746 | 0.000% / 0.000% | 33.82 | 0.0459 | 56.7% |
| front | tangent | 0.3588 | 0.3873 | 1.08x | 0.5939 | 0.6095 | 0.6443 | 0.6744 | 0.000% / 0.000% | 35.65 | 0.0355 | 40.6% |
| side | base | 0.3292 | 0.3718 | 1.13x | 0.5312 | 0.6225 | 0.6654 | 0.7238 | 0.000% / 0.000% | 29.49 | 0.0646 | 68.6% |
| side | tangent | 0.3064 | 0.3503 | 1.14x | 0.5281 | 0.6295 | 0.6586 | 0.7301 | 0.000% / 0.000% | 30.00 | 0.0537 | 47.7% |
| back | base | 0.3124 | 0.3766 | 1.21x | 0.3842 | 0.5771 | 0.5953 | 0.7533 | 0.000% / 0.000% | 27.11 | 0.0735 | 70.1% |
| back | tangent | 0.2949 | 0.3576 | 1.21x | 0.3851 | 0.5647 | 0.5808 | 0.7429 | 0.000% / 0.000% | 27.98 | 0.0636 | 59.1% |

## Material control A/B

Each pair renders the same canonical-groom geometry with the composed hair material; only roughness, cuticle or AO strength changes. `old` is the legacy shader, which hardcodes opaque alpha `1.0` and ignores both `HairSurfaceMaterial` and vertex AO, so old low-vs-high (or on-vs-off) frames match in mean (mean abs diff `0.0000`, 0% of pixels changed by >8/255, PSNR >= 92 dB) apart from at most a few pixels of legacy run-to-run nondeterminism (up to ~13/255; the legacy tangent comes from screen-space derivatives; see Scope and limits; old-state PSNR >= 88 dB). `new` uses `hair_material_shader_with_params` / `hair_material_shader` with the material constants injected into `hair_bsdf.wgsl`. `roughness` scales longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation (R gain × `clamp(0.105/long, 0.08, 2.2)`, TT/TRT gain × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`) plus an extra softening attenuation `(r/0.35)^-0.55` for `r > default`, so pixel-mean luminance stays bounded while highlights sharpen at low r and broaden at high r; `cuticle` scales tilt, R/TRT gains, glint strength and cuticle absorption path; `ao` compares `HAIR_AO_STRENGTH = 1` (vertex `color.a` exposure) with `0`. Luminance/PSNR definitions match the main table.

| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| roughness | front | 116.07 dB | 0.192 | 0.236 | +0.044 | 33.47 | 0.0750 | 83.3% | 33.4 dB | 39.5 dB |
| roughness | side | identical | 0.193 | 0.231 | +0.038 | 33.28 | 0.0707 | 86.5% | 32.3 dB | 36.7 dB |
| cuticle | front | identical | 0.204 | 0.245 | +0.041 | 36.61 | 0.0439 | 58.5% | 36.2 dB | 34.0 dB |
| cuticle | side | identical | 0.211 | 0.255 | +0.044 | 35.45 | 0.0450 | 59.2% | 35.1 dB | 30.9 dB |
| ao | front | identical | 0.221 | 0.237 | +0.016 | 46.07 | 0.0155 | 12.1% | 35.2 dB | 34.5 dB |

Saved images: `material-*/front_new_base.png` for each A/B state (side-view metrics are computed but images not saved); old-baseline A/B frames are computed in memory and not saved to keep the evidence size down.

## Prelit host material A/B (task-188)

Combined-mesh prelit path (`female_material.wgsl`, also used by `hair_constructor`/`FemaleScene::animation` and default `female_render`/`--film`): opaque AO darkening plus a cheap normal-based analytic sheen/gloss driven by roughness/cuticle and a cuticle colour shift. Default material (r=0.35, c=0.50, ao=1) returns the pre-task-188 expression byte-for-byte. Metrics are over pixels that differ between the two states (all hair; body is unchanged), Rec.709 sRGB luminance, clipped = channel >= 250/255.

| pair | states | mean luma A | mean luma B | Δ luma | PSNR dB | mean abs diff | changed | max diff | clipped A / B |
|---|---|---|---|---|---|---|---|---|---|
| prelit-roughness | low → high | 0.176 | 0.211 | +0.035 (+19.9%) | 38.86 | 0.0403 | 66.5% | 43 | 0.0% / 0.0% |
| prelit-cuticle | low → high | 0.182 | 0.200 | +0.019 (+10.2%) | 41.95 | 0.0236 | 29.8% | 40 | 0.0% / 0.0% |
| prelit-ao | on → off | 0.170 | 0.178 | +0.009 (+5.0%) | 51.92 | 0.0080 | 3.6% | 18 | 0.0% / 0.0% |

Saved images: `prelit/<pair>_<state>.png` (front view, combined mesh). `female_render` default and `--film` snapshots with the same presets are in `evidence/prelit-hosts/`.

## Scope and limits

- The render is a real Metal offscreen draw of the actual full-density groom (60 render followers per guide) at 1920x1080; it is not a strand ray tracer.
- The BSDF is a Marschner/d'Eon/Zinke-inspired single-scattering plus dual-scattering approximation. Roughness/cuticle mapping, cuticle tilt, eccentricity and per-fibre pigment variation are stylised parameters, not measured BCSDF calibration.
- `roughness` maps to longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation: R gain × `clamp(0.105/long, 0.08, 2.2)` (its azimuthal `|c|` shape is roughness-independent), TT/TRT gains × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`; for `r > default` both are multiplied by `(r/0.35)^-0.55`, a deliberate softening attenuation because a broad unit-peak sheen covers more pixels (without it r=0.80 rendered ~40% brighter in mean pixel luminance). Integrated view-sphere energy is ~1.0x default at r=0.12..0.35 and ~0.69x at r=0.80 / ~0.65x at r=1.0; rendered pixel-mean luminance stays bounded (hair close-up: r=0.12 -11.4%, r=0.80 -7.2%, low-vs-high +4.8%), so high roughness does not act as an exposure boost. `cuticle` maps to tilt, R/TRT gains, glint strength and cuticle absorption path; default controls (0.35/0.50) reproduce round-28 constants. The A/B table shows the per-control response.
- Self-shadowing is approximated by vertex exposure/AO (`color.a`, `[0.15, 1.0]`) and dual-scattering optical depth. Since task-187 the GPU-resident scatter path (`VOXY_RESIDENT_HAIR`/`--gpu-hair-render`) carries the same per-fibre AO exposure stream and guide-level gradient/highlight colour as the CPU append stream; see `evidence/gpu-resident/` for host-path parity and `docs/hair.md` for the per-fibre hue reduction on non-default colour presets. There is no per-strand ray-traced shadow or deep multiple-scattering transport.
- Legacy baseline = the pre-BSDF two-lobe Karis-style shader kept in `hair_bsdf_evidence/legacy_*.wgsl`; it emits opaque alpha `1.0` (ignoring vertex AO) and the same mesh, camera, body shader, clear colour and key light are used for both. The round-28 old PNGs are the reference opaque baseline; round-29 pre-fix old PNGs (alpha-blended by AO) were discarded and regenerated.
- Legacy-baseline determinism: the legacy shader derives its tangent from screen-space derivatives (`dpdx`/`dpdy`) of position and arc, which is run-to-run nondeterministic at a few edge/overlap pixels on Metal; two identical canonical runs at 256x256 differed in 9 pixels (max 6/255), and old-vs-old A/B states differ only on a few pixels (mean abs diff 0.0000, 0% >8/255; PSNR >= 88 dB, max channel difference up to ~13/255 in this run). The new BSDF renders are byte-identical across runs (256x256 repeated run). Old-vs-round-28 old PNGs differ in 13,961 pixels / 30,986 channels (max 49/255), concentrated where AO<1 / strands overlap, while mean luminance matches round-28 to five decimals (0.21838); the pre-fix alpha-blended old PNGs differed in 100,561 pixels / 245,295 channels (max 100/255).
- Prelit hosts (`hair_constructor`/`FemaleScene::animation`, default `female_render`, `--film`) use `female_material.wgsl` with the same composer constants: opaque AO + cheap normal-based analytic roughness/cuticle sheen/gloss and cuticle tint (default material early-returns byte-identically). That is not the full BSDF; see the prelit section above and `evidence/prelit-hosts/` for `female_render`/`--film`/`--face` snapshots.
- Metrics are display-referred (sRGB RGBA8) on the fixed evidence scene; they establish the change and boundedness, not perceptual parity with a photograph.
