//! Scene hierarchy tree, resource notice banner, and left-column action toolbar for editor panels.

use std::collections::HashMap;

use glam::Vec2;
use voxy_render::SpriteBatch;
use voxy_scene::{ObjectId, SceneDocument};

use super::{Action, Panels, chrome, commands, icons};
use crate::InspectorMode;

pub(crate) fn hierarchy_order(document: &SceneDocument) -> Vec<(usize, u16)> {
    fn visit(
        document: &SceneDocument,
        children: &HashMap<Option<&ObjectId>, Vec<usize>>,
        parent: Option<&ObjectId>,
        depth: u16,
        order: &mut Vec<(usize, u16)>,
    ) {
        if depth >= 128 {
            return;
        }
        if let Some(indices) = children.get(&parent) {
            for &index in indices {
                order.push((index, depth));
                visit(
                    document,
                    children,
                    Some(&document.objects[index].id),
                    depth + 1,
                    order,
                );
            }
        }
    }

    let mut children = HashMap::<Option<&ObjectId>, Vec<usize>>::new();
    for (index, object) in document.objects.iter().enumerate() {
        children
            .entry(object.parent.as_ref())
            .or_default()
            .push(index);
    }
    let mut order = Vec::with_capacity(document.objects.len());
    visit(document, &children, None, 0, &mut order);
    order
}

fn matching_hierarchy(document: &SceneDocument, query: &str) -> Vec<(usize, u16)> {
    let mut order = hierarchy_order(document);
    let query = query.trim().to_lowercase();
    if !query.is_empty() {
        order.retain(|&(index, _)| {
            let object = &document.objects[index];
            object.name.to_lowercase().contains(&query)
                || object.id.0.to_lowercase().contains(&query)
        });
    }
    order
}

impl Panels {
    fn project_tools(&self, label: Option<&str>, empty: bool) -> Vec<(&'static str, Action, bool)> {
        let mut tools = Vec::with_capacity(4);
        let ready = label == Some("Build saved game");
        if label.is_some() {
            if !empty || self.resource_notice.is_some() {
                tools.push(("Add cube", Action::AddCube, ready));
            }
            #[cfg(feature = "project-browser")]
            tools.push(("Import model…", Action::ImportModel, ready));
        }
        let editing = !self.designing_ui;
        tools.push(("Add decal", Action::AddDecal, editing));
        tools.push(("Trigger decal", Action::TriggerDecal, editing && !empty));
        tools
    }

    pub(super) fn build_resource_notice(
        &mut self,
        batch: &mut SpriteBatch,
        left: f32,
        rx: f32,
        size: Vec2,
        top: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(notice) = self.resource_notice.clone() else {
            return Ok(());
        };
        let width = rx - left - 16.0;
        if width <= 0.0 || size.y < top + 80.0 {
            return Ok(());
        }
        Self::solid(
            batch,
            [left + 8.0, top + 8.0, width, 68.0],
            size,
            [0.22, 0.12, 0.06, 1.0],
        )?;
        for (row, text) in notice.lines.iter().enumerate() {
            self.text(
                batch,
                text,
                Vec2::new(left + 16.0, top + 27.0 + row as f32 * 20.0),
                width - 16.0,
                size,
            )?;
        }
        if notice.retry && !notice.editing && size.y >= top + 108.0 {
            let x = left
                + 8.0
                + if notice.relink {
                    width.min(240.0) + 8.0
                } else {
                    0.0
                };
            let remaining = left + 8.0 + width - x;
            if remaining >= 120.0 {
                let rect = [x, top + 80.0, remaining.min(200.0), 24.0];
                Self::solid(batch, rect, size, [0.16, 0.28, 0.42, 1.0])?;
                self.text(
                    batch,
                    "Retry import",
                    Vec2::new(x + 8.0, top + 97.0),
                    rect[2] - 16.0,
                    size,
                )?;
                self.regions.push((rect, Action::RetryModel));
            }
        }
        if notice.relink && size.y >= top + 108.0 {
            let rect = [left + 8.0, top + 80.0, width.min(240.0), 24.0];
            Self::solid(batch, rect, size, [0.16, 0.28, 0.42, 1.0])?;
            self.text(
                batch,
                if notice.editing {
                    "Cancel path entry (Esc)"
                } else {
                    "Relink source file"
                },
                Vec2::new(rect[0] + 8.0, rect[1] + 17.0),
                rect[2] - 16.0,
                size,
            )?;
            self.regions.push((
                rect,
                if notice.editing {
                    Action::RelinkCancel
                } else {
                    Action::RelinkModel
                },
            ));
        }
        if (notice.recovery || notice.discard_recovery) && size.y >= top + 108.0 {
            let mut x = left + 8.0;
            if notice.recovery {
                let recover_w = width.min(180.0);
                let rect = [x, top + 80.0, recover_w, 24.0];
                Self::solid(batch, rect, size, [0.16, 0.36, 0.24, 1.0])?;
                self.text(
                    batch,
                    "Recover (F11)",
                    Vec2::new(rect[0] + 8.0, rect[1] + 17.0),
                    rect[2] - 16.0,
                    size,
                )?;
                self.regions.push((rect, Action::RecoverAutosave));
                x += recover_w + 8.0;
            }
            if notice.discard_recovery {
                let remaining = (left + 8.0 + width - x).min(140.0);
                if remaining >= 72.0 {
                    let rect = [x, top + 80.0, remaining, 24.0];
                    Self::solid(batch, rect, size, [0.34, 0.18, 0.18, 1.0])?;
                    self.text(
                        batch,
                        "Discard",
                        Vec2::new(rect[0] + 8.0, rect[1] + 17.0),
                        rect[2] - 16.0,
                        size,
                    )?;
                    self.regions.push((rect, Action::DiscardAutosave));
                }
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "hierarchy and left toolbar share panel layout dimensions and current mode flags"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(super) fn build_hierarchy_and_toolbar(
        &mut self,
        batch: &mut SpriteBatch,
        document: &SceneDocument,
        selected: usize,
        left: f32,
        size: Vec2,
        scroll: usize,
        parenting: bool,
        playing: bool,
        inspector: InspectorMode,
        prefab_label: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let build_label = self.build_label.filter(|_| !playing);
        let run_label = self.package_run_label.filter(|_| !playing);
        let extra = self.project_tools(build_label, document.objects.is_empty());
        let project_bar = self.project_bar_height(size, left, playing);
        let ui_tools = self.designing_ui && project_bar.is_some();
        let toolbar_height = if ui_tools {
            132.
        } else if playing && self.load_status.is_none() {
            154.
        } else {
            project_bar.unwrap_or(
                264.0
                    + 24.0
                        * (u8::from(build_label.is_some())
                            + u8::from(run_label.is_some())
                            + extra.len() as u8) as f32,
            )
        };
        let search = self.hierarchy_search.as_deref().filter(|_| !playing);
        let mut order = matching_hierarchy(document, search.unwrap_or_default());
        if self.designing_ui {
            order.retain(|(index, _)| {
                document.objects[*index]
                    .components
                    .contains_key(crate::ui_design::ELEMENT)
            });
        }
        let (origin, row_height) = if project_bar.is_some() {
            (commands::TREE_ORIGIN, commands::TREE_ROW)
        } else {
            (38., 24.)
        };
        if search.is_some() && order.is_empty() {
            self.text(
                batch,
                "No matches",
                Vec2::new(12.0, origin + 17.),
                left - 12.0,
                size,
            )?;
        }
        let scroll = if search.is_some() || self.designing_ui {
            scroll.min(order.len().saturating_sub(1))
        } else {
            scroll
        };
        for (row, (index, depth)) in order
            .into_iter()
            .skip(scroll)
            .take(((size.y - toolbar_height - origin - 3.) / row_height).max(0.0) as usize)
            .enumerate()
        {
            let object = &document.objects[index];
            let y = origin + row as f32 * row_height;
            let mut x = 13.0 + (f32::from(depth) * 8.0).min(40.0);
            if index == selected || self.extra_selected.contains(&index) {
                Self::solid(
                    batch,
                    [4.0, y, left - 8.0, row_height - 1.],
                    size,
                    if index == selected {
                        chrome::SELECTED
                    } else {
                        chrome::OUTLINE
                    },
                )?;
            }
            if index == selected {
                Self::solid(batch, [4., y, 2., row_height - 1.], size, chrome::MINT)?;
            }
            if project_bar.is_some() || (playing && left >= 192.) {
                let icon = if object.components.contains_key("editor.camera.v1") {
                    icons::CAMERA
                } else if object
                    .components
                    .contains_key(crate::lighting_fields::LIGHT)
                {
                    icons::LIGHT
                } else if object.components.contains_key("editor.model.v1") {
                    icons::CUBE
                } else {
                    icons::OBJECT
                };
                self.label(
                    batch,
                    icon,
                    Vec2::new(x, y + 19.),
                    18.,
                    size,
                    if index == selected {
                        chrome::MINT
                    } else {
                        chrome::MUTED
                    },
                )?;
                x += 24.;
            }
            self.text(
                batch,
                &format!("{}{}", if object.active { "" } else { "- " }, object.name),
                Vec2::new(x, y + row_height * 0.5 + 5.),
                left - x - 4.0,
                size,
            )?;
            self.regions.push((
                [4.0, y, left - 8.0, row_height - 1.],
                if let Some(request) = self.follow_pick {
                    Action::FollowTargetChoice(crate::camera_authoring::choice_token(
                        request, &object.id,
                    ))
                } else {
                    Action::Select(index)
                },
            ));
        }
        if ui_tools {
            let selected_ui = document
                .objects
                .get(selected)
                .is_some_and(|o| o.components.contains_key(crate::ui_design::ELEMENT));
            return self.ui_tools(batch, size, left, selected_ui);
        }
        if project_bar.is_some() {
            return self.project_bar(
                batch,
                size,
                [left, toolbar_height],
                !document.objects.is_empty(),
                parenting,
                prefab_label,
            );
        }
        // Keep progress and cancellation together, clear of authoring actions.
        // The lower rail is reserved independently of the project and window mode.
        if let Some(status) = self.load_status {
            let y = (size.y - 144.).max(38.);
            self.text(
                batch,
                status.label,
                Vec2::new(13., y + 16.),
                left - 17.,
                size,
            )?;
            let rect = [4., y + 24., left - 8., 23.];
            let label = if status.cancellable {
                "Cancel load (Esc)"
            } else {
                "Please wait…"
            };
            self.toolbar_button(
                batch,
                size,
                rect,
                label,
                Action::CancelLoad,
                status.cancellable,
            )?;
            if status.cancellable {
                self.regions.push((rect, Action::CancelLoad));
            }
            return Ok(());
        }
        if playing {
            return self.stop_controls(batch, size, left);
        }
        for (row, label, action) in [
            (
                0,
                if document.objects.is_empty() {
                    "Create object (D)"
                } else {
                    "Duplicate"
                },
                Action::Duplicate,
            ),
            (1, "Delete subtree", Action::Delete),
            (
                2,
                if parenting {
                    "Choose parent in tree"
                } else {
                    "Parent / detach"
                },
                Action::Parent,
            ),
            (3, "Play (F6)", Action::Play),
            (
                4,
                if inspector == InspectorMode::ImportSettings {
                    "Save settings (F5)"
                } else {
                    "Save (F5)"
                },
                Action::Save,
            ),
            (
                5,
                if inspector == InspectorMode::ImportSettings {
                    "Reload settings (F9)"
                } else {
                    "Load (F9)"
                },
                Action::Load,
            ),
            (6, "Revert instance", Action::RevertPrefab),
            (7, "Apply to prefab", Action::ApplyPrefab),
            (8, prefab_label, Action::PrefabChoice),
            (9, "Place prefab", Action::PlacePrefab),
            (10, "Create prefab", Action::CreatePrefab),
        ] {
            let y = size.y - toolbar_height + row as f32 * 24.0;
            let rect = [4., y, left - 8., 23.];
            self.toolbar_button(
                batch,
                size,
                rect,
                label,
                action,
                !playing || action == Action::Play,
            )?;
            self.regions.push((rect, action));
        }
        for (row, (label, action, enabled)) in extra.into_iter().enumerate() {
            let y = size.y - toolbar_height + 264. + row as f32 * 24.;
            let rect = [4., y, left - 8., 23.];
            self.toolbar_button(batch, size, rect, label, action, enabled)?;
            if enabled {
                self.regions.push((rect, action));
            }
        }
        if let Some(label) = build_label {
            let y = size.y - if run_label.is_some() { 48.0 } else { 24.0 };
            self.toolbar_button(
                batch,
                size,
                [4., y, left - 8., 23.],
                label,
                Action::BuildGame,
                true,
            )?;
            if label == "Build saved game" {
                self.regions
                    .push(([4.0, y, left - 8.0, 23.0], Action::BuildGame));
            }
        }
        if let Some(label) = run_label {
            let y = size.y - 24.0;
            self.toolbar_button(
                batch,
                size,
                [4., y, left - 8., 23.],
                label,
                Action::RunBuiltGame,
                true,
            )?;
            if label == "Run built game" {
                self.regions
                    .push(([4.0, y, left - 8.0, 23.0], Action::RunBuiltGame));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::SceneObject;

    #[test]
    fn hierarchy_order_preserves_document_indices_and_sibling_order() {
        let object = |id: &str, parent: Option<&str>| SceneObject {
            id: ObjectId(id.into()),
            parent: parent.map(|id| ObjectId(id.into())),
            name: id.into(),
            active: true,
            translation: [0.; 3],
            precise_translation_bits: None,
            rotation: [0., 0., 0., 1.],
            scale: [1.; 3],
            components: Default::default(),
        };
        let document = SceneDocument {
            version: 1,
            objects: vec![
                object("first-child", Some("root")),
                object("second-root", None),
                object("grandchild", Some("first-child")),
                object("root", None),
                object("second-child", Some("root")),
            ],
        };
        assert_eq!(
            hierarchy_order(&document),
            [(1, 0), (3, 0), (0, 1), (2, 2), (4, 1)]
        );
        let mut renamed = document;
        renamed.objects[0].name = "Камера".into();
        assert_eq!(matching_hierarchy(&renamed, " КАМЕРА "), [(0, 1)]);
        assert_eq!(
            matching_hierarchy(&renamed, "CHILD"),
            [(0, 1), (2, 2), (4, 1)]
        );
        assert!(matching_hierarchy(&renamed, "missing").is_empty());

        let mut panels = Panels::new().unwrap();
        panels.hierarchy_search = Some("КАМЕРА".into());
        panels
            .build(
                &renamed,
                0,
                Vec2::new(1024., 640.),
                false,
                None,
                0,
                false,
                InspectorMode::Transform,
                "Texture: none",
                "",
                None,
            )
            .unwrap();
        assert!(
            panels
                .regions
                .iter()
                .any(|(_, action)| *action == Action::SearchHierarchy)
        );
        let visible_objects: Vec<_> = panels
            .regions
            .iter()
            .filter_map(|(_, action)| match action {
                Action::Select(index) => Some(*index),
                _ => None,
            })
            .collect();
        assert_eq!(visible_objects, [0]);
    }
}
