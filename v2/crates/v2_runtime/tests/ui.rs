//! The user interface in a running game.
#[path = "../../v2_ui/tests/common/mod.rs"]
mod fonts;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use v2_assets::AssetSource;
use v2_ecs::{Active, Entity, Inactive, Name, World};
use v2_math::{Color, IVec3, Vec2};
use v2_physics::{SceneGroup, SceneSwitch};
use v2_runtime::*;
use v2_ui::game::*;
use v2_world::{BlockId, VoxelWorld};

const SIZE: (u32, u32) = (320, 180);
const FRAME: f32 = 1.0 / 60.0;

/// Counts what it sees in its steps.
#[derive(Default)]
struct Game {
    clicks: u32,
    digs: u32,
    jumps: u32,
    moves: f32,
    enters: u32,
}

impl GamePlugin for Game {
    fn name(&self) -> &'static str {
        "ui"
    }
    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        let button = world.spawn();
        world.insert(button, Name::new("Button"));
        let area = UiElement::new(0.0, 0.0, 0.5, 0.5).acting("start");
        world.insert(button, area.colored(Color::rgb(0.1, 0.2, 0.3)));
        voxels.set_block(IVec3::ZERO, BlockId::STONE);
    }
    fn fixed_update(&mut self, world: &mut World, _: &mut VoxelWorld, i: &InputState, _: f32) {
        self.clicks += ui_clicked(world, "start").is_some() as u32;
        self.digs += i.mouse_pressed(MouseBtn::Left) as u32;
        self.jumps += i.action("jump").pressed as u32;
        self.enters += i.key_pressed(InputKey::Enter) as u32;
        self.moves += i.action("move_x").value;
    }
}

/// Contents and how often they were written.
type File = (Vec<u8>, u64);

/// Files that a test can change.
#[derive(Clone, Debug, Default)]
struct Files(Rc<RefCell<BTreeMap<String, File>>>);

impl Files {
    fn put(&self, key: &str, bytes: impl Into<Vec<u8>>) {
        let mut files = self.0.borrow_mut();
        let age = files.get(key).map_or(0, |f| f.1);
        files.insert(key.into(), (bytes.into(), age + 1));
    }
}

impl AssetSource for Files {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        let files = self.0.borrow();
        let file = files.get(key).ok_or_else(|| format!("no file `{key}`"))?;
        Ok(file.0.clone())
    }
    fn modified(&self, key: &str) -> Option<std::time::SystemTime> {
        let age = self.0.borrow().get(key)?.1;
        Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(age))
    }
}

struct Run {
    ctx: EngineContext,
    runtime: EngineRuntime,
    game: Game,
}

impl Run {
    fn new(files: &Files) -> Self {
        let (mut ctx, mut game) = (EngineContext::new_headless().unwrap(), Game::default());
        ctx.set_asset_source(Box::new(files.clone()));
        let mut runtime = load_game(&mut ctx, &mut game, &GameSource::Code).unwrap();
        runtime.input.viewport_size = Vec2::new(SIZE.0 as f32, SIZE.1 as f32);
        Self { ctx, runtime, game }
    }

    fn advance(&mut self, seconds: f32) {
        self.runtime.advance(&mut self.ctx, &mut self.game, seconds);
    }

    /// One frame with one step.
    fn frame(&mut self) {
        self.runtime.step(&mut self.ctx, &mut self.game, FRAME);
        self.runtime.input.end_step();
    }

    fn mouse(&mut self, x: f32, y: f32, down: bool) {
        self.runtime.input.on_pointer(Vec2::new(x, y));
        self.runtime.input.on_button(MouseBtn::Left, down);
    }

    fn click(&mut self, x: f32, y: f32) {
        self.mouse(x, y, true);
        self.frame();
        self.mouse(x, y, false);
        self.frame();
    }

    fn key(&mut self, key: InputKey, down: bool) {
        self.runtime.input.on_key(key, down);
        self.frame();
    }

    fn button(&self) -> Entity {
        ui_named(&self.runtime.world, "Button")
    }

    fn picture(&mut self) -> Vec<u8> {
        let hud: Option<&mut dyn GamePlugin> = Some(&mut self.game);
        capture_frame(&mut self.ctx, &mut self.runtime, hud, SIZE.0, SIZE.1)
            .unwrap()
            .0
    }
}

fn ui_named(world: &World, name: &str) -> Entity {
    let mut all = world.iter::<Name>();
    all.find(|(_, n)| n.value == name).unwrap().0
}

#[test]
fn click_is_seen_once() {
    let mut run = Run::new(&Files::default());
    // Nothing is due, so press and release wait for the step that comes.
    run.mouse(10.0, 10.0, true);
    run.advance(0.001);
    run.mouse(10.0, 10.0, false);
    run.advance(0.001);
    assert_eq!(run.game.clicks, 0);
    run.advance(FRAME * 5.1);
    assert_eq!((run.game.clicks, run.game.digs), (1, 0));
    run.advance(FRAME * 5.0);
    assert_eq!(run.game.clicks, 1);
}

#[test]
fn consumed_press_does_not_dig() {
    let mut run = Run::new(&Files::default());
    run.mouse(10.0, 10.0, true);
    run.frame();
    let input = &run.runtime.input;
    assert!(!input.mouse_down(MouseBtn::Left) && !input.mouse_released(MouseBtn::Left));
    // Held, it does not start to dig beside the button either.
    run.mouse(300.0, 10.0, true);
    run.frame();
    run.mouse(300.0, 10.0, false);
    run.frame();
    assert_eq!((run.game.clicks, run.game.digs), (0, 0));
    run.click(300.0, 10.0);
    assert_eq!((run.game.clicks, run.game.digs), (0, 1));
    run.click(10.0, 10.0);
    assert_eq!((run.game.clicks, run.game.digs), (1, 1));
}

#[test]
fn keys_and_pads_belong_to_the_game_until_they_are_wanted() {
    let mut run = Run::new(&Files::default());
    run.key(InputKey::Enter, true);
    run.key(InputKey::Enter, false);
    run.key(InputKey::Space, true);
    run.key(InputKey::Space, false);
    assert_eq!(
        (run.game.clicks, run.game.enters, run.game.jumps),
        (0, 1, 1)
    );
    run.key(InputKey::Tab, true);
    run.key(InputKey::Tab, false);
    run.key(InputKey::Space, true);
    assert_eq!((run.game.clicks, run.game.jumps), (0, 1));
    run.key(InputKey::Space, false);
    assert_eq!((run.game.clicks, run.game.jumps), (1, 1));
    // Arrows walk through the interface and not through the world.
    run.key(InputKey::Right, true);
    run.key(InputKey::Right, false);
    assert_eq!(run.game.moves, 0.0);
    run.key(InputKey::D, true);
    run.key(InputKey::D, false);
    assert_eq!(run.game.moves, 1.0);
    // A press into the world gives the keys back.
    run.click(300.0, 10.0);
    run.key(InputKey::Right, true);
    run.key(InputKey::Right, false);
    assert_eq!(run.game.moves, 2.0);

    // The scene has actions of its own, and those of the interface work all the same.
    let own = run.runtime.world.spawn();
    let jump = InputAction::new("jump", "Pad South", "");
    run.runtime.world.insert(own, jump);
    let mut pad = |control: PadControl, value: f32| {
        run.runtime.input.on_pad(0, control, value);
        run.frame();
        (run.game.clicks, run.game.jumps)
    };
    pad(PadControl::South, 0.0);
    assert_eq!(pad(PadControl::South, 1.0), (1, 2));
    assert_eq!(pad(PadControl::South, 0.0), (1, 2));
    pad(PadControl::Start, 1.0);
    pad(PadControl::Start, 0.0);
    assert_eq!(pad(PadControl::South, 1.0), (1, 2));
    assert_eq!(pad(PadControl::South, 0.0), (2, 2));
    // Down and up again before any step.
    run.runtime.input.on_pad(0, PadControl::South, 1.0);
    run.runtime.input.on_pad(0, PadControl::South, 0.0);
    run.frame();
    assert_eq!((run.game.clicks, run.game.jumps), (3, 2));
    // A tool that taps the action does the same.
    run.runtime.input.activate("ui_activate").unwrap();
    run.frame();
    assert_eq!(run.game.clicks, 4);
}

#[test]
fn losing_the_window_clicks_nothing() {
    let mut run = Run::new(&Files::default());
    run.key(InputKey::Tab, true);
    run.key(InputKey::Enter, true);
    run.runtime.input.set_focused(false);
    run.runtime.input.set_focused(true);
    run.frame();
    run.mouse(10.0, 10.0, true);
    run.frame();
    run.runtime.input.set_focused(false);
    run.runtime.input.set_focused(true);
    run.mouse(10.0, 10.0, false);
    run.frame();
    assert_eq!(run.game.clicks, 0);
    // Without leaving, whatever was held is let go at once.
    run.mouse(10.0, 10.0, true);
    run.frame();
    let held = |run: &Run| {
        let state = run.runtime.world.get::<UiState>(run.button());
        state.is_some_and(|s| s.held)
    };
    assert!(held(&run));
    run.runtime.input.release_all();
    run.runtime.input.on_pointer(Vec2::new(10.0, 10.0));
    run.frame();
    assert!(!held(&run));
    // The next press is a new one.
    run.click(10.0, 10.0);
    assert_eq!(run.game.clicks, 1);
}

#[test]
fn buttons_switch_groups_hide_themselves_and_open_scenes() {
    let files = Files::default();
    let mut run = Run::new(&files);
    let world = &mut run.runtime.world;
    let button = ui_named(world, "Button");
    let group = |name: &str| SceneGroup { name: name.into() };
    let [on, off] = [(); 2].map(|()| world.spawn());
    world.insert(on, group("closed"));
    world.insert(off, group("open"));
    world.insert(off, Active { on: false });
    world.sync_active();
    let switch = SceneSwitch {
        enable: vec!["open".into()],
        disable: vec!["closed".into()],
        ..SceneSwitch::default()
    };
    world.insert(button, switch);
    let is_off = |run: &Run| [on, off].map(|e| run.runtime.world.has::<Inactive>(e));
    assert_eq!(is_off(&run), [false, true]);
    run.click(10.0, 10.0);
    assert_eq!(is_off(&run), [true, false]);

    // A switch that finds nobody says so and the game goes on.
    let world = &mut run.runtime.world;
    world.get_mut::<SceneSwitch>(button).unwrap().enable = vec!["nobody".into()];
    run.click(10.0, 10.0);
    assert!(run.runtime.problem().unwrap().contains("nobody"));
    let world = &mut run.runtime.world;
    world.remove::<SceneSwitch>(button);
    world.get_mut::<UiElement>(button).unwrap().action = "ui.hide".into();
    run.click(10.0, 10.0);
    assert!(run.runtime.world.has::<Inactive>(button));
    run.click(10.0, 10.0);
    assert_eq!(run.game.digs, 1);

    // The other scene greets with a button that leads back.
    let mut there = World::new();
    let back = there.spawn();
    there.insert(back, Name::new("Back"));
    let whole = UiElement::new(0.0, 0.0, 1.0, 1.0);
    there.insert(back, whole.clone().acting("scene.load:main"));
    let scene = SceneDocument::capture(&there, &VoxelWorld::new(), &run.ctx.types);
    let key = scene_key("menu").unwrap();
    files.put(&key, scene.to_json().unwrap().into_bytes());
    let world = &mut run.runtime.world;
    world.insert(on, whole.acting("scene.load: menu"));
    world.insert(on, Active { on: true });
    world.sync_active();
    run.click(10.0, 10.0);
    assert_eq!(run.runtime.scene, "menu");
    run.click(10.0, 10.0);
    assert_eq!(
        (run.runtime.scene.as_str(), run.runtime.transitions),
        ("main", 2)
    );
}

#[test]
fn a_tool_clicks_only_what_can_be_clicked() {
    let mut run = Run::new(&Files::default());
    let button = run.button();
    run.runtime.click(button).unwrap();
    run.frame();
    assert_eq!((run.game.clicks, run.game.digs), (1, 0));
    let world = &mut run.runtime.world;
    let above = world.spawn();
    world.insert(above, UiElement::new(0.2, 0.2, 0.2, 0.2));
    assert!(run.runtime.click(button).unwrap_err().contains("covers"));
    assert!(run.runtime.click(above).unwrap_err().contains("neither"));
    let world = &mut run.runtime.world;
    world.despawn(above);
    world.get_mut::<UiElement>(button).unwrap().enabled = false;
    assert!(run.runtime.click(button).unwrap_err().contains("disabled"));
    run.runtime.world.insert(button, Active { on: false });
    run.runtime.world.sync_active();
    assert!(run.runtime.click(button).unwrap_err().contains("not on"));
}

const TABLE: &str = r#"{"default":"en","strings":{"start":{"en":"Start","ru":"Начать"}}}"#;

fn with_words(files: &Files) -> Run {
    let mut run = Run::new(files);
    let world = &mut run.runtime.world;
    let button = ui_named(world, "Button");
    let text = UiText {
        font: "font.ttf".into(),
        ..UiText::new("raw", 24.0)
    };
    world.insert(button, text.centered());
    world.insert(button, LocalizedText::new("start"));
    let locale = Locale {
        table: "text/ui.json".into(),
        ..Locale::default()
    };
    world.insert(button, locale);
    run
}

#[test]
fn fonts_and_tables_are_loaded_and_loaded_again() {
    let files = Files::default();
    let letters = "StarНчть";
    let font = |advance: u16| fonts::TestFont::blocks(letters, advance).build();
    files.put("font.ttf", font(600));
    files.put("text/ui.json", TABLE);
    let mut run = with_words(&files);
    let button = run.button();
    let english = run.picture();
    assert_eq!(run.ctx.asset_error(), None);
    // Same input, same picture, although nothing has to be set again.
    assert!(run.picture() == english);
    let locale = |run: &mut Run, language: &str| {
        let locale = run.runtime.world.get_mut::<Locale>(button).unwrap();
        locale.language = language.into();
        run.picture()
    };
    let russian = locale(&mut run, "ru");
    assert!(russian != english);
    assert!(locale(&mut run, "en") == english);

    // A torn file leaves what was there, and a good one takes its place.
    files.put("font.ttf", &font(600)[..100]);
    files.put(
        "text/ui.json",
        r#"{"default":"en","strings":{"start":{"en":"{a:date}"}}}"#,
    );
    run.ctx.poll_assets();
    assert!(run.picture() == english);
    let error = run.ctx.asset_error().unwrap().to_string();
    assert!(error.contains("font.ttf"), "{error}");
    files.put("font.ttf", font(700));
    files.put("text/ui.json", TABLE.replace("Start", "tar"));
    run.ctx.poll_assets();
    let new = run.picture();
    assert_eq!(run.ctx.asset_error(), None);
    assert!(new != english);
    // Without a table the text of the object itself is there.
    run.runtime
        .world
        .get_mut::<LocalizedText>(button)
        .unwrap()
        .key = "gone".into();
    assert!(run.picture() != new);
}

#[test]
fn a_game_starts_in_the_language_of_the_player() {
    let files = Files::default();
    files.put("text/ui.json", TABLE);
    let mut run = with_words(&files);
    let world = &run.runtime.world;
    let scene = SceneDocument::capture(world, &VoxelWorld::new(), &run.ctx.types);
    let key = scene_key("menu").unwrap();
    files.put(&key, scene.to_json().unwrap().into_bytes());
    let mut language = |system: Option<&str>, before: &str| {
        run.ctx.language = system.map(String::from);
        let locale = Locale {
            language: before.into(),
            table: "text/ui.json".into(),
            ..Locale::default()
        };
        let world = &mut run.runtime.world;
        for (entity, _) in world
            .iter::<Locale>()
            .map(|(e, _)| (e, ()))
            .collect::<Vec<_>>()
        {
            world.insert(entity, locale.clone());
        }
        load_scene(world, "menu");
        run.frame();
        Locale::of(&run.runtime.world).unwrap().language.clone()
    };
    assert_eq!(language(None, ""), "");
    assert_eq!(language(Some("ru-RU"), ""), "ru");
    assert_eq!(language(Some("fr"), ""), "");
    // What the player has chosen in one scene counts in the next.
    assert_eq!(language(Some("en"), "ru"), "ru");
}

#[test]
fn letters_that_come_later_look_the_same() {
    let show = |run: &mut Run, text: &str| {
        let button = run.button();
        let text = UiText::new(text, 40.0);
        run.runtime.world.insert(button, text);
        run.picture()
    };
    // Each of them needs more room on the shelves of glyphs than the one before.
    let texts = ["a", "bcdefgh", "Ёжик", "WWWщ"];
    let mut run = Run::new(&Files::default());
    for text in texts {
        let mut fresh = Run::new(&Files::default());
        assert!(show(&mut run, text) == show(&mut fresh, text), "{text}");
    }
}

/// Keys are only taken for something: without a button they still belong to the game.
#[test]
fn an_empty_interface_takes_no_keys() {
    let mut run = Run::new(&Files::default());
    run.key(InputKey::Tab, true);
    run.key(InputKey::Tab, false);
    let button = run.button();
    run.runtime.world.insert(button, Active { on: false });
    run.runtime.world.sync_active();
    run.key(InputKey::Right, true);
    run.key(InputKey::Right, false);
    run.key(InputKey::Space, true);
    run.key(InputKey::Space, false);
    assert_eq!((run.game.moves, run.game.jumps), (1.0, 1));
    // The button is back, and nobody has chosen it yet.
    run.runtime.world.insert(button, Active { on: true });
    run.runtime.world.sync_active();
    run.key(InputKey::Space, true);
    run.key(InputKey::Space, false);
    assert_eq!((run.game.clicks, run.game.jumps), (0, 2));
    run.key(InputKey::Right, true);
    run.key(InputKey::Right, false);
    run.key(InputKey::Space, true);
    run.key(InputKey::Space, false);
    assert_eq!(
        (run.game.clicks, run.game.jumps, run.game.moves),
        (1, 2, 1.0)
    );
}
