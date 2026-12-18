//! Host-testable browser pointer geometry shared by the wasm project host.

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

#[cfg(test)]
mod tests {
    use super::*;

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
