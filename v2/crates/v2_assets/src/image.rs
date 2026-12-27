//! Pictures as straight-alpha sRGB pixels, and their smaller versions for a distance.

use crate::{jpeg, png};
use std::sync::LazyLock;

/// Largest picture file.
pub const MAX_IMAGE_FILE: usize = 32 << 20;
/// Longest side of a picture.
pub const MAX_IMAGE_SIDE: usize = 8192;
/// Most memory for unpacked pixels.
pub const MAX_IMAGE_BYTES: usize = 256 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    /// Four bytes per pixel, rows from the top.
    pub rgba: Vec<u8>,
}

pub(crate) fn check_size(w: usize, h: usize, side: usize, budget: usize) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("the picture is empty".into());
    }
    if w > side || h > side {
        return Err(format!("a picture of {w}x{h} is larger than {side} px"));
    }
    if w * h > budget / 4 {
        let limit = budget >> 20;
        return Err(format!("pictures of more than {limit} MiB in memory"));
    }
    Ok(())
}

/// Reads a PNG or JPEG file. Colour profiles and rotation marks are not applied.
pub fn decode_image(bytes: &[u8]) -> Result<ImageData, String> {
    decode_within(bytes, MAX_IMAGE_SIDE, MAX_IMAGE_BYTES)
}

pub(crate) fn decode_within(bytes: &[u8], side: usize, budget: usize) -> Result<ImageData, String> {
    if bytes.len() > MAX_IMAGE_FILE {
        let limit = MAX_IMAGE_FILE >> 20;
        return Err(format!("the picture file is larger than {limit} MiB"));
    }
    if bytes.starts_with(png::SIGNATURE) {
        png::decode(bytes, side, budget)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg::decode(bytes, side, budget)
    } else {
        Err("neither a PNG nor a JPEG picture".into())
    }
}

/// Conversion between stored bytes and the amount of light.
struct Light {
    linear: [f32; 256],
    /// Light from which on each byte is the nearest one.
    from: [f32; 256],
    /// A byte that is not too large, by the light in steps of 1/4096.
    guess: Vec<u8>,
}

static LIGHT: LazyLock<Light> = LazyLock::new(|| {
    let linear = |v: f64| match v / 255.0 {
        c if c <= 0.04045 => (c / 12.92) as f32,
        c => ((c + 0.055) / 1.055).powf(2.4) as f32,
    };
    let from = std::array::from_fn(|i| linear((i as f64 - 0.5).max(0.0)));
    let byte = |i: usize| from.partition_point(|&f| f <= i as f32 / 4096.0) - 1;
    Light {
        linear: std::array::from_fn(|i| linear(i as f64)),
        guess: (0..=4096).map(|i| byte(i) as u8).collect(),
        from,
    }
});

impl Light {
    fn byte(&self, light: f32) -> u8 {
        let mut byte = self.guess[(light * 4096.0) as usize];
        while byte < 255 && self.from[byte as usize + 1] <= light {
            byte += 1;
        }
        byte
    }
}

impl ImageData {
    /// Whether some of it lets something through.
    pub fn has_alpha(&self) -> bool {
        self.rgba.chunks_exact(4).any(|p| p[3] < 255)
    }

    /// Every following size down to a single pixel, each half of the one before. They are averages
    /// of the light, in which transparent pixels do not take part.
    pub fn mips(&self) -> Vec<ImageData> {
        let mut levels: Vec<ImageData> = Vec::new();
        loop {
            let last = levels.last().unwrap_or(self);
            if last.width.max(last.height) <= 1 {
                return levels;
            }
            let half = last.half();
            levels.push(half);
        }
    }

    fn half(&self) -> ImageData {
        let light = &*LIGHT;
        let (w, h) = (self.width as usize, self.height as usize);
        let (width, height) = ((w / 2).max(1), (h / 2).max(1));
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            // An odd size gives its last row or column to the last pixel.
            let rows = y * h / height..(y + 1) * h / height;
            for x in 0..width {
                let columns = x * w / width..(x + 1) * w / width;
                let (mut sum, mut alpha) = ([0.0f32; 3], 0u32);
                for y in rows.clone() {
                    let line = &self.rgba[(y * w + columns.start) * 4..(y * w + columns.end) * 4];
                    for p in line.chunks_exact(4) {
                        for (sum, &c) in sum.iter_mut().zip(p) {
                            *sum += light.linear[c as usize] * p[3] as f32;
                        }
                        alpha += p[3] as u32;
                    }
                }
                let weight = 1.0 / alpha.max(1) as f32;
                rgba.extend(sum.map(|c| light.byte((c * weight).min(1.0))));
                let count = (rows.len() * columns.len()) as u32;
                rgba.push(((alpha * 2 + count) / (count * 2)) as u8);
            }
        }
        ImageData {
            width: width as u32,
            height: height as u32,
            rgba,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pixels: &[[u8; 4]]) -> ImageData {
        ImageData {
            width: pixels.len() as u32,
            height: 1,
            rgba: pixels.concat(),
        }
    }

    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];

    #[test]
    fn mips_average_in_linear_light_and_ignore_transparent_colour() {
        let half = |a, b| row(&[a, b]).mips()[0].rgba.clone();
        assert_eq!(half(BLACK, WHITE), [188, 188, 188, 255]);
        assert_eq!(half([255, 0, 0, 0], [0, 0, 255, 255]), [0, 0, 255, 128]);
        assert_eq!(half([255, 0, 0, 0], [0, 255, 0, 0]), [0, 0, 0, 0]);
        // What is one colour stays that colour.
        for v in 0..=255 {
            let pixel = [v, 255 - v, v, 255];
            assert_eq!(half(pixel, pixel), pixel);
        }
    }

    #[test]
    fn odd_sizes_keep_the_last_column() {
        let levels = row(&[BLACK, BLACK, WHITE]).mips();
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].rgba, [156, 156, 156, 255]);
        let mut tall = row(&[BLACK, BLACK, WHITE]);
        (tall.width, tall.height) = (1, 3);
        assert_eq!(tall.mips()[0].rgba, [156, 156, 156, 255]);
        let image = ImageData {
            width: 20,
            height: 3,
            rgba: vec![255; 240],
        };
        let sizes: Vec<_> = image.mips().iter().map(|m| (m.width, m.height)).collect();
        assert_eq!(sizes, [(10, 1), (5, 1), (2, 1), (1, 1)]);
    }

    #[test]
    fn other_files_and_sizes_are_refused() {
        let refused = |bytes: &[u8], why: &str| {
            let error = decode_image(bytes).unwrap_err();
            assert!(error.contains(why), "{error}");
        };
        refused(b"GIF89a", "neither");
        refused(b"", "neither");
        refused(&vec![0; MAX_IMAGE_FILE + 1], "32 MiB");
        assert!(check_size(8192, 8192, MAX_IMAGE_SIDE, MAX_IMAGE_BYTES).is_ok());
        assert!(check_size(8193, 1, MAX_IMAGE_SIDE, MAX_IMAGE_BYTES).is_err());
        assert!(check_size(8, 0, MAX_IMAGE_SIDE, MAX_IMAGE_BYTES).is_err());
        assert!(check_size(8192, 8192, MAX_IMAGE_SIDE, MAX_IMAGE_BYTES - 4).is_err());
    }
}
