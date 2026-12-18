//! Derive the platform-neutral accessibility tree from visible UI snapshots.
use super::{SceneUiSnapshot, UiAccessibilityNode, UiControlKind, UiElementSnapshot, UiRole};

impl UiElementSnapshot {
    /// Returns the visible role, name and description. Explicit semantics,
    /// including an author's decision to hide an element, take precedence.
    #[must_use]
    pub fn accessible_label(&self) -> Option<(UiRole, &str, &str)> {
        self.clip?;
        if let Some(meta) = &self.accessibility {
            return (!meta.hidden).then_some((meta.role, &meta.label, &meta.description));
        }
        // The current contents of a text field are its value, never its name.
        if self.text_input.is_some() {
            return Some((UiRole::TextInput, "", ""));
        }
        let label = self.descriptor.text.as_ref()?.content.trim();
        if label.is_empty() {
            return None;
        }
        let role = match self.control.map(|control| control.kind) {
            Some(UiControlKind::Checkbox) => UiRole::Checkbox,
            Some(UiControlKind::RadioButton) => UiRole::RadioButton,
            Some(UiControlKind::Slider) => UiRole::Slider,
            Some(UiControlKind::ProgressBar) => UiRole::ProgressBar,
            Some(UiControlKind::Dropdown) => UiRole::Dropdown,
            Some(UiControlKind::TabBar) => UiRole::TabBar,
            None if self.selected.is_some() => UiRole::Tab,
            None if self.descriptor.action.is_some() => UiRole::Button,
            None if self.scrollable => UiRole::Panel,
            None => UiRole::Text,
        };
        Some((role, label, ""))
    }
}

impl SceneUiSnapshot {
    /// Visible accessibility nodes in painter order. Hidden nodes, clipped-away
    /// nodes, disabled ancestry and non-interactable CanvasGroup subtrees are
    /// resolved before publication.
    #[must_use]
    pub fn accessibility_tree(&self) -> Vec<UiAccessibilityNode> {
        self.elements
            .iter()
            .filter_map(|element| {
                let (role, label, description) = element.accessible_label()?;
                Some(UiAccessibilityNode {
                    owner: element.owner,
                    role,
                    label: label.to_owned(),
                    description: description.to_owned(),
                    rect: element.rect,
                    clip: element.clip,
                    enabled: element.interactive(),
                    checked: element.control_state.map(|(_, checked)| checked),
                    value: element.control_state.map(|(value, _)| value),
                    min_value: element.control.map(|control| control.min),
                    max_value: element.control.map(|control| control.max),
                    step: element.control.map(|control| control.step),
                    text_content: (role == UiRole::TextInput)
                        .then(|| {
                            element
                                .text_input
                                .as_ref()
                                .map(|input| input.content_type.display_text(&input.text))
                                .or_else(|| {
                                    element
                                        .descriptor
                                        .text
                                        .as_ref()
                                        .map(|text| text.content.clone())
                                })
                        })
                        .flatten(),
                    scrollable: element.scrollable,
                    scroll_offset: element.scrollable.then_some(element.scroll),
                    selected: element.selected,
                })
            })
            .collect()
    }
}
