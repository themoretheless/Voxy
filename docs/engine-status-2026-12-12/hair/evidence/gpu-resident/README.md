# GPU-resident exposure refresh, chunked large-groom transfer and host-parity evidence (task-192, round 32)

Offscreen Metal check of the task-191/192 GPU-resident scatter path on the frozen 46-preset tree: `female_render --secondary-motion --gpu-hair-render --snapshot` (GPU-resident frames + per-fibre exposure/AO + guide-level colour) vs `female_render --secondary-motion --snapshot` (CPU append stream), same preset/pose, composed hair BSDF on both. 576x768, `Rgba8UnormSrgb`, release `target/release/examples/female_render`.

## Two fixes covered

1. **Stale exposure (root cause of the round-30 snapshot AO magnitude gap) — real bug, fixed.** `gpu_hair_surface_input()` baked `hair_fibre_exposure` once at setup and the resident hosts refreshed only frames each tick. Exposure depends on the current root pose and (task-191) on directional self-shadow, so GPU `color.a` stayed at the initial-pose value while the CPU `append` stream recomputed it each tick (round 30: CPU AO darkening −15.0% vs GPU −7.4%, `ao0` near-exact, fixed-pose parity test passing). Proof with the `--debug-exposure` diagnostic (draws vertex `color.a` as sRGB grey; before the fix): CPU vs GPU alpha identical on 60,498 / 62,513 hair px but different on 1,015 px (CPU .40–.60 → GPU .24–.51, max diff 0.515); GPU alpha equalled the initial exposure. **Fix:** `FemaleHair::gpu_surface_exposure()` / `FemaleDemo::gpu_hair_surface_exposure()` expose the current-pose stream; `FiberSurfaceInput::replace_exposure()` writes it at its pointer-derived offset; `female_render.rs` and `female_scene/frame.rs` refresh it every tick alongside frames and transform. After the fix CPU and GPU alpha are identical on all hair pixels (max abs diff 0.0; `alpha/` artifacts).
2. **≥ ~500-guide `InvalidBuffer` (single `FiberSurfaceInput` > 128 MiB Metal storage-binding limit) — fixed by chunking.** `FiberSurfaceInput::split_chunks(96 MiB)` returns self-contained contiguous frame chunks with local frames/offsets/exposure/output; each chunk gets its own `ComputeJob` + `FiberSurfaceTransfer` writing to `vertex_base + local_vertex` in one shared draw geometry. Full density, shader ABI and indices are unchanged. `bob-with-bangs` (502 guides, 2,530,080 verts; 2 chunks 100,661,316 + 34,107,812 B) and `high-ponytail` (505 guides, 2,545,200 verts; 2 chunks 100,661,316 + 34,913,204 B) now render through `--gpu-hair-render` (previously `InvalidBuffer`); canonical is 2 chunks (100,661,316 + 25,248,500 B); bubble-ponytail after the task-193 tune is 1 chunk (99,600,244 B). Interactive `FemaleScene` resident hair uses the same chunking (`ResidentHairChunk`) with tangent transfer; `full_model_worker::Frame` publishes `hair_exposure` beside `hair_frames`.

**Regression coverage:** `voxy_render` lib test `resident_exposure_refresh_changes_draw_vertex_alpha` (`fiber_surface_draw_tests.rs`) scatters through the real job+transfer into `deformation_vertices`, verifies frames-only refresh leaves alpha at the stale value, and `replace_exposure` + job-buffer write changes the draw alpha for every follower corner while all other vertex words stay identical. Log: `../tests/fiber-exposure-refresh-test.log`. The committed `--debug-exposure` alpha artifacts below independently show CPU==GPU alpha after the per-tick refresh; the ignored groom parity test (`..._matches_cpu_on_two_poses`) passes AO+self-shadow ON.

Commands (per `name`; `--hair-preset presets/<name>.json`; canonical uses no preset; `ombre` = `brown-to-blonde-ombre`):

```sh
target/release/examples/female_render --secondary-motion --snapshot cpu/<name>.png --hair-preset presets/<name>.json
target/release/examples/female_render --secondary-motion --gpu-hair-render --snapshot gpu/<name>.png --hair-preset presets/<name>.json
target/release/examples/female_render --secondary-motion [--gpu-hair-render] --snapshot alpha/canonical-ao{{1,0}}-{{cpu,gpu}}.png --hair-preset presets/canonical-ao{1,0}.json --debug-exposure
```

Presets: frozen repo presets copied into `presets/`; derived default-groom presets `canonical-ao1.json` (all defaults, `ao_strength=1`, `self_shadow_strength=0`), `canonical-ao0.json` (`ao_strength=0`, `self_shadow_strength=0`), `canonical-ss0.json` (defaults, `self_shadow_strength=0`), `canonical-ss1.json` (defaults); colour-off `ombre-nocolour.json` / `salt-nocolour.json`; `bubble-ponytail.json` is the task-193 tuned preset (sha256 `7fecb7a4…`).

## CPU vs GPU-resident parity (whole frame, 576x768)

`any` = pixels differing at all; `>3`/`>8` = max channel diff above 3/8 of 255; `max` = largest channel difference; mask = non-background pixels; luma in 0..255.

| preset | any | >3 | >8 | max | mean abs diff (mask) | mean luma CPU / GPU |
|---|---|---|---|---|---|---|
| canonical | 1 | 0 | 0 | 2 | 0.00 | 139.9 / 139.9 |
| canonical-ao1 | 2 | 0 | 0 | 1 | 0.00 | 141.5 / 141.5 |
| canonical-ao0 | 2 | 0 | 0 | 1 | 0.00 | 142.3 / 142.3 |
| canonical-ss0 | 4 | 0 | 0 | 1 | 0.00 | 141.5 / 141.5 |
| braid | 2510 | 709 | 118 | 35 | 0.10 | 142.7 / 142.7 |
| loose-tendrils | 6456 | 4114 | 1515 | 56 | 0.53 | 138.5 / 138.5 |
| wolf-cut | 5882 | 4008 | 1552 | 43 | 0.49 | 140.0 / 139.9 |
| bubble-ponytail | 1874 | 901 | 279 | 43 | 0.12 | 144.1 / 144.1 |
| ombre | 18649 | 14592 | 8355 | 85 | 2.77 | 124.6 / 124.5 |
| salt-and-pepper | 7779 | 4782 | 1458 | 36 | 0.55 | 138.0 / 138.1 |
| bob-with-bangs | 4726 | 2415 | 799 | 63 | 0.33 | 139.8 / 139.8 |
| high-ponytail | 5 | 0 | 0 | 1 | 0.00 | 140.6 / 140.6 |

Chunk layout of the GPU-resident captures:

| preset | hair vertices | chunks | chunk bytes |
|---|---|---|---|
| canonical | 2363760 | 2 | 100,661,316, 25,248,500 |
| canonical-ao1 | 2363760 | 2 | 100,661,316, 25,248,500 |
| canonical-ao0 | 2363760 | 2 | 100,661,316, 25,248,500 |
| canonical-ss0 | 2363760 | 2 | 100,661,316, 25,248,500 |
| braid | 2273040 | 2 | 100,661,316, 20,416,148 |
| loose-tendrils | 2232720 | 2 | 100,661,316, 18,268,436 |
| wolf-cut | 2338560 | 2 | 100,661,316, 23,906,180 |
| bubble-ponytail | 1869840 | 1 | 99,600,244 |
| ombre | 2414160 | 2 | 100,661,316, 27,933,140 |
| salt-and-pepper | 2257920 | 2 | 100,661,316, 19,610,756 |
| bob-with-bangs | 2530080 | 2 | 100,661,316, 34,107,812 |
| high-ponytail | 2545200 | 2 | 100,661,316, 34,913,204 |

## AO, self-shadow and gradient/colour sensitivity

`affected px` = pixels where the two states differ at all; luma Rec.709 on sRGB 0..255; `Δ%` = mean luma on / off over affected pixels; R/B = mean linear red/blue ratio on affected pixels.

| test | path | affected px | mean luma on / off | Δ% | >8 px | max diff | R/B on / off |
|---|---|---|---|---|---|---|---|
| AO only, on/off (canonical-ao1 vs ao0; self_shadow=0) | cpu | 4337 | 63.7 / 74.8 | -14.8% | 3662 | 68 | 1.64 / 1.62 |
| AO only, on/off (canonical-ao1 vs ao0; self_shadow=0) | gpu | 4335 | 63.7 / 74.8 | -14.8% | 3662 | 68 | 1.64 / 1.62 |
| self-shadow only, on/off (canonical vs canonical-ss0; ao=1) | cpu | 4338 | 39.6 / 63.8 | -37.9% | 4332 | 76 | 1.73 / 1.64 |
| self-shadow only, on/off (canonical vs canonical-ss0; ao=1) | gpu | 4340 | 39.6 / 63.8 | -37.9% | 4332 | 76 | 1.73 / 1.64 |
| AO+self-shadow vs flat alpha (canonical vs canonical-ao0) | cpu | 4337 | 39.6 / 74.8 | -47.1% | 4335 | 96 | 1.73 / 1.62 |
| AO+self-shadow vs flat alpha (canonical vs canonical-ao0) | gpu | 4335 | 39.5 / 74.8 | -47.1% | 4335 | 96 | 1.73 / 1.62 |
| ombre gradient on/off | cpu | 18726 | 71.5 / 55.5 | +28.9% | 15337 | 107 | 1.60 / 1.51 |
| ombre gradient on/off | gpu | 18721 | 71.2 / 55.6 | +28.0% | 15277 | 103 | 1.60 / 1.51 |
| salt-and-pepper gradient on/off | cpu | 7851 | 76.0 / 68.3 | +11.3% | 4585 | 47 | 1.18 / 1.27 |
| salt-and-pepper gradient on/off | gpu | 7845 | 76.4 / 68.4 | +11.6% | 4599 | 46 | 1.18 / 1.27 |

## Number corrections (verifier32)

- **AO alpha vs rendered luma are different quantities.** With `self_shadow_strength=0` in both AO states, the committed `alpha/canonical-ao1-{cpu,gpu}.png` (via `--debug-exposure`) show a per-fibre alpha mean of **1.0 → 0.7263 = −27.37%** (CPU and GPU identical; max abs diff 0.0); the committed `cpu|gpu/canonical-ao1.png` vs `canonical-ao0.png` render **−14.82% CPU / −14.83% GPU** mean luma on the AO-affected pixels (4337 / 4335 px, max diff 68). The **−47.1% / −47.1%** rendered-luma figure belongs to **AO+self-shadow combined vs flat alpha** (`canonical` default vs `canonical-ao0`: mean 39.58→74.83 CPU / 39.54→74.80 GPU, affected 4337/4335 px, max diff 96); self-shadow alone is -37.9% CPU / -37.9% GPU. It is not the AO-only alpha reduction.
- Final CPU↔GPU parity for default-pigment AO/self-shadow states: canonical 1 px differ at all (max 2); canonical-ao1 2 (max 1); canonical-ao0 2 (max 1); canonical-ss0 4 (max 1); high-ponytail 5 (max 1). **All default-pigment pairs have 0 px >3** (earlier drafts quoted 1–2 px >3 / max 16–28 from an intermediate build).
- bubble-ponytail (after task-193 tune): 1874 px differ / 901 >3 / 279 >8 / max 43, 1 chunk / 1869840 verts. Non-default-pigment guide-level hue/clump reduction remains the dominant CPU<->GPU difference: braid 709 >3, loose-tendrils 4114, wolf-cut 4008, ombre 14592, salt-and-pepper 4782, bob-with-bangs 2415 (max 63).

## Provenance and scope

`provenance.json` (`voxy.hair.gpu-resident.v2`) records generated UTC, commands, the `female_render` release binary, presets, sources, every output, and git snapshot hashes. **Filtering scope:** only the anatomy/HDR WIP prefixes (`docs/photoreal-anatomy`, `tools/photoreal-anatomy`, `assets/hdr/hotel_room`, `assets/hdr/lythwood`, `lythwood*`) are filtered (321 entries). **25 other non-hair working-tree entries** remain in `status_sha256` / `tracked_diff_sha256` (current tree; verifier32 saw 67 at its earlier snapshot before other agents' commits); those hashes cover the whole dirty tree and are not hair-only. Other agents' entries include gameplay/editor/audio/native_player/web/player/renderer/WIP docs and non-hair render docs/tools. `non_hair_external_entries` is recorded in provenance; 0 anatomy/HDR entries remain in status. `sources` are hashed individually so hair staleness can be checked independently of the dirty-tree hash.

## Residuals

1. Non-default colour presets reduce per-fibre hue/clump variation to guide-level colour on GPU (CPU append exact): dominant remaining CPU↔GPU difference (numbers above), not exposure/AO.
2. `--debug-exposure` is a diagnostic shader override on the hair partition (draws vertex alpha as sRGB grey), not a shipped material. `--gpu-hair-check` full readback diagnostic still builds the unchunked input, so it is usable for canonical-sized grooms only.
3. The ignored groom parity test (`female_groom_gpu_tests.rs`) uses a fixed physical stance where exposure is constant, so it could not catch stale exposure; the new `resident_exposure_refresh_changes_draw_vertex_alpha` test + committed `alpha/` artifacts + debug-exposure before/after proof cover the refresh path. The `female_render`/`female_scene` host loops are exercised by the GPU-resident snapshot evidence (all captures above use the per-tick refresh).
4. GPU snapshot captures are deterministic within a binary build; rebuilt binaries differ only by build-profile FP (≤1/255 on a few channels).
5. Interactive `FemaleScene` chunking/exposure refresh is wired (`ResidentHairChunk`, `hair_exposure` worker publication) but the offscreen evidence covers the `female_render` snapshot path; `FemaleScene` is exercised by the round-32 hair-constructor/gallery runs.
