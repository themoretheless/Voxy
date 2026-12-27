//! Saves and tapes of the sandbox: in the packed game, with the tools and with the pointer.

use std::fs;
use std::path::{Path, PathBuf};
use v2_ecs::{Entity, JsonValue, Name, World, parse_json, to_json_string};
use v2_editor::{EditorMode, EditorState, KeyCode, McpServer};
use v2_math::Vec2;
use v2_physics::Trigger;
use v2_runtime::{
    EngineContext, GameSource, MouseBtn, Observation, PlayOptions, SceneDocument, SlotStore, Tape,
    load_game, run_headless,
};
use v2_sandbox_game::SandboxGame;
use v2_world::{BlockId, VoxelWorld};

const WIDTH: u32 = 1280;

struct TempDir(PathBuf);

impl TempDir {
    /// With the project that comes with the sandbox.
    fn new(name: &str) -> Self {
        fn copy(from: &Path, to: &Path) {
            fs::create_dir_all(to).unwrap();
            for entry in fs::read_dir(from).unwrap() {
                let entry = entry.unwrap();
                let to = to.join(entry.file_name());
                match entry.file_type().unwrap().is_dir() {
                    true => copy(&entry.path(), &to),
                    false => drop(fs::copy(entry.path(), to).unwrap()),
                }
            }
        }
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../project"),
            &dir,
        );
        Self(dir)
    }

    fn open(&self) -> EditorState {
        let ctx = EngineContext::new_headless().unwrap();
        EditorState::open(ctx, &mut SandboxGame, &self.0).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The answer of a tool or its error.
fn call(state: &mut EditorState, tool: &str, args: &str) -> Result<JsonValue, String> {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    let reply = McpServer
        .handle_line(state, &mut SandboxGame, &line)
        .unwrap();
    let reply = parse_json(&reply).unwrap();
    if let Some(error) = reply.get("error") {
        return Err(error.get("message").unwrap().as_str().unwrap().into());
    }
    let content = &reply.get("result").unwrap().get("content").unwrap();
    let text = content.as_array().unwrap()[0].get("text").unwrap();
    Ok(parse_json(text.as_str().unwrap()).unwrap())
}

fn one(world: &World, name: &str) -> Entity {
    let mut names = world.iter::<Name>();
    names.find(|(_, n)| n.value == name).unwrap().0
}

fn text(state: &EditorState) -> String {
    let EditorState {
        ctx, edit_runtime, ..
    } = state;
    let scene = SceneDocument::capture(&edit_runtime.world, &edit_runtime.voxels, &ctx.types);
    scene.to_json().unwrap()
}

struct User {
    editor: EditorState,
}

impl User {
    fn frame(&mut self) -> Vec<u8> {
        self.editor.capture(&mut SandboxGame, WIDTH, 720).unwrap()
    }

    fn click(&mut self, x: f32, y: f32) {
        self.editor.pointer_moved(Vec2::new(x, y));
        self.frame();
        for pressed in [true, false] {
            self.editor.pointer_button(MouseBtn::Left, pressed);
            self.frame();
        }
    }
}

/// The tape that comes with the sandbox: over the stool, three blocks, and to the crystal.
#[test]
fn the_sandbox_tour_ends_where_it_did() {
    let tmp = TempDir::new("tour");
    let tape = Path::new(env!("CARGO_MANIFEST_DIR")).join("../replays/tour.replay.json");
    let mut state = tmp.open();
    call(&mut state, "project.pack", "{}").unwrap();
    let pak = tmp.0.join("shipped.pak");
    fs::rename(state.pak_path(), &pak).unwrap();

    let play = || {
        let options = PlayOptions {
            replay: Some(tape.clone()),
            slot_dir: Some(tmp.0.join("slots")),
            save_slot: Some("end".into()),
            ..PlayOptions::default()
        };
        let source = GameSource::Pak(pak.clone());
        run_headless(&mut SandboxGame, &source, &options)
            .unwrap()
            .seen
    };
    let seen = play();
    let at = |o: &Observation, name: &str| {
        let watched = o.watched.iter().find(|w| w.0 == name).unwrap();
        watched.1.unwrap().pose.unwrap()
    };
    // It flies over the stool, which stays where it is.
    let over = seen.iter().find(|o| o.step == 155).unwrap();
    let (player, stool) = (at(over, "Player").0, at(over, "Stool").0);
    assert!((player.z - stool.z).abs() < 0.2 && player.y > stool.y + 1.5);
    let end = seen.last().unwrap();
    assert!((at(end, "Stool").0 - stool).length() < 0.01);
    assert_eq!((end.step, end.tick, &*end.scene), (240, 240, "main"));

    // What it has built is in the save of the end, and the crystal feels the player.
    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(pak.clone());
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let before = runtime.voxels.clone();
    ctx.slots = Some(SlotStore::new(tmp.0.join("slots")));
    runtime.load_slot(&mut ctx, "end").unwrap();
    assert_eq!(runtime.scene_crc(&ctx).unwrap(), end.crc);
    let count = |voxels: &VoxelWorld, block: BlockId| {
        let chunks = voxels.chunk_positions().filter_map(|p| voxels.chunk(p));
        let runs = chunks.flat_map(|c| c.runs());
        runs.filter(|r| r.0 == block).map(|r| r.1).sum::<u32>()
    };
    for block in [BlockId::GRASS, BlockId::STONE, BlockId::BRICK] {
        assert_eq!(count(&runtime.voxels, block), count(&before, block) + 1);
    }
    let zone = one(&runtime.world, "BeaconZone");
    let inside = &runtime.world.get::<Trigger>(zone).unwrap().inside;
    assert!(inside.contains(&one(&runtime.world, "Player")));

    // Again the same, in the editor too and when it goes on from a save on the way.
    assert_eq!(play(), seen);
    let args = format!(
        r#"{{"path":{:?},"samples":[155]}}"#,
        tape.display().to_string()
    );
    let reply = call(&mut state, "game.replay", &args).unwrap();
    let wanted = Observation::report(&[over.clone(), end.clone()]);
    assert_eq!(to_json_string(&reply), to_json_string(&wanted));
    // A save of the editor is not one of the packed game.
    call(&mut state, "game.save", r#"{"slot":"mine"}"#).unwrap();
    ctx.slots = Some(SlotStore::new(tmp.0.join("saves")));
    let e = runtime.load_slot(&mut ctx, "mine").unwrap_err();
    assert!(e.contains("another version"), "{e}");
    // Neither of the game that builds its world in code.
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &GameSource::Code).unwrap();
    ctx.slots = Some(SlotStore::new(tmp.0.join("saves")));
    assert!(runtime.load_slot(&mut ctx, "mine").is_err());

    // Nor is a save of this game one of the next version, in which one file has changed.
    let cellar = tmp.0.join("assets/scenes/cellar.scene.json");
    let text = fs::read_to_string(&cellar).unwrap();
    assert!(text.contains("BackButton"));
    fs::write(&cellar, text.replace("BackButton", "WayBack")).unwrap();
    call(&mut state, "editor.stop", "{}").unwrap();
    call(&mut state, "project.pack", "{}").unwrap();
    let source = GameSource::Pak(state.pak_path());
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    ctx.slots = Some(SlotStore::new(tmp.0.join("slots")));
    let e = runtime.load_slot(&mut ctx, "end").unwrap_err();
    assert!(e.contains("another version"), "{e}");
}

/// Saves and tapes with the tools and buttons of the editor.
#[test]
fn a_running_game_is_saved_and_recorded_in_the_editor() {
    let tmp = TempDir::new("saves");
    let mut state = tmp.open();
    let before = text(&state);
    for tool in ["game.save", "game.load"] {
        let e = call(&mut state, tool, r#"{"slot":"one"}"#).unwrap_err();
        assert!(e.contains("editor.play"), "{e}");
    }
    call(&mut state, "editor.play", "{}").unwrap();
    call(&mut state, "editor.step", r#"{"ticks":10}"#).unwrap();
    call(&mut state, "game.save", r#"{"slot":"one"}"#).unwrap();
    let crc = |state: &EditorState| state.active_runtime().scene_crc(&state.ctx).unwrap();
    let saved = crc(&state);
    call(&mut state, "editor.step", r#"{"ticks":10}"#).unwrap();
    let later = crc(&state);
    assert_ne!(later, saved);
    call(&mut state, "game.load", r#"{"slot":"one"}"#).unwrap();
    assert_eq!((crc(&state), state.mode), (saved, EditorMode::Play));
    call(&mut state, "editor.step", r#"{"ticks":10}"#).unwrap();
    assert_eq!(crc(&state), later);
    assert!(call(&mut state, "game.load", r#"{"slot":"two"}"#).is_err());
    assert!(call(&mut state, "game.save", r#"{"slot":"a/b"}"#).is_err());
    assert_eq!(crc(&state), later);
    call(&mut state, "editor.stop", "{}").unwrap();
    assert_eq!(text(&state), before);

    // The button starts the game anew and writes a tape when it is pressed again.
    const RECORD: (f32, f32) = (WIDTH as f32 * 0.5 - 190.0, 20.0);
    let mut user = User { editor: state };
    user.frame();
    let red = |picture: &[u8]| {
        let at = ((12 * WIDTH as usize) + RECORD.0 as usize - 30) * 4;
        picture[at] / 2 > picture[at + 1]
    };
    assert!(!red(&user.frame()));
    user.click(RECORD.0, RECORD.1);
    assert_eq!(user.editor.mode, EditorMode::Play);
    assert!(red(&user.frame()));
    let press = |user: &mut User, key: KeyCode, down: bool| {
        user.editor.key(key, down, None, &mut SandboxGame);
        call(&mut user.editor, "editor.step", r#"{"ticks":15}"#).unwrap();
    };
    press(&mut user, KeyCode::KeyA, true);
    press(&mut user, KeyCode::Space, true);
    press(&mut user, KeyCode::KeyA, false);
    let done = crc(&user.editor);
    user.click(RECORD.0, RECORD.1);
    assert!(!red(&user.frame()) && user.editor.mode == EditorMode::Play);
    let status = &user.editor.last_status;
    assert!(
        status.contains("45 ticks") && status.contains("last.replay.json"),
        "{status}"
    );
    let tape = user.editor.tape_path();
    let tape = Tape::from_json(&fs::read_to_string(tape).unwrap()).unwrap();
    assert!(tape.ticks == 45 && tape.start.is_some());
    let args = format!(r#"{{"tape":{}}}"#, tape.to_json());
    let state = &mut user.editor;
    call(state, "game.replay", &args).unwrap();
    assert_eq!(crc(state), done);
    assert_eq!(state.active_runtime().clock.ticks, 45);

    // The scene has changed since, so the tape does not fit any more.
    call(state, "editor.stop", "{}").unwrap();
    call(state, "entity.spawn", "{}").unwrap();
    let e = call(state, "game.replay", &args).unwrap_err();
    assert!(e.contains("another state"), "{e}");
    let short = r#"{"version":1,"viewport":[960,540],"ticks":2}"#;
    for bad in [
        "{}".to_string(),
        r#"{"path":"nowhere.json"}"#.into(),
        format!(r#"{{"path":"x","tape":{short}}}"#),
        format!(r#"{{"tape":{short},"samples":[3]}}"#),
    ] {
        assert!(call(state, "game.replay", &bad).is_err(), "{bad}");
    }
    assert_eq!(state.mode, EditorMode::Edit);

    // Stop writes the tape too. What the inspector does is not on it.
    let tape = |user: &User| {
        let text = fs::read_to_string(user.editor.tape_path()).unwrap();
        Tape::from_json(&text).unwrap().ticks
    };
    user.click(RECORD.0, RECORD.1);
    press(&mut user, KeyCode::KeyA, true);
    user.editor.stop_play();
    assert_eq!(tape(&user), 15);
    let player = one(&user.editor.edit_runtime.world, "CrystalBeacon");
    user.editor.select(Some(player));
    user.click(RECORD.0, RECORD.1);
    press(&mut user, KeyCode::KeyA, true);
    press(&mut user, KeyCode::KeyA, false);
    user.click(1261.0, 182.0);
    press(&mut user, KeyCode::KeyA, true);
    user.click(RECORD.0, RECORD.1);
    let status = &user.editor.last_status;
    assert!(status.contains("inspector"), "{status}");
    assert_eq!(tape(&user), 30);
}
