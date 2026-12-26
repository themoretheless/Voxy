//! Screen-space HUD and the inverse transform used for touches. The world
//! still uses the entire surface, including the edges behind system gestures.
use glam::{Mat4, Vec2, Vec3};
use winit::window::Window;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub rect: [u32; 4],
    pub size: Vec2,
    scale: f32,
    pub transform: Mat4,
}

#[cfg(target_os = "android")]
fn content(window: &Window) -> Option<[i32; 4]> {
    use winit::platform::android::WindowExtAndroid;
    let rect = window.content_rect();
    Some([rect.left, rect.top, rect.right, rect.bottom])
}

#[cfg(not(target_os = "android"))]
fn content(_: &Window) -> Option<[i32; 4]> {
    None
}

impl Layout {
    pub fn for_window(size: [u32; 2], window: &Window) -> Self {
        Self::new(size, window.scale_factor() as f32, content(window))
    }

    fn new([w, h]: [u32; 2], density: f32, content: Option<[i32; 4]>) -> Self {
        debug_assert!(w > 0 && h > 0);
        let [x, y, right, bottom] = bounds(w, h, density, content);
        let (width, height) = (right - x, bottom - y);
        let scale = super::hud_scale([width, height], density);
        let pixels = Vec2::new(width as f32, height as f32);
        let screen = Vec2::new(w as f32, h as f32);
        let ratio = pixels / screen;
        let center = Vec2::new(
            (2. * x as f32 + pixels.x) / screen.x - 1.,
            1. - (2. * y as f32 + pixels.y) / screen.y,
        );
        Self {
            rect: [x, y, width, height],
            size: pixels / scale,
            scale,
            transform: Mat4::from_translation(center.extend(0.))
                * Mat4::from_scale(Vec3::new(ratio.x, ratio.y, 1.)),
        }
    }

    pub fn logical(self, pixel: Vec2) -> Vec2 {
        let [x, y, ..] = self.rect;
        (pixel - Vec2::new(x as f32, y as f32)) / self.scale
    }
}

fn bounds(w: u32, h: u32, density: f32, content: Option<[i32; 4]>) -> [u32; 4] {
    let Some(rect) = content else {
        return [0, 0, w, h];
    };
    // A fullscreen NativeActivity may report the full window even where
    // the system can take over a swipe. Reserve space for navigation in
    // density-independent pixels, including before the first rect callback.
    let margin = |dp: f32, extent: u32| ((density * dp).ceil() as u32).min(extent / 6);
    let side = margin(16., w);
    let safe = [side, margin(16., h), w - side, h - margin(40., h)];
    let [x, y, right, bottom] = rect.map(|v| v.max(0) as u32);
    if x >= right || y >= bottom || right > w || bottom > h {
        return safe;
    }
    let constrained = [
        x.max(safe[0]),
        y.max(safe[1]),
        right.min(safe[2]),
        bottom.min(safe[3]),
    ];
    if constrained[0] < constrained[2] && constrained[1] < constrained[3] {
        constrained
    } else {
        [x, y, right, bottom]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_button_and_its_hit_test_share_the_displayed_pixels() {
        let hud = Layout::new([2340, 1080], 2.75, Some([0, 0, 2340, 1080]));
        assert_eq!(hud.rect, [44, 44, 2252, 926]);
        let screen = Vec2::new(2340., 1080.);
        for p in [Vec2::ZERO, Vec2::ONE, Vec2::new(470. / 960., 500. / 540.)] {
            let ndc = (p * 2. - 1.) * Vec2::new(1., -1.);
            let displayed = hud.transform.transform_point3(ndc.extend(0.)).truncate();
            let pixel = (displayed * Vec2::new(1., -1.) + 1.) * 0.5 * screen;
            assert!(pixel.y <= 970.001);
            assert!((hud.logical(pixel) / hud.size).abs_diff_eq(p, 1e-6));
        }
        assert!(hud.logical(Vec2::new(1145., 1000.)).y > hud.size.y);
    }

    #[test]
    fn asymmetric_system_insets_and_zero_or_stale_callbacks_are_bounded() {
        let portrait = Layout::new([1080, 2340], 3., Some([60, 128, 1080, 2200]));
        assert_eq!(portrait.rect, [60, 128, 972, 2072]);
        let empty = Layout::new([1080, 2340], 3., Some([0; 4]));
        assert_eq!(
            empty,
            Layout::new([1080, 2340], 3., Some([0, 0, 2340, 1080]))
        );
        assert_eq!(empty.rect, [48, 48, 984, 2172]);
        assert_eq!(Layout::new([1, 1], 3., Some([0; 4])).size, Vec2::ONE);
        assert_eq!(Layout::new([800, 500], 1., None).transform, Mat4::IDENTITY);
    }
}
