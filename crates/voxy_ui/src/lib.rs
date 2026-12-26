//! Platform-neutral pointer routing over painter-ordered logical hit regions.
//! Layout, rendering and native event adapters remain separate owners.
mod scroll;
mod widgets;
pub use scroll::{ScrollPanel, rubber_band_overscroll_offset};
pub use widgets::{Button, Checkbox, ProgressBar, Slider, TextInput, WidgetState};
mod layout;
pub use layout::{Axis, LayoutItem, Length, layout_linear};
mod focus;
pub use focus::{FocusCheckpoint, FocusRouter, KeyAction, spatial_focus_navigation_score};
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WidgetId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitRegion {
    pub id: WidgetId,
    pub origin: [f32; 2],
    pub size: [f32; 2],
    /// Disabled regions still occlude lower regions but cannot capture presses.
    pub enabled: bool,
}
impl HitRegion {
    /// Intersects this region with a logical panel rectangle. Empty/touching
    /// intersections return None; the surviving region retains widget identity.
    /// # Errors
    /// Rejects invalid source or clip geometry.
    pub fn clipped(self, origin: [f32; 2], size: [f32; 2]) -> Result<Option<Self>, UiError> {
        let clip = Self {
            origin,
            size,
            ..self
        };
        if !self.valid() || !clip.valid() {
            return Err(UiError::InvalidGeometry);
        }
        let start = std::array::from_fn(|i| self.origin[i].max(origin[i]));
        let end: [f32; 2] =
            std::array::from_fn(|i| (self.origin[i] + self.size[i]).min(origin[i] + size[i]));
        if (0..2).any(|i| end[i] <= start[i]) {
            return Ok(None);
        }
        Ok(Some(Self {
            origin: start,
            size: std::array::from_fn(|i| end[i] - start[i]),
            ..self
        }))
    }
    fn valid(self) -> bool {
        (0..2).all(|i| {
            self.origin[i].is_finite()
                && self.size[i].is_finite()
                && self.size[i] > 0.0
                && (self.origin[i] + self.size[i]).is_finite()
        })
    }
    fn contains(self, point: [f32; 2]) -> bool {
        (0..2).all(|i| point[i] >= self.origin[i] && point[i] < self.origin[i] + self.size[i])
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiError {
    Capacity,
    InvalidGeometry,
    InvalidValue,
    DuplicateId,
    UnknownWidget,
    InsufficientSpace,
}
impl std::fmt::Display for UiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UI error: {self:?}")
    }
}
impl std::error::Error for UiError {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerAction {
    None,
    Press(WidgetId),
    Release { id: WidgetId, clicked: bool },
    Cancel(WidgetId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerResult {
    pub consumed: bool,
    pub action: PointerAction,
}
/// One primary pointer/button. IDs must stay unique across widget lifetimes;
/// reusing an ID for a different widget while captured is caller error.
#[derive(Debug)]
pub struct PointerRouter {
    regions: Vec<HitRegion>,
    capacity: usize,
    position: Option<[f32; 2]>,
    captured: Option<WidgetId>,
    held: bool,
}
/// Codec-neutral pointer history, including held-without-capture cancellation state.
#[derive(Clone, Debug, PartialEq)]
pub struct PointerCheckpoint {
    pub regions: Vec<HitRegion>,
    pub position: Option<[f32; 2]>,
    pub captured: Option<WidgetId>,
    pub held: bool,
}
impl PointerCheckpoint {
    /// # Errors
    /// Rejects invalid geometry, capacity, identities and impossible capture state.
    pub fn prepare(&self, capacity: usize) -> Result<PointerRouter, UiError> {
        let mut router = PointerRouter::new(capacity);
        router.set_regions(&self.regions)?;
        if self
            .position
            .is_some_and(|p| p.iter().any(|v| !v.is_finite()))
        {
            return Err(UiError::InvalidGeometry);
        }
        if self
            .captured
            .is_some_and(|id| !self.held || !self.regions.iter().any(|r| r.id == id && r.enabled))
        {
            return Err(UiError::UnknownWidget);
        }
        router.position = self.position;
        router.captured = self.captured;
        router.held = self.held;
        Ok(router)
    }
}
impl PointerRouter {
    #[must_use]
    pub fn checkpoint(&self) -> PointerCheckpoint {
        PointerCheckpoint {
            regions: self.regions.clone(),
            position: self.position,
            captured: self.captured,
            held: self.held,
        }
    }

    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            regions: Vec::new(),
            capacity,
            position: None,
            captured: None,
            held: false,
        }
    }
    /// Replaces painter-ordered regions atomically; last region is topmost.
    /// Returns cancellation if the captured widget disappears or is disabled.
    /// # Errors
    /// Rejects capacity, invalid geometry and duplicate IDs before any mutation.
    pub fn set_regions(&mut self, regions: &[HitRegion]) -> Result<Option<WidgetId>, UiError> {
        if regions.len() > self.capacity {
            return Err(UiError::Capacity);
        }
        let mut ids = BTreeSet::new();
        for region in regions {
            if !region.valid() {
                return Err(UiError::InvalidGeometry);
            }
            if !ids.insert(region.id) {
                return Err(UiError::DuplicateId);
            }
        }
        let cancelled = self
            .captured
            .filter(|id| !regions.iter().any(|r| r.id == *id && r.enabled));
        if cancelled.is_some() {
            self.captured = None;
        }
        self.regions.clear();
        self.regions.extend_from_slice(regions);
        Ok(cancelled)
    }
    /// Read-only hit testing in viewport-local units. The top region consumes
    /// the press even when disabled. Does not disturb capture, hover or focus.
    #[must_use]
    pub fn hit_at(&self, point: [f32; 2]) -> Option<HitRegion> {
        self.regions
            .iter()
            .rev()
            .find(|r| r.contains(point))
            .copied()
    }
    /// Clipped targets in actual input order (back to front).
    #[must_use]
    pub fn regions(&self) -> &[HitRegion] {
        &self.regions
    }
    fn hit(&self) -> Option<HitRegion> {
        self.hit_at(self.position?)
    }
    #[must_use]
    pub fn position(&self) -> Option<[f32; 2]> {
        self.position
    }
    #[must_use]
    pub fn hovered(&self) -> Option<WidgetId> {
        self.hit().filter(|r| r.enabled).map(|r| r.id)
    }
    #[must_use]
    pub fn captured(&self) -> Option<WidgetId> {
        self.captured
    }
    /// Whether the primary button is held, including after capture cancellation.
    #[must_use]
    pub fn held(&self) -> bool {
        self.held
    }
    /// Coordinates are logical viewport-local pixels. None represents pointer leave.
    /// Nonfinite coordinates are treated as outside rather than routed to widgets.
    pub fn move_to(&mut self, point: Option<[f32; 2]>) -> bool {
        self.position = point.filter(|p| p.iter().all(|x| x.is_finite()));
        self.captured.is_some() || self.hit().is_some()
    }
    /// Repeated down events preserve capture and never issue another press.
    pub fn press(&mut self) -> PointerResult {
        if self.held {
            return PointerResult {
                consumed: self.captured.is_some() || self.hit().is_some(),
                action: PointerAction::None,
            };
        }
        self.held = true;
        let hit = self.hit();
        if let Some(region) = hit.filter(|r| r.enabled) {
            self.captured = Some(region.id);
            return PointerResult {
                consumed: true,
                action: PointerAction::Press(region.id),
            };
        }
        PointerResult {
            consumed: hit.is_some(),
            action: PointerAction::None,
        }
    }
    /// Release goes to the captured widget; click requires it to be topmost under
    /// the pointer at release. Dragging outside or under an overlay cancels click.
    pub fn release(&mut self) -> PointerResult {
        self.held = false;
        if let Some(id) = self.captured.take() {
            let clicked = self.hovered() == Some(id);
            return PointerResult {
                consumed: true,
                action: PointerAction::Release { id, clicked },
            };
        }
        PointerResult {
            consumed: self.hit().is_some(),
            action: PointerAction::None,
        }
    }
    /// Native focus loss clears pointer/capture and issues cancellation, never click.
    pub fn cancel(&mut self) -> PointerResult {
        self.position = None;
        self.held = false;
        let captured = self.captured.take();
        PointerResult {
            consumed: captured.is_some(),
            action: captured.map_or(PointerAction::None, PointerAction::Cancel),
        }
    }
}

/// Accessibility color-vision deficiency simulation / daltonization mode (Machado et al. 2009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorVisionMode {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl ColorVisionMode {
    /// Applies the 3×3 linear RGB transformation matrix to an `[r, g, b, a]` color,
    /// clamping output channels to `[0.0, 1.0]` and preserving alpha.
    #[must_use]
    pub fn transform_rgba(self, rgba: [f32; 4]) -> [f32; 4] {
        let m: [[f32; 3]; 3] = match self {
            Self::Normal => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            Self::Protanopia => [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
            Self::Deuteranopia => [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ],
            Self::Tritanopia => [
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ],
        };
        let r = (m[0][0] * rgba[0] + m[0][1] * rgba[1] + m[0][2] * rgba[2]).clamp(0.0, 1.0);
        let g = (m[1][0] * rgba[0] + m[1][1] * rgba[1] + m[1][2] * rgba[2]).clamp(0.0, 1.0);
        let b = (m[2][0] * rgba[0] + m[2][1] * rgba[1] + m[2][2] * rgba[2]).clamp(0.0, 1.0);
        [r, g, b, rgba[3].clamp(0.0, 1.0)]
    }
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two relative luminances in `[0.0, 1.0]`.
#[must_use]
pub fn wcag_contrast_ratio(luma_a: f32, luma_b: f32) -> f32 {
    if !luma_a.is_finite() || !luma_b.is_finite() {
        return 1.0;
    }
    let a = luma_a.clamp(0.0, 1.0);
    let b = luma_b.clamp(0.0, 1.0);
    let lighter = a.max(b);
    let darker = a.min(b);
    ((lighter + 0.05) / (darker + 0.05)).clamp(1.0, 21.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn region(id: u64) -> HitRegion {
        HitRegion {
            id: WidgetId(id),
            origin: [0.0; 2],
            size: [10.0; 2],
            enabled: true,
        }
    }
    #[test]
    fn clipping_limits_hit_area_and_hides_fully_outside_regions() {
        let original = HitRegion {
            id: WidgetId(1),
            origin: [-5.0; 2],
            size: [20.0; 2],
            enabled: true,
        };
        let clipped = original.clipped([0.0; 2], [10.0; 2]).unwrap().unwrap();
        let mut router = PointerRouter::new(1);
        router.set_regions(&[clipped]).unwrap();
        router.move_to(Some([-1.0, 5.0]));
        assert!(!router.press().consumed);
        router.release();
        router.move_to(Some([5.0; 2]));
        assert_eq!(router.press().action, PointerAction::Press(WidgetId(1)));
        assert!(original.clipped([15.0; 2], [5.0; 2]).unwrap().is_none());
        assert_eq!(
            original.clipped([0.0; 2], [0.0; 2]),
            Err(UiError::InvalidGeometry)
        );
    }
    #[test]
    fn capture_drag_leave_overlap_and_focus_cancel() {
        let mut router = PointerRouter::new(3);
        router.set_regions(&[region(1), region(2)]).unwrap();
        router.move_to(Some([5.0; 2]));
        assert_eq!(router.press().action, PointerAction::Press(WidgetId(2)));
        assert_eq!(router.press().action, PointerAction::None);
        router.move_to(None);
        assert_eq!(
            router.release().action,
            PointerAction::Release {
                id: WidgetId(2),
                clicked: false
            }
        );
        router.move_to(Some([5.0; 2]));
        router.press();
        router
            .set_regions(&[region(1), region(2), region(3)])
            .unwrap();
        assert_eq!(
            router.release().action,
            PointerAction::Release {
                id: WidgetId(2),
                clicked: false
            }
        );
        router.press();
        assert_eq!(router.cancel().action, PointerAction::Cancel(WidgetId(3)));
        assert_eq!(router.release().action, PointerAction::None);
    }
    #[test]
    fn held_pointer_cannot_capture_a_new_widget_after_removal() {
        let mut router = PointerRouter::new(1);
        router.set_regions(&[region(1)]).unwrap();
        router.move_to(Some([1.0; 2]));
        router.press();
        assert_eq!(router.set_regions(&[region(2)]), Ok(Some(WidgetId(1))));
        assert_eq!(router.press().action, PointerAction::None);
        assert_eq!(router.captured(), None);
        router.release();
        assert_eq!(router.press().action, PointerAction::Press(WidgetId(2)));
    }
    #[test]
    fn disable_remove_atomic_update_and_half_open_edges() {
        let mut router = PointerRouter::new(2);
        router.set_regions(&[region(1)]).unwrap();
        router.move_to(Some([10.0, 0.0]));
        assert!(!router.press().consumed);
        router.release();
        router.move_to(Some([0.0; 2]));
        router.press();
        assert_eq!(
            router.set_regions(&[region(1), region(1)]),
            Err(UiError::DuplicateId)
        );
        assert_eq!(router.captured(), Some(WidgetId(1)));
        assert_eq!(router.set_regions(&[]), Ok(Some(WidgetId(1))));
        let mut disabled = region(2);
        disabled.enabled = false;
        router.set_regions(&[region(1), disabled]).unwrap();
        assert!(router.press().consumed);
        assert_eq!(router.captured(), None);
        let mut invalid = region(3);
        invalid.size = [f32::NAN; 2];
        assert_eq!(
            router.set_regions(&[invalid]),
            Err(UiError::InvalidGeometry)
        );
        assert_eq!(router.hovered(), None);
    }
    #[test]
    fn color_vision_filter_preserves_neutrals_and_clamps_channels() {
        let white = [1.0, 1.0, 1.0, 0.8];
        for mode in [
            ColorVisionMode::Normal,
            ColorVisionMode::Protanopia,
            ColorVisionMode::Deuteranopia,
            ColorVisionMode::Tritanopia,
        ] {
            let out = mode.transform_rgba(white);
            for ch in 0..3 {
                assert!((out[ch] - 1.0).abs() < 1e-4);
            }
            assert!((out[3] - 0.8).abs() < 1e-6);
        }
        assert!((wcag_contrast_ratio(1.0, 0.0) - 21.0).abs() < 1e-5);
        assert!((wcag_contrast_ratio(0.5, 0.5) - 1.0).abs() < 1e-5);
    }
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;
    #[test]
    fn held_pointer_and_keyboard_continue_without_duplicate_activation() {
        let region = HitRegion {
            id: WidgetId(17),
            origin: [-0., 0.],
            size: [20., 20.],
            enabled: true,
        };
        let mut pointer = PointerRouter::new(2);
        pointer.set_regions(&[region]).unwrap();
        pointer.move_to(Some([3., 4.]));
        pointer.press();
        let saved = pointer.checkpoint();
        let mut restored = saved.prepare(2).unwrap();
        assert_eq!(pointer.press(), restored.press());
        assert_eq!(pointer.release(), restored.release());
        assert_eq!(pointer.checkpoint(), restored.checkpoint());
        let mut bad = saved.clone();
        bad.held = false;
        assert!(bad.prepare(2).is_err());
        assert!(saved.prepare(0).is_err());
        let mut bad = saved;
        bad.position = Some([f32::NAN, 0.]);
        assert!(bad.prepare(2).is_err());

        let mut focus = FocusRouter::new(2);
        focus.set_order(&[WidgetId(17), WidgetId(18)]).unwrap();
        focus.traverse(false);
        focus.press();
        let saved = focus.checkpoint();
        let mut restored = saved.prepare(2).unwrap();
        assert_eq!(focus.press(), restored.press());
        assert_eq!(focus.traverse(false), restored.traverse(false));
        // Cancelled activation retains held until release; a new down cannot click.
        let mut restored = focus.checkpoint().prepare(2).unwrap();
        assert_eq!(focus.press(), restored.press());
        assert_eq!(focus.release(), restored.release());
        assert_eq!(focus.press(), restored.press());
        assert_eq!(focus.release(), restored.release());
        let mut bad = saved;
        bad.held = false;
        assert!(bad.prepare(2).is_err());
    }
}
