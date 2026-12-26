//! Dispatch already validated AccessKit requests to the live player.
use super::*;
pub(super) use voxy_player::desktop::accessibility::AccessibilityBridge;

impl WindowedPlayer {
    pub(super) fn publish_accessibility(&mut self) -> Result<(), String> {
        let Some(accessibility) = &mut self.accessibility else {
            return Ok(());
        };
        let tooltip = self
            .runtime
            .ui
            .tooltip()
            .map(|tip| (tip.owner, tip.text.clone()));
        accessibility.publish(
            Some(&self.runtime.ui),
            self.runtime.ui.snapshot(),
            self.runtime.ui.focused_owner(),
            tooltip
                .as_ref()
                .map(|(owner, text)| (*owner, text.as_str())),
        );
        for resolved in accessibility.take_actions() {
            let request = resolved.request;
            let (owner, action) = (&resolved.owner, &resolved.binding);
            if self.runtime.project.loaded.graph.local(*owner).is_err() {
                continue;
            }
            match request.action {
                accesskit::Action::Focus => {
                    self.runtime.ui.focus_owner(*owner);
                }
                accesskit::Action::Click => {
                    if let Some(control) = self.runtime.ui.activate_control(*owner) {
                        if let Some(action) = control.action {
                            self.runtime
                                .trigger_ui_action(voxy_gameplay::UiActionEvent {
                                    owner: control.owner,
                                    action,
                                })?;
                        }
                        continue;
                    }
                    let Some(action) = action else {
                        continue;
                    };
                    self.runtime
                        .trigger_ui_action(voxy_gameplay::UiActionEvent {
                            owner: *owner,
                            action: action.clone(),
                        })?;
                }
                accesskit::Action::SetTextSelection => {
                    if let Some(selection) = resolved.selection {
                        selection.apply(&mut self.runtime.ui, *owner);
                    }
                }
                accesskit::Action::ReplaceSelectedText | accesskit::Action::SetValue => {
                    match request.data {
                        Some(accesskit::ActionData::Value(text)) => {
                            let ui = &mut self.runtime.ui;
                            if request.action == accesskit::Action::ReplaceSelectedText {
                                let _ = ui.replace_selected_text(*owner, &text);
                            } else {
                                let _ = ui.replace_text(*owner, &text);
                            }
                        }
                        Some(accesskit::ActionData::NumericValue(value)) => {
                            if let Some(event) =
                                self.runtime.ui.set_control_value(*owner, value as f32)
                                && let Some(action) = event.action
                            {
                                self.runtime
                                    .trigger_ui_action(voxy_gameplay::UiActionEvent {
                                        owner: event.owner,
                                        action,
                                    })?;
                            }
                        }
                        _ => {}
                    }
                }
                accesskit::Action::ScrollUp
                | accesskit::Action::ScrollDown
                | accesskit::Action::ScrollLeft
                | accesskit::Action::ScrollRight
                | accesskit::Action::ScrollIntoView
                | accesskit::Action::SetScrollOffset
                | accesskit::Action::Increment
                | accesskit::Action::Decrement => {
                    self.adjust_accessibility_control(*owner, request.action, request.data)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
