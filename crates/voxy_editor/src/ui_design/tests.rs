use super::*;
use crate::{panels::Action, project_prefab_tests::Temp};

fn empty(root: &Temp) -> App {
    let path = crate::project::create(&root.0.join("design"), "UI test").unwrap();
    let mut app = App::from_project(&path).unwrap();
    app.panel_action(Action::GameUi(Command::Toggle)).unwrap();
    assert!(app.designing_ui());
    app
}

#[test]
fn ui_design_persists_as_scene_components_and_supports_undo() -> ResultOf {
    let temp = Temp::new();
    let mut app = empty(&temp);
    for kind in [Widget::Panel, Widget::Label, Widget::Button] {
        app.panel_action(Action::GameUi(Command::Add(kind)))?;
        assert!(app.designing_ui());
    }
    assert_eq!(app.instances.len(), 3);
    assert_eq!(app.object_ids[app.selected].0, "ui-3");
    let action = |command| Action::GameUi(command);
    app.panel_action(action(Command::Color(3)))?;
    app.panel_action(action(Command::Align(UiTextAlign::End)))?;
    app.edit_ui_field(0, "12.5")?;
    app.edit_ui_field(2, "44")?;
    app.edit_ui_field(9, "NEXT ROUND")?;
    app.panel_action(Action::Field(6))?;
    app.field_key(KeyCode::KeyG, Some("GO"))?;
    app.panel_action(Action::Save)?;
    assert!(app.scene_matches_save());
    let saved = app.authoring_document()?;
    let heading = read(&saved.objects[1])?;
    let object = &saved.objects[2];
    let button = read(object)?;
    assert!(heading.origin[1] + heading.size[1] < button.origin[1]);
    assert_eq!(button.origin[0], 0.125);
    assert_eq!(button.size[0], 0.44);
    assert_eq!(button.color, SWATCHES[3]);
    assert_eq!(button.text.unwrap().content, "GO");
    assert_eq!(object.components[ALIGNMENT]["align"], "end");
    assert_eq!(object.components[HINT]["text"], "NEXT ROUND");
    app.edit_key(KeyCode::KeyZ)?;
    assert_eq!(
        read(&app.authoring_document()?.objects[2])?
            .text
            .unwrap()
            .content,
        "START"
    );
    app.edit_key(KeyCode::KeyY)?;
    assert_eq!(saved, app.authoring_document()?);
    app.load_authoring()?;
    assert_eq!(saved, app.authoring_document()?);
    let layout = voxy_gameplay::extract_scene_ui(&app.scene, [1000., 800.], 128)?;
    assert_eq!(layout.elements.len(), 3);
    let tip = layout
        .elements
        .iter()
        .find(|el| el.descriptor.action.is_some())
        .unwrap();
    assert_eq!(tip.rect[0], 125.);
    assert_eq!(tip.rect[2], 440.);
    app.stop_workers()?;
    Ok(())
}

#[test]
fn ui_design_invalid_draft_cannot_change_disk_or_start_play() -> ResultOf {
    let temp = Temp::new();
    let mut app = empty(&temp);
    app.ui_command(Command::Add(Widget::Label))?;
    app.panel_action(Action::Save)?;
    let original = app.authoring_document()?;
    let file = temp.0.join("design/main.scene.json");
    let saved = std::fs::read(&file)?;
    for (field, text) in [
        (2, "0"),
        (0, "-250"),
        (7, "500"),
        (10, "absent"),
        (5, "101"),
    ] {
        app.panel_action(Action::Field(field))?;
        app.field_key(KeyCode::Digit0, Some(text))?;
        for cmd in [Action::Save, Action::Play] {
            assert!(app.panel_action(cmd).is_err());
            assert_eq!(app.field, Some((field, text.to_string())));
            assert!(app.play.playing.is_none());
            assert_eq!(std::fs::read(&file)?, saved);
            assert_eq!(original, app.authoring_document()?);
        }
        app.field_key(KeyCode::Escape, None)?;
    }
    app.stop_workers()?;
    Ok(())
}

#[test]
fn ui_design_uses_hotkey_and_leaves_authored_ui_unchanged_in_play() -> ResultOf {
    let temp = Temp::new();
    let mut app = empty(&temp);
    app.ui_command(Command::Add(Widget::Button))?;
    let before = app.authoring_document()?;
    app.edit_key(KeyCode::KeyU)?;
    assert_eq!(app.inspector, InspectorMode::Transform);
    app.edit_key(KeyCode::KeyU)?;
    assert!(app.designing_ui());
    app.panel_action(Action::Play)?;
    assert!(!app.designing_ui() && app.play.playing.is_some());
    assert!(app.ui_command(Command::Add(Widget::Button)).is_err());
    app.panel_action(Action::Play)?;
    assert!(app.designing_ui());
    assert_eq!(before, app.authoring_document()?);
    app.stop_workers()?;
    Ok(())
}

#[test]
fn ui_design_switching_fields_commits_or_keeps_the_draft() -> ResultOf {
    let temp = Temp::new();
    let mut app = empty(&temp);
    app.ui_command(Command::Add(Widget::Button))?;
    app.panel_action(Action::Field(6))?;
    app.field_key(KeyCode::KeyN, Some("NEXT"))?;
    app.panel_action(Action::Field(7))?;
    let current = || read(&app.authoring_document()?.objects[0]);
    assert_eq!(current()?.text.unwrap().content, "NEXT");
    app.field_key(KeyCode::Digit0, Some("0"))?;
    let doc = app.authoring_document()?;
    for action in [
        Action::Field(6),
        Action::GameUi(Command::Toggle),
        Action::GameUi(Command::Enabled),
        Action::Select(0),
    ] {
        assert!(app.panel_action(action).is_err());
        assert_eq!(app.field, Some((7, "0".into())));
        assert_eq!(app.authoring_document()?, doc);
    }
    app.field_key(KeyCode::Escape, None)?;
    app.panel_action(Action::Field(8))?;
    app.field_key(KeyCode::Backspace, None)?;
    app.panel_action(Action::Save)?;
    assert!(
        read(&app.authoring_document()?.objects[0])?
            .action
            .is_none()
    );
    app.stop_workers()?;
    Ok(())
}

#[test]
fn ui_design_editing_preserves_utf8_selection_and_untouched_precision() -> ResultOf {
    let temp = Temp::new();
    let mut app = empty(&temp);
    app.ui_command(Command::Add(Widget::Button))?;
    app.edit_ui_field(1, "28.12345")?;
    let doc = app.authoring_document()?;
    app.panel_action(Action::Field(1))?;
    app.panel_action(Action::Field(8))?;
    assert_eq!(app.authoring_document()?, doc);
    app.field_key(KeyCode::KeyR, Some("игра.запск"))?;
    for _ in 0..2 {
        app.field_key(KeyCode::ArrowLeft, None)?;
    }
    app.field_key(KeyCode::KeyE, Some("у"))?;
    app.modifiers = winit::keyboard::ModifiersState::CONTROL;
    app.field_key(KeyCode::KeyZ, None)?;
    assert_eq!(app.field.as_ref().unwrap().1, "игра.запск");
    app.field_key(KeyCode::KeyY, None)?;
    app.modifiers = winit::keyboard::ModifiersState::empty();
    app.field_key(KeyCode::Enter, None)?;
    assert_eq!(
        read(&app.authoring_document()?.objects[0])?
            .action
            .as_deref(),
        Some("игра.запуск")
    );
    app.stop_workers()?;
    Ok(())
}
