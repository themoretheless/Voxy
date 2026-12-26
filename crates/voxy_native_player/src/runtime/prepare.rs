//! Builds the scenes a running one can lead to before the player asks.
//!
//! Preparation only ever saves time. A scene comes from the same constructor
//! with the same inputs whether or not the worker finished, so simulation,
//! replays and save slots cannot observe it. Anything that fails here is left
//! to the ordinary path, which reports it only if the player really goes there.
use super::{AUDIO_RATE, StandaloneRuntime};
use crate::loader::{
    LoadedPlayerProject, ProjectSource,
    models::ModelResources,
    store::{IDLE_BYTES, ResourceStore},
};
use crate::render::{ModelKey, model_keys};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    thread::JoinHandle,
};
use voxy_gameplay::UiElement;
use voxy_player::parse_scene_load_action;
use voxy_scene::ComponentRegistry;

/// Stack for a thread that loads scenes. Debug builds need far more than the
/// default, and overflowing it cannot be handled as an error.
pub const SCENE_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Complete scenes kept ready. Each one holds its own simulation state.
const MAX_READY: usize = 4;

/// What the renderer needs to upload a scene that is not running yet.
#[derive(Debug)]
pub(crate) struct Upcoming {
    pub(crate) scene: String,
    pub(crate) keys: BTreeSet<ModelKey>,
    pub(crate) models: ModelResources,
}

#[derive(Debug)]
struct Prepared {
    upcoming: Arc<Upcoming>,
    /// What the scene was built from. It stays alive with the scene, so the
    /// main store may drop it meanwhile and gets it back on entry.
    used: ResourceStore,
    /// Absent for a directory project: its files may change until the scene
    /// starts, so only stamped resources are carried over.
    runtime: Option<Box<StandaloneRuntime>>,
}

#[derive(Debug)]
enum Event {
    Started(String),
    Finished(Option<Prepared>, Box<ResourceStore>),
}

#[derive(Debug, Default)]
pub(super) struct Preparation {
    enabled: bool,
    begun: bool,
    worker: Option<Worker>,
    /// The last thread, which may still be stopping. Never run two.
    thread: Option<JoinHandle<()>>,
    ready: BTreeMap<String, Prepared>,
}

#[derive(Debug)]
struct Worker {
    events: Receiver<Event>,
    cancelled: Arc<AtomicBool>,
    /// The scene being built right now.
    current: Option<String>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// Scenes named by the interface of the running one, a restart coming last.
fn targets(project: &LoadedPlayerProject) -> Vec<String> {
    let named = project.loaded.graph.components::<UiElement>();
    let scenes: BTreeSet<_> = named
        .filter_map(|(_, element)| parse_scene_load_action(element.action.as_deref()?))
        .collect();
    let active = project.active_scene_path.as_str();
    let others = scenes.iter().filter(|scene| **scene != active);
    // Nothing of a directory's running scene is missing from the store.
    let restart = scenes
        .get(active)
        .filter(|_| project.packaged.is_some())
        .into_iter();
    others
        .chain(restart)
        .map(|scene| (*scene).to_owned())
        .collect()
}

impl Preparation {
    pub(super) fn enable(&mut self) {
        self.enabled = true;
    }

    pub(super) fn enable_like(&mut self, other: &Self) {
        self.enabled = other.enabled;
    }

    /// Start once per scene, then collect whatever has finished.
    pub(super) fn update(runtime: &mut StandaloneRuntime) {
        let preparation = &mut runtime.preparation;
        let stopping = preparation.thread.as_ref();
        if preparation.enabled && !preparation.begun && stopping.is_none_or(JoinHandle::is_finished)
        {
            preparation.begun = true;
            preparation.thread = None;
            let mut targets = targets(&runtime.project);
            let ready = &mut preparation.ready;
            // A complete runtime never goes stale; the rest is checked again.
            ready.retain(|scene, kept| kept.runtime.is_some() && targets.contains(scene));
            targets.retain(|scene| !ready.contains_key(scene));
            targets.truncate(MAX_READY.saturating_sub(ready.len()));
            let held = loop {
                let held = runtime
                    .resources
                    .pinned(ready.values().map(|kept| &kept.used));
                if held <= IDLE_BYTES || ready.pop_last().is_none() {
                    break held;
                }
            };
            // Still wanted, so newer than what the last scene left behind.
            for kept in ready.values() {
                runtime.resources.absorb(kept.used.clone());
            }
            if !targets.is_empty()
                && let Some((worker, thread)) =
                    Worker::spawn(runtime, targets, IDLE_BYTES.saturating_sub(held))
            {
                runtime.preparation.worker = Some(worker);
                runtime.preparation.thread = Some(thread);
            }
        }
        while runtime.preparation.receive(&mut runtime.resources, false) {}
    }

    /// Handle one event. False when there is none.
    fn receive(&mut self, resources: &mut ResourceStore, wait: bool) -> bool {
        let Some(worker) = &mut self.worker else {
            return false;
        };
        let event = if wait {
            worker.events.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            worker.events.try_recv()
        };
        match event {
            Ok(Event::Started(scene)) => worker.current = Some(scene),
            Ok(Event::Finished(prepared, used)) => {
                worker.current = None;
                resources.absorb(*used);
                if let Some(prepared) = prepared {
                    self.ready.insert(prepared.upcoming.scene.clone(), prepared);
                }
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                return false;
            }
        }
        true
    }

    /// The complete runtime of `scene`, if its inputs cannot have changed.
    /// A scene being built is waited for: starting over would take longer.
    pub(super) fn take(
        &mut self,
        scene: &str,
        resources: &mut ResourceStore,
    ) -> Option<StandaloneRuntime> {
        while self.receive(resources, false) {}
        while self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.current.as_deref() == Some(scene))
            && self.receive(resources, true)
        {}
        // The next scene has targets of its own.
        self.begun = false;
        self.worker = None;
        let prepared = self.ready.remove(scene)?;
        resources.enter(prepared.used);
        prepared.runtime.map(|runtime| *runtime)
    }

    pub(super) fn upcoming(&self) -> impl Iterator<Item = &Arc<Upcoming>> {
        self.ready.values().map(|prepared| &prepared.upcoming)
    }

    #[cfg(test)]
    pub(super) fn finish(runtime: &mut StandaloneRuntime) {
        runtime.preparation.enable();
        while !runtime.preparation.begun {
            Self::update(runtime);
            std::thread::yield_now();
        }
        while runtime.preparation.receive(&mut runtime.resources, true) {}
    }
}

impl Worker {
    fn spawn(
        runtime: &StandaloneRuntime,
        targets: Vec<String>,
        budget: u64,
    ) -> Option<(Self, JoinHandle<()>)> {
        let (events, receiver) = channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut resources = runtime.resources.clone();
        resources.cancelled = Some(cancelled.clone());
        let job = Job {
            registry: runtime.registry.clone(),
            source: runtime.project.source(),
            slots: runtime.resource_revision.is_some(),
            resources,
            events,
        };
        let thread = std::thread::Builder::new()
            .name("scene preparation".into())
            .stack_size(SCENE_STACK_BYTES)
            .spawn(move || job.run(targets, budget))
            .ok()?;
        let worker = Self {
            events: receiver,
            cancelled,
            current: None,
        };
        Some((worker, thread))
    }
}

struct Job {
    registry: ComponentRegistry,
    source: ProjectSource,
    slots: bool,
    resources: ResourceStore,
    events: Sender<Event>,
}

impl Job {
    /// Stops once `budget` more bytes are decoded: they stay in use for as long
    /// as their scenes are ready.
    fn run(mut self, targets: Vec<String>, budget: u64) {
        let held = self.resources.bytes();
        for scene in targets {
            if self.resources.check().is_err()
                || self.resources.bytes().saturating_sub(held) > budget
                || self.events.send(Event::Started(scene.clone())).is_err()
            {
                return;
            }
            let prepared = self.build(scene).ok();
            let finished = Event::Finished(prepared, Box::new(self.resources.used()));
            if self.events.send(finished).is_err() {
                return;
            }
        }
    }

    fn build(&mut self, scene: String) -> Result<Prepared, String> {
        let mut project = self.source.open(&scene, &self.registry)?;
        let keys = model_keys(&project.loaded.graph);
        if self.source.packaged.is_none() {
            // Only what the ordinary path will find in the store.
            self.resources.begin_scene();
            let models = ModelResources::load(&mut project, &mut self.resources)?;
            self.resources.scene_clips(
                &project.provider,
                &project.assets,
                &project.loaded.graph,
                AUDIO_RATE,
            )?;
            return Ok(Prepared {
                upcoming: Arc::new(Upcoming {
                    scene,
                    keys,
                    models,
                }),
                used: self.resources.used(),
                runtime: None,
            });
        }
        let runtime = StandaloneRuntime::build_for_loaded(
            self.registry.clone(),
            project,
            self.slots,
            &mut self.resources,
        )?;
        Ok(Prepared {
            upcoming: Arc::new(Upcoming {
                scene,
                keys,
                models: runtime.models.clone(),
            }),
            used: self.resources.used(),
            runtime: Some(Box::new(runtime)),
        })
    }
}

#[cfg(test)]
#[path = "prepare_tests.rs"]
mod tests;
