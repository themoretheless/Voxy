//! The player and editor Play share one AccessKit event and identity policy.
//! Platform callbacks can run while another scene is being published.
mod text;
use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler,
    NodeId, Role, TextPosition, TextSelection, TreeId, TreeUpdate,
};
use accesskit_winit::Adapter;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};
pub use text::Selection;
use voxy_gameplay::{SceneUiRuntime, SceneUiSnapshot, UiRole, UiTextInput, UiTextInputContentType};
use voxy_scene::NodeId as Owner;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop, window::Window};

// A paused or minimized app can have arbitrarily many callbacks between redraws.
// Preserve FIFO order. At capacity the adapter discards new requests.
const MAX_PENDING: usize = 64;
const MAX_TEXT_BYTES: usize = 4096;

/// A positive offset moves the viewport right or down in content space.
#[must_use]
pub fn scroll_step(action: Action) -> Option<[f32; 2]> {
    match action {
        Action::ScrollLeft => Some([-40., 0.]),
        Action::ScrollRight => Some([40., 0.]),
        Action::ScrollUp => Some([0., -40.]),
        Action::ScrollDown => Some([0., 40.]),
        _ => None,
    }
}

/// The parts of a `UiTextInput` descriptor that decide whether an accessibility
/// value replacement fits: the byte budget, the raw scalar limit and the
/// content-type filter. Comparing it invalidates queued requests when any of
/// them changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TextInputLimits {
    max_bytes: usize,
    character_limit: Option<u32>,
    content_type: UiTextInputContentType,
    line_type: voxy_gameplay::UiTextInputLineType,
}

impl TextInputLimits {
    fn of(input: &UiTextInput) -> Self {
        Self {
            max_bytes: input.max_bytes,
            character_limit: input.character_limit,
            content_type: input.content_type,
            line_type: input.line_type,
        }
    }
}

struct Target {
    runs: Vec<NodeId>,
    id: NodeId,
    role: UiRole,
    binding: Option<String>,
    enabled: bool,
    input_limit: Option<TextInputLimits>,
}

impl Target {
    /// UTF-8 byte offset into the published display value for an AccessKit
    /// text position. One AccessKit character is one Unicode scalar.
    fn byte_offset(&self, text: &str, position: TextPosition) -> Option<usize> {
        let run = self.runs.iter().position(|id| *id == position.node)?;
        if position.character_index > text::CHUNK {
            return None;
        }
        let characters = run * text::CHUNK + position.character_index;
        text.char_indices()
            .map(|(index, _)| index)
            .chain([text.len()])
            .nth(characters)
    }

    fn selection_bytes(&self, text: &str, range: TextSelection) -> Option<(usize, usize)> {
        let anchor = self.byte_offset(text, range.anchor)?;
        let focus = self.byte_offset(text, range.focus)?;
        Some(if anchor <= focus {
            (anchor, focus)
        } else {
            (focus, anchor)
        })
    }

    /// Accepted text for an accessibility value replacement, or `None` when
    /// the edit cannot fit the descriptor. This mirrors the runtime's
    /// content-type filter followed by the scalar `character_limit` clamp and
    /// the raw UTF-8 `max_bytes` budget, using the published value and
    /// selection to find the replaced range. Password values are masked in
    /// the tree, but the mask is one byte per raw scalar, so the range still
    /// yields the exact scalar budget; the runtime enforces the final raw byte
    /// budget for that case.
    fn accepted_value(
        &self,
        node: &accesskit::Node,
        action: Action,
        value: &str,
    ) -> Option<String> {
        let limits = self.input_limit?;
        if value
            .chars()
            .any(|character| !limits.line_type.allows_text_char(character))
        {
            return None;
        }
        let current = node.value().unwrap_or_default();
        let range = if action == Action::SetValue {
            (0, current.len())
        } else {
            node.text_selection()
                .and_then(|selection| self.selection_bytes(current, *selection))
                .unwrap_or((current.len(), current.len()))
        };
        let accepted = limits.content_type.accept_insert_for_line_type(
            limits.line_type,
            limits.character_limit,
            current,
            range,
            value,
        );
        let result_bytes = if limits.content_type == UiTextInputContentType::Password {
            accepted.len()
        } else {
            current
                .len()
                .saturating_sub(range.1 - range.0)
                .saturating_add(accepted.len())
        };
        (result_bytes <= limits.max_bytes).then_some(accepted)
    }
}

/// Resolved against the same on-screen control both at enqueue and dispatch.
#[derive(Debug)]
pub struct AccessibleAction {
    pub request: ActionRequest,
    pub selection: Option<Selection>,
    pub owner: Owner,
    pub binding: Option<String>,
}

#[derive(Default)]
struct State {
    origin_x: f32,
    next: u64,
    targets: BTreeMap<Owner, Target>,
    owners: Vec<Owner>,
    tree: Option<TreeUpdate>,
    pending: VecDeque<(ActionRequest, Option<Selection>)>,
}

impl State {
    // Snapshot IDs are local to one frame. Give the OS persistent identifiers
    // and retire them permanently on disappearance, rebind or disable.
    fn update_with_runtime(
        &mut self,
        runtime: Option<&SceneUiRuntime>,
        snapshot: &SceneUiSnapshot,
        focus: Option<Owner>,
        tooltip: Option<(Owner, &str)>,
    ) -> bool {
        let mut text_runs = Vec::new();
        let mut update = snapshot.accesskit_tree_update_with_focus_and_tooltip(focus, tooltip);
        let mut targets = BTreeMap::new();
        self.owners.clear();
        let mut children = Vec::with_capacity(update.nodes.len() - 1);
        let mut focused = NodeId(0);
        let mut visible = snapshot
            .elements
            .iter()
            .filter_map(|e| Some((e, e.accessible_label()?.0)));
        for (id, node) in &mut update.nodes[1..] {
            let (element, role) = visible.next().expect("one owner per accessible element");
            let owner = element.owner;
            let binding = &element.descriptor.action;
            let input_limit = element.text_input.as_ref().map(TextInputLimits::of);
            let mut target = self
                .targets
                .remove(&owner)
                .filter(|old| {
                    old.role == role
                        && &old.binding == binding
                        && old.enabled == element.enabled
                        && old.input_limit == input_limit
                })
                .unwrap_or_else(|| Target {
                    id: text::allocate(&mut self.next),
                    runs: Vec::new(),
                    role,
                    binding: binding.clone(),
                    enabled: element.enabled,
                    input_limit,
                });
            if *id == update.focus {
                focused = target.id;
            }
            *id = target.id;
            children.push(*id);
            self.owners.push(owner);
            if role == UiRole::TextInput && input_limit.is_some() {
                target.publish_text(&mut self.next, node, owner, runtime, &mut text_runs);
            }
            if let Some((value, checked)) = runtime.and_then(|ui| ui.control_value(owner)) {
                if node.numeric_value().is_some() {
                    node.set_numeric_value(f64::from(value));
                }
                if node.toggled().is_some() {
                    node.set_toggled(accesskit::Toggled::from(checked));
                }
            }
            targets.insert(owner, target);
            if node.supports_action(Action::Focus) {
                node.add_action(Action::ScrollIntoView);
            }
        }
        self.targets = targets;
        update.nodes.extend(text_runs);
        update.nodes[0].1.set_role(Role::Window);
        update.nodes[0].1.set_children(children);
        if self.origin_x != 0. {
            update.nodes[0]
                .1
                .set_transform(accesskit::Affine::translate((f64::from(self.origin_x), 0.)));
        }
        update.focus = focused;
        if self.tree.as_ref() == Some(&update) {
            return false;
        }
        self.tree = Some(update);
        true
    }

    fn update(
        &mut self,
        snapshot: &SceneUiSnapshot,
        focus: Option<Owner>,
        tooltip: Option<(Owner, &str)>,
    ) -> bool {
        self.update_with_runtime(None, snapshot, focus, tooltip)
    }

    fn resolve(&self, request: &ActionRequest) -> Option<(Owner, &Target, &accesskit::Node)> {
        if request.target_tree != TreeId::ROOT || request.target_node == NodeId(0) {
            return None;
        }
        let update = self.tree.as_ref()?;
        let index = update
            .nodes
            .iter()
            .position(|(id, _)| id == &request.target_node)?;
        let owner = *self.owners.get(index.checked_sub(1)?)?;
        let target = self.targets.get(&owner)?;
        let node = &update.nodes[index].1;
        if target.id != request.target_node
            || !target.enabled
            || !node.supports_action(request.action)
        {
            return None;
        }
        match (&request.data, request.action) {
            (Some(ActionData::Value(text)), Action::ReplaceSelectedText | Action::SetValue)
                if target.role == UiRole::TextInput
                    && target.accepted_value(node, request.action, text).is_some() => {}
            (Some(ActionData::NumericValue(number)), Action::SetValue)
                if target.role == UiRole::Slider && (*number as f32).is_finite() => {}
            (Some(ActionData::SetScrollOffset(point)), Action::SetScrollOffset)
                if (point.x as f32).is_finite() && (point.y as f32).is_finite() => {}
            (Some(ActionData::SetTextSelection(_)), Action::SetTextSelection)
                if target.role == UiRole::TextInput => {}
            (
                _,
                Action::SetValue
                | Action::SetScrollOffset
                | Action::ReplaceSelectedText
                | Action::SetTextSelection,
            )
            | (Some(ActionData::Value(_) | ActionData::SetTextSelection(_)), _) => return None,
            _ => {}
        }
        Some((owner, target, node))
    }

    fn enqueue(&mut self, request: ActionRequest) {
        if self.pending.len() >= MAX_PENDING {
            return;
        }
        let Some((_, target, node)) = self.resolve(&request) else {
            return;
        };
        let selection = if let Some(ActionData::SetTextSelection(range)) = &request.data {
            let Some(selection) = target.selection(node.value().unwrap_or_default(), *range) else {
                return;
            };
            Some(selection)
        } else {
            None
        };
        let mut request = request;
        if target.role == UiRole::TextInput
            && matches!(
                request.action,
                Action::ReplaceSelectedText | Action::SetValue
            )
            && let Some(ActionData::Value(text)) = &request.data
            && let Some(accepted) = target.accepted_value(node, request.action, text)
        {
            if accepted.is_empty() {
                // Normal-size rejected-only/zero-budget values stay queued and
                // become the runtime's usual silent no-op. Only an oversized
                // payload is dropped so the bounded queue never retains it.
                if !text.is_empty() && text.len() > MAX_TEXT_BYTES {
                    return;
                }
            } else if text.len() > MAX_TEXT_BYTES {
                // Keep the bounded queue guarantee while letting a character
                // limit or content filter shrink an oversized payload to the
                // exact text the runtime would accept.
                request.data = Some(ActionData::Value(accepted.into_boxed_str()));
            }
        }
        self.pending.push_back((request, selection));
    }

    fn take_actions(&mut self) -> Vec<AccessibleAction> {
        let mut actions = Vec::with_capacity(self.pending.len());
        while let Some((request, selection)) = self.pending.pop_front() {
            if let Some((owner, target, _)) = self.resolve(&request) {
                actions.push(AccessibleAction {
                    request,
                    selection,
                    owner,
                    binding: target.binding.clone(),
                });
            }
        }
        actions
    }
}

#[derive(Clone)]
struct Callbacks(Arc<Mutex<State>>);
impl ActivationHandler for Callbacks {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.lock().ok()?.tree.clone()
    }
}
impl ActionHandler for Callbacks {
    fn do_action(&mut self, request: ActionRequest) {
        if let Ok(mut state) = self.0.lock() {
            state.enqueue(request);
        }
    }
}
impl DeactivationHandler for Callbacks {
    fn deactivate_accessibility(&mut self) {
        if let Ok(mut state) = self.0.lock() {
            state.pending.clear();
        }
    }
}

fn empty_snapshot() -> SceneUiSnapshot {
    SceneUiSnapshot {
        viewport: [0.; 2],
        elements: Vec::new(),
    }
}

pub struct AccessibilityBridge {
    adapter: Adapter,
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for AccessibilityBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessibilityBridge")
            .finish_non_exhaustive()
    }
}

impl AccessibilityBridge {
    /// Construct before showing the window, even if the first frame has no UI.
    pub fn new(event_loop: &ActiveEventLoop, window: &Window) -> Self {
        let mut initial = State::default();
        initial.update(&empty_snapshot(), None, None);
        let state = Arc::new(Mutex::new(initial));
        let handlers = Callbacks(Arc::clone(&state));
        let adapter = Adapter::with_direct_handlers(
            event_loop,
            window,
            handlers.clone(),
            handlers.clone(),
            handlers,
        );
        Self { adapter, state }
    }

    pub fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    pub fn publish(
        &mut self,
        runtime: Option<&SceneUiRuntime>,
        snapshot: Option<&SceneUiSnapshot>,
        focus: Option<Owner>,
        tooltip: Option<(Owner, &str)>,
    ) {
        self.publish_at(0., runtime, snapshot, focus, tooltip);
    }

    /// Keep bounds, text runs and hit testing in the same physical screen
    /// coordinates when the editor reserves a rail to the left of the game.
    pub fn publish_at(
        &mut self,
        origin_x: f32,
        runtime: Option<&SceneUiRuntime>,
        snapshot: Option<&SceneUiSnapshot>,
        focus: Option<Owner>,
        tooltip: Option<(Owner, &str)>,
    ) {
        let empty = empty_snapshot();
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        state.origin_x = origin_x;
        if !state.update_with_runtime(runtime, snapshot.unwrap_or(&empty), focus, tooltip) {
            return;
        }
        let Some(tree) = state.tree.clone() else {
            return;
        };
        // Some backends synchronously call activation during the update.
        drop(state);
        self.adapter.update_if_active(move || tree);
    }

    #[must_use]
    pub fn take_actions(&mut self) -> Vec<AccessibleAction> {
        self.state
            .lock()
            .map(|mut state| state.take_actions())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
