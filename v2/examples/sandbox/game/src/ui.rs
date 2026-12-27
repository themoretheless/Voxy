//! The user interface of the sandbox: block slots, a counter and a menu in two languages.

use crate::BuilderState;
use v2_audio::AudioListener;
use v2_ecs::{Active, Entity, Name, Parent, World};
use v2_math::Color;
use v2_physics::{SceneGroup, SceneSwitch};
use v2_ui::game::{
    Axis, ControlKind, CrossAlign, Locale, LocalizedText, UiControl, UiElement, UiLayout, UiText,
    ui_changed, ui_clicked,
};
use v2_world::BlockId;

/// Texts in all languages.
pub const WORDS: &str = "text/sandbox.json";

/// Action, text and colour of a block that can be placed.
pub(crate) const SLOTS: [(&str, BlockId, &str, u32); 4] = [
    ("slot_1", BlockId::GRASS, "block.grass", 0x4D8B46),
    ("slot_2", BlockId::STONE, "block.stone", 0x7F868F),
    ("slot_3", BlockId::BRICK, "block.brick", 0xA44D3D),
    ("slot_4", BlockId::GLOW_AMBER, "block.glow", 0xF6C453),
];
const LANGUAGES: [(&str, &str, &str); 2] = [
    ("language_en", "en", "English"),
    ("language_ru", "ru", "Русский"),
];

const PLATE: Color = Color::rgba(0.06, 0.08, 0.11, 0.78);
const CHOSEN: Color = Color::rgba(0.10, 0.34, 0.33, 0.95);
const BUTTON: Color = Color::rgba(0.12, 0.28, 0.55, 1.0);

fn add(world: &mut World, name: &str, above: Option<Entity>, element: UiElement) -> Entity {
    let e = world.spawn();
    world.insert(e, Name::new(name));
    world.insert(e, element);
    if let Some(entity) = above {
        world.insert(e, Parent { entity });
    }
    e
}

/// A text that is as large on every screen, translated if there is a key.
fn write(world: &mut World, e: Entity, key: &str, text: &str, size: f32) {
    let text = UiText {
        reference_height: 540.0,
        color: Color::hex(0xF0F6FC),
        ..UiText::new(text, size)
    };
    world.insert(e, text.centered());
    if !key.is_empty() {
        world.insert(e, LocalizedText::new(key));
    }
}

fn spawn_slots(world: &mut World) {
    let place = UiElement::new(0.32, 0.925, 0.36, 0.055).colored(Color::TRANSPARENT);
    let bar = add(world, "Slots", None, place);
    let row = UiLayout {
        spacing: 0.02,
        ..UiLayout::default()
    };
    world.insert(bar, row);
    for (action, _, key, color) in SLOTS {
        let place = UiElement::new(0.0, 0.0, 0.235, 1.0).colored(PLATE);
        let slot = add(world, action, Some(bar), place.acting(action));
        write(world, slot, key, "", 8.0);
        // Below the text, because whatever is in front takes the click.
        let place = UiElement::new(0.0, 0.88, 1.0, 0.12).colored(Color::hex(color));
        add(world, "Swatch", Some(slot), place);
    }
}

fn spawn_menu(world: &mut World) {
    let group = |name: &str| SceneGroup { name: name.into() };
    let switch = |enable: &str, disable: &str| SceneSwitch {
        enable: vec![enable.into()],
        disable: vec![disable.into()],
        ..SceneSwitch::default()
    };
    let place = UiElement::new(0.88, 0.02, 0.11, 0.055).colored(PLATE);
    let open = add(world, "MenuButton", None, place.acting("menu"));
    write(world, open, "menu.open", "", 10.0);
    world.insert(open, group("menu_closed"));
    world.insert(open, switch("menu_open", "menu_closed"));

    let place = UiElement::new(0.34, 0.15, 0.32, 0.66).colored(Color::rgba(0.03, 0.05, 0.08, 0.94));
    let menu = add(world, "Menu", None, UiElement { layer: 1, ..place });
    world.insert(menu, group("menu_open"));
    world.insert(menu, Active { on: false });
    let column = UiLayout {
        direction: Axis::Vertical,
        align: CrossAlign::Stretch,
        spacing: 0.035,
        padding: 0.06,
        ..UiLayout::default()
    };
    world.insert(menu, column);
    let line = |world: &mut World, name: &str, h: f32, color| {
        let place = UiElement::new(0.0, 0.0, 1.0, h).colored(color);
        add(world, name, Some(menu), place)
    };
    let title = line(world, "MenuTitle", 0.13, Color::TRANSPARENT);
    write(world, title, "menu.title", "", 14.0);
    let start = line(world, "Start", 0.13, BUTTON);
    write(world, start, "menu.start", "", 12.0);
    world.insert(start, switch("menu_closed", "menu_open"));
    if let Some(button) = world.get_mut::<UiElement>(start) {
        button.action = "start".into();
    }
    let label = line(world, "VolumeLabel", 0.06, Color::TRANSPARENT);
    write(world, label, "menu.volume", "", 9.0);
    let volume = line(world, "VolumeSlider", 0.08, PLATE);
    let ears = world.iter::<AudioListener>().next();
    let gain = ears.map_or(1.0, |(_, l)| l.master_gain);
    world.insert(volume, UiControl::slider(gain, 0.0, 1.0, 0.05));
    if let Some(slider) = world.get_mut::<UiElement>(volume) {
        slider.action = "volume".into();
    }
    let label = line(world, "LanguageLabel", 0.06, Color::TRANSPARENT);
    write(world, label, "menu.language", "", 9.0);
    let row = line(world, "Languages", 0.1, Color::TRANSPARENT);
    let layout = UiLayout {
        spacing: 0.04,
        ..UiLayout::default()
    };
    world.insert(row, layout);
    for (action, tag, text) in LANGUAGES {
        let place = UiElement::new(0.0, 0.0, 0.48, 1.0).colored(PLATE);
        let choice = add(world, action, Some(row), place.acting(action));
        write(world, choice, "", text, 9.0);
        let radio = UiControl {
            checked: tag == "en",
            ..UiControl::new(ControlKind::Radio)
        };
        world.insert(choice, radio);
    }
    let cellar = line(world, "ToTheCellar", 0.1, PLATE);
    write(world, cellar, "menu.cellar", "", 10.0);
    if let Some(button) = world.get_mut::<UiElement>(cellar) {
        button.action = "scene.load:cellar".into();
    }
}

pub(crate) fn spawn(world: &mut World) {
    let locale = world.spawn();
    world.insert(locale, Name::new("Language"));
    let table = Locale {
        table: WORDS.into(),
        ..Locale::default()
    };
    world.insert(locale, table);
    spawn_slots(world);
    let place = UiElement::new(0.011, 0.08, 0.24, 0.047).colored(PLATE);
    let counter = add(world, "PlacedCounter", None, place);
    write(world, counter, "stats.placed", "", 9.0);
    let mut text = LocalizedText::new("stats.placed");
    text.set("n", 0);
    world.insert(counter, text);
    spawn_menu(world);
}

/// Carries out what the player has set in the menu.
pub(crate) fn update_menu(world: &mut World) {
    if let Some(slider) = ui_changed(world, "volume")
        && let Some(gain) = world.get::<UiControl>(slider).map(|c| c.value)
    {
        for (_, listener) in world.iter_mut::<AudioListener>() {
            listener.master_gain = gain;
        }
    }
    let wanted = LANGUAGES.iter().find(|l| ui_clicked(world, l.0).is_some());
    if let Some((_, tag, _)) = wanted {
        for (_, locale) in world.iter_mut::<Locale>() {
            locale.language = tag.to_string();
        }
    }
    // The language may also come from the player's system or from another scene.
    let language = Locale::of(world).map_or("", |l| &l.language);
    let is_russian = language.starts_with("ru");
    let mut news = Vec::new();
    for (e, element) in world.iter::<UiElement>() {
        let found = LANGUAGES.iter().find(|l| l.0 == element.action);
        if let (Some((_, tag, _)), Some(radio)) = (found, world.get::<UiControl>(e)) {
            let checked = (*tag == "ru") == is_russian;
            if checked != radio.checked {
                news.push((e, UiControl { checked, ..*radio }));
            }
        }
    }
    for (e, radio) in news {
        world.insert(e, radio);
    }
}

/// Shows which block is chosen and how many have been placed.
pub(crate) fn show_builder(world: &mut World, builder: &BuilderState) {
    let mut news = Vec::new();
    for (e, element) in world.iter::<UiElement>() {
        if let Some((_, block, ..)) = SLOTS.iter().find(|s| s.0 == element.action) {
            let is_chosen = u32::from(block.0) == builder.selected_block;
            let color = if is_chosen { CHOSEN } else { PLATE };
            if element.color != color {
                news.push((e, color));
            }
        }
    }
    for (e, color) in news {
        if let Some(element) = world.get_mut::<UiElement>(e) {
            element.color = color;
        }
    }
    let placed = builder.placed.to_string();
    let shows =
        |t: &LocalizedText| t.key == "stats.placed" && t.args.iter().all(|a| a.value != placed);
    let counter = world.iter::<LocalizedText>().find(|(_, t)| shows(t));
    if let Some(counter) = counter.map(|(e, _)| e)
        && let Some(text) = world.get_mut::<LocalizedText>(counter)
    {
        text.set("n", placed);
    }
}
