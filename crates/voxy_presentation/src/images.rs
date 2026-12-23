//! Decode limits, sampling and memory accounting of decal, UI and particle
//! images.
use crate::PresentationError;
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES,
};
use voxy_render::{ImageLimits, TextureFilter, TextureSampling};

/// Largest image a decal, a UI element or a particle may use.
#[must_use]
pub fn overlay_image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

/// Trilinear sampling of decal, UI and particle images.
#[must_use]
pub fn overlay_image_sampling() -> TextureSampling {
    TextureSampling {
        min_filter: TextureFilter::Linear,
        mag_filter: TextureFilter::Linear,
        mipmap_filter: Some(TextureFilter::Linear),
        ..Default::default()
    }
}

/// Uploaded RGBA8 bytes of an image: the base level plus every mip level
/// produced by `ImageAsset::mip_chain`.
#[must_use]
pub fn image_mip_chain_bytes(width: u32, height: u32) -> u64 {
    let (mut width, mut height) = (u64::from(width), u64::from(height));
    let mut bytes = 0_u64;
    loop {
        bytes = bytes.saturating_add(width.saturating_mul(height).saturating_mul(4));
        if width <= 1 && height <= 1 {
            return bytes;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
}

/// Adds one decoded image to the running total of a scene.
///
/// # Errors
/// Fails when the total would exceed `budget`.
pub fn charge_image_bytes(total: u64, bytes: u64, budget: u64) -> Result<u64, PresentationError> {
    total
        .checked_add(bytes)
        .filter(|total| *total <= budget)
        .ok_or(PresentationError::ImageByteBudget)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chain_bytes_cover_base_and_mip_levels() {
        assert_eq!(image_mip_chain_bytes(1, 1), 4);
        assert_eq!(image_mip_chain_bytes(2, 1), 12);
        assert_eq!(image_mip_chain_bytes(8, 8), 340);
        assert_eq!(image_mip_chain_bytes(4096, 2048), 44_739_244);
        assert_eq!(image_mip_chain_bytes(4096, 4096), 89_478_484);
    }

    #[test]
    fn byte_budget_rejects_cross_texture_total() {
        let total = charge_image_bytes(0, 340, 600).unwrap();
        assert_eq!(total, 340);
        for (total, bytes, budget) in [(total, 340, 600), (u64::MAX, 1, u64::MAX)] {
            assert_eq!(
                charge_image_bytes(total, bytes, budget)
                    .unwrap_err()
                    .to_string(),
                "decal texture byte budget exceeded"
            );
        }
        assert_eq!(charge_image_bytes(0, 600, 600).unwrap(), 600);
    }
}
