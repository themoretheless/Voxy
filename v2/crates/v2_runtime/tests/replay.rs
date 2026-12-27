//! Tapes: what was played is played again, and nothing else is taken for a tape.
use std::collections::BTreeMap;
use v2_assets::AssetSource;
use v2_ecs::{Active, Name, Reflect, TransformComponent, World};
use v2_math::{DVec3, IVec3, Vec2};
use v2_physics::CharacterController;
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, HeadlessRun, InputKey, InputState,
    MouseBtn, Observation, Overrides, PadControl, PlayOptions, SceneDocument, SlotStore, Tape,
    TapeEvent, load_game, load_scene, run_headless,
};
use v2_ui::game::{UiControl, UiElement, ui_clicked};
use v2_world::{BlockId, VoxelWorld};

/// Everything that the steps have seen of the input.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(id = "test.seen", category = "Test", persist)]
struct Seen {
    ticks: u32,
    log: Vec<String>,
}

struct Game;

impl GamePlugin for Game {
    fn name(&self) -> &'static str {
        "tapes"
    }

    fn register_types(&mut self, types: &mut v2_ecs::TypeRegistry) {
        types.register::<Seen>();
    }

    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        for (x, z) in (-9..9).flat_map(|x| (-9..9).map(move |z| (x, z))) {
            voxels.set_block(IVec3::new(x, -1, z), BlockId::STONE);
        }
        let player = world.spawn();
        world.insert(player, Name::new("Player"));
        let at = DVec3::new(0.0, 0.85, 0.0);
        world.insert(player, TransformComponent::from_position(at));
        world.insert(player, CharacterController::default());
        world.insert(player, Seen::default());
        let slider = world.spawn();
        world.insert(slider, UiElement::new(0.1, 0.1, 0.4, 0.2).acting("slide"));
        world.insert(slider, UiControl::default());
        let button = world.spawn();
        world.insert(button, UiElement::new(0.6, 0.1, 0.3, 0.2).acting("push"));
        let off = world.spawn();
        world.insert(off, Name::new("Off"));
        world.insert(off, Active { on: false });
    }

    fn fixed_update(&mut self, world: &mut World, _: &mut VoxelWorld, i: &InputState, _: f32) {
        let Some((me, seen)) = world.iter::<Seen>().next() else {
            return;
        };
        let mut seen = seen.clone();
        seen.ticks += 1;
        let keys = [
            InputKey::W,
            InputKey::Shift,
            InputKey::LeftShift,
            InputKey::Enter,
        ];
        let keys = keys.map(|k| (i.key_down(k), i.key_pressed(k), i.key_released(k)));
        let jump = i.action("jump");
        if i.key_down(InputKey::G) && i.key_pressed(InputKey::G) {
            load_scene(world, "cave");
        }
        let what = (
            keys,
            i.mouse_pos,
            i.mouse_delta,
            i.scroll_delta,
            jump,
            i.action("fire"),
        );
        let clicked = ui_clicked(world, "push").is_some();
        let line = format!("{what:?} {clicked}");
        if seen.log.last() != Some(&line) {
            seen.log.push(line);
        }
        if let Some(cc) = world.get_mut::<CharacterController>(me) {
            cc.velocity.x = i.action("move_x").value * 5.0;
            cc.velocity.z = i.action("move_z").value * 5.0;
            if jump.pressed && cc.grounded {
                cc.velocity.y = 6.0;
            }
        }
        world.insert(me, seen);
    }
}

#[derive(Debug)]
struct Files(BTreeMap<String, String>);

impl AssetSource for Files {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        let text = self.0.get(key).ok_or_else(|| format!("no file `{key}`"))?;
        Ok(text.clone().into_bytes())
    }
}

fn start() -> (EngineContext, EngineRuntime) {
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut world = World::new();
    let e = world.spawn();
    world.insert(e, Name::new("Cave"));
    let cave = SceneDocument::capture(&world, &VoxelWorld::new(), &ctx.types);
    let key = v2_runtime::scene_key("cave").unwrap();
    let files = BTreeMap::from([(key, cave.to_json().unwrap())]);
    ctx.set_asset_source(Box::new(Files(files)));
    let mut runtime = load_game(&mut ctx, &mut Game, &GameSource::Code).unwrap();
    runtime.input.viewport_size = Vec2::new(960.0, 540.0);
    (ctx, runtime)
}

fn play(tape: &Tape) -> (Vec<Observation>, EngineRuntime) {
    let (mut ctx, mut runtime) = start();
    let seen = runtime.replay(&mut ctx, &mut Game, tape).unwrap();
    (seen, runtime)
}

fn log(runtime: &EngineRuntime) -> Vec<String> {
    let mut seen = runtime.world.iter::<Seen>();
    seen.next().unwrap().1.log.clone()
}

fn parse(events: &str, ticks: u32) -> Result<Tape, String> {
    Tape::from_json(&format!(
        r#"{{"version":1,"viewport":[960,540],"ticks":{ticks},"events":[{events}]}}"#
    ))
}

fn own_keys() -> Overrides {
    let action =
        |name: &str, key: &str| format!(r#""{name}":{{"positive":"{key}","negative":""}}"#);
    let actions = [
        action("ui_toggle_nav", "Tab"),
        action("ui_down", "Down"),
        action("ui_activate", "Enter, Space"),
    ];
    Overrides::from_json(&format!(r#"{{"actions":{{{}}}}}"#, actions.join(","))).unwrap()
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % n
    }
}

#[test]
fn a_record_plays_back_the_same() {
    let keys = [
        InputKey::W,
        InputKey::A,
        InputKey::Space,
        InputKey::LeftShift,
        InputKey::RightShift,
        InputKey::Enter,
        InputKey::Down,
        InputKey::Tab,
        InputKey::Escape,
    ];
    for seed in 0..60 {
        let mut random = Random(seed * 77 + 5);
        let (mut ctx, mut runtime) = start();
        // In every other game the menu takes keys for itself.
        if seed % 2 == 0 {
            runtime.input.set_overrides(own_keys());
        }
        // Whoever records has the pointer somewhere already.
        runtime.input.on_pointer(Vec2::new(50.0, 60.0));
        if seed % 5 == 0 {
            // And holds something.
            runtime.input.on_key(InputKey::A, true);
            runtime.input.on_button(MouseBtn::Left, true);
        }
        runtime.record(&ctx).unwrap();
        for _ in 0..200 {
            for _ in 0..random.below(5) {
                let input = &mut runtime.input;
                match random.below(12) {
                    0..=5 => {
                        let key = keys[random.below(keys.len() as u64) as usize];
                        input.on_key(key, random.below(2) == 0);
                    }
                    6 | 7 => {
                        let (x, y) = (random.below(961) as f32, random.below(541) as f32);
                        input.on_pointer(Vec2::new(x, y) * 0.999);
                    }
                    8 | 9 => input.on_button(MouseBtn::Left, random.below(2) == 0),
                    10 => input.on_scroll(random.below(5) as f32 * 0.3 - 0.6),
                    _ if random.below(4) == 0 => input.set_focused(random.below(2) == 0),
                    _ if random.below(4) == 0 => input.release_all(),
                    _ => input.set_focused(true),
                }
            }
            // Slow and fast frames, some with several steps and some with none.
            let dt = random.below(40) as f32 * 0.001;
            runtime.advance(&mut ctx, &mut Game, dt);
        }
        let recorder = runtime.recorder.take().unwrap();
        assert_eq!(recorder.problem(), None);
        let tape = recorder.finish();
        assert_eq!(u64::from(tape.ticks), runtime.clock.ticks);
        let again = Tape::from_json(&tape.to_json()).unwrap();
        assert_eq!(again, tape);

        let (mut ctx, mut other) = start();
        // The pointer and the keys of whoever plays it do not matter.
        other.input.on_pointer(Vec2::new(7.0, 7.0));
        other.input.viewport_size = Vec2::new(300.0, 200.0);
        let seen = other.replay(&mut ctx, &mut Game, &again).unwrap();
        assert_eq!(log(&other), log(&runtime), "{seed}");
        let end = seen.last().unwrap();
        assert_eq!(end.crc, runtime.scene_crc(&ctx).unwrap(), "{seed}");
        assert!(other.input.overrides().is_empty());
    }
}

#[test]
fn a_tap_within_one_step_is_kept() {
    let (mut ctx, mut runtime) = start();
    runtime.record(&ctx).unwrap();
    let mut step = |keys: &[(InputKey, bool)]| {
        for (key, pressed) in keys {
            runtime.input.on_key(*key, *pressed);
        }
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        runtime.input.end_step();
    };
    let (w, tab) = (InputKey::W, InputKey::Tab);
    step(&[(w, true), (w, false)]);
    step(&[(tab, true)]);
    step(&[]);
    step(&[(tab, false), (tab, true)]);
    let tape = runtime.recorder.take().unwrap().finish();
    let (press, release) = (TapeEvent::Press, TapeEvent::Release);
    let [w, tab] = [w, tab].map(v2_runtime::Control::Key);
    let wanted = [
        (0, press(w)),
        (0, release(w)),
        (1, press(tab)),
        (3, release(tab)),
        (3, press(tab)),
    ];
    assert_eq!((tape.events.as_slice(), tape.ticks), (&wanted[..], 4));
}

#[test]
fn events_arrive_before_their_step() {
    let mut tape = parse(
        r#"{"tick":2,"press":"W"},{"tick":4,"release":"W"},
           {"tick":5,"mouse":[100,50]},{"tick":6,"mouse":[110,45]},{"tick":6,"scroll":-1},
           {"tick":7,"mouse":[670,100]},{"tick":7,"button":"Left"}"#,
        10,
    )
    .unwrap();
    tape.samples = vec![2, 3, 5];
    tape.watch = ["Player", "Nobody", "Off"].map(String::from).to_vec();
    let (seen, runtime) = play(&tape);
    let steps: Vec<_> = seen
        .iter()
        .map(|o| (o.step, o.tick, &*o.scene, o.active))
        .collect();
    let at = |n: u32| (n, u64::from(n), "main", 3);
    assert_eq!(steps, [at(2), at(3), at(5), at(10)]);
    let z = |i: usize| seen[i].watched[0].1.unwrap().pose.unwrap().0.z;
    assert_eq!(z(0), 0.0);
    // Two steps with 5 m/s.
    let step = 5.0 / 60.0;
    assert!((z(1).abs() - step).abs() < 1e-4 && (z(2).abs() - 2.0 * step).abs() < 1e-4);
    assert_eq!(z(3), z(2));
    let end = &seen[3].watched;
    assert!(end[1].1.is_none());
    assert!(!end[2].1.unwrap().active && end[2].1.unwrap().pose.is_none());
    let log = log(&runtime);
    let clicks = log.iter().filter(|l| l.ends_with("true")).count();
    assert_eq!(clicks, 1, "{log:#?}");
    let moved = "Vec2 { x: 110.0, y: 45.0 }, Vec2 { x: 10.0, y: -5.0 }, -1.0";
    assert!(log.iter().any(|l| l.contains(moved)), "{log:#?}");
    let json = Observation::report(&seen);
    let nobody = json.get("observations").unwrap().as_array().unwrap()[3].get("watched");
    assert_eq!(
        nobody.unwrap().get("Nobody"),
        Some(&v2_ecs::JsonValue::Null)
    );
}

#[test]
fn bad_tapes_are_refused() {
    assert!(parse("", 1).is_ok() && parse("", 36_000).is_ok());
    for (events, ticks) in [
        ("", 0),
        ("", 36_001),
        (r#"{"tick":1,"press":"W"},{"tick":0,"release":"W"}"#, 9),
        (r#"{"tick":9,"press":"W"}"#, 9),
        (r#"{"tick":0.5,"press":"W"}"#, 9),
        (r#"{"tick":-1,"press":"W"}"#, 9),
        (r#"{"press":"W"}"#, 9),
        (r#"{"tick":0}"#, 9),
        (r#"{"tick":0,"press":"W","release":"A"}"#, 9),
        (r#"{"tick":0,"press":"W","soon":true}"#, 9),
        (r#"{"tick":0,"press":"W","motion":[1,2]}"#, 9),
        (r#"{"tick":0,"press":"Wonder"}"#, 9),
        (r#"{"tick":0,"press":"F2"}"#, 9),
        (r#"{"tick":0,"press":"Shift"}"#, 9),
        (r#"{"tick":0,"press":7}"#, 9),
        (r#"{"tick":0,"button":"Thumb"}"#, 9),
        (r#"{"tick":0,"mouse":[1]}"#, 9),
        (r#"{"tick":0,"mouse":[1,1e300]}"#, 9),
        (r#"{"tick":0,"scroll":"up"}"#, 9),
        (
            r#"{"tick":0,"mouse":[961,5]},{"tick":0,"button":"Left"}"#,
            9,
        ),
        (
            r#"{"tick":0,"mouse":[9,-1]},{"tick":0,"press":"Mouse Left"}"#,
            9,
        ),
        (r#""press""#, 9),
    ] {
        assert!(parse(events, ticks).is_err(), "{events} {ticks}");
    }
    // The pointer may leave the window as long as it does not click there.
    assert!(
        parse(
            r#"{"tick":0,"mouse":[961,-5]},{"tick":0,"release":"Mouse Left"}"#,
            9
        )
        .is_ok()
    );
    let many = |n: usize| vec![r#"{"tick":0,"scroll":1}"#; n].join(",");
    assert!(parse(&many(128), 9).is_ok() && parse(&many(129), 9).is_err());

    let with = |more: &str| {
        let text = format!(r#"{{"version":1,"viewport":[960,540],"ticks":9{more}}}"#);
        Tape::from_json(&text)
    };
    let list = |n: usize, item: &str| vec![item; n].join(",");
    assert!(with("").is_ok());
    assert!(with(&format!(r#","samples":[{}]"#, list(64, "9"))).is_ok());
    assert!(with(&format!(r#","watch":[{}]"#, list(32, r#""a""#))).is_ok());
    for bad in [
        r#","samples":[10]"#,
        r#","samples":[0]"#,
        &format!(r#","samples":[{}]"#, list(65, "9")),
        &format!(r#","watch":[{}]"#, list(33, r#""a""#)),
        r#","watch":[1]"#,
        r#","speed":2"#,
        r#","ticks":8"#,
        r#","start":-1"#,
        r#","controls":7"#,
    ] {
        assert!(with(bad).is_err(), "{bad}");
    }
    for bad in [
        r#"{"version":2,"viewport":[960,540],"ticks":9}"#,
        r#"{"viewport":[960,540],"ticks":9}"#,
        r#"{"version":1,"ticks":9}"#,
        r#"{"version":1,"viewport":[960,540]}"#,
        r#"{"version":1,"viewport":[0,540],"ticks":9}"#,
        r#"{"version":1,"viewport":[960,8193],"ticks":9}"#,
        "[]",
        "",
    ] {
        assert!(Tape::from_json(bad).is_err(), "{bad}");
    }
    let mut full = parse("", 36_000).unwrap();
    full.events = (0..65_536)
        .map(|i| (i / 2, TapeEvent::Scroll(1.0)))
        .collect();
    assert_eq!(Tape::from_json(&full.to_json()).unwrap(), full);
    full.events.push((35_999, TapeEvent::Scroll(1.0)));
    assert!(full.check().is_err());
}

#[test]
fn a_tape_belongs_to_its_start() {
    let (mut ctx, mut runtime) = start();
    runtime.record(&ctx).unwrap();
    runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
    let tape = runtime.recorder.take().unwrap().finish();
    let (mut ctx, mut runtime) = start();
    let tick = runtime.world.iter::<Seen>().next().unwrap().0;
    runtime.world.get_mut::<Seen>(tick).unwrap().ticks = 7;
    let e = runtime.replay(&mut ctx, &mut Game, &tape).unwrap_err();
    assert!(e.contains("another state"), "{e}");
    assert_eq!(runtime.clock.ticks, 0);
    play(&tape);
}

#[test]
fn a_recorder_stops_when_it_cannot_tell() {
    type Change = fn(&mut EngineRuntime);
    let changes: [(Change, &str); 4] = [
        (|r| r.input.viewport_size.x = 800.0, "size"),
        (|r| r.input.on_pad(0, PadControl::LeftX, 1.0), "only keys"),
        (
            |r| r.input.press_action("jump", 1.0, 3).unwrap(),
            "only keys",
        ),
        (|r| r.input.set_overrides(own_keys()), "keys were changed"),
    ];
    for (change, why) in changes {
        let (mut ctx, mut runtime) = start();
        runtime.record(&ctx).unwrap();
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        change(&mut runtime);
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        let recorder = runtime.recorder.take().unwrap();
        assert!(recorder.problem().unwrap().contains(why), "{why}");
        // What was before it is good.
        assert_eq!(recorder.finish().ticks, 1);
    }
    let limits: [(Change, &str); 2] = [
        (|r| (0..129).for_each(|_| r.input.on_scroll(1.0)), "full"),
        (
            |r| {
                r.input.on_pointer(Vec2::new(-5.0, 9.0));
                r.input.on_button(MouseBtn::Left, true);
            },
            "missed",
        ),
    ];
    for (change, why) in limits {
        let (mut ctx, mut runtime) = start();
        runtime.record(&ctx).unwrap();
        change(&mut runtime);
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        let recorder = runtime.recorder.take().unwrap();
        assert!(recorder.problem().unwrap().contains(why), "{why}");
        assert!(recorder.finish().events.is_empty());
    }
    // Ten minutes, and then no more.
    let (mut ctx, mut runtime) = start();
    (runtime.world, runtime.voxels) = (World::new(), VoxelWorld::new());
    runtime.record(&ctx).unwrap();
    for _ in 0..36_001 {
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        runtime.input.end_step();
    }
    let recorder = runtime.recorder.take().unwrap();
    assert!(recorder.problem().unwrap().contains("full"));
    assert!(recorder.finish().check().is_ok());

    let (mut ctx, mut runtime) = start();
    let save = runtime.save(&ctx).unwrap();
    runtime.record(&ctx).unwrap();
    runtime.load(&mut ctx, &save).unwrap();
    assert!(
        runtime
            .recorder
            .unwrap()
            .problem()
            .unwrap()
            .contains("save")
    );
}

#[test]
fn the_clock_runs_across_a_scene_change() {
    let tape = parse(r#"{"tick":3,"press":"G"}"#, 8).unwrap();
    let mut tape = tape;
    tape.samples = (1..8).collect();
    let (seen, _) = play(&tape);
    let steps: Vec<_> = seen.iter().map(|o| (o.tick, &*o.scene)).collect();
    let wanted: Vec<_> = (1..=8)
        .map(|n| (n, if n < 4 { "main" } else { "cave" }))
        .collect();
    assert_eq!(steps, wanted);
}

#[test]
fn a_player_without_a_window_saves_and_goes_on() {
    let dir = std::env::temp_dir().join(format!("voxy2-headless-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = |name: &str| dir.join(name).display().to_string();
    let run = |args: &str| -> Result<HeadlessRun, String> {
        let args = args.split_whitespace().map(|a| match a.strip_prefix('@') {
            Some(name) => file(name),
            None => a.to_string(),
        });
        let options = PlayOptions::parse(args)?;
        assert!(options.is_headless());
        run_headless(&mut Game, &GameSource::Code, &options)
    };
    let mut whole = parse(r#"{"tick":5,"press":"W"},{"tick":30,"press":"Space"}"#, 60).unwrap();
    whole.samples = vec![20];
    let mut second = parse(r#"{"tick":10,"press":"Space"}"#, 40).unwrap();
    second.samples = vec![1];
    let mut first = whole.clone();
    (first.ticks, first.samples) = (20, vec![]);
    first.events.pop();
    std::fs::create_dir_all(&dir).unwrap();
    for (name, tape) in [("whole", &whole), ("first", &first), ("second", &second)] {
        std::fs::write(dir.join(name), tape.to_json()).unwrap();
    }
    let wanted = run("--slot-dir @s --replay @whole --report @deep/seen.json")
        .unwrap()
        .seen;
    let text = std::fs::read_to_string(dir.join("deep/seen.json")).unwrap();
    let report = v2_ecs::parse_json(&text).unwrap();
    assert_eq!(report, Observation::report(&wanted));

    let half = run("--slot-dir @s --replay @first --save-slot half")
        .unwrap()
        .seen;
    assert_eq!(half[0], wanted[0]);
    // The key that was held in the save is still held.
    let rest = run("--slot-dir @s --load-slot half --replay @second --screenshot @end.png");
    let rest = rest.unwrap();
    assert_eq!(rest.seen[1].crc, wanted[1].crc);
    assert_eq!(rest.seen[1].tick, 60);
    assert!(rest.stats.is_some() && dir.join("end.png").is_file());

    run("--slot-dir @s --load-slot half --steps 5 --save-slot more").unwrap();
    let slots = SlotStore::new(dir.join("s"));
    let ticks = |name: &str| {
        v2_runtime::open_save(&slots.read(name).unwrap())
            .unwrap()
            .0
            .ticks
    };
    assert_eq!((ticks("half"), ticks("more")), (20, 25));
    assert!(run("--slot-dir @s --load-slot none --steps 1").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn options_that_do_not_fit_are_refused() {
    let parse = |args: &str| PlayOptions::parse(args.split_whitespace().map(String::from));
    let options = parse("--pak a.pak --quick-slot q --record t.json --save-slot s").unwrap();
    assert!(!options.is_headless() && options.quick_slot.as_deref() == Some("q"));
    assert!(parse("--load-slot a --controls c").is_ok());
    for bad in [
        "--steps",
        "--steps x",
        "--replay t --steps 3",
        "--report r",
        "--record t --steps 3",
        "--record t --replay u",
        "--load",
        "file",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

/// The time stands still while the player looks at the keys, and nothing of it is on the tape.
#[test]
fn a_look_at_the_keys_is_not_recorded() {
    let (mut ctx, mut runtime) = start();
    runtime.record(&ctx).unwrap();
    let mut advance = |runtime: &mut EngineRuntime, n: u32| {
        (0..n).for_each(|_| runtime.advance(&mut ctx, &mut Game, 1.0 / 60.0));
    };
    let tap = |runtime: &mut EngineRuntime, key: InputKey| {
        runtime.input.on_key(key, true);
        runtime.input.on_key(key, false);
    };
    runtime.input.on_pointer(Vec2::new(700.0, 80.0));
    advance(&mut runtime, 3);
    tap(&mut runtime, InputKey::F2);
    assert!(runtime.input.panel_open());
    advance(&mut runtime, 3);
    runtime.input.on_scroll(2.0);
    runtime.input.on_button(MouseBtn::Left, true);
    runtime.input.on_button(MouseBtn::Left, false);
    runtime.input.on_pointer(Vec2::new(650.0, 80.0));
    tap(&mut runtime, InputKey::F2);
    assert!(!runtime.input.panel_open());
    runtime.input.on_key(InputKey::W, true);
    advance(&mut runtime, 9);
    let recorder = runtime.recorder.take().unwrap();
    assert_eq!(recorder.problem(), None);
    let tape = Tape::from_json(&recorder.finish().to_json()).unwrap();
    let (_, again) = play(&tape);
    assert_eq!(log(&again), log(&runtime));
}

/// What has come since the last step belongs to the first one of the tape.
#[test]
fn a_record_begins_with_what_no_step_has_seen() {
    let (mut ctx, mut runtime) = start();
    runtime.input.on_scroll(2.0);
    runtime.input.on_key(InputKey::W, true);
    runtime.input.on_key(InputKey::W, false);
    runtime.input.on_key(InputKey::Enter, true);
    runtime.record(&ctx).unwrap();
    for _ in 0..3 {
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        runtime.input.end_step();
    }
    let (_, again) = play(&runtime.recorder.take().unwrap().finish());
    assert_eq!(log(&again), log(&runtime));
}

/// Whoever records has let go of the keys of the save, and so has whoever plays the tape.
#[test]
fn a_tape_can_begin_at_a_save() {
    let dir = std::env::temp_dir().join(format!("voxy2-from-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut ctx, mut runtime) = start();
    ctx.slots = Some(SlotStore::new(dir.join("s")));
    let input = &mut runtime.input;
    input.on_key(InputKey::W, true);
    input.on_pointer(Vec2::new(200.0, 80.0));
    input.on_button(MouseBtn::Left, true);
    for _ in 0..5 {
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        runtime.input.end_step();
    }
    // Not seen by any step yet.
    runtime.input.on_pointer(Vec2::new(250.0, 90.0));
    runtime.input.on_scroll(1.0);
    runtime.input.on_key(InputKey::Enter, true);
    let slots = ctx.slots.clone().unwrap();
    runtime.save_slot(&ctx, "half").unwrap();
    let (mut ctx, mut runtime) = start();
    ctx.slots = Some(slots);
    runtime.input.on_pointer(Vec2::new(300.0, 100.0));
    runtime.resume_slot(&mut ctx, "half").unwrap();
    runtime.record(&ctx).unwrap();
    for n in 0..10 {
        match n {
            3 => runtime.input.on_pointer(Vec2::new(330.0, 100.0)),
            5 => runtime.input.on_key(InputKey::W, true),
            _ => {}
        }
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        runtime.input.end_step();
    }
    let tape = runtime.recorder.take().unwrap().finish();
    let (mut ctx, mut again) = start();
    ctx.slots = Some(SlotStore::new(dir.join("s")));
    again.load_slot(&mut ctx, "half").unwrap();
    again.replay(&mut ctx, &mut Game, &tape).unwrap();
    assert_eq!(log(&again), log(&runtime));
    let _ = std::fs::remove_dir_all(&dir);
}
