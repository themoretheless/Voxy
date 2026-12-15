//! One-shot asynchronous RGBA/BGRA8 or RGBA16/32Float full-frame PNG readback for live surface capture.

use image::ImageEncoder as _;
use std::sync::{Arc, Mutex};

/// Return a PNG for a trusted surface capture or a raw RGBA8 buffer. GPU
/// captures are already encoded and can go directly to either desktop host.
///
/// # Errors
/// Rejects empty, oversize, truncated or dimensionally inconsistent input.
pub fn screenshot_png(pixels: &[u8], size: [u32; 2]) -> Result<std::borrow::Cow<'_, [u8]>, String> {
    use std::borrow::Cow;
    let expected = usize::try_from(size[0])
        .ok()
        .zip(usize::try_from(size[1]).ok())
        .and_then(|(width, height)| width.checked_mul(height)?.checked_mul(4));
    if expected.is_none_or(|n| n == 0 || n > 256 * 1024 * 1024) || pixels.len() > 272 * 1024 * 1024
    {
        return Err("invalid screenshot buffer".into());
    }
    if pixels.starts_with(b"\x89PNG\r\n\x1a\n") {
        let dimensions =
            image::ImageReader::with_format(std::io::Cursor::new(pixels), image::ImageFormat::Png)
                .into_dimensions()
                .map_err(|e| e.to_string())?;
        if dimensions != (size[0], size[1]) || !pixels.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82") {
            return Err("invalid surface PNG or dimensions".into());
        }
        return Ok(Cow::Borrowed(pixels));
    }
    if expected != Some(pixels.len()) {
        return Err("invalid screenshot buffer".into());
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(pixels, size[0], size[1], image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(Cow::Owned(png))
}

type FrameCaptureResult = Result<(Vec<u8>, [u32; 2]), String>;

#[derive(Debug)]
pub struct SurfaceFrameCapture {
    buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    padded_row: u32,
    encoded: bool,
    format: wgpu::TextureFormat,
    mapped: bool,
    result: Arc<Mutex<Option<FrameCaptureResult>>>,
}

impl SurfaceFrameCapture {
    #[must_use]
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let width = width.max(1);
        let height = height.max(1);
        // Reserve up to 16 bytes per pixel so RGBA32Float/RGBA16Float/RGBA8 all fit.
        let unpadded_max = width.saturating_mul(16);
        let padded_row = unpadded_max.div_ceil(align) * align;
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("surface frame capture"),
                size: u64::from(padded_row) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            width,
            height,
            padded_row,
            encoded: false,
            format: wgpu::TextureFormat::Rgba8Unorm,
            mapped: false,
            result: Arc::new(Mutex::new(None)),
        }
    }

    pub fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) -> Result<(), crate::SceneError> {
        if self.encoded {
            return Ok(());
        }
        let bpp: u32 = match texture.format() {
            wgpu::TextureFormat::Rgba8Unorm
            | wgpu::TextureFormat::Rgba8UnormSrgb
            | wgpu::TextureFormat::Bgra8Unorm
            | wgpu::TextureFormat::Bgra8UnormSrgb => 4,
            wgpu::TextureFormat::Rgba16Float => 8,
            wgpu::TextureFormat::Rgba32Float => 16,
            _ => return Err(crate::SceneError::InvalidTexture),
        };
        if texture.sample_count() != 1
            || texture.width() != self.width
            || texture.height() != self.height
            || !texture.usage().contains(wgpu::TextureUsages::COPY_SRC)
        {
            return Err(crate::SceneError::InvalidTexture);
        }
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = (self.width * bpp).div_ceil(align) * align;
        if padded > self.padded_row {
            return Err(crate::SceneError::InvalidTexture);
        }
        self.padded_row = padded;
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.format = texture.format();
        self.encoded = true;
        Ok(())
    }

    pub fn begin_read(&mut self) {
        if !self.encoded || self.mapped {
            return;
        }
        self.mapped = true;
        let buffer = self.buffer.clone();
        let result = Arc::clone(&self.result);
        let width = self.width;
        let height = self.height;
        let padded = self.padded_row as usize;
        let format = self.format;
        let byte_len = u64::from(self.padded_row) * u64::from(height);
        self.buffer
            .slice(..byte_len)
            .map_async(wgpu::MapMode::Read, move |status| {
                let encoded = status.map_err(|e| e.to_string()).and_then(|()| {
                    let bytes = buffer
                        .slice(..byte_len)
                        .get_mapped_range()
                        .map_err(|e| e.to_string())?;
                    let rgba = decode_rows(&bytes, width as usize, height as usize, padded, format);
                    let mut png = Vec::new();
                    image::codecs::png::PngEncoder::new(&mut png)
                        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
                        .map_err(|e| e.to_string())?;
                    Ok((png, [width, height]))
                });
                buffer.unmap();
                *result.lock().expect("surface capture lock") = Some(encoded);
            });
    }

    #[must_use]
    pub fn take_result(&self) -> Option<FrameCaptureResult> {
        self.result.lock().expect("surface capture lock").take()
    }
}

fn decode_rows(
    bytes: &[u8],
    width: usize,
    height: usize,
    padded_row: usize,
    format: wgpu::TextureFormat,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let row_slice = &bytes[row * padded_row..];
        match format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                for px in row_slice[..width * 4].chunks_exact(4) {
                    out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
            }
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                out.extend_from_slice(&row_slice[..width * 4]);
            }
            wgpu::TextureFormat::Rgba16Float => {
                for px in row_slice[..width * 8].chunks_exact(8) {
                    for c in 0..4 {
                        let f =
                            half::f16::from_bits(u16::from_le_bytes([px[c * 2], px[c * 2 + 1]]))
                                .to_f32();
                        let mapped = if c < 3 {
                            linear_to_srgb_u8(f)
                        } else {
                            (f.clamp(0.0, 1.0) * 255.0).round() as u8
                        };
                        out.push(mapped);
                    }
                }
            }
            wgpu::TextureFormat::Rgba32Float => {
                for px in row_slice[..width * 16].chunks_exact(16) {
                    for c in 0..4 {
                        let f = f32::from_le_bytes(px[c * 4..c * 4 + 4].try_into().unwrap());
                        let mapped = if c < 3 {
                            linear_to_srgb_u8(f)
                        } else {
                            (f.clamp(0.0, 1.0) * 255.0).round() as u8
                        };
                        out.push(mapped);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn linear_to_srgb_u8(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_rows_converts_bgra8_rgba16f_and_rgba32f_cleanly() {
        let bgra = [10u8, 20, 30, 255, 0, 0, 0, 0];
        assert_eq!(
            decode_rows(&bgra, 1, 1, 8, wgpu::TextureFormat::Bgra8UnormSrgb),
            vec![30, 20, 10, 255]
        );

        let mut f16_row = Vec::new();
        for c in [1.0f32, 0.0, 1.0, 0.5] {
            f16_row.extend_from_slice(&half::f16::from_f32(c).to_bits().to_le_bytes());
        }
        let rgba16 = decode_rows(&f16_row, 1, 1, 8, wgpu::TextureFormat::Rgba16Float);
        assert_eq!(rgba16, vec![255, 0, 255, 128]);

        let mut f32_row = Vec::new();
        for c in [0.0f32, 1.0, 0.0, 1.0] {
            f32_row.extend_from_slice(&c.to_le_bytes());
        }
        let rgba32 = decode_rows(&f32_row, 1, 1, 16, wgpu::TextureFormat::Rgba32Float);
        assert_eq!(rgba32, vec![0, 255, 0, 255]);
    }
}
