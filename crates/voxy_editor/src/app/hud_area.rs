//! Game controls in Play use local, physical pixels. The profiler reserves
//! the two editor rails. A shared area maps drawing, input and accessibility.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HudArea {
    pub origin: f32,
    pub size: Vec2,
    pub top: f32,
    width: f32,
    height: f32,
}

impl HudArea {
    fn new(viewport: Vec2, scale: f32, rails: bool) -> Self {
        let (left, right) = if rails {
            let (left, right) = panels::side_widths(viewport / scale);
            ((left * scale).round(), (right * scale).round())
        } else {
            (0., 0.)
        };
        Self {
            origin: left,
            top: 0.,
            height: viewport.y.max(1.),
            size: Vec2::new((viewport.x - left - right).max(1.), viewport.y.max(1.)),
            width: viewport.x.max(1.),
        }
    }

    pub(crate) fn local(self, cursor: Vec2) -> Vec2 {
        cursor - Vec2::new(self.origin, self.top)
    }

    pub(crate) fn hit(self, cursor: Vec2) -> Option<[f32; 2]> {
        let p = self.local(cursor);
        (p.cmpge(Vec2::ZERO).all() && p.cmplt(self.size).all()).then_some(p.to_array())
    }

    fn transform(self) -> Mat4 {
        // Glyphs are laid out at the available width before normalization,
        // so this maps clip coordinates without stretching the type.
        let x = (2. * self.origin + self.size.x) / self.width - 1.;
        let y = 1. - (2. * self.top + self.size.y) / self.height;
        Mat4::from_translation(Vec3::new(x, y, 0.))
            * Mat4::from_scale(Vec3::new(
                self.size.x / self.width,
                self.size.y / self.height,
                1.,
            ))
    }

    pub(crate) fn prepare(self, graphics: &mut Graphics) -> Result<(), EditorError> {
        if self.origin == 0. && self.top == 0. {
            graphics.hud_transform = None;
        } else {
            let matrix = self.transform();
            if let Some((previous, transform)) = &mut graphics.hud_transform {
                if *previous != matrix {
                    transform.update(&graphics.queue, matrix)?;
                    *previous = matrix;
                }
            } else {
                let transform = graphics
                    .renderer
                    .create_transform(&graphics.device, matrix)?;
                graphics.hud_transform = Some((matrix, transform));
            }
        }
        Ok(())
    }
}

impl App {
    pub(crate) fn hud_area(&self, viewport: Vec2) -> HudArea {
        let scale = self.window.as_ref().map_or(1., |w| w.scale_factor() as f32);
        let profile = self.play.playing.is_some()
            && !self.standalone
            && self.inspector == InspectorMode::Profiler;
        let mut area = HudArea::new(viewport, scale, profile || self.designing_ui());
        if self.designing_ui() {
            area.top = (self.editor_toolbar_height(viewport / scale) * scale).round();
            area.size.y = (area.height - area.top).max(1.);
        }
        area
    }

    pub(crate) fn window_hud_area(&self) -> HudArea {
        self.hud_area(self.window.as_ref().map_or(Vec2::new(1280., 720.), |w| {
            let size = w.inner_size();
            Vec2::new(size.width as f32, size.height as f32)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_edges_and_input_share_physical_pixels_even_on_hidpi_displays() {
        for scale in [1., 1.25, 1.5, 2.] {
            for width in [480., 1024., 1136., 1280., 1920.] {
                let size = Vec2::new(width, 800.) * scale;
                let normal = HudArea::new(size, scale, false);
                assert_eq!(normal.size, size);
                assert_eq!(normal.transform(), Mat4::IDENTITY);
                let area = HudArea::new(size, scale, true);
                let left = area.origin;
                let right = left + area.size.x;
                assert!(left > 0. && right < size.x);
                assert_eq!(area.hit(Vec2::new(left, 4.)), Some([0., 4.]));
                assert_eq!(area.hit(Vec2::new(left - 1., 4.)), None);
                assert_eq!(area.hit(Vec2::new(right, 4.)), None);
                for x in [0., 0.1, 0.5, 0.9, 1.] {
                    let ndc = area
                        .transform()
                        .transform_point3(Vec3::new(2. * x - 1., 0., 0.));
                    let pixel = (ndc.x + 1.) * size.x * 0.5;
                    assert!((pixel - left - area.size.x * x).abs() < 0.001);
                }
            }
        }
    }
}
