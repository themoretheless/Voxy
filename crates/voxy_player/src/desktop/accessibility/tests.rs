use super::*;
use voxy_gameplay::{UiElement, UiText, UiTextInput, extract_scene_ui};
use voxy_scene::{SceneGraph, Transform};

fn pair() -> SceneUiSnapshot {
    let mut scene = SceneGraph::new(2);
    for label in ["Back", "Restart"] {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.; 2],
                    size: [1.; 2],
                    color: [1.; 4],
                    layer: 0,
                    enabled: true,
                    action: Some(label.to_lowercase()),
                    text: Some(UiText {
                        font: "interface".into(),
                        content: label.into(),
                        size: 14.,
                        color: [1.; 4],
                    }),
                },
            )
            .unwrap();
    }
    extract_scene_ui(&scene, [100.; 2], 2).unwrap()
}
fn click(id: NodeId) -> ActionRequest {
    ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: id,
        data: None,
    }
}

#[test]
fn offset_accessibility_tree_moves_without_replacing_focused_controls() {
    let snapshot = pair();
    let owner = snapshot.elements[0].owner;
    let mut state = State::default();
    assert!(state.update(&snapshot, Some(owner), None));
    let initial = state.tree.clone().unwrap();
    assert!(initial.nodes[0].1.transform().is_none());
    state.origin_x = 444.;
    assert!(state.update(&snapshot, Some(owner), None));
    let shifted = state.tree.as_ref().unwrap();
    assert_eq!(shifted.focus, initial.focus);
    assert_eq!(
        shifted.nodes[0].1.transform(),
        Some(&accesskit::Affine::translate((444., 0.)))
    );
    assert_eq!(&shifted.nodes[1..], &initial.nodes[1..]);
    assert!(!state.update(&snapshot, Some(owner), None));
    state.origin_x = 0.;
    assert!(state.update(&snapshot, Some(owner), None));
    assert_eq!(state.tree, Some(initial));
}

#[test]
fn held_click_follows_the_owner_and_its_focus_through_reordering() {
    let mut snapshot = pair();
    let mut state = State::default();
    let back = snapshot.elements[0].owner;
    assert!(state.update(&snapshot, Some(back), None));
    assert!(!state.update(&snapshot, Some(back), None));
    let original = state.tree.as_ref().unwrap().focus;
    assert_ne!(original, NodeId(0));
    state.enqueue(click(original));
    snapshot.elements.reverse();
    assert!(state.update(&snapshot, Some(back), None));
    let reordered = state.tree.as_ref().unwrap();
    assert_eq!(reordered.focus, original);
    assert_eq!(reordered.nodes[0].1.children()[1], original);
    let actions = state.take_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].owner, back);
    assert_eq!(actions[0].binding.as_deref(), Some("back"));
}

#[test]
fn hidden_disabled_rebound_or_replaced_buttons_cannot_receive_an_old_click() {
    for change in 0..5 {
        let mut snapshot = pair();
        let mut state = State::default();
        state.update(&snapshot, None, None);
        let first = state.tree.as_ref().unwrap().nodes[1].0;
        state.enqueue(click(first));
        match change {
            0 => snapshot.elements[0].clip = None,
            1 => snapshot.elements[0].enabled = false,
            2 => snapshot.elements[0].descriptor.action = Some("erase".into()),
            3 => snapshot = pair(),
            _ => snapshot = empty_snapshot(),
        }
        state.update(&snapshot, None, None);
        state.enqueue(click(first));
        assert!(state.take_actions().is_empty());
        if change == 1 {
            let disabled = state.tree.as_ref().unwrap().nodes[1].0;
            state.enqueue(click(disabled));
            assert!(state.pending.is_empty());
        }
    }
}

#[test]
fn stalled_window_bounds_callbacks_and_never_retains_oversize_text() {
    let mut snapshot = pair();
    let mut state = State::default();
    state.update(&snapshot, None, None);
    let ids = state.tree.as_ref().unwrap().nodes[0].1.children().to_vec();
    for n in 0..1000 {
        state.enqueue(click(ids[n % 2]));
    }
    let delivered = state.take_actions();
    assert_eq!(delivered.len(), MAX_PENDING);
    for (i, a) in delivered.iter().enumerate() {
        assert_eq!(a.request.target_node, ids[i % 2]);
    }
    snapshot.elements[0].text_input = Some(UiTextInput {
        text: String::new(),
        max_bytes: 4,
        ..Default::default()
    });
    state.update(&snapshot, None, None);
    let id = state.tree.as_ref().unwrap().nodes[1].0;
    for input in [
        "a".repeat(65_536),
        "界界".into(),
        "\n".into(),
        "test".into(),
    ] {
        state.enqueue(ActionRequest {
            action: Action::SetValue,
            data: Some(ActionData::Value(input.into_boxed_str())),
            ..click(id)
        });
    }
    assert_eq!(state.pending.len(), 1);
    assert_eq!(
        state.take_actions()[0].request.data,
        Some(ActionData::Value("test".into()))
    );
    assert!(state.pending.is_empty());
}

#[test]
fn deactivation_discards_pending_requests_but_activation_returns_the_latest_tree() {
    let state = Arc::new(Mutex::new(State::default()));
    state.lock().unwrap().update(&pair(), None, None);
    let mut hooks = Callbacks(Arc::clone(&state));
    let first = hooks.request_initial_tree().unwrap();
    let id = first.nodes[1].0;
    hooks.do_action(click(id));
    hooks.deactivate_accessibility();
    assert!(state.lock().unwrap().pending.is_empty());
    state.lock().unwrap().update(&empty_snapshot(), None, None);
    assert_eq!(hooks.request_initial_tree().unwrap().nodes.len(), 1);
}

#[test]
fn scroll_actions_move_the_viewport_in_content_space() {
    assert_eq!(scroll_step(Action::ScrollLeft), Some([-40., 0.]));
    assert_eq!(scroll_step(Action::ScrollRight), Some([40., 0.]));
    assert_eq!(scroll_step(Action::ScrollUp), Some([0., -40.]));
    assert_eq!(scroll_step(Action::ScrollDown), Some([0., 40.]));
    assert_eq!(scroll_step(Action::ScrollIntoView), None);
}

#[test]
fn a_field_spanning_multiple_runs_retains_its_utf8_selection_direction_and_id() {
    use accesskit::{TextPosition, TextSelection};
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(owner, pair().elements[0].descriptor.clone())
        .unwrap();
    let value = format!("{} 猫😊я", "x".repeat(254));
    scene
        .insert_component(
            owner,
            UiTextInput {
                text: value.clone(),
                max_bytes: 4096,
                ..Default::default()
            },
        )
        .unwrap();
    let mut ui = SceneUiRuntime::new(1);
    ui.refresh(&scene, [320., 200.]).unwrap();
    ui.focus_text(Some(owner));
    assert!(!ui.set_text_selection(owner, 256, 0));
    assert!(ui.set_text_selection(owner, value.len(), 255));
    let mut state = State::default();
    state.update_with_runtime(Some(&ui), ui.snapshot().unwrap(), Some(owner), None);
    let tree = state.tree.as_ref().unwrap();
    let (field, node) = &tree.nodes[1];
    let field = *field;
    assert_eq!(tree.focus, field);
    assert_eq!(node.value(), Some(value.as_str()));
    assert_eq!(node.children().len(), 2);
    let (first, last) = (node.children()[0], node.children()[1]);
    let tail = &tree.nodes[3].1;
    assert_eq!(tail.value(), Some("猫😊я"));
    assert_eq!(tail.character_lengths(), &[3, 4, 2]);
    assert_eq!(tail.word_starts(), &[0]);
    assert_eq!(tail.previous_on_line(), Some(first));
    assert_eq!(tree.nodes[2].1.next_on_line(), Some(last));
    let pos = |node, character_index| TextPosition {
        node,
        character_index,
    };
    let range = |anchor, focus| TextSelection { anchor, focus };
    assert_eq!(
        node.text_selection(),
        Some(&range(pos(last, 3), pos(last, 0)))
    );
    let select = |range| ActionRequest {
        action: Action::SetTextSelection,
        data: Some(ActionData::SetTextSelection(range)),
        ..click(field)
    };
    state.enqueue(select(range(pos(field, 0), pos(last, 0))));
    state.enqueue(select(range(pos(first, 0), pos(last, 4))));
    state.enqueue(select(range(pos(first, 256), pos(last, 0))));
    assert!(state.take_actions().is_empty());
    let request = select(range(pos(last, 2), pos(first, 254)));
    state.enqueue(request.clone());
    let selection = state.take_actions().pop().unwrap().selection.unwrap();
    assert!(selection.apply(&mut ui, owner));
    assert_eq!(ui.text_selection(owner), Some((254, 262)));
    assert_eq!(ui.text_cursor(owner), Some(254));
    assert_eq!(ui.copy_text().as_deref(), Some(" 猫😊"));
    state.enqueue(request);
    ui.replace_text(owner, "new").unwrap();
    state.update_with_runtime(Some(&ui), ui.snapshot().unwrap(), Some(owner), None);
    assert!(
        !state
            .take_actions()
            .pop()
            .unwrap()
            .selection
            .unwrap()
            .apply(&mut ui, owner)
    );
    let tree = state.tree.as_ref().unwrap();
    assert_eq!(tree.nodes[1].0, field);
    assert_eq!(tree.nodes[1].1.children(), &[first]);
    assert_eq!(tree.nodes[2].1.next_on_line(), None);
    assert_eq!(ui.text_selection(owner), None);
    ui.replace_text(owner, "").unwrap();
    state.update_with_runtime(Some(&ui), ui.snapshot().unwrap(), Some(owner), None);
    let tree = state.tree.as_ref().unwrap();
    assert_eq!(tree.nodes[2].1.character_lengths(), &[] as &[u8]);
    assert_eq!(
        tree.nodes[1].1.text_selection(),
        Some(&range(pos(first, 0), pos(first, 0)))
    );
}

#[test]
fn password_accessibility_value_is_masked_and_selection_maps_back_to_raw_bytes() {
    use accesskit::{TextPosition, TextSelection};
    use voxy_gameplay::UiTextInputContentType;
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            UiElement {
                origin: [0.; 2],
                size: [1.; 2],
                color: [1.; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: Some(UiText {
                    font: "interface".into(),
                    content: "a猫b".into(),
                    size: 16.,
                    color: [1.; 4],
                }),
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            UiTextInput {
                text: "a猫b".into(),
                max_bytes: 32,
                content_type: UiTextInputContentType::Password,
                ..Default::default()
            },
        )
        .unwrap();
    let mut ui = SceneUiRuntime::new(1);
    ui.refresh(&scene, [320., 200.]).unwrap();
    ui.focus_text(Some(owner));
    assert!(ui.set_text_selection(owner, 1, 4));
    let mut state = State::default();
    state.update_with_runtime(Some(&ui), ui.snapshot().unwrap(), Some(owner), None);
    let tree = state.tree.as_ref().unwrap();
    let (field, node) = &tree.nodes[1];
    let field = *field;
    assert_eq!(node.value(), Some("***"));
    assert_eq!(
        tree.nodes[2].1.value(),
        Some("***"),
        "the accessibility text run is masked"
    );
    assert_eq!(tree.nodes[2].1.character_lengths(), &[1, 1, 1]);
    let run = node.children()[0];
    let pos = |character_index| TextPosition {
        node: run,
        character_index,
    };
    let range = |anchor, focus| TextSelection { anchor, focus };
    // Raw selection is bytes 1..4 ("猫"); the display selection is chars 1..2.
    assert_eq!(
        node.text_selection(),
        Some(&range(pos(1), pos(2))),
        "selection offsets follow the masked display text"
    );
    // A client selecting the first two mask characters selects the raw
    // scalars they stand for.
    state.enqueue(ActionRequest {
        action: Action::SetTextSelection,
        data: Some(ActionData::SetTextSelection(range(pos(0), pos(2)))),
        ..click(field)
    });
    let selection = state.take_actions().pop().unwrap().selection.unwrap();
    assert!(selection.apply(&mut ui, owner));
    assert_eq!(ui.text_selection(owner), Some((0, 4)));
    assert_eq!(ui.text_cursor(owner), Some(4));
    assert_eq!(ui.copy_text().as_deref(), Some("a猫"));
    assert_eq!(ui.text_value(owner), Some("a猫b"));
}
