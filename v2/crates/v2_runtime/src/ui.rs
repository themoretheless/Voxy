//! The user interface made of components: what a click does and the picture of it.
use crate::scenes::load_scene;
use crate::{EngineContext, EngineRuntime, GamePlugin};
use v2_ecs::{Active, World};
use v2_math::Vec2;
use v2_physics::{SceneSwitch, apply_switch};
use v2_ui::UiDrawList;
use v2_ui::game::{Locale, UiElement, UiState, UiText, lay_out, reacts};
use v2_ui::locale::{Table, system_language};
use v2_ui::text::Font;

/// What an action starts with that opens the scene named after it.
const LOAD_SCENE: &str = "scene.load:";
/// Action that switches its own object off.
const HIDE: &str = "ui.hide";
/// Without a window there still have to be places to go to with keys.
const DEFAULT_VIEW: [f32; 2] = [1280.0, 720.0];

/// The scene that an action opens.
pub fn action_scene(action: &str) -> Option<&str> {
    action.strip_prefix(LOAD_SCENE).map(str::trim)
}

impl EngineContext {
    /// Takes the language of the player's system for all scenes that name none.
    pub fn use_system_language(&mut self) {
        let [all, lang] = ["LC_ALL", "LANG"].map(|name| std::env::var(name).ok());
        self.language = system_language(all.as_deref(), lang.as_deref());
    }

    /// Loads the fonts and translations that a world uses.
    pub fn sync_ui(&mut self, world: &World) {
        let mut last = "";
        for (_, text) in world.iter::<UiText>() {
            if text.font != last {
                last = &text.font;
                for key in last.split(',').map(str::trim).filter(|k| !k.is_empty()) {
                    if self.is_wanted(key, self.fonts.has(key)) {
                        self.load_font(key);
                    }
                }
            }
        }
        if let Some(locale) = Locale::of(world) {
            let key = &locale.table;
            if !key.is_empty() && self.is_wanted(key, self.words.get(key).is_some()) {
                self.load_table(key);
            }
        }
    }

    pub(crate) fn load_font(&mut self, key: &str) {
        let font = self.assets.load_watched(key).and_then(Font::parse);
        let font = font.map(|font| self.fonts.set(key, font));
        self.note(key, font);
    }

    pub(crate) fn load_table(&mut self, key: &str) {
        let bytes = self.assets.load_watched(key);
        let text = bytes.and_then(|b| String::from_utf8(b).map_err(|_| "is not UTF-8".into()));
        let table = text.and_then(|text| Table::parse(&text));
        let table = table.map(|table| self.words.set(key, table));
        self.note(key, table);
    }
}

impl EngineRuntime {
    /// Gives a locale without a language the one that the player had before, or that of the
    /// system, if there are translations for it. Not for a world that is being edited.
    pub fn choose_language(&mut self, ctx: &mut EngineContext, before: &str) {
        ctx.sync_ui(&self.world);
        let found = self.world.iter::<Locale>();
        let empty = found.filter(|(_, l)| l.language.trim().is_empty());
        let chosen = empty.filter_map(|(entity, locale)| {
            let table = ctx.words.get(&locale.table)?;
            let mut wanted = [Some(before), ctx.language.as_deref()]
                .into_iter()
                .flatten();
            let language = wanted.find_map(|tag| table.matching(tag))?.to_string();
            Some((
                entity,
                Locale {
                    language,
                    ..locale.clone()
                },
            ))
        });
        for (entity, locale) in chosen.collect::<Vec<_>>() {
            self.world.insert(entity, locale);
        }
    }

    fn view(&self) -> [f32; 2] {
        match self.input.viewport_size {
            size if size.x > 0.0 && size.y > 0.0 => [size.x, size.y],
            _ => DEFAULT_VIEW,
        }
    }

    /// Hands the input to the user interface before the game sees the rest of it, and does what
    /// the clicked elements ask the engine for.
    pub(crate) fn step_ui(&mut self) {
        if self.world.iter::<UiElement>().next().is_none() {
            return;
        }
        let (keys, view) = (self.input.ui_keys(), self.view());
        let taken = self.player.step(&mut self.world, view, &keys);
        self.input.hide_taken(taken);
        let clicked = self.world.iter::<UiState>().filter(|(_, s)| s.clicked);
        let clicked = clicked.filter_map(|(e, _)| Some((e, self.world.get::<UiElement>(e)?)));
        let clicked: Vec<_> = clicked.map(|(e, u)| (e, u.action.clone())).collect();
        for (entity, action) in clicked {
            if self.world.has::<SceneSwitch>(entity)
                && let Err(e) = apply_switch(&mut self.world, entity)
            {
                self.report(e);
            }
            if let Some(scene) = action_scene(&action) {
                load_scene(&mut self.world, scene);
            } else if action == HIDE {
                self.world.insert(entity, Active { on: false });
                self.world.sync_active();
            }
        }
    }

    /// The user interface of the world and, with a plugin, its HUD on top.
    pub fn draw_ui(
        &mut self,
        ctx: &mut EngineContext,
        plugin: Option<&mut dyn GamePlugin>,
        width: u32,
        height: u32,
    ) -> UiDrawList {
        ctx.sync_ui(&self.world);
        let frame = lay_out(&self.world, [width as f32, height as f32]);
        let painter = &mut self.painter;
        let mut list = painter.draw(&self.world, &frame, &ctx.fonts, &ctx.words);
        self.renderer.upload_glyphs(&ctx.gpu, &mut painter.atlas);
        if let Some(plugin) = plugin {
            let (world, voxels, stats) = (&self.world, &self.voxels, self.last_stats);
            plugin.draw_hud(world, voxels, stats, width, height, &mut list);
        }
        list
    }

    /// Clicks an element as if the pointer had: it has to be on the screen, enabled and not
    /// covered. The next steps do the rest.
    pub fn click(&mut self, entity: v2_ecs::Entity) -> Result<(), String> {
        let frame = lay_out(&self.world, self.view());
        let place = frame
            .get(entity)
            .ok_or("the element is not on the screen")?;
        if !place.enabled {
            return Err("the element is disabled".into());
        }
        if !reacts(&self.world, entity) {
            return Err("the element has neither an action nor a control".into());
        }
        let [x, y, w, h] = place.clip;
        let point = [x + w * 0.5, y + h * 0.5];
        if frame.at(&self.world, point).map(|e| e.entity) != Some(entity) {
            return Err("another element covers the middle of it".into());
        }
        self.input.on_pointer(Vec2::new(point[0], point[1]));
        self.input.on_button(crate::MouseBtn::Left, true);
        self.input.on_button(crate::MouseBtn::Left, false);
        Ok(())
    }
}
