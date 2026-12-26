//! End-to-end content path: edit -> save -> reopen -> pack -> play from the archive alone.

use std::fs;
use std::path::{Path, PathBuf};
use v2_assets::{AudioClip, encode_wav_pcm16};
use v2_editor::{EditorState, McpServer};
use v2_math::IVec3;
use v2_physics::{Joint, JointKind, RigidBody};
use v2_runtime::{
    EngineContext, EngineRuntime, GameSource, InputKey, SceneDocument, capture_frame, load_game,
};
use v2_sandbox_game::SandboxGame;
use v2_world::BlockId;

const ROCK: &str = "meshes/rock.obj";
const HUM: &str = "sounds/hum.wav";
const TETRAHEDRON: &str = "\
    v -0.5 -0.5 0.5\nv 0.5 -0.5 0.5\nv 0 -0.5 -0.5\nv 0 0.9 0\n\
    f 1 2 4\nf 2 3 4\nf 3 1 4\nf 1 3 2\n";

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_assets(project: &Path) {
    let assets = project.join("assets");
    fs::create_dir_all(assets.join("meshes")).unwrap();
    fs::create_dir_all(assets.join("sounds")).unwrap();
    fs::write(assets.join(ROCK), TETRAHEDRON).unwrap();
    let hum = AudioClip {
        sample_rate: 8_000,
        channels: 1,
        samples: (0..800).map(|i| (i as f32 * 0.3).sin() * 0.4).collect(),
    };
    fs::write(assets.join(HUM), encode_wav_pcm16(&hum)).unwrap();
}

fn open_editor(project: &Path) -> EditorState {
    let ctx = EngineContext::new_headless().unwrap();
    EditorState::open(ctx, &mut SandboxGame, project).unwrap()
}

/// Drives the editor through its public tool interface, like a real client.
fn call(state: &mut EditorState, tool: &str, args: &str) -> String {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    McpServer
        .handle_line(state, &mut SandboxGame, &line)
        .unwrap()
}

fn call_ok(state: &mut EditorState, tool: &str, args: &str) {
    let reply = call(state, tool, args);
    assert!(!reply.contains(r#""error""#), "{tool} failed: {reply}");
}

fn patch(state: &mut EditorState, entity: &str, component: &str, field: &str, value: &str) {
    let world = &state.edit_runtime.world;
    let index = world
        .iter::<v2_ecs::Name>()
        .find(|(_, n)| n.value == entity)
        .map(|(e, _)| e.index)
        .unwrap();
    let args = format!(
        r#"{{"entity":{index},"component":"{component}","field":"{field}","value":"{value}"}}"#
    );
    call_ok(state, "entity.patch", &args);
}

/// World state, terrain and pixels after identical input.
fn play(ctx: &mut EngineContext, runtime: &mut EngineRuntime) -> (String, Vec<u8>) {
    let mut game = SandboxGame;
    runtime.input.on_key(InputKey::W, true);
    for _ in 0..45 {
        runtime.step(ctx, &mut game, runtime.clock.fixed_dt);
        runtime.input.end_frame();
    }
    let (pixels, _) = capture_frame(ctx, runtime, None, 480, 270).unwrap();
    assert_eq!(ctx.asset_error(), None);
    assert!(ctx.meshes.contains(ROCK));
    assert!(runtime.audio.mixer.lock().unwrap().has_clip(HUM));
    let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &ctx.types);
    (scene.to_json().unwrap(), pixels)
}

#[test]
fn edited_project_plays_identically_from_its_pak() {
    let tmp = TempDir::new("pipeline");
    let project = tmp.0.join("project");
    write_assets(&project);

    // Author changes of every kind and save them to the project.
    let tower = IVec3::new(2, 7, 3);
    let far_block = IVec3::new(-70, 40, 90);
    let removed = IVec3::new(0, 5, 0);
    {
        let mut editor = open_editor(&project);
        assert_ne!(editor.edit_runtime.voxels.get_block(removed), BlockId::AIR);
        patch(
            &mut editor,
            "CeramicCube",
            "core.mesh_renderer",
            "mesh",
            ROCK,
        );
        patch(&mut editor, "CrystalBeacon", "audio.source", "clip", HUM);
        call_ok(
            &mut editor,
            "entity.spawn",
            r#"{"components":{"core.name":{"value":"AuthoredOnly"}}}"#,
        );
        // Hang the gold sphere on a spring through the tool interface.
        let index = |name: &str| {
            let names = editor.edit_runtime.world.iter::<v2_ecs::Name>();
            let mut named = names.filter(|(_, n)| n.value == name);
            named.next().unwrap().0.index
        };
        let (ball, cube) = (index("GoldSphere"), index("CeramicCube"));
        let args = format!(
            r#"{{"entity":{ball},"target":{cube},"kind":"Spring","x":-2.8,"y":9,"z":-2.5}}"#
        );
        call_ok(&mut editor, "entity.join", &args);
        let args = format!(r#"{{"entity":{ball},"component":"physics.rigid_body"}}"#);
        call_ok(&mut editor, "component.remove", &args);
        let args =
            format!(r#"{{"entity":{ball},"component":"physics.rigid_body","value":{{"mass":3}}}}"#);
        call_ok(&mut editor, "component.add", &args);
        for (p, block) in [(tower, 6), (far_block, 5), (removed, 0)] {
            let args = format!(r#"{{"x":{},"y":{},"z":{},"block":{block}}}"#, p.x, p.y, p.z);
            call_ok(&mut editor, "voxel.set", &args);
        }
        call_ok(&mut editor, "scene.save", "{}");
    }

    // A fresh editor process sees them, plays them and packs the game.
    let mut editor = open_editor(&project);
    let voxels = &editor.edit_runtime.voxels;
    assert_eq!(voxels.get_block(tower), BlockId::GLOW_AMBER);
    assert_eq!(voxels.get_block(far_block), BlockId::BRICK);
    assert_eq!(voxels.get_block(removed), BlockId::AIR);
    let world = &editor.edit_runtime.world;
    let spring = world
        .iter::<Joint>()
        .find(|(_, j)| j.kind == JointKind::Spring);
    let (ball, spring) = spring.unwrap();
    let target = world.get::<v2_ecs::Name>(spring.target).unwrap();
    assert_eq!(target.value, "CeramicCube", "references survive saving");
    assert_eq!(world.get::<RigidBody>(ball).unwrap().mass, 3.0);
    call_ok(&mut editor, "project.pack", "{}");
    editor.enter_play(&mut SandboxGame).unwrap();
    let mut in_editor = editor.play_runtime.take().unwrap();
    let expected = play(&mut editor.ctx, &mut in_editor);
    assert!(expected.0.contains("AuthoredOnly"));

    // The archive must be enough on its own.
    let pak = tmp.0.join("shipped.pak");
    fs::rename(editor.pak_path(), &pak).unwrap();
    drop(editor);
    fs::remove_dir_all(&project).unwrap();

    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(pak.clone());
    let mut shipped = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let actual = play(&mut ctx, &mut shipped);
    assert_eq!(expected.0, actual.0, "world state differs");
    assert!(expected.1 == actual.1, "rendered frame differs");

    // One damaged asset byte is an error at startup, not a silent start of the built-in world.
    let mut bytes = fs::read(&pak).unwrap();
    let mesh = bytes
        .windows(TETRAHEDRON.len())
        .position(|w| w == TETRAHEDRON.as_bytes())
        .unwrap();
    bytes[mesh] ^= 0xFF;
    fs::write(&pak, bytes).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let error = load_game(&mut ctx, &mut SandboxGame, &source).unwrap_err();
    assert!(error.contains("CRC"), "{error}");
}

#[test]
fn missing_asset_blocks_packing_until_the_file_appears() {
    let tmp = TempDir::new("missing_asset");
    let mut editor = open_editor(&tmp.0);
    patch(
        &mut editor,
        "CeramicCube",
        "core.mesh_renderer",
        "mesh",
        ROCK,
    );

    let reply = call(&mut editor, "project.pack", "{}");
    assert!(
        reply.contains(ROCK) && reply.contains("CeramicCube"),
        "{reply}"
    );
    assert!(!editor.pak_path().exists());

    let render = |editor: &mut EditorState| {
        capture_frame(&mut editor.ctx, &mut editor.edit_runtime, None, 64, 64).unwrap();
    };
    render(&mut editor);
    assert!(editor.ctx.asset_error().unwrap().contains(ROCK));

    write_assets(&tmp.0);
    editor.ctx.poll_assets();
    render(&mut editor);
    assert_eq!(editor.ctx.asset_error(), None);
    assert!(editor.ctx.meshes.contains(ROCK));
    call_ok(&mut editor, "project.pack", "{}");
}

#[test]
fn unreadable_scene_stops_the_editor_from_opening() {
    let tmp = TempDir::new("bad_scene");
    fs::write(tmp.0.join("scene.v2.json"), "{ truncated").unwrap();
    let ctx = EngineContext::new_headless().unwrap();
    assert!(EditorState::open(ctx, &mut SandboxGame, &tmp.0).is_err());
}

#[test]
fn tools_never_touch_an_object_that_was_not_named() {
    let tmp = TempDir::new("tools");
    let mut editor = open_editor(&tmp.0);
    let scene = |e: &EditorState| {
        let edit = &e.edit_runtime;
        let scene = SceneDocument::capture(&edit.world, &edit.voxels, &e.ctx.types);
        scene.to_json().unwrap()
    };
    let refused = |editor: &mut EditorState, tool: &str, args: &str, why: &str| {
        let before = scene(editor);
        let reply = call(editor, tool, args);
        assert!(reply.contains(why), "{tool} {args}: {reply}");
        assert_eq!(scene(editor), before, "{tool} {args}");
    };

    // Reuse a slot, so that the live object there has a later generation.
    let last = editor.edit_runtime.world.entities().pop().unwrap();
    let despawn = format!(r#"{{"entity":{}}}"#, last.index);
    call_ok(&mut editor, "entity.despawn", &despawn);
    call_ok(&mut editor, "entity.spawn", "{}");
    let world = &editor.edit_runtime.world;
    let reused = *world
        .entities()
        .iter()
        .max_by_key(|e| e.generation)
        .unwrap();
    assert_ne!(reused.generation, 1);
    let lantern = world.iter::<Joint>().last().unwrap().0;
    let target = |value: &str| {
        let e = lantern.index;
        format!(r#"{{"entity":{e},"component":"physics.joint","field":"target","value":{value}}}"#)
    };
    let good = target(&format!(r#"{{"entity":{}}}"#, reused.index));
    call_ok(&mut editor, "entity.patch", &good);
    let joint = editor.edit_runtime.world.get::<Joint>(lantern).unwrap();
    assert_eq!(joint.target, reused);
    let field = "refers to an object";
    refused(&mut editor, "entity.patch", &target("19"), field);
    for index in ["999", "-1", "0.5"] {
        let missing = target(&format!(r#"{{"entity":{index}}}"#));
        refused(&mut editor, "entity.patch", &missing, "not found");
        let args = format!(r#"{{"entity":{index},"component":"core.name"}}"#);
        refused(&mut editor, "component.remove", &args, "not found");
    }
    let whole = r#"{"entity":1,"component":"physics.joint","value":{"target":2}}"#;
    refused(&mut editor, "component.add", whole, field);
    let typo = r#"{"entity":1,"component":"physics.joint","value":{"traget":null}}"#;
    refused(&mut editor, "component.add", typo, "no field `traget`");
    let enum_type = r#"{"entity":1,"component":"audio.bus","value":"Music"}"#;
    refused(&mut editor, "component.add", enum_type, "field type");
    let absent = r#"{"entity":1,"component":"physics.joint"}"#;
    refused(
        &mut editor,
        "component.remove",
        absent,
        "has no `physics.joint`",
    );

    // The object goes and another one takes its slot: the joint must not seem to hold it.
    let gone = format!(r#"{{"entity":{}}}"#, reused.index);
    call_ok(&mut editor, "entity.despawn", &gone);
    call_ok(&mut editor, "entity.spawn", "{}");
    let of_lantern = format!(r#"{{"entity":{}}}"#, lantern.index);
    let seen = call(&mut editor, "entity.inspect", &of_lantern);
    assert!(seen.contains(r#"\"target\":null"#), "{seen}");

    let e = lantern.index;
    let to_world =
        format!(r#"{{"entity":{e},"target":null,"kind":"Point","x":0,"y":9,"z":0,"axis":null}}"#);
    call_ok(&mut editor, "entity.join", &to_world);
    let joint = editor.edit_runtime.world.get::<Joint>(lantern).unwrap();
    assert!(joint.to_world);

    call_ok(&mut editor, "entity.patch", &target("null"));
    let joint = editor.edit_runtime.world.get::<Joint>(lantern).unwrap();
    assert!(!joint.target.is_valid());

    call_ok(&mut editor, "editor.play", "{}");
    let args = r#"{"entity":1,"component":"core.name"}"#;
    refused(&mut editor, "component.remove", args, "editor.stop");
    call_ok(&mut editor, "editor.stop", "{}");
    call_ok(&mut editor, "component.remove", args);
}
