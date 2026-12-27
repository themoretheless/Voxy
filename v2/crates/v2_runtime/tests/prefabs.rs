//! Prefab files and scenes with links to them. Files are kept in a map.
use std::cell::RefCell;
use std::collections::BTreeMap;
use v2_ecs::{
    DynamicValue, Entity, MeshRenderer, Name, Parent, PrefabInstance, PrefabPart, Reflect,
    TransformComponent, TypeRegistry, World, register_core_types, restore_snapshot,
};
use v2_math::{DVec3, Quat, Vec3};
use v2_physics::{Joint, register_physics_types};
use v2_runtime::SceneDocument;
use v2_runtime::prefab::{Instance, Library};
use v2_world::VoxelWorld;

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(id = "test.motor", category = "Test", persist)]
struct Motor {
    speed: f32,
    radius: f32,
    #[reflect(entity)]
    drives: Vec<Entity>,
    #[reflect(entity)]
    fuel: Option<Entity>,
}

struct Files {
    texts: RefCell<BTreeMap<String, String>>,
    types: TypeRegistry,
}

/// An opened scene and the prefabs it was opened with.
struct Open {
    world: World,
    library: Library,
}

const VOXELS: &str = r#""voxels":{"palette":[],"chunks":[]}"#;

impl Files {
    fn new(files: &[(&str, &str)]) -> Self {
        let mut types = TypeRegistry::new();
        register_core_types(&mut types);
        register_physics_types(&mut types);
        types.register::<Motor>();
        let files = files.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let texts = RefCell::new(files.collect());
        Self { texts, types }
    }

    fn read(&self, key: &str) -> Result<String, String> {
        let text = self.texts.borrow().get(key).cloned();
        text.ok_or_else(|| format!("no file `{key}`"))
    }

    fn write(&self, key: &str, text: &str) {
        self.texts.borrow_mut().insert(key.into(), text.into());
    }

    fn open(&self, text: &str) -> Result<Open, String> {
        let (mut library, mut world) = (Library::default(), World::new());
        let scene = SceneDocument::open(text, &mut library, &self.types, &|k| self.read(k))?;
        restore_snapshot(&scene.entities, &mut world, &self.types).map_err(|e| e.to_string())?;
        Ok(Open { world, library })
    }

    fn save(&self, open: &mut Open) -> String {
        let scene = SceneDocument::capture(&open.world, &VoxelWorld::new(), &self.types);
        let saved = scene.save(&mut open.library, &self.types, &|k| self.read(k));
        saved.unwrap()
    }

    fn reopen(&self, open: &mut Open) -> Open {
        self.open(&self.save(open)).unwrap()
    }

    /// Differences of the instance with this root, as they are saved.
    fn changes(&self, open: &Open, root: Entity) -> Instance {
        open.library
            .instance(&open.world, &self.types, root)
            .unwrap()
    }
}

impl Open {
    fn named(&self, name: &str) -> Vec<Entity> {
        let names = self.world.iter::<Name>().filter(|(_, n)| n.value == name);
        names.map(|(e, _)| e).collect()
    }

    fn one(&self, name: &str) -> Entity {
        let all = self.named(name);
        assert_eq!(all.len(), 1, "{name}");
        all[0]
    }

    fn at(&self, e: Entity) -> DVec3 {
        self.world.get::<TransformComponent>(e).unwrap().position
    }

    fn motor(&mut self, e: Entity) -> &mut Motor {
        self.world.get_mut(e).unwrap()
    }
}

fn prefab(entities: &str, instances: &str) -> String {
    format!(r#"{{"version":3,"entities":[{entities}],"instances":[{instances}]}}"#)
}

fn scene(entities: &str, instances: &str) -> String {
    format!(r#"{{"version":3,"entities":[{entities}],"instances":[{instances}],{VOXELS}}}"#)
}

/// An object with a name, a place and more components.
fn object(id: u32, name: &str, x: f64, parent: Option<u32>, more: &str) -> String {
    let parent = parent.map_or(String::new(), |p| {
        format!(r#","core.parent":{{"entity":{{"entity":{p}}}}}"#)
    });
    format!(
        r#"{{"id":{id},"components":{{"core.name":{{"value":"{name}"}},
        "core.transform":{{"position":[{x},0,0]}}{parent}{more}}}}}"#
    )
}

fn instance(id: u32, key: &str, x: f64, more: &str) -> String {
    format!(r#"{{"id":{id},"prefab":"{key}","position":[{x},0,0]{more}}}"#)
}

/// A car: body 1, wheel 2 on it, hub 3 on the wheel. The motor of the body drives the wheel.
fn car(speed: f32, radius: f32) -> String {
    let motor = format!(
        r#","test.motor":{{"speed":{speed},"radius":{radius},"drives":[{{"entity":2}}],"fuel":{{"entity":3}}}}"#
    );
    let parts = [
        object(1, "Body", 0.0, None, &motor),
        object(2, "Wheel", 1.0, Some(1), ""),
        object(3, "Hub", 1.5, Some(2), ""),
    ];
    prefab(&parts.join(","), "")
}

fn garage() -> Files {
    Files::new(&[("car", &car(1.0, 2.0))])
}

fn set(component: &str, field: &str, value: &str) -> String {
    format!(r#"{{"set":{{"{component}":{{"{field}":{value}}}}}}}"#)
}

#[test]
fn prefab_follows_its_source() {
    let files = garage();
    let two = [instance(1, "car", 10.0, ""), instance(2, "car", 20.0, "")];
    let mut open = files.open(&scene("", &two.join(","))).unwrap();
    let bodies = open.named("Body");
    assert_eq!(
        bodies.iter().map(|&e| open.at(e).x).collect::<Vec<_>>(),
        [10.0, 20.0]
    );
    assert_eq!(open.named("Hub").len(), 2);
    open.motor(bodies[1]).speed = 5.0;
    let text = files.save(&mut open);
    assert_eq!(
        text.matches("Wheel").count(),
        0,
        "a link, not a copy: {text}"
    );

    files.write("car", &car(7.0, 9.0).replace("Hub", "Axle"));
    let mut open = files.open(&text).unwrap();
    let motors = open.named("Body").into_iter().map(|e| {
        let m = open.world.get::<Motor>(e).unwrap();
        (m.speed, m.radius)
    });
    assert_eq!(motors.collect::<Vec<_>>(), [(7.0, 9.0), (5.0, 9.0)]);
    assert_eq!(open.named("Axle").len(), 2);
    // Nothing else counts as changed now.
    assert_eq!(files.save(&mut open), text);
}

#[test]
fn a_new_part_of_the_source_appears_in_old_scenes() {
    let files = garage();
    let mut open = files
        .open(&scene("", &instance(1, "car", 0.0, "")))
        .unwrap();
    let text = files.save(&mut open);
    let horn = object(9, "Horn", 0.5, Some(1), "");
    files.write("car", &car(1.0, 2.0).replacen('[', &format!("[{horn},"), 1));
    let mut open = files.open(&text).unwrap();
    let (horn, body) = (open.one("Horn"), open.one("Body"));
    assert_eq!(open.world.get::<Parent>(horn).unwrap().entity, body);
    // One that is gone from the source goes everywhere.
    let text = files.save(&mut open);
    files.write("car", &car(1.0, 2.0));
    assert!(files.open(&text).unwrap().named("Horn").is_empty());
}

#[test]
fn references_stay_inside_the_instance() {
    let files = garage();
    let two = [instance(1, "car", 0.0, ""), instance(2, "car", 5.0, "")];
    let mut open = files.open(&scene("", &two.join(","))).unwrap();
    for _ in 0..2 {
        for body in open.named("Body") {
            let below = open.world.descendants(body);
            let motor = open.motor(body);
            assert_eq!(
                (&motor.drives[..], motor.fuel),
                (&below[..1], Some(below[1]))
            );
        }
        // The order in the file means nothing.
        let (a, b) = (
            object(2, "Wheel", 1.0, Some(1), ""),
            object(3, "Hub", 1.5, Some(2), ""),
        );
        let turned = car(1.0, 2.0)
            .replace(&a, "@")
            .replace(&b, &a)
            .replace('@', &b);
        assert!(turned.find("Hub") < turned.find("Wheel"));
        let text = files.save(&mut open);
        files.write("car", &turned);
        open = files.open(&text).unwrap();
        assert_eq!(files.save(&mut open), text);
    }
}

#[test]
fn a_reference_out_of_the_instance_survives() {
    let files = garage();
    let tank = object(50, "Tank", 9.0, None, "");
    let mut open = files
        .open(&scene(&tank, &instance(1, "car", 0.0, "")))
        .unwrap();
    let (body, tank) = (open.one("Body"), open.one("Tank"));
    open.motor(body).fuel = Some(tank);
    let other = |open: &Open, e| open.world.get::<Motor>(e).unwrap().fuel;
    let mut open = files.reopen(&mut open);
    assert_eq!(other(&open, open.one("Body")), Some(open.one("Tank")));
    // And from outside to a part.
    let (hub, tank) = (open.one("Hub"), open.one("Tank"));
    open.world.insert(tank, Parent { entity: hub });
    let open = files.reopen(&mut open);
    let parent = open.world.get::<Parent>(open.one("Tank")).unwrap().entity;
    assert_eq!(parent, open.one("Hub"));
}

/// Street: a lamp and two cars, the second of which is faster. City: two streets.
fn city() -> Files {
    let fast = format!(
        r#","overrides":{{"1":{}}}"#,
        set("test.motor", "speed", "3")
    );
    let ids = |a: u32| format!(r#","ids":{{"1":{},"2":{},"3":{}}}"#, a, a + 1, a + 2);
    let cars = [
        instance(5, "car", 2.0, &format!(r#","parent":1{}"#, ids(10))),
        instance(6, "car", 4.0, &format!(r#","parent":1{}{fast}"#, ids(20))),
    ];
    let lamp = r#","test.motor":{"fuel":{"entity":22}}"#;
    let street = prefab(&object(1, "Lamp", 0.0, None, lamp), &cars.join(","));
    let speed = set("test.motor", "speed", "8");
    let more = format!(r#","parent":1,"overrides":{{"5/1":{speed}}}"#);
    let streets = [
        instance(2, "street", 100.0, &more),
        instance(3, "street", 200.0, r#","parent":1"#),
    ];
    let city = prefab(&object(1, "City", 0.0, None, ""), &streets.join(","));
    Files::new(&[
        ("car", &car(1.0, 2.0)),
        ("street", &street),
        ("city", &city),
    ])
}

#[test]
fn nested_overrides_survive_save_and_load() {
    let files = city();
    let wheel = set("core.name", "value", r#""Square""#);
    let speed = set("test.motor", "speed", "77");
    let more = format!(r#","overrides":{{"2/5/2":{wheel},"3/5/1":{speed}}}"#);
    let mut open = files
        .open(&scene("", &instance(1, "city", 1000.0, &more)))
        .unwrap();
    for _ in 0..3 {
        let mut speeds: Vec<_> = (open.world.iter::<Motor>())
            .filter(|(_, m)| m.speed > 0.0)
            .map(|(e, m)| (open.at(e).x, m.speed))
            .collect();
        speeds.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(
            speeds,
            [(1102.0, 8.0), (1104.0, 3.0), (1202.0, 77.0), (1204.0, 3.0)]
        );
        assert_eq!(
            (open.named("Wheel").len(), open.named("Square").len()),
            (3, 1)
        );
        // References that cross from one prefab to the other inside of it.
        for lamp in open.named("Lamp") {
            let hub = open.world.get::<Motor>(lamp).unwrap().fuel.unwrap();
            assert_eq!(open.world.get::<Name>(hub).unwrap().value, "Hub");
            assert_eq!(open.at(hub).x - open.at(lamp).x, 5.5);
        }
        let changes = files.changes(&open, open.one("City"));
        let paths: Vec<_> = changes.overrides.keys().collect();
        assert_eq!(paths, ["2/5/2", "3/5/1"]);
        open = files.reopen(&mut open);
    }
}

#[test]
fn a_value_put_back_drops_the_override() {
    let files = garage();
    let mut open = files
        .open(&scene("", &instance(1, "car", 0.0, "")))
        .unwrap();
    let clean = files.save(&mut open);
    let (body, wheel, hub) = (open.one("Body"), open.one("Wheel"), open.one("Hub"));
    let drives = open.motor(body).drives.clone();
    open.motor(body).drives.push(hub);
    open.world.insert(wheel, MeshRenderer::default());
    open.world.remove::<Name>(hub);
    let mut open = files.reopen(&mut open);
    let body = open.one("Body");
    let changes = files.changes(&open, body).overrides;
    assert_eq!(
        changes["1"].set["test.motor"].len(),
        1,
        "lists count as a whole"
    );
    assert!(changes["2"].added.contains_key("core.mesh_renderer"));
    assert!(changes["3"].removed.contains("core.name"));

    let below = open.world.descendants(body);
    assert_eq!(open.motor(body).drives, below);
    open.motor(body).drives.truncate(drives.len());
    open.world.remove::<MeshRenderer>(below[0]);
    open.world.insert(below[1], Name::new("Hub"));
    assert!(files.changes(&open, body).overrides.is_empty());
    assert_eq!(files.save(&mut open), clean);
}

#[test]
fn moving_an_instance_makes_no_part_overrides() {
    let light = r#","core.directional_light":{"direction":[0.3,0.7,0.11],"color":[0.1,0.2,0.3,1]}"#;
    let joint = r#","physics.joint":{"to_world":true,"target_anchor":[1.5,2,0.25]}"#;
    let parts = [
        object(1, "Post", 0.0, None, light),
        object(2, "Sign", 3.7, Some(1), joint),
        object(3, "Bell", -80.3, Some(2), ""),
    ];
    let files = Files::new(&[("post", &prefab(&parts.join(","), ""))]);
    let far = instance(1, "post", 1e6, "");
    let mut open = files.open(&scene("", &far)).unwrap();
    let mut seed = 5u32;
    let mut r = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
    };
    let post = open.one("Post");
    for i in 0..100 {
        let below = open.world.descendants(post);
        let before = *open.world.get::<TransformComponent>(post).unwrap();
        let after = open.world.get_mut::<TransformComponent>(post).unwrap();
        after.position += Vec3::new(r(), r(), r()).as_dvec3() * 50.0;
        after.rotation = Quat::from_euler_yxz(r() * 3.0, r(), r());
        let after = *after;
        for e in below {
            let tr = open.world.get_mut::<TransformComponent>(e).unwrap();
            tr.set_local_pose(&after, before.local_pose(tr));
        }
        // The editor does not move the world end of a joint, so that is a change.
        let changes = files.changes(&open, post).overrides;
        let joints = changes
            .values()
            .filter(|c| c.set.contains_key("physics.joint"));
        assert_eq!((changes.len(), joints.count()), (1, 1), "{i} {changes:?}");
        let sign = open.one("Sign");
        let pose = |c: &TransformComponent| (c.position, c.rotation);
        let root = pose(open.world.get(post).unwrap());
        let joint = open.world.get_mut::<Joint>(sign).unwrap();
        joint.target_anchor = root.0 + root.1.rotate_vec3(Vec3::new(1.5, 2.0, 0.25)).as_dvec3();
        joint.axis = root.1.rotate_vec3(Vec3::Y);
        joint.rest_rotation = root.1;
        assert!(files.changes(&open, post).overrides.is_empty(), "{i}");
    }
    // A real move is one, however small.
    let bell = open.one("Bell");
    let place = open.world.get_mut::<TransformComponent>(bell).unwrap();
    place.position.y += 0.01;
    let place = place.position;
    let mut again = files.reopen(&mut open);
    let (post, bell) = (again.one("Post"), again.one("Bell"));
    assert!((again.at(bell) - place).length() < 1e-4);
    let changes = files.changes(&again, post).overrides;
    assert_eq!(changes.keys().collect::<Vec<_>>(), ["3"]);
    assert_eq!(
        changes["3"].set["core.transform"].len(),
        1,
        "only the place"
    );
    // Every opening gives the same world.
    let text = files.save(&mut again);
    assert_eq!(files.save(&mut files.open(&text).unwrap()), text);
}

#[test]
fn a_deleted_part_stays_deleted() {
    let files = garage();
    let mut open = files
        .open(&scene("", &instance(1, "car", 0.0, "")))
        .unwrap();
    let wheel = open.one("Wheel");
    open.world.despawn_tree(wheel);
    for _ in 0..2 {
        let body = open.one("Body");
        assert_eq!(open.world.entities(), [body]);
        let motor = open.motor(body).clone();
        assert!(motor.drives.iter().all(|e| !open.world.is_alive(*e)));
        assert_eq!(motor.fuel.filter(|&e| open.world.is_alive(e)), None);
        let overrides = files.changes(&open, body).overrides;
        assert_eq!(overrides.len(), 1, "{overrides:?}");
        assert!(overrides["2"].deleted, "the hub goes without saying");
        open = files.reopen(&mut open);
    }

    // What was moved away before stays, on the other object or on nothing.
    let mut open = files
        .open(&scene("", &instance(1, "car", 0.0, "")))
        .unwrap();
    let (body, wheel, hub) = (open.one("Body"), open.one("Wheel"), open.one("Hub"));
    open.world.insert(hub, Parent { entity: body });
    open.world.despawn(wheel);
    let mut open = files.reopen(&mut open);
    let (hub, body) = (open.one("Hub"), open.one("Body"));
    assert_eq!(open.world.get::<Parent>(hub).unwrap().entity, body);
    open.world.insert(hub, Parent::default());
    let open = files.reopen(&mut open);
    assert!(
        !open
            .world
            .get::<Parent>(open.one("Hub"))
            .unwrap()
            .entity
            .is_valid()
    );

    let mut open = files
        .open(&scene("", &instance(1, "car", 0.0, "")))
        .unwrap();
    open.world.despawn(open.one("Wheel"));
    let open = files.reopen(&mut open);
    assert_eq!(
        open.named("Hub").len(),
        1,
        "its parent went, but not the hub"
    );
}

#[test]
fn an_object_below_a_part_stays_in_the_scene() {
    let files = garage();
    let mut open = files
        .open(&scene("", &instance(1, "car", 4.0, "")))
        .unwrap();
    let (hub, bird) = (open.one("Hub"), open.world.spawn());
    open.world.insert(bird, Name::new("Bird"));
    open.world.insert(bird, TransformComponent::default());
    open.world.insert(bird, Parent { entity: hub });
    let text = files.save(&mut open);
    assert!(text.contains("Bird") && !text.contains("Hub"));
    let open = files.open(&text).unwrap();
    let bird = open.one("Bird");
    assert!(!open.world.has::<PrefabPart>(bird));
    let parent = open.world.get::<Parent>(bird).unwrap().entity;
    assert_eq!(parent, open.one("Hub"));
    assert!(files.changes(&open, open.one("Body")).overrides.is_empty());
}

#[test]
fn strays_and_second_copies_are_ordinary_objects() {
    let files = garage();
    let mut open = files
        .open(&scene("", &instance(1, "car", 4.0, "")))
        .unwrap();
    let body = open.one("Body");
    for (path, root) in [("2", body), ("77", body), ("1", Entity::INVALID)] {
        let e = open.world.spawn();
        open.world.insert(e, Name::new("Stray"));
        let path = path.to_string();
        open.world.insert(e, PrefabPart { root, path });
    }
    let open = files.reopen(&mut open);
    assert_eq!(
        (open.named("Stray").len(), open.named("Wheel").len()),
        (3, 1)
    );
    let wheel = open.world.get::<PrefabPart>(open.one("Wheel"));
    assert!(wheel.is_some(), "the older one is the part");
    assert_eq!(open.world.iter::<PrefabPart>().count(), 3);
    assert_eq!(open.world.iter::<PrefabInstance>().count(), 1);
}

#[test]
fn a_scene_without_prefabs_is_saved_as_before() {
    let files = garage();
    let mut world = World::new();
    let e = world.spawn();
    world.insert(e, Name::new("Alone"));
    let plain = SceneDocument::capture(&world, &VoxelWorld::new(), &files.types);
    let library = Library::default();
    let mut open = Open { world, library };
    assert_eq!(files.save(&mut open), plain.to_json().unwrap());
    assert!(files.open(&plain.to_json().unwrap()).is_ok());
}

#[test]
fn bad_prefabs_are_refused() {
    let one = |more: &str| scene("", &instance(1, "car", 0.0, more));
    let check = |files: &Files, text: &str, why: &[&str]| {
        let error = files.open(text).err().unwrap_or_else(|| panic!("{why:?}"));
        assert!(why.iter().all(|w| error.contains(w)), "{why:?}: {error}");
    };
    let over = |path: &str, change: &str| format!(r#","overrides":{{"{path}":{change}}}"#);
    let speed = set("test.motor", "speed", "1");
    let files = garage();
    for (more, why) in [
        (over("4", &speed), &["car", "`4`", "not there"][..]),
        (over("2", &speed), &["`2`", "has no `test.motor`"]),
        (
            over("1", &set("test.motor", "sped", "1")),
            &["no field `sped`"],
        ),
        (
            over("1", &set("test.motor", "speed", r#""x""#)),
            &["`1`", "expected"],
        ),
        (over("1", r#"{"deleted":true}"#), &["root"]),
        (
            over("2", r#"{"removed":["test.motor"]}"#),
            &["no `test.motor`"],
        ),
        (
            over("2", r#"{"added":{"test.nothing":{}}}"#),
            &["test.nothing"],
        ),
        (over("2", r#"{"delete":true}"#), &["no `delete`"]),
        (r#","ids":{"1":3,"2":3}"#.into(), &["3 is used twice"]),
        (r#","ids":{"1":"x"}"#.into(), &["no id"]),
        (r#","parent":44"#.into(), &["#44"]),
        (r#","parent":"x""#.into(), &["parent"]),
        (r#","rotation":[1]"#.into(), &["rotation"]),
    ] {
        check(&files, &one(&more), why);
    }
    let twice = [instance(1, "car", 0.0, ""), instance(1, "car", 0.0, "")].join(",");
    check(&files, &scene("", &twice), &["1 is used twice"]);
    let same = [object(4, "A", 0.0, None, ""), object(4, "B", 0.0, None, "")].join(",");
    check(&files, &scene(&same, ""), &["4 is used twice"]);
    check(&files, &scene(r#"{"components":{}}"#, ""), &["no id"]);
    check(
        &files,
        &one("").replace("car", "cart"),
        &["cart", "no file"],
    );
    check(
        &files,
        &one("").replace(&format!(",{VOXELS}"), ""),
        &["voxels"],
    );
    check(&files, &one("").replace(":3,", ":4,"), &["version 4"]);

    let own = |id: u32, parent| object(id, "P", 0.0, parent, "");
    let turned = own(1, None).replace("[0,0,0]", r#"[0,0,0],"rotation":[0,1,0,1]"#);
    for (text, why) in [
        (prefab(&[own(1, None), own(2, None)].join(","), ""), "has 2"),
        (prefab("", ""), "has 0"),
        (prefab(&[own(1, None), own(2, Some(9))].join(","), ""), "#9"),
        (
            prefab(
                &[own(1, None), own(2, Some(3)), own(3, Some(2))].join(","),
                "",
            ),
            "on itself",
        ),
        (prefab(&object(1, "P", 1.0, None, ""), ""), "origin"),
        (prefab(&turned, ""), "turned"),
        (prefab(&own(1, None), "").replace(":3,", ":2,"), "version"),
        ("{".into(), "car"),
    ] {
        check(&Files::new(&[("car", &text)]), &one(""), &["`car`", why]);
    }
}

#[test]
fn nesting_has_an_end() {
    let link = |to: &str| prefab("", &instance(1, to, 0.0, ""));
    let files = Files::new(&[("a", &link("b")), ("b", &link("c")), ("c", &link("a"))]);
    let start = |key: &str| scene("", &instance(1, key, 0.0, ""));
    let error = files.open(&start("a")).err().unwrap();
    assert!(error.contains("a -> b -> c -> a"), "{error}");

    let files = garage();
    files.write("p0", &car(1.0, 1.0));
    for i in 1..33 {
        files.write(&format!("p{i}"), &link(&format!("p{}", i - 1)));
    }
    assert_eq!(files.open(&start("p31")).unwrap().named("Hub").len(), 1);
    let too_deep = |text: &str| files.open(text).err().is_some_and(|e| e.contains("deeper"));
    assert!(too_deep(&start("p32")));
    // Also when most of it is known already.
    let both = [instance(1, "p31", 0.0, ""), instance(2, "p32", 0.0, "")].join(",");
    assert!(too_deep(&scene("", &both)));

    // Each level has 20 times as many: refused before anything of the kind is built.
    let many = |to: &str| {
        let all = (2..22).map(|i| instance(i, to, 0.0, r#","parent":1"#));
        prefab(
            &object(1, "Top", 0.0, None, ""),
            &all.collect::<Vec<_>>().join(","),
        )
    };
    for (key, to) in [("m1", "car"), ("m2", "m1"), ("m3", "m2"), ("m4", "m3")] {
        files.write(key, &many(to));
    }
    assert!(files.open(&start("m2")).is_ok());
    let error = files.open(&start("m4")).err().unwrap();
    assert!(error.contains("4096"), "{error}");
    // Few objects each, but too many instances.
    files.write("one", &prefab(&object(1, "One", 0.0, None, ""), ""));
    let row = |count: u32| {
        let all: Vec<_> = (0..count).map(|i| instance(i, "one", 0.0, "")).collect();
        scene("", &all.join(","))
    };
    assert!(files.open(&row(4096)).is_ok());
    assert!(files.open(&row(4097)).is_err());
}

#[test]
fn an_added_component_with_a_place_moves_with_the_instance() {
    let files = Files::new(&[(
        "bare",
        &prefab(
            &[
                object(1, "Root", 0.0, None, ""),
                r#"{"id":2,"components":{"core.name":{"value":"Bare"},"core.parent":{"entity":{"entity":1}}}}"#.into(),
            ]
            .join(","),
            "",
        ),
    )]);
    let mut open = files
        .open(&scene("", &instance(1, "bare", 10.0, "")))
        .unwrap();
    let bare = open.one("Bare");
    let at = DVec3::new(12.0, 1.0, 0.0);
    open.world
        .insert(bare, TransformComponent::from_position(at));
    let root = open.one("Root");
    let changes = files.changes(&open, root);
    let DynamicValue::Map(place) = &changes.overrides["2"].added["core.transform"] else {
        panic!("{changes:?}");
    };
    assert_eq!(place["position"], DVec3::new(2.0, 1.0, 0.0).to_dynamic());
    let open = files.reopen(&mut open);
    assert_eq!(open.at(open.one("Bare")), at);
}

#[test]
fn new_parts_never_share_an_id() {
    let files = garage();
    let last = u32::MAX - 1;
    let open = |id: u32| {
        let ids = format!(r#","ids":{{"1":{id}}}"#);
        files.open(&scene("", &instance(1, "car", 0.0, &ids)))
    };
    assert_eq!(open(last - 2).unwrap().world.entities().len(), 3);
    for id in [last - 1, last] {
        let error = open(id).err().unwrap();
        assert!(error.contains("no ids left"), "{error}");
    }
}

/// Quadratic work would take minutes here.
#[test]
fn a_long_chain_of_parts_opens_quickly() {
    let parts = (0..40_000).map(|i: u32| object(i, "Link", 0.0, i.checked_sub(1), ""));
    let parts: Vec<String> = parts.collect();
    let files = Files::new(&[("chain", &prefab(&parts.join(","), ""))]);
    let cut = r#","overrides":{"30000":{"deleted":true}}"#;
    let start = std::time::Instant::now();
    let open = files.open(&scene("", &instance(1, "chain", 0.0, cut)));
    assert_eq!(open.unwrap().world.entities().len(), 30_000);
    let took = start.elapsed().as_secs();
    assert!(took < 30, "{took} s");
}

#[test]
fn a_part_far_from_the_root_moves_along_without_a_change() {
    let parts = [
        object(1, "Post", 0.0, None, ""),
        object(2, "End", 30000.7, Some(1), ""),
    ];
    let files = Files::new(&[("line", &prefab(&parts.join(","), ""))]);
    let one = instance(1, "line", 0.0, "");
    let mut open = files.open(&scene("", &one)).unwrap();
    let (post, end) = (open.one("Post"), open.one("End"));
    for i in 0..200 {
        let before = *open.world.get::<TransformComponent>(post).unwrap();
        let after = open.world.get_mut::<TransformComponent>(post).unwrap();
        after.rotation = Quat::from_euler_yxz(i as f32 * 0.37, i as f32 * 0.11, 0.2);
        let after = *after;
        let tr = open.world.get_mut::<TransformComponent>(end).unwrap();
        tr.set_local_pose(&after, before.local_pose(tr));
        // Saved in between, as people do.
        open = files.reopen(&mut open);
        assert!(files.changes(&open, post).overrides.is_empty(), "{i}");
    }
}

#[test]
fn a_scene_has_a_limit_of_objects() {
    let parts = (0..50).map(|i: u32| object(i, "Part", 0.0, (i > 0).then_some(0), ""));
    let parts: Vec<String> = parts.collect();
    let files = Files::new(&[("fifty", &prefab(&parts.join(","), ""))]);
    let row = |count: u32| {
        let all: Vec<_> = (0..count).map(|i| instance(i, "fifty", 0.0, "")).collect();
        scene("", &all.join(","))
    };
    assert!(files.open(&row(1310)).is_ok());
    let error = files.open(&row(1311)).err().unwrap();
    assert!(error.contains("65536 objects"), "{error}");
}
