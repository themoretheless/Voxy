//! Scene editing driven the way a user does it: pointer positions and keys on rendered frames.

use v2_audio::{AudioSource, ReverbZone};
use v2_ecs::{
    DynamicValue, EditorCommand, Entity, MeshRenderer, Name, Parent, Reflect, TransformComponent,
    World,
};
use v2_editor::{EditorMode, EditorState, KeyCode, Tool};
use v2_math::{DVec3, IVec3, Quat, Vec2, Vec3};
use v2_physics::{
    BoxCollider, CharacterController, Joint, JointKind, MeshCollider, RigidBody, SphereCollider,
    Surface, Trigger, body_of, collider_bounds,
};
use v2_runtime::{EngineContext, GamePlugin, InputAction, InputState, MouseBtn};
use v2_ui::game::{ControlKind, UiControl, UiElement, UiLayout, UiText};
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

    /// Colour of the picture at a point of the window.
    fn color_at(picture: &[u8], p: Vec2) -> [i32; 3] {
        let at = 4 * (p.y as usize * SIZE.0 as usize + p.x as usize);
        [0, 1, 2].map(|i| picture[at + i] as i32)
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
        self.click(Vec2::new(60.0, 448.0 + 23.0 * id.0 as f32));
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
fn zones_and_capsules_are_made_by_hand() {
    let mut user = User::new();
    let add = |user: &mut User, x: f32, y: f32| {
        user.click(ADD);
        user.click(Vec2::new(x, y));
        user.editor.selected.unwrap()
    };
    let bounds = |user: &User, e| {
        let world = &user.editor.edit_runtime.world;
        collider_bounds(world, e).unwrap()
    };
    let set = |user: &mut User, cell: IVec3, block: BlockId| {
        user.editor.edit_runtime.voxels.set_block(cell, block);
        user.editor.select(None);
    };
    let zone = add(&mut user, 59.0, 199.0);
    assert_eq!(user.names(), ["Marker", "Trigger"]);
    let volume = bounds(&user, zone);
    assert_eq!((volume.min.y, volume.max.y), (1.0, 3.0), "on the floor");
    let world = &user.editor.edit_runtime.world;
    assert!(world.has::<Trigger>(zone) && !world.has::<MeshRenderer>(zone));
    // The whole of it can be clicked, but not through a wall.
    let near_corner = volume.center() + volume.half_extents() * 0.8;
    let eye = user.editor.camera.position().as_vec3();
    let in_front = near_corner + (eye - near_corner).normalize() * 2.0;
    let in_front = in_front.as_dvec3().floor();
    set(&mut user, in_front, BlockId::STONE);
    user.click(user.at(near_corner));
    assert_eq!(user.editor.selected, None);
    set(&mut user, in_front, BlockId::AIR);
    user.click(user.at(near_corner));
    assert_eq!(user.editor.selected, Some(zone));

    // It takes no room, and what stands in it is picked first.
    let cube = {
        user.click(ADD);
        user.click(ADD_CUBE);
        user.editor.selected.unwrap()
    };
    assert_eq!(user.position(cube).y, 1.5);
    assert!(volume.intersects(bounds(&user, cube)));
    user.editor.select(None);
    user.click(user.at(user.position(cube)));
    assert_eq!(user.editor.selected, Some(cube));
    user.click(user.at(near_corner));
    assert_eq!(user.editor.selected, Some(zone));

    // A capsule stands where there is room for all of it.
    let capsule = add(&mut user, 161.0, 145.0);
    let space = bounds(&user, capsule);
    assert_eq!(space.half_extents(), Vec3::new(0.5, 1.0, 0.5));
    assert_eq!(space.min.y, 1.0, "on the floor");
    assert!(!space.intersects(bounds(&user, cube)));
    // It is drawn as high as it is solid.
    user.editor.select(None);
    let top = user.at(user.position(capsule) + Vec3::new(0.0, 0.85, 0.0));
    let with = User::color_at(&user.frame(), top);
    user.editor.undo().unwrap();
    let without = User::color_at(&user.frame(), top);
    user.editor.redo().unwrap();
    let difference = with.iter().zip(without).map(|(a, b)| (a - b).abs());
    assert!(difference.sum::<i32>() > 60, "{with:?} {without:?}");
    user.click(user.at(user.position(capsule)));
    assert_eq!(user.editor.selected, Some(capsule));
    user.press(KeyCode::Delete);
    let ceiling = space.center().as_dvec3().floor();
    assert_eq!(ceiling.y, 2);
    set(&mut user, ceiling, BlockId::STONE);
    let capsule = add(&mut user, 161.0, 145.0);
    assert_eq!(bounds(&user, capsule).min.y, 3.0, "above the block");

    // The game sees who falls into the zone.
    let world = &mut user.editor.edit_runtime.world;
    world.insert(cube, RigidBody::default());
    let collider = BoxCollider {
        is_static: false,
        ..BoxCollider::default()
    };
    world.insert(cube, collider);
    user.press(KeyCode::F6);
    user.editor.step_once(&mut Flat);
    let played = &user.editor.active_runtime().world;
    let lists = played.iter::<Trigger>().next().unwrap().1;
    let names = |list: &[Entity]| {
        let names = list.iter().map(|&e| played.get::<Name>(e).unwrap());
        names.map(|n| n.value.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&lists.inside), ["Cube"]);
    assert_eq!(names(&lists.entered), ["Cube"]);
}

#[test]
fn zones_are_framed_where_they_are() {
    // Moves a zone and tells how blue or yellow each of its twelve edges is halfway along.
    let edges = |user: &mut User, zone: Entity, position: DVec3| -> [i32; 12] {
        let world = &mut user.editor.edit_runtime.world;
        let tr = world.get_mut::<TransformComponent>(zone).unwrap();
        tr.position = position;
        tr.rotation = Quat::from_rotation_y(0.6);
        tr.scale = Vec3::new(1.5, 1.0, 0.7);
        let tr = *tr;
        let picture = user.frame();
        std::array::from_fn(|i| {
            let side = |bit: usize| if i >> bit & 1 == 0 { 1.0 } else { -1.0 };
            let mut edge = [side(0), side(1), 0.0];
            edge.rotate_right(i / 4);
            let edge = Vec3::new(edge[0], edge[1], edge[2]) * tr.scale;
            let at = user.at(tr.position.as_vec3() + tr.rotation.rotate_vec3(edge));
            let [r, _, b] = User::color_at(&picture, at);
            b - r
        })
    };
    let is_blue = |edges: [i32; 12]| edges.iter().all(|&d| d > 40);
    let is_yellow = |edges: [i32; 12]| edges.iter().all(|&d| d < -40);

    let mut user = User::new();
    let zone = user.editor.add_object("trigger").unwrap();
    let [here, there] = [-2.0, 2.0].map(|x| DVec3::new(x, 4.0, 0.0));
    assert!(is_blue(edges(&mut user, zone, here)));
    user.editor.select(None);
    assert!(is_yellow(edges(&mut user, zone, here)));
    assert!(is_yellow(edges(&mut user, zone, there)));
    let draws = |user: &User| user.editor.edit_runtime.last_stats.mesh_draws;
    let one = draws(&user);

    let other = user.editor.add_object("trigger").unwrap();
    assert!(is_blue(edges(&mut user, other, here)));
    assert!(is_yellow(edges(&mut user, zone, there)));
    // Both have the same colour now, and one of them moves.
    user.editor.select(None);
    assert!(is_yellow(edges(&mut user, other, here)));
    let above = here + DVec3::new(0.0, 1.0, 0.0);
    assert!(is_yellow(edges(&mut user, other, above)));

    // Many of them cost no more than one.
    for _ in 0..50 {
        user.editor.add_object("trigger").unwrap();
    }
    user.editor.select(None);
    user.frame();
    assert_eq!(draws(&user), one);
}

#[test]
fn brush_stroke_is_one_undo_step() {
    use BlockId as B;
    let mut user = User::new();
    let undo_len = |user: &User| user.editor.bus.undo_len();
    user.pick_block(B::BRICK);

    // The cell under the pointer is highlighted before anything is painted.
    let edge = user.at(Vec3::new(-2.5, 2.0, 3.0));
    let is_marked = |user: &mut User| {
        let [r, _, b] = User::color_at(&user.frame(), edge);
        b > r + 40
    };
    user.move_to(Vec2::new(600.0, 5.0));
    assert!(!is_marked(&mut user));
    user.move_to(user.floor(-3, 2));
    assert!(is_marked(&mut user));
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

    user.move_to(INSPECTOR);
    user.editor.scroll(-66.0 / 24.0);
    user.frame();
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
    let to_joint = -680.0 / 24.0;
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

#[test]
fn an_assembly_is_built_moved_copied_and_deleted_as_one() {
    let mut user = User::new();
    let mut cube = |at: Vec3, dynamic: bool| {
        user.click(ADD);
        user.click(ADD_CUBE);
        let e = user.editor.selected.unwrap();
        let world = &mut user.editor.edit_runtime.world;
        world.get_mut::<TransformComponent>(e).unwrap().position = at.as_dvec3();
        if dynamic {
            world.insert(e, RigidBody::default());
            world.get_mut::<BoxCollider>(e).unwrap().is_static = false;
        }
        e
    };
    let body = cube(Vec3::new(0.5, 1.5, 0.5), true);
    let arm = cube(Vec3::new(1.5, 1.5, 0.5), true);
    let tip = cube(Vec3::new(1.5, 2.5, 0.5), false);
    let alone = cube(Vec3::new(-3.5, 1.5, 0.5), false);
    let before = user.editor.bus.undo_len();

    let part_of = Vec2::new(160.0, 172.0);
    let attach = |user: &mut User, e: Entity, to: Vec2| {
        user.editor.select(Some(e));
        user.click(JOIN);
        user.click(part_of);
        assert_eq!(user.editor.tool, Tool::Attach);
        user.click(to);
    };
    // Only something that moves can have parts.
    let at_alone = user.at(Vec3::new(-3.5, 1.5, 1.0));
    attach(&mut user, tip, at_alone);
    assert!(user.editor.last_status.contains("RigidBody"));
    user.press(KeyCode::Escape);
    let at_body = user.at(Vec3::new(0.5, 1.5, 1.0));
    attach(&mut user, arm, at_body);
    assert_eq!(user.editor.tool, Tool::Select);
    let world = &user.editor.edit_runtime.world;
    assert_eq!(world.get::<Parent>(arm).unwrap().entity, body);
    assert!(!world.has::<RigidBody>(arm), "a part has no body");
    let at_arm = user.at(Vec3::new(1.5, 1.5, 1.0));
    attach(&mut user, tip, at_arm);
    assert_eq!(body_of(&user.editor.edit_runtime.world, tip), Some(body));
    let at_tip = user.at(Vec3::new(1.5, 2.5, 1.0));
    attach(&mut user, body, at_tip);
    assert!(user.editor.last_status.contains("part of itself"));
    user.press(KeyCode::Escape);
    assert_eq!(user.editor.bus.undo_len(), before + 2);

    // A drag of the body is one Undo step and takes the parts along.
    let set = |user: &mut User, field: &str, value: DynamicValue| {
        let cmd = EditorCommand::SetField {
            entity: body,
            component_id: "core.transform".into(),
            field: field.into(),
            new_value: value,
            merge_key: Some(7),
        };
        user.editor.apply(cmd).unwrap();
    };
    for x in [1.0, 2.0, 3.0] {
        set(&mut user, "position", DVec3::new(x, 1.5, 0.5).to_dynamic());
    }
    assert_eq!(user.position(tip), Vec3::new(4.0, 2.5, 0.5));
    assert_eq!(user.editor.bus.undo_len(), before + 3);
    let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    set(&mut user, "rotation", quarter.to_dynamic());
    let turned = user.position(tip) - Vec3::new(3.0, 2.5, -0.5);
    assert!(turned.length() < 1e-5, "{turned:?}");
    user.press(KeyCode::KeyZ);
    user.press(KeyCode::KeyZ);
    assert_eq!(user.position(tip), Vec3::new(1.5, 2.5, 0.5));
    assert_eq!(user.position(body), Vec3::new(0.5, 1.5, 0.5));

    // The copy refers to its own parts.
    user.editor.select(Some(body));
    user.click(COPY);
    let copy = user.editor.selected.unwrap();
    let world = &user.editor.edit_runtime.world;
    let copied = world.descendants(copy);
    assert_eq!((copied.len(), world.entities().len()), (2, 8));
    assert!(copied.iter().all(|e| ![arm, tip].contains(e)));
    assert_eq!(user.position(copied[1]), Vec3::new(3.5, 2.5, 0.5), "beside");
    user.press(KeyCode::KeyZ);
    assert_eq!(user.editor.edit_runtime.world.entities().len(), 5);
    user.press(KeyCode::KeyY);
    assert_eq!(user.editor.selected, Some(copy));
    user.press(KeyCode::KeyZ);

    user.editor.select(Some(body));
    user.press(KeyCode::Delete);
    let world = &user.editor.edit_runtime.world;
    assert!(![body, arm, tip].iter().any(|&e| world.is_alive(e)));
    assert!(world.is_alive(alone));
    user.press(KeyCode::KeyZ);
    assert_eq!(user.editor.selected, Some(body));
    let world = &user.editor.edit_runtime.world;
    assert_eq!(world.descendants(body), [arm, tip]);

    // In Play it falls over the heavier side as one body.
    user.press(KeyCode::F6);
    for _ in 0..60 {
        user.editor.step_once(&mut Flat);
    }
    let played = &user.editor.active_runtime().world;
    let pose = |e| played.get::<TransformComponent>(e).unwrap();
    let (offset, _) = pose(body).local_pose(pose(tip));
    assert!((offset - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-4);
}

/// A dynamic cube with another one attached to its right side.
fn body_with_arm(user: &mut User) -> (Entity, Entity) {
    let mut cube = |x: f64| {
        user.editor.add_object("cube").unwrap();
        let e = user.editor.selected.unwrap();
        let world = &mut user.editor.edit_runtime.world;
        world.get_mut::<TransformComponent>(e).unwrap().position = DVec3::new(x, 1.5, 0.5);
        world.get_mut::<BoxCollider>(e).unwrap().is_static = false;
        e
    };
    let (body, arm) = (cube(0.5), cube(1.5));
    let world = &mut user.editor.edit_runtime.world;
    world.insert(body, RigidBody::default());
    user.editor.attach(arm, body).unwrap();
    (body, arm)
}

#[test]
fn inspector_moves_the_parts_too() {
    let mut user = User::new();
    let (body, arm) = body_with_arm(&mut user);
    user.editor.select(Some(body));
    user.frame();
    let xs = |user: &User| (user.position(body).x, user.position(arm).x);
    let built = user.editor.bus.undo_len();

    // Find the plus button of `position.x` by what it does.
    let row = (80..680)
        .step_by(6)
        .find(|&y| {
            user.click(Vec2::new(1260.0, y as f32));
            // The click may also have removed the whole component.
            let world = &user.editor.edit_runtime.world;
            let tr = world.get::<TransformComponent>(body);
            let moved = tr.is_some_and(|tr| tr.position.x != 0.5);
            while user.editor.bus.undo_len() > built {
                user.press(KeyCode::KeyZ);
            }
            moved
        })
        .expect("no position in the inspector") as f32;
    let (field, plus) = (Vec2::new(1180.0, row), Vec2::new(1260.0, row));
    assert_eq!(xs(&user), (0.5, 1.5));

    // Entering the same number changes nothing, but starts the step that the next edit joins.
    user.click(field);
    user.press(KeyCode::Enter);
    assert_eq!(xs(&user), (0.5, 1.5));
    user.click(plus);
    assert_eq!(xs(&user), (0.6, 1.6));
    while user.editor.bus.undo_len() > built {
        user.press(KeyCode::KeyZ);
    }
    assert_eq!(xs(&user), (0.5, 1.5));
}

/// Clicks the plus button in the inspector that has the wanted effect.
fn plus(user: &mut User, wanted: impl Fn(&World) -> bool) {
    let history = user.editor.bus.undo_len();
    user.move_to(INSPECTOR);
    user.editor.scroll(-100.0);
    user.frame();
    // From the button for new components upwards, as what is above moves when something goes.
    let found = (80..656).rev().step_by(6).any(|y| {
        user.click(Vec2::new(1260.0, y as f32));
        let done = wanted(&user.editor.edit_runtime.world);
        while !done && user.editor.bus.undo_len() > history {
            user.press(KeyCode::KeyZ);
        }
        done
    });
    assert!(found, "no such field in the inspector");
}

#[test]
fn a_surface_is_edited_in_the_inspector() {
    let mut user = User::new();
    let e = user.editor.add_object("cube").unwrap();
    let world = &mut user.editor.edit_runtime.world;
    world.insert(e, Surface::default());
    user.frame();
    let bounce = |world: &World| world.get::<Surface>(e).map(|s| s.restitution);
    plus(&mut user, |world| bounce(world) == Some(0.02));
    user.press(KeyCode::KeyZ);
    assert_eq!(bounce(&user.editor.edit_runtime.world), Some(0.0));
}

#[test]
fn assembly_edits_are_refused_or_done_as_a_whole() {
    let mut user = User::new();
    let (body, arm) = body_with_arm(&mut user);
    let post = user.editor.add_object("cube").unwrap();
    let editor = &mut user.editor;
    let at = DVec3::new(2.0, 1.5, 0.5);
    let mut join = |a, b| editor.join(a, b, JointKind::Hinge, at, Vec3::Y);

    // A part is as good as its body, but they cannot be joined to each other.
    join(arm, Some(post)).unwrap();
    join(post, Some(arm)).unwrap();
    join(arm, None).unwrap();
    assert!(
        join(body, Some(arm))
            .unwrap_err()
            .contains("same RigidBody")
    );

    // What cannot become a part says so and stays as it was.
    let world = &mut editor.edit_runtime.world;
    world.insert(post, RigidBody::default());
    let player = world.spawn();
    world.insert(player, TransformComponent::default());
    world.insert(player, CharacterController::default());
    assert!(editor.attach(body, post).unwrap_err().contains("static"));
    assert!(
        editor
            .attach(player, body)
            .unwrap_err()
            .contains("character")
    );
    let world = &mut editor.edit_runtime.world;
    assert!(world.has::<RigidBody>(body) && !world.has::<Parent>(player));
    let (rock, stone) = (world.spawn(), world.spawn());
    for e in [rock, stone] {
        world.insert(e, TransformComponent::default());
        world.insert(e, MeshCollider::default());
    }
    world.insert(stone, SphereCollider::default());
    let refused = editor.attach(rock, body).unwrap_err();
    assert!(refused.contains("cannot move"), "{refused}");
    editor.attach(stone, body).unwrap();
    editor.undo().unwrap();
    let world = &mut editor.edit_runtime.world;
    world.insert(rock, Parent { entity: stone });
    assert!(
        editor
            .attach(stone, body)
            .unwrap_err()
            .contains("cannot move")
    );
    let bare = editor.edit_runtime.world.spawn();
    assert!(editor.attach(bare, body).unwrap_err().contains("transform"));

    // One part that cannot follow stops the whole move.
    let world = &mut editor.edit_runtime.world;
    world.get_mut::<TransformComponent>(arm).unwrap().scale.y = 0.0;
    let set = |x: f64, merge_key| EditorCommand::SetField {
        entity: body,
        component_id: "core.transform".into(),
        field: "position".into(),
        new_value: DVec3::new(x, 1.5, 0.5).to_dynamic(),
        merge_key,
    };
    assert!(editor.apply(set(5.5, None)).is_err());
    assert_eq!(user.position(body).x, 0.5);

    // A drag that starts without moving is still undone for all parts.
    let editor = &mut user.editor;
    let world = &mut editor.edit_runtime.world;
    world.get_mut::<TransformComponent>(arm).unwrap().scale.y = 1.0;
    editor.apply(set(0.5, Some(3))).unwrap();
    editor.apply(set(5.5, Some(3))).unwrap();
    editor.undo().unwrap();
    assert_eq!((user.position(body).x, user.position(arm).x), (0.5, 1.5));
}

#[test]
fn parts_are_listed_below_their_body() {
    let mut user = User::new();
    let (first, second) = body_with_arm(&mut user);
    // The body is younger than its parts.
    let body = user.editor.add_object("cube").unwrap();
    let world = &mut user.editor.edit_runtime.world;
    world.insert(body, RigidBody::default());
    world.get_mut::<BoxCollider>(body).unwrap().is_static = false;
    for e in [first, second, body] {
        world.insert(e, Name::new("MM"));
    }
    user.editor.attach(first, body).unwrap();
    user.editor.attach(second, body).unwrap();

    user.editor.select(None);
    let picture = user.frame();
    let row_y = |row: usize| 116.0 + 23.0 * row as f32;
    let text_start = |row: usize| {
        let is_bright = |x: i32, y: i32| {
            let at = Vec2::new(x as f32, row_y(row) + y as f32);
            User::color_at(&picture, at).iter().sum::<i32>() > 420
        };
        (8..212).find(|&x| (-6..6).any(|y| is_bright(x, y)))
    };
    let [marker, whole, part, last] = [0, 1, 2, 3].map(|row| text_start(row).unwrap());
    assert_eq!(whole, marker);
    assert!(part > whole + 8 && last == part, "{whole} {part} {last}");
    for (row, e) in [(1, body), (2, first), (3, second)] {
        user.click(Vec2::new(60.0, row_y(row)));
        assert_eq!(user.editor.selected, Some(e), "{row}");
    }

    // A part that was let go and taken back stands where it was.
    let let_go = EditorCommand::RemoveComponent {
        entity: first,
        component_id: Parent::type_info().id.into(),
    };
    user.editor.apply(let_go).unwrap();
    user.press(KeyCode::KeyZ);
    let world = &user.editor.edit_runtime.world;
    assert_eq!(world.descendants(body), [first, second]);

    // What comes back is selected as a whole, not by its oldest part.
    user.editor.select(Some(body));
    user.press(KeyCode::Delete);
    user.press(KeyCode::KeyZ);
    assert_eq!(user.editor.selected, Some(body));
}

#[test]
fn a_tool_ends_with_the_selection_it_was_started_for() {
    let mut user = User::new();
    let dir = std::env::temp_dir().join(format!("voxy_v2_tool_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    user.editor.project_dir = dir.clone();
    let [first, second, third] = [-4.0, 0.0, 4.0].map(|x| {
        let e = user.editor.add_object("cube").unwrap();
        let world = &mut user.editor.edit_runtime.world;
        world.insert(
            e,
            TransformComponent::from_position(DVec3::new(x, 1.5, 0.5)),
        );
        world.insert(e, RigidBody::default());
        world.get_mut::<BoxCollider>(e).unwrap().is_static = false;
        e
    });
    let start = |user: &mut User, choice: Vec2, tool: Tool| {
        user.editor.select(Some(second));
        user.click(JOIN);
        user.click(choice);
        assert_eq!(user.editor.tool, tool);
    };
    let (hinge, part_of) = (Vec2::new(58.0, 145.0), Vec2::new(160.0, 172.0));
    let at_third = user.at(user.position(third) + Vec3::new(0.0, 0.0, 0.5));
    let brush = Tool::Brush(BlockId::BRICK);

    // Undo brings back another object and selects it, so a click only selects again.
    user.editor.select(Some(first));
    user.press(KeyCode::Delete);
    start(&mut user, part_of, Tool::Attach);
    user.press(KeyCode::KeyZ);
    assert_eq!(user.editor.selected, Some(first));
    user.click(at_third);
    assert_eq!(user.editor.selected, Some(third));
    assert!(!user.editor.edit_runtime.world.has::<Parent>(first));
    user.pick_block(BlockId::BRICK);
    user.press(KeyCode::KeyY);
    user.press(KeyCode::KeyZ);
    assert_eq!(
        (user.editor.selected, user.editor.tool),
        (Some(first), brush)
    );

    // A copy is selected, too, and is there to be moved, not to be painted at.
    user.click(COPY);
    assert_eq!(user.editor.tool, Tool::Select);
    user.press(KeyCode::KeyZ);

    // So does loading a scene, even when the same object is selected before and after it.
    user.press(KeyCode::F5);
    let load = Vec2::new(SIZE.0 as f32 - 216.0, 20.0);
    start(&mut user, hinge, Tool::Join(JointKind::Hinge));
    user.click(load);
    user.click(at_third);
    let world = &user.editor.edit_runtime.world;
    assert_eq!(world.iter::<Joint>().count(), 0);
    let top = world.entities()[0];
    user.editor.select(Some(top));
    user.editor.tool = Tool::Attach;
    user.click(load);
    assert_eq!(
        (user.editor.selected, user.editor.tool),
        (Some(top), Tool::Select)
    );
    user.pick_block(BlockId::BRICK);
    user.click(load);
    assert_eq!(user.editor.tool, brush);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_asset_error_is_seen_beside_a_long_status() {
    let mut user = User::new();
    let red = |user: &mut User| {
        user.editor.last_status = format!("Saved /{}", "a_deep_folder/".repeat(12));
        let picture = user.frame();
        let bar = (SIZE.1 - 20..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
        bar.filter(|&(x, y)| {
            let [r, g, b] = User::color_at(&picture, Vec2::new(x as f32, y as f32));
            r > g.max(b) + 80
        })
        .count()
    };
    assert_eq!(red(&mut user), 0);
    let cube = user.editor.add_object("cube").unwrap();
    let world = &mut user.editor.edit_runtime.world;
    world.get_mut::<MeshRenderer>(cube).unwrap().mesh = "nope.obj".into();
    user.frame();
    assert!(user.editor.ctx.asset_error().is_some());
    assert!(red(&mut user) > 200);
}

#[test]
fn an_input_action_is_made_by_hand() {
    let mut user = User::new();
    let actions = |user: &User| {
        let world = &user.editor.edit_runtime.world;
        let all = world.iter::<InputAction>();
        all.map(|(_, a)| (a.name.clone(), a.positive.clone()))
            .collect::<Vec<_>>()
    };
    let add = |user: &mut User| {
        user.click(ADD);
        user.click(Vec2::new(59.0, 226.0));
        user.editor.selected.unwrap()
    };
    let e = add(&mut user);
    add(&mut user);
    assert_eq!(user.names(), ["Input action", "Input action 2", "Marker"]);
    let made = actions(&user);
    assert_eq!((&*made[0].0, &*made[1].0), ("action", "action_2"));
    user.press(KeyCode::KeyZ);
    user.editor.select(Some(e));
    user.frame();

    // Type a key into the fields of the inspector until the right one is found.
    let is_set = |user: &User| actions(user)[0].1 == "K";
    let field = (0..40).map(|i| Vec2::new(1180.0, 80.0 + 10.0 * i as f32));
    let found = field.into_iter().any(|p| {
        let steps = user.editor.bus.undo_len();
        user.click(p);
        user.key(KeyCode::KeyK, Some("K"));
        user.press(KeyCode::Enter);
        let done = is_set(&user);
        while !done && user.editor.bus.undo_len() > steps {
            user.editor.undo().unwrap();
        }
        done
    });
    assert!(found, "no field for the keys in the inspector");
    user.press(KeyCode::KeyZ);
    assert!(!is_set(&user));
    user.press(KeyCode::KeyY);
    assert!(is_set(&user));

    user.press(KeyCode::F6);
    user.editor.key(KeyCode::KeyK, true, None, &mut Flat);
    let input = &user.editor.active_runtime().input;
    assert!(input.action("action").pressed);
}

#[test]
fn the_game_gets_the_pointer_of_its_viewport() {
    let mut user = User::new();
    let [x, y, w, h] = VIEWPORT;
    let input = |user: &User| user.editor.active_runtime().input.clone();
    user.move_to(Vec2::new(x + 100.0, y + 50.0));
    user.press(KeyCode::F6);
    assert_eq!(input(&user).viewport_size, Vec2::new(w, h));
    assert_eq!(input(&user).mouse_pos, Vec2::new(100.0, 50.0));
    user.move_to(Vec2::new(x + 130.0, y + 40.0));
    assert_eq!(input(&user).mouse_pos, Vec2::new(130.0, 40.0));
    assert_eq!(input(&user).mouse_delta, Vec2::new(30.0, -10.0));

    // The wheel is for the game, unless the view is the editor's own.
    let camera = user.editor.camera.position();
    user.editor.scroll(2.0);
    assert_eq!(input(&user).scroll_delta, 2.0);
    assert_eq!(user.editor.camera.position(), camera);
    user.editor.eject_camera = true;
    user.editor.scroll(2.0);
    assert_eq!(input(&user).scroll_delta, 2.0);
    assert_ne!(user.editor.camera.position(), camera);

    // A click beside the viewport is not for the game, but letting go is heard everywhere.
    user.button(true);
    assert!(input(&user).mouse_down(MouseBtn::Left));
    user.move_to(INSPECTOR);
    user.button(false);
    assert!(!input(&user).mouse_down(MouseBtn::Left));
    user.editor.step_once(&mut Flat);
    user.click(INSPECTOR);
    assert!(!input(&user).mouse_pressed(MouseBtn::Left));
}

#[test]
fn keys_changed_during_play_stay_out_of_the_scene() {
    let mut user = User::new();
    let jumps = |user: &mut User, code: KeyCode| {
        user.press(code);
        let jump = user.editor.active_runtime().input.action("jump");
        user.editor.step_once(&mut Flat);
        jump.pressed
    };
    user.press(KeyCode::F2);
    assert!(!user.editor.active_runtime().input.panel_open());
    user.press(KeyCode::F6);
    let middle = Vec2::new(
        VIEWPORT[0] + VIEWPORT[2] * 0.5,
        VIEWPORT[1] + VIEWPORT[3] * 0.5,
    );
    let count = |picture: Vec<u8>| {
        let mut dark = 0;
        for i in 0..40 {
            let at = middle + Vec2::new(150.0 - 7.0 * i as f32, 80.0);
            let [r, g, b] = User::color_at(&picture, at);
            dark += (r + g + b < 300) as u32;
        }
        dark
    };
    let without = count(user.frame());
    user.press(KeyCode::F2);
    assert!(user.editor.active_runtime().input.panel_open());
    let with = count(user.frame());
    assert!(with > without + 15, "nothing is drawn: {without} {with}");
    // jump is the first row.
    user.press(KeyCode::Enter);
    user.press(KeyCode::KeyJ);
    user.press(KeyCode::Escape);
    assert_eq!(user.editor.mode, EditorMode::Play);
    assert!(jumps(&mut user, KeyCode::KeyJ));

    let scene = user.editor.edit_runtime.world.iter::<InputAction>().count();
    user.press(KeyCode::F6);
    assert_eq!(scene, 0);
    assert_eq!(user.editor.bus.undo_len(), 0);
    user.press(KeyCode::F6);
    assert!(jumps(&mut user, KeyCode::KeyJ), "the next Play has them");
    assert!(jumps(&mut user, KeyCode::Space));
}

#[test]
fn rooms_and_sounds_are_made_by_hand() {
    let mut user = User::new();
    let add = |user: &mut User, column: f32, row: f32| {
        user.click(ADD);
        user.click(ADD_CUBE + Vec2::new(column * 102.0, row * 27.0));
        user.editor.selected.unwrap()
    };
    let sound = add(&mut user, 1.0, 4.0);
    let source = user.editor.edit_runtime.world.get::<AudioSource>(sound);
    assert!(source.is_some_and(|s| s.playing && s.looping));
    let mut sizes = Vec::new();
    for (column, row, name) in [(0.0, 5.0, "Room"), (1.0, 5.0, "Hall"), (0.0, 6.0, "Cave")] {
        let e = add(&mut user, column, row);
        let world = &user.editor.edit_runtime.world;
        assert_eq!(world.get::<Name>(e).unwrap().value, name);
        assert!(!world.has::<BoxCollider>(e), "nobody bumps into it");
        let zone = *world.get::<ReverbZone>(e).unwrap();
        let floor = world.get::<TransformComponent>(e).unwrap().position.y;
        assert!(
            (floor - 0.5 * zone.size.y as f64 - 1.0).abs() < 1e-3,
            "on the floor"
        );
        sizes.push(zone.room().rt60);
    }
    assert!(
        sizes[0] < 0.5 && sizes[1] > 1.2 && sizes[2] > 2.0,
        "{sizes:?}"
    );
    for _ in 0..4 {
        user.editor.undo().unwrap();
    }
    assert_eq!(user.editor.edit_runtime.world.entities().len(), 1);
}

#[test]
fn a_room_is_framed_with_its_falloff() {
    let mut user = User::new();
    user.editor.camera.distance = 30.0;
    let e = user.editor.add_object("room").unwrap();
    // The frame of the selection goes around everything else.
    user.editor.select(None);
    let world = |user: &mut User, change: &dyn Fn(&mut World)| {
        let before = user.frame();
        change(&mut user.editor.edit_runtime.world);
        let after = user.frame();
        // Below the picture there is a line with times.
        let view = 4 * SIZE.0 as usize * (VIEWPORT[1] + VIEWPORT[3]) as usize;
        let points = before[..view].chunks(4).zip(after[..view].chunks(4));
        points.filter(|(a, b)| a != b).count()
    };
    let falloff = |width: f32| {
        move |world: &mut World| world.get_mut::<ReverbZone>(e).unwrap().falloff = width
    };
    let outer = world(&mut user, &falloff(0.0));
    assert!(outer > 300, "{outer}");
    let turned = world(&mut user, &|world| {
        let tr = world.get_mut::<TransformComponent>(e).unwrap();
        tr.rotation = Quat::from_rotation_y(0.7);
    });
    assert!(turned > 300, "{turned}");
    // The scale of the object does not count.
    let scaled = world(&mut user, &|world| {
        let tr = world.get_mut::<TransformComponent>(e).unwrap();
        tr.scale = Vec3::splat(3.0);
    });
    assert_eq!(scaled, 0);
    user.editor.select(Some(e));
    world(&mut user, &falloff(4.0));
    assert!(world(&mut user, &falloff(0.0)) > 300, "also when selected");
}

#[test]
fn tools_start_the_game_in_silence() {
    let mut user = User::new();
    user.editor.enter_play(&mut Flat).unwrap();
    user.frame();
    user.editor.step_once(&mut Flat);
    assert!(!user.editor.active_runtime().audio.is_live());
}

/// Window position of a share of the viewport.
fn in_view(x: f32, y: f32) -> Vec2 {
    let [left, top, w, h] = VIEWPORT;
    Vec2::new(left + x * w, top + y * h)
}

fn element(user: &User, e: Entity) -> [f32; 4] {
    let world = &user.editor.edit_runtime.world;
    let e = world.get::<UiElement>(e).unwrap();
    [e.x, e.y, e.w, e.h].map(|v| (v * 1000.0).round() / 1000.0)
}

#[test]
fn a_user_interface_is_made_by_hand() {
    let mut user = User::new();
    // The last entry of the menu opens the elements.
    let add = |user: &mut User, i: usize| {
        let place = |i: usize| Vec2::new((i % 2) as f32 * 102.0, (i / 2) as f32 * 27.0);
        user.click(ADD);
        user.click(ADD_CUBE + place(20));
        user.click(ADD_CUBE + place(i));
        user.editor.selected.unwrap()
    };
    let panel = add(&mut user, 0);
    assert_eq!(element(&user, panel), [0.3, 0.25, 0.4, 0.5]);
    // What is added next hangs on it.
    let button = add(&mut user, 2);
    let world = &user.editor.edit_runtime.world;
    assert_eq!(world.get::<Parent>(button).unwrap().entity, panel);
    assert_eq!(world.get::<UiText>(button).unwrap().content, "Button");
    let slider = add(&mut user, 3);
    let world = &user.editor.edit_runtime.world;
    assert_eq!(world.get::<Parent>(slider).unwrap().entity, button);
    let kind = world.get::<UiControl>(slider).unwrap().kind;
    assert_eq!(kind, ControlKind::Slider);
    user.press(KeyCode::Delete);

    // A click takes the front element, and a drag moves it by shares of what it hangs on.
    let steps = user.editor.bus.undo_len();
    let on_button = in_view(0.3 + 0.4 * 0.5, 0.25 + 0.5 * 0.45);
    let by = Vec2::new(0.4 * 720.0, 0.5 * 656.0) * 0.1;
    user.drag(&[on_button, on_button + by * 0.3, on_button + by]);
    assert_eq!(user.editor.selected, Some(button));
    assert_eq!(element(&user, button), [0.45, 0.5, 0.3, 0.12]);
    assert_eq!(user.editor.bus.undo_len(), steps + 1);
    user.press(KeyCode::KeyZ);
    assert_eq!(element(&user, button), [0.35, 0.4, 0.3, 0.12]);
    // Without a motion nothing is to be undone, and out and back again leaves nothing behind.
    user.click(on_button);
    assert_eq!(user.editor.bus.undo_len(), steps);
    user.drag(&[on_button, on_button + by, on_button]);
    assert_eq!(element(&user, button), [0.35, 0.4, 0.3, 0.12]);

    // The corner changes the size.
    let corner = in_view(0.3 + 0.4 * 0.65, 0.25 + 0.5 * 0.52) - Vec2::new(4.0, 4.0);
    user.drag(&[corner, corner + by]);
    assert_eq!(element(&user, button), [0.35, 0.4, 0.4, 0.22]);
    user.press(KeyCode::KeyZ);
    assert_eq!(element(&user, button), [0.35, 0.4, 0.3, 0.12]);

    // A group puts its elements where they belong, so they only change their size.
    let world = &mut user.editor.edit_runtime.world;
    world.insert(panel, UiLayout::default());
    let on_button = in_view(0.3 + 0.4 * 0.1, 0.25 + 0.5 * 0.06);
    user.drag(&[on_button, on_button + by]);
    assert_eq!(user.editor.selected, Some(button));
    assert_eq!(element(&user, button), [0.35, 0.4, 0.3, 0.12]);
    user.editor.edit_runtime.world.remove::<UiLayout>(panel);

    // Switched off, it is neither seen nor in the way.
    let blue = |user: &mut User| User::color_at(&user.frame(), in_view(0.45, 0.46))[2];
    let shown = blue(&mut user);
    user.click(Vec2::new(912.0, 59.0));
    assert!(!user.editor.show_ui);
    // The switch keeps the click to itself.
    assert_eq!(user.editor.selected, Some(button));
    assert!((blue(&mut user) - shown).abs() > 20);
    user.editor.select(None);
    user.click(in_view(0.45, 0.46));
    assert_eq!(user.editor.selected, None);

    // Neither does the switch pick what is behind it.
    let world = &mut user.editor.edit_runtime.world;
    let behind = world.spawn();
    world.insert(behind, UiElement::new(0.8, 0.0, 0.2, 0.2));
    user.click(Vec2::new(912.0, 59.0));
    assert!(user.editor.show_ui);
    assert_eq!(user.editor.selected, None);

    // Everything is there in the game too.
    user.press(KeyCode::F6);
    assert!((blue(&mut user) - shown).abs() < 3);
}

#[test]
fn letters_of_all_languages_are_typed() {
    let mut user = User::new();
    let e = user.editor.selected.unwrap();
    let name = |user: &User| {
        let world = &user.editor.edit_runtime.world;
        world.get::<Name>(e).unwrap().value.clone()
    };
    let typed = "Ёж «№»";
    // The name field of the inspector is where typing changes the name.
    let field = (0..30).map(|i| Vec2::new(1180.0, 80.0 + 10.0 * i as f32));
    let mut field = field.filter(|&p| {
        user.click(p);
        user.key(KeyCode::KeyG, Some(typed));
        user.key(KeyCode::Tab, Some("\t"));
        user.press(KeyCode::Enter);
        name(&user) != "Marker"
    });
    assert!(field.next().is_some());
    assert_eq!(name(&user), format!("Marker{typed}"));
    // Longer than its field, it is cut between letters.
    let long = "Щётка ".repeat(12);
    let name = user.editor.edit_runtime.world.get_mut::<Name>(e).unwrap();
    name.value = long;
    user.frame();
}
