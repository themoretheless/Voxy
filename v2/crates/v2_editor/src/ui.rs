//! The user interface of the edited game: making, choosing, moving and sizing its elements.

use crate::edit::unique_name;
use crate::{EditorMode, EditorState, Tool};
use v2_ecs::{EditorCommand, Entity, Name, Parent, Reflect, World};
use v2_math::{Color, Vec2};
use v2_ui::game::{
    Area, ControlKind, UiControl, UiElement, UiLayout, UiText, contains, element_above, lay_out,
};
use v2_ui::{Rect, UiContext};

/// Side of the square in the lower right corner that changes the size.
const HANDLE: f32 = 10.0;

/// A press on an element until it is let go: one Undo step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UiDrag {
    entity: Entity,
    id: u64,
    is_size: bool,
    from: [f32; 2],
    /// Place or size when it began, as shares.
    start: [f32; 2],
    /// Size of what the shares are of, in pixels.
    whole: [f32; 2],
}

/// Elements offered by the "Add" menu.
pub(crate) const UI_KINDS: [&str; 5] = ["panel", "label", "button", "slider", "checkbox"];

fn build(kind: &str, world: &mut World, e: Entity) {
    let clear = Color::TRANSPARENT;
    let (element, text) = match kind {
        "panel" => (UiElement::new(0.3, 0.25, 0.4, 0.5), ""),
        "label" => (UiElement::new(0.3, 0.4, 0.4, 0.1).colored(clear), "Label"),
        "button" => (
            UiElement::new(0.35, 0.4, 0.3, 0.12)
                .colored(Color::hex(0x1F6FEB))
                .acting("button"),
            "Button",
        ),
        "slider" => (UiElement::new(0.3, 0.45, 0.4, 0.08), ""),
        _ => (UiElement::new(0.35, 0.45, 0.3, 0.08), "Checkbox"),
    };
    world.insert(e, element);
    if !text.is_empty() {
        world.insert(e, UiText::new(text, 20.0).centered());
    }
    match kind {
        "slider" => drop(world.insert(e, UiControl::slider(0.5, 0.0, 1.0, 0.0))),
        "checkbox" => drop(world.insert(e, UiControl::new(ControlKind::Checkbox))),
        _ => {}
    }
}

fn corner([x, y, w, h]: Area) -> Area {
    [x + w - HANDLE, y + h - HANDLE, HANDLE, HANDLE]
}

impl EditorState {
    /// Adds an element below the selected one or, if that is none, to the view.
    pub(crate) fn add_ui(&mut self, kind: &str) -> Result<Entity, String> {
        let world = &self.edit_runtime.world;
        let above = self.selected.filter(|&e| world.has::<UiElement>(e));
        let below = |e: Entity| world.get::<Parent>(e).map(|p| p.entity) == above;
        let beside = world.iter::<UiElement>().filter(|(e, _)| below(*e)).count();
        let mut label = kind.to_string();
        label[..1].make_ascii_uppercase();
        let name = unique_name(world, &label);
        self.show_ui = true;
        self.spawn_built(|_, world, e| {
            build(kind, world, e);
            world.insert(e, Name::new(name));
            if let Some(entity) = above {
                world.insert(e, Parent { entity });
            }
            if let Some(element) = world.get_mut::<UiElement>(e) {
                // Not exactly on top of the last one.
                let by = (beside % 8) as f32 * 0.03;
                (element.x, element.y) = (element.x + by, element.y + by);
            }
            Ok(())
        })
    }

    fn view_size(&self) -> [f32; 2] {
        [self.viewport_rect.w.floor(), self.viewport_rect.h.floor()]
    }

    pub(crate) fn edits_ui(&self) -> bool {
        self.show_ui && self.mode == EditorMode::Edit
    }

    /// Takes a press on an element, and the motion until it is let go. Returns whether the press
    /// is used up.
    pub(crate) fn drag_ui(&mut self, pressed: bool) -> Result<bool, String> {
        let at = self.pointer_in_viewport();
        let point = [at.x, at.y];
        if pressed {
            self.ui_drag = self.start_ui_drag(point);
            return Ok(self.ui_drag.is_some());
        }
        let Some(drag) = self.ui_drag else {
            return Ok(false);
        };
        if !self.ui_mouse_down {
            self.ui_drag = None;
        }
        let Some(element) = self.edit_runtime.world.get::<UiElement>(drag.entity) else {
            self.ui_drag = None;
            return Ok(false);
        };
        let (now, names, low) = match drag.is_size {
            true => ([element.w, element.h], ["w", "h"], 0.001),
            false => ([element.x, element.y], ["x", "y"], -2.0),
        };
        let to = [0, 1].map(|i| {
            let moved = (point[i] - drag.from[i]) / drag.whole[i].max(1.0);
            (drag.start[i] + moved).clamp(low, 2.0)
        });
        if to != now {
            let set = |i: usize| EditorCommand::SetField {
                entity: drag.entity,
                component_id: UiElement::type_info().id.into(),
                field: names[i].into(),
                new_value: to[i].to_dynamic(),
                merge_key: Some(drag.id),
            };
            self.apply(EditorCommand::Batch(vec![set(0), set(1)]))?;
        }
        Ok(true)
    }

    fn start_ui_drag(&mut self, point: [f32; 2]) -> Option<UiDrag> {
        let world = &self.edit_runtime.world;
        let frame = lay_out(world, self.view_size());
        let selected = self.selected.and_then(|e| frame.get(e)).copied();
        // The corner of the selection counts even if another element covers it.
        let sized = selected.filter(|p| contains(corner(p.rect), point));
        let place = sized.or_else(|| frame.at(world, point).copied())?;
        let entity = place.entity;
        let above = element_above(world, entity);
        // A group puts its elements where they belong; they can only change their size.
        let is_fixed = above.is_some_and(|e| world.has::<UiLayout>(e));
        let whole = above
            .and_then(|e| frame.get(e))
            .map(|p| [p.rect[2], p.rect[3]]);
        let element = world.get::<UiElement>(entity)?;
        let drag = UiDrag {
            entity,
            id: 0,
            is_size: sized.is_some(),
            from: point,
            start: match sized.is_some() {
                true => [element.w, element.h],
                false => [element.x, element.y],
            },
            whole: match (is_fixed && sized.is_none(), whole) {
                (true, _) => [f32::INFINITY; 2],
                (false, whole) => whole.unwrap_or(frame.view),
            },
        };
        self.select(Some(entity));
        let id = self.next_stroke_id();
        Some(UiDrag { id, ..drag })
    }

    /// The switch for the user interface and the frame around the selected element.
    pub(crate) fn draw_ui_marks(&mut self, ui: &mut UiContext, viewport: Rect) -> bool {
        if self.mode != EditorMode::Edit || self.scene_menu {
            return false;
        }
        let button = Rect::new(viewport.x + viewport.w - 48.0, viewport.y + 8.0, 40.0, 22.0);
        let color = if self.show_ui { 0x1F4B43 } else { 0x212832 };
        if ui.button_at(button, "UI", Color::hex(color)) {
            self.show_ui = !self.show_ui;
        }
        let world = &self.edit_runtime.world;
        let selected = self
            .selected
            .filter(|_| self.show_ui && self.tool == Tool::Select);
        if let Some(entity) = selected.filter(|&e| world.has::<UiElement>(e))
            && let Some(place) = lay_out(world, self.view_size()).get(entity)
        {
            let ([x, y, w, h], mark) = (place.rect, Color::hex(0x3FB9B0));
            ui.draw
                .push_clip(viewport.x, viewport.y, viewport.w, viewport.h);
            let (x, y) = (viewport.x + x, viewport.y + y);
            ui.draw.rect_outline(x, y, w, h, 2.0, mark);
            let [x, y, w, h] = corner([x, y, w, h]);
            ui.draw.rect(x, y, w, h, mark);
            ui.draw.pop_clip();
        }
        button.contains(Vec2::new(self.ui_mouse_pos.x, self.ui_mouse_pos.y))
    }
}
