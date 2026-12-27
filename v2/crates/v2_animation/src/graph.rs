//! State machines read from `*.graph.json`: which clip plays next, and how it is faded to.

use std::collections::{BTreeMap, HashSet};
use v2_ecs::{JsonValue, parse_json};

pub const MAX_GRAPH_BYTES: usize = 256 * 1024;
const MAX_STATES: usize = 64;
const MAX_TRANSITIONS: usize = 256;
const MAX_NAME: usize = 128;
pub(crate) const MAX_FADE: f32 = 60.0;

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub name: String,
    pub clip: String,
    /// Holds the last pose instead of going round.
    pub once: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    Always,
    FloatGt(String, f32),
    FloatLt(String, f32),
    Bool(String, bool),
    IntEq(String, i32),
    /// A `Bool` that the transition turns off when it is taken.
    Trigger(String),
    PhaseAtLeast(f32),
    All(Vec<Condition>),
    Any(Vec<Condition>),
}

/// Phase at which the next clip begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sync {
    Restart,
    Preserve,
    At(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    /// Any state when there is none.
    pub from: Option<usize>,
    pub to: usize,
    pub condition: Condition,
    /// Seconds.
    pub duration: f32,
    pub smooth: bool,
    pub sync: Sync,
    /// Whether it may cut a fade short.
    pub interruptible: bool,
    pub priority: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueType {
    Float,
    /// A trigger as well.
    Bool,
    Int,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    pub states: Vec<State>,
    pub transitions: Vec<Transition>,
    pub entry: usize,
    /// Everything that the conditions ask for.
    pub values: BTreeMap<String, ValueType>,
}

/// The fields of an object, each of which has to be known.
struct Fields<'a>(&'a BTreeMap<String, JsonValue>);

impl<'a> Fields<'a> {
    fn new(from: &'a JsonValue, known: &[&str]) -> Result<Self, String> {
        let fields = from.as_object().ok_or("an object is expected")?;
        match fields.keys().find(|key| !known.contains(&&key[..])) {
            Some(key) => Err(format!("unknown field `{key}`")),
            None => Ok(Self(fields)),
        }
    }

    fn read<T>(
        &self,
        key: &str,
        missing: Option<T>,
        read: impl Fn(&'a JsonValue) -> Option<T>,
    ) -> Result<T, String> {
        match self.0.get(key).filter(|v| **v != JsonValue::Null) {
            Some(value) => read(value).ok_or_else(|| format!("`{key}` is of no use")),
            None => missing.ok_or_else(|| format!("`{key}` is missing")),
        }
    }

    fn name(&self, key: &str) -> Result<String, String> {
        let name = self.read(key, None, JsonValue::as_str)?;
        let is_good = !name.trim().is_empty() && name.len() <= MAX_NAME;
        if !is_good || name.chars().any(char::is_control) {
            return Err(format!("`{key}` needs 1 to {MAX_NAME} visible characters"));
        }
        Ok(name.to_string())
    }

    fn number(&self, key: &str, missing: Option<f32>) -> Result<f32, String> {
        let number = |v: &JsonValue| Some(v.as_f64()? as f32).filter(|v| v.is_finite());
        self.read(key, missing, number)
    }

    fn within(&self, key: &str, missing: Option<f32>, most: f32) -> Result<f32, String> {
        let value = self.number(key, missing)?;
        if !(0.0..=most).contains(&value) {
            return Err(format!("`{key}` has to be from 0 to {most}"));
        }
        Ok(value)
    }

    fn list(&self, key: &str, most: usize) -> Result<&'a [JsonValue], String> {
        let list = self.read(key, None, JsonValue::as_array)?;
        if list.len() > most {
            return Err(format!("more than {most} {key}"));
        }
        Ok(list)
    }

    fn whole(&self, key: &str, missing: Option<i32>) -> Result<i32, String> {
        let whole = |v: &JsonValue| {
            let v = v.as_f64()?;
            (v as i32 as f64 == v).then_some(v as i32)
        };
        self.read(key, missing, whole)
    }
}

fn condition(from: &JsonValue) -> Result<Condition, String> {
    let all = ["type", "param", "value", "phase", "conditions"];
    let kind = Fields::new(from, &all)?.read("type", None, JsonValue::as_str)?;
    let fields = |known: &[&str]| Fields::new(from, &[&["type"], known].concat());
    let several = || -> Result<Vec<Condition>, String> {
        let list = fields(&["conditions"])?.list("conditions", usize::MAX)?;
        if list.is_empty() {
            return Err(format!("`{kind}` has no conditions"));
        }
        list.iter().map(condition).collect()
    };
    let named = || {
        let fields = fields(&["param", "value"])?;
        Ok::<_, String>((fields.name("param")?, fields))
    };
    Ok(match kind {
        "always" => fields(&[]).map(|_| Condition::Always)?,
        "float_gt" => {
            named().and_then(|(n, f)| Ok(Condition::FloatGt(n, f.number("value", None)?)))?
        }
        "float_lt" => {
            named().and_then(|(n, f)| Ok(Condition::FloatLt(n, f.number("value", None)?)))?
        }
        "bool" => {
            let (name, fields) = named()?;
            Condition::Bool(name, fields.read("value", None, JsonValue::as_bool)?)
        }
        "int_eq" => named().and_then(|(n, f)| Ok(Condition::IntEq(n, f.whole("value", None)?)))?,
        "trigger" => Condition::Trigger(fields(&["param"])?.name("param")?),
        "phase_at_least" => {
            Condition::PhaseAtLeast(fields(&["phase"])?.within("phase", None, 1.0)?)
        }
        "all" => Condition::All(several()?),
        "any" => Condition::Any(several()?),
        other => return Err(format!("unknown condition `{other}`")),
    })
}

/// Tools draw a state there. The game has no use for it.
fn place_of_state(from: &JsonValue) -> Option<()> {
    let [x, y] = from.as_array()? else {
        return None;
    };
    let is_good = |v: &JsonValue| v.as_f64().is_some_and(|v| v.abs() <= 1e6);
    (is_good(x) && is_good(y)).then_some(())
}

fn sync(from: &JsonValue) -> Option<Sync> {
    let fields = |known: &[&str]| Fields::new(from, known).ok();
    Some(match from.get("mode")?.as_str()? {
        "restart" => fields(&["mode"]).map(|_| Sync::Restart)?,
        "preserve" => fields(&["mode"]).map(|_| Sync::Preserve)?,
        "at" => Sync::At(
            fields(&["mode", "phase"])?
                .within("phase", None, 1.0)
                .ok()?,
        ),
        _ => return None,
    })
}

impl Condition {
    fn values(&self, out: &mut BTreeMap<String, ValueType>) -> Result<(), String> {
        let (name, kind) = match self {
            Self::Always | Self::PhaseAtLeast(_) => return Ok(()),
            Self::FloatGt(name, _) | Self::FloatLt(name, _) => (name, ValueType::Float),
            Self::Bool(name, _) | Self::Trigger(name) => (name, ValueType::Bool),
            Self::IntEq(name, _) => (name, ValueType::Int),
            Self::All(list) | Self::Any(list) => {
                return list.iter().try_for_each(|c| c.values(out));
            }
        };
        match out.insert(name.clone(), kind) {
            Some(known) if known != kind => Err(format!("`{name}` has two types")),
            _ => Ok(()),
        }
    }

    fn holds(&self, value: &dyn Fn(&str) -> f32, phase: f32) -> bool {
        match self {
            Self::Always => true,
            Self::FloatGt(name, than) => value(name) > *than,
            Self::FloatLt(name, than) => value(name) < *than,
            Self::Bool(name, wanted) => (value(name) != 0.0) == *wanted,
            Self::IntEq(name, wanted) => value(name) == *wanted as f32,
            Self::Trigger(name) => value(name) != 0.0,
            Self::PhaseAtLeast(at) => phase >= *at,
            Self::All(list) => list.iter().all(|c| c.holds(value, phase)),
            Self::Any(list) => list.iter().any(|c| c.holds(value, phase)),
        }
    }

    /// Triggers in it, all of which are used up when it lets through.
    pub fn triggers<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Self::Trigger(name) => out.push(name),
            Self::All(list) | Self::Any(list) => list.iter().for_each(|c| c.triggers(out)),
            _ => {}
        }
    }
}

impl Graph {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_GRAPH_BYTES {
            return Err(format!("a graph has at most {MAX_GRAPH_BYTES} bytes"));
        }
        let root = parse_json(text).map_err(|e| e.to_string())?;
        let fields = Fields::new(&root, &["states", "transitions", "entry"])?;
        let mut names = HashSet::new();
        let mut states = Vec::new();
        for (i, from) in fields.list("states", MAX_STATES)?.iter().enumerate() {
            let state = || {
                let fields = Fields::new(from, &["name", "clip", "once", "position"])?;
                fields.read("position", Some(()), place_of_state)?;
                Ok::<_, String>(State {
                    name: fields.name("name")?,
                    clip: fields.name("clip")?,
                    once: fields.read("once", Some(false), JsonValue::as_bool)?,
                })
            };
            let state = state().map_err(|e| format!("state {i}: {e}"))?;
            if !names.insert(state.name.clone()) {
                return Err(format!("two states are called `{}`", state.name));
            }
            states.push(state);
        }
        let place = |fields: &Fields, key: &str| {
            let place = fields.whole(key, Some(-1))?;
            let known = (0..states.len() as i32).contains(&place);
            Ok::<_, String>((fields.0.contains_key(key), place as usize, known))
        };
        let (_, entry, true) = place(&fields, "entry")? else {
            return Err("`entry` is no state".into());
        };
        let mut values = BTreeMap::new();
        let mut transitions = Vec::new();
        let ways = match fields.0.contains_key("transitions") {
            true => fields.list("transitions", MAX_TRANSITIONS)?,
            false => &[],
        };
        for (i, from) in ways.iter().enumerate() {
            let mut transition = || {
                let known = [
                    "from",
                    "to",
                    "condition",
                    "duration",
                    "curve",
                    "sync",
                    "interruptible",
                    "priority",
                ];
                let fields = Fields::new(from, &known)?;
                let start = match fields.0.get("from") {
                    None | Some(JsonValue::Null) => None,
                    _ => match place(&fields, "from")? {
                        (_, state, true) => Some(state),
                        _ => return Err("`from` is no state".to_string()),
                    },
                };
                let (_, to, true) = place(&fields, "to")? else {
                    return Err("`to` is no state".into());
                };
                let curve = |v: &JsonValue| match v.as_str()? {
                    "linear" => Some(false),
                    "smooth_step" => Some(true),
                    _ => None,
                };
                let condition = condition(fields.read("condition", None, Some)?)?;
                condition.values(&mut values)?;
                if start == Some(to) && condition == Condition::Always {
                    return Err("a state cannot always follow itself".into());
                }
                Ok(Transition {
                    from: start,
                    to,
                    condition,
                    duration: fields.within("duration", Some(0.0), MAX_FADE)?,
                    smooth: fields.read("curve", Some(false), curve)?,
                    sync: fields.read("sync", Some(Sync::Restart), sync)?,
                    interruptible: fields.read("interruptible", Some(false), JsonValue::as_bool)?,
                    priority: fields.whole("priority", Some(0))?,
                })
            };
            transitions.push(transition().map_err(|e| format!("transition {i}: {e}"))?);
        }
        Ok(Self {
            states,
            transitions,
            entry,
            values,
        })
    }

    pub fn state(&self, name: &str) -> Option<usize> {
        self.states.iter().position(|s| s.name == name)
    }

    /// What is wrong with a value for one of the conditions.
    pub fn check_value(&self, name: &str, value: f32) -> Result<(), String> {
        let is_good = match self.values.get(name) {
            None => return Err(format!("the graph has no value `{name}`")),
            Some(ValueType::Float) => value.is_finite(),
            Some(ValueType::Bool) => value == 0.0 || value == 1.0,
            Some(ValueType::Int) => value as i32 as f32 == value,
        };
        let kind = || format!("`{name}` cannot be {value}: {:?}", self.values[name]);
        is_good.then_some(()).ok_or_else(kind)
    }

    /// The transition to take now, if any: the one with the greatest priority, the last of equal
    /// ones.
    pub fn choose(
        &self,
        state: usize,
        phase: f32,
        is_fading: bool,
        value: &dyn Fn(&str) -> f32,
    ) -> Option<&Transition> {
        let ways = self.transitions.iter().filter(|t| {
            t.from.is_none_or(|from| from == state)
                && t.to != state
                && (t.interruptible || !is_fading)
                && t.condition.holds(value, phase)
        });
        ways.max_by_key(|t| t.priority)
    }
}
