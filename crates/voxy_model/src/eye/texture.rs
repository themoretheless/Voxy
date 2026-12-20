use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::EyeConfig;
use super::noise::{fbm2, lerp, lerp3, periodic_noise, random01, smoothstep, wrapped_angle};

/// Owned 8-bit RGBA image with row-major, top-to-bottom pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba8Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Rgba8Image {
    /// Creates an image when `pixels.len() == width * height * 4`.
    #[must_use]
    pub fn from_raw(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let expected = usize::try_from(width.checked_mul(height)?.checked_mul(4)?).ok()?;
        (pixels.len() == expected).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    #[must_use]
    pub fn as_raw(&self) -> &[u8] {
        &self.pixels
    }

    #[must_use]
    pub fn into_raw(self) -> Vec<u8> {
        self.pixels
    }

    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = ((y * self.width + x) * 4) as usize;
        self.pixels[offset..offset + 4].try_into().ok()
    }

    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }

    fn set(&mut self, x: u32, y: u32, color: [u8; 4]) {
        let offset = ((y * self.width + x) * 4) as usize;
        self.pixels[offset..offset + 4].copy_from_slice(&color);
    }
}

/// Stable names of the six generated texture maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureKind {
    IrisColor,
    IrisNormal,
    IrisOrm,
    ScleraColor,
    ScleraNormal,
    ScleraOrm,
}

impl TextureKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IrisColor => "iris_color",
            Self::IrisNormal => "iris_normal",
            Self::IrisOrm => "iris_orm",
            Self::ScleraColor => "sclera_color",
            Self::ScleraNormal => "sclera_normal",
            Self::ScleraOrm => "sclera_orm",
        }
    }
}

/// CPU-generated PBR textures. Color maps are sRGB; normal and ORM maps are linear data.
/// ORM packs ambient occlusion in R, roughness in G and metallic in B.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EyeTextures {
    pub iris_color: Rgba8Image,
    pub iris_normal: Rgba8Image,
    pub iris_orm: Rgba8Image,
    pub sclera_color: Rgba8Image,
    pub sclera_normal: Rgba8Image,
    pub sclera_orm: Rgba8Image,
}

impl EyeTextures {
    #[must_use]
    pub const fn get(&self, kind: TextureKind) -> &Rgba8Image {
        match kind {
            TextureKind::IrisColor => &self.iris_color,
            TextureKind::IrisNormal => &self.iris_normal,
            TextureKind::IrisOrm => &self.iris_orm,
            TextureKind::ScleraColor => &self.sclera_color,
            TextureKind::ScleraNormal => &self.sclera_normal,
            TextureKind::ScleraOrm => &self.sclera_orm,
        }
    }
}

pub(crate) fn generate_textures(config: &EyeConfig) -> EyeTextures {
    let (iris_color, iris_normal, iris_orm) = iris_maps(config);
    let (sclera_color, sclera_normal, sclera_orm) = sclera_maps(config);
    EyeTextures {
        iris_color,
        iris_normal,
        iris_orm,
        sclera_color,
        sclera_normal,
        sclera_orm,
    }
}

#[derive(Clone, Copy, Debug)]
struct Crypt {
    turn: f32,
    radius: f32,
    angular_size: f32,
    radial_size: f32,
    depth: f32,
}

#[derive(Clone, Copy, Debug)]
struct FiberSegment {
    start: [f32; 2],
    end: [f32; 2],
    start_width: f32,
    end_width: f32,
    intensity: f32,
}

#[derive(Clone, Debug)]
struct IrisPattern {
    crypts: Vec<Crypt>,
    fibers: Vec<f32>,
    size: u32,
}

impl IrisPattern {
    fn new(config: &EyeConfig) -> Self {
        let mut crypts = Vec::with_capacity(88);
        for index in 0..88_u64 {
            let seed = config.seed + 3_000 + index * 131;
            let outer = index >= 58;
            let radius = if outer {
                lerp(0.66, 0.90, random01(seed, 0))
            } else {
                config.iris.collarette + lerp(-0.12, 0.10, random01(seed, 0))
            };
            crypts.push(Crypt {
                turn: random01(seed, 1) - 0.5,
                radius,
                angular_size: if outer {
                    lerp(0.0015, 0.0050, random01(seed, 2))
                } else {
                    lerp(0.0012, 0.0032, random01(seed, 2))
                },
                radial_size: if outer {
                    lerp(0.005, 0.018, random01(seed, 3))
                } else {
                    lerp(0.012, 0.035, random01(seed, 3))
                },
                depth: if outer {
                    lerp(0.18, 0.62, random01(seed, 4))
                } else {
                    lerp(0.25, 0.75, random01(seed, 4))
                },
            });
        }
        let fibers = rasterize_iris_fibers(config);
        Self {
            crypts,
            fibers,
            size: config.texture_size,
        }
    }

    fn fiber(&self, u: f32, v: f32) -> f32 {
        let x = (u * self.size as f32) as u32;
        let y = (v * self.size as f32) as u32;
        self.fibers[(y.min(self.size - 1) * self.size + x.min(self.size - 1)) as usize]
    }
}

#[allow(clippy::too_many_arguments)]
fn grow_iris_fiber(
    segments: &mut Vec<FiberSegment>,
    seed: u64,
    mut radius: f32,
    mut turn: f32,
    mut drift: f32,
    mut width: f32,
    steps: u64,
    depth: u64,
) {
    for step in 0..steps {
        let step_seed = seed + step * 653;
        drift = drift * 0.72 + (random01(step_seed, 0) - 0.5) * 0.055;
        let next_radius = (radius + lerp(0.024, 0.052, random01(step_seed, 1))).min(0.97);
        let next_turn =
            turn + drift * (next_radius - radius) + (random01(step_seed, 2) - 0.5) * 0.0032;
        let next_width = width * lerp(0.82, 0.96, random01(step_seed, 3));
        let point = |r: f32, angle: f32| {
            let (sin, cos) = (angle * TAU).sin_cos();
            [0.5 + r * cos * 0.5, 0.5 - r * sin * 0.5]
        };
        if random01(step_seed, 9) > 0.16 {
            segments.push(FiberSegment {
                start: point(radius, turn),
                end: point(next_radius, next_turn),
                start_width: width,
                end_width: next_width,
                intensity: (if random01(seed, 8) < 0.46 {
                    -lerp(0.14, 0.44, random01(seed, 4))
                } else {
                    lerp(0.16, 0.58, random01(seed, 4))
                }) * (1.0 - depth as f32 * 0.24)
                    * lerp(0.45, 1.0, random01(step_seed, 10)),
            });
        }
        if depth == 0 && step > 0 && step + 2 < steps && random01(step_seed, 5) < 0.14 {
            let side = if random01(step_seed, 6) < 0.5 {
                -1.0
            } else {
                1.0
            };
            grow_iris_fiber(
                segments,
                step_seed + 37,
                next_radius,
                next_turn,
                drift + side * lerp(0.07, 0.16, random01(step_seed, 7)),
                next_width * 0.62,
                (steps - step - 1).min(4),
                1,
            );
        }
        radius = next_radius;
        turn = next_turn;
        width = next_width;
        if radius >= 0.97 {
            break;
        }
    }
}

fn rasterize_iris_fibers(config: &EyeConfig) -> Vec<f32> {
    let pupil = config.anatomy.pupil_radius_mm / config.anatomy.iris_radius_mm;
    let mut segments = Vec::with_capacity(3_600);
    for index in 0..460_u64 {
        let seed = config.seed + 30_000 + index * 197;
        let radius = match index % 4 {
            0 => pupil + lerp(0.015, 0.09, random01(seed, 0)),
            1 => lerp(0.62, 0.86, random01(seed, 0)),
            _ => config.iris.collarette + lerp(-0.08, 0.15, random01(seed, 0)),
        };
        grow_iris_fiber(
            &mut segments,
            seed,
            radius,
            (index as f32 + random01(seed, 1)) / 460.0 - 0.5,
            (random01(seed, 2) - 0.5) * 0.075,
            lerp(0.00040, 0.00125, random01(seed, 3)),
            2 + (random01(seed, 4) * 7.0) as u64,
            0,
        );
    }
    let size = config.texture_size;
    let mut field = vec![0.0_f32; (size * size) as usize];
    for segment in segments {
        let padding = segment.start_width.max(segment.end_width) * 1.5;
        let x_min = (((segment.start[0].min(segment.end[0]) - padding) * size as f32).floor()
            as i32)
            .max(0);
        let x_max = (((segment.start[0].max(segment.end[0]) + padding) * size as f32).ceil()
            as i32)
            .min(size as i32 - 1);
        let y_min = (((segment.start[1].min(segment.end[1]) - padding) * size as f32).floor()
            as i32)
            .max(0);
        let y_max = (((segment.start[1].max(segment.end[1]) + padding) * size as f32).ceil()
            as i32)
            .min(size as i32 - 1);
        let delta = [
            segment.end[0] - segment.start[0],
            segment.end[1] - segment.start[1],
        ];
        let length_squared = delta[0] * delta[0] + delta[1] * delta[1];
        for y in y_min..=y_max {
            for x in x_min..=x_max {
                let point = [
                    (x as f32 + 0.5) / size as f32,
                    (y as f32 + 0.5) / size as f32,
                ];
                let t = (((point[0] - segment.start[0]) * delta[0]
                    + (point[1] - segment.start[1]) * delta[1])
                    / length_squared.max(1e-10))
                .clamp(0.0, 1.0);
                let distance = (point[0] - segment.start[0] - delta[0] * t)
                    .hypot(point[1] - segment.start[1] - delta[1] * t);
                let width = lerp(segment.start_width, segment.end_width, t);
                let coverage = (1.0 - smoothstep(width * 0.45, width * 1.25, distance))
                    * segment.intensity
                    * lerp(1.0, 0.70, t);
                let offset = (y as u32 * size + x as u32) as usize;
                if coverage.abs() > field[offset].abs() {
                    field[offset] = coverage;
                }
            }
        }
    }
    field
}

#[derive(Clone, Copy, Debug)]
struct IrisFields {
    radius: f32,
    fibers: f32,
    stroma: f32,
    pigment: f32,
    crypts: f32,
    collarette: f32,
    inner: f32,
    limbal: f32,
    pupil_edge: f32,
}

fn iris_fields(u: f32, v: f32, config: &EyeConfig, pattern: &IrisPattern) -> Option<IrisFields> {
    let x = (u - 0.5) * 2.0;
    let y = (0.5 - v) * 2.0;
    let radius = x.hypot(y);
    let pupil = config.anatomy.pupil_radius_mm / config.anatomy.iris_radius_mm;
    // The mesh owns the pupil opening. Keeping pigment data inside it allows an
    // animated iris annulus to constrict below its rest radius without regenerating maps.
    if radius > 1.0 {
        return None;
    }
    let turn = y.atan2(x) / TAU;
    let seed = config.seed;
    let broad_warp = fbm2(x * 3.7 + 8.0, y * 3.7 - 5.0, seed + 11) - 0.5;
    let fine_warp = fbm2(x * 14.0 - 3.0, y * 14.0 + 9.0, seed + 23) - 0.5;
    let radial_warp = fbm2(x * 9.0 + radius * 21.0, y * 9.0 - radius * 17.0, seed + 71) - 0.5;
    let coarse = periodic_noise(
        turn * 131.0 + broad_warp * 6.0 + radial_warp * 3.2,
        131,
        seed + 101,
    );
    let medium = periodic_noise(
        turn * 293.0 + broad_warp * 8.0 + fine_warp * 3.5 + radial_warp * 5.0,
        293,
        seed + 202,
    );
    let fine = periodic_noise(
        turn * 613.0 + broad_warp * 12.0 + fine_warp * 5.0 + radial_warp * 7.0,
        613,
        seed + 303,
    );
    let lace = periodic_noise(
        turn * 557.0 + radial_warp * 22.0 + fine_warp * 11.0,
        557,
        seed + 353,
    );
    let stroma_warp_x = fbm2(x * 5.0 + 11.0, y * 5.0, seed + 451) - 0.5;
    let stroma_warp_y = fbm2(x * 5.0, y * 5.0 - 13.0, seed + 452) - 0.5;
    let network = fbm2(
        (x + stroma_warp_x * 0.22) * 40.0,
        (y + stroma_warp_y * 0.22) * 40.0,
        seed + 453,
    );
    let cellular_ridge = (1.0 - ((network - 0.5) * 5.0).abs()).clamp(0.0, 1.0);
    let radial_ridge = (1.0 - ((lace - 0.5) * 4.0).abs()).clamp(0.0, 1.0);
    let stroma_ridge = cellular_ridge * 0.60 + radial_ridge * 0.40;
    let raw_fibers = 0.49
        + pattern.fiber(u, v) * 0.32
        + (coarse - 0.5) * 0.20
        + (medium - 0.5) * 0.12
        + (fine - 0.5) * 0.055
        + (lace - 0.5) * 0.13
        + (stroma_ridge - 0.5) * 0.08;
    let stroma = fbm2(x * 15.0 + radius * 5.0, y * 15.0, seed + 404) * 0.50
        + fbm2(x * 49.0, y * 49.0, seed + 505) * 0.25
        + stroma_ridge * 0.25;
    let fibers = (0.5 + (raw_fibers - 0.5) * config.iris.fiber_contrast).clamp(0.0, 1.0)
        * lerp(0.82, 1.12, stroma);
    let collarette = config.iris.collarette
        + (periodic_noise(turn * 19.0, 19, seed + 606) - 0.5) * 0.11
        + (periodic_noise(turn * 47.0, 47, seed + 607) - 0.5) * 0.072
        + (periodic_noise(turn * 113.0, 113, seed + 608) - 0.5) * 0.026
        + broad_warp * 0.052
        + fine_warp * 0.016;
    let mut crypts = 0.0_f32;
    for crypt in &pattern.crypts {
        let angular = wrapped_angle((turn - crypt.turn) * TAU) / TAU / crypt.angular_size;
        if angular.abs() > 1.7 || (radius - crypt.radius).abs() > crypt.radial_size * 1.7 {
            continue;
        }
        let radial = (radius - crypt.radius) / crypt.radial_size;
        let distortion = fine_warp * 0.85 + (stroma - 0.5) * 0.55;
        let distance = (angular * angular + radial * radial).sqrt() + distortion;
        crypts = crypts.max((1.0 - smoothstep(0.58, 1.12, distance)) * crypt.depth);
    }
    crypts *= config.iris.crypt_strength;
    let inner_edge = 1.0 - smoothstep(collarette - 0.035, collarette + 0.045, radius);
    let inner_cloud = fbm2(x * 8.0 + y * 2.0, y * 8.0 - x * 2.0, seed + 650);
    let inner =
        (inner_edge * lerp(0.42, 1.16, smoothstep(0.24, 0.76, inner_cloud))).clamp(0.0, 1.0);
    let limbal_pigment = periodic_noise(turn * 11.0 + broad_warp, 11, seed + 771);
    let limbal_start =
        0.885 + (periodic_noise(turn * 23.0, 23, seed + 772) - 0.5) * 0.045 + fine_warp * 0.018;
    let limbal = smoothstep(limbal_start, 1.0, radius) * lerp(0.58, 1.0, limbal_pigment);
    let pupil_edge = 1.0 - smoothstep(pupil, pupil + 0.014 + fine_warp * 0.007, radius);
    let pigment = smoothstep(0.62, 0.76, fbm2(x * 43.0, y * 43.0, seed + 808))
        * smoothstep(0.42, 0.66, fbm2(x * 6.0, y * 6.0, seed + 809))
        * smoothstep(pupil + 0.03, pupil + 0.20, radius)
        * (1.0 - limbal);
    Some(IrisFields {
        radius,
        fibers,
        stroma,
        pigment,
        crypts,
        collarette,
        inner,
        limbal,
        pupil_edge,
    })
}

fn iris_height(fields: IrisFields) -> f32 {
    let collar_distance = (fields.radius - fields.collarette) / 0.026;
    0.5 + (fields.fibers - 0.5) * 0.22 + (fields.stroma - 0.5) * 0.28 - fields.crypts * 0.38
        + (-collar_distance * collar_distance).exp() * 0.065 * lerp(0.30, 1.0, fields.inner)
        - fields.limbal * 0.025
}

struct PhotographicIris {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl PhotographicIris {
    fn embedded() -> Option<Self> {
        let image = image::load_from_memory(include_bytes!("../../assets/iris_cc0_green.jpg"))
            .ok()?
            .to_rgb8();
        let (width, height) = image.dimensions();
        Some(Self {
            width,
            height,
            rgb: image.into_raw(),
        })
    }

    fn sample(&self, u: f32, v: f32, pupil: f32, seed: u64) -> [f32; 3] {
        const SOURCE_PUPIL: f32 = 1.75 / 5.9;
        let x = (u - 0.5) * 2.0;
        let y = (0.5 - v) * 2.0;
        let radius = x.hypot(y);
        let source_radius = if radius <= pupil {
            radius / pupil * SOURCE_PUPIL
        } else {
            SOURCE_PUPIL + (radius - pupil) * (1.0 - SOURCE_PUPIL) / (1.0 - pupil).max(0.001)
        };
        let mut turn = y.atan2(x);
        if seed & 1 == 1 {
            turn = -turn;
        }
        turn += random01(seed, 42_000) * TAU;
        let (sin, cos) = turn.sin_cos();
        let source_u = 0.5 + cos * source_radius * 0.5;
        let source_v = 0.5 - sin * source_radius * 0.5;
        let x = (source_u * self.width as f32).clamp(0.0, self.width as f32 - 1.0);
        let y = (source_v * self.height as f32).clamp(0.0, self.height as f32 - 1.0);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - x.floor();
        let fy = y - y.floor();
        let texel = |x: u32, y: u32| {
            let offset = ((y * self.width + x) * 3) as usize;
            [
                srgb_to_linear(self.rgb[offset] as f32 / 255.0),
                srgb_to_linear(self.rgb[offset + 1] as f32 / 255.0),
                srgb_to_linear(self.rgb[offset + 2] as f32 / 255.0),
            ]
        };
        let top = lerp3(texel(x0, y0), texel(x1, y0), fx);
        let bottom = lerp3(texel(x0, y1), texel(x1, y1), fx);
        lerp3(top, bottom, fy)
    }
}

fn luminance(rgb: [f32; 3]) -> f32 {
    rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
}

fn recolor_photograph(rgb: [f32; 3], config: &EyeConfig) -> [f32; 3] {
    let value = luminance(rgb);
    if value <= 1e-5 {
        return rgb;
    }
    let warm = smoothstep(-0.03, 0.06, rgb[0] - rgb[1]);
    let base = config.iris.base_color;
    let inner = config.iris.inner_color;
    let target_luminance = lerp(luminance(base), luminance(inner), warm);
    let base = base.map(|channel| channel / luminance(base).max(1e-5));
    let inner = inner.map(|channel| channel / luminance(inner).max(1e-5));
    let tint = lerp3(base, inner, warm);
    let chroma = rgb.map(|channel| channel / value);
    let variation = lerp3([1.0; 3], chroma, 0.18);
    let exposure = target_luminance / 0.18;
    [0, 1, 2].map(|index| tint[index] * value * exposure * 0.94 * variation[index])
}

fn iris_maps(config: &EyeConfig) -> (Rgba8Image, Rgba8Image, Rgba8Image) {
    let size = config.texture_size;
    let pattern = IrisPattern::new(config);
    let photograph = if config.iris.photographic_detail > 0.0 {
        PhotographicIris::embedded()
    } else {
        None
    };
    let pupil = config.anatomy.pupil_radius_mm / config.anatomy.iris_radius_mm;
    let mut color = Rgba8Image::new(size, size);
    let mut normal = Rgba8Image::new(size, size);
    let mut orm = Rgba8Image::new(size, size);
    let mut heights = vec![0.5_f32; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let Some(fields) = iris_fields(u, v, config, &pattern) else {
                color.set(x, y, [0, 0, 0, 0]);
                normal.set(x, y, [128, 128, 255, 255]);
                orm.set(x, y, [255, data_byte(config.iris.roughness), 0, 255]);
                continue;
            };
            let brightness = 0.44 + fields.fibers * 0.64 + fields.stroma * 0.24;
            let inner_pigment = (fields.inner
                * (0.24 + fields.stroma * 0.38 + (1.0 - fields.fibers) * 0.16)
                + fields.pigment * 0.18
                + smoothstep(0.55, 0.78, fields.stroma) * 0.13)
                .clamp(0.0, 1.0);
            let mut rgb = lerp3(
                config.iris.base_color,
                config.iris.inner_color,
                inner_pigment,
            )
            .map(|channel| channel * brightness * (1.0 - fields.crypts * 0.76));
            let raised_stroma = smoothstep(0.60, 0.78, fields.fibers) * (1.0 - fields.crypts);
            let fiber_color = config.iris.base_color.map(|channel| channel * 2.50 + 0.020);
            rgb = lerp3(rgb, fiber_color, raised_stroma * 0.46);
            let regional_pigment = smoothstep(
                0.38,
                0.72,
                fbm2(
                    (u - 0.5) * 7.0 + 4.0,
                    (v - 0.5) * 7.0 - 8.0,
                    config.seed + 830,
                ),
            );
            let regional_color = config.iris.inner_color.map(|channel| channel * 0.48);
            rgb = lerp3(
                rgb,
                regional_color,
                regional_pigment * 0.24 * (1.0 - fields.inner),
            );
            let fleck_color = [config.iris.inner_color[0] * 0.42, 0.026, 0.012];
            rgb = lerp3(rgb, fleck_color, fields.pigment * 0.32);
            if let Some(photograph) = &photograph {
                let detail = photograph.sample(u, v, pupil, config.seed);
                rgb = lerp3(
                    rgb,
                    recolor_photograph(detail, config),
                    config.iris.photographic_detail,
                );
            }
            rgb = lerp3(rgb, config.iris.limbal_color, fields.limbal * 0.82);
            rgb = lerp3(rgb, config.iris.limbal_color, fields.pupil_edge * 0.82);
            color.set(x, y, color_pixel(rgb, 1.0));
            let occlusion = 1.0 - fields.crypts * 0.58;
            let roughness = (config.iris.roughness + fields.crypts * 0.13 - fields.fibers * 0.035)
                .clamp(0.05, 1.0);
            orm.set(x, y, [data_byte(occlusion), data_byte(roughness), 0, 255]);
            heights[(y * size + x) as usize] = iris_height(fields);
        }
    }
    fill_normals(
        &mut normal,
        &heights,
        config.iris.normal_strength * 1.25,
        false,
    );
    (color, normal, orm)
}

#[derive(Clone, Copy, Debug)]
struct VesselSegment {
    start_rho: f32,
    start_phi: f32,
    end_rho: f32,
    end_phi: f32,
    start_width: f32,
    end_width: f32,
    opacity: f32,
}

#[allow(clippy::too_many_arguments)]
fn grow_vessel(
    segments: &mut Vec<VesselSegment>,
    seed: u64,
    mut rho: f32,
    mut phi: f32,
    mut heading: f32,
    mut width: f32,
    steps: u64,
    depth: u64,
) {
    for step in 0..steps {
        let step_seed = seed + step * 977;
        heading = heading * 0.76 + (random01(step_seed, 0) - 0.5) * 0.84;
        let length = lerp(0.032, 0.074, random01(step_seed, 1));
        let next_rho = (rho + length).min(2.35);
        let next_phi = phi + heading * length + (random01(step_seed, 2) - 0.5) * 0.014;
        let next_width = width * lerp(0.84, 0.97, random01(step_seed, 3));
        segments.push(VesselSegment {
            start_rho: rho,
            start_phi: phi,
            end_rho: next_rho,
            end_phi: next_phi,
            start_width: width,
            end_width: next_width,
            opacity: lerp(0.28, 0.76, random01(step_seed, 4)) * (1.0 - depth as f32 * 0.12),
        });
        if depth < 4 && step > 0 && step + 2 < steps && random01(step_seed, 5) < 0.48 {
            let side = if random01(step_seed, 6) < 0.5 {
                -1.0
            } else {
                1.0
            };
            grow_vessel(
                segments,
                step_seed + 71,
                next_rho,
                next_phi,
                heading + side * lerp(0.55, 1.15, random01(step_seed, 7)),
                next_width * lerp(0.44, 0.66, random01(step_seed, 8)),
                (steps - step - 1).min(4),
                depth + 1,
            );
        }
        rho = next_rho;
        phi = next_phi;
        width = next_width;
        if rho >= 2.35 || width < 0.00006 {
            break;
        }
    }
}

fn vascular_tree(config: &EyeConfig) -> Vec<VesselSegment> {
    let limbus = (config.anatomy.iris_radius_mm / config.anatomy.globe_radius_mm).asin();
    let mut segments = Vec::with_capacity(640);
    for branch in 0..30_u64 {
        let seed = config.seed + 10_000 + branch * 137;
        if random01(seed, 0) > config.sclera.vessel_density {
            continue;
        }
        grow_vessel(
            &mut segments,
            seed,
            limbus * lerp(0.90, 1.15, random01(seed, 1)),
            (random01(seed, 2) - 0.5) * TAU,
            (random01(seed, 3) - 0.5) * 0.65,
            lerp(0.00085, 0.0021, random01(seed, 4)),
            7 + (random01(seed, 5) * 7.0) as u64,
            0,
        );
    }
    segments
}

fn rasterize_vessels(segments: &[VesselSegment], width: u32, height: u32) -> Vec<f32> {
    let mut field = vec![0.0_f32; (width * height) as usize];
    for segment in segments {
        let center_phi = (segment.start_phi + segment.end_phi) * 0.5;
        let middle_rho = (segment.start_rho + segment.end_rho) * 0.5;
        let metric_scale = middle_rho.sin().abs().max(0.08);
        let start_x = wrapped_angle(segment.start_phi - center_phi) * metric_scale;
        let end_x = wrapped_angle(segment.end_phi - center_phi) * metric_scale;
        let padding = segment.start_width.max(segment.end_width) * 4.0;
        let rho_min = (segment.start_rho.min(segment.end_rho) - padding).max(0.0);
        let rho_max = (segment.start_rho.max(segment.end_rho) + padding).min(PI);
        let phi_min = center_phi + (start_x.min(end_x) - padding) / metric_scale;
        let phi_max = center_phi + (start_x.max(end_x) + padding) / metric_scale;
        let x_min = ((phi_min / TAU + 0.5) * width as f32).floor() as i32 - 1;
        let x_max = ((phi_max / TAU + 0.5) * width as f32).ceil() as i32 + 1;
        let y_min = ((rho_min / PI * height as f32).floor() as i32 - 1).max(0);
        let y_max = ((rho_max / PI * height as f32).ceil() as i32 + 1).min(height as i32 - 1);
        let dx = end_x - start_x;
        let dy = segment.end_rho - segment.start_rho;
        let length_squared = dx * dx + dy * dy;
        for y in y_min..=y_max {
            let rho = (y as f32 + 0.5) / height as f32 * PI;
            for unwrapped_x in x_min..=x_max {
                let phi = (unwrapped_x as f32 + 0.5) / width as f32 * TAU - PI;
                let x = wrapped_angle(phi - center_phi) * metric_scale;
                let t = (((x - start_x) * dx + (rho - segment.start_rho) * dy)
                    / length_squared.max(1e-8))
                .clamp(0.0, 1.0);
                let distance = (x - start_x - dx * t).hypot(rho - segment.start_rho - dy * t);
                let vessel_width = lerp(segment.start_width, segment.end_width, t);
                let core = 1.0 - smoothstep(vessel_width * 0.58, vessel_width * 1.55, distance);
                let haze =
                    (1.0 - smoothstep(vessel_width * 1.2, vessel_width * 3.8, distance)) * 0.12;
                let coverage = core.max(haze) * segment.opacity * lerp(1.0, 0.76, t);
                let x = unwrapped_x.rem_euclid(width as i32) as u32;
                let offset = (y as u32 * width + x) as usize;
                field[offset] = field[offset].max(coverage);
            }
        }
    }
    field
}

fn sclera_maps(config: &EyeConfig) -> (Rgba8Image, Rgba8Image, Rgba8Image) {
    let width = config.texture_size;
    let height = width / 2;
    let vessels = rasterize_vessels(&vascular_tree(config), width, height);
    let mut color = Rgba8Image::new(width, height);
    let mut normal = Rgba8Image::new(width, height);
    let mut orm = Rgba8Image::new(width, height);
    let mut heights = vec![0.0_f32; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let v = (y as f32 + 0.5) / height as f32;
            let phi = (u - 0.5) * TAU;
            let theta = v * PI;
            let (sin_theta, cos_theta) = theta.sin_cos();
            let (sin_phi, cos_phi) = phi.sin_cos();
            let direction = Vec3::new(sin_theta * cos_phi, sin_theta * sin_phi, cos_theta);
            let cloud = fbm2(
                direction.x * 11.0 + direction.z * 3.0,
                direction.y * 11.0 - direction.z * 2.0,
                config.seed + 20_000,
            );
            let tissue = fbm2(
                direction.x * 54.0 - direction.z * 17.0,
                direction.y * 54.0 + direction.z * 13.0,
                config.seed + 20_100,
            );
            let vessel = vessels[(y * width + x) as usize] * lerp(0.62, 1.06, tissue);
            let density = config
                .sclera
                .tint
                .map(|channel| channel * lerp(0.94, 1.035, cloud));
            // Broad, very weak warm/cool tissue variations prevent a sterile white
            // sphere. They remain chromatic modulation, not painted surface dirt.
            let warmth = smoothstep(0.42, 0.74, cloud) * 0.12;
            let base = lerp3(density, [0.67, 0.615, 0.55], warmth);
            let vascular_haze =
                smoothstep(0.57, 0.79, cloud) * 0.026 + smoothstep(0.64, 0.83, tissue) * 0.015;
            let amount = (vessel * config.sclera.vessel_strength + vascular_haze).clamp(0.0, 0.58);
            color.set(
                x,
                y,
                color_pixel(lerp3(base, config.sclera.vessel_color, amount), 1.0),
            );
            let film_roughness =
                (config.sclera.roughness + (cloud - 0.5) * 0.030 + (tissue - 0.5) * 0.010)
                    .clamp(0.045, 0.22);
            orm.set(x, y, [255, data_byte(film_roughness), 0, 255]);
            // Vessels sit beneath the conjunctiva: tint them without embossing them.
            // Only broad tissue undulation and tiny film irregularities affect normals.
            heights[(y * width + x) as usize] = cloud * 0.022 + tissue * 0.004;
        }
    }
    fill_normals(&mut normal, &heights, config.sclera.normal_strength, true);
    (color, normal, orm)
}

fn fill_normals(image: &mut Rgba8Image, heights: &[f32], strength: f32, wrap_x: bool) {
    let width = image.width as usize;
    let height = image.height as usize;
    let sample = |x: isize, y: isize| {
        let x = if wrap_x {
            x.rem_euclid(width as isize) as usize
        } else {
            x.clamp(0, width as isize - 1) as usize
        };
        let y = y.clamp(0, height as isize - 1) as usize;
        heights[y * width + x]
    };
    let scale = strength * width as f32 / 128.0;
    for y in 0..height {
        for x in 0..width {
            let dx =
                (sample(x as isize + 1, y as isize) - sample(x as isize - 1, y as isize)) * scale;
            let dy =
                (sample(x as isize, y as isize + 1) - sample(x as isize, y as isize - 1)) * scale;
            let normal = Vec3::new(-dx, -dy, 1.0).normalize();
            image.set(
                x as u32,
                y as u32,
                [
                    data_byte(normal.x * 0.5 + 0.5),
                    data_byte(normal.y * 0.5 + 0.5),
                    data_byte(normal.z * 0.5 + 0.5),
                    255,
                ],
            );
        }
    }
}

fn color_pixel(linear: [f32; 3], alpha: f32) -> [u8; 4] {
    let [r, g, b] = linear.map(linear_to_srgb);
    [data_byte(r), data_byte(g), data_byte(b), data_byte(alpha)]
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

fn data_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}
