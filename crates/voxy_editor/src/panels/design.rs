//! UI canvas handles, palette and percentage inspector. Drawing and pointer
//! targets share the same logical rectangles at fractional display scales.
use super::{Action, Panels, chrome::*};
use crate::ui_design::{self, Command, Widget};
use glam::Vec2;
use voxy_gameplay::UiTextAlign;
use voxy_render::SpriteBatch;
use voxy_scene::SceneObject;

type Draw = Result<(), Box<dyn std::error::Error>>;

struct Rail<'a> {
    panels: &'a mut Panels,
    batch: &'a mut SpriteBatch,
    size: Vec2,
    x: f32,
    w: f32,
    field: Option<(usize, &'a str)>,
}

impl Rail<'_> {
    fn note(&mut self, y: f32, text: &str, color: [f32; 4]) -> Draw {
        if y + 4. <= self.size.y {
            self.panels.label(
                self.batch,
                text,
                Vec2::new(self.x, y),
                self.w,
                self.size,
                color,
            )?;
        }
        Ok(())
    }
    fn button(&mut self, rect: [f32; 4], text: &str, cmd: Command, active: bool) -> Draw {
        let [x, y, w, h] = rect;
        if w < 12. || y + h > self.size.y {
            return Ok(());
        }
        Panels::tile(
            self.batch,
            rect,
            self.size,
            if active { SELECTED } else { OUTLINE },
        )?;
        if w >= self.panels.measure(text) + 2. {
            self.panels.centered(
                self.batch,
                Vec2::new(x + w * 0.5, y + h * 0.5),
                self.size,
                text,
                if active { MINT } else { [0.83, 0.89, 0.96, 1.] },
            )?;
        }
        self.panels.regions.push((rect, Action::GameUi(cmd)));
        Ok(())
    }
    fn input(&mut self, rect: [f32; 3], name: &str, index: usize, value: &str) -> Draw {
        let [x, y, w] = rect;
        if y + 27. > self.size.y || w < 60. {
            return Ok(());
        }
        let label_width = (self.panels.measure(name) + 7.).min(w * 0.55);
        self.panels.label(
            self.batch,
            name,
            Vec2::new(x, y + 18.),
            label_width,
            self.size,
            MUTED,
        )?;
        let target = [x + label_width, y, w - label_width, 26.];
        let editing = self.field.filter(|(i, _)| *i == index);
        Panels::tile(
            self.batch,
            target,
            self.size,
            if editing.is_some() { SELECTED } else { FIELD },
        )?;
        if let Some((_, draft)) = editing {
            self.draft(target, draft)?;
        } else {
            let action;
            let visible = if index == 8
                && let Some(scene) = value.strip_prefix("voxy.scene.load:")
            {
                action = format!("Load  {scene}");
                &action
            } else {
                value
            };
            let text = self.panels.abbreviate(visible, target[2] - 9.);
            self.panels.label(
                self.batch,
                &text,
                Vec2::new(target[0] + 5., y + 18.),
                target[2] - 9.,
                self.size,
                [0.85, 0.91, 0.97, 1.],
            )?;
        }
        self.panels.regions.push((target, Action::Field(index)));
        Ok(())
    }
    fn draft(&mut self, [x, y, w, _]: [f32; 4], text: &str) -> Draw {
        let caret = self.panels.ui_caret.unwrap_or(ui_design::Caret {
            position: text.len(),
            selection: None,
        });
        let width = (w - 11.).max(0.);
        let range = self.panels.caret_window(text, caret.position, width);
        let at = |i: usize| {
            x + 5.
                + self
                    .panels
                    .measure(&text[range.start..i.clamp(range.start, range.end)])
        };
        if let Some((start, end)) = caret.selection {
            let l = at(start);
            let r = at(end);
            if r > l {
                Panels::solid(
                    self.batch,
                    [l, y + 3., r - l, 20.],
                    self.size,
                    [0.02, 0.27, 0.28, 1.],
                )?;
            }
        }
        let cursor = at(caret.position);
        self.panels.label(
            self.batch,
            &text[range],
            Vec2::new(x + 5., y + 18.),
            width,
            self.size,
            MINT,
        )?;
        Panels::solid(self.batch, [cursor, y + 4., 1.3, 18.], self.size, MINT)
    }

    fn palette(&mut self) -> Draw {
        let x = self.x;
        let w = self.w;
        self.note(57., "Game UI", MINT)?;
        if w >= 150.
            && !self
                .panels
                .regions
                .iter()
                .any(|(_, a)| *a == Action::GameUi(Command::Toggle))
        {
            self.button(
                [x + w - 84., 39., 84., 25.],
                "Scene  U",
                Command::Toggle,
                false,
            )?;
        }
        let labels = if w >= 202. {
            ["+ Text", "+ Button", "+ Panel"]
        } else {
            ["Text", "Button", "Panel"]
        };
        let unit = (w - 8.) / 3.;
        for (i, kind) in [Widget::Label, Widget::Button, Widget::Panel]
            .iter()
            .enumerate()
        {
            self.button(
                [x + i as f32 * (unit + 4.), 76., unit, 29.],
                labels[i],
                Command::Add(*kind),
                false,
            )?;
        }
        Ok(())
    }
    fn swatches(&mut self, color: [f32; 4]) -> Draw {
        let x = self.x;
        let w = self.w;
        self.note(294., "Background", MUTED)?;
        if self.size.y >= 330. {
            let unit = (w - 16.) / 5.;
            for (i, &c) in ui_design::SWATCHES.iter().enumerate() {
                let a = x + i as f32 * (unit + 4.);
                let rect = [a, 302., unit, 26.];
                Panels::tile(
                    self.batch,
                    rect,
                    self.size,
                    if color[..3] == c[..3] { MINT } else { OUTLINE },
                )?;
                Panels::tile(self.batch, [a + 2., 304., unit - 4., 22.], self.size, c)?;
                self.panels
                    .regions
                    .push((rect, Action::GameUi(Command::Color(i))));
            }
        }
        Ok(())
    }
    fn properties(&mut self, object: &SceneObject, ui: &voxy_gameplay::UiElement) -> Draw {
        let x = self.x;
        let w = self.w;
        let half = (w - 6.) * 0.5;
        let namew = (w - 85.).max(1.);
        self.panels.label(
            self.batch,
            &object.name,
            Vec2::new(x, 138.),
            namew,
            self.size,
            [0.92, 0.95, 1., 1.],
        )?;
        self.button(
            [x + w - 78., 119., 78., 26.],
            if ui.enabled { "Enabled" } else { "Disabled" },
            Command::Enabled,
            ui.enabled,
        )?;
        self.note(170., "Layout   %", MUTED)?;
        for (i, (name, value)) in [
            ("X", ui.origin[0]),
            ("Y", ui.origin[1]),
            ("W", ui.size[0]),
            ("H", ui.size[1]),
        ]
        .iter()
        .enumerate()
        {
            let a = x + (i % 2) as f32 * (half + 6.);
            let y = 178. + (i / 2) as f32 * 32.;
            self.input([a, y, half], name, i, &format!("{:.2}", value * 100.))?;
        }
        self.input([x, 242., half], "Layer", 4, &ui.layer.to_string())?;
        self.input(
            [x + half + 6., 242., half],
            "A %",
            5,
            &format!("{:.1}", ui.color[3] * 100.),
        )?;
        self.swatches(ui.color)?;
        let mut y = 347.;
        if let Some(text) = &ui.text {
            self.input([x, y, w], "Text", 6, &text.content)?;
            self.input([x, y + 32., w], "Size", 7, &format!("{:.1}", text.size))?;
            self.input([x, y + 64., w], "Font", 10, &text.font)?;
            let center = object
                .components
                .get(ui_design::ALIGNMENT)
                .and_then(|v| v.get("align")?.as_str())
                .unwrap_or("start");
            let unit = (w - 8.) / 3.;
            for (i, (key, label, align)) in [
                ("start", "Left", UiTextAlign::Start),
                ("center", "Center", UiTextAlign::Center),
                ("end", "Right", UiTextAlign::End),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    [x + i as f32 * (unit + 4.), y + 98., unit, 26.],
                    label,
                    Command::Align(align),
                    center == key,
                )?;
            }
            y += 143.;
        }
        self.input([x, y, w], "Action", 8, ui.action.as_deref().unwrap_or("—"))?;
        let tip = object
            .components
            .get(ui_design::HINT)
            .and_then(|v| v.get("text")?.as_str());
        self.input([x, y + 32., w], "Tip", 9, tip.unwrap_or("—"))?;
        let hint = match self.panels.ui_canvas {
            None => "Outside this view or hidden",
            Some(c) if !c.free => "Position relative to parent",
            Some(c) if c.moving => "Release to apply",
            Some(_) => "Drag to move or resize",
        };
        self.note(y + 87., hint, MUTED)?;
        self.note(y + 112., "Enter   Apply    Esc   Cancel", MUTED)?;
        self.note(y + 137., "F6   Test in Play", MUTED)?;
        Ok(())
    }
}

impl Panels {
    pub(super) fn ui_tools(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        left: f32,
        selected: bool,
    ) -> Draw {
        let y = size.y - 132.;
        Self::solid(batch, [0., y, left, 1.], size, OUTLINE)?;
        self.label(
            batch,
            "Game interface",
            Vec2::new(10., y + 22.),
            left - 14.,
            size,
            MUTED,
        )?;
        let width = (left - 12.) * 0.5;
        for (i, (label, action, enabled)) in [
            ("Duplicate", Action::Duplicate, selected),
            ("Delete", Action::Delete, selected),
            (
                "Undo   Z",
                Action::Tool(super::Tool::Undo),
                self.tools.can_undo,
            ),
            (
                "Redo   Y",
                Action::Tool(super::Tool::Redo),
                self.tools.can_redo,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = [
                6. + (i % 2) as f32 * width,
                y + 32. + (i / 2) as f32 * 31.,
                width,
                27.,
            ];
            self.toolbar_button(batch, size, rect, label, action, enabled)?;
            if enabled {
                self.regions.push((rect, action));
            }
        }
        self.label(
            batch,
            "U    Return to scene",
            Vec2::new(10., y + 115.),
            left - 14.,
            size,
            MUTED,
        )
    }

    pub(super) fn ui_inspector(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        object: Option<&SceneObject>,
        field: Option<(usize, &str)>,
    ) -> Draw {
        let (_, right) = super::side_widths(size);
        if right < 142. || size.y < 146. {
            return Ok(());
        }
        let mut rail = Rail {
            panels: self,
            batch,
            size,
            x: size.x - right + 12.,
            w: right - 24.,
            field,
        };
        rail.palette()?;
        if let Some(object) = object
            && object.components.contains_key(ui_design::ELEMENT)
        {
            let ui = ui_design::read(object)?;
            rail.properties(object, &ui)?;
        } else {
            rail.note(147., "Select UI on the canvas", MUTED)?;
            rail.note(170., "or add an element above.", MUTED)?;
        }
        if let Some(c) = self.ui_canvas {
            let [x, y, w, h] = c.rect;
            let t = 1.5_f32.min(w).min(h);
            if t <= 0. {
                return Ok(());
            }
            let color = if c.moving { [1., 0.68, 0.22, 1.] } else { MINT };
            for edge in [
                [x, y, w, t],
                [x, y + h - t, w, t],
                [x, y, t, h],
                [x + w - t, y, t, h],
            ] {
                Self::solid(batch, edge, size, color)?;
            }
            if c.handle {
                Self::solid(batch, [x + w - 12., y + h - 12., 12., 12.], size, color)?;
                Self::solid(batch, [x + w - 9., y + h - 9., 6., 6.], size, INK)?;
            }
        }
        Ok(())
    }
}
