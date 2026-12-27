//! Named actions: what the player wants, whatever keys or sticks say it.

use crate::pad::{MAX_PADS, PadControl};
use crate::rebind::Overrides;
use crate::{InputKey, MouseBtn};
use std::collections::HashMap;
use std::sync::OnceLock;
use v2_ecs::{Entity, Name, Pack, Packer, Reflect, Unpacker, World};

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.input_action",
    category = "Input",
    persist,
    validate = Self::validate,
    doc = "Action that the game reads by name. Without any in the scene the standard set works: move_x, move_z, jump, look_x and look_y. ui_up, ui_down, ui_left, ui_right, ui_activate and ui_toggle_nav work in any case"
)]
pub struct InputAction {
    pub name: String,
    #[reflect(
        doc = "Controls that push towards 1, separated by commas: D, Right, Mouse Left, Pad LX, Pad South, Pad2 South. `*0.5` after a control makes it weaker"
    )]
    pub positive: String,
    #[reflect(doc = "Controls that push towards -1")]
    pub negative: String,
    #[reflect(
        range = 0.0..=0.95,
        speed = 0.05,
        doc = "Smaller values count as none, the rest is stretched over the whole range"
    )]
    pub dead_zone: f32,
}

impl Default for InputAction {
    fn default() -> Self {
        Self::new("action", "", "")
    }
}

impl InputAction {
    pub fn new(name: &str, positive: &str, negative: &str) -> Self {
        Self {
            name: name.into(),
            positive: positive.into(),
            negative: negative.into(),
            dead_zone: 0.0,
        }
    }

    fn validate(&mut self) -> Result<(), String> {
        if self.dead_zone.is_nan() {
            return Err("dead_zone must be a number".into());
        }
        self.dead_zone = self.dead_zone.clamp(0.0, 0.95);
        Ok(())
    }

    /// What a game without actions of its own gets.
    pub fn defaults() -> Vec<Self> {
        [
            ("move_x", "D, Right, Pad LX", "A, Left"),
            ("move_z", "S, Down, Pad LY", "W, Up"),
            ("jump", "Space, Pad South", ""),
            ("look_x", "Pad RX", ""),
            ("look_y", "Pad RY", ""),
            ("ui_up", "Pad Up", ""),
            ("ui_down", "Pad Down", ""),
            ("ui_left", "Pad Left", ""),
            ("ui_right", "Pad Right", ""),
            ("ui_activate", "Pad South", ""),
            ("ui_toggle_nav", "Pad Start", ""),
        ]
        .map(|(name, positive, negative)| Self::new(name, positive, negative))
        .into()
    }
}

/// `pressed` and `released` tell what happened since the last step, both after a short tap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActionState {
    pub value: f32,
    pub held: bool,
    pub pressed: bool,
    pub released: bool,
}

/// Something that a player can press or push.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    Key(InputKey),
    Mouse(MouseBtn),
    Pad(u8, PadControl),
}

const KEYS: usize = InputKey::ALL.len();
const BUTTONS: [(MouseBtn, &str); 3] = [
    (MouseBtn::Left, "Mouse Left"),
    (MouseBtn::Right, "Mouse Right"),
    (MouseBtn::Middle, "Mouse Middle"),
];
const PAD: usize = PadControl::ALL.len();
const CONTROLS: usize = KEYS + BUTTONS.len() + MAX_PADS * PAD;

impl Control {
    pub(crate) fn slot(self) -> usize {
        match self {
            Self::Key(key) => key as usize,
            Self::Mouse(button) => KEYS + button as usize,
            Self::Pad(pad, control) => KEYS + BUTTONS.len() + pad as usize * PAD + control as usize,
        }
    }

    pub(crate) fn all() -> impl Iterator<Item = Self> {
        let keys = InputKey::ALL.iter().map(|&key| Self::Key(key));
        let buttons = BUTTONS.iter().map(|b| Self::Mouse(b.0));
        let pads = (0..MAX_PADS as u8)
            .flat_map(|pad| PadControl::ALL.iter().map(move |&c| Self::Pad(pad, c)));
        keys.chain(buttons).chain(pads)
    }

    /// The other one of two keys that also have a name in common, and that name.
    pub(crate) fn pair(self) -> Option<(Self, Self)> {
        let Self::Key(key) = self else { return None };
        key.pair()
            .map(|(twin, both)| (Self::Key(twin), Self::Key(both)))
    }

    /// Whether it is the common name of two keys.
    pub(crate) fn is_both(self) -> bool {
        let both = [InputKey::Shift, InputKey::Ctrl, InputKey::Alt];
        both.map(Self::Key).contains(&self)
    }

    /// Whether one press can be both: `Shift` is either of the two.
    pub(crate) fn overlaps(self, other: Self) -> bool {
        let is_part = |a: Self, b| a.pair().is_some_and(|(_, both)| both == b);
        self == other || is_part(self, other) || is_part(other, self)
    }

    pub fn is_axis(self) -> bool {
        matches!(self, Self::Pad(_, control) if control.is_axis())
    }

    pub fn name(self) -> String {
        match self {
            Self::Key(key) => key.name().into(),
            Self::Mouse(button) => BUTTONS[button as usize].1.into(),
            Self::Pad(0, control) => format!("Pad {}", control.name()),
            Self::Pad(pad, control) => format!("Pad{} {}", pad + 1, control.name()),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let is = |name: &str| name.eq_ignore_ascii_case(text);
        if let Some(&key) = InputKey::ALL.iter().find(|k| is(k.name())) {
            return Some(Self::Key(key));
        }
        if let Some(&(button, _)) = BUTTONS.iter().find(|b| is(b.1)) {
            return Some(Self::Mouse(button));
        }
        let (pad, name) = text.split_once(' ')?;
        let number = pad.get(..3).filter(|p| p.eq_ignore_ascii_case("pad"));
        let pad = match number.map(|_| &pad[3..])? {
            "" => 0,
            n => n.parse::<usize>().ok()?.checked_sub(1)?,
        };
        let mut all = PadControl::ALL.iter();
        let control = all.find(|c| c.name().eq_ignore_ascii_case(name.trim()))?;
        (pad < MAX_PADS).then_some(Self::Pad(pad as u8, *control))
    }
}

/// By name, which means the same when there are more keys one day.
impl Pack for Control {
    fn pack(&self, to: &mut Packer) {
        to.text(&self.name());
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        Self::parse(&String::unpack(from)?)
    }
}

v2_ecs::pack!(ActionState {
    value,
    held,
    pressed,
    released
});

/// Name of an action, its state and what a tool pushes it with.
pub(crate) type HeldAction = (String, ActionState, Option<(f32, u32)>);

/// A control and how strongly it pushes, from -1 to 1.
pub(crate) type Binding = (Control, f32);

/// Reads the two lists of an action.
pub(crate) fn parse_bindings(positive: &str, negative: &str) -> Result<Vec<Binding>, String> {
    let mut bindings: Vec<Binding> = Vec::new();
    for (list, sign) in [(positive, 1.0), (negative, -1.0)] {
        let items = list.split(',').map(str::trim);
        for item in items.filter(|_| !list.trim().is_empty()) {
            let (name, scale) = match item.split_once('*') {
                Some((name, scale)) => (name.trim(), scale.trim().parse().unwrap_or(f32::NAN)),
                None => (item, 1.0),
            };
            let control = Control::parse(name).ok_or_else(|| format!("no control `{name}`"))?;
            if !(scale > 0.0 && scale <= 1.0) {
                return Err(format!(
                    "the scale in `{item}` must be above 0 and at most 1"
                ));
            }
            if bindings.iter().any(|b| b.0 == control) {
                return Err(format!("`{name}` is there twice"));
            }
            bindings.push((control, sign * scale));
        }
    }
    Ok(bindings)
}

/// `bindings` once `control` is taken from them. Of a name for two keys the other key is left.
pub(crate) fn without(bindings: &[Binding], control: Control) -> Vec<Binding> {
    let is_free = |b: &&Binding| !b.0.overlaps(control);
    let mut left: Vec<_> = bindings.iter().filter(is_free).copied().collect();
    let both = |b: &Binding| Some((control.pair()?, b.1)).filter(|(pair, _)| pair.1 == b.0);
    if let Some(((twin, _), scale)) = bindings.iter().find_map(both)
        && !left.iter().any(|b| b.0 == twin)
    {
        left.push((twin, scale));
    }
    left
}

/// The reverse of `parse_bindings`.
pub(crate) fn format_bindings(bindings: &[Binding]) -> [String; 2] {
    [1.0, -1.0].map(|sign| {
        let list = bindings.iter().filter(|b| b.1 * sign > 0.0);
        let list = list.map(|&(control, scale)| match scale.abs() {
            1.0 => control.name(),
            scale => format!("{}*{scale}", control.name()),
        });
        list.collect::<Vec<_>>().join(", ")
    })
}

#[derive(Clone, Debug)]
pub(crate) struct Action {
    pub name: String,
    pub bindings: Vec<Binding>,
    /// Bindings of the scene, without the player's changes.
    pub authored: Vec<Binding>,
    dead_zone: f32,
    /// Pushed by a tool: how strongly and for how many more steps.
    pushed: Option<(f32, u32)>,
    state: ActionState,
}

impl Action {
    pub fn state(&self) -> ActionState {
        self.state
    }

    fn update(&mut self, values: &[f32]) {
        let pushed = self.pushed.map_or(0.0, |p| p.0);
        let controls = self.bindings.iter().map(|b| values[b.0.slot()] * b.1);
        let sum = (controls.sum::<f32>() + pushed).clamp(-1.0, 1.0);
        let beyond = (sum.abs() - self.dead_zone).max(0.0);
        let value = sum.signum() * beyond / (1.0 - self.dead_zone);
        let held = value.abs() > 1e-6;
        let state = &mut self.state;
        state.pressed |= held && !state.held;
        state.released |= !held && state.held;
        state.value = if held { value } else { 0.0 };
        state.held = held;
    }
}

/// The actions of a scene with the player's own keys in place.
#[derive(Clone, Debug)]
pub struct ActionMap {
    scene: Vec<InputAction>,
    overrides: Overrides,
    actions: Vec<Action>,
    by_name: HashMap<String, usize>,
    /// For each control, the actions that use it.
    users: Vec<Vec<usize>>,
    values: Vec<f32>,
    /// Tick at which the components were read.
    seen: u64,
    count: usize,
    scene_problem: Option<String>,
    override_problem: Option<String>,
    /// First name that the game has asked for in vain.
    unknown: OnceLock<String>,
}

impl Default for ActionMap {
    fn default() -> Self {
        let mut map = Self {
            scene: InputAction::defaults(),
            overrides: Overrides::default(),
            actions: Vec::new(),
            by_name: HashMap::new(),
            users: Vec::new(),
            values: vec![0.0; CONTROLS],
            seen: 0,
            count: 0,
            scene_problem: None,
            override_problem: None,
            unknown: OnceLock::new(),
        };
        map.compile();
        map
    }
}

/// The usable actions of a world and what is wrong with the others.
fn read_actions(world: &World) -> (Vec<InputAction>, Vec<String>) {
    let mut found: Vec<_> = world.iter::<InputAction>().collect();
    found.sort_by_key(|(e, _)| e.index);
    let (mut actions, mut problems): (Vec<InputAction>, _) = (Vec::new(), Vec::new());
    for (entity, action) in found {
        let taken = actions.iter().any(|a| a.name == action.name);
        let problem = match parse_bindings(&action.positive, &action.negative) {
            _ if action.name.is_empty() => "it has no name".into(),
            _ if taken => "another object has an action with this name".into(),
            Err(e) => e,
            Ok(_) => {
                actions.push(action.clone());
                continue;
            }
        };
        problems.push(describe(world, entity, &action.name, &problem));
    }
    (actions, problems)
}

fn describe(world: &World, entity: Entity, action: &str, problem: &str) -> String {
    let object = world.get::<Name>(entity).map_or("", |n| n.value.as_str());
    format!("input action `{action}` of `{object}`: {problem}")
}

/// Tells what is wrong with the first action of a world that does not work.
pub fn check_actions(world: &World) -> Result<(), String> {
    let problem = read_actions(world).1.into_iter().next();
    problem.map_or(Ok(()), Err)
}

impl ActionMap {
    /// Reads the actions of another world, whose ticks say nothing about those of the last one.
    pub(crate) fn start_over(&mut self, world: &World) {
        self.count = usize::MAX;
        self.sync(world);
    }

    pub(crate) fn sync(&mut self, world: &World) {
        let count = world.iter::<InputAction>().count();
        let is_same = count == self.count
            && (count == 0 || world.changed_since::<InputAction>(self.seen).is_empty());
        // Changes made later in this tick have to be seen in the next one.
        self.seen = world.tick();
        if is_same {
            return;
        }
        self.count = count;
        let (scene, problems) = read_actions(world);
        self.scene_problem = problems.into_iter().next();
        self.scene = match count {
            0 => InputAction::defaults(),
            _ => scene,
        };
        self.unknown = OnceLock::new();
        self.compile();
    }

    /// What is held at the moment: controls that are not at rest and actions that anybody uses.
    pub(crate) fn held(&self) -> (Vec<(Control, f32)>, Vec<HeldAction>) {
        let values = Control::all().map(|c| (c, self.values[c.slot()]));
        let actions = self
            .actions
            .iter()
            .map(|a| (a.name.clone(), a.state, a.pushed));
        let is_used = |a: &HeldAction| a.1 != ActionState::default() || a.2.is_some();
        (
            values.filter(|(_, v)| *v != 0.0).collect(),
            actions.filter(is_used).collect(),
        )
    }

    pub(crate) fn hold_all(&mut self, values: Vec<(Control, f32)>, actions: Vec<HeldAction>) {
        self.values.fill(0.0);
        for (control, value) in values {
            self.values[control.slot()] = value;
        }
        for action in &mut self.actions {
            let held = actions.iter().find(|a| a.0 == action.name);
            (action.state, action.pushed) = held.map(|a| (a.1, a.2)).unwrap_or_default();
        }
    }

    pub(crate) fn is_pushed(&self) -> bool {
        self.actions.iter().any(|a| a.pushed.is_some())
    }

    /// Builds the actions anew. What is held stays held, under the new keys at once.
    fn compile(&mut self) {
        // The user interface is there in every scene, and so are its actions.
        for action in InputAction::defaults() {
            let is_there = self.scene.iter().any(|a| a.name == action.name);
            if action.name.starts_with("ui_") && !is_there {
                self.scene.push(action);
            }
        }
        let old = std::mem::take(&mut self.actions);
        let mut old_states: HashMap<_, _> = old
            .into_iter()
            .map(|a| (a.name, (a.state, a.pushed)))
            .collect();
        self.override_problem = None;
        self.by_name.clear();
        self.users = vec![Vec::new(); CONTROLS];
        for (i, action) in self.scene.iter().enumerate() {
            let authored = parse_bindings(&action.positive, &action.negative).unwrap_or_default();
            let mut bindings = authored.clone();
            if let Some([positive, negative]) = self.overrides.get(&action.name) {
                match parse_bindings(positive, negative) {
                    Ok(own) => bindings = own,
                    Err(e) => {
                        let problem = format!("own keys for `{}`: {e}", action.name);
                        self.override_problem.get_or_insert(problem);
                    }
                }
            }
            for (control, _) in &bindings {
                self.users[control.slot()].push(i);
            }
            let (state, pushed) = old_states.remove(&action.name).unwrap_or_default();
            let mut action = Action {
                name: action.name.clone(),
                bindings,
                authored,
                dead_zone: action.dead_zone,
                pushed,
                state,
            };
            action.update(&self.values);
            self.by_name.insert(action.name.clone(), i);
            self.actions.push(action);
        }
    }

    pub(crate) fn set(&mut self, control: Control, value: f32) {
        let slot = control.slot();
        if self.values[slot] == value {
            return;
        }
        self.values[slot] = value;
        for &user in &self.users[slot] {
            self.actions[user].update(&self.values);
        }
    }

    /// Lets go of a control that somebody else wants, as if it had never been touched.
    pub(crate) fn take(&mut self, control: Control) {
        self.set(control, 0.0);
        for &user in &self.users[control.slot()] {
            let state = &mut self.actions[user].state;
            state.pressed &= state.held;
            state.released &= state.held;
        }
    }

    /// The controls that have pressed an action since the last step.
    pub(crate) fn pushed_now(&self, name: &str) -> Vec<Control> {
        let action = self.get(name).filter(|a| a.state.pressed);
        // After a short tap nobody knows which of them it was.
        let is_tap = action.is_some_and(|a| !a.state.held);
        let controls = action.map_or(&[][..], |a| &a.bindings).iter().map(|b| b.0);
        let is_on = |c: &Control| is_tap || self.values[c.slot()] != 0.0;
        controls.filter(is_on).collect()
    }

    /// Whether any binding of an action is this control.
    pub(crate) fn uses(&self, name: &str, control: Control) -> bool {
        let action = self.get(name);
        action.is_some_and(|a| a.bindings.iter().any(|b| b.0.overlaps(control)))
    }

    pub(crate) fn state(&self, name: &str) -> ActionState {
        let Some(&i) = self.by_name.get(name) else {
            self.unknown.get_or_init(|| name.to_string());
            return ActionState::default();
        };
        self.actions[i].state
    }

    pub(crate) fn problem(&self) -> Option<String> {
        let unknown = || {
            let name = self.unknown.get()?;
            Some(format!(
                "the game asks for an unknown input action `{name}`"
            ))
        };
        let known = self.scene_problem.clone();
        known.or(self.override_problem.clone()).or_else(unknown)
    }

    fn find(&mut self, name: &str) -> Result<&mut Action, String> {
        let i = self.by_name.get(name);
        let i = *i.ok_or_else(|| format!("no input action `{name}`"))?;
        Ok(&mut self.actions[i])
    }

    pub(crate) fn activate(&mut self, name: &str, focused: bool) -> Result<(), String> {
        let state = &mut self.find(name)?.state;
        if focused {
            state.pressed = true;
            state.released |= !state.held;
        }
        Ok(())
    }

    pub(crate) fn hold(&mut self, name: &str, value: f32, steps: u32) -> Result<(), String> {
        if !(-1.0..=1.0).contains(&value) {
            return Err(format!("value {value} is not between -1 and 1"));
        }
        self.find(name)?.pushed = (steps > 0).then_some((value, steps));
        let i = self.by_name[name];
        self.actions[i].update(&self.values);
        Ok(())
    }

    pub(crate) fn release_all(&mut self) {
        self.values.fill(0.0);
        for action in &mut self.actions {
            action.pushed = None;
            action.update(&self.values);
            action.state.pressed = false;
        }
    }

    pub(crate) fn end_step(&mut self) {
        for action in &mut self.actions {
            action.state.pressed = false;
            action.state.released = false;
            if let Some((_, steps)) = &mut action.pushed {
                *steps -= 1;
                if *steps == 0 {
                    action.pushed = None;
                    action.update(&self.values);
                }
            }
        }
    }

    pub(crate) fn overrides(&self) -> &Overrides {
        &self.overrides
    }

    pub(crate) fn set_overrides(&mut self, overrides: Overrides) {
        self.overrides = overrides;
        self.compile();
    }

    /// In the order of their names.
    pub(crate) fn sorted(&self) -> Vec<&Action> {
        let mut all: Vec<_> = self.actions.iter().collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Action> {
        self.by_name.get(name).map(|&i| &self.actions[i])
    }
}
