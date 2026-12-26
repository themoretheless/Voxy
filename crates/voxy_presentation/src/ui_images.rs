//! Textured 9-slice geometry of UI images.
use crate::{PresentationError, TexturedMesh};
use glam::Vec2;
use std::collections::BTreeSet;
use voxy_gameplay::{SceneUiSnapshot, UiElementSnapshot};
use voxy_render::{Sprite, SpriteBatch};

/// Clipped 9-slice quads of one element's image with its tint, or `None` when
/// the element shows no image.
///
/// # Errors
/// Fails for an invalid image descriptor or geometry the renderer rejects.
pub fn ui_image_mesh(
    element: &UiElementSnapshot,
    viewport: Vec2,
) -> Result<Option<TexturedMesh>, PresentationError> {
    let Some(image) = element.image.as_ref() else {
        return Ok(None);
    };
    if !image.valid() {
        return Err(PresentationError::InvalidUiImage);
    }
    let Some(clip) = element.clip else {
        return Ok(None);
    };
    let patches = image.patches(element.rect, clip);
    if patches.is_empty() {
        return Ok(None);
    }
    let mut batch = SpriteBatch::new(patches.len());
    for patch in patches {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(patch.rect[0], patch.rect[1]),
            Vec2::new(patch.rect[2], patch.rect[3]),
            viewport,
            image.tint,
        )?;
        sprite.uv_min = Vec2::from_array(patch.uv_min);
        sprite.uv_max = Vec2::from_array(patch.uv_max);
        batch.push(sprite)?;
    }
    Ok(Some(TexturedMesh {
        texture: Some(image.texture.clone()),
        mesh: batch.mesh()?,
    }))
}

/// One draw per visible UI image, in painter order.
///
/// # Errors
/// Fails when [`ui_image_mesh`] fails for any element.
pub fn ui_image_batches(
    snapshot: &SceneUiSnapshot,
    viewport: Vec2,
) -> Result<Vec<TexturedMesh>, PresentationError> {
    snapshot
        .elements
        .iter()
        .filter_map(|element| ui_image_mesh(element, viewport).transpose())
        .collect()
}

/// Texture keys of every valid UI image in the snapshot.
#[must_use]
pub fn ui_image_texture_keys(snapshot: &SceneUiSnapshot) -> BTreeSet<String> {
    snapshot
        .elements
        .iter()
        .filter_map(|element| element.image.as_ref())
        .filter(|image| image.valid())
        .map(|image| image.texture.clone())
        .collect()
}

#[cfg(test)]
mod tests;
