//! Left column of the editor: the object list with its actions, and the block palette.

use crate::edit::OBJECT_KINDS;
use crate::{EditorMode, EditorState, Tool};
use v2_ecs::Name;
use v2_math::Color;
use v2_ui::{Rect, UiContext};
use v2_world::BlockId;

const PANEL_TOP: f32 = 36.0;
const ROW: f32 = 23.0;

impl EditorState {
    pub(crate) fn draw_left_column(&mut self, ui: &mut UiContext, column: Rect) {
        let rows = self.edit_runtime.voxels.blocks.ids().count() as f32;
        let editing = self.mode == EditorMode::Edit;
        let blocks_h = if editing {
            (PANEL_TOP + rows * ROW + 6.0).min((column.h - 200.0).max(0.0))
        } else {
            0.0
        };
        let scene = Rect::new(column.x, column.y, column.w, column.h - blocks_h);
        self.scene_rect = scene;
        self.draw_scene_panel(ui, scene, editing);
        if editing {
            let rect = Rect::new(column.x, column.y + scene.h, column.w, blocks_h);
            self.draw_block_panel(ui, rect);
        }
    }

    fn draw_scene_panel(&mut self, ui: &mut UiContext, rect: Rect, editing: bool) {
        ui.begin_panel(rect, "Scene");
        let mut used = 0.0;
        if editing {
            let y = rect.y + PANEL_TOP;
            let has_selection = self.selected.is_some();
            let grey = Color::hex(0x212832);
            let button = |ui: &mut UiContext, x, w, label| {
                ui.button_at(Rect::new(x, y, w, 24.0), label, grey)
            };
            let add = button(ui, rect.x + 10.0, 58.0, "Add");
            let copy = has_selection && button(ui, rect.x + 73.0, 58.0, "Copy");
            let delete = has_selection && button(ui, rect.x + 136.0, 74.0, "Delete");
            if add {
                self.add_menu_open = !self.add_menu_open;
            }
            if copy {
                let result = self.duplicate_selected();
                self.report(result);
            }
            if delete {
                let result = self.delete_selected();
                self.report(result);
            }
            used += 30.0;
            if self.add_menu_open {
                used += self.draw_add_menu(ui, rect.x + 10.0, y + used, add);
            }
        }
        ui.space(used);
        self.draw_object_rows(ui, rect.h - PANEL_TOP - used);
        ui.end_panel();
    }

    /// Two columns of object kinds; returns the height used.
    fn draw_add_menu(&mut self, ui: &mut UiContext, x: f32, y: f32, just_opened: bool) -> f32 {
        for (i, kind) in OBJECT_KINDS.into_iter().enumerate() {
            let (column, row) = ((i % 2) as f32, (i / 2) as f32);
            let button = Rect::new(x + column * 102.0, y + row * 27.0, 98.0, 24.0);
            if ui.button_at(button, kind, Color::hex(0x1F4B43)) && !just_opened {
                self.add_menu_open = false;
                let result = self.add_object(kind);
                self.report(result);
            }
        }
        OBJECT_KINDS.len().div_ceil(2) as f32 * 27.0 + 4.0
    }

    fn draw_object_rows(&mut self, ui: &mut UiContext, height: f32) {
        let world = &self.active_runtime().world;
        let entities = world.entities();
        let visible = ((height / ROW) as usize).max(1);
        let last_top = entities.len().saturating_sub(visible) as f32;
        let mut top = self.scene_scroll.clamp(0.0, last_top);

        // Follow the selection when it changes, e.g. after a click in the viewport.
        if self.revealed != self.selected
            && let Some(row) = entities.iter().position(|&e| Some(e) == self.selected)
        {
            top = top.clamp((row + 1).saturating_sub(visible) as f32, row as f32);
        }

        let mut clicked = None;
        for &e in entities.iter().skip(top as usize).take(visible) {
            let label = world
                .get::<Name>(e)
                .map(|n| n.value.clone())
                .unwrap_or_else(|| format!("Entity #{}", e.index));
            if ui.selectable_row(&label, self.selected == Some(e)) {
                clicked = Some(e);
            }
        }
        self.scene_scroll = top;
        self.revealed = self.selected;
        if clicked.is_some() {
            self.select(clicked);
            self.tool = Tool::Select;
        }
    }

    fn draw_block_panel(&mut self, ui: &mut UiContext, rect: Rect) {
        ui.begin_panel(rect, "Blocks");
        let rows = ((rect.h - PANEL_TOP) / ROW).max(0.0) as usize;
        let blocks = self.edit_runtime.voxels.blocks.clone();
        for (i, id) in blocks.ids().take(rows).enumerate() {
            let active = self.tool == Tool::Brush(id);
            if ui.selectable_row(self.block_label(id), active) {
                self.tool = if active {
                    Tool::Select
                } else {
                    Tool::Brush(id)
                };
            }
            if id != BlockId::AIR {
                let def = blocks.get(id);
                let y = rect.y + PANEL_TOP + i as f32 * ROW + 4.0;
                let color = def.top_albedo.unwrap_or(def.albedo);
                ui.draw.rect(rect.x + rect.w - 34.0, y, 20.0, 13.0, color);
            }
        }
        ui.end_panel();
    }

    /// One-line reminder of the controls while the brush is active.
    pub(crate) fn draw_brush_hint(&self, ui: &mut UiContext, viewport: Rect) {
        let Tool::Brush(block) = self.tool else {
            return;
        };
        let text = if block == BlockId::AIR || self.shift {
            "Erase: drag to remove blocks   Esc: select tool".to_string()
        } else {
            let name = self.block_label(block);
            format!("{name}: drag to place   Shift: erase   Esc: select tool")
        };
        let width = v2_ui::UiDrawList::text_width(&text, 1.15) + 20.0;
        let (x, y) = (viewport.x + 10.0, viewport.y + 10.0);
        ui.draw
            .rect(x, y, width, 26.0, Color::rgba(0.04, 0.06, 0.09, 0.85));
        ui.draw
            .text(x + 10.0, y + 8.0, &text, 1.15, Color::hex(0xE6EDF3));
    }

    fn block_label(&self, id: BlockId) -> &'static str {
        if id == BlockId::AIR {
            "Erase"
        } else {
            self.edit_runtime.voxels.blocks.get(id).name
        }
    }
}
