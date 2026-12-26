use super::*;
use crate::{GeometryArchiveLimits, GeometryCheckpointError, ImageCheckpoint};
impl ImageAsset {
    /// Serialises the RGBA pixels and dimensions into the unchanged version-1
    /// wire shape. Decode-time GIF atlas metadata ([`ImageAsset::gif`]) is not
    /// checkpointed; the restored asset keeps the same atlas pixels and size
    /// but reports `gif() == None`.
    #[must_use]
    pub fn checkpoint(&self) -> ImageCheckpoint {
        ImageCheckpoint {
            version: 1,
            width: self.width,
            height: self.height,
            rgba: self.rgba.clone(),
        }
    }
}
impl ImageCheckpoint {
    pub fn prepare(
        &self,
        limits: GeometryArchiveLimits,
    ) -> Result<ImageAsset, GeometryCheckpointError> {
        self.encoded_size(limits)?;
        ImageAsset::from_rgba(
            self.width,
            self.height,
            self.rgba.clone(),
            ImageLimits {
                source_bytes: 0,
                dimension: limits.max_image_dimension,
                pixel_bytes: limits.max_pixel_bytes,
            },
        )
        .map_err(GeometryCheckpointError::Image)
    }
}
