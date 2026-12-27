//! The player's own keys: the panel that changes them and the file that keeps them.

use crate::InputKey;
use crate::actions::{Action, ActionMap, Binding, Control, format_bindings, without};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use v2_assets::replace_file;
use v2_ecs::{JsonValue, parse_json, to_json_pretty};

pub const CONTROLS_FILE: &str = "controls.v2.json";
const VISIBLE_ROWS: usize = 8;

/// Keys that hosts need themselves or that lead through the panel.
const RESERVED: [InputKey; 9] = [
    InputKey::F5,
    InputKey::F6,
    InputKey::F9,
    InputKey::F10,
    InputKey::F11,
    InputKey::F12,
    InputKey::P,
    InputKey::Tab,
    InputKey::Enter,
];

/// Lists of controls that replace those of the scene: action -> positive, negative.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides(BTreeMap<String, [String; 2]>);

impl Overrides {
    pub fn get(&self, action: &str) -> Option<&[String; 2]> {
        self.0.get(action)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn to_json(&self) -> String {
        to_json_pretty(&self.to_value())
    }

    pub(crate) fn to_value(&self) -> JsonValue {
        let actions = self.0.iter().map(|(name, [positive, negative])| {
            let text = |s: &String| JsonValue::String(s.clone());
            let lists = [("positive", text(positive)), ("negative", text(negative))];
            let lists = lists.map(|(k, v)| (k.to_string(), v));
            (name.clone(), JsonValue::Object(lists.into()))
        });
        let actions = JsonValue::Object(actions.collect());
        let root = [("actions".to_string(), actions)];
        JsonValue::Object(root.into())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        Self::from_value(&parse_json(text).map_err(|e| e.to_string())?)
    }

    pub(crate) fn from_value(root: &JsonValue) -> Result<Self, String> {
        let actions = root.get("actions").and_then(JsonValue::as_object);
        let actions = actions.ok_or("no `actions`")?;
        let read = |(name, lists): (&String, &JsonValue)| {
            let list = |key| lists.get(key).and_then(JsonValue::as_str);
            let lists = list("positive").zip(list("negative"));
            let (positive, negative) =
                lists.ok_or_else(|| format!("`{name}` needs `positive` and `negative`"))?;
            Ok((name.clone(), [positive.into(), negative.into()]))
        };
        let actions: Result<_, String> = actions.iter().map(read).collect();
        Ok(Self(actions?))
    }

    /// No file means no changes.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            text => text.map_err(|e| e.to_string()),
        };
        text.and_then(|text| Self::from_json(&text))
            .map_err(|e| format!("cannot read `{}`: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
        folder
            .map_or(Ok(()), std::fs::create_dir_all)
            .map_err(|e| e.to_string())
            .and_then(|()| replace_file(path, self.to_json().as_bytes()))
            .map_err(|e| format!("cannot write `{}`: {e}", path.display()))
    }
}

/// Where the player's keys for a game are kept.
pub fn controls_path(game: &str) -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = || folder("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        folder("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library/Application Support"))
    } else {
        let given = folder("XDG_CONFIG_HOME").map(PathBuf::from);
        given.or_else(|| home().map(|home| home.join(".config")))
    };
    base.map(|base| base.join(folder_name(game)).join(CONTROLS_FILE))
}

/// The name of a game as that of a folder.
pub(crate) fn folder_name(game: &str) -> String {
    let is_safe = |c: char| c.is_alphanumeric() || " -_".contains(c);
    game.replace(|c| !is_safe(c), "_")
}

#[derive(Clone, Debug)]
struct Row {
    action: String,
    /// An axis has a row for each direction.
    side: Option<f32>,
}

impl Row {
    fn label(&self) -> String {
        let sides = match self.action.as_str() {
            "move_x" => ["move left", "move right"],
            "move_z" => ["move forward", "move back"],
            "look_x" => ["look left", "look right"],
            "look_y" => ["look up", "look down"],
            name => {
                let sign = self.side.map_or("", |s| if s < 0.0 { " -" } else { " +" });
                return name.replace('_', " ") + sign;
            }
        };
        sides[(self.side != Some(-1.0)) as usize].into()
    }

    fn shows(&self, binding: &Binding) -> bool {
        let same_side = |side: f32| side * binding.1 > 0.0;
        binding.0.is_axis() || self.side.is_none_or(same_side)
    }
}

#[derive(Clone, Debug)]
pub struct ControlsPanel {
    rows: Vec<Row>,
    selected: usize,
    capturing: bool,
    notice: String,
    /// The keys before the last change.
    before: Option<Overrides>,
}

impl ControlsPanel {
    /// `None` if there is nothing to change.
    pub(crate) fn open(map: &ActionMap) -> Option<Self> {
        let mut rows = Vec::new();
        for action in map.sorted() {
            let is_known = ["move_x", "move_z", "look_x", "look_y"].contains(&&*action.name);
            let all = action.bindings.iter().chain(&action.authored);
            let mut signed = all.filter(|b| b.1 < 0.0 || b.0.is_axis());
            let sides = match is_known || signed.next().is_some() {
                true => vec![Some(-1.0), Some(1.0)],
                false => vec![None],
            };
            let action = &action.name;
            rows.extend(sides.into_iter().map(|side| Row {
                action: action.clone(),
                side,
            }));
        }
        (!rows.is_empty()).then_some(Self {
            rows,
            selected: 0,
            capturing: false,
            notice: String::new(),
            before: None,
        })
    }

    /// Returns false when the panel closes.
    pub(crate) fn press(&mut self, key: InputKey, map: &mut ActionMap) -> bool {
        match key {
            InputKey::Escape if self.capturing => {
                self.capturing = false;
                self.notice = "Capture cancelled".into();
            }
            InputKey::Escape | InputKey::F2 => return false,
            _ if self.capturing && RESERVED.contains(&key) => {
                self.notice = "Reserved key. Choose another".into();
            }
            _ if self.capturing => self.capture(Control::Key(key), 1.0, map),
            InputKey::Up => self.selected = self.selected.saturating_sub(1),
            InputKey::Down => self.selected = (self.selected + 1).min(self.rows.len() - 1),
            InputKey::Enter => {
                self.capturing = true;
                self.notice.clear();
            }
            InputKey::Backspace => self.reset(map),
            InputKey::Delete => {
                if let Some(before) = self.before.take() {
                    map.set_overrides(before);
                    self.notice = "Last change undone".into();
                }
            }
            _ => {}
        }
        true
    }

    /// Gives a control to the selected row and takes it from every other action. `sign` is the
    /// direction in which it was pushed.
    pub(crate) fn capture(&mut self, control: Control, sign: f32, map: &mut ActionMap) {
        if !self.capturing {
            return;
        }
        let row = &self.rows[self.selected];
        let mut own = without(&own_bindings(map, &row.action), control);
        own.push((control, row.side.unwrap_or(1.0) * sign));
        self.notice = format!("{} > {}", row.label(), control.name());
        self.capturing = false;
        self.change(map, own, |action| without(&action.bindings, control));
    }

    /// Gives the selected action the keys of the scene back.
    fn reset(&mut self, map: &mut ActionMap) {
        let row = &self.rows[self.selected];
        let Some(action) = map.get(&row.action) else {
            return;
        };
        let own = action.authored.clone();
        self.notice = format!("{}: original keys", row.label());
        // An action that has one of these keys from the player loses it, one from the scene not.
        self.change(map, own.clone(), |action| {
            let is_theirs = |b: &&Binding| {
                let is_authored = action.authored.iter().any(|a| a.0 == b.0);
                is_authored || !own.iter().any(|o| o.0.overlaps(b.0))
            };
            action.bindings.iter().filter(is_theirs).copied().collect()
        });
    }

    /// `own` for the selected action, and for each of the others what `rest` leaves it.
    fn change(
        &mut self,
        map: &mut ActionMap,
        own: Vec<Binding>,
        rest: impl Fn(&Action) -> Vec<Binding>,
    ) {
        let mut overrides = map.overrides().clone();
        let name = &self.rows[self.selected].action;
        for action in map.sorted() {
            let bindings = match action.name == *name {
                true => own.clone(),
                false => rest(action),
            };
            if bindings == action.authored {
                overrides.0.remove(&action.name);
            } else if bindings != action.bindings {
                let lists = format_bindings(&bindings);
                overrides.0.insert(action.name.clone(), lists);
            }
        }
        self.before = Some(map.overrides().clone());
        map.set_overrides(overrides);
    }

    pub(crate) fn lines(&self, map: &ActionMap) -> Vec<String> {
        let mut lines = vec!["CONTROLS   F2 or Esc: close".to_string()];
        let last_top = self.rows.len().saturating_sub(VISIBLE_ROWS);
        let top = self.selected.saturating_sub(VISIBLE_ROWS / 2).min(last_top);
        for (i, row) in self.rows.iter().enumerate().skip(top).take(VISIBLE_ROWS) {
            let bindings = own_bindings(map, &row.action);
            let shown = bindings.iter().filter(|b| row.shows(b));
            let names: Vec<_> = shown.map(|b| b.0.name()).collect();
            let mark = if i == self.selected { ">" } else { " " };
            lines.push(format!("{mark} {}: {}", row.label(), names.join("  ")));
        }
        lines.push(if self.capturing {
            let label = self.rows[self.selected].label();
            format!("Press a key, a mouse button or a pad control for {label}...")
        } else {
            "Enter: add a key   Backspace: original keys   Delete: undo".into()
        });
        lines.push(self.notice.clone());
        lines
    }
}

fn own_bindings(map: &ActionMap, action: &str) -> Vec<Binding> {
    let action = map.get(action);
    action.map(|a| a.bindings.clone()).unwrap_or_default()
}
