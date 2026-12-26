// Generated anatomical eye: an opaque sclera and a corneal carrier that traces the
// refracted view ray to the iris plane. Optics run in eye-local metres (+Z along
// the gaze, +Y up) from the material-coordinate stream; the per-draw quaternion
// at location 4 rotates world directions into that frame.
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32>, world: mat4x4<f32>, viewport: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

// >>> EYE CONSTANTS (rewritten by female_generated_eyes::GeneratedEyes::shader)
const GLOBE_RADIUS: f32 = 0.011;
const CORNEA_RADIUS: f32 = 0.0078;
const CORNEA_CENTER_Z: f32 = 0.0041823;
const IRIS_RADIUS: f32 = 0.0059;
const IRIS_Z: f32 = 0.0091345;
const PUPIL_REST: f32 = 0.00175;
const EYE_DIRECTIONAL: f32 = 0.0;
// <<< EYE CONSTANTS

// Studio sources shared with the skin: the same key and fill axes and the same
// 0.2 ambient + 0.6 key + 0.2 fill split of diffuse irradiance.
const KEY_AXIS: vec3<f32> = vec3<f32>(-0.5, 0.7, 1.0);
const FILL_AXIS: vec3<f32> = vec3<f32>(0.8, 0.2, 0.5);
const KEY_RADIANCE: vec3<f32> = vec3<f32>(46.0, 44.6, 42.3);
const FILL_RADIANCE: vec3<f32> = vec3<f32>(8.0, 8.8, 10.0);
// Keratometric index: one refraction standing in for both corneal surfaces.
const CORNEA_IOR: f32 = 1.3375;
const SCLERA_TONE: vec3<f32> = vec3<f32>(1.0, 0.985, 0.965);
const LIMBAL_TISSUE: vec3<f32> = vec3<f32>(0.040, 0.047, 0.052);
const SKIN_BOUNCE: vec3<f32> = vec3<f32>(0.52, 0.40, 0.34);

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) visibility: vec4<f32>,
    @location(3) local: vec3<f32>,
    @location(4) @interpolate(flat) frame: vec4<f32>,
    // The transform uniform is bound to the vertex stage only.
    @location(2) to_camera: vec3<f32>,
}

@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>, @location(4) frame: vec4<f32>,
    @location(5) local: vec3<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.position = transform.mvp * vec4<f32>(position, 1.0);
    out.uv = uv;
    out.visibility = color;
    out.local = local;
    out.frame = frame;
    out.to_camera = transform.camera.xyz - position;
    return out;
}

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn dielectric_fresnel(cosine: f32, ior: f32) -> f32 {
    let c = clamp(cosine, 0.0001, 1.0);
    let transmitted = sqrt(max(1.0 - (1.0 - c * c) / (ior * ior), 0.0));
    let rs = (c - ior * transmitted) / max(c + ior * transmitted, 0.0001);
    let rp = (ior * c - transmitted) / max(ior * c + transmitted, 0.0001);
    return clamp(0.5 * (rs * rs + rp * rp), 0.0, 1.0);
}

// The scene texture ABI is sRGB; the data panel must recover its linear bytes.
fn linear_bytes(rgb: vec3<f32>) -> vec3<f32> {
    return select(rgb * 12.92, 1.055 * pow(rgb, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055),
        rgb > vec3<f32>(0.0031308));
}

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.3183099 + vec3<f32>(0.71, 0.113, 0.419)) * 17.0;
    return fract(q.x * q.y * q.z * (q.x + q.y + q.z));
}

fn value_noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash(cell), hash(cell + vec3<f32>(1.0, 0.0, 0.0)), w.x);
    let x10 = mix(hash(cell + vec3<f32>(0.0, 1.0, 0.0)), hash(cell + vec3<f32>(1.0, 1.0, 0.0)), w.x);
    let x01 = mix(hash(cell + vec3<f32>(0.0, 0.0, 1.0)), hash(cell + vec3<f32>(1.0, 0.0, 1.0)), w.x);
    let x11 = mix(hash(cell + vec3<f32>(0.0, 1.0, 1.0)), hash(cell + vec3<f32>(1.0, 1.0, 1.0)), w.x);
    return mix(mix(x00, x10, w.y), mix(x01, x11, w.y), w.z);
}

// Rounded rectangular emitter seen along `direction`; `blur` widens its edge.
fn softbox(direction: vec3<f32>, axis: vec3<f32>, half_size: vec2<f32>, blur: f32) -> f32 {
    let forward = dot(direction, axis);
    if forward <= 0.0 { return 0.0; }
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), axis));
    let up = cross(axis, right);
    let p = vec2<f32>(dot(direction, right), dot(direction, up)) / forward;
    let corner = min(half_size.x, half_size.y) * 0.55;
    let q = abs(p) - half_size + vec2<f32>(corner);
    let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - corner;
    return 1.0 - smoothstep(-blur, blur, distance);
}

// Mirror image of the studio in a wet surface. `gloss` is 1 for the cornea and 0
// for the conjunctiva, whose rougher film spreads each source and dims it.
// `visibility` holds the traced key, fill and ambient openness at the surface.
fn studio(direction: vec3<f32>, gloss: f32, visibility: vec3<f32>) -> vec3<f32> {
    let key = normalize(KEY_AXIS);
    let fill = normalize(FILL_AXIS);
    // The key matches the 0.22 rad source that casts the traced shadows.
    let key_size = mix(vec2<f32>(0.200, 0.200), vec2<f32>(0.060, 0.060), EYE_DIRECTIONAL);
    let fill_size = mix(vec2<f32>(0.050, 0.160), vec2<f32>(0.020, 0.055), EYE_DIRECTIONAL);
    let blur = mix(0.110, 0.010, gloss);
    let energy = mix(0.085, 1.0, gloss * gloss);
    let horizon = smoothstep(-0.55, 0.40, direction.y);
    let room = mix(vec3<f32>(0.200, 0.135, 0.105), vec3<f32>(0.030, 0.036, 0.046), horizon);
    return (KEY_RADIANCE * softbox(direction, key, key_size, blur) * visibility.x
        + FILL_RADIANCE * softbox(direction, fill, fill_size, blur) * visibility.y) * energy
        + room * visibility.z;
}

fn wrapped(cosine: f32, amount: f32) -> f32 {
    return max((cosine + amount) / (1.0 + amount), 0.0);
}

fn shade(in: VertexOutput) -> vec3<f32> {
    let to_local = in.frame;
    let to_world = vec4<f32>(-to_local.xyz, to_local.w);
    let p = in.local;
    let is_sclera = in.visibility.a > 0.5;
    let flip = select(1.0, -1.0, in.visibility.a > 0.125 && in.visibility.a <= 0.5);
    let view = normalize(rotate(to_local, in.to_camera));
    let key = rotate(to_local, normalize(KEY_AXIS));
    let fill = rotate(to_local, normalize(FILL_AXIS));
    let globe_normal = normalize(p);
    let cornea_normal = normalize(p - vec3<f32>(0.0, 0.0, CORNEA_CENTER_Z));

    // Refracted view ray to the iris plane. Evaluated for every fragment so that
    // the texture footprint below is taken in uniform control flow.
    let inside = refract(-view, cornea_normal, 1.0 / CORNEA_IOR);
    let hit = p.xy + inside.xy * ((IRIS_Z - p.z) / min(inside.z, -0.0001));
    let radius = length(hit);
    let angle = atan2(hit.y, hit.x + 0.0000001);
    // The pupil margin is never a perfect circle.
    let pupil = clamp(in.uv.x * 0.001, 0.0008, 0.0045)
        * (1.0 + 0.016 * sin(angle * 3.0 + 1.3) + 0.010 * sin(angle * 7.0 + 4.1)
            + 0.005 * sin(angle * 13.0 + 0.4));
    // The stroma stretches between a moving pupil margin and a fixed limbus.
    let stretched = PUPIL_REST + (radius - pupil) * (IRIS_RADIUS - PUPIL_REST) / (IRIS_RADIUS - pupil);
    let rest_radius = clamp(select(stretched, radius * PUPIL_REST / pupil, radius < pupil),
        0.0, IRIS_RADIUS * 0.975);
    let rest = hit * (rest_radius / max(radius, 0.0000001));
    let iris_uv = vec2<f32>(0.5 + rest.x / (2.0 * IRIS_RADIUS), 0.5 - flip * rest.y / (2.0 * IRIS_RADIUS));
    let color_uv = select(vec2<f32>(iris_uv.x * 0.5, iris_uv.y), in.uv, is_sclera);
    let data_uv = select(vec2<f32>(0.5 + iris_uv.x * 0.5, iris_uv.y), in.uv, is_sclera);
    let size = vec2<f32>(textureDimensions(image));
    let footprint = max(length(dpdx(color_uv) * size), length(dpdy(color_uv) * size));
    // Coarse iris levels would average pigment with the data panel beside it.
    let level = clamp(log2(max(footprint, 1.0)), 0.0, select(3.0, 9.0, is_sclera));
    let pupil_edge = max(fwidth(radius), 0.00002);
    let texel = textureSampleLevel(image, image_sampler, color_uv, level).rgb;
    let detail = linear_bytes(textureSampleLevel(image, image_sampler, data_uv, level).rgb);

    let key_visibility = in.visibility.x;
    let fill_visibility = in.visibility.y;
    let openness = in.visibility.z;
    let reflection_visibility = vec3<f32>(key_visibility, fill_visibility, openness);
    // Light that the lids block is partly returned by the surrounding skin.
    let ambient = 0.2 * mix(SKIN_BOUNCE, vec3<f32>(1.0), openness);

    // One normal field across the corneoscleral junction: each side leans halfway
    // to the other sphere, so reflections sweep over the sulcus without a crease.
    let limbus_angle = asin(IRIS_RADIUS / GLOBE_RADIUS);
    let arc = max(acos(clamp(globe_normal.z, -1.0, 1.0)) - limbus_angle, 0.0) * GLOBE_RADIUS;
    let surface_radius = length(p.xy);
    let junction = select(smoothstep(0.88 * IRIS_RADIUS, IRIS_RADIUS, surface_radius),
        1.0 - smoothstep(0.0, 0.0008, arc), is_sclera);
    let optical_normal = normalize(mix(select(cornea_normal, globe_normal, is_sclera),
        normalize(cornea_normal + globe_normal), junction));
    let gloss = mix(select(1.0, 0.55, is_sclera), 0.775, junction);
    // Direct light also loses the part of each source that the socket hides.
    let socket = mix(0.72, 1.0, openness);
    let surface_light = ambient
        + (0.6 * wrapped(dot(optical_normal, key), 0.30) * key_visibility
            + 0.2 * wrapped(dot(optical_normal, fill), 0.30) * fill_visibility) * socket;
    let limbal = LIMBAL_TISSUE * surface_light;

    var base: vec3<f32>;
    var film_normal = optical_normal;
    if is_sclera {
        // Conjunctival relief breaks the tear-film reflection into soft patches.
        let s = p * 1500.0;
        let h = value_noise(s) + 0.4 * value_noise(s * 3.7);
        let slope = vec3<f32>(
            value_noise(s + vec3<f32>(0.6, 0.0, 0.0)) + 0.4 * value_noise((s + vec3<f32>(0.6, 0.0, 0.0)) * 3.7) - h,
            value_noise(s + vec3<f32>(0.0, 0.6, 0.0)) + 0.4 * value_noise((s + vec3<f32>(0.0, 0.6, 0.0)) * 3.7) - h,
            value_noise(s + vec3<f32>(0.0, 0.0, 0.6)) + 0.4 * value_noise((s + vec3<f32>(0.0, 0.0, 0.6)) * 3.7) - h);
        film_normal = normalize(optical_normal
            - (slope - optical_normal * dot(slope, optical_normal)) * 0.16 * (1.0 - junction));
        // Sclera thins toward the cornea and lets the dark uvea show through.
        let translucency = 1.0 - smoothstep(0.0, 0.0024, arc);
        let tissue = texel * SCLERA_TONE * mix(vec3<f32>(1.0), vec3<f32>(0.80, 0.85, 0.90), translucency);
        base = mix(tissue * surface_light, limbal, pow(junction, 1.4));
    } else {
        // Light through the cornea: bent toward the axis and gathered on the far side.
        let above = normalize(vec3<f32>(hit, sqrt(max(CORNEA_RADIUS * CORNEA_RADIUS - radius * radius, 0.00000001))));
        let radial = hit / max(radius, 0.0000001);
        let relief = detail.xy * 2.0 - vec2<f32>(1.0);
        // The iris rises toward the pupil over the lens.
        let iris_normal = normalize(vec3<f32>(relief.x + radial.x * 0.16,
            -flip * relief.y + radial.y * 0.16, 1.0));
        let key_cosine = dot(above, key);
        let fill_cosine = dot(above, fill);
        let key_inside = -refract(-key, above, 1.0 / CORNEA_IOR);
        let fill_inside = -refract(-fill, above, 1.0 / CORNEA_IOR);
        let key_term = max(dot(iris_normal, key_inside), 0.0) * step(0.0, key_cosine)
            * (1.0 - dielectric_fresnel(key_cosine, CORNEA_IOR));
        let fill_term = max(dot(iris_normal, fill_inside), 0.0) * step(0.0, fill_cosine)
            * (1.0 - dielectric_fresnel(fill_cosine, CORNEA_IOR));
        let lateral = key.xy / max(length(key.xy), 0.0001);
        let side = dot(radial, lateral);
        let outer = smoothstep(0.40 * IRIS_RADIUS, IRIS_RADIUS, radius);
        let caustic = 1.0 + length(key.xy) * outer * (0.60 * max(-side, 0.0) - 0.50 * max(side, 0.0));
        let iris_light = ambient * detail.z
            + (0.6 * key_term * caustic * key_visibility + 0.2 * fill_term * fill_visibility) * socket;
        // The pigmented pupillary ruff moves with dilation. Filter its width
        // in metres and fade the darkening as it becomes subpixel.
        let ruff_width = 0.00017;
        let ruff = (1.0 - smoothstep(0.0, ruff_width + pupil_edge, abs(radius - pupil)))
            * ruff_width / (ruff_width + pupil_edge);
        let rim = smoothstep(0.82 * IRIS_RADIUS, IRIS_RADIUS, rest_radius);
        var iris = texel * iris_light * (1.0 - 0.64 * ruff) * (1.0 - 0.32 * rim);
        iris = mix(vec3<f32>(0.0030, 0.0033, 0.0040), iris, smoothstep(pupil - pupil_edge, pupil + pupil_edge, radius));
        // Past the iris root the ray meets the scleral spur; the limbus hides it.
        let root = max(smoothstep(0.955 * IRIS_RADIUS, 1.01 * IRIS_RADIUS, radius),
            smoothstep(0.93 * IRIS_RADIUS, IRIS_RADIUS, surface_radius));
        base = mix(iris, limbal, root);
    }

    let fresnel = min(dielectric_fresnel(dot(film_normal, view), mix(1.336, 1.376, gloss)),
        mix(0.45, 1.0, gloss));
    let reflected = rotate(to_world, reflect(-view, film_normal));
    return base * (1.0 - fresnel) + studio(reflected, gloss, reflection_visibility) * fresnel;
}

@fragment fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(in), 1.0);
}

@fragment fn fs_solid_opaque(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(in), 1.0);
}
