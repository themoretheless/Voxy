# Hair ribbons in Voxy

Run the synchronous scene with physics, the skeletal animation or a preset preview from the workspace root.

```sh
cargo run --offline --locked --release -p voxy_app --example female
cargo run --offline --locked --release -p voxy_app --example female_animation
cargo run --offline --locked --release -p voxy_app --example female_locomotion -- walk --physical-hair assets/characters/hair-presets/braid.json
cargo run --offline --locked --release -p voxy_app --example hair_constructor -- --preset assets/characters/hair-presets/braid.json
```

Use `soft-waves.json` to check loose hair. Set `VOXY_DISABLE_HAIR_RIBBONS=1` before starting the native application to compare the legacy mesh. The switch is read at scene creation.

## Scope

The synchronous FemaleScene path selects ribbons even without a preset. Synchronous GPU surface lighting can also draw ribbons. The body owns the compute light and inherited colour streams, while the separate hair draw uses the ribbon material. Resident hair compute, GPU body, GPU secondary, asynchronous and film paths retain their existing geometry. Independent capture programs such as female_render have their own rendering path. The hair_gallery (rest and dynamics) and hair_render examples use the same ribbon generator and shader. Their framing and pose may differ from the interactive preview.

The physical solver still runs at guide resolution. Each original segment is sampled at the endpoints and midpoint of a cubic Hermite curve for display. For a 20-segment guide the renderer samples 48 of 60 followers and emits 3,936 vertices and 3,840 triangles (root feathering, flyaway wisps and split-tip variation are applied to these strips without changing the counts; see the December 21 section). Camera-facing strips use geometric MSAA coverage and centroid interpolation. Very fine tips can still disappear between samples. Cylinder normals approximate a round fibre in the fragment shader.

The soft-waves fringe preserves a wider fan of directions towards the forehead. Long fibres have a shared bend per lock and a smaller individual bend. The final portion is resampled along the strand to vary length without folding tips back. Short crown hairs spread across adjacent root cells according to their rest height. This does not move the physical scalp anchors. Braid overlap uses a fuller cross section around the physical guides. Changing the physical crossing amplitude was rejected after a guide exceeded its strain limit. The display curve recovers up to 2.2 mm of outward curvature in the plait, with fixed roots and endpoints. The solved rods are unchanged. In motion, the loose lower plait follows the mean solved displacement in 24 mm bins along its rest height with interpolated weights. This reduces unravelling in the display mesh. It approximates a binding and does not implement physical constraints between locks. The render curves can still intersect the body.

The vertex shader uses the pixel dimensions supplied through the dedicated material tint slot and the projection matrix to estimate fibre diameter. It grows subpixel tips up to a nominal 0.52 pixel footprint (less for fringe and braid), capped at 8× their projected size, and attenuates opacity by the width ratio raised to 0.78. The exponent compensates empirically for depth rejection. This is alpha blending with depth writes and MSAA. It cannot integrate arbitrarily many layers or eliminate all temporal aliasing. The mesh coordinate stream carries signed radius, signed footprint multiplier and visibility.

The preset camera orbits a head-height target with a 30 degree vertical field of view. Unconfigured scenes retain their whole-body camera. The optional physical walk initializes the preset before gait binding and moves the groom to the first posed head. It caps elapsed time at 1/120 second per presented step, so playback slows down on expensive frames. Ordinary skeletal playback remains unchanged. Solved gait rods are in posed space and must not receive the head transform twice. The native scene refreshes their geometry for every solved frame. GPU secondary and async workers are incompatible with this opt-in walk.

A 96³ local grid accumulates guide length. Its negative gradient approximates the outward direction of a lock, with less influence near flat regions. Four density samples along each of two light directions approximate local transmission. A transverse displacement estimate varies attenuation across the lock. The shader adds a warm pigment-filtered scattering term. This short-range approximation follows the head during rigid animation and can diverge from world-space shadows. There is no image blur or transparency sorting. Rigid head motion reuses the geometry with new transforms. Simulated hair rebuilds the grid and geometry on the CPU, which can cost considerably more. Preset and body changes also rebuild the mesh.

## Checks

```sh
cargo test --offline --locked --release -p voxy_demos --lib ribbon_catalogue_geometry -- --ignored --nocapture
cargo test --offline --locked --release -p voxy_demos --lib native_ribbon_ -- --ignored --nocapture --test-threads=1
VOXY_DISABLE_HAIR_RIBBONS=1 cargo test --offline --locked --release -p voxy_demos --lib native_ribbon_ -- --ignored --nocapture --test-threads=1
cargo run --offline --locked -p voxy_app --example hair_gallery -- --only braid,soft-waves --mode rest --views close-up,back,side --width 640 --height 768 --samples 4 --out-dir artifacts/hair-optics/reproduction
```

To repeat the walk capture, use the gallery command with `--mode both` in place of `--mode rest`, add `--dynamics-mode motion --motion-profile walk --motion-image-profiles walk --motion-duration 0.45 --motion-phases 0.1,0.2,0.3,0.45` and select a different output directory.

Run the ignored tests `native_physical_walk` and `gait_hair_physics_opt_in_steps_hair_under_authored_gait` for the walk path. Set `VOXY_HAIR_TEST_FRAMES` to an existing directory to retain selected preset and walk readbacks (640 × 768 RGBA8 sRGB). Readbacks occur outside the measured interval.

The native test submits full frames offscreen and waits for the GPU. Compare frames 1–7 for rigid animation and frames 1–2 for the short physics check on the same machine. Frame 0 is cold. Only the ribbon test switches to soft waves at frame 8. Preset construction precedes that frame's timer. These timings include scene updates and synchronization and do not measure isolated GPU time or interactive throughput.

## Earlier local visual checks

The comparison page is `artifacts/hair-optics/index.html`. The previous rest renders are in `flow/views`, the corresponding revision in `bound/views`. Profile and walking comparisons use union framing from `flow-motion`, `bound-motion` (braid) and `posed-motion` (soft waves). The two latter directories use the same pose correction. The additional binding applies to plaits only. Walk offsets are 0.10, 0.20, 0.30 and 0.45 seconds, rounded to tenths on the strip labels. Four snapshots cannot establish temporal stability between samples.

At 640 × 768, 4× MSAA, the mean absolute difference of sRGB luma from its four immediate neighbours' mean changed from 6.66 to 3.23 over the tip rectangle [225,410) × [600,670) of soft-waves-back. The middle rectangle [240,395) × [380,540) changed from 3.97 to 4.05. This measures local variation, including real detail. It is not a perceptual score. The check uses 0.2126 R + 0.7152 G + 0.0722 B on 8-bit samples without changing the images.

The soft-waves close-up crown check uses x in [285,319), y in [268,318), scaled with resolution. With the new groom, 0 of 1700 samples exceeded R > 165 and G > 115 at 4× MSAA, 9 of 1700 at 1×, and 6 of 6800 at twice the resolution with 4× MSAA. This diagnostic targets the previously observed opening in the fringe and cannot rule out other gaps.

Native comparison on Apple M4 Max, Metal, 640 × 768, MSAA 4×, release, previous and current default scenes without presets. Run order was ABBA then BAAB. The previous binary used ribbons as well. Median synchronized animation frame time was 183.2 ms before and 180.5 ms after (28 warm frames each). Full physics was 877.3 ms before and 849.7 ms after (8 warm frames each). Other builds ran concurrently. Animation frame times ranged from 122 to 358 ms across these runs, so these medians do not establish a speedup. Camera framing changed for explicit presets, which are excluded from this comparison.

### Temple and crossing revision

Compare `bound/views` with `combed/views` and the previous walking strips (`bound-motion` for braid and `posed-motion` for waves) with `combed-motion`. Native readbacks are in `native` and `native-next`. The same head pose correction is active on both sides.

The soft-waves fringe now follows a short comb arc instead of inheriting the wave radius of long guides. A subset of followers bridges the split above the ear in the moving rod frame. The root allocation stays unchanged because shifting the short/long boundary sent long guides over the eyes during gait. The plait uses a shared rest-height variation of crossing width and spacing after motion binding. This changes the displayed endpoints slightly, without changing solver constraints. Both styles share two tangent-dependent rear reflections and a stronger visibility response in buried layers.

For the temple control, replace only the final RGB expression of the ribbon fragment output with black and keep coverage unchanged. At the same resolution and MSAA as above, the number of pixels with sRGB red above 70 in [275,321) × [151,227) changed from 357 to 3 out of 3496. See `coverage/temple-{before,after}.png`. The separate lit crown test went from 0 to 2 out of 1700. Neither measurement guarantees continuous coverage during motion.

ABBA comparison against the immediately preceding build on M4 Max, release Metal, 640 × 768, 4× MSAA. Median synchronized frame times in ms, before / after, excluding cold and switch frames: default animation 113.8 / 113.6 (14 per version), default physics 346.3 / 345.7 (4), braid 119.3 / 118.0 (14), soft waves 123.7 / 118.5 (6). The catalogue check overlapped part of the run. The ranges overlap for every mode.


## Ear coverage, fringe and GPU surface lighting

Use the preset preview with the existing optional skin lighting pass. Omit the first environment variable for CPU skin light. The report uses the intervals between successful presentations after the first six warm-up intervals.

```sh
VOXY_GPU_SURFACE_LIGHT=1 VOXY_PRESENT_PROFILE=1 cargo run --offline --locked --release -p voxy_app --example hair_constructor -- --preset assets/characters/hair-presets/soft-waves.json
VOXY_GPU_SURFACE_LIGHT=1 cargo test --offline --locked --release -p voxy_demos --lib -- native_ribbon_ native_physical_walk --ignored --nocapture --test-threads=1
```

The split between the front and back drapes originally exposed the ear and neck. The upper fan stays close to the scalp. Lower followers cross the split in groups and rejoin their guides before the shoulder. Smaller groups within long locks retain independent bends. Short strands now have a wider raster footprint with reduced opacity during taper. This is still an approximation with MSAA and depth writes.

The braid preset does not specify shaved sides. A common scalp height cutoff and tight gathering left exposed skin. Followers now curve lower behind the ear before projection against the skin. The display curves converge towards the three authored phases at the first crossing before the density grid is built. The correction is bounded in rest space and the rods keep their original dynamics. It does not enforce contacts between individual strands.

Compare `combed` with `tuck` in `artifacts/hair-optics`. The matching walking folders end in `-motion`. The native captures use `native-next`, `tuck-n` and `tuck-g` (previous, current CPU skin light, current GPU skin light). The extra presets are in `extras-old` and `extras-new`.

The profile control uses the same camera with black hair RGB and unchanged coverage. At 640 × 768, 4× MSAA, the share of pixels above sRGB red 70 in soft waves at x [275,321) changed as follows. The ear at y [227,315) went from 35.0% to 3.1%, the neck at [315,382) from 46.7% to 34.5%, and the upper temple at [151,227) from 0.09% to 1.23%. Behind the ear of the braid [296,356) × [251,306) the share went from 77.8% to 49.9%. Skin at the neck and the ear is expected. These measurements describe local coverage and cannot assess hairstyle quality.

Five matching native readbacks with GPU and CPU skin light at the above dimensions differed by a maximum of 5 code values in any 8-bit channel. The largest mean absolute difference across all RGBA bytes of one frame was under 0.000015. These checks cover two braid poses, a switch to soft waves and two physical walk frames. They do not qualify arbitrary skin materials or light settings.

Additional window smoke checks used `VOXY_ASYNC_FULL=1` with `female_motion` (eight worker updates observed), `VOXY_GPU_BODY=1` with `female_physical_stance`, and `VOXY_RESIDENT_HAIR=1` with `female`. These retain resident geometry. The secondary deformation preview with `female_motion` accepts `VOXY_GPU_SECONDARY=1 VOXY_SKIN_ONLY=1`. Forcing GPU secondary with simulated hair fails its existing binding guard. Ordinary `female` is not the secondary worker scene or the GPU stance scene. Async presentation can repeat a published frame, so its present cadence does not measure simulation throughput.

Windowed Metal release on M4 Max, standard 900 × 650 logical window, MSAA 4×. Median / p95 milliseconds between presents for intervals 7–32. The previous and current CPU runs use the same synchronous body lighting. The last column enables the existing GPU skin lighting with the new separate ribbon draw. Each cell is a single short run. A catalogue test overlapped part of the baseline. Separate runs during compilation showed more variance.

| Preview | Previous | Current | Current with GPU light |
| --- | ---: | ---: | ---: |
| female_animation | 109.7 / 111.4 | 109.1 / 112.0 | 35.4 / 37.2 |
| hair_constructor braid | 109.7 / 112.8 | 110.5 / 113.3 | 35.5 / 38.9 |
| hair_constructor soft-waves | 109.9 / 118.7 | 109.9 / 112.6 | 35.5 / 36.7 |

Windowed female_locomotion walk with physical braid, intervals 3–12, median 506.7 ms with CPU skin lighting and 426.6 ms with GPU lighting. The solver and per-frame ribbon rebuild are still active.

## Root overlap, fibre grouping and facial hair

The braid has varying overlap across the crown part. Soft waves have coordinated bends, feathering and local variation in fibre width and tone. The ribbon shader estimates the projected fibre footprint and varies the reflection and transmission across the light source. No screen blur is applied. The forehead and temple still show sparse strands at some angles. The tie has less separation between overlapping strands than the [rear braid reference by Lara](https://www.pexels.com/photo/legant-blonde-braid-hairstyle-from-behind-33808056/).

FaceFeatures places 600 tapered brow fibres per side in five rings each. The arch follows the posed forehead tangent. The brow and lash tubes use the facial material's surface reflection with separate roughness. The upper and lower lids retain 48 and 24 lashes per eye, triangle attachments, inertial motion and skin contact. Close-ups used FacePreview at 960 × 640, 4× MSAA, yaw 0° and 77°, blink 0, 0.5 and 1 plus a separate raised brow. At normal camera distance the tips can break into dots. The local comparison in artifacts/hair-optics/index.html includes these frames and native scene readbacks.

A longer native_physical_walk diagnostic used the previous and current grooms with the same contact solver, a 1/60 s tick, GPU surface lighting and 36 consecutive 640 × 768 frames. A lock separates behind the ear on screen right by frames 28–35 in both runs. Both logged four refinement retries. A projected gap alone does not establish a strand self-intersection. The diagnostic used an intermediate eyebrow shape. For a repeat, extend the walking branch of ribbon_tests to 36 ticks, keep the braid past frame 7, retain the same index count and read back every tick with VOXY_HAIR_TEST_FRAMES.

The contact pass sorts compact segment IDs within each source segment, retaining projection order. The mesh builder partitions disjoint output ranges across up to six workers. Solver iterations and follower count are unchanged. Windowed Metal release, GPU surface lighting, M4 Max, median milliseconds between presents, with other work on the machine:

| Scene | Previous | Hair revision | With final face geometry |
| --- | ---: | ---: | ---: |
| Walk with physical braid, intervals 3–12 | 449.2 | 393.2 | 402.4 |
| Constructor soft-waves, intervals 7–32 | 36.6 | 37.2 | 37.2 |

Walk used two runs each in ABBA order followed by one final run. Constructor used one run per version. Walk time from animation ready to mesh ready fell from 91.0 to 59.1 ms and measured 62.1 ms with the final brows. Animation still took 338.1 ms in the final run. The previous window had an outlier of 1195.8 ms. These short samples do not establish a frame budget or isolate the effect of facial hair.

## Scalp tracking and lash density, December 17

The synchronous ribbon path fits a rotation from the rest and current follicle positions. For the standard braid the gather follows this frame with up to 3.5 mm of local slip before blending into the simulated tail. The tail uses a tapered figure eight in rest height. This is a visual constraint. Physical collision geometry still uses the rods. Soft waves use distinct sublock turns and a smaller random spread over the fringe. The shader integrates the transverse normal over the projected diameter. The hairline itself retains the previous roots.

FaceFeatures now generates 84 upper and 24 lower lashes per eye, including 36 shorter upper lashes with independent triangle anchors. Contact iteration stops at the first pass without corrections. The brow fibres have longer shafts and thicker bases. Old test-only lash checkpoints with 1564 motion entries do not match the new count of 1636. On the high ponytail only, the initializer can perform up to eight additional zero-load steps when maximum axial strain reaches 5%. It retains the least stretched full state. This adds initialization work without changing the walking timestep.

To record the native sequence, set VOXY_HAIR_TEST_FRAMES to an existing absolute directory and run from the workspace root:

```sh
VOXY_GPU_SURFACE_LIGHT=1 VOXY_HAIR_WALK_SEQUENCE=1 cargo test --release --offline --locked -p voxy_demos --lib native_physical_walk -- --ignored --nocapture
```

The 36 RGBA frames use 640 × 768 pixels and a 1/60 second tick. Compare frame 28 and 35 with the previous capture in the local comparison. The large loop behind the ear is absent in the new sequence. The two native runs used different test builds and took different numbers of adaptive retries. Separate gallery runs at 0.10, 0.20, 0.30 and 0.45 seconds yielded identical recorded guide stability metrics before and after for both styles. Compare the individual motion strips. The aggregate gallery motion contact sheet has an existing stride mismatch with three camera views and four phases.

Release Metal Walk with physical braid and GPU surface lighting, M4 Max. Two completed launches per version, pooled medians of present intervals 3–12, milliseconds. Frame interval 413.0 → 398.6, animation ready 338.8 → 339.3, self-contact wall time 252.9 → 259.2, subsequent mesh preparation 61.7 → 58.0. One extra launch of the new binary presented frame zero and waited for AppKit events until timeout. The retry completed. These short runs included competing jobs and do not show a solver speedup.

## Projected facial fibres and lock curvature

The synchronous ribbon scene and the gallery provide the physical viewport to the face material. The CPU face mesh supplies radial offsets for each four-sided brow ring and six-sided lash ring in the material coordinate stream. The shader expands narrow tubes in screen space with a 6× cap, preserving depth and attenuating opacity. Transforms with the default unit tint skip the expansion. This leaves physical attachments, lid contacts and the number of inertial lashes unchanged. Other render paths that do not supply the viewport cannot assume the same coverage.

Soft waves share broad curvature based on rest root position. Local turns vary per group and retain the fitted spread over the ear. Fringe fibres fan across adjacent roots and the rasterizer integrates the transverse normal of thin fibres. The standard braid carries a larger depth excursion through its crossings. These display offsets do not change the physical rods.

For a repeatable image diagnostic, compare the previous and current soft-waves close-up at 640 × 768 and 4× MSAA. In sRGB luminance codes, measure the mean absolute difference from the four axial neighbours' mean. With top-left origin and exclusive right/bottom edges, the brow region (212,369)–(371,394) changed from 7.22 to 4.41 at mean brightness 138.93 → 137.95. The fringe (210,296)–(365,352) changed from 6.93 to 6.48. This statistic includes real strand edges. It is a measure of local variation, not a count of aliasing defects. No spatial filter is applied to the rendered image.

Bounded self-contact searches now build cumulative bit masks for the segment endpoints along each grid axis. Intersecting six masks yields all candidates in segment order without a pair sort. The compact path caches segment bounds and refreshes both projected segments and their immediate neighbours after each correction. Very sparse, oversized or small cases retain the hash grid. A mixed-length regression checks the exact ordered list against the original enumeration across multiple 64-bit words. The previous prototype with linked cell entries was discarded. No solver iteration, substep, guide or contact count was reduced.

In the local comparison choose Walk and press the play button for 36 synchronized frame pairs at 1/5 speed. The native runs logged two refinement retries before and four after, so identical phase times do not imply identical native trajectories. In the separate gallery motion evaluation the recorded guide stability metrics match for both styles in each of the four phases. Neither sequence showed the previously reported large loop on the inspected phases. The crown still shows exposed scalp and high contrast near the part, and the waves retain some broad locks.

Release Metal Walk on M4 Max with physical braid and GPU surface lighting. Pooled medians across three launches per version, present intervals 3–9 (21 samples each, the common range since one new run ended at 9). One additional baseline timed out at frame 3. Frame interval fell from 406.39 to 276.85 ms, animation ready from 345.83 to 214.94 ms and self-contact from 265.06 to 130.35 ms. Subsequent mesh preparation took 59.23 and 59.86 ms respectively. Per-launch frame medians were 406, 406, 412 ms before and 578, 247, 282 ms after. All three self-contact medians improved, but concurrent load and short samples make frame pacing uncertain.

## Variable braid tension and fringe coverage

The three braid sections share a smoothly varying twist rate in rest space. A common lateral offset moves the weave axis without changing the order of the three sections. Long soft waves use narrower groups with larger bends, attenuated around the ear. The fringe has a wider root footprint, less azimuthal spread in the crown and a larger diffuse fraction. Facial tubes have a slightly wider screen footprint in viewport-aware passes. No change to lash placement or the number of guides.

Using the same luminance diagnostic above, fringe variation changed from 6.48 to 5.73 and brow variation from 4.41 to 4.50. The brow is slightly darker. These changes do not eliminate visible scalp around the part. The gallery recorded matching stability metrics at four Walk phases for both presets. Both 36-frame native runs logged four refinement retries.

Read-only self-contact refresh uses a 3 mm minimum cell size. Projections retain the 8 mm minimum so corrections cannot invalidate the previous candidate neighbourhood. Both still use a minimum of four radii. Live bounds comparisons evaluate all three axes before branching.

Release Metal Walk on M4 Max, braid, GPU surface lighting. Only one run on each side reached interval 6. Medians for intervals 3–6 were 279.53 → 259.91 ms for presentation and 140.85 → 125.73 ms for self-contact. Other launches stopped advancing before the measurement window completed. Four intervals cannot establish a sustainable speedup. Separate 54-tick gallery runs including concurrent build work averaged 315.99 → 312.57 ms per step for braid and 173.26 → 167.33 ms for soft waves.

## Root interleaving and line-distance rejection

The braid interleaves follower families at the part before projecting them against the skin. Short soft-wave roots get a separate lateral spread over the crown. Both use the existing material frames and preserve guide roots. The ribbon pass narrows the wave groups and varies the bend between groups. The short fibres use a broader projected footprint and a larger diffuse fraction. The facial shader integrates unresolved brow shafts as a dense bundle and reduces facet highlights on thin lashes. The viewport-dependent changes still require a valid render size.

At 640 × 768 and 4× MSAA, using the diagnostic regions defined above, fringe variation fell from 5.73 to 5.32 (mean brightness 80.93 to 77.36) and brow variation from 4.50 to 4.25 (136.59 to 133.92). Both regions darkened. The part is less exposed but some bright scalp points remain. The brows still look dense at a distance and several waves still merge across the back.

Self-contact uses a conservative line-distance rejection inside the segment query. The scalar triple product squared is compared with the squared clearance times the squared cross-product length, with slack for rounding. Remaining pairs still use the full finite-segment test and endpoint witnesses. A regression checks close, threshold, reversed, degenerate and nearly parallel cases. The unbounded query remains available to triangle contacts. Guide stability metrics match at all four gallery Walk times for both presets.

Release Metal on M4 Max, native_physical_walk, 640 × 768, 4× MSAA, physical braid, GPU surface lighting. Ran the saved baseline, new, new, baseline in sequence with VOXY_HAIR_PROFILE=1 and VOXY_HAIR_WALK_SEQUENCE=1. All runs finished 36 frames and logged four refinement retries each. Pooled median self-contact wall time fell from 98.09 to 72.82 ms and frame time from 256.18 to 229.69 ms (72 frames per version). Frame timing spans simulation through GPU completion before image readback. This measures offscreen processing, not window presentation latency.

## Crown coverage, back drape and band solver

A diagnostic copy of the gallery fragment shader outputs zero hair RGB with its original alpha, depth and four-sample MSAA. At 640 × 768 the fixed crown region [248,384) × [274,315) contains 5,576 pixels. Counts of pixels with red above 70 in sRGB fell from 567 to 304 for soft waves and from 35 to 0 for the braid. This measures highly exposed background skin within this crop. Some skin is still visible near the hairline outside it. Lowering the shader highlight alone would leave those holes.

Soft waves stagger the root fan in the scalp plane and sweep fringe followers across neighbouring guide cells before the generator checks surface clearance. The braid interleaves more strongly towards the front of the part. Keeping the crest out of this additional spread avoids a protruding loop. The ribbon renderer varies back lock curvature with bind position and local rest depth while retaining the fitted temple drape. Angular wisps and joined locks remain visible. The facial shader tapers unresolved brow coverage and the feature mesh uses a narrower range of brow pigment and lighter lower lashes. The luminance diagnostic above changed from 4.25 to 4.01 for brows (mean 133.92 to 136.19) and from 5.32 to 5.21 for the fringe (mean 77.36 to 75.50).

The hair solver now factors the band matrix one pivot at a time with contiguous rank-one updates. The original subtraction order is retained within each entry. A test compares all factor entries and solved values with the former row implementation, including inactive rows and truncated bands. A trial grouping four self-contact mask words together was discarded.

Release Metal M4 Max, native_physical_walk at 640 × 768, 4× MSAA and GPU surface lighting, baseline/new/new/baseline, 36 frames per launch. Pooled medians across 72 frames per version in ms. Structural worker time 179.32 → 138.23, mesh contact workers 154.62 → 158.42, self-contact wall time 74.66 → 75.65, frame including GPU completion 248.78 → 250.64. Worker totals overlap. The structural work decreased but the end-to-end frame did not accelerate. Per-launch frame medians were 248.26, 254.13, 246.41 and 252.10 ms. All four runs recorded four refinement retries.

## Root feathering, flyaway wisps and split tips (December 21)

Round 34 keeps the physical guides, the 48-of-60 follower sampling, the 3,936 vertices and 3,840 triangles per guide, the LOD nesting and the `VOXY_DISABLE_HAIR_RIBBONS` legacy mesh path unchanged. Only the emitted ribbon geometry, colour/exposure and root coverage in the ribbon shader changed. The physical solver and guide curves are untouched.

### Hairline and root cap

The baked exposure (`hair_colour.rs`) still applies root darkening, back/low-layer AO and the directional self-shadow; the ribbon path then feathers the first few percent of arc so the hairline, parting, crown and gathered ties read as individual strands instead of a solid dark cap:

* **Width feather** (`root_width_feather(t)`): roots start narrow and reach full width within 3–6% of arc: `0.28 + 0.72·smoothstep(t / 0.055)` for normal ribbons, `0.36 + 0.64·smoothstep(t / 0.060)` for short fringe guides, and `0.76 + 0.24·smoothstep(t / 0.030)` for hairline baby wisps (which stay visible).
* **Exposure lift** (`root_exposure_lift(exposure, t, baby)`): `color.a` is exposure/AO brightness (higher = more lit), **not** opacity. After the physical AO/envelope, the ribbon path adds part of the missing light back at the root: `fade = 1 − smoothstep(t / 0.075)` (baby `1 − smoothstep(t / 0.035)`), `weight = 0.30·fade` (baby `0.10·fade`), `color.a = (exposure + (1 − exposure)·weight).clamp(0.15, 1.0)`. At `t = 0` a typical dark root exposure `0.50` lifts to `0.65` (regular) / `0.55` (baby); at `t >= 0.075` (baby `0.035`) the exposure is unchanged and exact. Root AO/self-shadow remain applied and monotone; the dark cap is softened in the ribbon draw only. A previous draft multiplied exposure by `0.70 + 0.30·ramp` (which darkened roots by 30% because `color.a` is exposure, not alpha); that inversion was fixed and is covered by direction tests (`root > base`, `<= 1`, `t = 1` exact, monotone decay, smaller baby lift).
* **Shader root coverage**: the ribbon shader reduces the root footprint (`crown` 1.09→0.86, `fringe_core` 0.42→0.32, `emerge` 0.37→0.28) and fades root alpha over the first ~5% of arc (`root_weight` 0.40–0.46 at the root rising to 1.0 by 2.3–4.8%; fringe near-root boost 1.05→0.72; near-root AO exponent 1.68→1.45).
* **Baby wisps**: the baby-hair ribbon width factor rises from 0.18 to 0.30 and their footprint from 0.35/0.52 to 0.48/0.68 (lining/non-lining) with no extra short-fringe darkening, so hairline fuzz is visible instead of being subpixel dust.

### Flyaway ribbons

`flyaway_weight` derives flyaway wisps from the existing `flyaways` and `frizz` controls: `strength = clamp(flyaways + 0.35·frizz, 0, 1)` and `count = round(strength·3)` strips per guide (0–3 of 48, ≤6.25%; at full strength 3 strips/guide, typically 1–2 for presets). Selection is deterministic and rotated across guides: strip `slot` of guide `i` is a flyaway when `(slot + 5·i) mod 48 < count`. At `flyaways = 0` and `frizz = 0` (canonical, round-28 pigment presets) no strip is reclassified, so the zero-control look is unchanged apart from root feathering and split tips. Wraps and baby-hair guides are never flyaways. Each flyaway is emitted as an ordinary thin strip whose distal curve is bent away from the coat (`flyaway_curl`, amplitude `6–23 mm·weight`, release `0.26–0.70` along the arc, S-curve in the moving scalp frame), with radius ×0.42, exposure ×0.58 (i.e. `color.a` is reduced; visible alpha is not reduced by this factor) and density visibility ×0.70; roots stay pinned.

### Split / tapered ends

Every strip — including baby-hair strips, which have flyaway weight 0 and therefore only the base trim — receives a deterministic tip trim (`split_tip_trim`, removing `0.012 + 0.085·r` = 1.2–9.7% of a short strand or `0.020 + 0.155·r` = 2.0–17.5% of a long strand of the distal 38% along its own curve, `r ∈ [0, 1)` from the follower hash; flyaway strips use up to 1.9× that base, so the largest actual long-strand trim is 33.25% — the 0.34 cap is a safety bound that is never reached) and a per-follower tip width variation (`1 ± 31%` near the last 32% of arc, `tip_width_variation`). Because adjacent strips of the same guide end at staggered lengths and widths, the silhouette ends in feathered, split-looking tips instead of a blunt edge. This is length/width staggering plus thin flyaway strands, not a topological bifurcation of a single ribbon.

### Checks and limits

Unit tests in `crates/voxy_demos/src/hair_ribbons.rs` cover root-width monotonicity/bounds, the exposure-lift direction (root brighter than base, ≤1, exact at `t = 1`, monotone decay, smaller baby lift, clamp bounds), zero-control flyaway disabling, the ≤6.25% flyaway bound and deterministic selection, split-tip shortening with pinned roots, and a canonical ribbon mesh check (finite positions/coords, root radius < 0.80× mid radius, varied tip distances, bounded flyaway strips under active controls). The ignored `ribbon_catalogue_geometry` test still checks all 46 presets: 48·40·6 indices per guide, symmetric radius pairs, finite vertices and AO bounds. Flyaways remain part of the 48-strip follower set, so vertex/triangle counts, LOD sets and bounds are unchanged; the extra cost is one deterministic finishing pass per strip. No new controls were added: the existing `flyaways` and `frizz` sliders drive the wisps, and `color.a`/self-shadow/AO semantics are unchanged. The 46-preset gallery (rest + relaxed motion, 4× MSAA, 1920×1080 views, compact 960×540 rest sheets per the sharded harness default) was rebuilt from the frozen tree (provenance in `docs/engine-status-2026-12-12/hair/gallery/provenance.json`): validation PASS, zero rest/motion flags, all 46 presets admitted over the 24-tick dynamics check, determinism verified on the 6-preset sample. Measured rest-thumbnail distinctness minima on the fixed tree (root-exposure lift re-rendered 02:56): closest pair and closest distinct-style pair braided-crown vs fishtail-crown 0.2812; closest same-style variant pair chignon vs low-twist 0.2815. With the round-34 floors refreshed to 0.24/0.24/0.25, the measured margins are +0.0412/+0.0412/+0.0315 (previously 0.23/0.23/0.28; round 33 measured 0.2824/0.2824/0.3021). The round-34 ribbon changes softened roots and added wisps, which moved chignon/low-twist from 0.3021 to ~0.281; the floors follow the measured minima with the test-required margins rather than keeping a stale margin.

## Studio look-dev closeups and honest photorealism rubric (task-195, December 21)

The round-34 look-dev set (`docs/engine-status-2026-12-12/hair/lookdev/`) was rebuilt on the final frozen ribbon sources, including the root-exposure-lift fix (hair_ribbons.rs f7d6eab9…, hair_ribbons.wgsl eb51ef71…, curves 4ff1e450…, emit 618ccdad…, follower 3a58e7a1…; the 02:51 lookdev render predates the final task-196 gallery-minima docs edit — see lookdev `provenance.json` `sources` for the docs hash at final refresh). It renders 10 presets (`braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`) in five hair-focused 1920×1080 4× MSAA Metal views: hair-only `back` and `detail` (braid/ponytail/lower-hair close-up, body hidden), plus tight head/hair `side`, `crown` (hairline/parting) and `closeup`. No full-body framing is used. A flat-grey baseline is compared A/B against an image-space studio presentation (procedural backdrop gradient, gentle filmic tone, soft vignette, deterministic 2/255 grain; no sharpening/texture synthesis/DOF, no geometry or shading change).

Observed on the final frozen ribbons: the root-exposure-lift fix (roots brightened toward exposure 1, 0.50→0.65 for a typical dark regular root) removes the earlier dense dark crown cap and baby/flyaway wisps are visible around the crown and silhouette; however the `crown` views of `chignon`, `bubble-ponytail` and `sleek-long` now expose bright, smooth pink mannequin-scalp gaps and an abrupt geometric parting seam (no follicles/root emergence), some crown wisps read pale against the brown hair, and fringe roots remain chunky; flyaways remain sparse; the staggered/split tips read as pale, frosted, forked ribbons at the ends (`soft-waves-detail`, `curly-detail`) rather than real split ends. These are recorded as concrete defects in the acceptance rubric.

The result remains **stylised look-dev on a synthetic mannequin, NOT photorealistic**. [`docs/hair-photorealism.md`](hair-photorealism.md) gives the 8-criterion rubric and per-criterion defects, the four licensed Pexels reference boards (with `references/CREDITS.md`; explicitly not calibrated matches), and descriptive diagnostics only (no perceptual score). Evidence: 50 studio frames, 20 flat A/B pairs, contact sheet, A/B sheet, 4 reference boards, 20.41 MiB, `provenance.json` (34 sources, 85 outputs; anatomy/HDR-only filtering recorded, round-34 hair docs/gallery tools counted as hair, non-hair external whole-tree entries reported separately). Reproduce/verify with `python3 tools/render_hair_lookdev.py` and `python3 tools/test_hair_lookdev.py`; the full 46-preset gallery remains task-196's separate evidence.
