//! Uploaded images of decals, particles and UI elements.
use crate::{
    PresentationError, image_mip_chain_bytes, overlay_image_limits, overlay_image_sampling,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_assets::{AssetId, AssetSourceProvider, SourcePath, SourceStamp};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES, MAX_DECAL_TEXTURES,
};
use voxy_render::{ImageAsset, SceneRenderer, SceneTexture};

#[cfg(test)]
mod tests;

/// What a cheap look at a source file says about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceState {
    /// There is no such file.
    Missing,
    /// The file is there and looked like this.
    Present(SourceStamp),
    /// The file is outside the project, too large or cannot be opened.
    Unreadable,
}

impl SourceState {
    /// Looks at a source without reading its bytes.
    #[must_use]
    pub fn observe(provider: &AssetSourceProvider, id: &AssetId, limit: usize) -> Self {
        match provider.source_stamp(id, limit) {
            Ok(Some(stamp)) => Self::Present(stamp),
            Ok(None) => Self::Missing,
            Err(_) => Self::Unreadable,
        }
    }
}

/// One image a scene refers to.
#[derive(Clone, Debug)]
pub struct CachedTexture {
    /// File the key pointed to.
    pub source: SourcePath,
    /// State of the file right before it was read.
    pub state: SourceState,
    /// Uploaded bytes, mip levels included.
    pub bytes: u64,
    /// `None` when the file is missing or is not a usable image.
    pub texture: Option<Arc<SceneTexture>>,
}

/// Textures of one kind that the current scene refers to.
///
/// An image nobody refers to any more is dropped, a changed file is read again,
/// and a missing or broken one stays in the cache without a texture, so it draws
/// white and is not tried again on every frame. The number of images and their
/// total size are limited.
#[derive(Debug)]
pub struct TextureCache {
    kind: &'static str,
    entries: BTreeMap<String, CachedTexture>,
    byte_budget: u64,
    reads: u64,
}

impl TextureCache {
    /// Creates an empty cache. `kind` names its images in error messages.
    #[must_use]
    pub const fn new(kind: &'static str) -> Self {
        Self {
            kind,
            entries: BTreeMap::new(),
            byte_budget: MAX_DECAL_TEXTURE_PIXEL_BYTES,
            reads: 0,
        }
    }

    /// Replaces the total size limit.
    pub fn set_byte_budget(&mut self, bytes: u64) {
        self.byte_budget = bytes;
    }

    /// Images by their logical key.
    #[must_use]
    pub fn entries(&self) -> &BTreeMap<String, CachedTexture> {
        &self.entries
    }

    /// How many files were read so far.
    #[must_use]
    pub fn reads(&self) -> u64 {
        self.reads
    }

    /// Forgets every image.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Texture of a key, or `fallback` when there is no usable image.
    #[must_use]
    pub fn texture<'a>(
        &'a self,
        key: Option<&str>,
        fallback: &'a SceneTexture,
    ) -> &'a SceneTexture {
        key.and_then(|key| self.entries.get(key))
            .and_then(|entry| entry.texture.as_deref())
            .unwrap_or(fallback)
    }

    /// Makes the cache hold exactly `keys` and reports whether anything changed.
    /// `source` finds the file of a key; it is called only when the number of
    /// keys is within the limit.
    ///
    /// # Errors
    /// Fails when a limit is exceeded or an upload is rejected. The cache then
    /// keeps the images it had.
    pub fn refresh(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        provider: &AssetSourceProvider,
        keys: &BTreeSet<String>,
        mut source: impl FnMut(&str) -> Option<SourcePath>,
    ) -> Result<bool, PresentationError> {
        if keys.len() > MAX_DECAL_TEXTURES {
            return Err(PresentationError::TextureCount(self.kind));
        }
        let mut next = BTreeMap::new();
        let mut total = 0_u64;
        let mut changed = false;
        for key in keys {
            let Some(source) = source(key) else {
                continue;
            };
            let id = source.observation_id();
            let state = SourceState::observe(provider, &id, MAX_DECAL_TEXTURE_SOURCE_BYTES);
            let kept = self
                .entries
                .get(key)
                .filter(|entry| entry.source == source && entry.state == state);
            if let Some(entry) = kept {
                total = self.charge(total, entry.bytes)?;
                next.insert(key.clone(), entry.clone());
                continue;
            }
            changed = true;
            let mut entry = CachedTexture {
                source,
                state,
                bytes: 0,
                texture: None,
            };
            if matches!(state, SourceState::Present(_)) {
                self.reads += 1;
                if let Ok(bytes) = provider.read(&id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                    && let Ok(image) = ImageAsset::decode(&bytes, overlay_image_limits())
                {
                    entry.bytes = image_mip_chain_bytes(image.width(), image.height());
                    total = self.charge(total, entry.bytes)?;
                    entry.texture = Some(Arc::new(renderer.upload_image_mips(
                        device,
                        queue,
                        &image.mip_chain(),
                        overlay_image_sampling(),
                    )?));
                }
            }
            next.insert(key.clone(), entry);
        }
        // Without a new or reloaded entry, `next` is a part of `entries`.
        changed |= next.len() != self.entries.len();
        self.entries = next;
        Ok(changed)
    }

    fn charge(&self, total: u64, bytes: u64) -> Result<u64, PresentationError> {
        let total = total.saturating_add(bytes);
        if total > self.byte_budget {
            return Err(PresentationError::TextureBytes(self.kind));
        }
        Ok(total)
    }
}
