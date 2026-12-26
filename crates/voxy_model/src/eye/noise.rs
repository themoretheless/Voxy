use std::f32::consts::TAU;

pub(crate) fn random01(seed: u64, index: u64) -> f32 {
    let mut value = seed.wrapping_add(index.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 40) as f32 / 16_777_216.0
}

fn smooth(value: f32) -> f32 {
    value * value * (3.0 - 2.0 * value)
}

/// Value noise on a ring. `period` is the integer number of cells in one turn.
pub(crate) fn periodic_noise(position: f32, period: u32, seed: u64) -> f32 {
    let cell = position.floor() as i64;
    let fraction = smooth(position - cell as f32);
    let wrap = |value: i64| value.rem_euclid(i64::from(period)) as u64;
    let a = random01(seed, wrap(cell));
    let b = random01(seed, wrap(cell + 1));
    a + (b - a) * fraction
}

fn hash2(seed: u64, x: i32, y: i32) -> f32 {
    let index = (x as u32 as u64) | ((y as u32 as u64) << 32);
    random01(seed, index)
}

pub(crate) fn noise2(x: f32, y: f32, seed: u64) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smooth(x - ix as f32);
    let fy = smooth(y - iy as f32);
    let a = hash2(seed, ix, iy) + (hash2(seed, ix + 1, iy) - hash2(seed, ix, iy)) * fx;
    let b = hash2(seed, ix, iy + 1) + (hash2(seed, ix + 1, iy + 1) - hash2(seed, ix, iy + 1)) * fx;
    a + (b - a) * fy
}

pub(crate) fn fbm2(x: f32, y: f32, seed: u64) -> f32 {
    let mut amplitude = 0.55;
    let mut frequency = 1.0;
    let mut result = 0.0;
    let mut normalization = 0.0;
    for octave in 0..4 {
        result += noise2(x * frequency, y * frequency, seed + octave * 977) * amplitude;
        normalization += amplitude;
        amplitude *= 0.48;
        frequency *= 2.07;
    }
    result / normalization
}

pub(crate) fn wrapped_angle(value: f32) -> f32 {
    (value + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI
}

pub(crate) fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    smooth(t)
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|axis| lerp(a[axis], b[axis], t))
}
