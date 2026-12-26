//! Host-testable browser pointer and wheel geometry shared by the wasm project
//! host.

/// CSS pixels per `WheelEvent` line (`DOM_DELTA_LINE`). Matches the native
/// player's 40-pixel wheel line so line-scrolling feels the same in both hosts.
pub(crate) const WHEEL_LINE_PIXELS: f64 = 40.0;

/// Fraction of the canvas CSS extent scrolled by one `DOM_DELTA_PAGE` event.
pub(crate) const WHEEL_PAGE_FRACTION: f64 = 0.9;

/// Largest per-axis wheel scroll delta admitted from one event, in viewport
/// (backing-store) pixels. A malformed or absurd DOM delta must not jump a
/// scroll container across its whole content range in a single event.
pub(crate) const MAX_WHEEL_DELTA: f64 = 4096.0;

/// CSS rectangle and backing-store size of the scene canvas.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CanvasMapping {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) css_width: f64,
    pub(crate) css_height: f64,
    pub(crate) canvas_width: f64,
    pub(crate) canvas_height: f64,
}

/// Maps a DOM client point through the canvas CSS rectangle to viewport-local
/// backing-store pixels.
///
/// The browser host renders and hit-tests scene UI in backing-store (canvas
/// pixel) units: `canvas.width` / `canvas.height`. CSS layout and
/// `devicePixelRatio` scaling change the mapping from `clientX` / `clientY`,
/// so this applies the same ratio as the existing click path. The lower bound
/// is inclusive and the upper bound is exclusive, matching the DOM hit box.
/// Returns `None` for non-finite inputs, zero-sized rectangles or canvases,
/// and points outside the visible canvas box.
#[must_use]
pub(crate) fn canvas_client_point(
    client_x: f64,
    client_y: f64,
    canvas: CanvasMapping,
) -> Option<[f32; 2]> {
    if !client_x.is_finite()
        || !client_y.is_finite()
        || !canvas.left.is_finite()
        || !canvas.top.is_finite()
        || !canvas.css_width.is_finite()
        || !canvas.css_height.is_finite()
        || !canvas.canvas_width.is_finite()
        || !canvas.canvas_height.is_finite()
        || canvas.css_width <= 0.0
        || canvas.css_height <= 0.0
        || canvas.canvas_width <= 0.0
        || canvas.canvas_height <= 0.0
        || client_x < canvas.left
        || client_y < canvas.top
        || client_x >= canvas.left + canvas.css_width
        || client_y >= canvas.top + canvas.css_height
    {
        return None;
    }
    let x = (client_x - canvas.left) * canvas.canvas_width / canvas.css_width;
    let y = (client_y - canvas.top) * canvas.canvas_height / canvas.css_height;
    let point = [x as f32, y as f32];
    (point[0].is_finite() && point[1].is_finite()).then_some(point)
}

/// Converts a DOM `WheelEvent` delta into viewport-local backing-store pixels
/// for `SceneUiRuntime::scroll_at`.
///
/// `delta_x` / `delta_y` are the browser's content-motion deltas, where a
/// positive `deltaY` scrolls down (reveals content below). `scroll_at` uses the
/// same convention (positive deltas reveal content right/down), so the sign is
/// preserved -- unlike winit, whose positive Y means scroll up and is negated
/// by the native player. `delta_mode` is `WheelEvent.deltaMode`: `0` pixel,
/// `1` line, `2` page. Pixel deltas are CSS pixels, line deltas are
/// [`WHEEL_LINE_PIXELS`] CSS pixels each and a page is
/// [`WHEEL_PAGE_FRACTION`] of the canvas CSS extent; the result is then scaled
/// into backing-store pixels exactly like pointer coordinates (the canvas is
/// `scale_x` / `scale_y` backing pixels per CSS pixel). Each axis is clamped
/// to ±[`MAX_WHEEL_DELTA`] viewport pixels.
///
/// Returns `None` for non-finite deltas or geometry, non-positive geometry or
/// scale, or an unknown `delta_mode`.
#[must_use]
pub(crate) fn wheel_scroll_delta(
    delta_x: f64,
    delta_y: f64,
    delta_mode: u32,
    css_width: f64,
    css_height: f64,
    scale_x: f64,
    scale_y: f64,
) -> Option<[f32; 2]> {
    if !delta_x.is_finite()
        || !delta_y.is_finite()
        || !css_width.is_finite()
        || !css_height.is_finite()
        || !scale_x.is_finite()
        || !scale_y.is_finite()
        || css_width <= 0.0
        || css_height <= 0.0
        || scale_x <= 0.0
        || scale_y <= 0.0
    {
        return None;
    }
    let (unit_x, unit_y) = match delta_mode {
        0 => (1.0, 1.0),
        1 => (WHEEL_LINE_PIXELS, WHEEL_LINE_PIXELS),
        2 => (
            css_width * WHEEL_PAGE_FRACTION,
            css_height * WHEEL_PAGE_FRACTION,
        ),
        _ => return None,
    };
    let x = (delta_x * unit_x * scale_x).clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA) as f32;
    let y = (delta_y * unit_y * scale_y).clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA) as f32;
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_scroll_delta_scales_dom_pixels_to_backing_store_pixels() {
        // DOM deltaY > 0 scrolls down; scroll_at positive deltas reveal content
        // below. A 640x360 CSS canvas with a 1280x720 backing store scales by 2.
        assert_eq!(
            wheel_scroll_delta(10.0, -20.0, 0, 640.0, 360.0, 2.0, 2.0),
            Some([20.0, -40.0])
        );
        // At device pixel ratio 1 a pixel delta passes through unchanged.
        assert_eq!(
            wheel_scroll_delta(0.0, 100.0, 0, 640.0, 360.0, 1.0, 1.0),
            Some([0.0, 100.0])
        );
    }

    #[test]
    fn wheel_scroll_delta_normalizes_line_and_page_dom_modes() {
        // One line is 40 CSS pixels before the CSS-to-backing scaling: this is
        // the same 40-pixel step the native player uses for a wheel line.
        assert_eq!(
            wheel_scroll_delta(0.0, 3.0, 1, 640.0, 360.0, 2.0, 2.0),
            Some([0.0, 240.0])
        );
        // A page scrolls 90% of the canvas extent (in backing pixels).
        assert_eq!(
            wheel_scroll_delta(0.0, 1.0, 2, 640.0, 360.0, 2.0, 2.0),
            Some([0.0, 648.0])
        );
        let page = wheel_scroll_delta(-1.0, 0.0, 2, 640.0, 360.0, 1.0, 1.0).unwrap();
        assert!((page[0] + 576.0).abs() < 1e-3, "{page:?}");
    }

    #[test]
    fn wheel_scroll_delta_clamps_large_deltas_and_rejects_invalid_input() {
        assert_eq!(
            wheel_scroll_delta(1e12, -1e12, 0, 640.0, 360.0, 2.0, 2.0),
            Some([4096.0, -4096.0])
        );
        assert_eq!(
            wheel_scroll_delta(0.0, 0.0, 0, 640.0, 360.0, 2.0, 2.0),
            Some([0.0, 0.0])
        );
        for invalid in [
            wheel_scroll_delta(f64::NAN, 1.0, 0, 640.0, 360.0, 2.0, 2.0),
            wheel_scroll_delta(0.0, f64::INFINITY, 0, 640.0, 360.0, 2.0, 2.0),
            wheel_scroll_delta(0.0, 1.0, 3, 640.0, 360.0, 2.0, 2.0),
            wheel_scroll_delta(0.0, 1.0, 0, 0.0, 360.0, 2.0, 2.0),
            wheel_scroll_delta(0.0, 1.0, 0, 640.0, 360.0, f64::NAN, 2.0),
            wheel_scroll_delta(0.0, 1.0, 0, 640.0, 360.0, 2.0, 0.0),
        ] {
            assert_eq!(invalid, None);
        }
    }

    fn mapping() -> CanvasMapping {
        CanvasMapping {
            left: 10.0,
            top: 20.0,
            css_width: 640.0,
            css_height: 360.0,
            canvas_width: 1280.0,
            canvas_height: 720.0,
        }
    }

    #[test]
    fn canvas_client_point_scales_css_rect_into_backing_pixels() {
        // A 1280x720 backing store shown in a 640x360 CSS box offset to
        // (10, 20): the middle maps to the middle, with DPR 2 honoured.
        assert_eq!(
            canvas_client_point(330.0, 110.0, mapping()),
            Some([640.0, 180.0])
        );
        // Unscaled 1:1 CSS/backing mapping at the inclusive top-left corner.
        let unscaled = CanvasMapping {
            left: 10.0,
            top: 20.0,
            css_width: 100.0,
            css_height: 50.0,
            canvas_width: 100.0,
            canvas_height: 50.0,
        };
        assert_eq!(canvas_client_point(10.0, 20.0, unscaled), Some([0.0, 0.0]));
        // A fractional scale keeps the same formula as the click path.
        let scaled = CanvasMapping {
            left: 100.0,
            top: 20.0,
            css_width: 1920.0,
            css_height: 1080.0,
            canvas_width: 960.0,
            canvas_height: 540.0,
        };
        let point = canvas_client_point(105.0, 20.0, scaled).expect("inside the scaled canvas");
        assert_eq!(point, [2.5, 0.0]);
    }

    #[test]
    fn canvas_client_point_rejects_outside_degenerate_and_non_finite_inputs() {
        assert_eq!(canvas_client_point(10.0, 20.0, mapping()), Some([0.0, 0.0]));
        // The right/bottom edges are exclusive, like Element.getBoundingClientRect hit tests.
        assert_eq!(canvas_client_point(650.0, 20.0, mapping()), None);
        assert_eq!(canvas_client_point(10.0, 380.0, mapping()), None);
        assert_eq!(canvas_client_point(9.0, 20.0, mapping()), None);
        // Zero-sized CSS boxes or backing stores cannot be mapped.
        let zero_css = CanvasMapping {
            css_width: 0.0,
            ..mapping()
        };
        assert_eq!(canvas_client_point(10.0, 20.0, zero_css), None);
        let zero_canvas = CanvasMapping {
            canvas_width: 0.0,
            ..mapping()
        };
        assert_eq!(canvas_client_point(10.0, 20.0, zero_canvas), None);
        // Non-finite client, rect and canvas values are rejected rather than cast.
        assert_eq!(canvas_client_point(f64::NAN, 20.0, mapping()), None);
        assert_eq!(canvas_client_point(10.0, f64::INFINITY, mapping()), None);
        let nan_canvas = CanvasMapping {
            canvas_width: f64::NAN,
            ..mapping()
        };
        assert_eq!(canvas_client_point(10.0, 20.0, nan_canvas), None);
    }
}
