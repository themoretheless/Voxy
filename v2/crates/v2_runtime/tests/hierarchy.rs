//! Objects that hang on others, objects that are switched off, and switches.
use v2_audio::{AudioListener, AudioSource, sync_audio_world};
use v2_ecs::{
    Active, Camera3D, DirectionalLight, Entity, Inactive, MeshRenderer, Name, Parent,
    TransformComponent, World,
};
use v2_math::{DVec3, IVec3, Quat, Ray, Vec3};
use v2_physics::{
    BoxCollider, CharacterController, Joint, Mover, PickHit, RigidBody, SceneGroup, SceneSwitch,
    Trigger, apply_switch, body_of, check_switches, pick_entity_or_voxel, pick_zone,
};
use v2_runtime::{EngineContext, EngineRuntime, GamePlugin, InputState, capture_frame};
use v2_world::{BlockId, VoxelWorld};

const DT: f32 = 1.0 / 60.0;

/// A game that does one thing per step.
struct Script<F>(F);

impl<F: FnMut(&mut World)> GamePlugin for Script<F> {
    fn name(&self) -> &'static str {
        "script"
    }
    fn setup_world(&mut self, _: &mut World, _: &mut VoxelWorld) {}
    fn fixed_update(&mut self, world: &mut World, _: &mut VoxelWorld, _: &InputState, _: f32) {
        (self.0)(world);
    }
}

struct Sim {
    ctx: EngineContext,
    game: EngineRuntime,
}

impl Sim {
    fn new() -> Self {
        let ctx = EngineContext::new_headless().unwrap();
        let game = EngineRuntime::new(&ctx).unwrap();
        Self { ctx, game }
    }

    fn step(&mut self, act: impl FnMut(&mut World)) {
        self.game.step(&mut self.ctx, &mut Script(act), DT);
    }

    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step(|_| {});
        }
    }

    fn object(&mut self, at: DVec3, parent: Option<Entity>) -> Entity {
        let world = &mut self.game.world;
        let e = world.spawn();
        world.insert(e, TransformComponent::from_position(at));
        if let Some(entity) = parent {
            world.insert(e, Parent { entity });
        }
        e
    }

    fn solid(&mut self, at: DVec3, half_extents: Vec3, parent: Option<Entity>) -> Entity {
        let e = self.object(at, parent);
        let is_static = true;
        let collider = BoxCollider {
            half_extents,
            is_static,
        };
        self.game.world.insert(e, collider);
        e
    }

    fn body(&mut self, at: DVec3) -> Entity {
        let e = self.solid(at, Vec3::splat(0.5), None);
        self.game.world.get_mut::<BoxCollider>(e).unwrap().is_static = false;
        self.game.world.insert(e, RigidBody::default());
        e
    }

    fn at(&self, e: Entity) -> TransformComponent {
        *self.game.world.get(e).unwrap()
    }

    fn switch(&mut self, e: Entity, on: bool) {
        self.game.world.insert(e, Active { on });
    }
}

fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

fn random() -> impl FnMut() -> f32 {
    let mut seed = 7u32;
    move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
    }
}

fn place(world: &mut World, e: Entity) -> &mut TransformComponent {
    world.get_mut(e).unwrap()
}

#[test]
fn children_follow_a_parent_moved_by_the_game() {
    let mut sim = Sim::new();
    let top = sim.object(v(1.0, 2.0, 3.0), None);
    let middle = sim.object(v(2.0, 2.0, 3.0), Some(top));
    let leaf = sim.object(v(2.0, 4.0, 3.0), Some(middle));
    let size = Vec3::new(1.0, 2.0, 0.5);
    place(&mut sim.game.world, leaf).scale = size;
    let turn = Quat::from_euler_yxz(1.2, 0.4, -0.7);
    let before = [top, middle, leaf].map(|e| sim.at(e));
    sim.step(|world| {
        let tr = place(world, top);
        tr.position = v(-5.0, 0.5, 9.0);
        (tr.rotation, tr.scale) = (turn, Vec3::splat(3.0));
    });
    let now = [top, middle, leaf].map(|e| sim.at(e));
    let mut wanted = before;
    wanted[1].set_local_pose(&now[0], before[0].local_pose(&before[1]));
    wanted[2].set_local_pose(&wanted[1].clone(), before[1].local_pose(&before[2]));
    assert_eq!(now[1..], wanted[1..]);
    assert_eq!(now[2].scale, size, "a parent does not scale its children");
}

#[test]
fn an_object_without_a_place_passes_the_movement_on() {
    let mut sim = Sim::new();
    let ship = sim.object(DVec3::ZERO, None);
    let folder = sim.object(DVec3::ZERO, Some(ship));
    let inner = sim.object(DVec3::ZERO, Some(folder));
    for e in [folder, inner] {
        sim.game.world.remove::<TransformComponent>(e);
    }
    let lamp = sim.object(v(1.0, 2.0, 3.0), Some(inner));
    sim.run(1);
    sim.step(|world| place(world, ship).position.x += 5.0);
    assert_eq!(sim.at(lamp).position, v(6.0, 2.0, 3.0));
}

#[test]
fn a_child_moved_by_the_game_keeps_its_new_place() {
    let mut sim = Sim::new();
    let house = sim.object(DVec3::ZERO, None);
    let door = sim.object(v(2.0, 0.0, 0.0), Some(house));
    let cat = sim.object(v(1.0, 0.0, 0.0), Some(house));
    let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    // The cat walks, the door turns on its place, and the house goes away with both.
    sim.step(|world| {
        place(world, house).position = v(0.0, 5.0, 0.0);
        place(world, cat).position = v(-3.0, 5.0, 0.0);
        place(world, door).rotation = quarter;
    });
    assert_eq!(sim.at(cat).position, v(-3.0, 5.0, 0.0));
    assert_eq!(sim.at(door).position, v(2.0, 5.0, 0.0));
    assert_eq!(sim.at(door).rotation, quarter);
    sim.step(|world| place(world, house).position = v(1.0, 5.0, 0.0));
    assert_eq!(sim.at(cat).position, v(-2.0, 5.0, 0.0));
    assert_eq!(sim.at(door).rotation, quarter);

    // Another parent takes over from where the object is.
    let other = sim.object(v(9.0, 0.0, 0.0), None);
    sim.step(|world| {
        world.insert(cat, Parent { entity: other });
    });
    sim.step(|world| {
        place(world, house).position = DVec3::ZERO;
        place(world, other).position = v(9.0, 1.0, 0.0);
    });
    assert_eq!(sim.at(cat).position, v(-2.0, 6.0, 0.0));
    // Without one it stays.
    sim.step(|world| {
        world.remove::<Parent>(cat);
    });
    sim.step(|world| place(world, other).position = DVec3::ZERO);
    assert_eq!(sim.at(cat).position, v(-2.0, 6.0, 0.0));
}

#[test]
fn nothing_drifts_at_rest() {
    let mut sim = Sim::new();
    let mut r = random();
    let mut all = Vec::new();
    for far in [0.0, 1e7] {
        for i in 0..40 {
            let at = v(r() as f64 * 9.0 + far, r() as f64 * 9.0, r() as f64 * 9.0);
            let parent = (i % 20 > 0).then(|| all[all.len() - 1 - i % 3 % (i % 20).max(1)]);
            let e = sim.object(at, parent);
            let turn = Quat::from_euler_yxz(r() * 3.0, r(), r());
            place(&mut sim.game.world, e).rotation = turn;
            all.push(e);
        }
    }
    let poses = |sim: &Sim| all.iter().map(|&e| sim.at(e)).collect::<Vec<_>>();
    let before = poses(&sim);
    sim.run(2);
    let start = sim.game.world.tick();
    sim.run(10_000);
    assert_eq!(poses(&sim), before);
    let world = &sim.game.world;
    assert!(world.changed_since::<TransformComponent>(start).is_empty());

    // Neither does going there and back.
    let tops: Vec<Entity> = all.iter().copied().step_by(20).collect();
    let mut round_trip = || {
        for way in [4.0, -4.0] {
            sim.step(|world| tops.iter().for_each(|&e| place(world, e).position.x += way));
        }
        poses(&sim)
    };
    let first = round_trip();
    for (a, b) in first.iter().zip(&before) {
        assert!((a.position - b.position).length() < 1e-4, "{a:?} {b:?}");
    }
    (0..1000).for_each(|_| drop(round_trip()));
    assert_eq!(round_trip(), first);
}

/// Parents, places and turns as plain matrices.
#[test]
fn random_trees_move_like_matrices() {
    let mut r = random();
    let mut sim = Sim::new();
    let turned = |q: Quat, p: [f64; 3]| {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| q.rotate_vec3(a).to_array());
        [0, 1, 2].map(|i| (0..3).map(|k| axes[k][i] as f64 * p[k]).sum::<f64>())
    };
    for round in 0..300 {
        sim.game.world = World::new();
        let count = 2 + (r().abs() * 30.0) as usize;
        let mut any = |n: usize| ((r() * 0.5 + 0.5) * n as f32) as usize % n;
        let mut above: Vec<Option<usize>> = vec![None];
        above.extend((1..count).map(|i| (any(8) > 0).then(|| any(i))));
        // Children may be older than their parents.
        let mut order: Vec<usize> = (0..count).collect();
        (1..count).for_each(|i| order.swap(i, any(i + 1)));
        let mut spawned = vec![Entity::INVALID; count];
        for &i in &order {
            spawned[i] = sim.object(DVec3::ZERO, None);
        }
        // The model keeps local places, like a matrix graph does.
        let mut local = Vec::new();
        for i in 0..count {
            let at = [r(), r(), r()].map(|x| x as f64 * 5.0);
            local.push((at, Quat::from_euler_yxz(r() * 3.0, r() * 1.5, r() * 3.0)));
            if let Some(p) = above[i] {
                let entity = spawned[p];
                sim.game.world.insert(spawned[i], Parent { entity });
            }
        }
        let model = |local: &[([f64; 3], Quat)]| {
            let mut out: Vec<([f64; 3], Quat)> = Vec::new();
            for (i, &(at, turn)) in local.iter().enumerate() {
                out.push(above[i].map_or((at, turn), |p| {
                    let (origin, frame) = out[p];
                    let way = turned(frame, at);
                    ([0, 1, 2].map(|k| origin[k] + way[k]), frame * turn)
                }));
            }
            out
        };
        for (i, (at, turn)) in model(&local).into_iter().enumerate() {
            let tr = place(&mut sim.game.world, spawned[i]);
            (tr.position, tr.rotation) = (v(at[0], at[1], at[2]), turn.normalize());
        }
        sim.game.start(&mut sim.ctx);
        for _ in 0..6 {
            // Some objects get a new place in their parents, the parents first.
            let mut moved = Vec::new();
            for (i, own) in local.iter_mut().enumerate() {
                if r() > 0.6 {
                    let at = [r(), r(), r()].map(|x| x as f64 * 5.0);
                    let turn = Quat::from_euler_yxz(r() * 3.0, r() * 1.5, r() * 3.0);
                    *own = (at, turn);
                    moved.push(i);
                }
            }
            let wanted = model(&local);
            sim.step(|world| {
                for &i in &moved {
                    let (at, turn) = wanted[i];
                    let tr = place(world, spawned[i]);
                    (tr.position, tr.rotation) = (v(at[0], at[1], at[2]), turn.normalize());
                }
            });
            for (i, (at, turn)) in wanted.into_iter().enumerate() {
                let tr = sim.at(spawned[i]);
                let apart = (tr.position - v(at[0], at[1], at[2])).length();
                let twist = tr.rotation.dot(turn.normalize()).abs();
                assert!(
                    apart < 1e-4 && twist > 0.99999,
                    "{round} {i} {apart} {twist}"
                );
            }
        }
    }
}

#[test]
fn a_hat_follows_a_character() {
    let mut sim = Sim::new();
    sim.solid(v(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0), None);
    let player = sim.object(v(0.0, 0.85, 0.0), None);
    sim.game
        .world
        .insert(player, CharacterController::default());
    let hat = sim.object(v(0.0, 1.9, 0.0), Some(player));
    let feather = sim.object(v(0.0, 2.1, 0.1), Some(hat));
    for _ in 0..60 {
        sim.step(|world| {
            let cc = world.get_mut::<CharacterController>(player).unwrap();
            cc.velocity.x = 4.0;
        });
        // In the same step, not one behind.
        let at = sim.at(player).position;
        assert!((sim.at(hat).position - at - v(0.0, 1.05, 0.0)).length() < 1e-5);
        assert!((sim.at(feather).position - at - v(0.0, 1.25, 0.1)).length() < 1e-5);
    }
    assert!(sim.at(player).position.x > 3.5);
}

#[test]
fn parts_of_a_body_are_carried_once() {
    let mut sim = Sim::new();
    let ship = sim.object(DVec3::ZERO, None);
    let body = sim.body(v(0.0, 50.0, 0.0));
    let part = sim.solid(v(1.0, 50.0, 0.0), Vec3::splat(0.3), Some(body));
    let lamp = sim.object(v(1.0, 51.0, 0.0), Some(part));
    sim.game.world.insert(body, Parent { entity: ship });
    let rb = sim.game.world.get_mut::<RigidBody>(body).unwrap();
    rb.angular_velocity = Vec3::new(1.0, 2.0, 0.5);
    let local = |sim: &Sim, e: Entity| sim.at(body).local_pose(&sim.at(e));
    let (part_at, lamp_at) = (local(&sim, part), local(&sim, lamp));
    for i in 0..60 {
        // The body goes its own way, whatever it hangs on.
        sim.step(|world| place(world, ship).position.x += 1.0);
        for (e, (at, _)) in [(part, part_at), (lamp, lamp_at)] {
            assert!((local(&sim, e).0 - at).length() < 1e-4, "{i}");
        }
    }
    let tr = sim.at(body);
    assert!(tr.position.x.abs() < 1.0 && tr.position.y < 45.0, "{tr:?}");

    // Switched off, it is an object like any other and takes its parts along.
    sim.switch(body, false);
    sim.run(1);
    sim.step(|world| place(world, body).position = v(0.0, 9.0, 0.0));
    assert!((local(&sim, lamp).0 - lamp_at.0).length() < 1e-4);
    assert_eq!(sim.at(body).position, v(0.0, 9.0, 0.0));
}

#[test]
fn a_lift_with_children_carries_a_box() {
    let mut sim = Sim::new();
    let lift = sim.object(DVec3::ZERO, None);
    sim.solid(v(0.0, -0.25, 0.0), Vec3::new(2.0, 0.25, 2.0), Some(lift));
    let load = sim.body(v(0.3, 0.5, 0.0));
    sim.run(30);
    for _ in 0..180 {
        sim.step(|world| {
            let tr = place(world, lift);
            tr.position += v(0.01, 0.02, 0.0);
        });
    }
    let (top, at) = (sim.at(lift).position, sim.at(load).position);
    assert!((at.y - top.y - 0.5).abs() < 0.05, "{at:?} {top:?}");
    assert!((at.x - top.x - 0.3).abs() < 0.1, "{at:?} {top:?}");
}

#[test]
fn a_loop_is_survived() {
    let mut sim = Sim::new();
    let [a, b, c] = [0.0, 1.0, 2.0].map(|x| sim.object(v(x, 0.0, 0.0), None));
    let on = sim.object(v(3.0, 0.0, 0.0), Some(c));
    let own = sim.object(v(4.0, 0.0, 0.0), None);
    for (child, entity) in [(a, b), (b, c), (c, a), (own, own)] {
        sim.game.world.insert(child, Parent { entity });
    }
    let places = |sim: &Sim| [a, b, c, on, own].map(|e| sim.at(e).position.x);
    sim.run(100);
    assert_eq!(places(&sim), [0.0, 1.0, 2.0, 3.0, 4.0]);
    sim.step(|world| place(world, c).position.x = 5.0);
    assert_eq!(sim.at(on).position.x, 6.0);
    sim.switch(b, false);
    sim.run(100);
    assert!(
        [a, b, c, on]
            .iter()
            .all(|&e| sim.game.world.has::<Inactive>(e))
    );
}

#[test]
fn a_parent_switched_off_hides_everything_below() {
    let mut sim = Sim::new();
    let house = sim.object(DVec3::ZERO, None);
    let wall = sim.solid(v(0.0, 1.0, -5.0), Vec3::ONE, Some(house));
    sim.game.world.insert(wall, MeshRenderer::default());
    let radio = sim.object(v(1.0, 0.0, 0.0), Some(wall));
    let playing = AudioSource {
        clip: "chime".into(),
        playing: true,
        looping: true,
        ..AudioSource::default()
    };
    sim.game.world.insert(radio, playing);
    let zone = sim.solid(v(0.0, 1.0, 0.0), Vec3::ONE, Some(house));
    sim.game.world.insert(zone, Trigger::default());
    sim.solid(v(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0), None);
    let guest = sim.body(v(0.0, 0.5, 0.0));
    // Someone who stays where he is while he is off.
    let walker = sim.object(v(9.0, 5.0, 0.0), Some(house));
    sim.game
        .world
        .insert(walker, CharacterController::default());

    let look = |sim: &mut Sim| {
        let ray = Ray::new(v(0.0, 1.5, 8.0), Vec3::NEG_Z);
        let world = &sim.game.world;
        let hit = pick_entity_or_voxel(world, &sim.game.voxels, ray, 50.0);
        let hits_wall = matches!(hit, Some(PickHit::Entity { entity, .. }) if entity == wall);
        let hits_zone = pick_zone(world, ray, 50.0) == Some(zone);
        let trigger = world.get::<Trigger>(zone).unwrap();
        let seen = (trigger.inside.clone(), trigger.left.clone());
        let voices = sim.game.audio.mixer.lock().unwrap().active_voice_count();
        let (_, stats) = capture_frame(&mut sim.ctx, &mut sim.game, None, 32, 32).unwrap();
        (stats.mesh_draws, hits_wall, hits_zone, voices, seen)
    };
    sim.run(2);
    assert_eq!(look(&mut sim), (1, true, true, 1, (vec![guest], vec![])));
    sim.switch(house, false);
    let height = sim.at(walker).position.y;
    sim.run(1);
    assert_eq!(look(&mut sim), (0, false, false, 0, (vec![], vec![guest])));
    sim.run(30);
    assert_eq!(sim.at(walker).position.y, height, "nobody falls while off");
    let flags = |sim: &Sim| [wall, radio, zone].map(|e| sim.game.world.has::<Active>(e));
    assert_eq!(flags(&sim), [false; 3]);

    // Off by itself, it stays off when the parent is on again.
    sim.switch(radio, false);
    sim.switch(house, true);
    sim.run(1);
    assert_eq!(look(&mut sim), (1, true, true, 0, (vec![guest], vec![])));
    let mut mixer = sim.game.audio.mixer.lock().unwrap();
    sync_audio_world(&mut sim.game.world, &mut mixer);
    assert_eq!(mixer.active_voice_count(), 0);
}

#[test]
fn a_box_on_a_floor_that_is_switched_off_falls() {
    let mut sim = Sim::new();
    let floor = sim.solid(v(0.0, -0.5, 0.0), Vec3::new(5.0, 0.5, 5.0), None);
    let load = sim.body(v(0.0, 0.5, 0.0));
    sim.run(120);
    let asleep = |sim: &Sim| sim.game.world.get::<RigidBody>(load).unwrap().sleeping;
    assert!(asleep(&sim));
    sim.switch(floor, false);
    sim.run(30);
    let fallen = sim.at(load).position.y;
    assert!(fallen < -1.0, "{fallen}");

    // Off, it hangs in the air, and then goes on as fast as before.
    let speed = |sim: &Sim| sim.game.world.get::<RigidBody>(load).unwrap().velocity.y;
    let before = speed(&sim);
    sim.switch(load, false);
    sim.run(30);
    assert_eq!((sim.at(load).position.y, speed(&sim)), (fallen, before));
    sim.switch(load, true);
    sim.run(1);
    assert!(speed(&sim) < before && speed(&sim) > before - 1.0);
}

#[test]
fn a_mover_takes_along_what_hangs_on_it() {
    let mut sim = Sim::new();
    let deck = sim.solid(DVec3::ZERO, Vec3::new(2.0, 0.1, 2.0), None);
    let rail = sim.solid(v(1.5, 0.6, 0.0), Vec3::new(0.1, 0.5, 2.0), Some(deck));
    let (velocity, turn) = (Vec3::new(0.0, 0.5, 0.0), 45.0);
    sim.game.world.insert(deck, Mover { velocity, turn });
    sim.run(120);
    let (deck, rail) = (sim.at(deck), sim.at(rail));
    assert!(deck.position.y > 0.9, "{:?}", deck.position);
    let place = deck
        .rotation
        .rotate_vec3(Vec3::new(1.5, 0.6, 0.0))
        .as_dvec3();
    let off = rail.position - deck.position - place;
    assert!(off.length() < 1e-4, "{off:?}");
}

#[test]
fn a_rider_who_leans_on_the_rail_does_not_stop_the_deck() {
    let mut sim = Sim::new();
    let deck = sim.solid(DVec3::ZERO, Vec3::new(2.0, 0.1, 2.0), None);
    sim.solid(v(1.5, 0.6, 0.0), Vec3::new(0.1, 0.5, 2.0), Some(deck));
    let rider = sim.object(v(1.07, 1.0, 0.0), None);
    let cc = CharacterController::default();
    sim.game.world.insert(rider, cc);
    sim.run(30);
    let on_deck = |sim: &Sim| sim.at(rider).position - sim.at(deck).position;
    let from = on_deck(&sim);
    for velocity in [Vec3::X, -Vec3::X] {
        let start = sim.at(deck).position.x;
        sim.game.world.insert(
            deck,
            Mover {
                velocity,
                turn: 0.0,
            },
        );
        sim.run(120);
        let went = sim.at(deck).position.x - start;
        assert!((went.abs() - 2.0).abs() < 0.02, "{went}");
        let slid = on_deck(&sim) - from;
        assert!(slid.length() < 0.05, "{slid:?}");
    }
}

/// A zone at the origin that lets `actor` turn `day` off and `night` on.
fn switch_scene(sim: &mut Sim) -> [Entity; 4] {
    let zone = sim.solid(DVec3::ZERO, Vec3::ONE, None);
    let [day, night, night_too] = [5.0, 6.0, 7.0].map(|x| sim.object(v(x, 0.0, 0.0), None));
    let world = &mut sim.game.world;
    world.insert(zone, Trigger::default());
    let names = |name: &str| vec![name.to_string()];
    let switch = SceneSwitch {
        actor: "player".into(),
        enable: names("night"),
        disable: names("day"),
    };
    world.insert(zone, switch);
    for (e, name) in [(day, "day"), (night, "night"), (night_too, "night")] {
        world.insert(e, SceneGroup { name: name.into() });
    }
    world.insert(night, Active { on: false });
    world.insert(night_too, Active { on: false });
    [zone, day, night, night_too]
}

fn walker(sim: &mut Sim, at: DVec3, group: &str) -> Entity {
    let e = sim.body(at);
    let world = &mut sim.game.world;
    world.get_mut::<RigidBody>(e).unwrap().gravity_scale = 0.0;
    world.insert(e, SceneGroup { name: group.into() });
    e
}

#[test]
fn parts_of_a_body_moved_by_the_game_do_not_creep() {
    let mut r = random();
    let mut sim = Sim::new();
    let body = sim.body(DVec3::ZERO);
    let part = sim.object(v(1.0, 0.3, -2.0), Some(body));
    // One that does not move by itself, but hangs on the other.
    let plate = sim.solid(v(-1.0, 0.5, 0.0), Vec3::splat(0.2), Some(body));
    sim.game.world.insert(plate, RigidBody::default());
    let own = [part, plate].map(|e| sim.at(body).local_pose(&sim.at(e)));
    sim.game.start(&mut sim.ctx);
    for _ in 0..500 {
        let turn = Quat::from_euler_yxz(r() * 3.0, r(), r());
        sim.step(|world| place(world, body).rotation = turn);
    }
    for (e, own) in [part, plate].into_iter().zip(own) {
        let mut wanted = sim.at(e);
        wanted.set_local_pose(&sim.at(body), own);
        let apart = (sim.at(e).position - wanted.position).length();
        let twist = (sim.at(e).rotation.dot(wanted.rotation) - 1.0).abs();
        assert!(apart < 1e-6 && twist < 1e-6, "{apart} {twist}");
    }
}

#[test]
fn a_character_goes_its_own_way() {
    let mut sim = Sim::new();
    sim.solid(v(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0), None);
    let cart = sim.object(DVec3::ZERO, None);
    let hero = sim.object(v(2.0, 1.0, 0.0), Some(cart));
    let world = &mut sim.game.world;
    world.insert(hero, CharacterController::default());
    sim.run(60);
    let before = sim.at(hero);
    for _ in 0..10 {
        sim.step(|world| place(world, cart).position.x += 0.1);
    }
    assert_eq!(sim.at(hero).position.x, before.position.x);
}

#[test]
fn physics_sees_children_where_the_game_has_taken_them() {
    let mut sim = Sim::new();
    let cart = sim.object(v(30.0, 0.0, 0.0), None);
    let zone = sim.solid(v(30.0, 0.0, 0.0), Vec3::ONE, Some(cart));
    sim.game.world.insert(zone, Trigger::default());
    let guest = walker(&mut sim, DVec3::ZERO, "player");
    sim.run(2);
    sim.step(|world| place(world, cart).position = DVec3::ZERO);
    let inside = &sim.game.world.get::<Trigger>(zone).unwrap().inside;
    assert_eq!(*inside, [guest], "in the same step");
}

#[test]
fn a_joint_lets_go_while_one_end_is_off() {
    let mut sim = Sim::new();
    let hook = sim.solid(v(0.0, 10.0, 0.0), Vec3::splat(0.1), None);
    let load = sim.body(v(0.0, 8.0, 0.0));
    let rope = Joint {
        target: hook,
        anchor: Vec3::new(0.0, 2.0, 0.0),
        ..Joint::default()
    };
    sim.game.world.insert(load, rope);
    sim.run(60);
    assert!((sim.at(load).position.y - 8.0).abs() < 0.1);
    // The same from the other side: the joint belongs to what holds the load.
    let load_too = sim.body(v(9.0, 8.0, 0.0));
    let hook_too = sim.solid(v(9.0, 10.0, 0.0), Vec3::splat(0.1), None);
    let rope = Joint {
        target: load_too,
        target_anchor: v(0.0, 2.0, 0.0),
        ..Joint::default()
    };
    sim.game.world.insert(hook_too, rope);
    sim.run(60);
    assert!((sim.at(load_too).position.y - 8.0).abs() < 0.1);
    sim.switch(hook, false);
    sim.switch(hook_too, false);
    sim.run(60);
    assert!(sim.at(load).position.y < 5.0 && sim.at(load_too).position.y < 5.0);
}

#[test]
fn a_lamp_that_is_off_gives_no_light() {
    let mut sim = Sim::new();
    let wall = sim.solid(v(0.0, 1.0, -5.0), Vec3::ONE, None);
    sim.game.world.insert(wall, MeshRenderer::default());
    let eye = sim.object(v(0.0, 1.0, 0.0), None);
    sim.game.world.insert(eye, Camera3D::default());
    let lamp = sim.object(DVec3::ZERO, None);
    let light = DirectionalLight {
        intensity: 9.0,
        ..DirectionalLight::default()
    };
    sim.game.world.insert(lamp, light);
    let mut shot = |on: bool| {
        sim.switch(lamp, on);
        sim.run(1);
        capture_frame(&mut sim.ctx, &mut sim.game, None, 32, 32)
            .unwrap()
            .0
    };
    let (lit, dark) = (shot(true), shot(false));
    assert!(lit != dark);
}

#[test]
fn somebody_else_coming_in_does_not_count_for_the_actor_inside() {
    let mut sim = Sim::new();
    let [_, day, ..] = switch_scene(&mut sim);
    walker(&mut sim, v(-0.7, 0.0, 0.0), "player");
    let ball = walker(&mut sim, v(30.0, 0.0, 0.0), "ball");
    sim.run(2);
    sim.switch(day, true);
    sim.step(|world| place(world, ball).position.x = 0.7);
    sim.run(2);
    assert!(!sim.game.world.has::<Inactive>(day));

    // Neither does an actor who is off by the time it would.
    let late = walker(&mut sim, v(0.0, 0.7, 0.0), "player");
    sim.run(1);
    sim.switch(late, false);
    sim.game.world.sync_active();
    sim.run(2);
    assert!(!sim.game.world.has::<Inactive>(day));
}

#[test]
fn a_switch_needs_the_right_actor() {
    let mut sim = Sim::new();
    let [zone, day, night, night_too] = switch_scene(&mut sim);
    let away = v(0.0, 0.0, 30.0);
    let ball = walker(&mut sim, away, "ball");
    let player = walker(&mut sim, away + v(5.0, 0.0, 0.0), "player");
    let is_day = |sim: &Sim| {
        let is_on = |e| !sim.game.world.has::<Inactive>(e);
        assert!(is_on(day) != is_on(night) && is_on(night) == is_on(night_too));
        is_on(day)
    };
    let visit = |sim: &mut Sim, e: Entity| {
        sim.step(|world| place(world, e).position = DVec3::ZERO);
        sim.run(2);
        sim.step(|world| place(world, e).position = away);
        sim.run(2);
    };
    visit(&mut sim, ball);
    assert!(is_day(&sim));
    sim.switch(zone, false);
    visit(&mut sim, player);
    assert!(is_day(&sim), "the zone is off");
    sim.switch(zone, true);
    visit(&mut sim, player);
    assert!(!is_day(&sim));
    assert!(sim.game.world.get::<Active>(day).is_some_and(|a| !a.on));

    // A part of the player is the player.
    apply_switch(&mut sim.game.world, zone).unwrap();
    sim.switch(day, true);
    sim.switch(night, false);
    sim.switch(night_too, false);
    let hand = sim.solid(away + v(8.0, 0.0, 0.0), Vec3::splat(0.2), Some(player));
    assert_eq!(body_of(&sim.game.world, hand), Some(player));
    sim.run(1);
    sim.step(|world| place(world, player).position = v(-8.0, 0.0, 0.0));
    sim.run(2);
    assert!(!is_day(&sim));
}

#[test]
fn a_switch_fires_once_per_entry() {
    let mut sim = Sim::new();
    let [_, day, ..] = switch_scene(&mut sim);
    let player = walker(&mut sim, DVec3::ZERO, "player");
    sim.run(2);
    assert!(sim.game.world.has::<Inactive>(day));
    // What the game does afterwards counts as long as the player only stands there.
    sim.switch(day, true);
    sim.run(30);
    assert!(!sim.game.world.has::<Inactive>(day));
    sim.step(|world| place(world, player).position.z = 30.0);
    sim.run(2);
    sim.step(|world| place(world, player).position.z = 0.0);
    sim.run(2);
    assert!(sim.game.world.has::<Inactive>(day));
}

#[test]
fn later_switches_win_and_see_what_the_earlier_ones_did() {
    let mut sim = Sim::new();
    let [zone, day, ..] = switch_scene(&mut sim);
    let second = sim.solid(DVec3::ZERO, Vec3::ONE, None);
    let world = &mut sim.game.world;
    world.insert(second, Trigger::default());
    let back = SceneSwitch {
        actor: "player".into(),
        enable: vec!["day".into()],
        ..SceneSwitch::default()
    };
    world.insert(second, back);
    let player = walker(&mut sim, DVec3::ZERO, "player");
    sim.run(2);
    assert!(!sim.game.world.has::<Inactive>(day), "the later one wins");

    // Now the first one turns the second one off before it can act.
    let world = &mut sim.game.world;
    world.insert(second, SceneGroup { name: "day".into() });
    place(world, player).position.z = 30.0;
    sim.run(2);
    sim.step(|world| place(world, player).position.z = 0.0);
    sim.run(2);
    assert!(sim.game.world.has::<Inactive>(day));
    assert!(sim.game.world.is_alive(zone));
}

#[test]
fn a_bad_switch_changes_nothing_and_says_so() {
    let mut sim = Sim::new();
    let [zone, day, ..] = switch_scene(&mut sim);
    let good = sim.game.world.get::<SceneSwitch>(zone).unwrap().clone();
    assert_eq!(
        check_switches(&sim.game.world),
        Err(format!(
            "switch #{}: no object is in group `player`",
            zone.index
        ))
    );
    walker(&mut sim, DVec3::ZERO, "player");
    check_switches(&sim.game.world).unwrap();
    let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let many: Vec<String> = (0..17).map(|i| format!("g{i}")).collect();
    for (enable, disable, why) in [
        (list(&["night", "nihgt"]), list(&["day"]), "`nihgt`"),
        (list(&["day"]), list(&["day"]), "twice"),
        (list(&["night", "night"]), vec![], "twice"),
        (vec![], vec![], "no groups"),
        (list(&["a b"]), vec![], "letters"),
        (list(&[&"x".repeat(65)]), vec![], "letters"),
        (many, vec![], "16"),
    ] {
        let bad = SceneSwitch {
            enable,
            disable,
            ..good.clone()
        };
        sim.game.world.insert(zone, bad);
        let error = check_switches(&sim.game.world).unwrap_err();
        assert!(error.contains(why), "{error}");
        assert!(apply_switch(&mut sim.game.world, zone).is_err());
        assert!(!sim.game.world.has::<Active>(day), "{why}");
    }
    let unknown = SceneSwitch {
        enable: list(&["night", "nihgt"]),
        ..good.clone()
    };
    sim.game.world.insert(zone, unknown);
    sim.run(3);
    assert!(sim.game.problem().unwrap().contains("nihgt"));

    // 128 objects at most, and an actor needs a zone.
    sim.game.world.insert(zone, good);
    for i in 0..125 {
        let e = sim.object(DVec3::ZERO, None);
        assert!(check_switches(&sim.game.world).is_ok(), "{i}");
        sim.game.world.insert(e, SceneGroup { name: "day".into() });
    }
    check_switches(&sim.game.world).unwrap();
    let e = sim.object(DVec3::ZERO, None);
    sim.game.world.insert(e, SceneGroup { name: "day".into() });
    assert!(check_switches(&sim.game.world).unwrap_err().contains("128"));
    sim.game.world.despawn(e);
    sim.game.world.remove::<Trigger>(zone);
    assert!(
        check_switches(&sim.game.world)
            .unwrap_err()
            .contains("no zone")
    );
}

#[test]
fn what_is_off_is_still_there_to_be_found() {
    let mut sim = Sim::new();
    let house = sim.object(DVec3::ZERO, None);
    let lamp = sim.object(v(1.0, 1.0, 1.0), Some(house));
    sim.game.world.insert(lamp, Name::new("Lamp"));
    sim.game
        .voxels
        .set_block(IVec3::new(0, 0, 0), BlockId::STONE);
    sim.switch(house, false);
    sim.step(|world| place(world, house).position.x = 4.0);
    let mut names = sim.game.world.iter::<Name>();
    assert!(names.any(|(e, n)| e == lamp && n.value == "Lamp"));
    // It is carried along all the same and comes back in the right place.
    assert_eq!(sim.at(lamp).position, v(5.0, 1.0, 1.0));
}

#[test]
fn switches_follow_each_other_whatever_order_they_were_made_in() {
    let mut sim = Sim::new();
    let [zone, day, ..] = switch_scene(&mut sim);
    let second = sim.solid(DVec3::ZERO, Vec3::ONE, None);
    walker(&mut sim, DVec3::ZERO, "player");
    let world = &mut sim.game.world;
    world.insert(second, Trigger::default());
    let back = SceneSwitch {
        actor: "player".into(),
        enable: vec!["day".into()],
        ..SceneSwitch::default()
    };
    world.insert(second, back);
    let first = world.remove::<SceneSwitch>(zone).unwrap();
    world.insert(zone, first);
    sim.run(2);
    assert!(!sim.game.world.has::<Inactive>(day), "the later one wins");
}

#[test]
fn a_camera_and_an_ear_that_are_off_leave_it_to_the_next() {
    let mut sim = Sim::new();
    let wall = sim.solid(v(50.0, 0.0, -5.0), Vec3::ONE, None);
    sim.game.world.insert(wall, MeshRenderer::default());
    let [near, far] = [0.0, 50.0].map(|x| sim.object(v(x, 0.0, 0.0), None));
    for (e, master_gain) in [(near, 0.25), (far, 0.5)] {
        sim.game.world.insert(e, Camera3D::default());
        let listener = AudioListener {
            master_gain,
            ..AudioListener::default()
        };
        sim.game.world.insert(e, listener);
    }
    // Only the second camera looks at the wall.
    let middle = |sim: &mut Sim| {
        let (picture, _) = capture_frame(&mut sim.ctx, &mut sim.game, None, 32, 32).unwrap();
        picture[4 * (16 * 32 + 16)..][..4].to_vec()
    };
    let gain = |sim: &Sim| sim.game.audio.mixer.lock().unwrap().master_gain;
    sim.switch(far, false);
    sim.run(1);
    let (sky, quiet) = (middle(&mut sim), gain(&sim));
    sim.switch(far, true);
    sim.switch(near, false);
    sim.run(1);
    assert_ne!(middle(&mut sim), sky);
    assert_eq!((quiet, gain(&sim)), (0.25, 0.5));
}
