//! What the user interface of a game is made of.
use v2_ecs::{Reflect, TypeRegistry, World};
use v2_math::Color;

/// Options that a drop-down list or a tab bar can have.
pub const MAX_OPTIONS: u32 = 64;
const MAX_ACTION: usize = 128;
const MAX_CONTENT: usize = 4096;

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "ui.element",
    category = "UI",
    persist,
    validate = Self::validate,
    doc = "Rectangle on the screen. Place and size are shares of the closest element above it, or of the whole view. What sticks out of an element above is cut off"
)]
pub struct UiElement {
    #[reflect(range = -2.0..=2.0, speed = 0.005)]
    pub x: f32,
    #[reflect(range = -2.0..=2.0, speed = 0.005)]
    pub y: f32,
    #[reflect(range = 0.001..=2.0, speed = 0.005)]
    pub w: f32,
    #[reflect(range = 0.001..=2.0, speed = 0.005)]
    pub h: f32,
    #[reflect(
        color,
        doc = "With no opacity it is an invisible frame that lets clicks through"
    )]
    pub color: Color,
    #[reflect(
        doc = "Counted from the element above. Higher ones are in front, equal ones in the order of the objects"
    )]
    pub layer: i32,
    #[reflect(doc = "Off, neither it nor anything below it reacts")]
    pub enabled: bool,
    #[reflect(
        doc = "Name under which the game hears of a click. `scene.load:NAME` opens a scene, `ui.hide` switches the object off, and a SceneSwitch next to it acts in any case"
    )]
    pub action: String,
}

impl Default for UiElement {
    fn default() -> Self {
        Self::new(0.35, 0.4, 0.3, 0.2)
    }
}

impl UiElement {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            color: Color::rgba(0.02, 0.03, 0.05, 0.85),
            layer: 0,
            enabled: true,
            action: String::new(),
        }
    }

    pub fn colored(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn acting(mut self, action: &str) -> Self {
        self.action = action.into();
        self
    }

    fn validate(&mut self) -> Result<(), String> {
        if ![self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err("place and size must be numbers".into());
        }
        (self.x, self.y) = (self.x.clamp(-2.0, 2.0), self.y.clamp(-2.0, 2.0));
        (self.w, self.h) = (self.w.clamp(0.001, 2.0), self.h.clamp(0.001, 2.0));
        if self.action.len() > MAX_ACTION {
            return Err(format!("the action is longer than {MAX_ACTION} bytes"));
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.align", category = "UI", persist)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "ui.text",
    category = "UI",
    persist,
    validate = Self::validate,
    doc = "Text in the element next to it"
)]
pub struct UiText {
    #[reflect(
        doc = "A .ttf file in the asset folder, or several with commas: what the first one lacks comes from the next. Empty is the built-in font"
    )]
    pub font: String,
    pub content: String,
    #[reflect(range = 1.0..=128.0, speed = 0.5)]
    pub size: f32,
    #[reflect(color)]
    pub color: Color,
    pub align: Align,
    pub valign: Align,
    #[reflect(range = 0.5..=4.0, speed = 0.05)]
    pub line_spacing: f32,
    #[reflect(
        range = 0.0..=16.0,
        doc = "Lines before the text is cut with an ellipsis; 0 cuts only after 16"
    )]
    pub max_lines: u32,
    #[reflect(
        range = 0.0..=8192.0,
        speed = 10.0,
        doc = "Height of a 16:9 view for which `size` is meant. The text grows and shrinks with the view. 0 is a size in pixels"
    )]
    pub reference_height: f32,
}

impl Default for UiText {
    fn default() -> Self {
        Self::new("Text", 16.0)
    }
}

impl UiText {
    /// A text that keeps its share of the view.
    pub fn new(content: impl Into<String>, size: f32) -> Self {
        Self {
            font: String::new(),
            content: content.into(),
            size,
            color: Color::rgb(0.9, 0.93, 0.95),
            align: Align::Start,
            valign: Align::Start,
            line_spacing: 1.0,
            max_lines: 0,
            reference_height: 540.0,
        }
    }

    pub fn centered(mut self) -> Self {
        (self.align, self.valign) = (Align::Center, Align::Center);
        self
    }

    /// Size in pixels in a view of this size.
    pub fn pixels(&self, [w, h]: [f32; 2]) -> f32 {
        let scale = match self.reference_height {
            r if r > 0.0 => (h / r).min(w / (r * 16.0 / 9.0)),
            _ => 1.0,
        };
        (self.size * scale).clamp(1.0, 128.0)
    }

    fn validate(&mut self) -> Result<(), String> {
        if ![self.size, self.line_spacing, self.reference_height]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err("sizes must be numbers".into());
        }
        self.size = self.size.clamp(1.0, 128.0);
        self.line_spacing = self.line_spacing.clamp(0.5, 4.0);
        self.max_lines = self.max_lines.min(16);
        self.reference_height = self.reference_height.clamp(0.0, 8192.0);
        if self.content.len() > MAX_CONTENT {
            return Err(format!("the text is longer than {MAX_CONTENT} bytes"));
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.control_kind", category = "UI", persist)]
pub enum ControlKind {
    #[default]
    Checkbox,
    /// Of all with the same `group` one is checked.
    Radio,
    Slider,
    Progress,
    Dropdown,
    TabBar,
}

/// Where a slider or a progress bar grows to.
#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.direction", category = "UI", persist)]
pub enum Direction {
    #[default]
    Right,
    Left,
    Up,
    Down,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "ui.control",
    category = "UI",
    persist,
    validate = Self::validate,
    doc = "Makes the element next to it something to set"
)]
pub struct UiControl {
    pub kind: ControlKind,
    #[reflect(
        speed = 0.05,
        doc = "Of a list or a tab bar the number of the option, from 0"
    )]
    pub value: f32,
    pub checked: bool,
    #[reflect(speed = 0.05)]
    pub min: f32,
    #[reflect(
        speed = 0.05,
        doc = "Of a list or a tab bar the number of the last option"
    )]
    pub max: f32,
    #[reflect(
        speed = 0.05,
        doc = "The slider stops at every such part from `min` on. 0 is anywhere"
    )]
    pub step: f32,
    #[reflect(doc = "Radio buttons of one group exclude each other")]
    pub group: i32,
    pub direction: Direction,
    #[reflect(doc = "Whether a drop-down list shows its options")]
    pub open: bool,
}

impl Default for UiControl {
    fn default() -> Self {
        Self::new(ControlKind::Checkbox)
    }
}

impl UiControl {
    pub fn new(kind: ControlKind) -> Self {
        Self {
            kind,
            value: 0.0,
            checked: false,
            min: 0.0,
            max: 1.0,
            step: 0.0,
            group: 0,
            direction: Direction::Right,
            open: false,
        }
    }

    pub fn slider(value: f32, min: f32, max: f32, step: f32) -> Self {
        Self {
            value,
            min,
            max,
            step,
            ..Self::new(ControlKind::Slider)
        }
    }

    /// A drop-down list or a tab bar with this many options.
    pub fn choice(kind: ControlKind, options: u32) -> Self {
        Self {
            max: options.saturating_sub(1) as f32,
            ..Self::new(kind)
        }
    }

    pub fn has_options(&self) -> bool {
        matches!(self.kind, ControlKind::Dropdown | ControlKind::TabBar)
    }

    /// How many options there are.
    pub fn options(&self) -> u32 {
        (self.max.round().max(0.0) as u32).min(MAX_OPTIONS - 1) + 1
    }

    /// The chosen option.
    pub fn option(&self) -> u32 {
        (self.value.round().max(0.0) as u32).min(self.options() - 1)
    }

    /// Where the value is between `min` and `max`.
    pub fn share(&self) -> f32 {
        let range = self.max - self.min;
        match range > 0.0 {
            true => ((self.value - self.min) / range).clamp(0.0, 1.0),
            false => 0.0,
        }
    }

    /// The closest value that a slider can have.
    pub fn snap(&self, value: f32) -> f32 {
        let value = match self.step > 0.0 {
            true => self.min + ((value - self.min) / self.step).round() * self.step,
            false => value,
        };
        // Not `clamp`, which panics when a game has written NaN into them.
        value.min(self.max).max(self.min)
    }

    fn validate(&mut self) -> Result<(), String> {
        if ![self.value, self.min, self.max, self.step]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err("value, min, max and step must be numbers".into());
        }
        if self.step < 0.0 {
            return Err("step must not be negative".into());
        }
        if self.has_options() {
            self.max = (self.options() - 1) as f32;
            self.value = self.option() as f32;
        } else if self.min >= self.max {
            return Err("min must be below max".into());
        } else {
            self.value = self.value.clamp(self.min, self.max);
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(
    id = "ui.option",
    category = "UI",
    persist,
    doc = "Below a drop-down list or a tab bar: an element that chooses the option, or a page that is there while the option is chosen"
)]
pub struct UiOption {
    #[reflect(range = 0.0..=63.0, doc = "Number of the option, from 0")]
    pub index: u32,
    pub page: bool,
}

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.axis", category = "UI", persist)]
pub enum Axis {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.cross_align", category = "UI", persist)]
pub enum CrossAlign {
    #[default]
    Start,
    Center,
    End,
    /// As large as the row.
    Stretch,
}

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.justify", category = "UI", persist)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
}

#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq)]
#[reflect(
    id = "ui.layout",
    category = "UI",
    persist,
    validate = Self::validate,
    doc = "Puts the elements right below this one in rows; their own places no longer count"
)]
pub struct UiLayout {
    pub direction: Axis,
    pub align: CrossAlign,
    pub justify: Justify,
    #[reflect(range = 0.0..=1.0, speed = 0.005, doc = "Between two elements, as a share of this one")]
    pub spacing: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.005, doc = "Around all of them, as a share of this one")]
    pub padding: f32,
    #[reflect(doc = "Starts a new row when the old one is full")]
    pub wrap: bool,
    #[reflect(range = 0.0..=64.0, doc = "Elements in a row; 0 is as many as there are")]
    pub columns: u32,
    #[reflect(doc = "Makes this element as large as what is in it")]
    pub auto_size: bool,
}

impl UiLayout {
    fn validate(&mut self) -> Result<(), String> {
        if !self.spacing.is_finite() || !self.padding.is_finite() {
            return Err("spacing and padding must be numbers".into());
        }
        self.spacing = self.spacing.clamp(0.0, 1.0);
        self.padding = self.padding.clamp(0.0, 1.0);
        self.columns = self.columns.min(64);
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "ui.layout_item",
    category = "UI",
    persist,
    validate = Self::validate,
    doc = "How an element below a UiLayout changes with the room there is"
)]
pub struct UiLayoutItem {
    #[reflect(range = 0.0..=16.0, speed = 0.1, doc = "Share of the free room that it takes")]
    pub grow: f32,
    #[reflect(range = 0.0..=16.0, speed = 0.1, doc = "How much it gives when there is too little")]
    pub shrink: f32,
}

impl Default for UiLayoutItem {
    fn default() -> Self {
        Self {
            grow: 0.0,
            shrink: 1.0,
        }
    }
}

impl UiLayoutItem {
    fn validate(&mut self) -> Result<(), String> {
        if !self.grow.is_finite() || !self.shrink.is_finite() {
            return Err("grow and shrink must be numbers".into());
        }
        self.grow = self.grow.clamp(0.0, 16.0);
        self.shrink = self.shrink.clamp(0.0, 16.0);
        Ok(())
    }
}

/// What the player does with an element that reacts. The engine puts it there and keeps it up to
/// date before `fixed_update`; it is not saved. `clicked` and `changed` are on for one step.
#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "ui.state", category = "UI")]
pub struct UiState {
    #[reflect(read_only)]
    pub hovered: bool,
    #[reflect(read_only)]
    pub held: bool,
    #[reflect(read_only)]
    pub focused: bool,
    #[reflect(read_only)]
    pub clicked: bool,
    #[reflect(read_only, doc = "The player gave the control another value")]
    pub changed: bool,
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(id = "ui.text_arg", category = "UI", persist)]
pub struct TextArg {
    pub name: String,
    pub value: String,
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "ui.localized_text",
    category = "UI",
    persist,
    validate = Self::validate,
    doc = "Shows a translation instead of the text next to it. Without one that text stays"
)]
pub struct LocalizedText {
    pub key: String,
    #[reflect(doc = "What `{name}` in the translation stands for")]
    pub args: Vec<TextArg>,
}

impl LocalizedText {
    pub fn new(key: &str) -> Self {
        Self {
            key: key.into(),
            args: Vec::new(),
        }
    }

    /// Sets what `{name}` stands for.
    pub fn set(&mut self, name: &str, value: impl ToString) {
        let value = value.to_string();
        match self.args.iter_mut().find(|a| a.name == name) {
            Some(arg) => arg.value = value,
            None => self.args.push(TextArg {
                name: name.into(),
                value,
            }),
        }
    }

    fn validate(&mut self) -> Result<(), String> {
        if self.args.len() > 16 {
            return Err("at most 16 arguments".into());
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "ui.locale",
    category = "UI",
    persist,
    doc = "Language of all LocalizedText of the scene. The object with the lowest number counts"
)]
pub struct Locale {
    #[reflect(doc = "Table of translations in the asset folder, like text/menu.json")]
    pub table: String,
    #[reflect(doc = "Like en or pt-BR. Empty is the language of the player's system")]
    pub language: String,
    #[reflect(doc = "Languages to try next, with commas between them")]
    pub fallbacks: String,
}

impl Locale {
    /// The locale of a world.
    pub fn of(world: &World) -> Option<&Self> {
        let on = world
            .iter::<Self>()
            .filter(|(e, _)| !world.has::<v2_ecs::Inactive>(*e));
        on.min_by_key(|(e, _)| *e).map(|(_, locale)| locale)
    }
}

pub fn register_ui_types(types: &mut TypeRegistry) {
    types.register::<UiElement>();
    types.register::<UiText>();
    types.register::<UiControl>();
    types.register::<UiOption>();
    types.register::<UiLayout>();
    types.register::<UiLayoutItem>();
    types.register::<UiState>();
    types.register::<LocalizedText>();
    types.register::<Locale>();
}
