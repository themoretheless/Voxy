//! End-to-end content path: edit -> save -> reopen -> pack -> play from the archive alone.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};
use v2_assets::{AssetSource, AudioClip, FilesystemSource, encode_wav_pcm16};
use v2_audio::{AudioBus, AudioSource, Occlusion, ReverbZone, room_at, spawn_sfx};
use v2_ecs::{EditorCommand, Entity, MeshRenderer, TransformComponent, World};
use v2_editor::{EditorState, McpServer};
use v2_math::{DVec3, IVec3, Ray, Vec2, Vec3};
use v2_physics::{
    CharacterController, CollisionMesh, Joint, JointKind, Layers, MeshCollider, Mover, RigidBody,
    SphereCollider, Surface, Trigger, body_of, pick_entity_or_voxel,
};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputKey, InputState, MouseBtn,
    PadControl, SceneDocument, capture_frame, load_game,
};
use v2_sandbox_game::SandboxGame;
use v2_ui::game::{Locale, LocalizedText, UiControl, UiElement};
use v2_world::{BlockId, VoxelWorld};

#[path = "../../../../crates/v2_ui/tests/common/mod.rs"]
mod fonts;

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

/// Request that writes a number or list to `component.field` of a named object.
fn setting(state: &EditorState, entity: &str, path: &str, value: &str) -> String {
    let e = named(&state.edit_runtime.world, entity).index;
    let (component, field) = path.rsplit_once('.').unwrap();
    format!(r#"{{"entity":{e},"component":"{component}","field":"{field}","value":{value}}}"#)
}

fn set(state: &mut EditorState, entity: &str, path: &str, value: &str) {
    let args = setting(state, entity, path, value);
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
        // The trampoline turns into a slide and one of the crates loses its speed.
        set(&mut editor, "Trampoline", "physics.surface.friction", "0.1");
        let damping = "physics.rigid_body.linear_damping";
        set(&mut editor, "Crate10", damping, "0.7");
        // The carousel turns the other way, and one crate does not meet the player.
        set(&mut editor, "Carousel", "physics.mover.turn", "-40");
        let climbs = "physics.character.step_height";
        set(&mut editor, "Player", climbs, "0.6");
        let args = format!(
            r#"{{"entity":{},"component":"physics.layers","value":{{"mask":4294967293}}}}"#,
            named(&editor.edit_runtime.world, "Crate00").index
        );
        call_ok(&mut editor, "component.add", &args);
        set(&mut editor, "Crate00", "physics.layers.membership", "4");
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
    let materials = |world: &World| {
        let pad = world.get::<Surface>(named(world, "Trampoline")).unwrap();
        let load = world.get::<RigidBody>(named(world, "Crate10")).unwrap();
        (pad.friction, pad.restitution, load.linear_damping)
    };
    assert_eq!(materials(world), (0.1, 0.9, 0.7));
    let moves = |world: &World| {
        let mover = world.get::<Mover>(named(world, "Carousel")).unwrap();
        let place = world.get::<TransformComponent>(named(world, "Carousel"));
        let player = world.get::<CharacterController>(named(world, "Player"));
        let layers = Layers::of(world, named(world, "Crate00"));
        let numbers = (mover.turn, player.unwrap().step_height);
        (numbers, layers, place.unwrap().rotation)
    };
    let (numbers, layers, turn) = moves(world);
    assert_eq!(numbers, (-40.0, 0.6));
    assert_eq!((layers.membership, layers.mask), (4, !2));
    assert!(turn.y < -0.2, "{turn:?}");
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
    assert_eq!(materials(&shipped.world), (0.1, 0.9, 0.7));
    assert_eq!(moves(&shipped.world), (numbers, layers, turn));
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

#[test]
fn surfaces_are_checked_undone_and_felt_in_the_game() {
    let tmp = TempDir::new("surfaces");
    let mut editor = open_editor(&tmp.0);
    let pad = |editor: &EditorState| {
        let world = &editor.edit_runtime.world;
        *world.get::<Surface>(named(world, "Trampoline")).unwrap()
    };
    let before = pad(&editor);
    let (rough, bouncy) = (
        "friction must be >= 0",
        "restitution must be between 0 and 1",
    );
    for (path, value, why) in [
        ("physics.surface.friction", "-1", rough),
        ("physics.surface.friction", "1e99", "non-finite"),
        ("physics.surface.restitution", "1.1", bouncy),
        ("physics.surface.restitution", "-0.1", bouncy),
    ] {
        let args = setting(&editor, "Trampoline", path, value);
        let reply = call(&mut editor, "entity.patch", &args);
        assert!(reply.contains(why), "{path} {value}: {reply}");
        assert_eq!(pad(&editor), before);
    }
    let args = setting(
        &editor,
        "IceCrate",
        "physics.rigid_body.linear_damping",
        "-1",
    );
    let reply = call(&mut editor, "entity.patch", &args);
    assert!(reply.contains("damping must be >= 0"), "{reply}");
    let bounce = "physics.surface.restitution";
    set(&mut editor, "Trampoline", bounce, "0");
    assert_eq!(pad(&editor).restitution, 0.0);
    call_ok(&mut editor, "editor.undo", "{}");
    assert_eq!(pad(&editor), before);

    // How high a crate gets after it has hit its pad.
    let mut play = |name: &str| {
        editor.enter_play(&mut SandboxGame).unwrap();
        let load = named(&editor.active_runtime().world, name);
        let place = |editor: &EditorState| {
            let world = &editor.active_runtime().world;
            world.get::<TransformComponent>(load).unwrap().position
        };
        let mut top = 0.0f64;
        for i in 0..100 {
            editor.step_once(&mut SandboxGame);
            top = top.max(if i > 40 { place(&editor).y } else { 0.0 });
        }
        editor.stop_play();
        top
    };
    let (ice, trampoline) = (play("IceCrate"), play("TrampolineCrate"));
    assert!(ice < 6.6 && trampoline > 7.8, "{ice} {trampoline}");
}

#[test]
fn movers_steps_and_layers_are_checked_and_undone() {
    let tmp = TempDir::new("movers");
    let mut editor = open_editor(&tmp.0);
    let state = |editor: &EditorState| {
        let world = &editor.edit_runtime.world;
        let mover = *world.get::<Mover>(named(world, "Carousel")).unwrap();
        let player = named(world, "Player");
        let player = world.get::<CharacterController>(player).unwrap();
        (mover, player.step_height, player.stepped, player.squeezed)
    };
    let before = state(&editor);
    let climbs = "physics.character.step_height";
    let height = "step_height must be between 0 and 2";
    for (entity, path, value, why) in [
        ("Player", climbs, "-0.1", height),
        ("Player", climbs, "2.1", height),
        ("Player", climbs, "1e99", "non-finite"),
        ("Carousel", "physics.mover.turn", "1e99", "non-finite"),
        // It would be nowhere after the first step.
        ("Lift", "sandbox.lift.period", "0", "period must be > 0"),
        (
            "Carousel",
            "physics.mover.velocity",
            "[0,1e99,0]",
            "non-finite",
        ),
    ] {
        let args = setting(&editor, entity, path, value);
        let reply = call(&mut editor, "entity.patch", &args);
        assert!(reply.contains(why), "{path} {value}: {reply}");
        assert_eq!(state(&editor), before);
    }
    set(&mut editor, "Carousel", "physics.mover.velocity", "[0,2,0]");
    set(&mut editor, "Player", climbs, "0.5");
    assert_eq!(state(&editor).0.velocity, Vec3::Y * 2.0);
    assert_eq!(state(&editor).1, 0.5);
    (0..2).for_each(|_| call_ok(&mut editor, "editor.undo", "{}"));
    assert_eq!(state(&editor), before);
    // More bits than there are.
    let carousel = named(&editor.edit_runtime.world, "Carousel").index;
    let args = format!(r#"{{"entity":{carousel},"component":"physics.layers"}}"#);
    call_ok(&mut editor, "component.add", &args);
    let args = setting(&editor, "Carousel", "physics.layers.mask", "4294967296");
    let reply = call(&mut editor, "entity.patch", &args);
    assert!(reply.contains("at most 4294967295"), "{reply}");
    // What a step finds out is not a part of the scene.
    call_ok(&mut editor, "scene.save", "{}");
    let runtime = &editor.edit_runtime;
    let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &editor.ctx.types);
    let scene = scene.to_json().unwrap();
    assert!(scene.contains("step_height"));
    assert!(!scene.contains("squeezed") && !scene.contains("stepped"));
}

#[test]
fn the_player_climbs_and_rides_in_the_sandbox() {
    let tmp = TempDir::new("rides");
    let mut editor = open_editor(&tmp.0);
    // Puts the player somewhere, holds a key for a while and tells the way it has gone.
    let mut go = |from: DVec3, keys: &[InputKey], steps: usize| {
        editor.enter_play(&mut SandboxGame).unwrap();
        let player = named(&editor.active_runtime().world, "Player");
        let world = &mut editor.play_runtime.as_mut().unwrap().world;
        let tr = world.get_mut::<TransformComponent>(player).unwrap();
        tr.position = from;
        let input = &mut editor.play_runtime.as_mut().unwrap().input;
        keys.iter().for_each(|&key| input.on_key(key, true));
        for _ in 0..steps {
            editor.step_once(&mut SandboxGame);
        }
        let world = &editor.active_runtime().world;
        let at = world.get::<TransformComponent>(player).unwrap().position;
        let cc = *world.get::<CharacterController>(player).unwrap();
        editor.stop_play();
        (at - from, cc)
    };
    // Up the stairs, which are a metre high together.
    let (way, cc) = go(DVec3::new(-1.6, 6.86, -3.6), &[InputKey::D], 20);
    assert!(way.x > 1.9 && (way.y - 1.0).abs() < 0.02, "{way:?}");
    assert!(cc.grounded);
    // A diagonal is not faster.
    let (way, _) = go(DVec3::new(-1.0, 6.86, 7.0), &[InputKey::A, InputKey::W], 12);
    let long = way.x.hypot(way.z);
    assert!((long - 6.5 * 0.2).abs() < 0.02, "{long}");
    // Half a period of the lift.
    let (way, cc) = go(DVec3::new(6.4, 7.07, -0.6), &[], 238);
    assert!((way.y - 2.9).abs() < 0.03 && cc.grounded, "{way:?}");
    // A sixth of a turn on the carousel.
    let (way, cc) = go(DVec3::new(-4.2, 7.07, -0.4), &[], 122);
    let arm = way + DVec3::new(1.0, 0.0, 0.0);
    assert!(
        (arm.x - 0.5).abs() < 0.05 && (arm.z + 0.866).abs() < 0.05,
        "{way:?}"
    );
    assert!((cc.yaw - 1.05).abs() < 0.05, "{}", cc.yaw);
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

#[test]
fn actions_survive_save_and_pak() {
    let tmp = TempDir::new("actions");
    let keys = |state: &mut EditorState, action: &str, field: &str, value: &str| {
        let object = format!("Input {action}");
        patch(state, &object, "core.input_action", field, value);
    };
    let mut editor = open_editor(&tmp.0);
    keys(&mut editor, "move_z", "negative", "I, Pad LY*0.5");
    // Told at once, and refused when the game is made.
    let reply = call(&mut editor, "project.pack", "{}");
    assert!(reply.contains("Pad LY") && reply.contains("Input move_z"));
    assert!(!editor.pak_path().exists());
    let reply = call(&mut editor, "world.query", "{}");
    assert!(reply.contains("input_error") && reply.contains("twice"));
    keys(&mut editor, "move_z", "negative", "I");
    let reply = call(&mut editor, "world.query", "{}");
    assert!(!reply.contains("input_error"), "{reply}");
    call_ok(&mut editor, "scene.save", "{}");
    drop(editor);

    let mut editor = open_editor(&tmp.0);
    call_ok(&mut editor, "project.pack", "{}");
    let refused = call(&mut editor, "input.press", r#"{"action":"move_z"}"#);
    assert!(refused.contains("editor.play"), "{refused}");
    let place = |world: &World| {
        let player = named(world, "Player");
        world.get::<TransformComponent>(player).unwrap().position
    };
    // Half a second with a key of the player.
    let walk = |ctx: &mut EngineContext, runtime: &mut EngineRuntime, key| {
        let start = place(&runtime.world);
        runtime.input.on_key(key, true);
        for _ in 0..30 {
            runtime.step(ctx, &mut SandboxGame, 1.0 / 60.0);
            runtime.input.end_step();
        }
        runtime.input.on_key(key, false);
        place(&runtime.world) - start
    };
    editor.enter_play(&mut SandboxGame).unwrap();
    let mut in_editor = editor.play_runtime.take().unwrap();
    let source = GameSource::Pak(editor.pak_path());
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut shipped = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let expected = walk(&mut editor.ctx, &mut in_editor, InputKey::I);
    let actual = walk(&mut ctx, &mut shipped, InputKey::I);
    assert!(expected.z < -1.0, "{expected:?}");
    assert_eq!(expected, actual);
    let idle = walk(&mut ctx, &mut shipped, InputKey::W);
    assert!(idle.z.abs() < 0.3, "{idle:?}");
    assert_eq!(shipped.input.problem(), None);

    // A tool walks just as far without any key.
    editor.stop_play();
    call_ok(&mut editor, "editor.play", "{}");
    let start = place(&editor.active_runtime().world);
    let press = r#"{"action":"move_z","value":-1,"steps":30}"#;
    call_ok(&mut editor, "input.press", press);
    call_ok(&mut editor, "editor.step", r#"{"ticks":30}"#);
    let moved = place(&editor.active_runtime().world) - start;
    assert_eq!(expected, moved);
    let unknown = call(&mut editor, "input.press", r#"{"action":"fly"}"#);
    assert!(unknown.contains("no input action `fly`"), "{unknown}");
}

/// The player can use a pad for everything, once a host tells what the pad does.
#[test]
fn the_sandbox_is_played_with_a_pad() {
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &GameSource::Code).unwrap();
    let mut step = |runtime: &mut EngineRuntime, count| {
        for _ in 0..count {
            runtime.step(&mut ctx, &mut SandboxGame, 1.0 / 60.0);
            runtime.input.end_step();
        }
    };
    let player = named(&runtime.world, "Player");
    let state = |runtime: &EngineRuntime| {
        let cc = runtime.world.get::<CharacterController>(player).unwrap();
        (cc.yaw, cc.velocity)
    };
    step(&mut runtime, 30);
    runtime.input.on_pad(0, PadControl::LeftY, -0.525);
    runtime.input.on_pad(0, PadControl::RightX, 1.0);
    runtime.input.on_pad(0, PadControl::South, 1.0);
    step(&mut runtime, 1);
    let (yaw, velocity) = state(&runtime);
    assert!(yaw < 0.0 && velocity.y > 1.0 && velocity.z < 0.0);
    let full = runtime
        .world
        .get::<CharacterController>(player)
        .unwrap()
        .move_speed;
    assert!(
        (velocity.z + full * 0.5).abs() < 0.05,
        "half a push: {velocity:?}"
    );
    runtime.input.disconnect_pad(0);
    step(&mut runtime, 60);
    assert_eq!(state(&runtime).1.z, 0.0);
    assert_eq!(runtime.input.problem(), None);
}

#[test]
fn reverb_zone_undo_and_pak() {
    let tmp = TempDir::new("reverb");
    let mut editor = open_editor(&tmp.0);
    editor.camera.target = DVec3::new(300.0, 40.0, 300.0);
    let hall = editor.add_object("hall").unwrap();
    let zone = |editor: &EditorState| {
        let world = &editor.edit_runtime.world;
        world.get::<ReverbZone>(hall).copied()
    };
    let made = zone(&editor).unwrap();
    assert!(made.size.z > 15.0);
    let change = |field: &str, value: &str| {
        let i = hall.index;
        format!(
            r#"{{"entity":{i},"component":"audio.reverb_zone","field":"{field}","value":{value}}}"#
        )
    };
    call_ok(&mut editor, "entity.patch", &change("falloff", "5"));
    // What is too much becomes as much as possible.
    call_ok(&mut editor, "entity.patch", &change("size", "[50,8,20]"));
    let changed = ReverbZone {
        falloff: 5.0,
        size: Vec3::new(20.0, 8.0, 20.0),
        ..made
    };
    assert_eq!(zone(&editor), Some(changed));
    call_ok(&mut editor, "editor.undo", "{}");
    call_ok(&mut editor, "editor.undo", "{}");
    assert_eq!(zone(&editor), Some(made));
    editor.undo().unwrap();
    assert_eq!(zone(&editor), None);
    for _ in 0..3 {
        call_ok(&mut editor, "editor.redo", "{}");
    }
    assert_eq!(zone(&editor), Some(changed));

    let world = &editor.edit_runtime.world;
    let at = world.get::<TransformComponent>(hall).unwrap().position;
    call_ok(&mut editor, "scene.save", "{}");
    drop(editor);
    let mut editor = open_editor(&tmp.0);
    let room = |world: &World, off: f64| room_at(world, at + DVec3::new(off, 0.0, 0.0));
    let inside = Some(changed.room());
    assert_eq!(room(&editor.edit_runtime.world, 9.0), inside);
    call_ok(&mut editor, "project.pack", "{}");
    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(editor.pak_path());
    let runtime = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    assert_eq!(room(&runtime.world, 9.0), inside);
    assert!(room(&runtime.world, 13.0).unwrap().wet < changed.wet);
    assert_eq!(room(&runtime.world, 15.5), None);
}

#[test]
fn a_game_is_not_packed_without_its_long_sounds() {
    let tmp = TempDir::new("long_sound");
    let mut editor = open_editor(&tmp.0);
    patch(
        &mut editor,
        "Wind",
        "audio.source",
        "clip",
        "sounds/song.wav",
    );
    let reply = call(&mut editor, "project.pack", "{}");
    assert!(reply.contains("sounds/song.wav") && reply.contains("Wind"));
    assert!(reply.contains("no such file"), "{reply}");
    let clip = AudioClip {
        sample_rate: 8_000,
        channels: 1,
        samples: vec![0.1; 8_000 * 12],
    };
    let file = encode_wav_pcm16(&clip);
    let path = tmp.0.join("assets/sounds/song.wav");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Cut off, so that the end would be missing.
    fs::write(&path, &file[..file.len() / 2]).unwrap();
    let reply = call(&mut editor, "project.pack", "{}");
    assert!(reply.contains("truncated"), "{reply}");
    fs::write(&path, &file).unwrap();
    call_ok(&mut editor, "project.pack", "{}");
}

#[test]
fn the_sandbox_has_wind_an_echo_and_a_hidden_chime() {
    let tmp = TempDir::new("wind");
    let mut editor = open_editor(&tmp.0);
    call_ok(&mut editor, "project.pack", "{}");
    let reader = v2_assets::PakReader::open(editor.pak_path()).unwrap();
    let wind = format!("assets/{}", v2_sandbox_game::WIND);
    let size = reader.stream(&wind).unwrap().len();
    assert!(size > 100_000 && size < 2 << 20, "{size}");

    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(editor.pak_path());
    let mut game = SandboxGame;
    let mut runtime = load_game(&mut ctx, &mut game, &source).unwrap();
    let player = named(&runtime.world, "Player");
    let chime = named(&runtime.world, "ArchChime");
    let hear = |runtime: &mut EngineRuntime, ctx: &mut EngineContext, at: DVec3| {
        let tr = runtime.world.get_mut::<TransformComponent>(player);
        tr.unwrap().position = at;
        runtime.step(ctx, &mut SandboxGame, 1.0 / 60.0);
        let mut out = vec![0.0; 2 * 735];
        let mut mixer = runtime.audio.mixer.lock().unwrap();
        mixer.render_stereo(&mut out);
        assert!(out.iter().any(|&x| x != 0.0));
        let gain = runtime.world.get::<Occlusion>(chime).map(|o| o.0);
        (gain, room_at(&runtime.world, at).is_some())
    };
    let start = DVec3::new(0.5, 7.6, 7.2);
    assert_eq!(hear(&mut runtime, &mut ctx, start), (None, false));
    let mixer = runtime.audio.mixer.lock().unwrap();
    assert!(!mixer.clip(v2_sandbox_game::WIND).unwrap().is_loaded());
    drop(mixer);
    let (gain, has_echo) = hear(&mut runtime, &mut ctx, DVec3::new(-3.5, 9.7, -9.5));
    assert!(
        gain.unwrap() < 0.2 && has_echo,
        "behind the pillar {gain:?}"
    );
    let (gain, has_echo) = hear(&mut runtime, &mut ctx, DVec3::new(0.5, 9.9, -13.5));
    assert!(gain.unwrap() == 1.0 && has_echo, "in sight {gain:?}");
    assert_eq!(ctx.asset_error(), None);
}

const PAGE: &str = "text/page.json";
const FONT: &str = "fonts/blocks.ttf";

/// A project whose scene has a text in a font of its own, in two languages, and a button that
/// asks a switch to put a lamp out.
fn write_page(project: &Path) -> EditorState {
    let assets = project.join("assets");
    fs::create_dir_all(assets.join("text")).unwrap();
    fs::create_dir_all(assets.join("fonts")).unwrap();
    let table = r#"{"default":"en","strings":{"off":{"en":"Off {n}","ru":"Выкл {n}"}}}"#;
    fs::write(assets.join(PAGE), table).unwrap();
    let font = fonts::TestFont::blocks("Ofabc Вык", 600);
    fs::write(assets.join(FONT), font.build()).unwrap();
    let mut state = open_editor(project);
    let spawn = |state: &mut EditorState, components: &str| {
        let args = format!(r#"{{"components":{components}}}"#);
        call_ok(state, "entity.spawn", &args);
    };
    spawn(
        &mut state,
        r#"{"core.name":{"value":"Lamp"},"scene.group":{"name":"lamp"},"core.transform":{}}"#,
    );
    spawn(
        &mut state,
        r#"{"core.name":{"value":"Off"},
            "ui.element":{"x":0.1,"y":0.1,"w":0.4,"h":0.2,"action":"off","color":[0.1,0.2,0.4,1]},
            "ui.text":{"content":"abc","font":"fonts/blocks.ttf","size":22},
            "ui.localized_text":{"key":"off","args":[{"name":"n","value":"7"}]},
            "scene.switch":{"disable":["lamp"]}}"#,
    );
    // The first object with a locale counts, and that is the one of the sandbox.
    set(
        &mut state,
        "Language",
        "ui.locale.table",
        &format!("\"{PAGE}\""),
    );
    state
}

#[test]
fn a_user_interface_plays_the_same_from_its_pak() {
    let tmp = TempDir::new("ui_pak");
    let mut state = write_page(&tmp.0);
    // The texts of the sandbox are in another table now.
    let error = call(&mut state, "project.pack", "{}");
    assert!(
        error.contains(PAGE) && error.contains("has no text"),
        "{error}"
    );
    let world = &state.edit_runtime.world;
    let others = world.iter::<LocalizedText>();
    let others = others.filter(|(_, t)| t.key != "off").map(|(e, _)| e.index);
    for index in others.collect::<Vec<_>>() {
        let args = format!(r#"{{"entity":{index},"component":"ui.localized_text"}}"#);
        call_ok(&mut state, "component.remove", &args);
    }
    // Undo, redo and the file keep all of it.
    let text = |state: &EditorState| {
        let runtime = &state.edit_runtime;
        let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &state.ctx.types);
        scene.to_json().unwrap()
    };
    let before = text(&state);
    set(&mut state, "Off", "ui.text.size", "30");
    let changed = text(&state);
    assert_ne!(changed, before);
    call_ok(&mut state, "editor.undo", "{}");
    assert!(text(&state) == before);
    call_ok(&mut state, "editor.redo", "{}");
    call_ok(&mut state, "scene.save", "{}");
    call_ok(&mut state, "scene.load", "{}");
    assert!(text(&state) == changed);

    let pak = state.pak_path();
    call_ok(&mut state, "project.pack", "{}");
    state.enter_play(&mut SandboxGame).unwrap();
    let mut played = state.play_runtime.take().unwrap();
    let run = |ctx: &mut EngineContext, runtime: &mut EngineRuntime| {
        let mut game = SandboxGame;
        let (w, h) = (480, 270);
        runtime.input.viewport_size = Vec2::new(w as f32, h as f32);
        let lamp = named(&runtime.world, "Lamp");
        let mut seen = Vec::new();
        for (step, language) in ["", "ru", ""].into_iter().enumerate() {
            let locale = named(&runtime.world, "Language");
            let locale = runtime.world.get_mut::<Locale>(locale).unwrap();
            locale.language = language.into();
            runtime.input.on_pointer(Vec2::new(60.0, 40.0));
            runtime.input.on_button(MouseBtn::Left, step == 1);
            runtime.step(ctx, &mut game, runtime.clock.fixed_dt);
            runtime.input.end_step();
            let ui = runtime.draw_ui(ctx, None, w, h);
            assert_eq!(ctx.asset_error(), None);
            // The clock of the HUD is left out: it shows how long the picture took.
            let (pixels, _) = capture_frame(ctx, runtime, None, w, h).unwrap();
            let is_off = runtime.world.has::<v2_ecs::Inactive>(lamp);
            let shapes: Vec<_> = ui.vertices.iter().map(|v| (v.pos, v.uv, v.color)).collect();
            seen.push((is_off, shapes, pixels));
        }
        seen
    };
    let expected = run(&mut state.ctx, &mut played);
    assert_eq!(
        expected.iter().map(|s| s.0).collect::<Vec<_>>(),
        [false, false, true]
    );
    assert!(expected[0].1 != expected[1].1, "the languages look alike");
    drop(state);
    fs::remove_dir_all(tmp.0.join("assets")).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &GameSource::Pak(pak)).unwrap();
    assert!(run(&mut ctx, &mut runtime) == expected);
}

#[test]
fn broken_texts_block_packing() {
    let tmp = TempDir::new("ui_errors");
    let mut state = write_page(&tmp.0);
    let words = format!("\"{}\"", v2_sandbox_game::WORDS);
    set(&mut state, "Language", "ui.locale.table", &words);
    let error = call(&mut state, "project.pack", "{}");
    assert!(
        error.contains("has no text `off`, which `Off` shows"),
        "{error}"
    );
    set(&mut state, "Off", "ui.localized_text.key", "\"menu.start\"");
    call_ok(&mut state, "project.pack", "{}");
    set(&mut state, "Off", "ui.text.content", "\"漢\"");
    let error = call(&mut state, "project.pack", "{}");
    assert!(
        error.contains("no font of `Off` has the letter `漢`"),
        "{error}"
    );
    set(&mut state, "Off", "ui.text.content", "\"\"");
    set(&mut state, "Off", "ui.text.font", "\"fonts/gone.ttf\"");
    let error = call(&mut state, "project.pack", "{}");
    assert!(
        error.contains("fonts/gone.ttf") && error.contains("`Off`"),
        "{error}"
    );
    fs::write(tmp.0.join("assets/fonts/gone.ttf"), b"no font").unwrap();
    let error = call(&mut state, "project.pack", "{}");
    assert!(error.contains("fonts/gone.ttf"), "{error}");
    set(&mut state, "Off", "ui.text.font", &format!("\"{FONT}\""));
    call_ok(&mut state, "project.pack", "{}");
    let foreign = r#"{"default":"en","strings":{"off":{"en":"Off","ja":"漢"}}}"#;
    fs::write(tmp.0.join("assets").join(PAGE), foreign).unwrap();
    let others = state.edit_runtime.world.iter::<LocalizedText>();
    let others = others.filter(|(_, t)| t.key != "menu.start");
    let others: Vec<_> = others.map(|(e, _)| e).collect();
    for e in others {
        state.edit_runtime.world.remove::<LocalizedText>(e);
    }
    set(
        &mut state,
        "Language",
        "ui.locale.table",
        &format!("\"{PAGE}\""),
    );
    let shown: Vec<_> = {
        let texts = state.edit_runtime.world.iter::<LocalizedText>();
        texts.map(|(e, _)| e).collect()
    };
    for e in shown {
        state
            .edit_runtime
            .world
            .insert(e, LocalizedText::new("off"));
    }
    let error = call(&mut state, "project.pack", "{}");
    assert!(error.contains("has the letter `漢`"), "{error}");
    let broken = r#"{"default":"en","strings":{"a":{"en":"{when:date}"}}}"#;
    fs::write(tmp.0.join("assets").join(PAGE), broken).unwrap();
    set(
        &mut state,
        "Language",
        "ui.locale.table",
        &format!("\"{PAGE}\""),
    );
    let error = call(&mut state, "project.pack", "{}");
    assert!(error.contains(PAGE) && error.contains("key `a`"), "{error}");
}

#[test]
fn the_sandbox_is_played_with_its_menu() {
    let tmp = TempDir::new("ui_menu");
    let mut state = open_editor(&tmp.0);
    let click = |state: &mut EditorState, action: &str| {
        let reply = call(state, "ui.click", &format!(r#"{{"action":"{action}"}}"#));
        call_ok(state, "editor.step", "{}");
        reply
    };
    let error = call(&mut state, "ui.click", r#"{"action":"menu"}"#);
    assert!(error.contains("editor.play"), "{error}");
    call_ok(&mut state, "editor.play", "{}");
    let value = |state: &EditorState, name: &str| {
        let world = &state.play_runtime.as_ref().unwrap().world;
        world
            .get::<UiControl>(named(world, name))
            .map(|c| c.checked)
    };
    assert!(click(&mut state, "nothing").contains("no element"));
    // It is closed, so nothing in it can be clicked.
    assert!(click(&mut state, "language_ru").contains("not on the screen"));
    assert!(!click(&mut state, "menu").contains("error"));
    assert!(!click(&mut state, "language_ru").contains("error"));
    call_ok(&mut state, "editor.step", "{}");
    assert_eq!(
        ["language_en", "language_ru"].map(|n| value(&state, n)),
        [Some(false), Some(true)]
    );
    let world = &state.play_runtime.as_ref().unwrap().world;
    assert_eq!(Locale::of(world).unwrap().language, "ru");
    let slot = named(world, "slot_2");
    let color = world.get::<UiElement>(slot).unwrap().color;
    let reply = click(&mut state, "slot_2");
    assert!(!reply.contains("error"), "{reply}");
    let world = &state.play_runtime.as_ref().unwrap().world;
    assert_ne!(world.get::<UiElement>(slot).unwrap().color, color);
    let start = named(world, "Start").index;
    call_ok(&mut state, "ui.click", &format!(r#"{{"entity":{start}}}"#));
    call_ok(&mut state, "editor.step", "{}");
    assert!(click(&mut state, "language_ru").contains("not on the screen"));
    // Of several with one action it is the one that can be clicked, whichever came first.
    let world = &mut state.play_runtime.as_mut().unwrap().world;
    let shown = world.spawn();
    let twin = UiElement::new(0.4, 0.4, 0.2, 0.2).acting("language_ru");
    world.insert(
        shown,
        UiElement {
            layer: 1000,
            ..twin
        },
    );
    let reply = click(&mut state, "language_ru");
    assert!(
        reply.contains(&format!("{}", shown.index)) && !reply.contains("error"),
        "{reply}"
    );
}
