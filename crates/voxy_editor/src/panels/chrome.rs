//! Navigation, empty scene and toolbar painted by the same mesh as their hit regions.
use super::{Action, Panels};
use glam::Vec2;
use voxy_render::SpriteBatch;

type Color = [f32; 4];
type Draw = Result<(), Box<dyn std::error::Error>>;

const CANVAS: Color = [0.007, 0.009, 0.012, 1.0];
pub(super) const PANEL: Color = [0.014, 0.018, 0.024, 1.0];
pub(super) const OUTLINE: Color = [0.044, 0.053, 0.067, 1.0];
pub(super) const RED: Color = [0.96, 0.23, 0.20, 1.0];
pub(super) const BLUE: Color = [0.17, 0.45, 0.98, 1.0];
pub(super) const FIELD: Color = [0.008, 0.011, 0.016, 1.0];
pub(super) const HEADER: Color = [0.022, 0.029, 0.038, 1.0];
const GRID: Color = [0.013, 0.017, 0.022, 1.0];
pub(super) const MINT: Color = [0.156, 0.822, 0.539, 1.0];
pub(super) const MUTED: Color = [0.382, 0.445, 0.512, 1.0];
pub(super) const SELECTED: Color = [0.020, 0.103, 0.091, 1.0];
pub(super) const INK: Color = [0.005, 0.022, 0.017, 1.0];

fn cube(batch: &mut SpriteBatch, center: Vec2, size: Vec2) -> Draw {
    let x = center.x;
    let y = center.y;
    // Fill the three isometric faces with horizontal spans on the atlas.
    for row in 0..64 {
        let t = row as f32 + 0.5;
        let top = y - 32. + row as f32;
        if t < 32. {
            let h = t.min(32. - t) * 1.6875;
            Panels::solid(batch, [x - h, top, h * 2., 1.], size, MINT)?;
        }
        if t > 16. {
            let inner = (32. - t).max(0.) * 1.6875;
            let outer = (64. - t).min(16.) * 1.6875;
            let w = outer - inner;
            Panels::solid(
                batch,
                [x - outer, top, w, 1.],
                size,
                [0.026, 0.34, 0.26, 1.],
            )?;
            Panels::solid(
                batch,
                [x + inner, top, w, 1.],
                size,
                [0.048, 0.56, 0.39, 1.],
            )?;
        }
    }
    Ok(())
}

impl Panels {
    /// Four small steps at the corners preserve the original rectangular hit target.
    pub(super) fn tile(batch: &mut SpriteBatch, rect: [f32; 4], size: Vec2, color: Color) -> Draw {
        let [x, y, w, h] = rect;
        if w < 8. || h < 8. {
            return Self::solid(batch, rect, size, color);
        }
        Self::solid(batch, [x, y + 2., w, h - 4.], size, color)?;
        for edge in [y, y + h - 1.] {
            Self::solid(batch, [x + 2., edge, w - 4., 1.], size, color)?;
        }
        for edge in [y + 1., y + h - 2.] {
            Self::solid(batch, [x + 1., edge, w - 2., 1.], size, color)?;
        }
        Ok(())
    }

    pub(super) fn rails(batch: &mut SpriteBatch, size: Vec2, left: f32, right: f32) -> Draw {
        for (x, width) in [(0., left), (size.x - right, right)] {
            Self::solid(batch, [x, 0., width, size.y], size, PANEL)?;
            Self::solid(batch, [x, 0., width, 36.], size, HEADER)?;
            Self::solid(batch, [x, 35., width, 1.], size, OUTLINE)?;
        }
        for x in [left - 1., size.x - right] {
            Self::solid(batch, [x, 0., 1., size.y], size, OUTLINE)?;
        }
        Ok(())
    }

    pub(super) fn centered(
        &self,
        batch: &mut SpriteBatch,
        center: Vec2,
        size: Vec2,
        text: &str,
        color: Color,
    ) -> Draw {
        let width = self.measure(text);
        let pen = (center - Vec2::new(width * 0.5, -5.)).round();
        self.label(batch, text, pen, width + 1., size, color)
    }

    pub(super) fn empty_scene(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        left: f32,
        rx: f32,
        show_inspector: bool,
    ) -> Draw {
        let w = rx - left;
        let center = Vec2::new(left + w / 2., size.y * 0.5).round();
        Self::solid(batch, [left, 0., w, size.y], size, CANVAS)?;
        // Fixed upper bound also covers unusually large virtual monitors.
        let spacing = (size.max_element() / 100.).max(32.).ceil();
        for i in 0..(w / spacing) as usize {
            let x = center.x + ((i as f32) - (w / spacing).floor() * 0.5) * spacing;
            if x >= left && x < rx {
                Self::solid(batch, [x, 0., 1., size.y], size, GRID)?;
            }
        }
        for i in 0..(size.y / spacing) as usize {
            let y = center.y + (i as f32 - (size.y / spacing).floor() * 0.5) * spacing;
            Self::solid(batch, [left, y, w, 1.], size, GRID)?;
        }
        self.label(
            batch,
            "No objects",
            Vec2::new(
                12.,
                if self.project_bar_height(size, left, false).is_some() {
                    super::commands::TREE_ORIGIN + 20.
                } else {
                    60.
                },
            ),
            left - 18.,
            size,
            MUTED,
        )?;
        if show_inspector {
            self.label(
                batch,
                "No selection",
                Vec2::new(rx + 12., 60.),
                size.x - rx - 18.,
                size,
                MUTED,
            )?;
        }
        if w < 204. || size.y < 440. || self.resource_notice.is_some() {
            return Ok(());
        }
        let card_width = (w - 20.).min(362.);
        let x = center.x - card_width / 2.;
        Self::solid(
            batch,
            [x - 1., center.y - 117., card_width + 2., 234.],
            size,
            OUTLINE,
        )?;
        Self::solid(batch, [x, center.y - 116., card_width, 232.], size, PANEL)?;
        cube(batch, center - Vec2::new(0., 55.), size)?;
        self.centered(batch, center, size, "Empty scene", [0.93, 0.96, 1., 1.])?;
        let hint = if card_width >= 260. {
            if self.build_label.is_some() {
                "Drop a GLB or OBJ here to import."
            } else {
                "Create your first object to begin."
            }
        } else {
            "Start with an object."
        };
        self.centered(batch, center + Vec2::new(0., 25.), size, hint, MUTED)?;
        let r = [center.x - 81., center.y + 52., 162., 36.];
        Self::solid(batch, r, size, MINT)?;
        self.centered(
            batch,
            center + Vec2::new(0., 70.),
            size,
            if self.build_label.is_some() {
                "+  Add cube"
            } else {
                "+  Create object"
            },
            INK,
        )?;
        self.regions.push((r, Action::FirstObject));
        Ok(())
    }

    pub(super) fn toolbar_button(
        &self,
        batch: &mut SpriteBatch,
        size: Vec2,
        rect: [f32; 4],
        label: &str,
        action: Action,
        enabled: bool,
    ) -> Draw {
        let [x, y, w, h] = rect;
        let (fill, ink) = match action {
            _ if !enabled => (PANEL, MUTED),
            Action::Play if label.starts_with("Stop") => {
                ([0.32, 0.068, 0.055, 1.], [1., 0.77, 0.7, 1.])
            }
            Action::Play => (MINT, INK),
            Action::BuildGame | Action::RunBuiltGame | Action::StepPlay | Action::PausePlay => {
                (SELECTED, MINT)
            }
            Action::AddCube | Action::AddDecal | Action::TriggerDecal | Action::Duplicate => {
                (HEADER, MINT)
            }
            Action::Delete => (HEADER, [0.97, 0.52, 0.45, 1.]),
            _ => (HEADER, [0.79, 0.84, 0.9, 1.]),
        };
        Self::tile(batch, [x + 2., y, w - 4., h - 1.], size, fill)?;
        self.label(batch, label, Vec2::new(x + 9., y + 16.), w - 14., size, ink)
    }
}
