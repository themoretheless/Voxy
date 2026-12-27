//! Left column of the editor: the object list with its actions, and the block palette.

use crate::edit::{OBJECT_KINDS, model_name};
use crate::prefabs::prefab_label;
use crate::ui::UI_KINDS;
use crate::{EditorMode, EditorState, Tool};
use v2_assets::is_model_key;
use v2_ecs::{Entity, Inactive, MeshRenderer, Name, PrefabInstance, TransformComponent};
use v2_math::{Color, Vec2};
use v2_physics::{Joint, JointKind};
use v2_ui::{Rect, UiContext};
use v2_world::BlockId;

const PANEL_TOP: f32 = 36.0;
const ROW: f32 = 23.0;

const JOINT_KINDS: [JointKind; 5] = [
    JointKind::Weld,
    JointKind::Point,
    JointKind::Hinge,
    JointKind::Distance,
    JointKind::Spring,
];

/// List unfolded under the object buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Menu {
    Add,
    /// Elements of the user interface, behind the last entry of `Add`.
    Ui,
    Join,
}

impl EditorState {
    pub(crate) fn draw_left_column(&mut self, ui: &mut UiContext, column: Rect) {
        let rows = self.edit_runtime.voxels.blocks.ids().count() as f32;
        let editing = self.mode == EditorMode::Edit;
        // A menu needs the room more than the blocks do.
        let blocks_h = if editing && self.menu.is_none() {
            (PANEL_TOP + rows * ROW + 6.0).min((column.h - 200.0).max(0.0))
        } else {
            0.0
        };
        let scene = Rect::new(column.x, column.y, column.w, column.h - blocks_h);
        self.scene_rect = scene;
        self.draw_scene_panel(ui, scene, column.h, editing);
        if blocks_h > 0.0 {
            let rect = Rect::new(column.x, column.y + scene.h, column.w, blocks_h);
            self.draw_block_panel(ui, rect);
        }
    }

    fn draw_scene_panel(&mut self, ui: &mut UiContext, rect: Rect, most: f32, editing: bool) {
        ui.begin_panel(rect, "Scene");
        let mut used = 0.0;
        if editing {
            let y = rect.y + PANEL_TOP;
            let has_selection = self.selected.is_some();
            let grey = Color::hex(0x212832);
            let button = |ui: &mut UiContext, x, w, label| {
                ui.button_at(Rect::new(x, y, w, 24.0), label, grey)
            };
            let add = button(ui, rect.x + 10.0, 38.0, "Add");
            let copy = has_selection && button(ui, rect.x + 50.0, 46.0, "Copy");
            let join = has_selection && button(ui, rect.x + 98.0, 46.0, "Join");
            let delete = has_selection && button(ui, rect.x + 146.0, 64.0, "Delete");
            for (clicked, menu) in [(add, Menu::Add), (join, Menu::Join)] {
                if clicked {
                    self.menu = (self.menu != Some(menu)).then_some(menu);
                    if self.menu == Some(Menu::Add) {
                        self.prefabs = self.prefab_keys();
                        let models = self.model_files();
                        // As many as leave some room for the list of objects.
                        let rows = ((most - 176.0) / 27.0) as usize;
                        let others = OBJECT_KINDS.len() + self.prefabs.len() + 1;
                        self.models = models.clone().unwrap_or_default();
                        self.models.truncate((rows * 2).saturating_sub(others));
                        self.report(models);
                    }
                }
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
            if let Some(menu) = self.menu {
                used += self.draw_menu(ui, menu, rect.x + 10.0, y + used, add || join);
            }
        }
        ui.space(used);
        self.draw_object_rows(ui, rect.h - PANEL_TOP - used);
        ui.end_panel();
    }

    /// Two columns of choices; returns the height used.
    fn draw_menu(
        &mut self,
        ui: &mut UiContext,
        menu: Menu,
        x: f32,
        y: f32,
        just_opened: bool,
    ) -> f32 {
        let labels: Vec<String> = match menu {
            Menu::Add => {
                let prefabs = self.prefabs.iter().map(|key| prefab_label(key));
                let models = self.models.iter().map(|key| model_name(key));
                let labels = OBJECT_KINDS.into_iter().chain(prefabs).chain(models);
                let labels = labels.map(|l| l.chars().take(12).collect());
                labels.chain(["UI ...".to_string()]).collect()
            }
            Menu::Ui => UI_KINDS.map(String::from).to_vec(),
            Menu::Join => {
                let joints = JOINT_KINDS.iter().map(|k| format!("{k:?}"));
                let mut labels: Vec<_> = joints.chain(["Part of".to_string()]).collect();
                let world = &self.edit_runtime.world;
                let look = self.selected.and_then(|e| world.get::<MeshRenderer>(e));
                if look.is_some_and(|look| is_model_key(&look.mesh)) {
                    labels.push("Expand".into());
                }
                labels
            }
        };
        for (i, label) in labels.iter().enumerate() {
            let (column, row) = ((i % 2) as f32, (i / 2) as f32);
            let button = Rect::new(x + column * 102.0, y + row * 27.0, 98.0, 24.0);
            if ui.button_at(button, label, Color::hex(0x1F4B43)) && !just_opened {
                self.menu = None;
                match menu {
                    Menu::Add if i + 1 == labels.len() => self.menu = Some(Menu::Ui),
                    Menu::Ui => {
                        let result = self.add_object(UI_KINDS[i]);
                        self.report(result);
                    }
                    Menu::Add => {
                        let file = i.checked_sub(OBJECT_KINDS.len());
                        let prefab = file.and_then(|i| self.prefabs.get(i).cloned());
                        let result = match (file, prefab) {
                            (None, _) => self.add_object(OBJECT_KINDS[i]),
                            (_, Some(key)) => self.place_prefab(&key, None),
                            (Some(i), None) => {
                                self.add_model(&self.models[i - self.prefabs.len()].clone())
                            }
                        };
                        self.report(result);
                    }
                    Menu::Join if label == "Expand" => {
                        if let Some(entity) = self.selected {
                            let result = self.expand_model(entity);
                            self.report(result);
                        }
                    }
                    Menu::Join => {
                        self.tool = JOINT_KINDS.get(i).map_or(Tool::Attach, |&k| Tool::Join(k))
                    }
                }
            }
        }
        labels.len().div_ceil(2) as f32 * 27.0 + 4.0
    }

    fn draw_object_rows(&mut self, ui: &mut UiContext, height: f32) {
        let world = &self.active_runtime().world;
        let entities = world.outline();
        let visible = ((height / ROW) as usize).max(1);
        let last_top = entities.len().saturating_sub(visible) as f32;
        let mut top = self.scene_scroll.clamp(0.0, last_top);

        // Follow the selection when it changes, e.g. after a click in the viewport.
        if self.revealed != self.selected
            && let Some(row) = entities.iter().position(|e| Some(e.0) == self.selected)
        {
            top = top.clamp((row + 1).saturating_sub(visible) as f32, row as f32);
        }

        let mut clicked = None;
        for &(e, depth) in entities.iter().skip(top as usize).take(visible) {
            let label = world
                .get::<Name>(e)
                .map(|n| n.value.clone())
                .unwrap_or_else(|| format!("Entity #{}", e.index));
            let label = "  ".repeat(depth.min(4)) + &label;
            let color = match (world.has::<Inactive>(e), world.has::<PrefabInstance>(e)) {
                (true, _) => 0x6E7681,
                (false, true) => 0x79C0FF,
                (false, false) => 0xC9D1D9,
            };
            if ui.tinted_row(&label, self.selected == Some(e), Color::hex(color)) {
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

    /// Below the components of an object: what can be done with it and a prefab.
    pub(crate) fn draw_prefab_buttons(&mut self, ui: &mut UiContext, selected: Entity) {
        if let Some((component, field)) = self.text_state.revert.take() {
            let result = self.revert_value(selected, &component, field.as_deref());
            self.report(result);
        }
        // The list of components takes their place.
        if self.text_state.adding_component {
            return;
        }
        let grey = Color::hex(0x212832);
        if self.instance_of(selected).is_none() {
            if ui.button("Make prefab", grey) {
                let key = self.free_prefab_key(selected);
                let result = self.make_prefab(selected, &key);
                self.report(result);
            }
            return;
        }
        if ui.button("Revert to prefab", grey) {
            let result = self.revert_prefab(selected);
            self.report(result);
        }
        if ui.button("Apply to prefab", grey) {
            let result = self.apply_prefab(selected);
            self.report(result);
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

    /// Dotted line from the selected object to where its joint holds it.
    pub(crate) fn draw_joint(&self, ui: &mut UiContext, viewport: Rect) {
        let world = &self.edit_runtime.world;
        let selected = self.selected.filter(|_| self.mode == EditorMode::Edit);
        let ends = selected.and_then(|e| {
            let pivot = world.get::<Joint>(e)?.pivot(world)?;
            Some((pivot, world.get::<TransformComponent>(e)?.position))
        });
        let Some((from, to)) = ends else {
            return;
        };
        let size = Vec2::new(viewport.w, viewport.h);
        let dots = 16;
        for i in 0..=dots {
            let p = from + (to - from) * (i as f64 / dots as f64);
            let Some(p) = self.camera.project(p, size) else {
                continue;
            };
            let (x, y) = (viewport.x + p.x, viewport.y + p.y);
            if viewport.contains(Vec2::new(x, y)) {
                let r = if i == 0 { 4.0 } else { 1.5 };
                let color = Color::hex(0xF6C453);
                ui.draw.rect(x - r, y - r, r * 2.0, r * 2.0, color);
            }
        }
    }

    /// One-line reminder of the controls while a tool is active.
    pub(crate) fn draw_tool_hint(&self, ui: &mut UiContext, viewport: Rect) {
        let text = match self.tool {
            Tool::Select => return,
            Tool::Join(kind) => {
                format!("{kind:?}: click the object or block to join to   Esc: cancel")
            }
            Tool::Attach => "Part of: click the body to attach to   Esc: cancel".to_string(),
            Tool::Brush(block) if block == BlockId::AIR || self.shift => {
                "Erase: drag to remove blocks   Esc: select tool".to_string()
            }
            Tool::Brush(block) => {
                let name = self.block_label(block);
                format!("{name}: drag to place   Shift: erase   Esc: select tool")
            }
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
