//! Tapes: what a player did at which tick, to do it again and to look at what comes of it.

use crate::SceneDocument;
use crate::actions::Control;
use crate::{EngineContext, EngineRuntime, GamePlugin, InputKey, InputState, MouseBtn, Overrides};
use std::collections::BTreeMap;
use v2_assets::crc32;
use v2_ecs::{Inactive, JsonValue, Name, TransformComponent, parse_unique_json, to_json_string};
use v2_math::{DVec3, Quat, Vec2};

const VERSION: f64 = 1.0;
/// Enough for a full tape.
const MAX_BYTES: usize = 16 << 20;
/// Ten minutes.
const MAX_TICKS: u32 = 36_000;
const MAX_EVENTS: usize = 65_536;
const MAX_EVENTS_PER_TICK: usize = 128;
const MAX_VIEW: f32 = 8192.0;
const MAX_SAMPLES: usize = 64;
const MAX_WATCHED: usize = 32;
/// Farther away no pointer is, and no wheel turns so much.
const FAR: f64 = 1e6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TapeEvent {
    /// A key or a mouse button goes down.
    Press(Control),
    Release(Control),
    /// A mouse button goes down and up again.
    Click(MouseBtn),
    /// The pointer is here now. The motion since the last step is given if it is not the way there.
    Mouse(Vec2, Option<Vec2>),
    Scroll(f32),
    /// The window comes to the front or goes to the back.
    Focus(bool),
}

/// The input of a run from its start. `events` are ordered by the tick before whose step they come.
#[derive(Clone, Debug, PartialEq)]
pub struct Tape {
    pub viewport: Vec2,
    pub ticks: u32,
    pub events: Vec<(u32, TapeEvent)>,
    /// Numbers of steps after which to look, besides the end.
    pub samples: Vec<u32>,
    /// Names of objects to look at.
    pub watch: Vec<String>,
    /// CRC-32 of the scene in which it was recorded.
    pub start: Option<u32>,
    /// Language of the system there.
    pub language: Option<String>,
    /// The player's own keys.
    pub controls: Overrides,
}

/// The state of the game after some steps of a tape.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub step: u32,
    pub tick: u64,
    pub scene: String,
    /// CRC-32 of the scene as it would be written to a file.
    pub crc: u32,
    /// Objects that are not switched off.
    pub active: usize,
    /// `None` for those that do not exist.
    pub watched: Vec<(String, Option<Watched>)>,
}

/// Pose of an object and whether it is switched on. Not every object has a pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watched {
    pub pose: Option<(DVec3, Quat)>,
    pub active: bool,
}

fn number(value: f64) -> JsonValue {
    JsonValue::Number(value)
}

fn numbers(values: &[f64]) -> JsonValue {
    JsonValue::Array(values.iter().copied().map(number).collect())
}

fn text(value: &str) -> JsonValue {
    JsonValue::String(value.into())
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let fields = fields.map(|(key, value)| (key.to_string(), value));
    JsonValue::Object(BTreeMap::from(fields))
}

/// A whole number up to `most`.
fn whole(value: &JsonValue, most: u32) -> Result<u32, String> {
    let number = value.as_f64().filter(|v| v.fract() == 0.0 && *v >= 0.0);
    let number = number.filter(|v| *v <= f64::from(most));
    number
        .map(|v| v as u32)
        .ok_or_else(|| format!("expected a whole number up to {most}"))
}

fn steps(value: &JsonValue) -> Result<Vec<u32>, String> {
    let items = value.as_array().ok_or("expected a list")?;
    items.iter().map(|v| whole(v, MAX_TICKS)).collect()
}

fn pair(value: &JsonValue) -> Result<Vec2, String> {
    let items = value.as_array().unwrap_or_default();
    let items: Option<Vec<f64>> = items.iter().map(JsonValue::as_f64).collect();
    match items.as_deref() {
        Some(&[x, y]) if x.abs() <= FAR && y.abs() <= FAR => Ok(Vec2::new(x as f32, y as f32)),
        _ => Err("expected two numbers".into()),
    }
}

fn texts(value: &JsonValue, most: usize) -> Result<Vec<String>, String> {
    let items = value.as_array().filter(|a| a.len() <= most);
    let texts = items.and_then(|a| a.iter().map(|v| v.as_str().map(String::from)).collect());
    texts.ok_or_else(|| format!("expected at most {most} texts"))
}

/// Something that goes down and stays there until it is let go.
fn held(value: &JsonValue) -> Result<Control, String> {
    let name = value.as_str().ok_or("expected the name of a key")?;
    let control = Control::parse(name).ok_or_else(|| format!("no key `{name}`"))?;
    match control {
        Control::Pad(..) => Err("a tape has only keys and mouse buttons".into()),
        Control::Key(InputKey::F2) => Err("F2 changes the keys and is not for a tape".into()),
        _ if control.is_both() => Err(format!("say which `{name}` it is, left or right")),
        _ => Ok(control),
    }
}

impl TapeEvent {
    pub(crate) fn held(control: Control, pressed: bool) -> Self {
        let kind = if pressed { Self::Press } else { Self::Release };
        kind(control)
    }

    /// Follows the pointer. Nobody can click outside the window.
    fn is_inside(&self, pointer: &mut Vec2, view: Vec2) -> bool {
        match self {
            Self::Mouse(at, _) => *pointer = *at,
            Self::Click(_) | Self::Press(Control::Mouse(_)) => {
                let Vec2 { x, y } = *pointer;
                return x >= 0.0 && y >= 0.0 && x <= view.x && y <= view.y;
            }
            _ => {}
        }
        true
    }

    fn from_json(key: &str, value: &JsonValue) -> Result<Self, String> {
        Ok(match key {
            "press" => Self::Press(held(value)?),
            "release" => Self::Release(held(value)?),
            "button" => {
                let name = format!("Mouse {}", value.as_str().unwrap_or_default());
                let Some(Control::Mouse(button)) = Control::parse(&name) else {
                    return Err("expected Left, Right or Middle".into());
                };
                Self::Click(button)
            }
            "mouse" => Self::Mouse(pair(value)?, None),
            "scroll" => {
                let amount = value.as_f64().filter(|v| v.abs() <= FAR);
                Self::Scroll(amount.ok_or("expected a number")? as f32)
            }
            "focus" => Self::Focus(value.as_bool().ok_or("expected true or false")?),
            _ => return Err("unknown field".into()),
        })
    }

    fn to_json(self, tick: u32) -> JsonValue {
        let vec = |v: Vec2| numbers(&[v.x.into(), v.y.into()]);
        let (key, value) = match self {
            Self::Press(control) => ("press", text(&control.name())),
            Self::Release(control) => ("release", text(&control.name())),
            Self::Click(button) => {
                let name = Control::Mouse(button).name();
                ("button", text(name.trim_start_matches("Mouse ")))
            }
            Self::Mouse(at, _) => ("mouse", vec(at)),
            Self::Scroll(amount) => ("scroll", number(amount.into())),
            Self::Focus(on) => ("focus", JsonValue::Bool(on)),
        };
        let mut event = BTreeMap::from([("tick".to_string(), number(tick.into()))]);
        event.insert(key.into(), value);
        if let Self::Mouse(_, Some(motion)) = self {
            event.insert("motion".into(), vec(motion));
        }
        JsonValue::Object(event)
    }

    /// Goes the same way as what comes from a window.
    fn apply(self, input: &mut InputState) {
        let mut set = |control, pressed| match control {
            Control::Key(key) => input.on_key(key, pressed),
            Control::Mouse(button) => input.on_button(button, pressed),
            Control::Pad(..) => {}
        };
        match self {
            Self::Press(control) => set(control, true),
            Self::Release(control) => set(control, false),
            Self::Click(button) => {
                set(Control::Mouse(button), true);
                set(Control::Mouse(button), false);
            }
            Self::Mouse(at, motion) => {
                input.on_pointer(at);
                input.mouse_delta = motion.unwrap_or(input.mouse_delta);
            }
            Self::Scroll(amount) => input.on_scroll(amount),
            Self::Focus(on) => input.set_focused(on),
        }
    }
}

impl Tape {
    pub fn new(viewport: Vec2, ticks: u32) -> Self {
        Self {
            viewport,
            ticks,
            events: Vec::new(),
            samples: Vec::new(),
            watch: Vec::new(),
            start: None,
            language: None,
            controls: Overrides::default(),
        }
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        if json.len() > MAX_BYTES {
            return Err("the tape is larger than 16 MiB".into());
        }
        let root = parse_unique_json(json).map_err(|e| e.to_string())?;
        Self::from_value(&root)
    }

    pub fn from_value(root: &JsonValue) -> Result<Self, String> {
        let fields = root.as_object().ok_or("a tape is an object")?;
        let need = |key: &str| fields.get(key).ok_or_else(|| format!("no `{key}`"));
        if need("version")?.as_f64() != Some(VERSION) {
            return Err(format!("the version of a tape is {VERSION}"));
        }
        let viewport = pair(need("viewport")?).map_err(|e| format!("`viewport`: {e}"))?;
        let mut tape = Self::new(viewport, 0);
        for (key, value) in fields {
            let read = match key.as_str() {
                "version" | "viewport" => Ok(()),
                "ticks" => whole(value, MAX_TICKS).map(|v| tape.ticks = v),
                "events" => tape.read_events(value),
                "samples" => steps(value).map(|v| tape.samples = v),
                "watch" => texts(value, MAX_WATCHED).map(|v| tape.watch = v),
                "start" => whole(value, u32::MAX).map(|v| tape.start = Some(v)),
                "language" => {
                    let language = value.as_str().ok_or_else(|| "expected a text".to_string());
                    language.map(|v| tape.language = Some(v.into()))
                }
                "controls" => Overrides::from_value(value).map(|v| tape.controls = v),
                _ => Err("unknown field".into()),
            };
            read.map_err(|e| format!("`{key}`: {e}"))?;
        }
        tape.check()?;
        Ok(tape)
    }

    fn read_events(&mut self, value: &JsonValue) -> Result<(), String> {
        for (i, event) in value
            .as_array()
            .ok_or("expected a list")?
            .iter()
            .enumerate()
        {
            let read = || {
                let fields = event.as_object().ok_or("expected an object")?;
                let tick = whole(fields.get("tick").ok_or("no `tick`")?, MAX_TICKS)?;
                let motion = fields.get("motion").map(pair).transpose()?;
                let is_other =
                    |(key, _): &(&String, _)| !["tick", "motion"].contains(&key.as_str());
                let mut others = fields.iter().filter(is_other);
                let (Some((key, value)), None) = (others.next(), others.next()) else {
                    return Err("an event is one thing at one tick".to_string());
                };
                let event = TapeEvent::from_json(key, value);
                match event.map_err(|e| format!("`{key}`: {e}"))? {
                    TapeEvent::Mouse(at, _) => Ok((tick, TapeEvent::Mouse(at, motion))),
                    _ if motion.is_some() => Err("only `mouse` has a `motion`".into()),
                    event => Ok((tick, event)),
                }
            };
            let event = read().map_err(|e| format!("event {i}: {e}"))?;
            self.events.push(event);
        }
        Ok(())
    }

    fn check_viewport(&self) -> Result<(), String> {
        let is_side = |v: f32| (1.0..=MAX_VIEW).contains(&v);
        let is_sound = is_side(self.viewport.x) && is_side(self.viewport.y);
        let problem = || format!("a viewport has sides of 1 to {MAX_VIEW}");
        is_sound.then_some(()).ok_or_else(problem)
    }

    /// Other steps to look at than those of the file.
    pub fn set_samples(&mut self, value: &JsonValue) -> Result<(), String> {
        self.samples = steps(value).map_err(|e| format!("`samples`: {e}"))?;
        Ok(())
    }

    /// Whether it can be played.
    pub fn check(&self) -> Result<(), String> {
        self.check_viewport()?;
        if !(1..=MAX_TICKS).contains(&self.ticks) {
            return Err(format!("a tape has 1 to {MAX_TICKS} ticks"));
        }
        if self.events.len() > MAX_EVENTS {
            return Err(format!("a tape has at most {MAX_EVENTS} events"));
        }
        let is_step = |s: &u32| (1..=self.ticks).contains(s);
        if self.samples.len() > MAX_SAMPLES || !self.samples.iter().all(is_step) {
            return Err(format!(
                "at most {MAX_SAMPLES} samples, each within the tape"
            ));
        }
        if self.watch.len() > MAX_WATCHED {
            return Err(format!("at most {MAX_WATCHED} objects can be watched"));
        }
        if !self.events.is_sorted_by_key(|e| e.0) {
            return Err("the events are not in order".into());
        }
        if self.events.last().is_some_and(|e| e.0 >= self.ticks) {
            return Err("an event comes after the end".into());
        }
        let mut ticks = self.events.chunk_by(|a, b| a.0 == b.0);
        if let Some(full) = ticks.find(|t| t.len() > MAX_EVENTS_PER_TICK) {
            let tick = full[0].0;
            return Err(format!(
                "tick {tick} has more than {MAX_EVENTS_PER_TICK} events"
            ));
        }
        let mut pointer = Vec2::ZERO;
        for (tick, event) in &self.events {
            if !event.is_inside(&mut pointer, self.viewport) {
                return Err(format!("the click at tick {tick} is outside the viewport"));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        let events = self.events.iter().map(|(tick, event)| event.to_json(*tick));
        let samples: Vec<f64> = self.samples.iter().map(|s| f64::from(*s)).collect();
        let watch = self.watch.iter().map(|name| text(name));
        let JsonValue::Object(mut root) = object([
            ("version", number(VERSION)),
            (
                "viewport",
                numbers(&[self.viewport.x.into(), self.viewport.y.into()]),
            ),
            ("ticks", number(self.ticks.into())),
            ("events", JsonValue::Array(events.collect())),
            ("samples", numbers(&samples)),
            ("watch", JsonValue::Array(watch.collect())),
        ]) else {
            return String::new();
        };
        let start = self.start.map(|crc| ("start", number(crc.into())));
        let language = self.language.as_ref().map(|l| ("language", text(l)));
        let has_own = !self.controls.is_empty();
        let controls = has_own.then(|| ("controls", self.controls.to_value()));
        for (key, value) in [start, language, controls].into_iter().flatten() {
            root.insert(key.into(), value);
        }
        to_json_string(&JsonValue::Object(root))
    }
}

impl Observation {
    pub fn to_value(&self) -> JsonValue {
        let watched = self.watched.iter().map(|(name, seen)| {
            let seen = seen.map_or(JsonValue::Null, |w| {
                let at = w.pose.map(|(p, q)| {
                    let turn = [q.x, q.y, q.z, q.w].map(f64::from);
                    [numbers(&p.to_array()), numbers(&turn)]
                });
                let [position, rotation] = at.unwrap_or([JsonValue::Null, JsonValue::Null]);
                object([
                    ("position", position),
                    ("rotation", rotation),
                    ("active", JsonValue::Bool(w.active)),
                ])
            });
            (name.clone(), seen)
        });
        object([
            ("step", number(self.step.into())),
            ("tick", number(self.tick as f64)),
            ("scene", text(&self.scene)),
            ("crc", number(self.crc.into())),
            ("active", number(self.active as f64)),
            ("watched", JsonValue::Object(watched.collect())),
        ])
    }

    /// What `--report` writes and `game.replay` returns.
    pub fn report(all: &[Self]) -> JsonValue {
        let all = all.iter().map(Self::to_value).collect();
        object([("observations", JsonValue::Array(all))])
    }
}

impl EngineRuntime {
    /// CRC-32 of the running scene in a form that is the same for the same objects and blocks.
    pub fn scene_crc(&self, ctx: &EngineContext) -> Result<u32, String> {
        let scene = SceneDocument::capture(&self.world, &self.voxels, &ctx.types);
        Ok(crc32(scene.to_json()?.as_bytes()))
    }

    fn observe(
        &self,
        ctx: &EngineContext,
        step: u32,
        watch: &[String],
    ) -> Result<Observation, String> {
        let world = &self.world;
        let entities = world.entities();
        let is_on = |e: &v2_ecs::Entity| !world.has::<Inactive>(*e);
        let find = |name: &String| {
            let is_it =
                |e: &v2_ecs::Entity| world.get::<Name>(*e).is_some_and(|n| n.value == *name);
            let entity = entities.iter().copied().find(is_it)?;
            let tr = world.get::<TransformComponent>(entity);
            Some(Watched {
                pose: tr.map(|t| (t.position, t.rotation)),
                active: is_on(&entity),
            })
        };
        Ok(Observation {
            step,
            tick: self.clock.ticks,
            scene: self.scene.clone(),
            crc: self.scene_crc(ctx)?,
            active: entities.iter().filter(|e| is_on(e)).count(),
            watched: watch.iter().map(|n| (n.clone(), find(n))).collect(),
        })
    }

    /// Plays a tape from here on, one step of the clock for each of its ticks. The player's own
    /// keys are those of the tape meanwhile.
    pub fn replay(
        &mut self,
        ctx: &mut EngineContext,
        plugin: &mut dyn GamePlugin,
        tape: &Tape,
    ) -> Result<Vec<Observation>, String> {
        tape.check()?;
        if let Some(start) = tape.start
            && start != self.scene_crc(ctx)?
        {
            return Err("the tape was recorded on another state".into());
        }
        let own = self.input.overrides().clone();
        self.input.set_overrides(tape.controls.clone());
        self.input.viewport_size = tape.viewport;
        let seen = self.play(ctx, plugin, tape);
        self.input.set_overrides(own);
        seen
    }

    fn play(
        &mut self,
        ctx: &mut EngineContext,
        plugin: &mut dyn GamePlugin,
        tape: &Tape,
    ) -> Result<Vec<Observation>, String> {
        let mut seen = Vec::new();
        let mut events = tape.events.iter().peekable();
        for tick in 0..tape.ticks {
            while let Some((_, event)) = events.next_if(|e| e.0 == tick) {
                event.apply(&mut self.input);
            }
            let before = self.clock.ticks;
            // How fast terrain is loaded is not on the tape.
            self.finish_streaming(ctx);
            self.step(ctx, plugin, self.clock.fixed_dt);
            self.input.end_step();
            let step = tick + 1;
            if self.clock.ticks != before + 1 {
                let now = self.clock.ticks;
                return Err(format!("step {step} went from tick {before} to {now}"));
            }
            if step == tape.ticks || tape.samples.contains(&step) {
                seen.push(self.observe(ctx, step, &tape.watch)?);
            }
        }
        Ok(seen)
    }
}

/// Makes a tape of what reaches the game, see `EngineRuntime::record`.
#[derive(Clone, Debug)]
pub struct Recorder {
    tape: Tape,
    pointer: Vec2,
    stopped: Option<String>,
}

impl EngineRuntime {
    /// Writes down what the player does from now on. The tape can be played from this state only.
    pub fn record(&mut self, ctx: &EngineContext) -> Result<(), String> {
        let mut tape = Tape::new(self.input.viewport_size, 0);
        tape.check_viewport()?;
        tape.start = Some(self.scene_crc(ctx)?);
        tape.language.clone_from(&ctx.language);
        tape.controls = self.input.overrides().clone();
        self.recorder = Some(Recorder {
            tape,
            pointer: Vec2::ZERO,
            stopped: None,
        });
        self.input.start_log();
        Ok(())
    }
}

impl Recorder {
    /// Why it does not go on, if it has stopped.
    pub fn problem(&self) -> Option<&str> {
        self.stopped.as_deref()
    }

    /// Keeps the tape as it is, because what happens now is not on it.
    pub fn stop(&mut self, why: &str) {
        self.stopped.get_or_insert_with(|| why.into());
    }

    /// The tape up to now.
    pub fn finish(self) -> Tape {
        self.tape
    }

    /// Writes down what has happened since the last step.
    pub(crate) fn note(&mut self, input: &mut InputState) {
        let events = input.log.as_mut().map(std::mem::take).unwrap_or_default();
        if self.stopped.is_some() {
            input.log = None;
            return;
        }
        let count = self.tape.events.len() + events.len();
        let is_full = events.len() > MAX_EVENTS_PER_TICK || count > MAX_EVENTS;
        if is_full || self.tape.ticks == MAX_TICKS {
            return self.stop("the tape is full");
        }
        if input.viewport_size != self.tape.viewport {
            return self.stop("the window has another size");
        }
        if input.has_panel() || *input.overrides() != self.tape.controls {
            return self.stop("the keys were changed");
        }
        if input.has_more_than_keys() {
            return self.stop("a tape has only keys and the mouse");
        }
        for event in &events {
            if !event.is_inside(&mut self.pointer, self.tape.viewport) {
                return self.stop("a click missed the window");
            }
        }
        let tick = self.tape.ticks;
        self.tape
            .events
            .extend(events.into_iter().map(|e| (tick, e)));
        self.tape.ticks += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game;

    impl GamePlugin for Game {
        fn name(&self) -> &'static str {
            "log"
        }
        fn setup_world(&mut self, _: &mut v2_ecs::World, _: &mut v2_world::VoxelWorld) {}
    }

    #[test]
    fn nothing_is_written_down_for_nobody() {
        let mut ctx = EngineContext::new_headless().unwrap();
        let mut runtime = EngineRuntime::new(&ctx).unwrap();
        runtime.input.viewport_size = Vec2::new(64.0, 64.0);
        runtime.record(&ctx).unwrap();
        runtime.recorder = None;
        runtime.step(&mut ctx, &mut Game, 1.0 / 60.0);
        runtime.input.on_scroll(1.0);
        assert_eq!(runtime.input.log, None);
    }
}
