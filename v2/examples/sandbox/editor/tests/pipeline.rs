//! End-to-end content path: edit -> save -> reopen -> pack -> play from the archive alone.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};
use v2_assets::{AssetSource, AudioClip, FilesystemSource, encode_wav_pcm16};
use v2_audio::{AudioBus, AudioSource, spawn_sfx};
use v2_ecs::{EditorCommand, Entity, MeshRenderer, TransformComponent, World};
use v2_editor::{EditorState, McpServer};
use v2_math::{DVec3, IVec3, Ray, Vec3};
use v2_physics::{
    CharacterController, CollisionMesh, Joint, JointKind, MeshCollider, RigidBody, SphereCollider,
    Trigger, body_of, pick_entity_or_voxel,
};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputKey, InputState, SceneDocument,
    capture_frame, load_game,
};
use v2_sandbox_game::SandboxGame;
use v2_world::{BlockId, VoxelWorld};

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

fn hum() -> Vec<u8> {
    encode_wav_pcm16(&AudioClip {
        sample_rate: 8_000,
        channels: 1,
        samples: (0..800).map(|i| (i as f32 * 0.3).sin() * 0.4).collect(),
    })
}

fn write_assets(project: &Path) {
    let assets = project.join("assets");
    fs::create_dir_all(assets.join("meshes")).unwrap();
    fs::create_dir_all(assets.join("sounds")).unwrap();
    fs::write(assets.join(ROCK), TETRAHEDRON).unwrap();
    fs::write(assets.join(HUM), hum()).unwrap();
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
        runtime.input.end_step();
    }
    let (pixels, _) = capture_frame(ctx, runtime, None, 480, 270).unwrap();
    assert_eq!(ctx.asset_error(), None);
    assert!(ctx.meshes.contains(ROCK));
    assert!(runtime.audio.mixer.lock().unwrap().has_clip(HUM));
    let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &ctx.types);
    (scene.to_json().unwrap(), pixels)
}

fn named(world: &World, name: &str) -> Entity {
    let names: Vec<_> = world.iter::<v2_ecs::Name>().collect();
    names.iter().find(|(_, n)| n.value == name).unwrap().0
}

/// Size of the geometry that a mesh collider has got.
fn triangles(world: &World, name: &str) -> Option<usize> {
    let mesh = world.get::<CollisionMesh>(named(world, name));
    mesh.map(|m| m.0.triangle_count())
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
        let index = |name: &str| named(&editor.edit_runtime.world, name).index;
        let (ball, cube) = (index("GoldSphere"), index("CeramicCube"));
        let (part, body) = (index("CopperCrate"), index("Crate20"));
        let args = format!(
            r#"{{"entity":{ball},"target":{cube},"kind":"Spring","x":-2.8,"y":9,"z":-2.5}}"#
        );
        call_ok(&mut editor, "entity.join", &args);
        let args = format!(r#"{{"entity":{ball},"component":"physics.rigid_body"}}"#);
        call_ok(&mut editor, "component.remove", &args);
        let args =
            format!(r#"{{"entity":{ball},"component":"physics.rigid_body","value":{{"mass":3}}}}"#);
        call_ok(&mut editor, "component.add", &args);
        // The cube is solid like the rock it looks like.
        let args = format!(r#"{{"entity":{cube},"component":"physics.box_collider"}}"#);
        call_ok(&mut editor, "component.remove", &args);
        let args = format!(r#"{{"entity":{cube},"component":"physics.mesh_collider"}}"#);
        call_ok(&mut editor, "component.add", &args);
        // A crate becomes a part of another one.
        let args = format!(r#"{{"entity":{part},"to":{body}}}"#);
        call_ok(&mut editor, "entity.attach", &args);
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
    let part = named(world, "CopperCrate");
    assert_eq!(body_of(world, part), Some(named(world, "Crate20")));
    let pose = |world: &World| {
        let at = |name: &str| *world.get::<TransformComponent>(named(world, name)).unwrap();
        at("Crate20").local_pose(&at("CopperCrate")).0
    };
    let attached = pose(world);
    call_ok(&mut editor, "project.pack", "{}");
    editor.enter_play(&mut SandboxGame).unwrap();
    let mut in_editor = editor.play_runtime.take().unwrap();
    let expected = play(&mut editor.ctx, &mut in_editor);
    assert!(expected.0.contains("AuthoredOnly"));
    let moved = pose(&in_editor.world) - attached;
    assert!(moved.length() < 1e-3, "the crates came apart by {moved:?}");
    let world = &in_editor.world;
    assert_eq!(triangles(world, "CeramicCube"), Some(4));
    let zone = world.get::<Trigger>(named(world, "BeaconZone")).unwrap();
    assert!(zone.inside.contains(&named(world, "Player")));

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
    assert_eq!(triangles(&shipped.world, "CeramicCube"), Some(4));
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

    // Tools hear of it, too, although they draw nothing.
    let is_told = |editor: &mut EditorState| {
        let reply = call(editor, "schema.list", "{}");
        let told = reply.contains("asset_error");
        assert_eq!(told, reply.contains(ROCK), "{reply}");
        told
    };
    write_assets(&tmp.0);
    assert!(!is_told(&mut editor));
    fs::write(tmp.0.join("assets").join(ROCK), "noise").unwrap();
    assert!(is_told(&mut editor));
    fs::remove_dir_all(tmp.0.join("assets")).unwrap();
    assert!(is_told(&mut editor));
    // A new session is told in the reply to the change itself.
    drop(editor);
    let mut editor = open_editor(&tmp.0);
    let cube = named(&editor.edit_runtime.world, "CeramicCube").index;
    let args = format!(
        r#"{{"entity":{cube},"component":"core.mesh_renderer","field":"mesh","value":"{ROCK}"}}"#
    );
    let reply = call(&mut editor, "entity.patch", &args);
    assert!(reply.contains("asset_error"), "{reply}");

    let render = |editor: &mut EditorState| {
        capture_frame(&mut editor.ctx, &mut editor.edit_runtime, None, 64, 64).unwrap();
    };
    render(&mut editor);
    assert!(editor.ctx.asset_error().unwrap().contains(ROCK));
    assert!(is_told(&mut editor));

    write_assets(&tmp.0);
    editor.ctx.poll_assets();
    render(&mut editor);
    assert_eq!(editor.ctx.asset_error(), None);
    assert!(editor.ctx.meshes.contains(ROCK));
    call_ok(&mut editor, "project.pack", "{}");

    // While the game runs, it is about what the game draws.
    call_ok(&mut editor, "editor.play", "{}");
    let world = &mut editor.play_runtime.as_mut().unwrap().world;
    let cube = named(world, "CeramicCube");
    world.get_mut::<MeshRenderer>(cube).unwrap().mesh = "meshes/later.obj".into();
    let reply = call(&mut editor, "editor.step", "{}");
    assert!(reply.contains("later.obj"), "{reply}");
}

#[test]
fn a_mesh_collider_follows_its_file() {
    let tmp = TempDir::new("solid");
    let mut editor = open_editor(&tmp.0);
    let cube = named(&editor.edit_runtime.world, "CeramicCube");
    let frame = |editor: &mut EditorState| {
        editor.ctx.poll_assets();
        capture_frame(&mut editor.ctx, &mut editor.edit_runtime, None, 64, 64).unwrap();
        let world = &editor.edit_runtime.world;
        (
            triangles(world, "CeramicCube"),
            editor.ctx.asset_error().unwrap_or("").to_string(),
        )
    };
    let is_packed = |editor: &mut EditorState| {
        let reply = call(editor, "project.pack", "{}");
        let refused = reply.contains(ROCK) && reply.contains("CeramicCube");
        assert_ne!(refused, reply.contains("status"), "{reply}");
        !refused
    };
    let write = |faces: &str| {
        fs::create_dir_all(tmp.0.join("assets/meshes")).unwrap();
        let points = "v 0 0 0\nv 1 0 0\nv 0 0 1\nv 0 1 0\nv 2 0 0\n";
        fs::write(tmp.0.join("assets").join(ROCK), points.to_string() + faces).unwrap();
    };

    // It is drawn as a built-in cube, only the collider needs the file.
    let args = format!(
        r#"{{"entity":{},"component":"physics.box_collider"}}"#,
        cube.index
    );
    call_ok(&mut editor, "component.remove", &args);
    let args = format!(
        r#"{{"entity":{},"component":"physics.mesh_collider","value":{{"mesh":"{ROCK}"}}}}"#,
        cube.index
    );
    // Tools are told at once.
    let reply = call(&mut editor, "component.add", &args);
    assert!(reply.contains("asset_error") && reply.contains(ROCK));
    let collider = format!(
        r#"{{"entity":{},"component":"physics.mesh_collider"}}"#,
        cube.index
    );
    let (solid, error) = frame(&mut editor);
    assert_eq!(solid, None);
    assert!(error.contains(ROCK), "{error:?}");
    assert!(!is_packed(&mut editor));

    // A file that is nothing but a line can be read and still stops nothing.
    write("f 1 2 5\n");
    for _ in 0..3 {
        let (solid, error) = frame(&mut editor);
        assert_eq!(solid, None);
        assert!(error.contains("collider"), "{error:?}");
    }
    assert!(!is_packed(&mut editor));

    write("f 1 2 3\n");
    assert_eq!(frame(&mut editor), (Some(1), String::new()));
    assert!(is_packed(&mut editor));
    write("f 1 2 3\nf 1 2 4\n");
    assert_eq!(frame(&mut editor), (Some(2), String::new()));

    // Spoiled in any way it leaves the old geometry in place and is reported all the time.
    for (faces, problem) in [
        (Some("f 1 2 5\n"), "no triangles"),
        (Some("f 1 2 99\n"), "out of bounds"),
        (Some(""), "no faces"),
        (None, "failed to read"),
    ] {
        match faces {
            Some(faces) => write(faces),
            None => fs::remove_file(tmp.0.join("assets").join(ROCK)).unwrap(),
        }
        for _ in 0..3 {
            let (solid, error) = frame(&mut editor);
            assert_eq!(solid, Some(2), "{problem}");
            assert!(error.contains("collider"), "{error:?}");
            assert!(error.contains(problem), "{error:?}");
        }
        assert!(!is_packed(&mut editor));
    }
    // Nobody hears of it while nothing uses the file.
    call_ok(&mut editor, "component.remove", &collider);
    for _ in 0..2 {
        frame(&mut editor);
    }
    assert_eq!(frame(&mut editor), (None, String::new()));
    editor.undo().unwrap();
    let (solid, error) = frame(&mut editor);
    assert_eq!(solid, Some(2));
    assert!(error.contains("failed to read"), "{error:?}");
    write("f 1 2 3\n");
    assert_eq!(frame(&mut editor), (Some(1), String::new()));

    // Without a name it is the mesh one can see. Edits and Undo apply at once.
    let name = |value: &str| {
        let e = cube.index;
        format!(
            r#"{{"entity":{e},"component":"physics.mesh_collider","field":"mesh","value":"{value}"}}"#
        )
    };
    let count = |editor: &EditorState| triangles(&editor.edit_runtime.world, "CeramicCube");
    call_ok(&mut editor, "entity.patch", &name(""));
    assert_eq!(count(&editor), Some(12));
    patch(
        &mut editor,
        "CeramicCube",
        "core.mesh_renderer",
        "mesh",
        "pyramid",
    );
    let pyramid = count(&editor);
    assert!(pyramid.is_some() && pyramid != Some(12));
    editor.undo().unwrap();
    editor.undo().unwrap();
    assert_eq!(count(&editor), Some(1));
    let world = &editor.edit_runtime.world;
    assert_eq!(world.get::<MeshCollider>(cube).unwrap().mesh, ROCK);
    call_ok(&mut editor, "component.remove", &collider);
    assert_eq!(count(&editor), None);
    // So do edits that are not made by tools.
    editor.undo().unwrap();
    assert_eq!(count(&editor), Some(1));
    let remove = EditorCommand::RemoveComponent {
        entity: cube,
        component_id: "physics.mesh_collider".into(),
    };
    editor.apply(remove).unwrap();
    assert_eq!(count(&editor), None);
}

#[test]
fn a_model_is_drawn_and_solid_in_the_same_version() {
    for (drawn_first, line_between) in [(true, false), (false, false), (false, true)] {
        let tmp = TempDir::new("versions");
        fs::create_dir_all(tmp.0.join("assets/meshes")).unwrap();
        let mut editor = open_editor(&tmp.0);
        let add = |editor: &mut EditorState, drawn: bool, solid: bool| {
            let world = &mut editor.edit_runtime.world;
            let e = world.spawn();
            world.insert(e, TransformComponent::default());
            let mesh = ROCK.to_string();
            if drawn {
                let mesh = mesh.clone();
                let look = MeshRenderer {
                    mesh,
                    ..MeshRenderer::default()
                };
                world.insert(e, look);
            }
            if solid {
                let two_sided = false;
                world.insert(e, MeshCollider { mesh, two_sided });
            }
            e
        };
        // Writes a file and looks at it twice, as after one second.
        let write = |editor: &mut EditorState, faces: &str| {
            let points = "v 0 0 0\nv 1 0 0\nv 0 0 1\nv 0 1 0\n";
            let file = points.to_string() + faces;
            fs::write(tmp.0.join("assets").join(ROCK), file).unwrap();
            for _ in 0..2 {
                editor.ctx.poll_assets();
                capture_frame(&mut editor.ctx, &mut editor.edit_runtime, None, 64, 64).unwrap();
            }
        };
        let old = add(&mut editor, drawn_first, !drawn_first);
        write(&mut editor, "f 1 2 3\n");
        write(&mut editor, "");
        editor.edit_runtime.world.despawn(old);
        add(&mut editor, !drawn_first, drawn_first);
        if line_between {
            // It can be drawn, and nobody asks for a collider.
            write(&mut editor, "f 1 2 2\n");
            assert_eq!(editor.ctx.asset_error(), None);
        }
        write(&mut editor, "f 1 2 3\nf 1 2 4\n");
        write(&mut editor, "");
        let both = add(&mut editor, true, true);
        write(&mut editor, "");
        let used = |editor: &EditorState| {
            let solid = editor.edit_runtime.world.get::<CollisionMesh>(both);
            let drawn = editor.ctx.meshes.get(ROCK).unwrap().index_count / 3;
            (drawn as usize, solid.unwrap().0.triangle_count())
        };
        assert_eq!(used(&editor), (2, 2), "{drawn_first}");
        assert!(editor.ctx.asset_error().is_some());
        write(&mut editor, "f 1 2 3\nf 1 2 4\nf 1 3 4\n");
        assert_eq!(used(&editor), (3, 3), "{drawn_first}");
        assert_eq!(editor.ctx.asset_error(), None);
    }
}

#[test]
fn tools_see_files_that_are_written_later() {
    let tmp = TempDir::new("late_file");
    let mut editor = open_editor(&tmp.0);
    let floor = format!(
        r#"{{"components":{{"core.transform":{{"position":[100,0,100]}},"physics.mesh_collider":{{"mesh":"{ROCK}"}}}}}}"#
    );
    let reply = call(&mut editor, "entity.spawn", &floor);
    assert!(reply.contains("asset_error"), "{reply}");
    let ball = r#"{"components":{"core.name":{"value":"Ball"},"core.transform":{"position":[100,3,100]},"physics.sphere_collider":{"is_static":false},"physics.rigid_body":{}}}"#;
    call(&mut editor, "entity.spawn", ball);
    fs::create_dir_all(tmp.0.join("assets/meshes")).unwrap();
    for height in [0, 1] {
        let file = format!("v -9 {height} -9\nv 0 {height} 9\nv 9 {height} -9\nf 1 2 3\n");
        fs::write(tmp.0.join("assets").join(ROCK), file).unwrap();
        let reply = call(&mut editor, "editor.play", "{}");
        assert!(!reply.contains("asset_error"), "{reply}");
        call_ok(&mut editor, "editor.step", r#"{"ticks":120}"#);
        let world = &editor.active_runtime().world;
        let ball = world.get::<TransformComponent>(named(world, "Ball"));
        let y = ball.unwrap().position.y;
        assert!((y - 0.5 - height as f64).abs() < 0.01, "{height}: {y}");
        call_ok(&mut editor, "editor.stop", "{}");
    }
}

/// Files that can be spoiled. Counts how often they are read.
#[derive(Clone, Debug, Default)]
struct Files {
    spoiled: Rc<Cell<bool>>,
    reads: Rc<Cell<u32>>,
}

impl AssetSource for Files {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        self.reads.set(self.reads.get() + 1);
        Ok(match key {
            _ if self.spoiled.get() => b"noise".to_vec(),
            ROCK => TETRAHEDRON.into(),
            _ => hum(),
        })
    }

    fn modified(&self, _: &str) -> Option<SystemTime> {
        let age = Duration::from_secs(self.spoiled.get() as u64);
        Some(SystemTime::UNIX_EPOCH + age)
    }
}

#[test]
fn a_broken_file_is_not_read_in_every_frame() {
    let files = Files::default();
    let mut ctx = EngineContext::new_headless().unwrap();
    ctx.set_asset_source(Box::new(files.clone()));
    // How often the files are read in the first frame of a game and in the next ones.
    let play = |ctx: &mut EngineContext| {
        let mut runtime = EngineRuntime::new(ctx).unwrap();
        let world = &mut runtime.world;
        let e = world.spawn();
        world.insert(e, TransformComponent::default());
        world.insert(e, MeshCollider::default());
        let mesh = ROCK.to_string();
        let look = MeshRenderer {
            mesh,
            ..MeshRenderer::default()
        };
        world.insert(e, look);
        let clip = HUM.to_string();
        let sound = AudioSource {
            clip,
            ..AudioSource::default()
        };
        world.insert(e, sound);
        [1, 5].map(|frames| {
            let before = files.reads.get();
            for _ in 0..frames {
                runtime.step(ctx, &mut Looker::default(), 1.0 / 60.0);
                capture_frame(ctx, &mut runtime, None, 64, 64).unwrap();
            }
            files.reads.get() - before
        })
    };
    assert_eq!(play(&mut ctx), [2, 0]);
    files.spoiled.set(true);
    ctx.poll_assets();
    let [_, later] = play(&mut ctx);
    assert_eq!(later, 0);
    assert_eq!(play(&mut ctx), [0, 0]);
    // It could be good again after some time.
    ctx.poll_assets();
    assert_eq!(play(&mut ctx), [3, 0]);
}

#[test]
fn a_broken_sound_is_reported_and_the_last_good_one_plays_on() {
    let tmp = TempDir::new("sound");
    let mut editor = open_editor(&tmp.0);
    let cube = named(&editor.edit_runtime.world, "CeramicCube");
    let file = tmp.0.join("assets").join(HUM);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let write = |level: f32| {
        let clip = AudioClip {
            sample_rate: 48_000,
            channels: 1,
            samples: vec![level; 480],
        };
        fs::write(&file, encode_wav_pcm16(&clip)).unwrap();
    };
    // The level at which the game plays the file, and what a tool is told about it.
    let listen = |editor: &mut EditorState| {
        let reply = call(editor, "editor.step", "{}");
        let mut mixer = editor.active_runtime().audio.mixer.lock().unwrap();
        mixer.set_bus_gain(AudioBus::Ambience, 0.0);
        mixer.play_one_shot(HUM, 1.0, 1.0, None, AudioBus::Sfx);
        // Long enough to be over before the next time.
        let mut out = [0.0; 4_000];
        mixer.render_stereo(&mut out);
        let level = out[0].atanh() * 2.0f32.sqrt() / mixer.master_gain;
        ((level * 100.0).round() / 100.0, reply)
    };

    let args = format!(
        r#"{{"entity":{},"component":"audio.source","value":{{"clip":"{HUM}"}}}}"#,
        cube.index
    );
    // It is missed while editing already, by tools and in the window.
    let reply = call(&mut editor, "component.add", &args);
    assert!(
        reply.contains("asset_error") && reply.contains(HUM),
        "{reply}"
    );
    let mut window = open_editor(&tmp.0);
    let source = AudioSource {
        clip: HUM.into(),
        ..AudioSource::default()
    };
    window.edit_runtime.world.insert(cube, source);
    window.capture(&mut SandboxGame, 640, 480).unwrap();
    assert!(window.ctx.asset_error().unwrap().contains(HUM));
    call_ok(&mut editor, "editor.play", "{}");
    let (level, reply) = listen(&mut editor);
    assert_eq!(level, 0.0);
    assert!(
        reply.contains("asset_error") && reply.contains(HUM),
        "{reply}"
    );

    write(0.4);
    let (level, reply) = listen(&mut editor);
    assert_eq!(level, 0.4);
    assert!(!reply.contains("asset_error"), "{reply}");

    for (bytes, problem) in [
        (Some("noise"), "invalid RIFF/WAVE header"),
        (None, "failed to read"),
    ] {
        match bytes {
            Some(bytes) => fs::write(&file, bytes).unwrap(),
            None => fs::remove_file(&file).unwrap(),
        }
        for _ in 0..3 {
            let (level, reply) = listen(&mut editor);
            assert_eq!(level, 0.4, "{problem}");
            assert!(reply.contains(HUM) && reply.contains(problem), "{reply}");
        }
        // The next game starts with it as well.
        call_ok(&mut editor, "editor.stop", "{}");
        call_ok(&mut editor, "editor.play", "{}");
        assert_eq!(listen(&mut editor).0, 0.4, "{problem}");
        let reply = call(&mut editor, "project.pack", "{}");
        assert!(
            reply.contains(HUM) && reply.contains("CeramicCube"),
            "{reply}"
        );
    }

    write(0.1);
    let (level, reply) = listen(&mut editor);
    assert_eq!(level, 0.1);
    assert!(!reply.contains("asset_error"), "{reply}");
    call_ok(&mut editor, "project.pack", "{}");

    // A sound that is played once is missed for a moment only, but long enough to be read.
    let world = &mut editor.play_runtime.as_mut().unwrap().world;
    spawn_sfx(world, "sounds/once.wav", 1.0, 1.0, None);
    let told = [1, 2, 3].map(|_| call(&mut editor, "editor.step", "{}").contains("once.wav"));
    assert_eq!(told, [true, true, false]);
}

#[test]
fn a_character_that_cannot_exist_is_refused() {
    let tmp = TempDir::new("character");
    let mut editor = open_editor(&tmp.0);
    let player = |editor: &EditorState| {
        let world = &editor.edit_runtime.world;
        let (entity, character) = world.iter::<CharacterController>().next().unwrap();
        (entity, *character)
    };
    let before = player(&editor);
    let (size, strength) = ("half_extents must be > 0", "strength must be >= 0");
    for (field, value, why) in [
        ("half_extents", "[0.32,0,0.32]", size),
        ("half_extents", "[0.32,0.85,-0.32]", size),
        ("strength", "-1", strength),
    ] {
        let args = format!(
            r#"{{"entity":{},"component":"physics.character","field":"{field}","value":{value}}}"#,
            before.0.index
        );
        let reply = call(&mut editor, "entity.patch", &args);
        assert!(reply.contains(why), "{field} {value}: {reply}");
        assert_eq!(player(&editor), before);
    }

    // A scene file that was written by hand is no way round.
    call_ok(&mut editor, "scene.save", "{}");
    let path = editor.scene_path();
    let text = fs::read_to_string(&path).unwrap();
    let broken = text.replace(r#""strength": 400"#, r#""strength": -400"#);
    assert_ne!(text, broken);
    fs::write(&path, broken).unwrap();
    let reply = call(&mut editor, "scene.load", "{}");
    assert!(reply.contains(strength), "{reply}");
    assert_eq!(player(&editor), before);
}

/// Looks down on a mesh in every tick.
#[derive(Default)]
struct Looker(Vec<bool>);

impl GamePlugin for Looker {
    fn name(&self) -> &'static str {
        "Looker"
    }

    fn setup_world(&mut self, world: &mut World, _: &mut VoxelWorld) {
        let e = world.spawn();
        world.insert(e, TransformComponent::default());
        let mesh = "cube".to_string();
        let two_sided = false;
        world.insert(e, MeshCollider { mesh, two_sided });
    }

    fn fixed_update(&mut self, world: &mut World, voxels: &mut VoxelWorld, _: &InputState, _: f32) {
        let ray = Ray::new(DVec3::new(0.1, 5.0, 0.1), Vec3::NEG_Y);
        let hit = pick_entity_or_voxel(world, voxels, ray, 50.0);
        self.0.push(hit.is_some());
    }
}

#[test]
fn a_game_meets_its_meshes_from_the_first_tick() {
    let tmp = TempDir::new("first_tick");
    let ctx = EngineContext::new_headless().unwrap();
    let mut editor = EditorState::open(ctx, &mut Looker::default(), &tmp.0).unwrap();
    let mut game = Looker::default();
    editor.enter_play(&mut game).unwrap();
    editor.step_once(&mut game);
    editor.step_once(&mut game);
    editor.export_pak(&tmp.0.join("game.pak")).unwrap();
    for source in [GameSource::Code, GameSource::Pak(tmp.0.join("game.pak"))] {
        let mut ctx = EngineContext::new_headless().unwrap();
        let mut runtime = load_game(&mut ctx, &mut game, &source).unwrap();
        runtime.step(&mut ctx, &mut game, 1.0 / 60.0);
    }
    assert_eq!(game.0, [true; 4]);
}

#[test]
fn new_objects_stand_inside_a_room_made_of_a_mesh() {
    // 20 by 20 m and 4 m high, with walls that are not on the grid and a mast in a corner.
    let points =
        [-9.6, 9.7].map(|x| [-9.6, 9.7].map(|z| [0, 4].map(|y| format!("v {x} {y} {z}\n"))));
    let room = points.concat().concat().concat()
        + "f 1 3 7 5\nf 2 6 8 4\nf 1 2 4 3\nf 5 7 8 6\nf 1 5 6 2\nf 3 4 8 7\n\
           v 9 0 9\nv 9 60 9\nv 9.1 0 9\nf 9 10 11\n";
    let tmp = TempDir::new("room");
    fs::create_dir_all(tmp.0.join("assets/meshes")).unwrap();
    fs::write(tmp.0.join("assets").join(ROCK), room).unwrap();
    let mut editor = open_editor(&tmp.0);
    let world = &mut editor.edit_runtime.world;
    let e = world.spawn();
    let corner = DVec3::new(500.0, 100.0, 300.0);
    world.insert(e, TransformComponent::from_position(corner));
    let (mesh, two_sided) = (ROCK.to_string(), false);
    world.insert(e, MeshCollider { mesh, two_sided });
    editor.edit_runtime.sync_colliders(&mut editor.ctx);
    editor.camera.target = corner + DVec3::new(0.3, 1.5, 0.3);
    editor.camera.distance = 6.0;
    let mut add = |yaw: f32, pitch: f32, kind: &str| {
        (editor.camera.yaw, editor.camera.pitch) = (yaw, pitch);
        let e = editor.add_object(kind).unwrap();
        let world = &editor.edit_runtime.world;
        let at = world.get::<TransformComponent>(e).unwrap().position;
        editor.undo().unwrap();
        (at - corner).as_vec3()
    };
    assert_eq!(add(0.0, -0.3, "cube"), Vec3::new(0.5, 0.5, -4.5), "floor");
    assert_eq!(add(0.0, -0.3, "capsule").y, 1.0);
    // Looking along each wall's normal: wholly in front of it.
    for (yaw, x, z) in [
        (0.0, 0.5, -8.5),
        (1.0, -8.5, 0.5),
        (2.0, 0.5, 8.5),
        (3.0, 8.5, 0.5),
    ] {
        let at = add(yaw * std::f32::consts::FRAC_PI_2, 0.0, "cube");
        assert_eq!(at, Vec3::new(x, 1.5, z), "{yaw}");
    }
}

#[test]
fn a_game_that_is_never_drawn_stands_on_its_meshes() {
    let tmp = TempDir::new("undrawn");
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut game = EngineRuntime::new(&ctx).unwrap();
    let world = &mut game.world;
    let (floor, ball) = (world.spawn(), world.spawn());
    world.insert(floor, v2_ecs::Name::new("Floor"));
    world.insert(floor, TransformComponent::default());
    let mesh = ROCK.to_string();
    let collider = MeshCollider {
        mesh,
        ..MeshCollider::default()
    };
    world.insert(floor, collider);
    let start = DVec3::new(0.0, 1.0, 0.0);
    world.insert(ball, TransformComponent::from_position(start));
    world.insert(ball, RigidBody::default());
    let is_static = false;
    let collider = SphereCollider {
        is_static,
        ..SphereCollider::default()
    };
    world.insert(ball, collider);

    // Two projects have a floor of the same name at different heights.
    for (project, height) in [("a", 0), ("b", -3)] {
        let assets = tmp.0.join(project);
        fs::create_dir_all(assets.join("meshes")).unwrap();
        let floor = format!("v -9 {height} -9\nv 0 {height} 9\nv 9 {height} -9\nf 1 2 3\n");
        fs::write(assets.join(ROCK), floor).unwrap();
        ctx.set_asset_source(Box::new(FilesystemSource::new(assets)));
        let dt = game.clock.fixed_dt;
        for _ in 0..60 {
            game.step(&mut ctx, &mut SandboxGame, dt);
        }
        let y = game
            .world
            .get::<TransformComponent>(ball)
            .unwrap()
            .position
            .y;
        assert!((y - 0.5 - height as f64).abs() < 0.01, "{height} {y}");
    }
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
        let why = if index == "0.5" {
            "integer"
        } else {
            "not found"
        };
        refused(&mut editor, "component.remove", &args, why);
    }
    let whole = r#"{"entity":1,"component":"physics.joint","value":{"target":2}}"#;
    refused(&mut editor, "component.add", whole, field);
    // Lists of objects are no different.
    let list = |value: &str| {
        let e = named(&editor.edit_runtime.world, "BeaconZone").index;
        format!(
            r#"{{"entity":{e},"component":"physics.trigger","field":"inside","value":{value}}}"#
        )
    };
    let (bare, missing) = (list("[1]"), list(r#"[{"entity":999}]"#));
    let good = list(r#"[{"entity":1}]"#);
    refused(&mut editor, "entity.patch", &bare, field);
    refused(&mut editor, "entity.patch", &missing, "not found");
    call_ok(&mut editor, "entity.patch", &good);
    let whole = r#"{"entity":1,"component":"physics.trigger","value":{"inside":[2]}}"#;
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

    let step = r#"{"ticks":5}"#;
    refused(&mut editor, "editor.step", step, "editor.play");
    call_ok(&mut editor, "scene.save", "{}");
    call_ok(&mut editor, "editor.play", "{}");
    call_ok(&mut editor, "editor.step", step);
    let args = r#"{"entity":1,"component":"core.name"}"#;
    let history = editor.bus.undo_len();
    for tool in [
        "entity.patch",
        "entity.spawn",
        "entity.despawn",
        "entity.join",
        "entity.attach",
        "component.add",
        "component.remove",
        "voxel.set",
        "editor.undo",
        "editor.redo",
        "scene.load",
    ] {
        refused(&mut editor, tool, args, "editor.stop");
    }
    assert_eq!(editor.bus.undo_len(), history);
    call_ok(&mut editor, "editor.stop", "{}");
    call_ok(&mut editor, "component.remove", args);
}

#[test]
fn the_sandbox_has_a_stool_and_a_crystal_that_feels_the_player() {
    let tmp = TempDir::new("sandbox");
    let mut editor = open_editor(&tmp.0);
    let world = &editor.edit_runtime.world;
    assert_eq!(world.descendants(named(world, "Stool")).len(), 4);

    editor.enter_play(&mut SandboxGame).unwrap();
    let mut turned = |z: f64| {
        let mut turn = 0.0;
        // The zone notices the player only after the first ticks.
        for _ in 0..4 {
            let world = &mut editor.play_runtime.as_mut().unwrap().world;
            let (player, _) = world.iter::<CharacterController>().next().unwrap();
            let tr = world.get_mut::<TransformComponent>(player).unwrap();
            tr.position = DVec3::new(0.5, 7.6, z);
            let rotation = |editor: &EditorState| {
                let world = &editor.active_runtime().world;
                let crystal = named(world, "CrystalBeacon");
                world.get::<TransformComponent>(crystal).unwrap().rotation
            };
            let before = rotation(&editor);
            editor.step_once(&mut SandboxGame);
            turn = (before.conjugate() * rotation(&editor))
                .w
                .abs()
                .min(1.0)
                .acos();
        }
        turn
    };
    let (far, near) = (turned(12.0), turned(2.5));
    assert!(far > 0.0 && near > 3.0 * far, "{far} {near}");
}

/// Counts what the steps of a game see.
#[derive(Default)]
struct Witness {
    steps: u32,
    presses: u32,
    motion: f32,
}

impl GamePlugin for Witness {
    fn name(&self) -> &'static str {
        "witness"
    }
    fn setup_world(&mut self, _: &mut World, _: &mut VoxelWorld) {}
    fn fixed_update(&mut self, _: &mut World, _: &mut VoxelWorld, input: &InputState, _: f32) {
        self.steps += 1;
        self.presses += input.key_pressed(InputKey::Space) as u32;
        self.motion += input.mouse_delta.x;
    }
}

#[test]
fn a_press_reaches_one_step_at_any_frame_rate() {
    let mut ctx = EngineContext::new_headless().unwrap();
    for rate in [24.0f32, 60.0, 144.0, 240.0] {
        let mut runtime = EngineRuntime::new(&ctx).unwrap();
        let mut game = Witness::default();
        for frame in 0..rate as u32 {
            if frame % 12 == 0 {
                runtime.input.on_key(InputKey::Space, true);
                runtime.input.on_key(InputKey::Space, false);
            }
            runtime.input.mouse_delta.x += 1.0;
            runtime.advance(&mut ctx, &mut game, 1.0 / rate);
        }
        // What came with the last frame may wait for a step.
        runtime.advance(&mut ctx, &mut game, 0.05);
        assert_eq!(game.presses, (rate as u32).div_ceil(12), "{rate}");
        assert_eq!(game.motion, rate, "{rate}");
        assert!((61..=64).contains(&game.steps), "{rate}: {}", game.steps);
    }
}

#[test]
fn a_scene_that_could_not_be_opened_does_not_replace_the_good_one() {
    let tmp = TempDir::new("bad_save");
    let mut state = open_editor(&tmp.0);
    let (scene, pak) = (state.scene_path(), state.pak_path());
    state.save_scene(&scene).unwrap();
    state.export_pak(&pak).unwrap();
    let files = || (fs::read(&scene).unwrap(), fs::read(&pak).unwrap());
    let good = files();

    let world = &mut state.edit_runtime.world;
    let e = world.iter::<TransformComponent>().next().unwrap().0;
    world.get_mut::<TransformComponent>(e).unwrap().scale.x = -1.0;
    assert!(state.save_scene(&scene).is_err());
    assert!(state.export_pak(&pak).is_err());
    assert!(good == files());
    assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 2);
}

#[test]
fn mcp_refuses_misspelled_arguments() {
    let tmp = TempDir::new("args");
    let mut state = open_editor(&tmp.0);
    for (tool, args, why) in [
        ("scene.save", r#"{"file":"copy.json"}"#, "takes: path"),
        ("scene.save", r#"{"path":5}"#, "of type string"),
        ("voxel.set", r#"{"x":0.5,"y":0,"z":0,"block":1}"#, "integer"),
        ("entity.inspect", "{}", "needs `entity`"),
    ] {
        let reply = call(&mut state, tool, args);
        assert!(reply.contains(why), "{tool} {args}: {reply}");
    }
    assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 0);
    let line = r#"{"id":1,"method":"tools/list"}"#;
    let list = McpServer.handle_line(&mut state, &mut SandboxGame, line);
    let needed = r#""required":["entity","component","field","value"]"#;
    assert!(list.unwrap().contains(needed));
}
