// Shared world-space noise and band selection for the two terrain passes.
// Keep the same coordinate system across near/far tiles and greedy quad seams.
fn hash31(p3_in: vec3<f32>) -> f32 {
    var p3 = fract(p3_in * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise_3d(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

// Camera z/w encode -pixel tolerance (full) or 1+tolerance (fast).
// A zero tolerance recovers all authored octaves. Derivatives must run
// outside data-dependent branches, before alpha testing.
fn terrain_footprint(world: vec3<f32>, mode: f32) -> f32 {
    let pixel = max(length(dpdx(world)), length(dpdy(world)));
    return pixel * select(-mode, mode - 1.0, mode > 0.5);
}

// Value noise is interpolated on a lattice. Fade the octave as its cell
// approaches a single pixel. Preserve its DC term when no longer sampled.
fn terrain_noise(p: vec3<f32>, cells: f32) -> f32 {
    if (cells >= 1.0) { return 0.5; }
    let fade = smoothstep(0.30, 1.0, cells);
    return mix(value_noise_3d(p), 0.5, fade);
}

fn terrain_fbm(p_in: vec3<f32>, cells_in: f32) -> f32 {
    var p = p_in;
    var cells = cells_in;
    var v = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i++) {
        if (cells >= 1.0) {
            // Half the sum of the remaining amplitudes.
            return v + (amp - 0.03125);
        }
        v += amp * terrain_noise(p, cells);
        p = p * 2.07 + vec3<f32>(13.1, 7.7, 19.3);
        cells *= 2.07;
        amp *= 0.5;
    }
    return v;
}

struct TerrainDetail {
    fine: f32,
    micro: f32,
    patches: f32,
    stain: f32,
    gradient: vec3<f32>,
};

// Value and three forward taps. Reuse the lattice cell and its corner
// values whenever there is no boundary between the taps on that axis.
fn terrain_taps(p: vec3<f32>, shifted: vec3<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    let value = mix(nxy0, nxy1, u.z);
    let diff = shifted - i;
    let a = diff * diff * (3.0 - 2.0 * diff);
    var x: f32;
    var y: f32;
    var z: f32;
    if (diff.x < 1.0) {
        let x0 = mix(mix(n000, n100, a.x), mix(n010, n110, a.x), u.y);
        let x1 = mix(mix(n001, n101, a.x), mix(n011, n111, a.x), u.y);
        x = mix(x0, x1, u.z);
    } else {
        x = value_noise_3d(vec3<f32>(shifted.x, p.y, p.z));
    }
    if (diff.y < 1.0) {
        y = mix(mix(nx00, nx10, a.y), mix(nx01, nx11, a.y), u.z);
    } else {
        y = value_noise_3d(vec3<f32>(p.x, shifted.y, p.z));
    }
    if (diff.z < 1.0) {
        z = mix(nxy0, nxy1, a.z);
    } else {
        z = value_noise_3d(vec3<f32>(p.x, p.y, shifted.z));
    }
    return vec4<f32>(value, x, y, z);
}

fn terrain_detail(world: vec3<f32>, pixel: f32) -> TerrainDetail {
    let patches = terrain_fbm(world * 0.42, pixel * 0.42);
    let stain = terrain_fbm(world * vec3<f32>(0.85, 2.2, 0.85), pixel * 2.2);
    let eps = 0.035;
    var cells = pixel * 6.5;
    var f = vec4<f32>(0.0);
    var m = vec4<f32>(0.5);
    var amp = 0.5;
    var p = world * 6.5;
    var shifted = p + eps;
    for (var i=0; i<4; i++) {
        if (cells >= 1.0) {
            f += amp - 0.03125;
            break;
        }
        f += amp * mix(terrain_taps(p, shifted), vec4<f32>(0.5), smoothstep(0.30, 1.0, cells));
        p = p * 2.07 + vec3<f32>(13.1, 7.7, 19.3);
        shifted = shifted * 2.07 + vec3<f32>(13.1, 7.7, 19.3);
        cells *= 2.07;
        amp *= 0.5;
    }
    if (pixel * 26.0 < 1.0) {
        m = mix(terrain_taps(world * 26.0, (world + eps * 0.25) * 26.0), m, smoothstep(0.30, 1.0, pixel * 26.0));
    }
    let gradient = ((f.yzw - f.x) + 0.32 * (m.yzw - m.x)) / eps;
    return TerrainDetail(f.x, m.x, patches, stain, gradient);
}
