//! Lights, fog and decals from the Add menu to the packed game.

use std::fs;
use std::path::PathBuf;
use v2_ecs::{
    Decal, Entity, FogVolume, Name, PointLight, SpotLight, TransformComponent, TriggerDecal, World,
};
use v2_editor::{EditorMode, EditorState, KeyCode, McpServer};
use v2_math::{Color, Vec2, Vec3};
use v2_render::encode_png_rgba;
use v2_runtime::{
    EngineContext, EngineRuntime, GameSource, MouseBtn, SceneDocument, capture_frame, load_game,
};
use v2_sandbox_game::SandboxGame;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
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

fn named(world: &World, name: &str) -> Entity {
    let found = world.iter::<Name>().find(|(_, n)| n.value == name);
    found.unwrap_or_else(|| panic!("no {name}")).0
}

fn set(state: &mut EditorState, object: &str, path: &str, value: &str) {
    let e = named(&state.edit_runtime.world, object).index;
    let (component, field) = path.rsplit_once('.').unwrap();
    let args =
        format!(r#"{{"entity":{e},"component":"{component}","field":"{field}","value":{value}}}"#);
    call_ok(state, "entity.patch", &args);
}

const SIZE: (u32, u32) = (1280, 720);
/// Viewport rectangle at `SIZE`: x, y, width, height.
const VIEWPORT: [f32; 4] = [220.0, 40.0, 720.0, 656.0];

fn frame(editor: &mut EditorState) -> Vec<u8> {
    editor.capture(&mut SandboxGame, SIZE.0, SIZE.1).unwrap()
}

fn click(editor: &mut EditorState, x: f32, y: f32) {
    editor.pointer_moved(Vec2::new(x, y));
    for pressed in [true, false] {
        editor.pointer_button(MouseBtn::Left, pressed);
        frame(editor);
    }
}

fn press(editor: &mut EditorState, code: KeyCode) {
    editor.key(code, true, None, &mut SandboxGame);
    editor.key(code, false, None, &mut SandboxGame);
    frame(editor);
}

/// Window position of an object.
fn seen_at(editor: &EditorState, e: Entity) -> Vec2 {
    let camera = editor.camera;
    let world = &editor.edit_runtime.world;
    let at = world.get::<TransformComponent>(e).unwrap().position;
    let to = (at - camera.position()).as_vec3();
    let along = |axis: Vec3| to.dot(camera.rotation().rotate_vec3(axis));
    let [x, y, w, h] = VIEWPORT;
    let scale = h * 0.5 / (camera.fov_deg.to_radians() * 0.5).tan() / along(Vec3::NEG_Z);
    Vec2::new(
        x + w * 0.5 + along(Vec3::X) * scale,
        y + h * 0.5 - along(Vec3::Y) * scale,
    )
}

#[test]
fn lights_fog_and_decals_are_added_by_hand() {
    let dir = TempDir::new("air_by_hand");
    let mut editor = dir.open();
    frame(&mut editor);
    let mut added = Vec::new();
    for (i, name) in ["Point light", "Spot light", "Fog", "Decal"]
        .iter()
        .enumerate()
    {
        let (column, row) = ((16 + i) % 2, (16 + i) / 2);
        click(&mut editor, 39.0, 88.0);
        let undo = editor.bus.undo_len();
        click(
            &mut editor,
            59.0 + 102.0 * column as f32,
            118.0 + 27.0 * row as f32,
        );
        let e = editor.selected.unwrap();
        assert_eq!(editor.bus.undo_len(), undo + 1);
        assert_eq!(named(&editor.edit_runtime.world, name), e);
        added.push(e);
    }
    let [point, spot, fog, decal] = added[..] else {
        panic!("{added:?}");
    };
    let world = &editor.edit_runtime.world;
    assert!(world.has::<PointLight>(point) && world.has::<SpotLight>(spot));
    assert!(world.has::<FogVolume>(fog) && world.has::<Decal>(decal));
    let turned = |e, axis: Vec3| {
        let tr = world.get::<TransformComponent>(e).unwrap();
        tr.rotation.rotate_vec3(axis)
    };
    assert!(turned(spot, Vec3::NEG_Z).y < -0.99, "shines down");
    assert!(turned(decal, Vec3::Z).y > 0.99, "lies on the ground");

    // What has no mesh can be clicked all the same, and is framed.
    let beacon = named(world, "CrystalBeacon");
    for (e, up) in [(point, 9.0), (spot, 9.0), (decal, 6.02)] {
        let world = &mut editor.edit_runtime.world;
        let place = world.get_mut::<TransformComponent>(e).unwrap();
        (place.position.x, place.position.z) = (4.5, 7.0);
        place.position.y = up;
        editor.select(Some(beacon));
        let without = {
            editor
                .edit_runtime
                .world
                .insert(e, v2_ecs::Active { on: false });
            frame(&mut editor)
        };
        editor.edit_runtime.world.remove::<v2_ecs::Active>(e);
        assert!(frame(&mut editor) != without);
        let at = seen_at(&editor, e);
        click(&mut editor, at.x, at.y);
        assert_eq!(editor.selected, Some(e));
        let world = &mut editor.edit_runtime.world;
        world.get_mut::<TransformComponent>(e).unwrap().position.y = 200.0;
    }
    // Fog is clicked where nothing solid stands before it.
    let world = &mut editor.edit_runtime.world;
    let place = world.get_mut::<TransformComponent>(fog).unwrap();
    place.position = v2_math::DVec3::new(-3.0, 13.0, 6.0);
    editor.select(Some(beacon));
    let at = seen_at(&editor, fog);
    click(&mut editor, at.x, at.y);
    assert_eq!(editor.selected, Some(fog));

    // All of it can be taken back and done again.
    while editor.undo().unwrap() {}
    let alive = |editor: &EditorState| {
        let world = &editor.edit_runtime.world;
        added.iter().filter(|&&e| world.is_alive(e)).count()
    };
    assert_eq!(alive(&editor), 0);
    while editor.redo().unwrap() {}
    assert_eq!(alive(&editor), 4);

    // The size of a decal has two rows in the inspector.
    editor.select(Some(decal));
    let size = |editor: &EditorState| {
        let world = &editor.edit_runtime.world;
        world.get::<Decal>(decal).unwrap().size
    };
    frame(&mut editor);
    let inspected = size(&editor);
    click(&mut editor, 1260.0, 138.0);
    let wider = size(&editor);
    assert!(wider.x > inspected.x && wider.y == inspected.y, "{wider:?}");
    click(&mut editor, 1260.0, 160.0);
    assert!(size(&editor).y > inspected.y);
    press(&mut editor, KeyCode::KeyZ);
    assert_eq!(size(&editor), inspected);
    // The age is the business of the game.
    let decal = editor.ctx.types.info("core.decal").unwrap();
    let age = decal.fields.iter().find(|f| f.name == "age").unwrap();
    assert!(age.meta.read_only);
}

#[test]
fn a_decal_without_its_picture_stops_packing() {
    let dir = TempDir::new("air_missing");
    let mut editor = dir.open();
    for (object, path) in [
        ("Scorch", "core.decal.texture"),
        ("BeaconZone", "core.trigger_decal.texture"),
    ] {
        set(&mut editor, object, path, r#""marks/none.png""#);
        let reply = call(&mut editor, "project.pack", "{}");
        assert!(
            reply.contains("marks/none.png") && reply.contains(object),
            "{reply}"
        );
        assert!(!editor.pak_path().exists());
        assert!(editor.undo().unwrap());
    }
    call_ok(&mut editor, "project.pack", "{}");
}

/// What the player sees and the whole world after a while.
fn play(ctx: &mut EngineContext, game: &mut EngineRuntime) -> (String, Vec<u8>) {
    for _ in 0..30 {
        game.step(ctx, &mut SandboxGame, game.clock.fixed_dt);
    }
    let (pixels, stats) = capture_frame(ctx, game, None, 480, 270).unwrap();
    assert_eq!(ctx.asset_error(), None);
    assert!(stats.lights >= 2 && stats.decals >= 2, "{stats:?}");
    let scene = SceneDocument::capture(&game.world, &game.voxels, &ctx.types);
    (scene.to_json().unwrap(), pixels)
}

#[test]
fn lights_fog_and_decals_play_the_same_from_the_pak() {
    let dir = TempDir::new("air_pak");
    let pixels = [255, 40, 200, 255].repeat(16);
    fs::create_dir_all(dir.0.join("assets/marks")).unwrap();
    let png = encode_png_rgba(4, 4, &pixels).unwrap();
    fs::write(dir.0.join("assets/marks/pink.png"), png).unwrap();
    let mut editor = dir.open();
    set(&mut editor, "Lantern", "core.point_light.intensity", "30");
    set(&mut editor, "ArchSpot", "core.spot_light.outer_deg", "45");
    set(&mut editor, "ShoreFog", "core.fog_volume.size", "[20,6,30]");
    set(
        &mut editor,
        "ShoreFog",
        "core.transform.position",
        "[0,8,-12]",
    );
    set(
        &mut editor,
        "SunLight",
        "core.directional_light.shadow_follow",
        "true",
    );
    set(
        &mut editor,
        "Scorch",
        "core.transform.position",
        "[-2,6.03,-1]",
    );
    set(&mut editor, "Scorch", "core.decal.size", "[3,1]");
    set(&mut editor, "Scorch", "core.decal.lifetime", "2");
    let pink = r#""marks/pink.png""#;
    set(
        &mut editor,
        "BeaconZone",
        "core.trigger_decal.texture",
        pink,
    );
    let air =
        r#"{"components":{"core.name":{"value":"Air"},"core.atmosphere":{"fog_density":0.02}}}"#;
    call_ok(&mut editor, "entity.spawn", air);
    set(
        &mut editor,
        "Player",
        "core.transform.position",
        "[-1,7.6,3.2]",
    );
    call_ok(&mut editor, "scene.save", "{}");

    drop(editor);
    let mut editor = dir.open();
    let world = &editor.edit_runtime.world;
    let light = world.get::<PointLight>(named(world, "Lantern")).unwrap();
    assert_eq!(light.intensity, 30.0);
    let scorch = world.get::<Decal>(named(world, "Scorch")).unwrap();
    assert_eq!((scorch.size, scorch.lifetime), (Vec2::new(3.0, 1.0), 2.0));
    call_ok(&mut editor, "project.pack", "{}");
    editor.enter_play(&mut SandboxGame).unwrap();
    let mut game = editor.play_runtime.take().unwrap();
    let expected = play(&mut editor.ctx, &mut game);

    let pak = dir.0.join("shipped.pak");
    fs::rename(editor.pak_path(), &pak).unwrap();
    drop(editor);
    fs::remove_dir_all(dir.0.join("assets")).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(pak);
    let mut shipped = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let actual = play(&mut ctx, &mut shipped);
    assert_eq!(expected.0, actual.0, "world state differs");
    assert!(expected.1 == actual.1, "rendered frame differs");
}

#[test]
fn stop_removes_marks_and_they_are_not_saved() {
    let dir = TempDir::new("air_marks");
    let mut editor = dir.open();
    let decals = |world: &World| world.iter::<Decal>().count();
    let before = decals(&editor.edit_runtime.world);
    set(
        &mut editor,
        "Player",
        "core.transform.position",
        "[-1,7.6,3.2]",
    );
    editor.enter_play(&mut SandboxGame).unwrap();
    for _ in 0..5 {
        editor.step_once(&mut SandboxGame);
    }
    let played = &editor.active_runtime().world;
    assert_eq!(decals(played), before + 1, "the player stands in the zone");
    // Saving in the middle of the game writes the scene as it was edited.
    call_ok(&mut editor, "scene.save", "{}");
    editor.stop_play();
    assert_eq!(editor.mode, EditorMode::Edit);
    assert_eq!(decals(&editor.edit_runtime.world), before);
    drop(editor);
    assert_eq!(decals(&dir.open().edit_runtime.world), before);
}

#[test]
fn templates_of_marks_are_shown_while_editing_only() {
    let dir = TempDir::new("air_templates");
    let mut editor = dir.open();
    let zone = named(&editor.edit_runtime.world, "BeaconZone");
    let decals = |editor: &mut EditorState| {
        frame(editor);
        editor.active_runtime().last_stats.decals
    };
    let shown = decals(&mut editor);
    let world = &mut editor.edit_runtime.world;
    let template = world.remove::<TriggerDecal>(zone).unwrap();
    assert_eq!(decals(&mut editor), shown - 1);
    let red = TriggerDecal {
        color: Color::rgb(1.0, 0.0, 0.0),
        lifetime: 0.5,
        ..template
    };
    editor.edit_runtime.world.insert(zone, red);
    assert_eq!(decals(&mut editor), shown);
    set(
        &mut editor,
        "Player",
        "core.transform.position",
        "[-1,7.6,3.2]",
    );
    // In the game there is only what was left behind, until it is over.
    editor.enter_play(&mut SandboxGame).unwrap();
    editor.mode = EditorMode::Paused;
    editor.eject_camera = true;
    assert_eq!(decals(&mut editor), shown - 1);
    editor.step_once(&mut SandboxGame);
    assert_eq!(decals(&mut editor), shown);
    for _ in 0..35 {
        editor.step_once(&mut SandboxGame);
    }
    assert_eq!(decals(&mut editor), shown - 1);
}
