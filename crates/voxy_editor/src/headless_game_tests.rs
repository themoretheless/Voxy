use crate::*;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "voxy-combined-{}-{nonce}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn project(&self) -> PathBuf {
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/interactive-project");
        let root = self.0.join("source");
        std::fs::create_dir(&root).unwrap();
        for entry in std::fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                std::fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
            }
        }
        root.join("project.voxy")
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn host() -> Result<GameHost, Box<dyn std::error::Error>> {
    let mut host = GameHost::new(editor_component_registry()?);
    host.ui_actions = Some(voxy_gameplay::UiActionSetup::new(|handlers| {
        handlers.register("sample.dismiss".into(), |_, event, commands| {
            commands
                .push(voxy_scene::SceneCommand::SetActive(event.owner, false))
                .map_err(|error| error.to_string().into())
        })
    }));
    Ok(host)
}
fn object<'a>(scene: &'a voxy_scene::SceneDocument, name: &str) -> &'a voxy_scene::SceneObject {
    scene.objects.iter().find(|o| o.id.0 == name).unwrap()
}
#[test]
fn editor_stop_restores_startup_after_leaving_it() -> Result<(), Box<dyn std::error::Error>> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-interactive-scene");
    let mut game = HeadlessGame::play_project(&path, GameHost::new(editor_component_registry()?))?;
    let original = game.snapshot()?;
    assert!(!game.app.standalone);
    game.transition_scene("closeup.scene.json")?;
    assert_eq!(game.active_scene_path(), Some("closeup.scene.json"));
    assert_ne!(game.snapshot()?, original);
    game.app.toggle_play()?;
    assert_eq!(game.snapshot()?, original);
    assert!(game.app.play.playing.is_none());
    game.stop()
}

fn replay(
    game: &mut HeadlessGame,
) -> Result<(voxy_scene::SceneDocument, (u64, f32), f32), Box<dyn std::error::Error>> {
    game.pointer([20., 20.], [1280., 720.], true)?;
    game.pointer([20., 20.], [1280., 720.], false)?;
    assert!(object(&game.snapshot()?, "dismiss").active); // Commands publish at advance.
    game.key(KeyCode::ArrowRight, true)?;
    let mut max_height = 0_f32;
    for tick in 0..180 {
        if tick == 25 {
            game.key(KeyCode::Space, true)?;
        }
        if tick == 26 {
            game.key(KeyCode::Space, false)?;
        }
        game.advance(1.0 / 60.0)?;
        let snapshot = game.snapshot()?;
        let player = object(&snapshot, "player");
        assert!(player.translation[0] <= 0.801, "wall penetration");
        assert!(player.translation[1] >= 0.099, "floor penetration");
        max_height = max_height.max(player.translation[1]);
    }
    game.key(KeyCode::ArrowRight, false)?;
    let snapshot = game.snapshot()?;
    let player = object(&snapshot, "player");
    assert!(player.translation[0] > 0.7 && player.translation[0] < 0.801);
    assert!(player.translation[1] >= 0.099 && player.translation[1] < 0.11);
    assert!(max_height > 0.3, "jump was not delivered");
    assert!(!object(&snapshot, "dismiss").active);
    assert_eq!(game.fixed_ticks(), 180);
    let attribution = game.frame_attribution();
    assert_eq!(attribution.frames_recorded, 180);
    assert_ne!(attribution.dominant_domain, "idle");
    assert!(attribution.max.total_cpu_us >= attribution.p99.total_cpu_us);
    assert!(attribution.p99.total_cpu_us >= attribution.mean.total_cpu_us);
    let encoded_attr = serde_json::to_string(&attribution)?;
    let decoded_attr: crate::FrameDomainAttribution = serde_json::from_str(&encoded_attr)?;
    assert_eq!(decoded_attr, attribution);
    let audio = game.audio_stats().ok_or("audio missing")?;
    assert_eq!(audio.0, 144_000);
    assert!(audio.1 > 0.);
    Ok((snapshot, audio, max_height))
}
#[test]
fn project_play_standalone_and_source_free_package_share_interactive_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = temp.project();
    let config = host()?;
    let mut editor = App::from_project_with_registry(&path, config.components)?;
    editor.ui_action_setup = config.ui_actions;
    let authored = editor.authoring_document()?;
    editor.toggle_play()?;
    let mut play = HeadlessGame { app: editor };
    let expected = replay(&mut play)?;
    play.app.toggle_play()?;
    assert_eq!(play.snapshot()?, authored);
    assert!(play.audio_stats().is_none());
    play.stop()?;
    let mut standalone = HeadlessGame::open_project(&path, host()?)?;
    assert_eq!(replay(&mut standalone)?, expected);
    standalone.stop()?;
    let output = temp.0.join("interactive.vpak");
    export_project_package_with_host(&path, &output, host()?)?;
    assert!(path.parent().unwrap().join(".voxy-cache").is_dir());
    std::fs::remove_dir_all(path.parent().unwrap())?;
    let archive = std::fs::read(&output)?;
    let mut packaged = HeadlessGame::open_package(&output, host()?)?;
    assert_eq!(
        packaged.app.authoring.authoring_project.root(),
        output.parent().unwrap().canonicalize()?
    );
    assert!(packaged.app.authoring.scene_path.is_none());
    assert_eq!(replay(&mut packaged)?, expected);
    packaged.stop()?;
    // A package can live in the sealed Resources directory of a signed app.
    // Decoding its audio must leave the installation byte-for-byte intact.
    assert_eq!(std::fs::read(&output)?, archive);
    assert_eq!(std::fs::read_dir(&temp.0)?.count(), 1);
    Ok(())
}
#[test]
fn character_replication_checkpoint_continues_an_airborne_player()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let project = temp.project();
    let mut game = HeadlessGame::open_project(&project, host()?)?;
    for _ in 0..5 {
        game.advance(1.0 / 60.0)?;
    }
    game.key(KeyCode::ArrowRight, true)?;
    game.key(KeyCode::Space, true)?;
    game.advance(1.0 / 60.0)?;
    game.key(KeyCode::Space, false)?;
    for _ in 0..4 {
        game.advance(1.0 / 60.0)?;
    }
    let saved = game.character_replication_snapshot()?;
    let mut encoded = Vec::new();
    saved.write_frame(&mut encoded, 64 * 1024)?;
    let saved = CharacterReplicationSnapshot::read_frame(&mut encoded.as_slice(), 64 * 1024)?;
    assert_eq!(saved.scene.tick, 10);
    assert!(object(&saved.scene.document, "player").translation[1] > 0.1);
    let registry = editor_component_registry()?;
    let mut scene = saved.scene.document.load(&registry, 64)?;
    let mut physics = voxy_gameplay::CharacterPhysics::new(&scene.graph, 128, 128);
    let encoded = saved
        .physics
        .ok_or("missing character state")?
        .to_json(64 * 1024)?;
    let checkpoint =
        voxy_gameplay::CharacterPhysicsCheckpoint::from_json(&encoded, 64 * 1024, 128)?;
    physics.restore_checkpoint(&scene.graph, &checkpoint, |id| scene.resolve(id))?;
    let mut input = voxy_gameplay::player_input_with_gamepad()?;
    input.restore_checkpoint(&saved.input)?;
    let player = scene
        .resolve(&voxy_scene::ObjectId("player".into()))
        .unwrap();
    for _ in 0..24 {
        game.advance(1.0 / 60.0)?;
        physics.fixed_step(&mut scene.graph, &mut input, 1.0 / 60.0)?;
        let expected = game.character_replication_snapshot()?;
        assert_eq!(
            scene.graph.local(player)?.translation.to_array(),
            object(&expected.scene.document, "player").translation
        );
        assert_eq!(
            Some(physics.checkpoint(&scene.graph, |node| scene.identity(node).cloned())?),
            expected.physics
        );
    }
    game.key(KeyCode::ArrowRight, false)?;
    let snapshot = game.character_replication_snapshot()?;
    let steps = [
        Some(KeyCode::ArrowLeft),
        None,
        Some(KeyCode::ArrowRight),
        None,
        None,
    ];
    assert!(
        snapshot
            .replay_character_inputs(&registry, 64, &steps, 4)
            .is_err()
    );
    let predicted = snapshot.replay_character_inputs(&registry, 64, &steps, 5)?;
    for key in steps {
        if let Some(key) = key {
            game.key(key, true)?;
        }
        game.advance(1.0 / 60.0)?;
        if let Some(key) = key {
            game.key(key, false)?;
        }
    }
    let player = predicted
        .resolve(&voxy_scene::ObjectId("player".into()))
        .unwrap();
    assert_eq!(
        predicted.graph.local(player)?.translation.to_array(),
        object(&game.snapshot()?, "player").translation
    );
    game.stop()?;
    Ok(())
}

#[test]
fn packaged_game_replicates_authoritative_fixed_ticks_over_tcp()
-> Result<(), Box<dyn std::error::Error>> {
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;
    use voxy_scene::{SnapshotBaseline, SnapshotRollbackBuffer, SnapshotUpdate};

    const MAX_BYTES: usize = 64 * 1024;
    let temp = Temp::new();
    let project = temp.project();
    let package = temp.0.join("replication.vpak");
    export_project_package_with_host(&project, &package, host()?)?;
    std::fs::remove_dir_all(project.parent().unwrap())?;
    let mut game = HeadlessGame::open_package(&package, host()?)?;
    let mut history = SnapshotRollbackBuffer::new(2);
    history.push(game.replication_snapshot()?)?;

    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let mut client = TcpStream::connect(listener.local_addr()?)?;
    let (mut server, _) = listener.accept()?;
    let timeout = Some(Duration::from_secs(2));
    client.set_read_timeout(timeout)?;
    client.set_write_timeout(timeout)?;
    server.set_read_timeout(timeout)?;
    server.set_write_timeout(timeout)?;
    SnapshotBaseline::Full.write_request(&mut client)?;
    history.serve_update(&mut server, MAX_BYTES)?;
    let SnapshotUpdate::Full(initial) = SnapshotUpdate::read_frame(&mut client, MAX_BYTES)? else {
        panic!("new client must receive a full scene");
    };
    assert_eq!(initial.tick, 0);

    game.key(KeyCode::ArrowRight, true)?;
    for _ in 0..10 {
        game.advance(1.0 / 60.0)?;
    }
    let target = game.replication_snapshot()?;
    assert_eq!(target.tick, 10);
    assert!(
        object(&target.document, "player").translation[0]
            > object(&initial.document, "player").translation[0]
    );
    history.push(target.clone())?;
    SnapshotBaseline::Confirmed {
        tick: initial.tick,
        state_crc32c: initial.state_crc32c,
    }
    .write_request(&mut client)?;
    history.serve_update(&mut server, MAX_BYTES)?;
    let reply = SnapshotUpdate::read_frame(&mut client, MAX_BYTES)?;
    assert!(matches!(&reply, SnapshotUpdate::Delta(_)));
    let mut prediction = SnapshotRollbackBuffer::new(2);
    prediction.push(initial.into_owned())?;
    let registry = editor_component_registry()?;
    let loaded = prediction
        .apply_authoritative_update(&registry, 64, reply)?
        .unwrap();
    assert_eq!(prediction.get(10), Some(&target));
    let player = loaded
        .resolve(&voxy_scene::ObjectId("player".into()))
        .unwrap();
    assert_eq!(
        loaded.graph.local(player)?.translation.x,
        object(&target.document, "player").translation[0]
    );
    game.stop()?;
    Ok(())
}

#[test]
fn headless_focus_loss_cancels_input_and_ui_capture_and_invalid_events_do_not_advance()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = temp.project();
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let before = game.snapshot()?;
    for dt in [f64::NAN, f64::INFINITY, -1.] {
        assert!(game.advance(dt).is_err());
    }
    assert!(game.pointer([f32::NAN, 20.], [1280., 720.], true).is_err());
    assert!(game.pointer([20., 20.], [0., 720.], true).is_err());
    assert_eq!(game.fixed_ticks(), 0);
    assert_eq!(game.snapshot()?, before);
    game.key(KeyCode::ArrowRight, true)?;
    for _ in 0..10 {
        game.advance(1.0 / 60.0)?;
    }
    let x = object(&game.snapshot()?, "player").translation[0];
    assert!(x > 0.);
    game.pointer([20., 20.], [1280., 720.], true)?;
    game.set_focused(false);
    for _ in 0..10 {
        game.advance(1.0 / 60.0)?;
    }
    assert!((object(&game.snapshot()?, "player").translation[0] - x).abs() < 1e-6);
    game.set_focused(true);
    game.pointer([20., 20.], [1280., 720.], false)?;
    game.advance(1.0 / 60.0)?;
    assert!(object(&game.snapshot()?, "dismiss").active);
    game.key(KeyCode::Tab, true)?;
    game.key(KeyCode::Space, true)?;
    game.key(KeyCode::Space, false)?;
    game.advance(1.0 / 60.0)?;
    let after = game.snapshot()?;
    assert!(!object(&after, "dismiss").active);
    assert!(
        object(&after, "player").translation[1] < 0.11,
        "focused UI leaked Space into jump"
    );
    game.stop()
}

#[test]
fn gameplay_input_checkpoint_keeps_quick_jump_and_following_simulation()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = temp.project();
    let mut original = HeadlessGame::open_project(&path, host()?)?;
    let mut resumed = HeadlessGame::open_project(&path, host()?)?;
    for game in [&mut original, &mut resumed] {
        game.pointer([20., 20.], [1280., 720.], true)?;
        game.pointer([20., 20.], [1280., 720.], false)?;
        game.advance(1. / 60.)?;
    }
    original.key(KeyCode::ArrowRight, true)?;
    original.key(KeyCode::Space, true)?;
    original.key(KeyCode::Space, false)?;
    let saved = original.input_checkpoint();
    let encoded = voxy_gameplay::encode_input_checkpoint(&saved, 65536, 131, 16)?;
    let input_file = temp.0.join("input-checkpoint.json");
    std::fs::write(&input_file, encoded)?;
    let decoded = voxy_gameplay::decode_input_checkpoint(
        &std::fs::read_to_string(input_file)?,
        65536,
        131,
        16,
    )?;
    resumed.set_focused(false);
    resumed.restore_input_checkpoint(&decoded)?;
    assert_eq!(resumed.input_checkpoint(), saved);
    let mut bad = saved.clone();
    bad.version = 2;
    assert!(resumed.restore_input_checkpoint(&bad).is_err());
    assert_eq!(resumed.input_checkpoint(), saved);
    let start = object(&original.snapshot()?, "player").translation[1];
    let mut peak = start;
    for tick in 0..120 {
        if tick == 30 {
            original.key(KeyCode::ArrowRight, false)?;
            resumed.key(KeyCode::ArrowRight, false)?;
        }
        original.advance(1. / 60.)?;
        resumed.advance(1. / 60.)?;
        let current = original.snapshot()?;
        peak = peak.max(object(&current, "player").translation[1]);
        assert_eq!(current, resumed.snapshot()?);
        assert_eq!(original.input_checkpoint(), resumed.input_checkpoint());
    }
    assert!(peak > start + 0.03, "quick jump was lost");
    original.stop()?;
    resumed.stop()
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one headless route covers caret editing, IME, budget rejection and Escape"
)]
fn headless_text_input_routes_native_caret_editing_and_ime()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = crate::project::create(&temp.0.join("ui-input"), "Headless Text")?;
    let scene = serde_json::json!({
        "version": 1,
        "objects": [{
            "id": "field",
            "parent": null,
            "name": "Field",
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.ui-element.v1": {
                    "origin": [0.1, 0.1],
                    "size": [0.5, 0.1],
                    "color": [0.0, 0.0, 0.0, 1.0],
                    "layer": 1,
                    "enabled": true,
                    "text": {
                        "font": "interface",
                        "content": "PLAYER",
                        "size": 24.0,
                        "color": [1.0, 1.0, 1.0, 1.0]
                    }
                },
                "game.ui-text-input.v1": { "text": "AB", "max_bytes": 64 }
            }
        }]
    });
    std::fs::write(
        path.parent().unwrap().join("main.scene.json"),
        serde_json::to_vec(&scene)?,
    )?;
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let inspect = |game: &HeadlessGame| -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let layout = crate::ui_probe::Layout::application(&game.app, [1280.0, 720.0])?;
        let query = crate::ui_probe::Query {
            node_id: Some("field".into()),
            ..Default::default()
        };
        layout.inspect(&query, &game.app.authoring.authoring_project, None)
    };
    let before = inspect(&game)?;
    let node = &before["nodes"][0];
    assert_eq!(node["role"], "text_input");
    assert_eq!(node["text"]["content"], "AB");
    assert_eq!(node["focused"], false);
    let point = node["clickPoint"].as_array().ok_or("missing clickPoint")?;
    let point = [
        point[0].as_f64().ok_or("x")? as f32,
        point[1].as_f64().ok_or("y")? as f32,
    ];
    game.pointer(point, [1280.0, 720.0], true)?;
    game.pointer(point, [1280.0, 720.0], false)?;
    let focused = inspect(&game)?;
    assert_eq!(focused["nodes"][0]["focused"], true);
    assert_eq!(focused["nodes"][0]["textCursorByte"], 2);
    assert_eq!(focused["focusedId"], "field");
    // Plain key() now follows native text-first routing for a focused field.
    game.key(KeyCode::ArrowLeft, true)?;
    game.key(KeyCode::ArrowLeft, false)?;
    assert_eq!(inspect(&game)?["nodes"][0]["textCursorByte"], 1);
    game.key(KeyCode::Home, true)?;
    game.key(KeyCode::Home, false)?;
    assert_eq!(inspect(&game)?["nodes"][0]["textCursorByte"], 0);
    game.key(KeyCode::End, true)?;
    game.key(KeyCode::End, false)?;
    assert_eq!(inspect(&game)?["nodes"][0]["textCursorByte"], 2);
    // A key with native event text inserts at the caret.
    game.text_key(KeyCode::KeyA, true, Some("x"))?;
    game.text_key(KeyCode::KeyA, false, Some("x"))?;
    let typed = inspect(&game)?;
    assert_eq!(typed["nodes"][0]["text"]["content"], "ABx");
    assert_eq!(typed["nodes"][0]["textCursorByte"], 3);
    // Keyless text uses the same IME insertion path as native composition.
    assert!(game.ime("!")?);
    assert_eq!(inspect(&game)?["nodes"][0]["text"]["content"], "ABx!");
    game.key(KeyCode::Backspace, true)?;
    game.key(KeyCode::Backspace, false)?;
    let trimmed = inspect(&game)?;
    assert_eq!(trimmed["nodes"][0]["text"]["content"], "ABx");
    assert_eq!(trimmed["nodes"][0]["textCursorByte"], 3);
    game.key(KeyCode::Home, true)?;
    game.key(KeyCode::Home, false)?;
    game.key(KeyCode::Delete, true)?;
    game.key(KeyCode::Delete, false)?;
    let deleted = inspect(&game)?;
    assert_eq!(deleted["nodes"][0]["text"]["content"], "Bx");
    assert_eq!(deleted["nodes"][0]["textCursorByte"], 0);
    // Over-budget text is rejected explicitly and leaves the field untouched.
    let oversized = "z".repeat(64);
    let error = game.ime(&oversized).unwrap_err().to_string();
    assert!(error.contains("budget"), "{error}");
    assert_eq!(inspect(&game)?["nodes"][0]["text"]["content"], "Bx");
    let error = game
        .text_key(KeyCode::KeyA, true, Some(&oversized))
        .unwrap_err()
        .to_string();
    assert!(error.contains("budget"), "{error}");
    assert_eq!(inspect(&game)?["nodes"][0]["text"]["content"], "Bx");
    game.text_key(KeyCode::KeyA, false, Some(&oversized))?;
    assert_eq!(inspect(&game)?["nodes"][0]["text"]["content"], "Bx");
    game.key(KeyCode::Escape, true)?;
    game.key(KeyCode::Escape, false)?;
    assert!(!game.ime("q")?, "Escape must stop editing text");
    game.stop()
}

fn text_field_project(
    temp: &Temp,
    name: &str,
    text: &str,
    size: f32,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = crate::project::create(&temp.0.join(name), name)?;
    let scene = serde_json::json!({
        "version": 1,
        "objects": [{
            "id": "field",
            "parent": null,
            "name": "Field",
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.ui-element.v1": {
                    "origin": [0.1, 0.1],
                    "size": [0.5, 0.1],
                    "color": [0.0, 0.0, 0.0, 1.0],
                    "layer": 1,
                    "enabled": true,
                    "text": {
                        "font": "interface",
                        "content": "PLAYER",
                        "size": size,
                        "color": [1.0, 1.0, 1.0, 1.0]
                    }
                },
                "game.ui-text-input.v1": { "text": text, "max_bytes": 64 },
                "game.ui-text-alignment.v1": { "align": "start", "vertical": "center" },
                "game.ui-accessibility.v1": {
                    "role": "text_input",
                    "label": "Field",
                    "description": "",
                    "hidden": false
                }
            }
        }]
    });
    std::fs::write(
        path.parent().unwrap().join("main.scene.json"),
        serde_json::to_vec(&scene)?,
    )?;
    Ok(path)
}

fn inspect_text_field(
    game: &HeadlessGame,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let layout = crate::ui_probe::Layout::application(&game.app, [1280.0, 720.0])?;
    let query = crate::ui_probe::Query {
        node_id: Some("field".into()),
        measure_text: Some(false),
        ..Default::default()
    };
    layout.inspect(&query, &game.app.authoring.authoring_project, None)
}

fn text_field_state(
    game: &HeadlessGame,
) -> Result<(String, usize, Option<Vec<usize>>), Box<dyn std::error::Error>> {
    let report = inspect_text_field(game)?;
    let node = &report["nodes"][0];
    let text = node["text"]["content"].as_str().unwrap_or("").to_owned();
    let cursor = node["textCursorByte"].as_u64().unwrap_or(0) as usize;
    let selection = node["selectionBytes"].as_array().map(|values| {
        values
            .iter()
            .filter_map(|value| value.as_u64().map(|v| v as usize))
            .collect()
    });
    Ok((text, cursor, selection))
}

#[test]
fn headless_text_modifiers_select_copy_cut_paste() -> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = text_field_project(&temp, "text-modifiers", "hello world", 24.0)?;
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let initial = inspect_text_field(&game)?;
    let point = initial["nodes"][0]["clickPoint"]
        .as_array()
        .ok_or("missing clickPoint")?;
    let point = [
        point[0].as_f64().ok_or("x")? as f32,
        point[1].as_f64().ok_or("y")? as f32,
    ];
    game.pointer(point, [1280.0, 720.0], true)?;
    game.pointer(point, [1280.0, 720.0], false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, None)
    );

    // Shift+Arrow/Home extend and then select a range.
    game.set_modifiers(true, false);
    game.key(KeyCode::ArrowLeft, true)?;
    game.key(KeyCode::ArrowLeft, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 10, Some(vec![10, 11]))
    );
    game.key(KeyCode::Home, true)?;
    game.key(KeyCode::Home, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 0, Some(vec![0, 11]))
    );

    // Ctrl+A/C/X/V use the internal headless clipboard.
    game.set_modifiers(false, true);
    game.key(KeyCode::KeyA, true)?;
    game.key(KeyCode::KeyA, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, Some(vec![0, 11]))
    );
    game.key(KeyCode::KeyC, true)?;
    game.key(KeyCode::KeyC, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, Some(vec![0, 11]))
    );
    // Paste without a cut in between proves Ctrl+C updated the internal
    // headless clipboard; IME replacement then restores the original text.
    game.key(KeyCode::End, true)?;
    game.key(KeyCode::End, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, None)
    );
    game.key(KeyCode::KeyV, true)?;
    game.key(KeyCode::KeyV, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello worldhello world".to_owned(), 22, None)
    );
    // IME replacement of the select-all selection restores the text.
    game.key(KeyCode::KeyA, true)?;
    game.key(KeyCode::KeyA, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello worldhello world".to_owned(), 22, Some(vec![0, 22]))
    );
    game.ime("hello world")?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, None)
    );
    game.key(KeyCode::KeyA, true)?;
    game.key(KeyCode::KeyA, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, Some(vec![0, 11]))
    );
    game.key(KeyCode::KeyX, true)?;
    game.key(KeyCode::KeyX, false)?;
    assert_eq!(text_field_state(&game)?, (String::new(), 0, None));
    game.key(KeyCode::KeyV, true)?;
    game.key(KeyCode::KeyV, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, None)
    );

    // Focus loss clears modifiers: Home must not extend a selection afterwards.
    game.set_modifiers(true, false);
    game.set_focused(false);
    game.set_focused(true);
    game.pointer(point, [1280.0, 720.0], true)?;
    game.pointer(point, [1280.0, 720.0], false)?;
    game.key(KeyCode::Home, true)?;
    game.key(KeyCode::Home, false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 0, None)
    );
    game.stop()
}

#[test]
fn headless_text_modifiers_word_movement_and_deletion() -> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = text_field_project(&temp, "text-word-movement", "hello world", 24.0)?;
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let initial = inspect_text_field(&game)?;
    let point = initial["nodes"][0]["clickPoint"]
        .as_array()
        .ok_or("missing clickPoint")?;
    let point = [
        point[0].as_f64().ok_or("x")? as f32,
        point[1].as_f64().ok_or("y")? as f32,
    ];
    game.pointer(point, [1280.0, 720.0], true)?;
    game.pointer(point, [1280.0, 720.0], false)?;
    assert_eq!(
        text_field_state(&game)?,
        ("hello world".to_owned(), 11, None)
    );
    game.set_modifiers(false, true);
    for (key, expected) in [
        (KeyCode::ArrowLeft, 6),
        (KeyCode::ArrowLeft, 0),
        (KeyCode::ArrowRight, 5),
        (KeyCode::ArrowRight, 11),
    ] {
        game.key(key, true)?;
        game.key(key, false)?;
        assert_eq!(
            text_field_state(&game)?,
            ("hello world".to_owned(), expected, None)
        );
    }
    game.key(KeyCode::Backspace, true)?;
    game.key(KeyCode::Backspace, false)?;
    assert_eq!(text_field_state(&game)?, ("hello ".to_owned(), 6, None));
    game.key(KeyCode::Home, true)?;
    game.key(KeyCode::Home, false)?;
    game.key(KeyCode::Delete, true)?;
    game.key(KeyCode::Delete, false)?;
    assert_eq!(text_field_state(&game)?, (" ".to_owned(), 0, None));
    game.stop()
}

#[test]
fn headless_click_to_caret_uses_rendered_glyph_boundaries() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = Temp::new();
    let path = text_field_project(&temp, "click-caret", "ABCD", 24.0)?;
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let inspect = |game: &HeadlessGame,
                   measure: bool|
     -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let layout = crate::ui_probe::Layout::application(&game.app, [1280.0, 720.0])?;
        let query = crate::ui_probe::Query {
            node_id: Some("field".into()),
            measure_text: Some(measure),
            ..Default::default()
        };
        layout.inspect(&query, &game.app.authoring.authoring_project, None)
    };
    let report = inspect(&game, true)?;
    let node = &report["nodes"][0];
    let rect = node["rect"].as_array().ok_or("missing rect")?;
    let advance = node["textMetrics"]["advance"][0]
        .as_f64()
        .ok_or("missing text advance")? as f32;
    assert!(advance > 0.0, "expected shaped text advance");
    let point = [
        rect[0].as_f64().ok_or("x")? as f32 + advance * 0.5,
        rect[1].as_f64().ok_or("y")? as f32 + rect[3].as_f64().ok_or("height")? as f32 * 0.5,
    ];
    game.pointer(point, [1280.0, 720.0], true)?;
    game.pointer(point, [1280.0, 720.0], false)?;
    let report = inspect(&game, false)?;
    let node = &report["nodes"][0];
    assert_eq!(
        node["textCursorByte"], 2,
        "point={point:?} advance={advance} node={node}"
    );
    assert!(node["selectionBytes"].is_null(), "selection node={node}");
    assert_eq!(node["focused"], true, "focused node={node}");
    game.text_key(KeyCode::KeyX, true, Some("x"))?;
    game.text_key(KeyCode::KeyX, false, Some("x"))?;
    let report = inspect(&game, false)?;
    assert_eq!(report["nodes"][0]["text"]["content"], "ABxCD");
    assert_eq!(report["nodes"][0]["textCursorByte"], 3);
    game.stop()
}

#[test]
fn headless_game_key_release_under_text_focus_does_not_stick()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = temp.project();
    let scene_path = path.parent().unwrap().join("main.scene.json");
    let mut scene: serde_json::Value = serde_json::from_slice(&std::fs::read(&scene_path)?)?;
    let dismiss = scene["objects"]
        .as_array_mut()
        .ok_or("objects")?
        .iter_mut()
        .find(|object| object["id"] == "dismiss")
        .ok_or("dismiss")?;
    dismiss["components"]["game.ui-element.v1"]
        .as_object_mut()
        .ok_or("ui element")?
        .remove("action");
    dismiss["components"]["game.ui-text-input.v1"] =
        serde_json::json!({ "text": "ab", "max_bytes": 8 });
    std::fs::write(&scene_path, serde_json::to_vec(&scene)?)?;
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let inspect = |game: &HeadlessGame| -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let layout = crate::ui_probe::Layout::application(&game.app, [1280.0, 720.0])?;
        let query = crate::ui_probe::Query {
            node_id: Some("dismiss".into()),
            measure_text: Some(false),
            ..Default::default()
        };
        layout.inspect(&query, &game.app.authoring.authoring_project, None)
    };
    let initial = inspect(&game)?;
    let point = initial["nodes"][0]["clickPoint"]
        .as_array()
        .ok_or("missing clickPoint")?;
    let point = [
        point[0].as_f64().ok_or("x")? as f32,
        point[1].as_f64().ok_or("y")? as f32,
    ];
    game.pointer(point, [1280.0, 720.0], true)?;
    game.pointer(point, [1280.0, 720.0], false)?;
    let focused = inspect(&game)?;
    assert_eq!(focused["nodes"][0]["focused"], true);
    assert_eq!(focused["focusedId"], "dismiss");
    // Text-editing keys still edit the field and never move the character.
    let start = object(&game.snapshot()?, "player").translation;
    game.key(KeyCode::ArrowLeft, true)?;
    game.key(KeyCode::ArrowLeft, false)?;
    game.key(KeyCode::Backspace, true)?;
    game.key(KeyCode::Backspace, false)?;
    assert_eq!(inspect(&game)?["nodes"][0]["textCursorByte"], 0);
    for _ in 0..10 {
        game.advance(1.0 / 60.0)?;
    }
    let after_edit = object(&game.snapshot()?, "player").translation;
    assert!(
        (after_edit[0] - start[0]).abs() < 1e-6 && (after_edit[2] - start[2]).abs() < 1e-6,
        "text editing leaked into character movement"
    );
    // A key that falls through to gameplay while text is focused must still
    // receive its release so movement stops instead of sticking.
    game.text_key(KeyCode::KeyW, true, None)?;
    for _ in 0..20 {
        game.advance(1.0 / 60.0)?;
    }
    let moving = object(&game.snapshot()?, "player").translation;
    let travelled =
        ((moving[0] - after_edit[0]).powi(2) + (moving[2] - after_edit[2]).powi(2)).sqrt();
    assert!(
        travelled > 0.1,
        "KeyW press under text focus did not move the player: {travelled}"
    );
    game.text_key(KeyCode::KeyW, false, None)?;
    for _ in 0..20 {
        game.advance(1.0 / 60.0)?;
    }
    let stopped = object(&game.snapshot()?, "player").translation;
    let coast = ((stopped[0] - moving[0]).powi(2) + (stopped[2] - moving[2]).powi(2)).sqrt();
    assert!(
        coast < 0.02,
        "KeyW release was swallowed under text focus; player coasted {coast}"
    );
    assert_eq!(inspect(&game)?["nodes"][0]["focused"], true);
    game.stop()
}

#[test]
fn headless_page_keys_scroll_focused_ui_container() -> Result<(), Box<dyn std::error::Error>> {
    let temp = Temp::new();
    let path = crate::project::create(&temp.0.join("page-scroll"), "Page Scroll")?;
    let scene = serde_json::json!({
        "version": 1,
        "objects": [
            {
                "id": "scroll",
                "parent": null,
                "name": "Scroll",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.ui-element.v1": {
                        "origin": [0.0, 0.0],
                        "size": [0.5, 0.5],
                        "color": [0.1, 0.1, 0.1, 1.0],
                        "layer": 0,
                        "enabled": true
                    },
                    "game.ui-scroll.v1": { "offset": [0.0, 0.0], "zoom": 1.0 }
                }
            },
            {
                "id": "item",
                "parent": "scroll",
                "name": "Item",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.ui-element.v1": {
                        "origin": [0.0, 0.0],
                        "size": [2.0, 2.0],
                        "color": [1.0, 1.0, 1.0, 1.0],
                        "layer": 0,
                        "enabled": true
                    },
                    "game.ui-text-input.v1": { "text": "ab", "max_bytes": 16 }
                }
            }
        ]
    });
    std::fs::write(
        path.parent().unwrap().join("main.scene.json"),
        serde_json::to_vec(&scene)?,
    )?;
    let mut game = HeadlessGame::open_project(&path, host()?)?;
    let offset = |game: &HeadlessGame| -> Result<f64, Box<dyn std::error::Error>> {
        let snapshot = game.snapshot()?;
        let scroll = snapshot
            .objects
            .iter()
            .find(|object| object.id.0 == "scroll")
            .ok_or("missing scroll object")?;
        let value = scroll
            .components
            .get("game.ui-scroll.v1")
            .ok_or("missing scroll component")?;
        value["offset"][1].as_f64().ok_or("missing offset".into())
    };
    assert_eq!(offset(&game)?, 0.0);
    // Focus the oversized text field inside the scroll container.
    game.pointer([50.0, 50.0], [1280.0, 720.0], true)?;
    game.pointer([50.0, 50.0], [1280.0, 720.0], false)?;
    game.text_key(KeyCode::PageDown, true, None)?;
    game.text_key(KeyCode::PageDown, false, None)?;
    let first = offset(&game)?;
    assert!(first > 0.0, "PageDown did not scroll focused container");
    // A release does not scroll again.
    assert_eq!(offset(&game)?, first);
    game.text_key(KeyCode::PageDown, true, None)?;
    game.text_key(KeyCode::PageDown, false, None)?;
    let second = offset(&game)?;
    assert!(second >= first, "second PageDown moved backwards");
    game.text_key(KeyCode::PageUp, true, None)?;
    game.text_key(KeyCode::PageUp, false, None)?;
    game.text_key(KeyCode::PageUp, true, None)?;
    game.text_key(KeyCode::PageUp, false, None)?;
    assert_eq!(offset(&game)?, 0.0, "PageUp did not restore the top");
    // Escape clears text focus but not the focused owner; page keys still scroll
    // the focused container. Without any focused owner they are ignored.
    game.text_key(KeyCode::Escape, true, None)?;
    game.text_key(KeyCode::Escape, false, None)?;
    game.text_key(KeyCode::PageDown, true, None)?;
    game.text_key(KeyCode::PageDown, false, None)?;
    assert!(offset(&game)? > 0.0, "focused container stopped scrolling");
    game.stop()?;
    let mut idle = HeadlessGame::open_project(&path, host()?)?;
    idle.text_key(KeyCode::PageDown, true, None)?;
    idle.text_key(KeyCode::PageDown, false, None)?;
    assert_eq!(offset(&idle)?, 0.0, "PageDown scrolled without focus");
    idle.stop()
}
