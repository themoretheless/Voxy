//! Prefabs and several scenes in a project: the tools of the editor, Play and the packed game.

use std::fs;
use std::path::{Path, PathBuf};
use v2_assets::PakReader;
use v2_ecs::{
    Active, EditorCommand, Entity, Inactive, JsonValue, MeshRenderer, Name, Parent, PrefabInstance,
    PrefabPart, Reflect, TransformComponent, World, parse_json, to_json_string,
};
use v2_editor::{EditorMode, EditorState, McpServer};
use v2_math::{Color, DVec3, IVec3, Quat, Vec2, Vec3};
use v2_physics::{CharacterController, RigidBody, SceneSwitch};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputKey, InputState, MouseBtn,
    SceneDocument, Terrain, load_game,
};
use v2_sandbox_game::SandboxGame;
use v2_world::{BlockId, VoxelWorld};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn read(&self, key: &str) -> String {
        fs::read_to_string(self.0.join("assets").join(key)).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One table with two legs, one of which has a foot.
struct Room;

impl GamePlugin for Room {
    fn name(&self) -> &'static str {
        "Room"
    }

    fn register_types(&mut self, types: &mut v2_ecs::TypeRegistry) {
        SandboxGame.register_types(types);
    }

    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        *voxels = VoxelWorld::new();
        let mut above: Vec<Entity> = Vec::new();
        for (name, x, parent) in [
            ("Table", 5.0, None),
            ("Leg A", 4.0, Some(0)),
            ("Leg B", 6.0, Some(0)),
            ("Foot", 6.0, Some(2)),
        ] {
            let e = world.spawn();
            world.insert(e, Name::new(name));
            let y = 3.0 - above.len() as f64;
            let at = DVec3::new(x, y, 2.0);
            world.insert(e, TransformComponent::from_position(at));
            world.insert(e, MeshRenderer::default());
            if let Some(i) = parent {
                let entity = above[i];
                world.insert(e, Parent { entity });
            }
            above.push(e);
        }
    }

    fn fixed_update(&mut self, _: &mut World, _: &mut VoxelWorld, _: &InputState, _: f32) {}
}

fn open_with(dir: &Path, plugin: &mut dyn GamePlugin) -> EditorState {
    EditorState::open(EngineContext::new_headless().unwrap(), plugin, dir).unwrap()
}

/// The answer of a tool or its error.
fn call(state: &mut EditorState, tool: &str, args: &str) -> Result<JsonValue, String> {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    let reply = McpServer.handle_line(state, &mut Room, &line).unwrap();
    let reply = parse_json(&reply).unwrap();
    if let Some(error) = reply.get("error") {
        return Err(error.get("message").unwrap().as_str().unwrap().into());
    }
    let content = &reply.get("result").unwrap().get("content").unwrap();
    let text = content.as_array().unwrap()[0].get("text").unwrap();
    Ok(parse_json(text.as_str().unwrap()).unwrap())
}

fn all(world: &World, name: &str) -> Vec<Entity> {
    let named = world.iter::<Name>().filter(|(_, n)| n.value == name);
    named.map(|(e, _)| e).collect()
}

fn one(world: &World, name: &str) -> Entity {
    let found = all(world, name);
    assert_eq!(found.len(), 1, "{name}");
    found[0]
}

fn at(world: &World, e: Entity) -> DVec3 {
    world.get::<TransformComponent>(e).unwrap().position
}

fn insert<T: Reflect>(state: &mut EditorState, entity: Entity, value: T) {
    let cmd = EditorCommand::InsertComponent {
        entity,
        component_id: T::type_info().id.into(),
        value: value.to_dynamic(),
    };
    state.apply(cmd).unwrap();
}

fn set(state: &mut EditorState, entity: Entity, component: &str, field: &str, value: impl Reflect) {
    let cmd = EditorCommand::SetField {
        entity,
        component_id: component.into(),
        field: field.into(),
        new_value: value.to_dynamic(),
        merge_key: None,
    };
    state.apply(cmd).unwrap();
}

fn text(state: &EditorState) -> String {
    let EngineRuntime { world, voxels, .. } = &state.edit_runtime;
    let scene = SceneDocument::capture(world, voxels, &state.ctx.types);
    scene.to_json().unwrap()
}

/// Undo and redo of the last step alone lead back and forth.
fn is_one_step(state: &mut EditorState, before: &str) {
    let after = text(state);
    assert_ne!(before, after);
    state.undo().unwrap();
    assert_eq!(text(state), before);
    state.redo().unwrap();
    assert_eq!(text(state), after);
}

const TABLE: &str = "prefabs/table.prefab.json";

/// A project with a prefab made of the table, which is an instance now.
fn with_table(name: &str) -> (TempDir, EditorState) {
    let tmp = TempDir::new(name);
    let mut state = open_with(&tmp.0, &mut Room);
    let table = one(&state.edit_runtime.world, "Table");
    state.make_prefab(table, TABLE).unwrap();
    (tmp, state)
}

#[test]
fn a_selection_becomes_a_prefab_and_an_instance() {
    let tmp = TempDir::new("make");
    let mut state = open_with(&tmp.0, &mut Room);
    let world = &state.edit_runtime.world;
    let (table, leg) = (one(world, "Table"), one(world, "Leg B"));
    let house = state.apply(EditorCommand::Spawn {
        snapshot: v2_ecs::EntitySnapshot {
            saved_id: 0,
            components: Default::default(),
        },
    });
    let house = house.unwrap().unwrap();
    insert(&mut state, table, Parent { entity: house });
    let turn = Quat::from_euler_yxz(0.7, 0.2, 0.0);
    set(&mut state, table, "core.transform", "rotation", turn);

    // The inner one first, so that the outer file has a link.
    let before = text(&state);
    let args = format!(
        r#"{{"entity":{},"path":"prefabs/leg.prefab.json"}}"#,
        leg.index
    );
    call(&mut state, "prefab.create", &args).unwrap();
    is_one_step(&mut state, &before);
    let before = text(&state);
    state.make_prefab(table, TABLE).unwrap();
    is_one_step(&mut state, &before);
    let file = tmp.read(TABLE);
    assert!(
        file.contains("leg.prefab.json") && !file.contains("Foot"),
        "{file}"
    );
    assert_eq!(state.selected, Some(table));

    let world = &state.edit_runtime.world;
    assert_eq!(world.get::<Parent>(table).unwrap().entity, house);
    assert_eq!(
        world.iter::<PrefabInstance>().count(),
        1,
        "the outer one counts"
    );
    assert_eq!(world.iter::<PrefabPart>().count(), 4);
    assert!(state.overrides(table).unwrap().is_empty());
    assert_eq!(state.instance_of(one(world, "Foot")), Some(table));

    // A copy of it is a second instance, one of a part is an ordinary object.
    state.select(Some(table));
    let copy = state.duplicate_selected().unwrap().unwrap();
    assert_eq!(state.instance_of(copy), Some(copy));
    assert_eq!(state.edit_runtime.world.iter::<PrefabPart>().count(), 8);
    state.select(Some(one(&state.edit_runtime.world, "Table 2")));
    state.delete_selected().unwrap();
    state.select(Some(leg));
    let copy = state.duplicate_selected().unwrap().unwrap();
    assert!(!state.edit_runtime.world.has::<PrefabPart>(copy));

    // Saved and opened again it is the same scene.
    let objects = state.edit_runtime.world.entities().len();
    state.save_scene(&state.scene_path()).unwrap();
    let again = open_with(&tmp.0, &mut Room);
    assert_eq!(again.edit_runtime.world.entities().len(), objects);
    let table = one(&again.edit_runtime.world, "Table");
    assert!(again.overrides(table).unwrap().is_empty());

    for (path, why) in [
        (TABLE, "exists already"),
        ("prefabs/../../up.prefab.json", "no path"),
        ("/up.prefab.json", "no path"),
        ("prefabs/up.json", "no path"),
    ] {
        let error = state.make_prefab(copy, path).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
}

#[test]
fn revert_and_place_are_one_undo_step() {
    let (_tmp, mut state) = with_table("revert");
    let before = text(&state);
    let args = format!(r#"{{"path":"{TABLE}","position":[20,3,2]}}"#);
    call(&mut state, "prefab.place", &args).unwrap();
    is_one_step(&mut state, &before);
    let world = &state.edit_runtime.world;
    let table = all(world, "Table")[1];
    let legs: Vec<f64> = world
        .descendants(table)
        .iter()
        .map(|&e| at(world, e).x)
        .collect();
    assert_eq!(legs, [19.0, 21.0, 21.0]);

    // Changes of every kind, and an object of the scene that hangs on a part.
    let [leg_a, leg_b, foot] = world.descendants(table)[..] else {
        panic!();
    };
    let floor = state.add_object("plane").unwrap();
    let cup = state.add_object("cube").unwrap();
    let cup_at = DVec3::new(21.0, 5.0, 2.0);
    set(&mut state, cup, "core.transform", "position", cup_at);
    insert(&mut state, cup, Parent { entity: leg_b });
    set(
        &mut state,
        table,
        "core.transform",
        "position",
        DVec3::new(30.0, 3.0, 2.0),
    );
    let moved = DVec3::new(31.0, 2.0, 2.0);
    set(&mut state, leg_b, "core.transform", "position", moved);
    set(
        &mut state,
        leg_b,
        "core.mesh_renderer",
        "mesh",
        "sphere".to_string(),
    );
    insert(&mut state, foot, Active { on: false });
    state
        .apply(EditorCommand::Despawn { entity: leg_a })
        .unwrap();
    let overrides = state.overrides(foot).unwrap();
    let args = format!(r#"{{"entity":{}}}"#, foot.index);
    let told = call(&mut state, "prefab.overrides", &args).unwrap();
    let told = told.get("overrides").unwrap().as_object().unwrap();
    assert!(told.keys().eq(overrides.keys()));
    assert_eq!(overrides.len(), 3, "{overrides:?}");
    let world = &state.edit_runtime.world;
    assert_eq!(at(world, cup), DVec3::new(31.0, 6.0, 2.0));

    let before = text(&state);
    call(&mut state, "prefab.revert", &args).unwrap();
    is_one_step(&mut state, &before);
    assert!(state.overrides(foot).unwrap().is_empty());
    let world = &state.edit_runtime.world;
    let places: Vec<_> = world
        .descendants(table)
        .iter()
        .map(|&e| at(world, e))
        .collect();
    let (a, b) = (DVec3::new(29.0, 2.0, 2.0), DVec3::new(31.0, 1.0, 2.0));
    assert!(places.contains(&a) && places.contains(&b), "{places:?}");
    assert_eq!(
        at(world, cup),
        DVec3::new(31.0, 5.0, 2.0),
        "it went with the leg"
    );
    assert_eq!(world.get::<Parent>(cup).unwrap().entity, leg_b);

    // The root hangs where it hung.
    insert(&mut state, table, Parent { entity: floor });
    insert(&mut state, foot, Active { on: false });
    state.revert_prefab(table).unwrap();
    let world = &state.edit_runtime.world;
    assert_eq!(world.get::<Parent>(table).unwrap().entity, floor);

    // Nothing to do is no step.
    let steps = state.bus.undo_len();
    state.revert_prefab(table).unwrap();
    assert_eq!(state.bus.undo_len(), steps);
    assert!(state.revert_prefab(cup).is_err());
}

#[test]
fn a_single_value_is_reverted() {
    let (_tmp, mut state) = with_table("value");
    let world = &state.edit_runtime.world;
    let (leg, foot) = (one(world, "Leg B"), one(world, "Foot"));
    let was = (at(world, leg), at(world, foot));
    set(
        &mut state,
        leg,
        "core.transform",
        "position",
        DVec3::new(9.0, 9.0, 9.0),
    );
    set(&mut state, leg, "core.mesh_renderer", "roughness", 0.125f32);
    insert(&mut state, leg, RigidBody::default());
    let position = Some("position");
    state.revert_value(leg, "core.transform", position).unwrap();
    let world = &state.edit_runtime.world;
    assert_eq!((at(world, leg), at(world, foot)), was, "with what is below");
    let change = &state.overrides(leg).unwrap()["3"];
    assert_eq!((change.set.len(), change.added.len()), (1, 1));
    state.revert_value(leg, "physics.rigid_body", None).unwrap();
    state
        .revert_value(leg, "core.mesh_renderer", Some("roughness"))
        .unwrap();
    assert!(state.overrides(leg).unwrap().is_empty());
}

#[test]
fn apply_updates_the_others_and_failure_restores_the_file() {
    let (tmp, mut state) = with_table("apply");
    // Two more: one here with a change of its own, and one inside of another prefab.
    let second = DVec3::new(20.0, 3.0, 2.0);
    let second = state.place_prefab(TABLE, Some(second)).unwrap();
    set(
        &mut state,
        second,
        "core.mesh_renderer",
        "roughness",
        0.25f32,
    );
    let hall = state
        .place_prefab(TABLE, Some(DVec3::new(40.0, 0.0, 0.0)))
        .unwrap();
    state.make_prefab(hall, "prefabs/hall.prefab.json").unwrap();
    let floor = state.add_object("plane").unwrap();
    let world = &state.edit_runtime.world;
    let first = all(world, "Table")[0];
    let below = world.descendants(first);
    let (leg_a, foot) = (below[0], *below.last().unwrap());
    insert(&mut state, first, Parent { entity: floor });
    set(
        &mut state,
        first,
        "core.transform",
        "position",
        DVec3::new(-5.0, 1.0, 0.0),
    );
    set(
        &mut state,
        foot,
        "core.mesh_renderer",
        "mesh",
        "sphere".to_string(),
    );
    state
        .apply(EditorCommand::Despawn { entity: leg_a })
        .unwrap();

    let args = format!(r#"{{"entity":{}}}"#, foot.index);
    call(&mut state, "prefab.apply", &args).unwrap();
    assert_eq!(state.bus.undo_len(), 0, "a new history");
    let world = &state.edit_runtime.world;
    assert_eq!(
        (all(world, "Leg A").len(), all(world, "Foot").len()),
        (0, 3)
    );
    for foot in all(world, "Foot") {
        assert_eq!(world.get::<MeshRenderer>(foot).unwrap().mesh, "sphere");
    }
    let tables = all(world, "Table");
    let xs: Vec<f64> = tables.iter().map(|&e| at(world, e).x).collect();
    assert_eq!(xs, [-5.0, 20.0, 40.0]);
    let floor = one(world, "Plane");
    assert_eq!(world.get::<Parent>(tables[0]).unwrap().entity, floor);
    assert!(state.overrides(tables[0]).unwrap().is_empty());
    assert_eq!(state.overrides(tables[1]).unwrap().len(), 1);
    assert_eq!(
        state.selected.map(|e| state.edit_runtime.world.is_alive(e)),
        Some(true)
    );

    // A scene that cannot be opened with the change keeps it from happening, and so does an object
    // outside. The file and the open scene stay as they are.
    let leg = state.edit_runtime.world.descendants(tables[1])[0];
    set(&mut state, leg, "core.mesh_renderer", "roughness", 0.5f32);
    state.save_scene_as("other").unwrap();
    assert!(call(&mut state, "scene.load", r#"{"scene":"none"}"#).is_err());
    assert_eq!(state.scene, "other");
    call(&mut state, "scene.load", r#"{"scene":"main"}"#).unwrap();
    let table = state.place_prefab(TABLE, None).unwrap();
    let legs = state.edit_runtime.world.descendants(table);
    let (file, steps) = (tmp.read(TABLE), state.bus.undo_len());
    state
        .apply(EditorCommand::Despawn { entity: legs[0] })
        .unwrap();
    let before = text(&state);
    let error = state.apply_prefab(table).unwrap_err();
    assert!(
        error.contains("scene `other`") && error.contains("not there"),
        "{error}"
    );
    assert_eq!((tmp.read(TABLE), text(&state)), (file.clone(), before));
    state.undo().unwrap();
    assert_eq!(state.bus.undo_len(), steps);
}

#[test]
fn nested_links_stay_links_when_an_outer_prefab_is_changed() {
    let (tmp, mut state) = with_table("nested");
    let table = one(&state.edit_runtime.world, "Table");
    let hall = "prefabs/hall.prefab.json";
    let floor = state.add_object("plane").unwrap();
    insert(&mut state, table, Parent { entity: floor });
    state.make_prefab(floor, hall).unwrap();
    let world = &state.edit_runtime.world;
    let foot = one(world, "Foot");
    set(
        &mut state,
        foot,
        "core.mesh_renderer",
        "mesh",
        "sphere".to_string(),
    );
    let lamp = state.add_object("sphere").unwrap();
    insert(&mut state, lamp, Parent { entity: foot });
    let table_file = tmp.read(TABLE);
    state.apply_prefab(foot).unwrap();
    assert_eq!(tmp.read(TABLE), table_file, "only the outer one changes");
    let file = tmp.read(hall);
    assert!(file.contains(TABLE) && file.contains("sphere"), "{file}");
    assert!(!file.contains("Leg") && !file.contains("Sphere"), "{file}");
    let world = &state.edit_runtime.world;
    let (lamp, foot) = (one(world, "Sphere"), one(world, "Foot"));
    assert_eq!(
        world.get::<Parent>(lamp).unwrap().entity,
        foot,
        "stays in the scene"
    );
    assert!(state.overrides(foot).unwrap().is_empty());

    // A part may hang on the scene, and that is not written into the file.
    let other = state.add_object("cube").unwrap();
    insert(&mut state, foot, Parent { entity: other });
    set(&mut state, foot, "core.mesh_renderer", "roughness", 0.5f32);
    state.apply_prefab(foot).unwrap();
    assert!(tmp.read(hall).contains("roughness"));
    let world = &state.edit_runtime.world;
    let foot = one(world, "Foot");
    assert_eq!(
        world.get::<Parent>(foot).unwrap().entity,
        one(world, "Cube")
    );
    assert_eq!(state.overrides(foot).unwrap().len(), 1);
    // Any other reference to outside has no place there.
    let welcome = v2_sandbox_game::Welcome {
        target: one(world, "Cube"),
        ..Default::default()
    };
    insert(&mut state, foot, welcome);
    let error = state.apply_prefab(foot).unwrap_err();
    assert!(error.contains("not in the prefab"), "{error}");

    // The link keeps its name, which the changes in all scenes begin with.
    let yard = "prefabs/yard.prefab.json";
    let written = format!(
        r#"{{"version":3,"entities":[{{"id":1,"components":{{"core.name":{{"value":"Yard"}},
        "core.transform":{{}}}}}}],"instances":[{{"id":50,"prefab":"{TABLE}","parent":1}}]}}"#
    );
    fs::write(tmp.0.join("assets").join(yard), written).unwrap();
    let root = state.place_prefab(yard, None).unwrap();
    let table = state.edit_runtime.world.descendants(root)[0];
    set(&mut state, table, "core.mesh_renderer", "roughness", 0.5f32);
    state.apply_prefab(table).unwrap();
    let file = parse_json(&tmp.read(yard)).unwrap();
    let link = &file.get("instances").unwrap().as_array().unwrap()[0];
    assert_eq!(to_json_string(link.get("id").unwrap()), "50");
    assert!(link.get("overrides").is_some());
}

#[test]
fn a_file_changed_outside_is_taken_up() {
    let (tmp, mut state) = with_table("outside");
    let path = tmp.0.join("assets").join(TABLE);
    let changed = tmp.read(TABLE).replace("Leg A", "Leg C");
    fs::write(&path, changed).unwrap();
    let args = format!(r#"{{"path":"{TABLE}"}}"#);
    call(&mut state, "prefab.place", &args).unwrap();
    let world = &state.edit_runtime.world;
    assert_eq!(
        (all(world, "Leg A").len(), all(world, "Leg C").len()),
        (0, 2)
    );
    // Its loss does not harm what is open.
    fs::remove_file(&path).unwrap();
    let table = all(world, "Table")[0];
    state
        .make_prefab(table, "prefabs/new.prefab.json")
        .unwrap_err();
    assert_eq!(all(&state.edit_runtime.world, "Table").len(), 2);
}

#[test]
fn a_loop_is_refused_in_the_editor() {
    let tmp = TempDir::new("loop");
    let mut state = open_with(&tmp.0, &mut Room);
    let world = &state.edit_runtime.world;
    let (table, foot) = (one(world, "Table").index, one(world, "Foot").index);
    let before = text(&state);
    for (tool, args) in [
        (
            "entity.patch",
            format!(
                r#"{{"entity":{table},"component":"core.parent","field":"entity","value":{{"entity":{foot}}}}}"#
            ),
        ),
        (
            "component.add",
            format!(
                r#"{{"entity":{table},"component":"core.parent","value":{{"entity":{{"entity":{foot}}}}}}}"#
            ),
        ),
        (
            "component.add",
            format!(
                r#"{{"entity":{table},"component":"core.parent","value":{{"entity":{{"entity":{table}}}}}}}"#
            ),
        ),
    ] {
        let error = call(&mut state, tool, &args).unwrap_err();
        assert!(error.contains("hang on itself"), "{error}");
    }
    assert_eq!((text(&state), state.bus.undo_len()), (before, 0));
}

/// Reverting would hang the leg on the table again, which hangs on the leg by now.
#[test]
fn a_revert_that_would_make_a_loop_is_refused() {
    let (_tmp, mut state) = with_table("revert_loop");
    let world = &state.edit_runtime.world;
    let (table, foot, leg) = (one(world, "Table"), one(world, "Foot"), one(world, "Leg B"));
    let nothing = Entity::INVALID;
    insert(&mut state, leg, Parent { entity: nothing });
    insert(&mut state, table, Parent { entity: foot });
    let before = (text(&state), state.bus.undo_len());
    let error = state.revert_prefab(table).unwrap_err();
    assert!(error.contains("hang on itself"), "{error}");
    assert_eq!((text(&state), state.bus.undo_len()), before);
    // The same for a value alone.
    let error = state.revert_value(leg, "core.parent", Some("entity"));
    assert!(error.unwrap_err().contains("hang on itself"));
    insert(&mut state, table, Parent { entity: nothing });
    state.revert_prefab(table).unwrap();
    let above = state.edit_runtime.world.get::<Parent>(leg).unwrap().entity;
    assert_eq!(above, table);
}

/// Without the component or with an empty one: a part that was taken off stays off, and the prefab
/// keeps it.
#[test]
fn applying_leaves_a_part_that_was_taken_off_to_the_instance() {
    for (name, empty) in [("off_empty", true), ("off_removed", false)] {
        let (tmp, mut state) = with_table(name);
        let leg = one(&state.edit_runtime.world, "Leg A");
        if empty {
            let entity = Entity::INVALID;
            insert(&mut state, leg, Parent { entity });
        } else {
            let entity = leg;
            let component_id = "core.parent".into();
            let cmd = EditorCommand::RemoveComponent {
                entity,
                component_id,
            };
            state.apply(cmd).unwrap();
        }
        set(&mut state, leg, "core.name", "value", "Prop".to_string());
        state.apply_prefab(leg).unwrap();
        assert!(tmp.read(TABLE).contains("Prop"));
        let world = &state.edit_runtime.world;
        let prop = one(world, "Prop");
        let above = world.get::<Parent>(prop).map(|p| p.entity);
        assert!(above.is_none_or(|e| !e.is_valid()), "{name}");
        assert_eq!(state.overrides(prop).unwrap().len(), 1);
        let copy = state.place_prefab(TABLE, None).unwrap();
        let world = &state.edit_runtime.world;
        assert_eq!(world.descendants(copy).len(), 3, "{name}");
    }
}

/// A scene from elsewhere must not lead to files outside of the project.
#[test]
fn applying_writes_only_to_prefabs_of_the_project() {
    let (tmp, mut state) = with_table("foreign_key");
    state.save_scene(&state.scene_path()).unwrap();
    let key = "../table.prefab.json";
    let outside = tmp.0.join("table.prefab.json");
    fs::copy(tmp.0.join("assets").join(TABLE), &outside).unwrap();
    let text = fs::read_to_string(state.scene_path()).unwrap();
    fs::write(state.scene_path(), text.replace(TABLE, key)).unwrap();
    let before = fs::read_to_string(&outside).unwrap();
    state.load_scene(&state.scene_path()).unwrap();
    let table = one(&state.edit_runtime.world, "Table");
    set(&mut state, table, "core.name", "value", "Desk".to_string());
    let error = state.apply_prefab(table).unwrap_err();
    assert!(error.contains("no path of a prefab"), "{error}");
    assert_eq!(fs::read_to_string(&outside).unwrap(), before);
}

/// Undo and Apply make unsaved work, and what Undo switches on is on at once.
#[test]
fn every_way_to_change_a_scene_is_noticed() {
    let (_tmp, mut state) = with_table("noticed");
    let path = state.scene_path();
    let unsaved = |state: &mut EditorState| {
        let list = call(state, "scene.list", "{}").unwrap();
        to_json_string(list.get("unsaved").unwrap()) == "true"
    };
    let table = one(&state.edit_runtime.world, "Table");
    insert(&mut state, table, Active { on: false });
    state.save_scene(&path).unwrap();
    assert!(!unsaved(&mut state));
    let off = |state: &EditorState| state.edit_runtime.world.iter::<Inactive>().count();
    assert_eq!(off(&state), 4);
    state.undo().unwrap();
    assert_eq!(off(&state), 0);
    assert!(unsaved(&mut state));
    state.redo().unwrap();
    assert_eq!(off(&state), 4);
    state.save_scene(&path).unwrap();
    state.apply_prefab(table).unwrap();
    assert!(unsaved(&mut state));
}

struct User {
    state: EditorState,
}

impl User {
    fn frame(&mut self) -> Vec<u8> {
        self.state.capture(&mut Room, 1280, 720).unwrap()
    }

    fn click(&mut self, x: f32, y: f32) {
        self.state.pointer_moved(Vec2::new(x, y));
        self.frame();
        for pressed in [true, false] {
            self.state.pointer_button(MouseBtn::Left, pressed);
            self.frame();
        }
    }
}

const SCENE: (f32, f32) = (866.0, 20.0);

#[test]
fn scenes_and_prefabs_are_handled_with_the_pointer() {
    let (tmp, state) = with_table("pointer");
    let mut user = User { state };
    user.frame();
    // Save, then a new scene.
    user.click(1217.0, 20.0);
    user.click(SCENE.0, SCENE.1);
    user.click(900.0, 85.0);
    assert_eq!(user.state.scene, "scene 2");
    let state = |user: &mut User| {
        let list = call(&mut user.state, "scene.list", "{}").unwrap();
        ["open", "running", "unsaved"].map(|key| to_json_string(list.get(key).unwrap()))
    };
    assert_eq!(state(&mut user), [r#""scene 2""#, r#""scene 2""#, "true"]);
    assert!(user.state.edit_runtime.world.entities().is_empty());

    // The prefab comes after the twenty kinds of objects.
    user.click(39.0, 88.0);
    user.click(59.0, 118.0 + 10.0 * 27.0);
    let world = &user.state.edit_runtime.world;
    let table = one(world, "Table");
    assert_eq!(user.state.instance_of(table), Some(table));
    assert_eq!(user.state.selected, Some(table));

    // Going back would lose it, which takes two clicks.
    user.click(SCENE.0, SCENE.1);
    user.click(900.0, 58.0);
    assert_eq!(user.state.scene, "scene 2");
    assert!(user.state.last_status.contains("unsaved"));
    user.click(900.0, 58.0);
    assert_eq!(state(&mut user), [r#""main""#, r#""main""#, "false"]);
    let world = &user.state.edit_runtime.world;
    assert_eq!(all(world, "Table").len(), 1);
    assert_eq!(user.state.selected, Some(one(world, "Table")));

    // A changed value has a mark at the left edge of the inspector, which takes it back.
    let table = one(world, "Table");
    let shown = |user: &mut User, x: usize, color: [u8; 3]| {
        let picture = user.frame();
        let mut rows = 60..690;
        let row = rows.find(|y| picture[4 * (y * 1280 + x)..][..3] == color);
        row.map(|y| y as f32 + 4.0)
    };
    let mark = |user: &mut User| shown(user, 944, [0x58, 0xA6, 0xFF]);
    assert_eq!(mark(&mut user), None);
    let name = "Desk".to_string();
    set(&mut user.state, table, "core.name", "value", name);
    let y = mark(&mut user).unwrap();
    user.click(944.0, y);
    assert_eq!(one(&user.state.edit_runtime.world, "Table"), table);
    assert_eq!(mark(&mut user), None);

    set(
        &mut user.state,
        table,
        "core.name",
        "value",
        "Desk".to_string(),
    );
    assert_eq!(state(&mut user)[2], "true", "a change is unsaved work");

    // An object without a prefab gets one with the button at the end of the inspector.
    let plain = user.state.add_object("empty").unwrap();
    let add_component = shown(&mut user, 955, [0x1F, 0x4B, 0x43]).unwrap();
    user.click(1110.0, add_component + 28.0);
    let key = "prefabs/empty.prefab.json";
    assert!(tmp.read(key).contains("Empty"));
    assert_eq!(user.state.instance_of(plain), Some(plain));
}

#[test]
fn stop_returns_to_the_edited_scene() {
    let tmp = TempDir::new("stop");
    let mut state = open_with(&tmp.0, &mut Room);
    let door = |state: &mut EditorState, scene: &str| {
        let world = &mut state.play_runtime.as_mut().unwrap().world;
        v2_runtime::load_scene(world, scene);
        state.step_once(&mut Room);
        state.play_runtime.as_ref().unwrap().scene.clone()
    };
    call(&mut state, "scene.save", "{}").unwrap();
    // A scene with other objects under the same handles, and an unsaved change in the open one.
    state.new_scene().unwrap();
    state.add_object("sphere").unwrap();
    state.save_scene_as("attic").unwrap();
    let error = state.save_scene_as("main").unwrap_err();
    assert!(error.contains("exists already"), "{error}");
    let box_ = state.add_object("cube").unwrap();
    let before = text(&state);

    state.enter_play(&mut Room).unwrap();
    assert!(state.selected.is_some());
    assert_eq!(state.play_runtime.as_ref().unwrap().scene, "attic");
    assert_eq!(door(&mut state, "main"), "main");
    assert_eq!(state.selected, None, "its handle means another object now");
    let world = |state: &EditorState| {
        let play = state.play_runtime.as_ref().unwrap();
        (
            all(&play.world, "Table").len(),
            all(&play.world, "Cube").len(),
        )
    };
    assert_eq!(world(&state), (1, 0));
    // Back in the scene as it is edited, not as it is saved.
    assert_eq!(door(&mut state, "attic"), "attic");
    assert_eq!(world(&state), (0, 1));
    assert_eq!(door(&mut state, "nowhere"), "attic");
    let reply = call(&mut state, "scene.list", "{}").unwrap();
    let problem = reply.get("problem").unwrap().as_str().unwrap();
    assert!(problem.contains("nowhere"), "{problem}");
    let error = call(
        &mut state,
        "prefab.place",
        &format!(r#"{{"path":"{TABLE}"}}"#),
    );
    assert!(error.unwrap_err().contains("editor.stop"));

    state.stop_play();
    assert_eq!(
        (state.scene.as_str(), state.selected),
        ("attic", Some(box_))
    );
    assert_eq!(text(&state), before);
    assert!(state.undo().unwrap());
    assert_eq!(state.mode, EditorMode::Edit);
}

/// The project that comes with the sandbox.
fn sandbox_project(tmp: &TempDir) {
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
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../project"),
        &tmp.0,
    );
}

/// Walks through the door to the cellar, looks around and comes back.
fn visit(ctx: &mut EngineContext, runtime: &mut EngineRuntime) -> Vec<String> {
    let mut game = SandboxGame;
    let mut seen = Vec::new();
    let mut run = |runtime: &mut EngineRuntime, steps: u32, seen: &mut Vec<String>| {
        for _ in 0..steps {
            runtime.step(ctx, &mut game, runtime.clock.fixed_dt);
            runtime.input.end_step();
        }
        let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &ctx.types);
        seen.push(runtime.scene.clone());
        seen.push(scene.to_json().unwrap());
    };
    run(runtime, 20, &mut seen);
    let player = one(&runtime.world, "Player");
    let place = runtime.world.get_mut::<TransformComponent>(player).unwrap();
    place.position = DVec3::new(-6.5, 7.0, 0.5);
    runtime
        .world
        .get_mut::<CharacterController>(player)
        .unwrap()
        .yaw = 90f32.to_radians();
    runtime.input.on_key(InputKey::W, true);
    run(runtime, 30, &mut seen);
    assert_eq!(runtime.scene, "cellar");
    let stools = all(&runtime.world, "Stool");
    let colors: Vec<Color> = (stools.iter())
        .map(|&e| runtime.world.get::<MeshRenderer>(e).unwrap().base_color)
        .collect();
    assert_eq!(colors.len(), 2);
    assert_ne!(colors[0], colors[1]);
    assert_eq!(all(&runtime.world, "StoolLeg").len(), 8);
    runtime.input.on_key(InputKey::W, false);
    run(runtime, 60, &mut seen);
    let player = one(&runtime.world, "Player");
    let y = at(&runtime.world, player).y;
    assert!((0.5..2.5).contains(&y), "it stands on the floor: {y}");
    runtime.input.on_key(InputKey::Digit4, true);
    run(runtime, 1, &mut seen);
    assert_eq!((runtime.scene.as_str(), runtime.transitions), ("main", 2));
    assert_eq!(runtime.problem(), None);
    seen
}

#[test]
fn all_scenes_play_from_the_pak() {
    let tmp = TempDir::new("scenes_pak");
    sandbox_project(&tmp);
    let mut state = open_with(&tmp.0, &mut SandboxGame);
    call(&mut state, "project.pack", "{}").unwrap();
    state.enter_play(&mut SandboxGame).unwrap();
    let mut play = state.play_runtime.take().unwrap();
    let expected = visit(&mut state.ctx, &mut play);

    let pak = tmp.0.join("shipped.pak");
    let packed = PakReader::open(state.pak_path()).unwrap();
    let cellar = packed.get("assets/scenes/cellar.scene.json").unwrap();
    let cellar = String::from_utf8(cellar.to_vec()).unwrap();
    assert!(cellar.contains("StoolLeg") && !cellar.contains("instances"));
    fs::rename(state.pak_path(), &pak).unwrap();
    drop(state);
    fs::remove_dir_all(tmp.0.join("assets")).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(pak);
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let actual = visit(&mut ctx, &mut runtime);
    for (i, (a, b)) in expected.iter().zip(&actual).enumerate() {
        assert!(a == b, "step {i} differs");
    }
}

/// Goes to the wild land, has the bridge built, digs, and comes back through the hut.
fn cross(ctx: &mut EngineContext, runtime: &mut EngineRuntime) -> Vec<String> {
    let mut game = SandboxGame;
    let mut seen = Vec::new();
    let mut run = |runtime: &mut EngineRuntime, steps: u32| {
        for _ in 0..steps {
            // Terrain takes its time, on which the game must not depend here.
            runtime.finish_streaming(ctx);
            runtime.step(ctx, &mut game, runtime.clock.fixed_dt);
            runtime.input.end_step();
        }
        let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &ctx.types);
        seen.push(runtime.scene.clone());
        seen.push(scene.to_json().unwrap());
    };
    let put = |runtime: &mut EngineRuntime, to: DVec3, yaw: f32| {
        let player = one(&runtime.world, "Player");
        let place = runtime.world.get_mut::<TransformComponent>(player).unwrap();
        place.position = to;
        let cc = runtime.world.get_mut::<CharacterController>(player);
        cc.unwrap().yaw = yaw;
    };
    run(runtime, 5);
    put(runtime, DVec3::new(-3.0, 7.0, 8.0), std::f32::consts::PI);
    runtime.input.on_key(InputKey::W, true);
    run(runtime, 40);
    assert_eq!(runtime.scene, "wilds");
    assert!(runtime.voxels.window().is_some());

    let bridge = |runtime: &EngineRuntime| {
        let cells = (3..=15).map(|x| IVec3::new(x, 6, -32));
        let wood = cells.filter(|&p| runtime.voxels.get_block(p) == BlockId::WOOD);
        wood.count()
    };
    assert_eq!(bridge(runtime), 0);
    put(runtime, DVec3::new(-3.0, 7.9, -32.0), -90f32.to_radians());
    run(runtime, 150);
    assert_eq!(bridge(runtime), 13);
    let at = at(&runtime.world, one(&runtime.world, "Player"));
    assert!(
        at.x > 10.0 && at.y > 7.7,
        "it walks over the bridge: {at:?}"
    );

    // Edits stay while one is away.
    let hole = IVec3::new(20, 3, -60);
    runtime.voxels.set_block(hole, BlockId::GLOW_AMBER);
    put(runtime, DVec3::new(600.0, 60.0, 0.0), 0.0);
    run(runtime, 5);
    assert_eq!(bridge(runtime), 0);
    put(runtime, DVec3::new(-13.0, 8.0, -26.0), 90f32.to_radians());
    run(runtime, 1);
    assert_eq!(bridge(runtime), 13);
    assert_eq!(runtime.voxels.get_block(hole), BlockId::GLOW_AMBER);
    run(runtime, 40);
    assert_eq!((runtime.scene.as_str(), runtime.transitions), ("main", 2));
    assert_eq!(runtime.problem(), None);
    seen
}

#[test]
fn the_wild_land_plays_the_same_from_its_pak() {
    let tmp = TempDir::new("wilds_pak");
    sandbox_project(&tmp);
    let mut state = open_with(&tmp.0, &mut SandboxGame);
    call(&mut state, "scene.load", r#"{"scene":"wilds"}"#).unwrap();
    // One more edit, made in the editor.
    let look = r#"{"x":0,"y":10,"z":-60}"#;
    call(&mut state, "editor.look", look).unwrap();
    let fill = r#"{"min":[-4,7,-64],"max":[-2,9,-62],"block":5}"#;
    call(&mut state, "voxel.fill", fill).unwrap();
    call(&mut state, "scene.save", "{}").unwrap();
    let mut state = open_with(&tmp.0, &mut SandboxGame);
    call(&mut state, "project.pack", "{}").unwrap();
    state.enter_play(&mut SandboxGame).unwrap();
    let mut play = state.play_runtime.take().unwrap();
    let expected = cross(&mut state.ctx, &mut play);
    assert!(expected[3].contains(r#""generated": true"#) && expected[3].len() < 60_000);

    let pak = tmp.0.join("shipped.pak");
    fs::rename(state.pak_path(), &pak).unwrap();
    drop(state);
    fs::remove_dir_all(tmp.0.join("assets")).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(pak);
    let mut runtime = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let actual = cross(&mut ctx, &mut runtime);
    for (i, (a, b)) in expected.iter().zip(&actual).enumerate() {
        assert!(a == b, "step {i} differs");
    }
}

#[test]
fn terrain_is_edited_like_everything_else() {
    let tmp = TempDir::new("terrain");
    let mut state = open_with(&tmp.0, &mut Room);
    state.new_scene().unwrap();
    let e = state.add_object("terrain").unwrap();
    assert!(state.add_object("terrain").unwrap_err().contains("already"));
    let number = |v: &JsonValue, key: &str| v.get(key).and_then(JsonValue::as_f64);
    let inspect = r#"{"x":100,"z":40}"#;
    let before = call(&mut state, "voxel.inspect", inspect);
    assert!(before.unwrap_err().contains("editor.look"));
    call(&mut state, "editor.look", r#"{"x":100,"y":20,"z":40}"#).unwrap();
    let column = call(&mut state, "voxel.inspect", inspect).unwrap();
    assert!(matches!(
        column.get("biome").and_then(JsonValue::as_str),
        Some("Ocean" | "Plains" | "Mountains")
    ));
    assert_eq!(number(&column, "sky_light"), Some(15.0));

    // A box is one step of Undo.
    let start = text(&state);
    let blocks = |state: &EditorState| {
        let cells = (0..4 * 4 * 4).map(|i| IVec3::new(100 + i % 4, 24 + i / 16, 40 + i / 4 % 4));
        let voxels = &state.edit_runtime.voxels;
        let glow = cells.filter(|&p| voxels.get_block(p) == BlockId::GLOW_AMBER);
        glow.count()
    };
    let fill = r#"{"min":[103,27,43],"max":[100,24,40],"block":6}"#;
    let reply = call(&mut state, "voxel.fill", fill).unwrap();
    assert_eq!(
        (number(&reply, "changed"), blocks(&state)),
        (Some(64.0), 64)
    );
    let again = call(&mut state, "voxel.fill", fill).unwrap();
    assert_eq!(number(&again, "changed"), Some(0.0));
    let below = call(&mut state, "voxel.inspect", r#"{"x":99,"z":40}"#).unwrap();
    assert_eq!(number(&below, "sky_light"), Some(15.0));
    let on_top = call(&mut state, "voxel.inspect", inspect).unwrap();
    assert_eq!(number(&on_top, "height"), Some(27.0));
    assert_eq!(number(&on_top, "block_light"), Some(13.0));
    assert!(state.undo().unwrap());
    assert_eq!(blocks(&state), 0);
    assert!(state.redo().unwrap());
    let filled = text(&state);
    assert_ne!(filled, start);

    // Undo reaches what is out of sight.
    call(&mut state, "editor.look", r#"{"x":2000,"y":20,"z":40}"#).unwrap();
    call(&mut state, "voxel.get", r#"{"x":2000,"y":0,"z":40}"#).unwrap();
    assert!(state.undo().unwrap());
    call(&mut state, "editor.look", r#"{"x":100,"y":20,"z":40}"#).unwrap();
    call(&mut state, "voxel.get", r#"{"x":100,"y":0,"z":40}"#).unwrap();
    assert_eq!(blocks(&state), 0);
    assert!(state.redo().unwrap());

    // What cannot be done is refused as a whole.
    for (args, word) in [
        (r#"{"min":[100,0,40],"max":[120,20,60],"block":3}"#, "4096"),
        (
            r#"{"min":[100,0,40],"max":[100,40,40],"block":3}"#,
            "loaded",
        ),
        (
            r#"{"min":[100,0,40],"max":[101,0,40],"block":99}"#,
            "unknown block",
        ),
        (r#"{"min":[100,0,40],"block":3}"#, "max"),
    ] {
        let error = call(&mut state, "voxel.fill", args).unwrap_err();
        assert!(error.contains(word), "{error}");
    }
    assert!(
        call(
            &mut state,
            "voxel.set",
            r#"{"x":9000,"y":1,"z":0,"block":3}"#
        )
        .is_err()
    );
    assert_eq!(text(&state), filled);

    // Values are checked, and another seed is a step of Undo like any other value.
    let ground = |state: &mut EditorState| {
        let columns = (90..110).map(|x| {
            let at = format!(r#"{{"x":{x},"z":60}}"#);
            number(&call(state, "voxel.inspect", &at).unwrap(), "ground")
        });
        columns.collect::<Vec<_>>()
    };
    let land = ground(&mut state);
    let patch = |state: &mut EditorState, field: &str, value: &str| {
        let e = e.index;
        let args = format!(
            r#"{{"entity":{e},"component":"world.terrain","field":"{field}","value":{value}}}"#
        );
        call(state, "entity.patch", &args)
    };
    for (field, value) in [("radius", "0"), ("height", "9"), ("far_radius", "5")] {
        assert!(patch(&mut state, field, value).is_err(), "{field}");
    }
    patch(&mut state, "seed", "18446744073709551615").unwrap();
    assert_ne!(ground(&mut state), land);
    assert_eq!(blocks(&state), 64);
    assert!(text(&state).contains("18446744073709551615"));
    assert!(state.undo().unwrap());
    assert_eq!(ground(&mut state), land);

    // It is saved and opened again, and it plays.
    let path = tmp.0.join("land.json");
    let saved = text(&state);
    state.save_scene(&path).unwrap();
    state.load_scene(&path).unwrap();
    assert_eq!(text(&state), saved);
    assert_eq!((ground(&mut state), blocks(&state)), (land, 64));
    call(&mut state, "editor.play", "{}").unwrap();
    call(&mut state, "editor.step", r#"{"ticks":3}"#).unwrap();
    assert!(
        state
            .play_runtime
            .as_ref()
            .unwrap()
            .voxels
            .window()
            .is_some()
    );
    call(&mut state, "editor.stop", "{}").unwrap();
    assert_eq!(text(&state), saved);
    let last = state.edit_runtime.world.iter::<Terrain>().next().unwrap().0;
    state.select(Some(last));
    state.delete_selected().unwrap();
    call(&mut state, "voxel.get", r#"{"x":0,"y":0,"z":0}"#).unwrap();
    assert!(state.edit_runtime.voxels.window().is_none());
}

#[test]
fn an_unknown_group_stops_packing() {
    let tmp = TempDir::new("groups");
    sandbox_project(&tmp);
    let mut state = open_with(&tmp.0, &mut SandboxGame);
    let zone = one(&state.edit_runtime.world, "NightZone");
    let names = |name: &str| vec![name.to_string()];
    set(&mut state, zone, "scene.switch", "enable", names("nigth"));
    let error = call(&mut state, "project.pack", "{}").unwrap_err();
    assert!(
        error.contains("nigth") && error.contains("scene `main`"),
        "{error}"
    );
    assert!(!state.pak_path().exists());
    set(&mut state, zone, "scene.switch", "enable", names("night"));
    call(&mut state, "project.pack", "{}").unwrap();

    // The others are looked at, too.
    fs::remove_file(state.pak_path()).unwrap();
    call(&mut state, "scene.load", r#"{"scene":"cellar"}"#).unwrap();
    let stool = all(&state.edit_runtime.world, "Stool")[0];
    set(
        &mut state,
        stool,
        "core.mesh_renderer",
        "mesh",
        "gone.obj".to_string(),
    );
    state.save_scene(&state.scene_path()).unwrap();
    state.open_scene(&mut SandboxGame, "main").unwrap();
    let error = call(&mut state, "project.pack", "{}").unwrap_err();
    assert!(
        error.contains("gone.obj") && error.contains("cellar"),
        "{error}"
    );
}

#[test]
fn night_falls_at_the_end_of_the_island() {
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut game = SandboxGame;
    let mut runtime = load_game(&mut ctx, &mut game, &GameSource::Code).unwrap();
    let mut stand = |runtime: &mut EngineRuntime, x: f64| {
        let player = one(&runtime.world, "Player");
        let place = runtime.world.get_mut::<TransformComponent>(player).unwrap();
        place.position = DVec3::new(x, 12.0, 0.5);
        (0..5).for_each(|_| runtime.step(&mut ctx, &mut game, 1.0 / 60.0));
        let lights = ["SunLight", "MoonLight"].map(|n| one(&runtime.world, n));
        lights.map(|e| !runtime.world.has::<Inactive>(e))
    };
    assert_eq!(stand(&mut runtime, 0.5), [true, false]);
    assert_eq!(stand(&mut runtime, 17.0), [false, true]);
    assert_eq!(
        stand(&mut runtime, 14.7),
        [false, true],
        "between the zones nothing changes"
    );
    assert_eq!(stand(&mut runtime, 12.0), [true, false]);
    // The two others belong to buttons of the menu.
    let switches = runtime.world.iter::<SceneSwitch>();
    let zones = switches.filter(|(e, _)| runtime.world.has::<v2_physics::Trigger>(*e));
    assert_eq!(zones.count(), 2);

    // The sign goes round its post.
    let world = &runtime.world;
    let (post, sign) = (one(world, "SignPost"), one(world, "Sign"));
    let (post, sign) = (
        *world.get::<TransformComponent>(post).unwrap(),
        at(world, sign),
    );
    let away = sign - post.position;
    let expected = post.rotation.rotate_vec3(Vec3::new(0.52, 0.85, 0.0));
    assert!((away.as_vec3() - expected).length() < 1e-4 && away.z.abs() > 0.05);
}
