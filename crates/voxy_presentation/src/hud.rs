//! What each part of the HUD depends on, so a host uploads only what changed.
use glam::Vec2;
use voxy_gameplay::{SceneUiSnapshot, UiImage};
use voxy_scene::NodeId;

#[cfg(test)]
mod tests;

/// The last value built from a key, kept until the key changes.
#[derive(Debug)]
pub struct Cached<K, V>(Option<(K, V)>);

impl<K, V> Default for Cached<K, V> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq, V> Cached<K, V> {
    /// Builds the value again unless `key` equals the last one.
    ///
    /// # Errors
    /// Returns the error of `build`. The previous value then stays, under its
    /// own key, so the next call tries again.
    pub fn update<E>(&mut self, key: K, build: impl FnOnce(&K) -> Result<V, E>) -> Result<(), E> {
        if self.0.as_ref().is_none_or(|(last, _)| *last != key) {
            let value = build(&key)?;
            self.0 = Some((key, value));
        }
        Ok(())
    }

    /// The last built value.
    #[must_use]
    pub fn get(&self) -> Option<&V> {
        self.0.as_ref().map(|(_, value)| value)
    }

    /// Drops the value, so the next [`Cached::update`] builds it.
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// Everything the labels of one HUD frame are shaped and drawn from, except the
/// fonts, which a host must not replace while it keeps the labels.
#[derive(Clone, Debug, PartialEq)]
pub struct HudText {
    /// Logical size the labels are uploaded for.
    pub viewport: Vec2,
    /// The elements that have text, in painter order. Their background, image
    /// and control value are blanked, see [`HudText::new`].
    pub snapshot: SceneUiSnapshot,
    /// Focused field and its display cursor, which picks the visible part of a
    /// value longer than the field.
    pub cursor: Option<(NodeId, usize)>,
}

impl HudText {
    /// Drops what the labels do not read, so a moving slider, a video frame or
    /// a button that fades under the pointer does not shape them again. The kind
    /// of a control stays: a checkbox takes room from its caption.
    #[must_use]
    pub fn new(
        mut snapshot: SceneUiSnapshot,
        cursor: Option<(NodeId, usize)>,
        viewport: Vec2,
    ) -> Self {
        snapshot
            .elements
            .retain(|element| element.descriptor.text.is_some());
        for element in &mut snapshot.elements {
            element.descriptor.color = [0.0; 4];
            element.image = None;
            element.control_state = None;
        }
        Self {
            viewport,
            snapshot,
            cursor,
        }
    }
}

/// Everything the geometry of the HUD images is built from.
#[derive(Clone, Debug, PartialEq)]
pub struct HudImages {
    viewport: Vec2,
    images: Vec<(UiImage, [f32; 4], Option<[f32; 4]>)>,
}

impl HudImages {
    /// Reads the images of a snapshot with their rectangles.
    #[must_use]
    pub fn new(snapshot: &SceneUiSnapshot, viewport: Vec2) -> Self {
        Self {
            viewport,
            images: snapshot
                .elements
                .iter()
                .filter_map(|element| Some((element.image.clone()?, element.rect, element.clip)))
                .collect(),
        }
    }
}
