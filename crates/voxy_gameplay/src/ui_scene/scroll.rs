//! Authored UI scroll container state and scroll-inertia tuning.

use super::*;

/// Default Unity ScrollRect deceleration rate (`m_DecelerationRate`): each
/// second a coasting velocity is multiplied by this factor.
pub const UI_SCROLL_DEFAULT_DECELERATION_RATE: f32 = 0.135;

/// Maximum logical-pixel overscroll an elastic [`UiScroll`] may apply beyond
/// its content bounds. Dragging and wheel scrolling past an edge are capped at
/// this distance before the critically damped spring returns the offset.
pub const UI_SCROLL_MAX_OVERSCROLL: f32 = 100.0;

/// Authored content offset for a scrollable UI container. Children keep their
/// normal relative layout budget but are translated by `-offset` inside the
/// container, and their clip remains the container viewport.
///
/// `inertia` and `deceleration_rate` are opt-in Unity ScrollRect parity: after
/// a drag release the runtime keeps coasting when inertia is enabled. Inertia
/// is transient runtime state; the authored component keeps `elasticity`, and
/// the UI checkpoint persists only the offset and zoom. `elasticity` opts into
/// Unity ScrollRect elastic overscroll: `0` (the default) clamps exactly like
/// the legacy runtime, while a positive value maps drag/wheel excess past a
/// content bound through `boundary + excess * elasticity`, capped at
/// [`UI_SCROLL_MAX_OVERSCROLL`], and springs the offset back to the exact
/// bound on later ticks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiScroll {
    #[serde(default)]
    pub offset: [f32; 2],
    #[serde(default = "default_scroll_zoom")]
    pub zoom: f32,
    /// Opt into drag-release inertia. Defaults to `false`, preserving the
    /// legacy instant-stop scroll behavior.
    #[serde(default, skip_serializing_if = "is_false")]
    pub inertia: bool,
    /// Unity ScrollRect `decelerationRate`: velocity is multiplied by
    /// `deceleration_rate.powf(dt)` every second. `0` stops immediately, `1`
    /// never decays. Defaults to [`UI_SCROLL_DEFAULT_DECELERATION_RATE`].
    #[serde(
        default = "default_scroll_deceleration_rate",
        skip_serializing_if = "is_default_scroll_deceleration_rate"
    )]
    pub deceleration_rate: f32,
    /// Opt into elastic overscroll. `0` (default) keeps the legacy clamped
    /// behavior; `1` allows the full excess through (capped at
    /// [`UI_SCROLL_MAX_OVERSCROLL`]).
    #[serde(default, skip_serializing_if = "is_zero_scroll_elasticity")]
    pub elasticity: f32,
}

fn default_scroll_zoom() -> f32 {
    1.0
}

fn default_scroll_deceleration_rate() -> f32 {
    UI_SCROLL_DEFAULT_DECELERATION_RATE
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_scroll_deceleration_rate(value: &f32) -> bool {
    *value == UI_SCROLL_DEFAULT_DECELERATION_RATE
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_scroll_elasticity(value: &f32) -> bool {
    *value == 0.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl Default for UiScroll {
    fn default() -> Self {
        Self {
            offset: [0.0; 2],
            zoom: 1.0,
            inertia: false,
            deceleration_rate: UI_SCROLL_DEFAULT_DECELERATION_RATE,
            elasticity: 0.0,
        }
    }
}

impl UiScroll {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.offset
            .iter()
            .all(|value| value.is_finite() && value.abs() <= 1_000_000.0)
            && self.zoom.is_finite()
            && (0.5..=4.0).contains(&self.zoom)
            && self.deceleration_rate.is_finite()
            && (0.0..=1.0).contains(&self.deceleration_rate)
            && self.elasticity.is_finite()
            && (0.0..=1.0).contains(&self.elasticity)
    }
}
