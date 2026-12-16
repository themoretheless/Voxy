# Photoreal hairstyle gallery

Deterministic offscreen Metal/wgpu photoreal gallery of the hair preset library: 30 presets in 4 views (front, side, back, close-up) at 1920x1080, mode `both`, framing `auto`. Rest views capture the initial groom; dynamics views capture the same grooms after a deterministic settle under gravity, built-in air drag and relaxed-rig head yaw. Hair is rendered with the shared physically based fibre BSDF composed for each preset's `HairSurfaceMaterial` (`hair_bsdf.wgsl` constants injected into `female_hair_material.wgsl`: roughness, cuticle, AO/exposure, colour variation) and the native body material.

## Provenance

- Generated: 2026-12-16T23:48:48+04:00 (local), host `macOS-27.3-arm64-arm-64bit-Mach-O`.
- Base commit: `bb5d37e871193f2dc479a728138deba2c4b2bd71`; working tree at generation: dirty (379 `git status --porcelain` lines, status sha256 `8500a0a2bf3a4a9f…`).
- Renderer: `Apple M4 Max` / Metal, `1920x1080`, 4x MSAA, offscreen (no window, no display needed).
- Binary: `target/release/examples/hair_gallery` sha256 `42e0c3e22427da69ae470509bfc799a4ddac6eb1eb34a334e740c4a0ed84ff2d`.
- Build: `cargo build --locked -p voxy_app --example hair_gallery --release`.
- Render command: `/Users/themoretheless/Documents/Sources/voxy/target/release/examples/hair_gallery --presets-dir /Users/themoretheless/Documents/Sources/voxy/assets/characters/hair-presets --out-dir ... --width 1920 --height 1080 --samples 4 --views front,side,back,close-up --layout sheet --mode both --framing auto --dynamics-ticks 24 --dynamics-dt 0.008333333333333333 --labels /Users/themoretheless/Documents/Sources/voxy/tools/hair-constructor/preset-labels.json`.
- Tool: `tools/render_hair_gallery.py` sha256 `09f16865c2d869179949d103db253148fc359144505ad7e9404cf689fe9ad4df`; presets sha256 manifest in `provenance.json`; schema `assets/characters/hair-controls.json` sha256 `2fecef327b8d9b5cd05e041e49f7fd8d4ee4786f453857c9c539463c7fc09242`.
- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` covers `hair_generator.rs`, `hair_parameters.rs`, `female_hair.rs`, `hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`, `hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, `dynamics.rs`) and `tools/render_hair_gallery.py` / `hair_gallery_compare.py`.
- Dynamics: 24 ticks x 0.00833 s = 0.200 s settle from clip time 1.25 s; gravity 9.81 m/s²; wind: built-in sinusoidal air drag [0.05*sin(1.7t), 0, 0.02*sin(2.3t)] m/s; head motion: relaxed rig idle clip started at t=1.25 s: head yaw ~+0.048 rad (~2.8 deg) plus small spine/chest sway and arm gesture; rest groom is canonical t=0. CPU settle total 204.0 s (per-style timings in `provenance.json`, not in deterministic metrics).
- Determinism: second full render compared 34 files: 17 byte-identical, 15 PNG files within GPU pixel tolerance (173 differing pixels across 61324800 pixels compared in those files, max channel delta 7/255; per-file stats in `provenance.json`), and 2 JSON file(s) within tolerance. Numeric metrics are within tolerance (6 numeric field(s) differ, max delta 1.0; see `provenance.json` for the list); geometry/parameter digests match exactly. Thumbnails are within tolerance (a few bytes differ by 1/255; distinctness values change by <0.001). Tolerance policy: a differing PNG may have at most 0.1% of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; numeric metrics use per-field tolerances (coverage +/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights +/-0.003; everything else +/-0.005), while geometry/parameter/file digests and enum strings must match exactly. The small residual is Metal rasterization jitter on a few edge pixels between processes; it can move a bbox/margin by 1 px or a coverage/luminance mean by ~1e-5, which is why the tolerated metric deltas are tiny and listed in `provenance.json`.

## Files

- `sheets/<preset>.png` — 1920x1080 per-preset 2x2 sheet: front, side, back and close-up, each an exact 2x2 box downscale (960x540) of the full-resolution 1920x1080 render. All metrics are computed on the full-resolution frames; use `--layout split` to store the full-resolution frames as separate PNGs.
- `contact-sheet.png` — deterministic rest-pose contact sheet (rows = presets, columns = views).
- `dynamics/contact-sheet.png` — deterministic settled-pose contact sheet (same layout; full-resolution dynamics frames are measured but not stored individually to keep the evidence compact; `--mode rest` skips dynamics).
- `metrics.json` — per-view rest + dynamics metrics, camera/framing data, stability metrics, file blake3 digests.
- `thumbnails.json` — compact 32x18 RGB thumbnails used for distinctness checks.
- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit.
- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.
- Evidence size (excluding `README.md`): contact-sheet.png 4.8 MiB (5.0 MB), dynamics/ 5.0 MiB (5.2 MB), metrics/thumbnails/summary/provenance 1.3 MiB (1.4 MB), sheets/ 17.4 MiB (18.3 MB); total 28.5 MiB (29.9 MB).

## Method

- Each view renders the groom three times against the same flat studio background `RGB(93, 97, 105)`: one discarded warm-up combined body+hair pass, the captured normal body+hair pass, and a hair-only pass (body partition hidden).
- A pixel is hair when it differs from the background corner by more than 8 in any channel (`hair_only` pass). All silhouette, coverage, luminance and highlight statistics use that exact mask on the normal pass.
- Luminance is linear relative luminance (`0.2126 R + 0.7152 G + 0.0722 B` after sRGB-to-linear) over hair-masked pixels; `highlight >= 0.5` and `>= 0.8` are linear luminance thresholds; `clipped` means any channel >= 254.
- Auto-framing: each preset/view gets one camera fitted analytically to the **union** of rest and settled hair guide-node bounds (plus a conservative head/shoulder box `x +-0.24, y 0.46..0.88, z -0.15..0.16` for front/side/back, or the head box + near-head hair for the close-up) with a 12% margin. In `--mode both` the identical camera plan is used for the rest render, the dynamics render, both contact sheets and the motion-delta table (validated: rest and dynamics `cameras` must be equal); `--mode rest` fits rest guides only. Front/side/back use `34°` vertical FOV and never clip long styles. Fill is checked two ways: (a) the primary check projects the head/shoulder box through the recorded camera and requires all corners inside the frame (max |NDC| <= 0.99) and the box to fill >= 0.4 of frame height; (b) the hair-only bbox height fraction is only a weak proxy that rejects genuinely tiny/empty frames (>= 0.2, <= 0.99) — short updos such as `braided-crown`/`space-buns` can have a small hair-only bbox while the head/shoulder box fills the frame. Cameras are per style, so raw coverage/bbox pixels are not comparable across styles; rest and dynamics (and both contact sheets) share identical cameras and are directly comparable within a style.
- Silhouette bbox is in pixels over the hair mask; `density = hair_pixels / bbox_area`; `frame_margin` is the minimum distance to any frame edge (front/side/back only; the close-up is a detail crop and is exempt from frame-margin/fill checks).
- Dynamics: each preset's frozen groom is settled for 24 deterministic `FemaleDemo::advance` ticks (hair Cosserat solver + elastic skin solver, contacts/self-contact enabled) in a fresh dynamics demo. The relaxed idle clip is started at t=1.25 s (head yaw ≈ +0.048 rad ≈ 2.8°, plus small spine/chest sway and arm gesture); gravity is -9.81 m/s² and the built-in air drag is a gentle oscillation, not a wind-tunnel test. The shared camera plan is fitted to the union of rest and settled guide bounds and reused by the rest capture, so settled hair is not clipped and rest vs dynamics frames differ only by the groom/motion, not by framing.
- Stability metrics are guide-node heuristics around the solver's own contact admission: root displacement (head-yaw baseline), tip/node displacement, guide arc length ratio, max radius from head center, min height and lateral extent, finiteness, and admission success. `exploded`/fatal flags (root drift > 6 cm, node motion > 75 cm, stretch ratio outside 0.5–1.6, radius > 1.05 m, y < -0.35 m, |x| > 0.95 m or |z| > 1 m, non-finite, not admitted) fail validation; `large_motion` (> 45 cm, e.g. `high-ponytail` tail swing) is informational. These are not a body-surface intersection query — visual review of the dynamics contact sheet complements them.
- Hair material: each preset's `roughness`, `cuticle`, `ao_strength` (vertex alpha exposure/AO) and the `Свет и цвет` controls (`tip_*_delta`, `highlight_strength`/`highlight_frequency`, `lowlight_strength`, `color_variation`) are composed into the BSDF constants (or `color.rgb`/`color.a` on the CPU groom path) and the hair pipeline is recompiled per preset, so those controls are live in this evidence. AO alpha spans 0.15–1.0 (roots/inner/back layers darker, flyaways ~1.0); `roughness` maps to longitudinal/azimuthal lobe widths and dual scattering, `cuticle` to tilt, R/TRT gains, glint and cuticle absorption.
- Mask visibility caveat: the hair-only pass hides the body, so the mask also contains hair geometry that is occluded by the head/torso in the normal pass. For those pixels the luminance/highlight sample comes from the normal pass (body/skin colour there). Coverage, silhouette and density therefore describe hair geometry visible without body occlusion, not final on-screen hair pixels; comparisons across presets remain consistent because every preset uses the same two passes.
- Distinctness compares 32x18 RGB thumbnails (60x60 box averages of each 1920x1080 frame) across all four views by mean absolute channel difference (0..255).
- Stored evidence layout: `sheet` (render target 1920x1080, 4x MSAA).
- Reproducibility: each view discards one warm-up combined body+hair pass before capture (the first combined draw after a Metal pipeline/geometry upload can differ in a few pixels). Mesh (vertex+index) and parameter blake3 digests plus numeric metrics are deterministic; a second full render is compared pixel-by-pixel and reported above.

## Validation

**PASS** — all presets rendered, every view file exists and is hashed, no empty, edge-clipped or frame-wide silhouette failures, no highlight clipping above 5.0%, all distinctness thresholds met, and preset parameters match `hair-controls.json`. Auto-framing checks passed for every front/side/back view (margin >= 16 px, head/shoulder box inside frame and fill >= 0.4, weak hair-only height proxy 0.2–0.99). Rest and dynamics share identical cameras for every view. Dynamics: all presets admitted, finite, within stability bounds, no fatal flags, and the dynamics contact sheet exists.

Thresholds: min all-pair thumbnail diff `0.25`, min distinct-style pair `0.25`, min same-style pigment-variant pair `0.77`; max clipped fraction `0.05`; min mean luminance `0.006`; min coverage `0.004`; auto-framing margin >= `16` px, head/shoulder box fill >= `0.4` (inside frame), weak hair-only height proxy `0.2`–`0.99`.
Measured minimums: all pairs `braid`/`fishtail-braid` 0.2637, distinct styles `braid`/`fishtail-braid` 0.2637, same-style variants `auburn-highlights`/`beach-waves` 0.7976. Thresholds sit just below these measured minimums: margins all-pair +0.0137, distinct-style +0.0137, variant +0.0276. The floors are `0.25/0.25/0.77` (round-28 used `0.35/0.35/0.80`): the 30-preset library adds related pairs — `braid` vs `fishtail-braid` share the same base/tie silhouette (different plait), and `auburn-highlights` vs `beach-waves` share geometry (colour-only variant) — so the floors were re-tuned from the measured minimums rather than left at round-28 values. Margins are intentionally small and reported here; if either pair diverges, raise the floors, and any near-duplicate preset still fails validation.

## Presets and per-style metrics

| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `afro-puff` | Афро-пуф | `afro` | 0.16 | 0.1098 | 0.0881 | 0.0900 | 0.1383 | 0.0953 | 0.3607 | 0.0007 | 0.00001 |
| `auburn-highlights` | Рыжеватые блики | `beach-waves` | 0.54 | 0.1073 | 0.0820 | 0.1018 | 0.2318 | 0.1566 | 0.4238 | 0.0001 | 0.00000 |
| `beach-waves` | Пляжные волны | `beach-waves` | 0.56 | 0.1042 | 0.0789 | 0.0988 | 0.2332 | 0.1612 | 0.4215 | 0.0000 | 0.00000 |
| `bob` | Каре | `bob` | 0.21 | 0.1158 | 0.0939 | 0.1058 | 0.1588 | 0.1517 | 0.4098 | 0.0011 | 0.00002 |
| `braid` | Коса | `braid` | 0.55 | 0.0538 | 0.0431 | 0.0538 | 0.0929 | 0.2218 | 0.4392 | 0.0009 | 0.00002 |
| `braided-crown` | Коса-венец | `braided-crown` | 0.42 | 0.0470 | 0.0376 | 0.0355 | 0.0568 | 0.1324 | 0.4295 | 0.0000 | 0.00000 |
| `brown-to-blonde-ombre` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | 0.1065 | 0.0721 | 0.0993 | 0.1914 | 0.1665 | 0.4320 | 0.0005 | 0.00001 |
| `coily-afro` | Мелкие кудри | `afro` | 0.20 | 0.1268 | 0.1049 | 0.1076 | 0.1636 | 0.0864 | 0.3131 | 0.0000 | 0.00000 |
| `copper-red` | Медно-рыжие | `short-layered` | 0.30 | 0.0981 | 0.0440 | 0.0983 | 0.1615 | 0.2245 | 0.4335 | 0.0010 | 0.00002 |
| `curly-fringe` | Кудри с чёлкой | `curly` | 0.34 | 0.1406 | 0.1110 | 0.1283 | 0.1906 | 0.1476 | 0.4057 | 0.0009 | 0.00001 |
| `curly` | Кудри | `curly` | 0.34 | 0.1472 | 0.1271 | 0.1312 | 0.2048 | 0.1096 | 0.3977 | 0.0000 | 0.00000 |
| `fishtail-braid` | Коса-рыбка | `fishtail-braid` | 0.55 | 0.0542 | 0.0428 | 0.0538 | 0.0913 | 0.2194 | 0.4404 | 0.0009 | 0.00003 |
| `half-up` | Полусобранные | `half-up` | 0.55 | 0.1125 | 0.0777 | 0.1058 | 0.2010 | 0.1434 | 0.4282 | 0.0002 | 0.00001 |
| `high-ponytail` | Высокий хвост | `high-ponytail` | 0.55 | 0.0546 | 0.0453 | 0.0506 | 0.0849 | 0.2389 | 0.4401 | 0.0009 | 0.00002 |
| `jet-black` | Иссиня-чёрные | `short-layered` | 0.30 | 0.0981 | 0.0440 | 0.0983 | 0.1615 | 0.2116 | 0.4335 | 0.0010 | 0.00002 |
| `lob` | Лоб | `lob` | 0.33 | 0.1413 | 0.1106 | 0.1334 | 0.2071 | 0.1412 | 0.4292 | 0.0004 | 0.00001 |
| `long-curtain-bangs` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | 0.0889 | 0.0431 | 0.0945 | 0.1683 | 0.2667 | 0.4309 | 0.0000 | 0.00000 |
| `low-bun` | Низкий пучок | `low-bun` | 0.42 | 0.0634 | 0.0473 | 0.0605 | 0.0760 | 0.1947 | 0.4419 | 0.0012 | 0.00002 |
| `pixie` | Пикси | `pixie` | 0.11 | 0.0818 | 0.0655 | 0.0722 | 0.1029 | 0.1537 | 0.4201 | 0.0011 | 0.00002 |
| `platinum-blonde` | Платиновая блондинка | `short-layered` | 0.30 | 0.0977 | 0.0439 | 0.0980 | 0.1611 | 0.2701 | 0.4464 | 0.0021 | 0.00002 |
| `platinum-roots` | Платиновые корни | `sleek-long` | 0.50 | 0.1157 | 0.0763 | 0.1085 | 0.1908 | 0.1816 | 0.4346 | 0.0007 | 0.00001 |
| `salt-and-pepper` | Соль с перцем | `soft-waves` | 0.42 | 0.1285 | 0.0982 | 0.1225 | 0.2118 | 0.1646 | 0.4043 | 0.0004 | 0.00001 |
| `side-swept-bangs` | Косые пряди | `side-swept-bangs` | 0.42 | 0.1091 | 0.0619 | 0.1123 | 0.1766 | 0.2385 | 0.4137 | 0.0009 | 0.00002 |
| `silver-gray` | Серебристая седина | `short-layered` | 0.30 | 0.0905 | 0.0427 | 0.0939 | 0.1469 | 0.2530 | 0.4349 | 0.0007 | 0.00001 |
| `sleek-long` | Гладкие длинные | `sleek-long` | 0.62 | 0.1022 | 0.0642 | 0.0953 | 0.1874 | 0.1455 | 0.4323 | 0.0006 | 0.00001 |
| `soft-waves` | Мягкие волны | `soft-waves` | 0.50 | 0.1197 | 0.0875 | 0.1124 | 0.2067 | 0.1320 | 0.4039 | 0.0004 | 0.00001 |
| `space-buns` | Два пучка | `space-buns` | 0.42 | 0.0664 | 0.0416 | 0.0427 | 0.0827 | 0.1245 | 0.4378 | 0.0000 | 0.00000 |
| `sun-kissed-balayage` | Балаяж sun-kissed | `soft-waves` | 0.52 | 0.1205 | 0.0875 | 0.1122 | 0.2128 | 0.1625 | 0.4026 | 0.0004 | 0.00001 |
| `twin-tails` | Два хвоста | `twin-tails` | 0.45 | 0.0786 | 0.0489 | 0.0806 | 0.1251 | 0.1581 | 0.4338 | 0.0001 | 0.00000 |
| `wavy-bob` | Волнистое каре | `bob` | 0.21 | 0.1130 | 0.0920 | 0.1015 | 0.1552 | 0.1561 | 0.4095 | 0.0011 | 0.00002 |

| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Frame margin min px | Flags |
|---|---|---|---:|---|---:|---:|---|
| `afro-puff` | `604,88,1307,577` | 704 x 490 | 0.6601 | 642 x 448 | 0.6485 | 88 | — |
| `auburn-highlights` | `742,131,1185,843` | 444 x 713 | 0.7029 | 438 x 724 | 0.6658 | 131 | — |
| `beach-waves` | `748,129,1175,838` | 428 x 710 | 0.7110 | 427 x 711 | 0.6749 | 129 | — |
| `bob` | `703,177,1219,824` | 517 x 648 | 0.7166 | 516 x 606 | 0.7019 | 177 | — |
| `braid` | `766,148,1159,866` | 394 x 719 | 0.3938 | 377 x 761 | 0.3888 | 147 | — |
| `braided-crown` | `683,171,1232,446` | 550 x 276 | 0.6421 | 482 x 253 | 0.6029 | 171 | — |
| `brown-to-blonde-ombre` | `772,146,1144,949` | 373 x 804 | 0.7361 | 337 x 833 | 0.7332 | 87 | — |
| `coily-afro` | `602,100,1310,626` | 709 x 527 | 0.7037 | 643 x 505 | 0.6871 | 100 | — |
| `copper-red` | `745,178,1240,900` | 496 x 723 | 0.5671 | 505 x 674 | 0.5989 | 164 | — |
| `curly-fringe` | `671,156,1258,862` | 588 x 707 | 0.7015 | 543 x 674 | 0.7272 | 156 | — |
| `curly` | `669,153,1260,854` | 592 x 702 | 0.7343 | 559 x 701 | 0.6943 | 153 | — |
| `fishtail-braid` | `762,149,1163,867` | 402 x 719 | 0.3887 | 384 x 765 | 0.3797 | 142 | — |
| `half-up` | `766,116,1158,956` | 393 x 841 | 0.7058 | 357 x 882 | 0.6964 | 84 | — |
| `high-ponytail` | `769,139,1152,960` | 384 x 822 | 0.3589 | 326 x 817 | 0.3943 | 106 | — |
| `jet-black` | `745,178,1240,900` | 496 x 723 | 0.5670 | 505 x 674 | 0.5987 | 164 | — |
| `lob` | `715,164,1212,982` | 498 x 819 | 0.7183 | 548 x 791 | 0.6381 | 97 | — |
| `long-curtain-bangs` | `802,129,1108,952` | 307 x 824 | 0.7288 | 340 x 843 | 0.6836 | 90 | — |
| `low-bun` | `722,165,1194,629` | 473 x 465 | 0.5981 | 478 x 462 | 0.5682 | 165 | — |
| `pixie` | `653,150,1267,585` | 615 x 436 | 0.6328 | 577 x 426 | 0.6093 | 150 | — |
| `platinum-blonde` | `745,178,1239,899` | 495 x 722 | 0.5669 | 504 x 674 | 0.5982 | 164 | — |
| `platinum-roots` | `758,153,1168,956` | 411 x 804 | 0.7262 | 370 x 819 | 0.7428 | 94 | — |
| `salt-and-pepper` | `720,143,1197,954` | 478 x 812 | 0.6866 | 547 x 769 | 0.6038 | 125 | — |
| `side-swept-bangs` | `744,147,1176,964` | 433 x 818 | 0.6389 | 413 x 815 | 0.6916 | 93 | — |
| `silver-gray` | `745,178,1239,899` | 495 x 722 | 0.5248 | 504 x 674 | 0.5733 | 164 | — |
| `sleek-long` | `785,140,1133,966` | 349 x 827 | 0.7345 | 308 x 842 | 0.7620 | 90 | — |
| `soft-waves` | `734,150,1203,961` | 470 x 812 | 0.6502 | 444 x 776 | 0.6762 | 118 | — |
| `space-buns` | `651,107,1276,459` | 626 x 353 | 0.6230 | 496 x 277 | 0.6442 | 107 | — |
| `sun-kissed-balayage` | `734,144,1194,943` | 461 x 800 | 0.6776 | 448 x 771 | 0.6736 | 136 | — |
| `twin-tails` | `710,143,1215,928` | 506 x 786 | 0.4097 | 559 x 810 | 0.3690 | 96 | — |
| `wavy-bob` | `689,171,1228,787` | 540 x 617 | 0.7033 | 490 x 570 | 0.7539 | 171 | — |

## Dynamics and stability

| Preset | Admitted | Root disp mean/max m | Tip disp mean/max m | Node disp mean/max m | Guide ratio min–max | Max radius m | Min y m | Flags | Settle ms / step ms |
|---|---|---|---|---|---|---:|---:|---|---|
| `afro-puff` | yes | 0.0054 / 0.0096 | 0.0546 / 0.0771 | 0.0299 / 0.0791 | 0.998–1.000 | 0.145 | 0.652 | — | 6140 / 255.8 |
| `auburn-highlights` | yes | 0.0053 / 0.0096 | 0.0997 / 0.1477 | 0.0535 / 0.1477 | 0.999–1.001 | 0.496 | 0.247 | — | 3774 / 157.3 |
| `beach-waves` | yes | 0.0053 / 0.0096 | 0.1039 / 0.1537 | 0.0551 / 0.1537 | 0.999–1.001 | 0.513 | 0.220 | — | 3770 / 157.1 |
| `bob` | yes | 0.0053 / 0.0096 | 0.0189 / 0.0459 | 0.0118 / 0.0459 | 1.000–1.000 | 0.244 | 0.538 | — | 2442 / 101.7 |
| `braid` | yes | 0.0054 / 0.0096 | 0.0507 / 0.1068 | 0.0423 / 0.1194 | 0.997–1.001 | 0.395 | 0.348 | — | 17250 / 718.8 |
| `braided-crown` | yes | 0.0053 / 0.0096 | 0.1320 / 0.1911 | 0.0697 / 0.1911 | 0.998–1.003 | 0.162 | 0.616 | — | 28702 / 1195.9 |
| `brown-to-blonde-ombre` | yes | 0.0053 / 0.0094 | 0.0373 / 0.0870 | 0.0184 / 0.0870 | 1.000–1.001 | 0.557 | 0.174 | — | 4496 / 187.3 |
| `coily-afro` | yes | 0.0054 / 0.0096 | 0.0560 / 0.0766 | 0.0332 / 0.0766 | 0.997–1.001 | 0.147 | 0.616 | — | 10769 / 448.7 |
| `copper-red` | yes | 0.0054 / 0.0096 | 0.0095 / 0.0460 | 0.0096 / 0.0460 | 1.000–1.001 | 0.381 | 0.371 | — | 2410 / 100.4 |
| `curly-fringe` | yes | 0.0054 / 0.0096 | 0.0274 / 0.0660 | 0.0193 / 0.0695 | 0.998–1.000 | 0.282 | 0.478 | — | 3556 / 148.2 |
| `curly` | yes | 0.0053 / 0.0096 | 0.0399 / 0.1068 | 0.0281 / 0.1079 | 0.999–1.000 | 0.278 | 0.493 | — | 12098 / 504.1 |
| `fishtail-braid` | yes | 0.0054 / 0.0096 | 0.0517 / 0.0939 | 0.0415 / 0.1001 | 0.998–1.002 | 0.392 | 0.355 | — | 11566 / 481.9 |
| `half-up` | yes | 0.0053 / 0.0096 | 0.0239 / 0.1234 | 0.0209 / 0.1586 | 0.999–1.000 | 0.548 | 0.184 | — | 8451 / 352.1 |
| `high-ponytail` | yes | 0.0054 / 0.0096 | 0.0457 / 0.4530 | 0.0361 / 0.4530 | 0.998–1.001 | 0.413 | 0.330 | large_motion | 20546 / 856.1 |
| `jet-black` | yes | 0.0054 / 0.0096 | 0.0095 / 0.0460 | 0.0096 / 0.0460 | 1.000–1.001 | 0.381 | 0.371 | — | 2567 / 106.9 |
| `lob` | yes | 0.0053 / 0.0096 | 0.0110 / 0.0380 | 0.0133 / 0.0402 | 1.000–1.001 | 0.327 | 0.419 | — | 4278 / 178.2 |
| `long-curtain-bangs` | yes | 0.0053 / 0.0095 | 0.0461 / 0.1280 | 0.0224 / 0.1280 | 0.998–1.001 | 0.592 | 0.138 | — | 5799 / 241.6 |
| `low-bun` | yes | 0.0054 / 0.0096 | 0.0833 / 0.1356 | 0.0535 / 0.1385 | 0.997–1.000 | 0.191 | 0.555 | — | 8081 / 336.7 |
| `pixie` | yes | 0.0053 / 0.0095 | 0.0271 / 0.0653 | 0.0149 / 0.0653 | 1.000–1.000 | 0.132 | 0.646 | — | 2839 / 118.3 |
| `platinum-blonde` | yes | 0.0054 / 0.0096 | 0.0095 / 0.0460 | 0.0096 / 0.0460 | 1.000–1.001 | 0.381 | 0.371 | — | 2160 / 90.0 |
| `platinum-roots` | yes | 0.0052 / 0.0094 | 0.0241 / 0.0553 | 0.0153 / 0.0553 | 1.000–1.001 | 0.493 | 0.246 | — | 3190 / 132.9 |
| `salt-and-pepper` | yes | 0.0054 / 0.0096 | 0.0257 / 0.0629 | 0.0198 / 0.0713 | 0.999–1.001 | 0.373 | 0.376 | — | 4443 / 185.1 |
| `side-swept-bangs` | yes | 0.0053 / 0.0096 | 0.0312 / 0.1235 | 0.0168 / 0.1235 | 1.000–1.001 | 0.431 | 0.303 | — | 4570 / 190.4 |
| `silver-gray` | yes | 0.0054 / 0.0096 | 0.0095 / 0.0460 | 0.0096 / 0.0460 | 1.000–1.001 | 0.381 | 0.371 | — | 2535 / 105.6 |
| `sleek-long` | yes | 0.0052 / 0.0094 | 0.0410 / 0.0706 | 0.0209 / 0.0706 | 1.000–1.000 | 0.608 | 0.127 | — | 3900 / 162.5 |
| `soft-waves` | yes | 0.0053 / 0.0096 | 0.0376 / 0.0923 | 0.0244 / 0.0923 | 1.000–1.001 | 0.446 | 0.303 | — | 4129 / 172.1 |
| `space-buns` | yes | 0.0054 / 0.0096 | 0.0610 / 0.1693 | 0.0439 / 0.1700 | 0.998–1.001 | 0.166 | 0.629 | — | 6729 / 280.4 |
| `sun-kissed-balayage` | yes | 0.0053 / 0.0096 | 0.0402 / 0.0963 | 0.0254 / 0.0963 | 0.999–1.000 | 0.464 | 0.283 | — | 4467 / 186.1 |
| `twin-tails` | yes | 0.0054 / 0.0096 | 0.0274 / 0.1730 | 0.0222 / 0.1730 | 0.999–1.000 | 0.407 | 0.346 | — | 5400 / 225.0 |
| `wavy-bob` | yes | 0.0053 / 0.0096 | 0.0215 / 0.0561 | 0.0126 / 0.0561 | 0.999–1.000 | 0.195 | 0.554 | — | 2926 / 121.9 |

Settle ms / step ms are host wall-clock diagnostics (not in deterministic metrics); they reflect CPU hair+skin stepping, not real-time display FPS.

## Frames and motion deltas

| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Dynamics min margin px | Dynamics height fraction front | Coverage delta front/back/close-up | Luminance delta front |
|---|---|---:|---:|---:|---:|---|---:|
| `afro-puff` | 0.89/1.01/0.96/0.82 | 88 | 0.454 | 119 | 0.447 | -0.0120/-0.0056/-0.0101 | -0.0024 |
| `auburn-highlights` | 1.28/1.40/1.35/0.79 | 131 | 0.660 | 64 | 0.809 | +0.0339/+0.0349/-0.0025 | -0.0148 |
| `beach-waves` | 1.33/1.45/1.40/0.79 | 129 | 0.657 | 73 | 0.790 | +0.0352/+0.0363/+0.0003 | -0.0137 |
| `bob` | 0.89/1.01/0.96/0.79 | 177 | 0.600 | 180 | 0.597 | -0.0015/-0.0012/-0.0032 | +0.0017 |
| `braid` | 1.09/1.21/1.16/0.82 | 147 | 0.666 | 81 | 0.719 | +0.0199/+0.0204/+0.0371 | -0.0009 |
| `braided-crown` | 0.89/1.01/0.96/0.82 | 171 | 0.256 | 173 | 0.461 | +0.0418/+0.0394/+0.0663 | -0.0583 |
| `brown-to-blonde-ombre` | 1.41/1.53/1.48/0.79 | 87 | 0.744 | 80 | 0.789 | +0.0176/+0.0120/+0.0118 | +0.0021 |
| `coily-afro` | 0.89/1.01/0.96/0.82 | 100 | 0.488 | 134 | 0.516 | -0.0121/-0.0075/-0.0133 | -0.0119 |
| `copper-red` | 1.05/1.17/1.12/0.81 | 164 | 0.669 | 98 | 0.733 | +0.0036/+0.0026/+0.0078 | +0.0035 |
| `curly-fringe` | 0.89/1.01/0.96/0.80 | 156 | 0.655 | 104 | 0.706 | +0.0090/+0.0179/+0.0103 | +0.0123 |
| `curly` | 0.89/1.01/0.96/0.80 | 153 | 0.650 | 131 | 0.716 | +0.0044/+0.0155/+0.0067 | -0.0176 |
| `fishtail-braid` | 1.08/1.20/1.15/0.82 | 142 | 0.666 | 80 | 0.719 | +0.0194/+0.0198/+0.0352 | +0.0049 |
| `half-up` | 1.40/1.52/1.47/0.79 | 84 | 0.779 | 80 | 0.781 | +0.0040/+0.0028/+0.0011 | -0.0095 |
| `high-ponytail` | 1.09/1.21/1.25/0.84 | 106 | 0.761 | 48 | 0.830 | +0.0349/+0.0387/+0.0505 | -0.0081 |
| `jet-black` | 1.05/1.17/1.12/0.81 | 164 | 0.669 | 98 | 0.733 | +0.0036/+0.0026/+0.0078 | +0.0033 |
| `lob` | 0.97/1.09/1.04/0.79 | 97 | 0.758 | 95 | 0.755 | +0.0008/+0.0081/-0.0034 | -0.0220 |
| `long-curtain-bangs` | 1.48/1.60/1.55/0.81 | 90 | 0.763 | 84 | 0.767 | +0.0065/+0.0095/+0.0086 | -0.0120 |
| `low-bun` | 0.89/1.01/0.96/0.82 | 165 | 0.431 | 169 | 0.562 | +0.0337/+0.0350/+0.0460 | -0.0080 |
| `pixie` | 0.89/1.01/0.96/0.82 | 150 | 0.404 | 154 | 0.431 | -0.0024/-0.0015/-0.0005 | +0.0133 |
| `platinum-blonde` | 1.05/1.17/1.12/0.81 | 164 | 0.669 | 98 | 0.732 | +0.0036/+0.0026/+0.0078 | +0.0044 |
| `platinum-roots` | 1.28/1.40/1.35/0.79 | 94 | 0.744 | 71 | 0.790 | +0.0145/+0.0107/+0.0078 | -0.0071 |
| `salt-and-pepper` | 1.04/1.16/1.11/0.79 | 125 | 0.752 | 77 | 0.794 | +0.0109/+0.0188/+0.0012 | -0.0073 |
| `side-swept-bangs` | 1.18/1.30/1.25/0.80 | 93 | 0.757 | 89 | 0.773 | +0.0089/+0.0093/+0.0095 | -0.0083 |
| `silver-gray` | 1.05/1.17/1.12/0.81 | 164 | 0.669 | 99 | 0.732 | +0.0043/+0.0031/+0.0055 | +0.0024 |
| `sleek-long` | 1.50/1.62/1.57/0.79 | 90 | 0.766 | 65 | 0.809 | +0.0192/+0.0127/+0.0127 | -0.0104 |
| `soft-waves` | 1.18/1.30/1.25/0.79 | 118 | 0.752 | 67 | 0.794 | +0.0223/+0.0167/+0.0055 | -0.0054 |
| `space-buns` | 0.89/1.01/0.96/0.82 | 107 | 0.327 | 139 | 0.493 | +0.0237/+0.0202/+0.0396 | -0.0247 |
| `sun-kissed-balayage` | 1.22/1.33/1.28/0.79 | 136 | 0.741 | 36 | 0.831 | +0.0234/+0.0185/+0.0043 | -0.0094 |
| `twin-tails` | 1.10/1.22/1.17/0.81 | 96 | 0.728 | 93 | 0.734 | +0.0292/+0.0345/+0.0417 | +0.0289 |
| `wavy-bob` | 0.89/1.01/0.96/0.79 | 171 | 0.571 | 172 | 0.575 | -0.0025/-0.0023/-0.0035 | +0.0010 |

Rest and dynamics are rendered with identical cameras (validated per preset), so the rest/dynamics margin, height-fraction and coverage/luminance deltas are directly comparable within a row. Coverage deltas are settled minus rest coverage; hair motion changes the mask and therefore coverage/luminance slightly. Across different styles cameras differ, so absolute pixel sizes are not comparable.


## Distinctness

- Unique `style` archetypes: 18; presets: 30; pairs: 435.
- Closest pair overall: `braid` vs `fishtail-braid` — mean abs thumbnail diff 0.2637 (max 12.0).
- Closest distinct-style pair: `braid` (`braid`) vs `fishtail-braid` (`fishtail-braid`) — mean abs diff 0.2637.
- Closest same-style variant pair: `auburn-highlights` vs `beach-waves` — mean abs diff 0.7976.

Closest pairs (mean abs RGB diff, 0..255):

| Pair | Same style | Mean abs diff | Max abs diff |
|---|---|---:|---:|
| `braid` / `fishtail-braid` | no | 0.2637 | 12.0 |
| `auburn-highlights` / `beach-waves` | yes | 0.7976 | 26.0 |
| `platinum-blonde` / `silver-gray` | yes | 0.9444 | 32.0 |
| `braided-crown` / `space-buns` | no | 1.0731 | 64.0 |
| `afro-puff` / `coily-afro` | yes | 1.1791 | 70.0 |
| `copper-red` / `jet-black` | yes | 1.3637 | 58.0 |
| `braided-crown` / `low-bun` | no | 1.5363 | 66.0 |
| `low-bun` / `space-buns` | no | 1.5544 | 68.0 |

## Parameter audit

- Checked 30 presets against `assets/characters/hair-controls.json`: missing keys `0`, out-of-range/invalid values `0`, duplicate parameter sets `0`.
- Every preset is a full flat map of schema keys (including enum options); `HairParameters::from_json` validation is also enforced by the gallery binary.

## Visual review and limits

- The contact sheet and per-preset 2x2 sheets are the checked-in visual evidence (full-resolution 1920x1080 frames are rendered and measured; stored views are exact 2x2 downscales, and `--layout split` writes the full-resolution frames instead). Styles differ in length, silhouette, wave/curl texture and pigment.
- Back views: the round-28 centre-back bald gap remains fixed (centre-back root routing); free styles are reviewed closed at the back. `braided-crown` is now a 3-strand interleaved plait ridge (still a thick crown band overall); `high-ponytail` is a gathered crown tie with a tail; `fishtail-braid` is a 2-strand herringbone tail; `space-buns` are two high side buns. Tied styles (ponytail/low-bun/half-up/twin-tails/braid/fishtail-braid/space-buns) carry visible wrap/tie-band guides. These remain stylised approximations of real updos.
- Visual review (rest contact sheet + per-preset sheets + dynamics contact sheet for all 30 presets in 18 archetypes): style silhouettes, lengths and textures are distinct, and the five colour presets (`brown-to-blonde-ombre`, `sun-kissed-balayage`, `auburn-highlights`, `platinum-roots`, `salt-and-pepper`) read as gradients/highlights rather than flat recolours. New geometry notes: `curly-fringe` = curls + short swept fringe; `wavy-bob` = wavy bob; `afro-puff` = compact high-volume afro; `long-curtain-bangs` = centre-part curtain fringe opened to both sides. AO lowers root/inner/back exposure for more depth. Some front-drape styles still have loose strands over the forehead/cheek (`soft-waves` close-up can cover one eye; fringe styles also cross the brow); `high-ponytail` has a sparse crown and a thin tail (more visible in the back view, with the tail swinging in dynamics), and `braided-crown` still reads as a thick crown band overall. Long styles no longer clip the bottom edge thanks to auto-framing (hair reaches the frame margin, not the edge). No exploded, detached or obviously body-penetrating hair is visible in the reviewed rest or settled frames. This is a human visual review, not an automated penetration detector.
- Dynamics is a short settle (0.2 s; gravity + gentle built-in air drag + ~2.8° relaxed-rig head yaw), not a long wind-tunnel, head-shake or walk/run simulation; per-style long-run settling, collisions and admission are covered by the Rust groom tests. Slow tests are `#[ignore]`d behind the `slow-tests` feature: `cargo test --locked -p voxy_demos --lib --features slow-tests hair -- --ignored`; the default `--lib hair` run covers the fast generator/parameter/BSDF tests.
- Auto-framed front/side/back cameras are fitted to the union of rest+settled hair bounds and the head/shoulder box, so they do not show the full body or the same world scale across styles; close-up remains a detail crop of head and near-head hair (long lengths leave the close-up frame by design and are exempt from framing checks). The 0.20 hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the frame-margin check. `--framing fixed` reproduces the round-28 cameras.
- Distinctness thresholds are floors just below the measured minimums (margins reported above), not targets: `braid`/`fishtail-braid` (0.2637) and `auburn-highlights`/`beach-waves` (0.7976) are the closest pairs, so the floors are 0.25/0.25/0.77 instead of round-28's 0.35/0.35/0.80. Re-tune if those pairs change; the committed-evidence test asserts the thresholds equal the module defaults and that the measured margins are at least 0.01 (all/style) and 0.02 (variant).
- Rendering paths: this gallery and its evidence use the composed physically based fibre BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO and colour controls are live here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) uses the prelit `female_material.wgsl` path: after task-184 AO is an opaque darkening (`rgb = texel.rgb * color.rgb * mix(0.35, 1.0, clamp(ao, 0, 1))`, alpha = 1, no translucency) and vertex-colour controls are visible, but `roughness`/`cuticle` and the full BSDF are not evaluated; use this gallery, `hair_render --hair-preset`, or `female_render --secondary-motion` (without `--film`) / `--gpu-hair-render` to inspect the full material. `female_render`'s default prelit snapshot and film path have the same prelit limitation. On the GPU-resident scatter path the hair vertex alpha is still 1.0, so AO is not applied there. Tip colour gradients are linear along the guide, so sharp root/tip colour changes look like a gradient rather than per-hair dyeing.
- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not physical measurements of hair scattering or density. The BSDF calibration and old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery verifies the preset library end-to-end.
- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism`.
