//! Authored, descriptor-derived metadata for `game.video-player.v1`.
//!
//! These fields mirror Unity `VideoPlayer` selections and round-trip through
//! descriptor JSON, [`VideoPlayerState`] and [`SceneVideoRuntime`] getters.
//! They are copied from the current descriptor on every sync/step/restore and
//! are never checkpointed (like `time_update_mode`). Voxy's fixed-step
//! image-sequence runtime has no timescale, decoder preparation state, external
//! clock, render target, material override or camera-plane target, so every
//! value is accepted as metadata and changes no clock or picture behaviour:
//! - [`VideoTimeUpdateMode`]: both variants advance by the same fixed `dt`.
//! - [`VideoRenderMode`]: frames are always written to the same-owner `UiImage`;
//!   no host render target, material property or camera plane is selected.
//! - [`VideoTimeReference`]: `freerun` and `internal_time` are the same
//!   fixed-step clock; no external clock is fed to `external_time`.
//! - `wait_for_first_frame`: frame keys are directly addressed, so the first
//!   frame is ready at discovery and `true` does not defer the initial write.
//! - `skip_on_drop`: the fixed-step clock always jumps to the target frame of a
//!   multi-frame step; `false` is accepted metadata that cannot be honoured.
use super::*;

/// Unity `VideoPlayer.aspectRatio`-like fit selection for an image-sequence
/// player.
///
/// `NoScaling` is the default and keeps the legacy runtime behaviour: only
/// `UiImage.texture` is written and every other authored image field
/// (`aspect_fit`, `aspect_ratio`, `source_size`) stays untouched. Any other
/// variant is written into the same-owner `UiImage.aspect_fit` on the next
/// runtime sync so the shared UI image geometry letterboxes or crops the
/// frame without host-specific code.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoAspectRatio {
    /// Do not touch the authored `UiImage` aspect fields (legacy default).
    #[default]
    NoScaling,
    /// Letterbox inside the target rectangle (`UiImageAspectFit::FitInside`).
    FitInside,
    /// Cover and crop to the target rectangle (`UiImageAspectFit::FitOutside`).
    FitOutside,
    /// Match the target width and center vertically.
    FitHorizontally,
    /// Match the target height and center horizontally.
    FitVertically,
    /// Stretch the frame to the target rectangle.
    Stretch,
}

impl VideoAspectRatio {
    /// The [`UiImageAspectFit`] this mode writes into the same-owner `UiImage`;
    /// `None` for [`VideoAspectRatio::NoScaling`], which leaves the authored
    /// image aspect fields untouched.
    #[must_use]
    pub fn ui_image_aspect_fit(self) -> Option<UiImageAspectFit> {
        match self {
            Self::NoScaling => None,
            Self::FitInside => Some(UiImageAspectFit::FitInside),
            Self::FitOutside => Some(UiImageAspectFit::FitOutside),
            Self::FitHorizontally => Some(UiImageAspectFit::FitHorizontally),
            Self::FitVertically => Some(UiImageAspectFit::FitVertically),
            Self::Stretch => Some(UiImageAspectFit::Stretch),
        }
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn video_aspect_ratio_is_default(value: &VideoAspectRatio) -> bool {
    *value == VideoAspectRatio::NoScaling
}

/// Unity `VideoPlayer.timeUpdateMode`-like clock selection metadata.
///
/// This runtime is a fixed-step image-sequence player: it has no engine
/// timescale, so both modes advance by exactly the `dt` passed to
/// [`SceneVideoRuntime::step`]. The value is authored metadata that lets
/// scenes and snapshots round-trip Unity's selection; a host that does have a
/// timescale can use [`VideoTimeUpdateMode::GameTime`] for scaled time and
/// [`VideoTimeUpdateMode::UnscaledGameTime`] for unscaled time. It never
/// changes this runtime's timing. Unity's `DSPTime`/`Capture` variants are not
/// modelled here because there is no DSP clock or capture pipeline.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoTimeUpdateMode {
    /// Advance with game time (Unity `GameTime`; the default).
    #[default]
    GameTime,
    /// Advance with unscaled game time (Unity `UnscaledGameTime`).
    UnscaledGameTime,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn video_time_update_mode_is_default(value: &VideoTimeUpdateMode) -> bool {
    *value == VideoTimeUpdateMode::GameTime
}

/// Unity `VideoPlayer.renderMode`-like output target selection metadata.
///
/// Voxy always writes the current frame into the same-owner `UiImage` (the
/// frame key, or the sheet texture and cell UVs); it has no host render
/// target, material override or camera plane pipeline, so every variant is
/// accepted and changes no behaviour. `ApiOnly` is the default and is omitted
/// from descriptor JSON.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoRenderMode {
    /// No host render target: only the UI image exposes frames (default).
    #[default]
    ApiOnly,
    /// Unity RenderTexture target metadata; no render texture is created.
    RenderTexture,
    /// Unity MaterialOverride target metadata; no material property is written.
    MaterialOverride,
    /// Unity CameraFarPlane target metadata; no camera plane is rendered.
    CameraFarPlane,
    /// Unity CameraNearPlane target metadata; no camera plane is rendered.
    CameraNearPlane,
}

/// Unity `VideoPlayer.timeReference`-like clock source selection metadata.
///
/// Voxy's visual runtime has one fixed-step clock: `freerun` (default) and
/// `internal_time` advance identically, and `external_time` has no external
/// clock feed, so all three advance by the same `dt`. `Freerun` is omitted from
/// descriptor JSON.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoTimeReference {
    /// Free-running fixed-step clock (default).
    #[default]
    Freerun,
    /// Internal-clock metadata; same fixed-step advancement as `Freerun`.
    InternalTime,
    /// External-clock metadata; no external clock is fed to this runtime.
    ExternalTime,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn video_render_mode_is_default(value: &VideoRenderMode) -> bool {
    *value == VideoRenderMode::ApiOnly
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn video_time_reference_is_default(value: &VideoTimeReference) -> bool {
    *value == VideoTimeReference::Freerun
}

/// Default for [`VideoPlayerElement::skip_on_drop`]: `true` matches the
/// runtime's always-jump-to-target-frame fixed-step clock and keeps legacy
/// descriptors byte-identical (the default is omitted from JSON).
pub(super) const fn default_video_skip_on_drop() -> bool {
    true
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn is_false(value: &bool) -> bool {
    !*value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicate requires a reference argument"
)]
pub(super) fn is_true(value: &bool) -> bool {
    *value
}

/// Descriptor metadata snapshotted into one runtime entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct VideoMetadata {
    pub(super) time_update_mode: VideoTimeUpdateMode,
    pub(super) render_mode: VideoRenderMode,
    pub(super) time_reference: VideoTimeReference,
    pub(super) wait_for_first_frame: bool,
    pub(super) skip_on_drop: bool,
}

impl VideoMetadata {
    pub(super) fn from_descriptor(descriptor: &VideoPlayerElement) -> Self {
        Self {
            time_update_mode: descriptor.time_update_mode,
            render_mode: descriptor.render_mode,
            time_reference: descriptor.time_reference,
            wait_for_first_frame: descriptor.wait_for_first_frame,
            skip_on_drop: descriptor.skip_on_drop,
        }
    }
}

impl SceneVideoRuntime {
    /// Authored [`VideoTimeUpdateMode`] metadata of one tracked player, as
    /// reconciled from the descriptor. The fixed-step runtime has no timescale,
    /// so this does not change `step` or `step_frames` behaviour.
    #[must_use]
    pub fn time_update_mode(&self, owner: NodeId) -> Option<VideoTimeUpdateMode> {
        self.entries
            .get(&owner)
            .map(|entry| entry.metadata.time_update_mode)
    }

    /// Authored [`VideoRenderMode`] metadata of one tracked player, as
    /// reconciled from the descriptor. Render targets are not wired in Voxy:
    /// the frame is always written to the same-owner `UiImage`.
    #[must_use]
    pub fn render_mode(&self, owner: NodeId) -> Option<VideoRenderMode> {
        self.entries
            .get(&owner)
            .map(|entry| entry.metadata.render_mode)
    }

    /// Authored [`VideoTimeReference`] metadata of one tracked player, as
    /// reconciled from the descriptor. The fixed-step clock is the only time
    /// source; no external clock is fed.
    #[must_use]
    pub fn time_reference(&self, owner: NodeId) -> Option<VideoTimeReference> {
        self.entries
            .get(&owner)
            .map(|entry| entry.metadata.time_reference)
    }

    /// Authored `wait_for_first_frame` metadata of one tracked player, as
    /// reconciled from the descriptor. Frame keys are directly addressed, so
    /// there is no readiness wait and the discovery write is never deferred.
    #[must_use]
    pub fn wait_for_first_frame(&self, owner: NodeId) -> Option<bool> {
        self.entries
            .get(&owner)
            .map(|entry| entry.metadata.wait_for_first_frame)
    }

    /// Authored `skip_on_drop` metadata of one tracked player, as reconciled
    /// from the descriptor. The fixed-step clock always jumps to the target
    /// frame; a `false` value is preserved metadata and is not honoured.
    #[must_use]
    pub fn skip_on_drop(&self, owner: NodeId) -> Option<bool> {
        self.entries
            .get(&owner)
            .map(|entry| entry.metadata.skip_on_drop)
    }
}
