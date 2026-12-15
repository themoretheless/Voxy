//! Native state machine authoring. A graph window owns its own history and
//! never modifies the scene, project descriptor, import settings or game saves.
use crate::{
    motion_file::{self, MachineFile},
    project::OpenProject,
};
use std::{collections::VecDeque, path::PathBuf};
use voxy_animation::{
    ConditionDocument as Condition, CurveDocument as Curve, StateDocument as State,
    StateMachineDocument as Document, SyncDocument as SyncMode, TransitionDocument as Transition,
};
use voxy_assets::SourcePath;

mod canvas;
mod controls;
mod inspector;
mod model_view;
mod preview;
#[cfg(test)]
mod tests;

const DEFAULT_FILE: &str = "animations/player.vxsm.json";
const HISTORY: usize = 64;
use voxy_model::MAX_MODEL_GRAPH_TRANSITIONS as MAX_TRANSITIONS;
type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selection {
    State(usize),
    Edge(usize),
}
#[derive(Clone)]
struct Revision {
    doc: Document,
    selection: Selection,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Merge {
    Drag(usize),
    Field(egui::Id),
}

#[derive(Clone, PartialEq, Eq)]
enum Dialog {
    Files,
    DiscardFor(String),
    Close,
}

pub(super) struct Graph {
    gpu: Option<egui_wgpu::RenderState>,
    root: PathBuf,
    project: String,
    sources: Vec<(String, SourcePath)>,
    file: Option<MachineFile>,
    path: String,
    saved: Option<Document>,
    now: Revision,
    undo: VecDeque<Revision>,
    redo: Vec<Revision>,
    merge: Option<Merge>,
    canvas: canvas::Viewport,
    linking: Option<usize>,
    preview: Option<preview::Preview>,
    model_index: usize,
    message: String,
    error: Option<String>,
    dialog: Option<Dialog>,
    pub(super) done: bool,
}

fn blank() -> Document {
    Document {
        states: vec![State {
            name: "Idle".into(),
            node: 0,
            position: Some([40., 40.]),
        }],
        entry: Some(0),
        transitions: vec![],
    }
}

impl Graph {
    pub(super) fn new(
        project: OpenProject,
        file: Option<&str>,
        preview: Option<&str>,
    ) -> Result<Self> {
        let sources = project
            .assets
            .bindings()
            .filter(|(_, s)| {
                matches!(
                    s.as_str()
                        .rsplit('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str(),
                    "glb" | "gltf"
                )
            })
            .map(|(id, s)| (id.0.clone(), s.clone()))
            .collect();
        let mut graph = Self::open(project.root, project.descriptor.name, sources);
        if let Some(name) = file {
            graph.load(name)?;
        }
        if let Some(name) = preview {
            graph.model_index = graph
                .sources
                .iter()
                .position(|(id, _)| id == name)
                .ok_or_else(|| format!("No glTF model named {name} in this project"))?
                + 1;
        }
        Ok(graph)
    }

    pub(super) fn attach(
        &mut self,
        gpu: Option<egui_wgpu::RenderState>,
        strict: bool,
    ) -> Result<()> {
        if (strict || self.model_index != 0)
            && let Some(e) = &self.error
        {
            return Err(e.clone());
        }
        self.gpu = gpu;
        if self.model_index != 0 {
            self.start_preview()?;
        }
        Ok(())
    }

    fn open(root: PathBuf, project: String, sources: Vec<(String, SourcePath)>) -> Self {
        let mut graph = Self {
            gpu: None,
            root,
            project,
            sources,
            file: None,
            path: DEFAULT_FILE.into(),
            saved: None,
            now: Revision {
                doc: blank(),
                selection: Selection::State(0),
            },
            undo: VecDeque::new(),
            redo: vec![],
            merge: None,
            canvas: canvas::Viewport::default(),
            linking: None,
            preview: None,
            model_index: 0,
            message: String::new(),
            error: None,
            dialog: None,
            done: false,
        };
        if let Err(error) = graph.load(DEFAULT_FILE) {
            graph.error = Some(error);
            graph.dialog = Some(Dialog::Files);
        }
        graph
    }

    fn load(&mut self, name: &str) -> Result<()> {
        let file = MachineFile::open(&self.root, name)?;
        let saved = file.text().map(|_| file.document()).transpose()?;
        let mut doc = saved.clone().unwrap_or_else(blank);
        if doc.transitions.len() > MAX_TRANSITIONS {
            return Err("The graph window supports up to 256 transitions.".into());
        }
        // Fill missing coordinates for display only. Opening a document must
        // never rewrite it or immediately put the window in a modified state.
        doc.auto_layout();
        let selection = Selection::State(doc.entry.unwrap_or(0));
        self.saved = saved.map(|_| doc.clone());
        self.message = if self.saved.is_some() {
            "Opened graph"
        } else {
            "New graph"
        }
        .into();
        self.file = Some(file);
        self.path = name.to_string();
        self.now = Revision { doc, selection };
        self.undo.clear();
        self.redo.clear();
        self.canvas = canvas::Viewport::default();
        self.dialog = None;
        self.changed();
        Ok(())
    }

    fn modified(&self) -> bool {
        self.saved
            .as_ref()
            .map_or_else(|| self.now.doc != blank(), |doc| self.now.doc != *doc)
    }

    fn save(&mut self, copy: Option<&str>) -> Result<()> {
        let doc = &self.now.doc;
        preview::check(doc)?;
        let text = doc.to_json().map_err(|e| e.to_string())?;
        let file = if let Some(name) = copy {
            let mut file = MachineFile::open(&self.root, name)?;
            if file.text().is_some() {
                return Err("Choose an unused name for the copy.".into());
            }
            file.save(text)?;
            self.file.insert(file)
        } else {
            let file = self
                .file
                .as_mut()
                .ok_or("Choose a new path in Files first.")?;
            file.save(text)?;
            file
        };
        self.path = file.name().to_owned();
        self.saved = Some(doc.clone());
        self.message = "Saved and compiled".into();
        self.error = None;
        self.merge = None;
        self.dialog = None;
        Ok(())
    }

    pub(super) fn request_close(&mut self) {
        if self.modified() {
            self.dialog = Some(Dialog::Close);
        } else {
            self.done = true;
        }
    }

    pub(super) fn report(&mut self, message: String) {
        self.error = Some(message);
    }

    fn changed(&mut self) {
        self.merge = None;
        self.linking = None;
        self.preview = None;
        self.error = None;
    }

    fn edit(&mut self, merge: Option<Merge>, apply: impl FnOnce(&mut Revision)) {
        if merge.is_none() || merge != self.merge {
            if self.undo.len() == HISTORY {
                self.undo.pop_front();
            }
            self.undo.push_back(self.now.clone());
        }
        self.redo.clear();
        apply(&mut self.now);
        self.changed();
        self.merge = merge;
        self.message.clear();
    }

    fn history(&mut self, forward: bool) {
        let previous = if forward {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        if let Some(previous) = previous {
            let current = std::mem::replace(&mut self.now, previous);
            if forward {
                self.undo.push_back(current);
            } else {
                self.redo.push(current);
            }
            self.changed();
            self.message = if forward { "Redo" } else { "Undo" }.into();
            self.canvas.fit = true;
        }
    }

    fn add_state(&mut self) -> Result<()> {
        let states = &self.now.doc.states;
        if states.len() >= 64 {
            return Err("This graph already has 64 states.".into());
        }
        let node = (0..=64)
            .find(|&id| states.iter().all(|s| s.node != id))
            .ok_or("No free node")?;
        let name = std::iter::once("Run".to_owned())
            .chain((1..=65).map(|i| format!("State {i}")))
            .find(|name| states.iter().all(|s| s.name != *name))
            .ok_or("No free state name")?;
        let position = (0..=256)
            .map(|n| [40. + (n % 4) as f32 * 300., 40. + (n / 4) as f32 * 146.])
            .find(|[x, y]| {
                states.iter().all(|s| {
                    s.position
                        .is_none_or(|[a, b]| (x - a).abs() >= 185. || (y - b).abs() >= 80.)
                })
            })
            .ok_or("Use Layout to clear space first.")?;
        self.edit(None, |r| {
            r.selection = Selection::State(r.doc.states.len());
            r.doc.states.push(State {
                name,
                node,
                position: Some(position),
            });
        });
        self.canvas.fit = true;
        Ok(())
    }

    fn link(&mut self, from: Option<usize>, to: usize) -> Result<()> {
        if self.now.doc.transitions.len() >= MAX_TRANSITIONS {
            return Err("This graph already has 256 transitions.".into());
        }
        if from.is_some_and(|n| n >= self.now.doc.states.len()) || to >= self.now.doc.states.len() {
            return Err("Select a state first.".into());
        }
        self.edit(None, |r| {
            r.selection = Selection::Edge(r.doc.transitions.len());
            r.doc.transitions.push(Transition {
                from,
                to,
                condition: Condition::FloatGt {
                    param: "speed".into(),
                    value: 0.5,
                },
                duration: 0.2,
                curve: Curve::SmoothStep,
                sync: SyncMode::Restart,
                interruptible: false,
                priority: 0,
            });
        });
        Ok(())
    }

    fn select(&mut self, item: Selection) {
        if let (Some(from), Selection::State(to)) = (self.linking, item) {
            if let Err(e) = self.link(Some(from), to) {
                self.report(e);
            }
        } else {
            self.linking = None;
            self.now.selection = item;
            self.merge = None;
        }
    }

    fn remove(&mut self) -> Result<()> {
        let mut doc = self.now.doc.clone();
        match self.now.selection {
            Selection::State(i) => motion_file::remove_unlinked(&mut doc, i)?,
            Selection::Edge(i) => {
                doc.transitions.remove(i);
            }
        }
        self.edit(None, |r| {
            r.selection = Selection::State(doc.entry.unwrap_or(0));
            r.doc = doc;
        });
        self.canvas.fit = true;
        Ok(())
    }

    fn layout(&mut self) {
        let mut doc = self.now.doc.clone();
        for s in &mut doc.states {
            s.position = None;
        }
        doc.auto_layout_layered();
        for state in &mut doc.states {
            if let Some([x, y]) = &mut state.position {
                *x = (*x - 40.) * 1.35 + 40.;
                *y = (*y - 40.) * 1.45 + 40.;
            }
        }
        if doc != self.now.doc {
            self.edit(None, |r| r.doc = doc);
        }
        self.canvas.fit = true;
    }
}
