//! AccessKit bridge for the platform-neutral UI accessibility tree.
use crate::{SceneUiSnapshot, UiRole};
use accesskit::{Action, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate};

impl SceneUiSnapshot {
    /// Builds a complete AccessKit tree update for the visible UI. Node ids are
    /// tree-order identities; focus starts on the root because the runtime focus
    /// router is owned by the caller.
    #[must_use]
    pub fn accesskit_tree_update(&self) -> TreeUpdate {
        self.accesskit_tree_update_with_focus(None)
    }

    /// Builds the tree with the platform focus on `focus` when that owner is
    /// present; otherwise focus stays on the root.
    #[must_use]
    pub fn accesskit_tree_update_with_focus(
        &self,
        focus: Option<voxy_scene::NodeId>,
    ) -> TreeUpdate {
        self.accesskit_tree_update_with_focus_and_tooltip(focus, None)
    }

    /// Builds the AccessKit tree, optionally appending hover-tooltip text to one node description.
    pub fn accesskit_tree_update_with_focus_and_tooltip(
        &self,
        focus: Option<voxy_scene::NodeId>,
        tooltip: Option<(voxy_scene::NodeId, &str)>,
    ) -> TreeUpdate {
        let root_id = NodeId(0);
        let mut focused_id = root_id;
        let mut root = Node::new(Role::GenericContainer);
        root.set_label("Voxy UI");
        let mut nodes = Vec::with_capacity(self.elements.len() + 1);
        let mut children = Vec::with_capacity(self.elements.len());
        let mut tree = self.accessibility_tree();
        if let Some((owner, text)) = tooltip
            && let Some(node) = tree.iter_mut().find(|node| node.owner == owner)
        {
            if node.description.is_empty() {
                text.clone_into(&mut node.description);
            } else {
                node.description = format!("{} {text}", node.description);
            }
        }
        for (index, node) in tree.iter().enumerate() {
            let id = NodeId(u64::try_from(index).unwrap_or(u64::MAX).saturating_add(1));
            if focus == Some(node.owner) {
                focused_id = id;
            }
            children.push(id);
            let role = accesskit_role(node.role);
            let mut accessible = Node::new(role);
            if node.role == UiRole::Text {
                accessible.set_value(node.label.clone());
            } else {
                accessible.set_label(node.label.clone());
            }
            if node.role == UiRole::TextInput
                && let Some(text) = &node.text_content
            {
                accessible.set_value(text.clone());
            }
            if !node.description.is_empty() {
                accessible.set_description(node.description.clone());
            }
            let [x, y, width, height] = node.rect;
            if [x, y, width, height].iter().all(|value| value.is_finite())
                && width > 0.0
                && height > 0.0
            {
                accessible.set_bounds(Rect {
                    x0: f64::from(x),
                    y0: f64::from(y),
                    x1: f64::from(x + width),
                    y1: f64::from(y + height),
                });
            }
            if !node.enabled {
                accessible.set_disabled();
            }
            apply_toggle_state(node, &mut accessible);
            if node.enabled {
                add_click_actions(node.role, &mut accessible);
                add_text_input_actions(node.role, &mut accessible);
                add_focus_actions(node.role, &mut accessible);
            }
            if let Some(value) = node.value
                && matches!(
                    node.role,
                    UiRole::Slider | UiRole::ProgressBar | UiRole::Dropdown | UiRole::TabBar
                )
            {
                accessible.set_numeric_value(f64::from(value));
                if let Some(min) = node.min_value {
                    accessible.set_min_numeric_value(f64::from(min));
                }
                if let Some(max) = node.max_value {
                    accessible.set_max_numeric_value(f64::from(max));
                }
                if let Some(step) = node.step
                    && step > 0.0
                {
                    accessible.set_numeric_value_step(f64::from(step));
                }
            }
            apply_scroll_state(node, &mut accessible);
            nodes.push((id, accessible));
        }
        root.set_children(children);
        nodes.insert(0, (root_id, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(root_id)),
            tree_id: TreeId::ROOT,
            focus: focused_id,
        }
    }
}

fn apply_scroll_state(node: &crate::ui_scene::UiAccessibilityNode, accessible: &mut Node) {
    if node.scrollable {
        if let Some([x, y]) = node.scroll_offset {
            accessible.set_scroll_x(f64::from(x));
            accessible.set_scroll_y(f64::from(y));
        }
        for action in [
            Action::ScrollUp,
            Action::ScrollDown,
            Action::ScrollLeft,
            Action::ScrollRight,
            Action::SetScrollOffset,
        ] {
            if node.enabled {
                accessible.add_action(action);
            }
        }
    }
}

fn add_click_actions(role: UiRole, accessible: &mut Node) {
    if matches!(
        role,
        UiRole::Button | UiRole::Checkbox | UiRole::RadioButton | UiRole::Dropdown | UiRole::Tab
    ) {
        accessible.add_action(Action::Click);
    }
    if matches!(role, UiRole::Slider | UiRole::Dropdown | UiRole::TabBar) {
        accessible.add_action(Action::Increment);
        accessible.add_action(Action::Decrement);
        if role == UiRole::Slider {
            accessible.add_action(Action::SetValue);
        }
    }
}

fn add_focus_actions(role: UiRole, accessible: &mut Node) {
    if matches!(
        role,
        UiRole::Button
            | UiRole::Checkbox
            | UiRole::RadioButton
            | UiRole::Slider
            | UiRole::Dropdown
            | UiRole::TabBar
            | UiRole::TextInput
            | UiRole::Tab
    ) {
        accessible.add_action(Action::Focus);
    }
}

fn apply_toggle_state(node: &crate::ui_scene::UiAccessibilityNode, accessible: &mut Node) {
    if matches!(node.role, UiRole::Checkbox | UiRole::RadioButton)
        && let Some(checked) = node.checked
    {
        accessible.set_toggled(accesskit::Toggled::from(checked));
    }
    if node.role == UiRole::Tab
        && let Some(selected) = node.selected
    {
        accessible.set_selected(selected);
    }
}

fn add_text_input_actions(role: UiRole, accessible: &mut Node) {
    if role == UiRole::TextInput {
        accessible.add_action(Action::ReplaceSelectedText);
        accessible.add_action(Action::SetValue);
    }
}

fn accesskit_role(role: UiRole) -> Role {
    match role {
        UiRole::Panel => Role::GenericContainer,
        UiRole::Button => Role::Button,
        UiRole::Checkbox => Role::CheckBox,
        UiRole::RadioButton => Role::RadioButton,
        UiRole::Slider => Role::Slider,
        UiRole::ProgressBar => Role::ProgressIndicator,
        UiRole::Dropdown => Role::ComboBox,
        UiRole::TabBar => Role::TabList,
        UiRole::Text => Role::Label,
        UiRole::TextInput => Role::TextInput,
        UiRole::Tab => Role::Tab,
        UiRole::Image => Role::Image,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiAccessibility, UiElement, extract_scene_ui};
    use voxy_scene::{SceneGraph, Transform};

    fn element() -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [0.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        }
    }

    #[test]
    fn labelled_scene_controls_are_accessible_without_repeating_their_captions() {
        let mut scene = SceneGraph::new(2);
        for name in ["Restart", "Hidden"] {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    node,
                    UiElement {
                        action: Some("restart".into()),
                        text: Some(crate::UiText {
                            font: "interface".into(),
                            content: name.into(),
                            size: 15.,
                            color: [1.; 4],
                        }),
                        ..element()
                    },
                )
                .unwrap();
            if name == "Hidden" {
                scene
                    .insert_component(
                        node,
                        UiAccessibility {
                            role: UiRole::Button,
                            label: "Secret".into(),
                            description: String::new(),
                            hidden: true,
                        },
                    )
                    .unwrap();
            }
        }
        let mut snapshot = extract_scene_ui(&scene, [100.; 2], 2).unwrap();
        let update = snapshot.accesskit_tree_update();
        assert_eq!(update.nodes.len(), 2);
        assert_eq!(update.nodes[1].1.label(), Some("Restart"));
        assert!(update.nodes[1].1.supports_action(Action::Click));
        snapshot.elements[0].clip = None;
        assert_eq!(snapshot.accesskit_tree_update().nodes.len(), 1);
    }

    #[test]
    fn scroll_owner_reports_offsets_and_available_actions() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element()).unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Panel,
                    label: "Items".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let mut snapshot = extract_scene_ui(&scene, [100.; 2], 1).unwrap();
        snapshot.elements[0].scrollable = true;
        snapshot.elements[0].scroll = [2., 7.];
        let tree = snapshot.accesskit_tree_update();
        let panel = &tree.nodes[1].1;
        assert!(panel.supports_action(Action::ScrollUp));
        assert!(panel.supports_action(Action::ScrollDown));
        assert!(panel.supports_action(Action::ScrollLeft));
        assert!(panel.supports_action(Action::ScrollRight));
        assert!(panel.supports_action(Action::SetScrollOffset));
        assert_eq!((panel.scroll_x(), panel.scroll_y()), (Some(2.), Some(7.)));
    }

    #[test]
    fn accesskit_update_maps_roles_labels_bounds_actions_and_disabled() {
        let mut scene = SceneGraph::new(2);
        let button = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(button, element()).unwrap();
        scene
            .insert_component(
                button,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Play".into(),
                    description: "Start".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let slider = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(slider, element()).unwrap();
        scene
            .insert_component(
                slider,
                UiAccessibility {
                    role: UiRole::Slider,
                    label: "Volume".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        let update = snapshot.accesskit_tree_update();
        assert_eq!(update.nodes.len(), 3);
        assert_eq!(update.tree.as_ref().unwrap().root, NodeId(0));
        assert_eq!(update.focus, NodeId(0));
        let root = &update.nodes[0].1;
        assert_eq!(root.children(), &[NodeId(1), NodeId(2)]);
        let button = &update.nodes[1].1;
        assert_eq!(button.role(), Role::Button);
        assert_eq!(button.label(), Some("Play"));
        assert_eq!(button.description(), Some("Start"));
        assert!(button.supports_action(Action::Click));
        assert!(button.supports_action(Action::Focus));
        let slider = &update.nodes[2].1;
        assert_eq!(slider.role(), Role::Slider);
        assert!(slider.supports_action(Action::Increment));
        assert!(slider.bounds().is_some());
    }

    #[test]
    fn dropdown_supports_click_and_focus_actions() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element()).unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Dropdown,
                    label: "Mode".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let update = snapshot.accesskit_tree_update();
        let node = &update.nodes[1].1;
        assert!(node.supports_action(Action::Click));
        assert!(node.supports_action(Action::Focus));
    }

    #[test]
    fn accesskit_focus_follows_runtime_owner() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element()).unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Play".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        assert_eq!(snapshot.accesskit_tree_update().focus, NodeId(0));
        assert_eq!(
            snapshot.accesskit_tree_update_with_focus(Some(owner)).focus,
            NodeId(1)
        );
    }

    #[test]
    fn disabled_nodes_are_marked_in_accesskit() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = element();
        element.enabled = false;
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Disabled".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let update = snapshot.accesskit_tree_update();
        assert!(update.nodes[1].1.is_disabled());
        assert!(!update.nodes[1].1.supports_action(Action::Click));
        assert!(!update.nodes[1].1.supports_action(Action::Focus));
    }
    #[test]
    fn accesskit_tooltip_appends_description() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = element();
        element.action = Some("click".into());
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Settings".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let update = snapshot.accesskit_tree_update_with_focus_and_tooltip(
            Some(owner),
            Some((owner, "Open settings")),
        );
        assert!(update.nodes.iter().any(|(_, node)| {
            node.description()
                .is_some_and(|description| description == "Open settings")
        }));
    }
}
