//! Bounded fixed-step input tapes. Both desktop hosts drive their normal input and
//! simulation paths. Observations contain durable state, never process-local handles.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read, path::Path};
use voxy_scene::SceneDocument;

pub const MAX_BYTES: u64 = 256 * 1024;
const MAX_TICKS: u32 = 36_000;
const MAX_EVENTS: usize = 4096;
const MAX_SAMPLES: usize = 64;
const MAX_WATCH: usize = 32;

/// Physical keys, so a replay exercises the host's key bindings and UI focus.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub enum Key {
    W,
    A,
    S,
    D,
    Space,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Tab,
    Enter,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Press(Key),
    Release(Key),
    Click([u32; 2]),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    /// Zero-based index of the step which receives the action.
    tick: u32,
    action: Action,
}

/// Inputs are delivered before a step. Samples are taken after the given
/// number of completed steps, including the final state automatically.
#[derive(Debug)]
pub struct Replay(Tape);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tape {
    version: u32,
    viewport: [u32; 2],
    ticks: u32,
    #[serde(default)]
    events: Vec<Event>,
    #[serde(default)]
    samples: Vec<u32>,
    #[serde(default)]
    watch: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Observation {
    pub step: u32,
    pub tick: u64,
    pub scene: String,
    pub scene_blake3: String,
    pub active_objects: usize,
    /// Missing IDs are explicitly null when a transition replaces the scene.
    pub watch: BTreeMap<String, Option<WatchedObject>>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct WatchedObject {
    pub active: bool,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
}

/// A host must process each edge through normal input dispatch and advance its
/// own simulation. No generic scene mutation or alternate simulation is used.
pub trait ReplayHost {
    /// # Errors
    /// Propagates input dispatch failures.
    fn input(&mut self, action: Action, viewport: [u32; 2]) -> Result<(), String>;
    /// # Errors
    /// Propagates failures of one 60 Hz frame.
    fn step(&mut self, viewport: [u32; 2]) -> Result<(), String>;
    /// # Errors
    /// Propagates failures to capture registered game components.
    fn observe(&self) -> Result<(u64, String, SceneDocument), String>;
}

impl Replay {
    /// # Errors
    /// Rejects unreadable, oversized or malformed input before dispatching any events.
    pub fn read(path: &Path) -> Result<Self, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("reading replay {}: {e}", path.display()))?;
        Self::parse(&bytes)
    }

    /// # Errors
    /// Rejects unknown fields, versions, unordered events and out-of-budget data.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES as usize {
            return Err("replay exceeds byte limit".into());
        }
        let mut tape: Tape = serde_json::from_slice(bytes).map_err(|e| format!("replay: {e}"))?;
        if tape.version != 1
            || !(1..=MAX_TICKS).contains(&tape.ticks)
            || tape.viewport.iter().any(|n| !(1..=8192).contains(n))
            || tape.events.len() > MAX_EVENTS
            || tape.samples.len() > MAX_SAMPLES
            || tape.watch.len() > MAX_WATCH
        {
            return Err("unsupported replay version, viewport or budget".into());
        }
        for (i, id) in tape.watch.iter().enumerate() {
            if id.is_empty() || id.len() > 256 || tape.watch[..i].contains(id) {
                return Err("invalid or duplicate replay watch ID".into());
            }
        }
        for (i, event) in tape.events.iter().enumerate() {
            if event.tick >= tape.ticks
                || (i > 0 && tape.events[i - 1].tick > event.tick)
                || (i >= 128 && tape.events[i - 128].tick == event.tick)
            {
                return Err(format!("invalid replay event order or budget at event {i}"));
            }
            if let Action::Click([x, y]) = event.action
                && (x >= tape.viewport[0] || y >= tape.viewport[1])
            {
                return Err(format!("replay click outside viewport at event {i}"));
            }
        }
        if tape.samples.windows(2).any(|pair| pair[0] >= pair[1])
            || tape.samples.last().is_some_and(|n| *n > tape.ticks)
        {
            return Err("invalid replay sample order or index".into());
        }
        if tape.samples.last() != Some(&tape.ticks) {
            if tape.samples.len() == MAX_SAMPLES {
                return Err("no replay sample budget for final step".into());
            }
            tape.samples.push(tape.ticks);
        }
        Ok(Self(tape))
    }

    #[must_use]
    pub fn viewport(&self) -> [u32; 2] {
        self.0.viewport
    }

    #[must_use]
    pub const fn ticks(&self) -> u32 {
        self.0.ticks
    }

    #[must_use]
    pub fn samples_at(&self, step: u32) -> bool {
        self.0.samples.binary_search(&step).is_ok()
    }

    /// Feed exactly the edges due before one simulation tick.
    /// # Errors
    /// Reports out-of-range steps or host input errors.
    pub fn deliver(&self, step: u32, host: &mut impl ReplayHost) -> Result<(), String> {
        if step >= self.ticks() {
            return Err("replay step out of range".into());
        }
        let first = self.0.events.partition_point(|event| event.tick < step);
        for event in self.0.events[first..]
            .iter()
            .take_while(|event| event.tick == step)
        {
            host.input(event.action, self.viewport())
                .map_err(|e| format!("replay input at step {step}: {e}"))?;
        }
        Ok(())
    }

    /// Capture the host's durable state at a named step.
    /// # Errors
    /// Reports capture, serialization or invalid clock errors.
    pub fn sample(&self, step: u32, host: &impl ReplayHost) -> Result<Observation, String> {
        if step > self.ticks() {
            return Err("replay sample out of range".into());
        }
        let (tick, scene, doc) = host.observe()?;
        self.sample_document(step, tick, scene, doc)
    }

    /// Capture the same canonical observation when an external host drives
    /// its real input loop, for example through events in a browser.
    /// # Errors
    /// Rejects a step beyond the tape or an invalid document.
    pub fn sample_document(
        &self,
        step: u32,
        tick: u64,
        scene: String,
        mut doc: SceneDocument,
    ) -> Result<Observation, String> {
        if step > self.ticks() {
            return Err("replay sample out of range".into());
        }
        let tape = &self.0;
        // Serialization order of independent handles need not be identical.
        doc.objects.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        let scene_blake3 = blake3::hash(&serde_json::to_vec(&doc).map_err(|e| e.to_string())?)
            .to_hex()
            .to_string();
        let watch = tape
            .watch
            .iter()
            .map(|id| {
                let obj = doc.objects.iter().find(|o| o.id.0 == *id);
                (
                    id.clone(),
                    obj.map(|o| WatchedObject {
                        active: o.active,
                        translation: o.translation,
                        rotation: o.rotation,
                    }),
                )
            })
            .collect();
        Ok(Observation {
            step,
            tick,
            scene,
            scene_blake3,
            active_objects: doc.objects.iter().filter(|o| o.active).count(),
            watch,
        })
    }

    /// # Errors
    /// Reports the first failed action, step, snapshot, or clock divergence.
    pub fn run(&self, host: &mut impl ReplayHost) -> Result<Vec<Observation>, String> {
        let mut report = Vec::with_capacity(self.0.samples.len());
        let mut origin = None;
        for step in 0..=self.ticks() {
            if self.samples_at(step) {
                let state = self.sample(step, host)?;
                let offset = state
                    .tick
                    .checked_sub(u64::from(step))
                    .ok_or("replay clock went backwards")?;
                if *origin.get_or_insert(offset) != offset {
                    return Err(format!(
                        "replay clock diverged at step {step}: tick {}",
                        state.tick
                    ));
                }
                report.push(state);
            }
            if step < self.ticks() {
                self.deliver(step, host)?;
                host.step(self.viewport())
                    .map_err(|e| format!("replay step {step}: {e}"))?;
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_invalid_tapes_before_dispatch() {
        let base = json!({"version":1, "ticks":10, "viewport":[100, 50]});
        assert!(Replay::parse(base.to_string().as_bytes()).is_ok());
        for (field, bad) in [
            ("version", json!(2)),
            ("ticks", json!(0)),
            ("ticks", json!(36001)),
            ("viewport", json!([8193, 1])),
            ("samples", json!([0, 0])),
            ("samples", json!([2, 1])),
            ("samples", json!([11])),
            ("watch", json!(["id", "id"])),
            ("unknown", json!(true)),
            ("events", json!([{"tick":1,"action":{"click":[99,50]}}])),
            ("events", json!([{"tick":10,"action":{"press":"W"}}])),
            (
                "events",
                json!([{"tick":2,"action":{"press":"W"}},{"tick":1,"action":{"release":"W"}}]),
            ),
            (
                "events",
                json!(vec![json!({"tick":1,"action":{"press":"W"}}); 129]),
            ),
        ] {
            let mut value = base.clone();
            value[field] = bad;
            assert!(
                Replay::parse(value.to_string().as_bytes()).is_err(),
                "{value}"
            );
        }
        assert!(Replay::parse(&vec![b' '; MAX_BYTES as usize + 1]).is_err());
    }
}
