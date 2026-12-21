// Material coordinates carry signed radius, signed footprint factor and local visibility.
// Vertex normals carry the smooth root-to-tip derivative for this pipeline.
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32>, world: mat4x4<f32>, viewport: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
struct Output {
 @location(6) @interpolate(perspective,centroid) radial: vec2<f32>,
 @location(5) @interpolate(flat) fringe:f32,
 @builtin(position) position: vec4<f32>,
 @location(0) @interpolate(perspective, centroid) color: vec4<f32>,
 @location(1) @interpolate(perspective, centroid) tangent: vec3<f32>,
 @location(2) view: vec3<f32>,
 @location(4) @interpolate(perspective, centroid) coverage: f32,
 @location(3) @interpolate(perspective, centroid) params: vec3<f32>,
}
@vertex fn vs_main(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>,
 @location(2) color: vec4<f32>, @location(3) tangent: vec3<f32>, @location(5) coord:vec3<f32>) -> Output {
 var out: Output;
 let local_view = transform.camera.xyz-p;
 let axis = hair_unit(cross(tangent,local_view));
 out.view = (transform.world*vec4<f32>(local_view,0.0)).xyz;
 // Project the local diameter. Give thin tips a raster footprint and
 // attenuate by area ratio with partial compensation for depth rejection.
 let center = transform.mvp*vec4<f32>(p,1.0);
 // Rigid grooms can draw nested index sets from the same vertex buffer.
 // Compensate strip width only for the missing samples in that buffer.
 let width = clamp(transform.viewport.z,1.0,16.0);
 let offset = transform.mvp*vec4<f32>(axis*(coord.x*width),0.0);
 let w = max(1e-5,abs(center.w));
 let diameter = length((offset.xy-center.xy*offset.w/w)*transform.viewport.xy)/w;
 let fringe = abs(coord.y)<0.60;
 let gathered=abs(coord.y)<0.80 && !fringe;
 let undercoat=abs(coord.y)<0.40;
 let fringe_core=select(0.32,0.88,undercoat)*(1.0-smoothstep(0.40,0.91,uv.y));
 let crown=select(0.30,0.86,abs(coord.y)<0.70)*(1.-smoothstep(0.050,0.17,uv.y));
 let core=select(select(0.0,crown,gathered),fringe_core,fringe);
 let emerge=select(1.0,0.28+0.72*smoothstep(0.0,0.052,uv.y),gathered);
 let floor_px = (mix(1.08, 0.69, smoothstep(0.60,1.0,uv.y)) + 1.24*core)*emerge;
 let support=diameter*mix(1.0,1.12,core)+mix(0.12,0.19,core);
 let scale = clamp(max(floor_px,support)/max(0.0001,diameter),1.0,21.0);
 out.position = center+offset*scale;
 let r = diameter*0.5;
 out.radial = vec2<f32>(r,sign(coord.y)*scale*r);
 // Integrate the footprint across a pixel. Only the outer strands near
 // the ends are truly isolated.
 let tip=smoothstep(0.58,0.95,uv.y);
 out.coverage = pow(1.0/scale,mix(select(0.39,0.19,undercoat),0.72,tip));
 out.tangent=(transform.world*vec4<f32>(tangent,0.0)).xyz;
 out.color=color;
 out.fringe=select(select(0.0,-1.0,gathered), select(0.55,1.0,undercoat),fringe);
 // Average the cylinder over the projected pixel footprint even
 // where the strand is just wide enough to avoid expansion.
 let resolved = smoothstep(0.42,1.85,diameter);
 out.params=vec3<f32>(uv.y,sign(coord.y)*mix(0.16,1.0,resolved),coord.z);
 // A fringe spans many pixel samples across nearby short guides. Suppress
 // azimuthal sparkle by averaging the reflected energy over the cylinder.
 if abs(coord.y)<0.60 {
    out.params.y *= 0.21;
    out.params.z = mix(coord.z,0.58,0.32);
 }
 return out;
}
// Round-45 tonal realism: analytic soft area-light key + studio ambient.
// The key is integrated over a 9-point analytic softbox (centre + 8 ring
// directions at 45 deg in a ~10.8 deg cone (tan 0.19), equal 1/9 weights = energy-normalised
// average of hair_shade). Still an analytic approximation: no HDRI, no
// shadow maps, no GI / strand self-shadow; constants live in the shader.
const HAIR_AREA_KEY_CONE: f32 = 0.190; // tan(10.8 deg) ring half-angle
const HAIR_AREA_SAMPLES: u32 = 9u;
const HAIR_AREA_KEY_GAIN: f32 = 1.22; // energy tune vs single-key v11
const HAIR_SHEEN_W1: f32 = 0.048; // widened rim/side sheen (was 0.027)
const HAIR_SHEEN_W2: f32 = 0.072; // widened (was 0.045)
const HAIR_SHEEN_G1: f32 = 0.64; // energy-equivalent peak (was 0.52)
const HAIR_SHEEN_G2: f32 = 0.60; // energy-equivalent peak (was 0.48)
const HAIR_STUDIO_AMBIENT_GAIN: f32 = 0.318; // cool top-back + warm bounce
const HAIR_SCATTER_GAIN: f32 = 0.607; // deeper buried-layer valleys
const HAIR_VIS_FLOOR: f32 = 0.246; // round-52: was 0.42: deepen low-visibility valleys
const HAIR_SHADOW_POWER: f32 = 1.895; // round-52: was 1.22; >1 deepens occluded strands only
// Round-51 bounded contrast/dynamic-range calibration (toward the round-50 reference
// gap: render contrast ~half reference, dark/bright shares low): deepen low-visibility
// shadows via floor/power only, lift the highlight top via key/sheen + a soft top-end
// lift gated above ~0.24; mid/low tones below the knee are untouched. Shader-only, no
// global post, no exposure change. Clip/black-run guards: see docs Round-51.
// Round-52: the top-end lift is **arc/end/rootlet-gated** (round-51's broad lift
// brightened the wolf-cut parting/scalp band into the pink class). Roots/parting
// (arc < ~0.22, rootlet, fringe) get NO lift; exposed mid-lengths/ends (arc up to
// 1) get a stronger lift plus a tight high-peak glint on the brightest exposed
// strands. Shader-only; no post/geometry. See docs Round-52.
const HAIR_HIGHLIGHT_LIFT: f32 = 1.13; // end-gated top lift (smoothstep .03..14 of linear strand luma)
const HAIR_END_GLINT: f32 = 3.30; // tight high-peak glint on exposed bright mid/ends
const HAIR_END_ARC_START: f32 = 0.29; // arc gate start (roots excluded)
const HAIR_END_ARC_FULL: f32 = 0.63; // arc gate full
const HAIR_CHROMA_NUDGE: f32 = 1.140; // small in-shader saturation nudge (round-51 sat drift −4%)
const HAIR_HIGHLIGHT_DESAT: f32 = 0.55;
// Round-52 hotfix: soft in-shader highlight rolloff/shoulder. The v19 arc/end lift +
// glint pushed chignon macro-end/back highlights above display .90 (hair-mask clip
// >.90 23→77,584 px = 0.318%). Compress strand linear luma above HAIR_ROLL_KNEE
// smoothly toward HAIR_ROLL_KNEE+HAIR_ROLL_WIDTH (hard-ish asymptote) so peak
// display luma stays below ~.90 while mid/high tones (<knee) and bright>.65 are kept.
const HAIR_ROLL_KNEE: f32 = 0.46;
const HAIR_ROLL_WIDTH: f32 = 0.14;
// Round-52 hotfix: mild in-shader upper-mid/highlight gain (above pivot 0.13 linear, ×1.04)
// applied after the highlight lift/chroma nudge — raises p95/p99 & macro contrast while
// leaving the deep shadows/p05/dark guard untouched. No global post change.
const HAIR_MID_PIVOT: f32 = 0.08;
const HAIR_MID_GAIN: f32 = 1.07; // whitening of the strongest lifted end highlights (drops warm-pink class on short parting strands)
// Round-48 translucency & multiple-scattering approximation (analytic only:
// no ray-traced transport / HDRI / strand self-shadow). Constants in shader.
const HAIR_FWD_TRANSMIT_GAIN: f32 = 0.42; // coloured forward transmission (key+rim)
const HAIR_FWD_WARM: vec3<f32> = vec3<f32>(1.0, 0.84, 0.70); // warm pigment filter
const HAIR_FWD_WARM_LUMA: f32 = 0.8639; // dot(warm, Rec.709): luminance-normalised
const HAIR_MS_WRAP_GAIN: f32 = 0.334; // deep-shadow multiple-scattering wrap
const HAIR_MS_WRAP_COLOUR: vec3<f32> = vec3<f32>(0.78, 0.90, 1.02);

fn hair_soft_key_area(
    t: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    pigment: vec3<f32>,
    exposure: f32,
    arc: f32,
    key_center: vec3<f32>,
) -> vec3<f32> {
    let u = hair_unit(cross(key_center, vec3<f32>(0.31, 0.57, 0.76)));
    let w = cross(key_center, u);
    var total = hair_shade(t, n, key_center, v, pigment, exposure, arc);
    for (var i: u32 = 1u; i < HAIR_AREA_SAMPLES; i = i + 1u) {
        let a = f32(i - 1u) * 0.78539816; // 45 deg steps around the cone (8 ring samples)
        let dir = hair_unit(
            key_center + (u * cos(a) + w * sin(a)) * HAIR_AREA_KEY_CONE
        );
        total += hair_shade(t, n, dir, v, pigment, exposure, arc);
    }
    return total * (HAIR_AREA_KEY_GAIN / f32(HAIR_AREA_SAMPLES));
}

@fragment fn fs_main(in:Output)->@location(0) vec4<f32> {
 let fringe=max(in.fringe,0.0);
 let arc=in.params.x;
 let root_weight=select(0.46+0.54*smoothstep(0.0,0.048,arc),0.40+0.60*smoothstep(0.0,0.023,arc),in.fringe<0.);
 let radius=max(in.radial.x,1e-5);
 let lat=clamp(in.radial.y/radius,-1.0,1.0);
 let area=clamp(min(2.0*radius,radius+0.5-abs(in.radial.y)),0.0,1.0);
 let front=mix(in.coverage,area,0.15*(1.0-fringe));
 let near_root=1.0-smoothstep(0.065,0.29,arc);
 // Round-38 soft tip: fade true alpha/coverage over the last 10% of arc
 // (1 at <=0.90, 0.15 at the tip) so macro ends fade softly instead of
 // reading as clipped rectangles/stacked tabs; geometric taper and tip_dim
 // stay coordinated with it.
 let tip_alpha=1.0-0.85*smoothstep(0.90,1.0,arc);
 let alpha0=(1.0-(1.0-front)*exp(-(0.79+0.72*fringe+1.45*near_root)*front*(1.0-smoothstep(0.52,0.86,arc))))*root_weight*tip_alpha;
 // Round-35 multi-filament breakup. The seed hashes ONLY the rest pigment
 // (`color.rgb`), never the pose-dependent visibility (`params.z`) or time:
 // the pattern therefore stays identical across poses/frames. The lateral
 // coordinate is the signed radial position across the strip. Sub-fibres are
 // fixed per fringe/gathered/default category so the count cannot pop along
 // the arc.
 let seed=fract(sin(dot(in.color.rgb*vec3<f32>(127.1,311.7,74.7)+vec3<f32>(0.0,3.73,7.17),vec3<f32>(12.9898,78.233,37.719)))*43758.5453);
 let rootlet=1.0-smoothstep(0.010,0.085,arc);
 // Round-38 braid definition: gathered/braid strips use SIX sub-fibres (was
 // 4) with a wider phase offset, stronger lane modulation, a per-filament
 // lobe-width wobble, deeper lane gaps and larger per-filament highlight
 // variation. Fringe stays 2, default 3; topology/vertices are unchanged.
 let nf=select(select(3.0,6.0,in.fringe<0.0),2.0,in.fringe>0.5);
 let gathered_lane=select(0.0,1.0,in.fringe<0.0);
 let band=clamp((lat*0.5+0.5)*nf+(seed-0.5)*mix(0.62,1.05,gathered_lane),0.0,nf-0.0001);
 let k=floor(band);
 let f=fract(band);
 let fh=fract(sin((k*1.7+seed*13.1+1.0)*12.9898)*43758.5453);
 let fh2=fract(sin((k*2.3+seed*7.7+2.1)*45.164)*24634.63);
 let inner_base=min(mix(0.13,0.24,rootlet)*mix(1.0,1.28,gathered_lane),0.30);
 let inner=clamp(inner_base+(fh-0.5)*0.06,0.08,0.33);
 let span=inner-inner*0.30;
 let lobe=smoothstep(inner*0.30,inner,f)*(1.0-smoothstep(1.0-inner,1.0-inner*0.30,f));
 let gap_depth=mix(mix(0.55,0.66,gathered_lane),0.97,rootlet);
 let sub_mask=mix(1.0,lobe,gap_depth);
 let edge_fade=1.0-smoothstep(0.82+0.12*seed,1.0,abs(lat))*mix(0.72,0.94,rootlet);
 let alpha=alpha0*sub_mask*edge_fade;
 // Per-filament exposure/tint/tangent/normal jitter. Gathered strips get a
 // wider range so six sub-fibres separate as fine strands rather than a rope.
 let exp_lo=select(0.84,0.78,in.fringe<0.0);
 let exp_hi=select(1.10,1.14,in.fringe<0.0);
 let exposure=clamp(in.color.a*mix(exp_lo,exp_hi,fh)*mix(1.0,0.82+0.14*fh,rootlet*0.75),0.15,1.0);
 let tint_amp=select(0.20,0.30,in.fringe<0.0);
 let base_pigment=in.color.rgb*(vec3<f32>(1.0)+vec3<f32>(fh2-0.5,(fh-0.5)*0.6,(0.5-fh2)*0.6)*tint_amp);
 // Round-49 melanin/tone variation (analytic, deterministic from the
 // existing fh/fh2/seed hashes; no new controls): class shares measured by
 // simulating the exact shader formulas over real fibre colours (316,800
 // strip samples / 950,400 lane samples, 8 presets): **4.8% strip-level
 // silver/grey ribbon strands** (`strip_h = seed`, full [0,1) range ->
 // smoothstep(0.960,0.966) = 4.8% of strips), **8.1% lane-level darker/
 // richer** (tone_h 0.848–0.912), **11.0% lane-level lighter/warmer**
 // (tone_h 0.715–0.805), remainder slight warm/cool hue scatter — plus a
 // subtle root→tip ombre and low-frequency length wave. Grey is per whole
 // ribbon fibre (sparse individual strand); dark/light are lane-level
 // sub-filaments inside a strip. No blue/green cast; cuticle/highlight/
 // exposure/visibility structure kept.
 let tone_h=fract(fh*0.731+fh2*0.197+seed*0.371+0.137);
 // Full-range strip hash: `seed` itself (the old fract(seed*0.731+0.157) only
 // spanned [0.157,0.888) and made the grey class dead code — 0 strands).
 let strip_h=seed;
 let hue_h=fract(fh2*0.613+fh*0.283+seed*0.509+0.271);
 // Silver/grey is selected at strip (whole ribbon fibre) level so a sparse
 // individual grey strand reads clearly; dark/light/hue classes remain
 // lane-level sub-filaments. Bands tuned against simulated real seeds:
 // grey 4.8% strips, dark 8.1% lanes, light 11.0% lanes.
 // Round-55: the r49 grey strip class stays as in v20/v21 (main mass grey retained;
 // grey suppression on thin/fringe/rootlet as in v21 — full grey suppression would
 // recolour a face-crossing strand and re-introduce the face max-diff regression).
 // White wisps are treated surgically on thin/fringe/rootlet strands only: partial
 // neutral-sheen/fill suppression + low-sat warm tint + reduced peak whitening below.
 // (No edge term; wisp2 = thin/fringe/rootlet only.)
 let thin_est=clamp(1.0-smoothstep(0.55,1.60,max(in.radial.x,0.0001)),0.0,1.0);
 let edge_est2=smoothstep(0.35,1.0,abs(in.radial.y)/max(in.radial.x,0.0001));
 let fringe_est=select(0.0,1.0,in.fringe>0.5);
 let wisp2=clamp(max(fringe_est,max(0.60*edge_est2,0.80*rootlet)),0.0,1.0);
 // Round-55: grey suppression on thin/fringe/rootlet as in v21 (main mass grey kept).
 let grey_supp=(1.0-smoothstep(0.12,0.80,thin_est))*(1.0-0.92*fringe_est)*(1.0-0.78*rootlet);
 let grey_w=smoothstep(0.960,0.966,strip_h)*grey_supp;
 let dark_w=smoothstep(0.848,0.854,tone_h)*(1.0-smoothstep(0.906,0.912,tone_h));
 let light_w=smoothstep(0.715,0.721,tone_h)*(1.0-smoothstep(0.799,0.805,tone_h));
 let base_luma=dot(base_pigment,vec3<f32>(0.2126,0.7152,0.0722));
 let chroma=base_pigment-vec3<f32>(base_luma);
 let grey_p=mix(base_pigment,vec3<f32>(base_luma)*vec3<f32>(1.04,1.0,0.94),0.97)*1.68;
 let rich_p=(vec3<f32>(base_luma)+chroma*1.62)*0.73;
 let light_p=(vec3<f32>(base_luma)+chroma*1.14)*vec3<f32>(1.36,1.20,1.02);
 let hue_shift=vec3<f32>(1.0)+vec3<f32>(0.18,0.03,-0.18)*(hue_h-0.5);
 let tone_pigment=mix(mix(mix(base_pigment*hue_shift,light_p,light_w),rich_p,dark_w),grey_p,grey_w)*0.955;
 let ombre=0.92+0.145*smoothstep(0.05,1.0,arc);
 let length_wave=1.0+0.045*sin(arc*8.5+seed*23.0+fh*7.0+hue_h*3.0);
 let pigment=tone_pigment*ombre*length_wave;
 let t0=hair_unit(in.tangent);
 let v=hair_unit(in.view);
 let s0=hair_unit(cross(t0,v));
 let n0=hair_unit(cross(s0,t0));
 let tj=select(1.0,1.28,in.fringe<0.0);
 let t=hair_unit(t0+s0*((fh-0.5)*0.55*tj)+n0*((fh2-0.5)*0.28*tj));
 let s=hair_unit(cross(t,v));
 let h=clamp(in.params.y+(fh2-0.5)*0.36*select(0.40,1.0,fringe>0.5)*select(1.0,1.30,in.fringe<0.0),-0.98,0.98)*mix(0.24,1.0,alpha);
 let n=hair_unit(cross(s,t)*sqrt(1.0-h*h)+s*h);
 let key=hair_unit(vec3<f32>(-0.4,0.7,0.6));
 // Two directions across the key source distribute specular energy
 // over different tangent angles. Keep the weights normalized.
 let edge=hair_unit(vec3<f32>(0.32,0.42,0.85));
 // Round-45: integrate the key over an analytic softbox (9 deterministic
 // directions at 45 deg in a ~10.8 deg cone around the old 0.83*key+0.17*edge axis),
 // energy-normalised average of hair_shade -> softer, broader key highlights.
 let base=hair_soft_key_area(t,n,v,pigment,exposure,arc,hair_unit(0.83*key+0.17*edge));
 // Broad studio fill at the back of the groom. Density attenuates
 // this lobe independently from the frontal key.
 let rim=hair_unit(HAIR_RIM_DIR);
 let half_vec=hair_unit(rim+v);
 let longitudinal=dot(t,half_vec);
 // A broad rear source reflects off the cylinder facing the light.
 // Integrate a pair of differently oriented studio lobes. Each
 // responds to the local fibre tangent, with less direct reflection
 // below the layer exposed to the rear source.
 let side = hair_unit(vec3<f32>(-0.72,0.46,-0.51));
 let secondary = dot(t,hair_unit(side+v));
 let tilt=HAIR_CUTICLE_TILT*(0.94+0.26*cos(87.0*pigment.r+47.0*pigment.b+2.6*arc));
 let s1=longitudinal-tilt;
 let s2=secondary+0.66*tilt;
 // Round-45: widen and slightly lower the ribbon sheen Gaussians (energy-
 // equivalent area) so rim/side highlights read as soft studio lobes rather
 // than hard stripes; structure (rim/fill/tip_dim) is unchanged.
 let sheen = HAIR_SHEEN_G1*exp(-s1*s1/HAIR_SHEEN_W1)*(0.45+0.55*max(dot(n,rim),0.0))
     + HAIR_SHEEN_G2*exp(-s2*s2/HAIR_SHEEN_W2)*(0.45+0.55*max(dot(n,side),0.0));
 // Round-37: reduce broad sheen at the very tips so thin ends do not glow
 // pale/frosted; the strand pigment/exposure blend is applied in emit.
 let tip_dim=1.0-0.35*smoothstep(0.76,1.0,arc);
 // Round-55: partially suppress the NEUTRAL sheen on thin/fringe/rootlet strands
 // (42% there; main mass untouched); pigment-based fill + warm fwd transmit stay.
 let sheen_w=sheen*mix(1.0,0.88,wisp2);
 let fill=HAIR_RIM_GAIN*in.params.z*max(dot(rim,v),0.0)
     * (0.23*pigment+vec3<f32>(0.223,0.197,0.172)*sheen_w*in.params.z)*tip_dim;
 let rear=max(dot(rim,v),0.0);
 let diffuse=pigment*(0.50+0.53*in.params.z)*exposure;
 // Only a fraction of the broad, pigment-filtered scattered light
 // escapes the dense inner layers. The exposed surface keeps its sheen.
 let visibility = clamp(in.params.z,0.0,1.0);
 let scatter = (1.0-visibility)*exposure*pigment*vec3<f32>(0.27,0.21,0.16)*HAIR_SCATTER_GAIN;
 // Forward scattering through partially exposed locks, attenuated
 // by buried layers. Project the incident light across the tangent.
 let across = 1.0-pow(abs(dot(t,key)),2.0);
 let transmit = max(dot(-v,key),0.0)*across*visibility;
 // Integrate the broader angular spread of the short underlayer.
 let under = fringe;
 // Integrate the reflection over the bright side of a large
 // overhead source. An exposed strand is still much brighter than
 // a buried one even when its tangent aligns with the light.
 let half_front=hair_unit(v+edge);
 let angle=dot(t,half_front);
 let turn=dot(t,hair_unit(v+key));
 let sparkle=0.45*exp(-angle*angle/0.062) + 0.55*exp(-turn*turn/0.037);
 let path=sqrt(max(0.0,exposure*visibility));
 let exposed=max(dot(v,edge),0.0)*path;
 let front_fill=exposed*(0.22*pigment+vec3<f32>(0.062,0.058,0.051)*sparkle*(1.0-0.12*wisp2))*tip_dim;
 // Round-48: coloured forward transmission through exposed thin fibres —
 // tips/ends, fringe, halo/escape edges. View-toward-light (key + rim),
 // tangent-across factor, thin-radius/edge/tip looseness and visibility;
 // warm pigment-filtered colour (pigment·(1,.84,.70), luminance-normalised),
 // energy-bounded. Still analytic: no ray-traced transport.
 let tip_fwd = smoothstep(0.74, 1.0, arc);
 let radius_px = max(in.radial.x, 0.0001);
 let thin_px = clamp(1.0 - smoothstep(0.55, 1.60, radius_px), 0.0, 1.0);
 let loose_edge = smoothstep(0.35, 1.0, abs(in.radial.y) / radius_px);
 let loose = clamp(max(tip_fwd, max(thin_px, 0.55 * loose_edge)), 0.0, 1.0);
 let across_key = 1.0 - pow(abs(dot(t, key)), 2.0);
 let across_rim = 1.0 - pow(abs(dot(t, rim)), 2.0);
 let forward_view = pow(max(dot(-v, key), 0.0), 2.0) * 0.55 * across_key
     + pow(max(dot(-v, rim), 0.0), 1.6) * 0.90 * across_rim;
 // Deep-shadow gating: transmission and MS wrap act on dark/thin strands so
 // bright parting/crown/lower/front-lit hair keeps its calibrated colour and
 // the hairline/crown pink thresholds do not shift; backlit ends still glow.
 let pre_fwd = mix(base,diffuse,0.16*rear+0.43*under)+fill+front_fill+0.15*transmit*pigment;
 let lit_luma = dot(pre_fwd, vec3<f32>(0.2126,0.7152,0.0722));
 let fwd_gate = 1.0 - 0.95 * smoothstep(0.14, 0.30, lit_luma);
 let fwd_transmit = pigment * (HAIR_FWD_WARM / HAIR_FWD_WARM_LUMA)
     * forward_view * (0.35 + 0.65 * loose)
     * (0.25 + 0.75 * visibility) * HAIR_FWD_TRANSMIT_GAIN * fwd_gate;
 let lit = pre_fwd + fwd_transmit;
 // Round-45 studio ambient gradient: cool top/back fill + warm lower bounce,
 // pigment-filtered and visibility-weighted. Small, energy-bounded term so
 // shadowed hair has depth without washing out or raising the mean.
 let up = clamp(0.5+0.5*n.y,0.0,1.0);
 let studio_ambient = pigment * exposure
     * (vec3<f32>(0.075,0.095,0.125)*smoothstep(0.30,0.95,up)
        + vec3<f32>(0.105,0.070,0.040)*(0.35+0.65*(1.0-up)))
     * (0.25+0.75*visibility) * HAIR_STUDIO_AMBIENT_GAIN;
 // Round-45: keep the softer softbox highs balanced by deeper shadowed
 // strands: low-visibility (occluded) strands are attenuated by
 // visibility^HAIR_SHADOW_POWER; exposed strands are untouched. Ambient is
 // visibility-gated so it does not flatten the darkest valleys.
 let shadow_vis=pow(clamp(visibility,0.0,1.0),HAIR_SHADOW_POWER);
 // Round-48 multiple-scattering wrap: a small pigment-filtered, rear-weighted
 // isotropic lobe gated to deep-shadow lit values, lifting the darkest
 // strands slightly without washing out highlights or shifting hue orange.
 let shadow_gate = 1.0 - smoothstep(0.02, 0.045, lit_luma);
 let rear_wrap = 0.55 + 0.45 * max(dot(n, rim), 0.0);
 let ms_wrap = pigment * exposure * HAIR_MS_WRAP_COLOUR
     * (0.55 + 0.45 * (1.0 - visibility))
     * rear_wrap * shadow_gate * HAIR_MS_WRAP_GAIN;
 let strand_lit0=lit*(HAIR_VIS_FLOOR+(1.0-HAIR_VIS_FLOOR)*shadow_vis)+scatter+studio_ambient+ms_wrap;
 // Round-52: arc/end/rootlet-gated highlight top lift + tight high-peak glint.
 // Roots/parting/scalp (arc < 0.22, rootlet, fringe) get zero lift → wolf-cut
 // parting band is not brightened; exposed mid-lengths/ends (arc→1) get the lift
 // and the brightest exposed strands get an extra tight glint for bright>.65.
 // Thin loose strands still get less (face box / halo guard).
 let sl_luma=dot(strand_lit0,vec3<f32>(0.2126,0.7152,0.0722));
 let arc_gate=smoothstep(HAIR_END_ARC_START,HAIR_END_ARC_FULL,arc);
 let glint_gate=smoothstep(0.42,0.75,arc); // Round-56: glint on LONG exposed arcs
 let end_gate=arc_gate*(1.0-0.92*rootlet)*smoothstep(0.38,0.86,visibility);
 // Round-56: glint is further gated to the MAIN MASS (1-.85*wisp2) so thin/fringe/
 // rootlet wisps get almost none of it — contrast/bright recovery must not
 // re-brighten the white wisps.
 let main_mass=1.0; // Round-56b: no main-mass gate (wisp2 narrowed instead)
 let hi_lift=1.0+(HAIR_HIGHLIGHT_LIFT*smoothstep(0.03,0.14,sl_luma)*arc_gate
     +HAIR_END_GLINT*pow(smoothstep(0.05,0.14,sl_luma),2.0)*glint_gate*main_mass)
     *(1.0-0.92*rootlet)*smoothstep(0.38,0.86,visibility)
     *(1.0-0.55*thin_px)*(1.0-0.80*smoothstep(0.4,0.8,fringe));
 let strand_lit_hi0=strand_lit0*hi_lift;
 // Round-52: whitening of the lifted end highlights. Specular/highlight peaks are
 // less saturated than diffuse hair; this also stops the lifted short parting
 // strands reading as warm "bright pink" (wolf-cut scalp band, round-51 regression).
 let hl_luma=dot(strand_lit_hi0,vec3<f32>(0.2126,0.7152,0.0722));
 // Round-54: less peak whitening/desat on thin/fringe/edge wisps (keep warm brown).
 // Round-55: less peak whitening/desat on thin/fringe/rootlet strands.
 let hl_desat=HAIR_HIGHLIGHT_DESAT*smoothstep(1.70,2.70,hi_lift)*end_gate
     *(1.0-0.20*thin_px)*(1.0-0.20*fringe_est)*(1.0-0.12*rootlet);
 let strand_lit_hi=mix(strand_lit_hi0,vec3<f32>(hl_luma),hl_desat);
 // Round-52 small chroma nudge: recover the saturation lost to round-51's
 // deeper shadows / stronger neutral key (target ~+1–2% sat, R/B near v18).
 let sl_chroma=dot(strand_lit_hi,vec3<f32>(0.2126,0.7152,0.0722));
 let strand_lit_ch0=mix(vec3<f32>(sl_chroma),strand_lit_hi,HAIR_CHROMA_NUDGE);
 // Round-53: hold R/B near v19 while the chroma nudge raises saturation (mild
 // channel balance: red −1%, blue +0.5%; luma change negligible).
 let strand_lit_ch=vec3<f32>(strand_lit_ch0.r*0.930,strand_lit_ch0.g,strand_lit_ch0.b*1.065);
 let strand_lit_lin=strand_lit_ch+max(strand_lit_ch-vec3<f32>(HAIR_MID_PIVOT),vec3<f32>(0.0))*(HAIR_MID_GAIN-1.0);
 // Round-52 hotfix soft highlight rolloff (luma-preserving chroma ratio).
 let roll_y=dot(strand_lit_lin,vec3<f32>(0.2126,0.7152,0.0722));
 let roll_d=max(roll_y-HAIR_ROLL_KNEE,0.0);
 let roll_yc=roll_y-roll_d+roll_d/(1.0+roll_d/HAIR_ROLL_WIDTH);
 let strand_lit_roll=strand_lit_lin*(roll_yc/max(roll_y,0.0001));
 // Round-55: warm light-brown tint ONLY on bright low-to-mid-sat thin/fringe/rootlet
 // pixels (the white/grey-ish wisps); brown saturated pixels & main mass untouched.
 let tm=max(strand_lit_roll.r,max(strand_lit_roll.g,strand_lit_roll.b));
 let tn=min(strand_lit_roll.r,min(strand_lit_roll.g,strand_lit_roll.b));
 let tsat=(tm-tn)/max(tm,0.0001);
 let tint_w=wisp2*smoothstep(0.008,0.050,roll_yc)*(1.0-smoothstep(0.30,0.55,tsat));
 let strand_lit=vec3<f32>(strand_lit_roll.r*(1.0+0.035*tint_w),strand_lit_roll.g*(1.0+0.006*tint_w),strand_lit_roll.b*(1.0-0.045*tint_w));
 // Root-only follicle stipple: deterministic dark specks in the gaps between
 // rootlets so crown/parting/hairline read as roots/stubble over the scalp
 // rather than a smooth pink patch or a hard seam. Zero outside the root
 // window; the rootlet mask still opens the solid band into separate fibres.
 let pore_v=arc*61.0;
 let pore_u=lat*2.7+seed*11.7;
 let pore=fract(sin((pore_u+pore_v*0.37)*12.9898+pore_v*78.233)*43758.5453);
 let stipple=smoothstep(0.48,0.84,pore)*rootlet*(1.0-sub_mask*0.65);
 let stubble_alpha=0.44*stipple;
 let coverage=alpha+stubble_alpha*(1.0-alpha);
 let stubble_lit=pigment*vec3<f32>(0.34,0.30,0.27)+vec3<f32>(0.010,0.006,0.004);
 let lit_out=(strand_lit*alpha+stubble_lit*stubble_alpha*(1.0-alpha))/max(coverage,0.0001);
 return vec4<f32>(lit_out,coverage);
}
