//! Scene editing driven the way a user does it: pointer positions and keys on rendered frames.

use v2_ecs::{Entity, Name, TransformComponent, World};
use v2_editor::{EditorMode, EditorState, KeyCode, Tool};
use v2_math::{IVec3, Vec2, Vec3};
use v2_physics::{Joint, JointKind, RigidBody};
use v2_runtime::{EngineContext, GamePlugin, InputState, MouseBtn};
use v2_world::{BlockId, VoxelWorld};

const SIZE: (u32, u32) = (1280, 720);
/// Viewport rectangle at `SIZE`: x, y, width, height.
const VIEWPORT: [f32; 4] = [220.0, 40.0, 720.0, 656.0];

const ADD: Vec2 = Vec2::new(39.0, 88.0);
const ADD_CUBE: Vec2 = Vec2::new(59.0, 118.0);
const COPY: Vec2 = Vec2::new(73.0, 88.0);
const JOIN: Vec2 = Vec2::new(121.0, 88.0);
const INSPECTOR: Vec2 = Vec2::new(1000.0, 400.0);
const DELETE: Vec2 = Vec2::new(173.0, 88.0);

/// A flat stone floor with its top at y = 1 and a single object high above it.
struct Flat;

impl GamePlugin for Flat {
    fn name(&self) -> &'static str {
        "Flat"
    }

    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        *voxels = VoxelWorld::new();
        for x in -14..14 {
            for z in -14..14 {
                voxels.set_block(IVec3::new(x, 0, z), BlockId::STONE);
            }
        }
        let e = world.spawn();
        world.insert(e, Name::new("Marker"));
    }

    fn fixed_update(&mut self, _: &mut World, _: &mut VoxelWorld, _: &InputState, _: f32) {}
}

struct User {
    editor: EditorState,
}

impl User {
    fn new() -> Self {
        let ctx = EngineContext::new_headless().unwrap();
        let editor = EditorState::new(ctx, &mut Flat).unwrap();
        let mut user = Self { editor };
        user.frame();
        user
    }

    fn frame(&mut self) -> Vec<u8> {
        self.editor.capture(&mut Flat, SIZE.0, SIZE.1).unwrap()
    }

    fn move_to(&mut self, p: Vec2) {
        self.editor.pointer_moved(p);
        self.frame();
    }

    fn button(&mut self, pressed: bool) {
        self.editor.pointer_button(MouseBtn::Left, pressed);
        self.frame();
    }

    fn click(&mut self, p: Vec2) {
        self.drag(&[p]);
    }

    fn drag(&mut self, points: &[Vec2]) {
        self.move_to(points[0]);
        self.button(true);
        for &p in &points[1..] {
            self.move_to(p);
        }
        self.button(false);
    }

    fn key(&mut self, code: KeyCode, text: Option<&str>) {
        self.editor.key(code, true, text, &mut Flat);
        self.editor.key(code, false, None, &mut Flat);
        self.frame();
    }

    fn press(&mut self, code: KeyCode) {
        self.key(code, None);
    }

    fn pick_block(&mut self, id: BlockId) {
        self.click(Vec2::new(60.0, 471.0 + 23.0 * id.0 as f32));
        assert_eq!(self.editor.tool, Tool::Brush(id));
    }

    /// Window position of a world point.
    fn at(&self, p: Vec3) -> Vec2 {
        let camera = self.editor.camera;
        let to = p - camera.position().as_vec3();
        let r = camera.rotation();
        let along = |axis: Vec3| to.dot(r.rotate_vec3(axis));
        let depth = along(Vec3::new(0.0, 0.0, -1.0));
        let half_h = (camera.fov_deg.to_radians() * 0.5).tan();
        let [x, y, w, h] = VIEWPORT;
        let scale = h * 0.5 / half_h / depth;
        Vec2::new(
            x + w * 0.5 + along(Vec3::X) * scale,
            y + h * 0.5 - along(Vec3::Y) * scale,
        )
    }

    /// Middle of the floor face at this column.
    fn floor(&self, x: i32, z: i32) -> Vec2 {
        self.at(Vec3::new(x as f32 + 0.5, 1.0, z as f32 + 0.5))
    }

    fn block(&self, x: i32, y: i32, z: i32) -> BlockId {
        let voxels = &self.editor.edit_runtime.voxels;
        voxels.get_block(IVec3::new(x, y, z))
    }

    fn row(&self, xs: std::ops::RangeInclusive<i32>, y: i32, z: i32) -> Vec<BlockId> {
        xs.map(|x| self.block(x, y, z)).collect()
    }

    fn names(&self) -> Vec<String> {
        let world = &self.editor.edit_runtime.world;
        let mut names: Vec<_> = world.iter::<Name>().map(|(_, n)| n.value.clone()).collect();
        names.sort();
        names
    }

    fn joint(&self, e: Entity) -> Option<&Joint> {
        self.editor.edit_runtime.world.get::<Joint>(e)
    }

    fn position(&self, e: Entity) -> Vec3 {
        let world = &self.editor.edit_runtime.world;
        world
            .get::<TransformComponent>(e)
            .unwrap()
            .position
            .as_vec3()
    }
}

#[test]
fn objects_are_created_copied_and_deleted_with_undo() {
    let mut user = User::new();
    user.click(ADD);
    user.click(ADD_CUBE);
    let cube = user.editor.selected.unwrap();
    assert_eq!(user.names(), ["Cube", "Marker"]);
    assert_eq!(user.position(cube).y, 1.5, "stands on the floor");

    // The new object is where the camera looks and can be picked there.
    user.click(Vec2::new(39.0, 116.0)); // first row of the object list
    assert_ne!(user.editor.selected, Some(cube));
    user.click(user.at(user.position(cube)));
    assert_eq!(user.editor.selected, Some(cube));

    user.editor.modifiers(false, true);
    user.press(KeyCode::KeyD);
    user.editor.modifiers(false, false);
    let copy = user.editor.selected.unwrap();
    assert_eq!(user.names(), ["Cube", "Cube 2", "Marker"]);
    assert_eq!(user.position(copy).x - user.position(cube).x, 1.0);

    user.click(COPY);
    assert_eq!(user.names(), ["Cube", "Cube 2", "Cube 3", "Marker"]);
    user.click(DELETE);
    assert_eq!(user.editor.selected, None);
    user.editor.select(Some(cube));
    user.press(KeyCode::Delete);
    assert_eq!(user.names(), ["Cube 2", "Marker"]);

    // Back to the start and forward again; handles stay the same all the way.
    user.press(KeyCode::KeyZ);
    assert_eq!(user.editor.selected, Some(cube));
    for _ in 0..4 {
        user.press(KeyCode::KeyZ);
    }
    assert_eq!(user.names(), ["Marker"]);
    assert_eq!(user.editor.bus.undo_len(), 0);
    for _ in 0..5 {
        user.press(KeyCode::KeyY);
    }
    assert_eq!(user.names(), ["Cube 2", "Marker"]);
    assert!(user.editor.edit_runtime.world.is_alive(copy));
    assert!(!user.editor.last_status.contains("ERROR"));
}

#[test]
fn brush_stroke_is_one_undo_step() {
    use BlockId as B;
    let mut user = User::new();
    let undo_len = |user: &User| user.editor.bus.undo_len();
    user.pick_block(B::BRICK);

    // The cell under the pointer is highlighted before anything is painted.
    user.move_to(Vec2::new(600.0, 5.0));
    let idle = user.frame();
    user.move_to(user.floor(-3, 2));
    assert_ne!(user.frame(), idle);
    assert_eq!(user.block(-3, 1, 2), B::AIR);

    // A fast drag with only two pointer positions leaves no gaps and stays in one layer.
    user.drag(&[user.floor(-3, 2), user.floor(3, 2), user.floor(0, 2)]);
    assert_eq!(user.row(-4..=4, 1, 2), {
        let mut row = vec![B::BRICK; 9];
        row[0] = B::AIR;
        row[8] = B::AIR;
        row
    });
    assert!(user.row(-4..=4, 2, 2).iter().all(|&b| b == B::AIR));
    assert_eq!(undo_len(&user), 1);

    // The next stroke starts on top of what was built, and is a separate step.
    user.click(user.at(Vec3::new(0.5, 2.0, 2.5)));
    assert_eq!(user.block(0, 2, 2), B::BRICK);
    assert_eq!(undo_len(&user), 2);
    // Clicking a side face builds sideways.
    user.click(user.at(Vec3::new(-1.5, 1.5, 3.0)));
    assert_eq!(user.block(-2, 1, 3), B::BRICK);
    assert_eq!(undo_len(&user), 3);

    // Shift erases, and the floor below survives.
    user.editor.modifiers(true, false);
    user.drag(&[
        user.at(Vec3::new(1.5, 2.0, 2.5)),
        user.at(Vec3::new(3.5, 2.0, 2.5)),
    ]);
    user.editor.modifiers(false, false);
    assert_eq!(user.row(1..=3, 1, 2), [B::AIR; 3]);
    assert_eq!(user.row(1..=3, 0, 2), [B::STONE; 3]);

    user.press(KeyCode::KeyZ);
    assert_eq!(user.row(1..=3, 1, 2), [B::BRICK; 3]);
    for _ in 0..3 {
        user.press(KeyCode::KeyZ);
    }
    assert!(user.row(-4..=4, 1, 2).iter().all(|&b| b == B::AIR));
    user.press(KeyCode::KeyY);
    assert_eq!(user.row(-3..=3, 1, 2), [B::BRICK; 7]);

    // Without the brush a click selects and never edits the terrain.
    user.press(KeyCode::Escape);
    assert_eq!(user.editor.tool, Tool::Select);
    user.click(user.floor(-5, 4));
    assert_eq!(user.block(-5, 1, 4), B::AIR);
    assert_eq!(undo_len(&user), 1);
}

#[test]
fn editing_keys_do_not_leak_into_text_fields_or_play() {
    let mut user = User::new();
    let marker = user.editor.selected.unwrap();
    let name = |user: &User| user.names().join(",");

    // Find the name field of the inspector by typing into it.
    let field = (0..30)
        .map(|i| Vec2::new(1180.0, 80.0 + 10.0 * i as f32))
        .find(|&p| {
            user.click(p);
            user.key(KeyCode::KeyZ, Some("z"));
            user.press(KeyCode::Enter);
            name(&user) != "Marker"
        })
        .expect("no editable name in the inspector");
    assert_eq!(name(&user), "Markerz");

    user.click(field);
    user.press(KeyCode::Backspace);
    user.press(KeyCode::Delete);
    user.press(KeyCode::Enter);
    assert_eq!(name(&user), "Marker");
    assert!(user.editor.edit_runtime.world.is_alive(marker));

    // Play works on a copy: neither keys nor the inspector reach the scene or its history.
    let history = user.editor.bus.undo_len();
    user.press(KeyCode::F6);
    assert_eq!(user.editor.mode, EditorMode::Play);
    user.press(KeyCode::Delete);
    user.press(KeyCode::KeyZ);
    user.click(field);
    user.key(KeyCode::KeyQ, Some("q"));
    user.press(KeyCode::Enter);
    let play = user.editor.active_runtime();
    assert_eq!(play.world.iter::<Name>().next().unwrap().1.value, "Markerq");
    user.press(KeyCode::F6);
    assert_eq!(name(&user), "Marker");
    assert_eq!(user.editor.bus.undo_len(), history);
    assert_eq!(user.editor.selected, Some(marker));
}

#[test]
fn a_body_is_made_and_joined_by_hand() {
    let mut user = User::new();
    user.click(ADD);
    user.click(ADD_CUBE);
    let cube = user.editor.selected.unwrap();

    // Nothing can move yet, so a joint is refused and says why.
    let ground = user.floor(-2, -10);
    let hinge = Vec2::new(58.0, 145.0);
    user.click(JOIN);
    user.click(hinge);
    user.click(ground);
    assert!(user.editor.last_status.contains("RigidBody"));
    user.press(KeyCode::Escape);

    user.click(Vec2::new(957.0, 640.0)); // is_static
    user.click(Vec2::new(1110.0, 669.0)); // Add component
    let types = &user.editor.ctx.types;
    let world = &user.editor.edit_runtime.world;
    let present = world.component_ids_for(types, cube);
    let offered: Vec<_> = types
        .all_infos()
        .filter(|i| i.kind == v2_ecs::ValueKind::Struct)
        .map(|i| i.id)
        .filter(|id| !present.contains(id))
        .collect();
    let from_end = offered
        .iter()
        .rev()
        .position(|&id| id == "physics.rigid_body")
        .unwrap();
    assert!(!offered.contains(&"audio.bus"), "a field type");
    user.move_to(INSPECTOR);
    user.editor.scroll(-100.0);
    user.frame();
    user.click(Vec2::new(1110.0, 672.0 - 28.0 * from_end as f32));
    let world = &user.editor.edit_runtime.world;
    assert!(world.has::<RigidBody>(cube));

    user.click(JOIN);
    user.click(hinge);
    user.click(ground);
    let joint = *user.joint(cube).unwrap();
    assert_eq!((joint.kind, joint.to_world), (JointKind::Hinge, true));
    let pivot = joint.target_anchor.as_vec3();
    assert!((pivot - Vec3::new(-1.5, 1.0, -9.5)).length() < 0.05);
    assert_eq!(user.editor.tool, Tool::Select);
    // Scrolled so that the joint starts at the top.
    let to_joint = -614.0 / 24.0;
    user.move_to(INSPECTOR);
    user.editor.scroll(200.0);
    user.editor.scroll(to_joint);
    user.frame();
    user.click(Vec2::new(1260.0, 78.0)); // next kind
    assert_eq!(user.joint(cube).unwrap().kind, JointKind::Distance);
    user.press(KeyCode::KeyZ);
    assert_eq!(user.joint(cube), Some(&joint));

    // A copy keeps its place instead of being pulled to the original.
    user.click(COPY);
    let copy = user.editor.selected.unwrap();
    let moved = user.joint(copy).unwrap().target_anchor - joint.target_anchor;
    assert_eq!(moved.as_vec3(), Vec3::X);
    user.press(KeyCode::KeyZ);

    user.editor.select(Some(cube));
    user.move_to(INSPECTOR);
    user.editor.scroll(to_joint);
    user.frame();
    user.click(Vec2::new(1258.0, 537.0)); // cross of RigidBody
    assert!(!user.editor.edit_runtime.world.has::<RigidBody>(cube));
    user.press(KeyCode::KeyZ);
    assert!(user.editor.edit_runtime.world.has::<RigidBody>(cube));

    // Play swings it around the pivot when it is pushed.
    let world = &mut user.editor.edit_runtime.world;
    world.get_mut::<RigidBody>(cube).unwrap().velocity = Vec3::new(4.0, 0.0, -3.0);
    user.press(KeyCode::F6);
    for _ in 0..20 {
        user.editor.step_once(&mut Flat);
    }
    let played = &user.editor.active_runtime().world;
    let (e, _) = played.iter::<Joint>().next().unwrap();
    let at = played.get::<TransformComponent>(e).unwrap().position;
    let arm = |p: Vec3| ((p.x - pivot.x).powi(2) + (p.z - pivot.z).powi(2)).sqrt();
    let start = user.position(cube);
    assert!((at.as_vec3() - start).length() > 0.3, "{at:?}");
    assert!((arm(at.as_vec3()) - arm(start)).abs() < 0.03, "{at:?}");
}
