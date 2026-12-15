//! Native workspace for a host-game application. Opening, creating and
//! editing a project only touches data. Running Cargo is a separate decision.
use super::{Result, initial_folder, target};
use source::Source;
use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    time::Instant,
};

mod cargo;
mod code;
mod source;
#[cfg(test)]
mod tests;
mod view;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Close,
    Projects,
    Reload,
    New,
    Build,
    NewFile,
    Delete(usize),
}

pub(super) struct RustGame {
    source: Option<Source>,
    editor_id: u64,
    parent: PathBuf,
    name: String,
    engine: Option<PathBuf>,
    offline: bool,
    prompt: Option<Action>,
    build: Option<cargo::Build>,
    started: Option<Instant>,
    child: Option<Child>,
    error: Option<String>,
    log: String,
    message: String,
    pub(super) done: bool,
    pub(super) back: bool,
    /// File list row to reveal after a keyboard switch, consumed on the next draw.
    file_scroll_to: Option<usize>,
    new_file_name: String,
    new_file_error: Option<String>,
}

impl RustGame {
    pub(super) fn new(project: Option<&Path>) -> Result<Self> {
        let engine = std::env::var_os("VOXY_ENGINE_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .filter(|dir| source::cargo_manifest(dir).is_ok());
        let source = project.map(Source::open).transpose()?;
        Ok(Self {
            source,
            engine,
            parent: initial_folder()?,
            editor_id: 0,
            name: "My Rust Game".into(),
            offline: false,
            prompt: None,
            build: None,
            started: None,
            child: None,
            log: String::new(),
            message: String::new(),
            error: None,
            done: false,
            back: false,
            file_scroll_to: None,
            new_file_name: String::new(),
            new_file_error: None,
        })
    }

    pub(super) fn report(&mut self, message: String) {
        self.error = Some(message);
    }

    fn notify(&mut self, message: &str) {
        self.message = message.into();
        self.error = None;
    }

    fn replace(&mut self, source: Option<Source>) {
        self.source = source;
        self.editor_id = self.editor_id.wrapping_add(1);
        self.file_scroll_to = None;
        self.new_file_name.clear();
        self.new_file_error = None;
        self.log.clear();
        self.notify("");
    }

    fn save(&mut self) -> Result<()> {
        let rel = self
            .source
            .as_mut()
            .ok_or("Open a Rust game first.")?
            .save()?;
        self.notify(&format!("Saved {rel}"));
        Ok(())
    }

    fn save_all(&mut self) -> Result<()> {
        let saved = self
            .source
            .as_mut()
            .ok_or("Open a Rust game first.")?
            .save_all()?;
        match saved.as_slice() {
            [] => self.notify(""),
            [rel] => self.notify(&format!("Saved {rel}")),
            rels => self.notify(&format!("Saved {} source files", rels.len())),
        }
        Ok(())
    }

    fn dirty(&self) -> bool {
        self.source.as_ref().is_some_and(Source::dirty)
    }

    fn unsaved_heading(&self) -> String {
        let Some(source) = &self.source else {
            return "Save changes?".into();
        };
        match source.dirty_rels().as_slice() {
            [] => "Save changes?".into(),
            [rel] => format!("Save changes to {rel}?"),
            rels => format!("Save changes to {} source files?", rels.len()),
        }
    }

    fn reload(&mut self) -> Result<()> {
        let root = self
            .source
            .as_ref()
            .ok_or("Choose a Rust game.")?
            .root
            .clone();
        let source = Source::open(&root)?;
        let message = if source.files.len() == 1 {
            format!("Reloaded {}", source.active().rel)
        } else {
            format!("Reloaded {} source files", source.files.len())
        };
        self.replace(Some(source));
        self.notify(&message);
        Ok(())
    }

    fn create(&mut self) -> Result<()> {
        let engine = self
            .engine
            .as_ref()
            .ok_or("Select the Voxy source folder first.")?;
        let root = target(&self.parent, &self.name)?;
        self.replace(Some(source::create(engine, &root)?));
        self.notify("Created the Rust game. Review the code before building.");
        Ok(())
    }

    fn request(&mut self, action: Action) -> Result<()> {
        if self.build.is_some() {
            if action == Action::Close {
                self.prompt = Some(action);
            } else if matches!(action, Action::NewFile | Action::Delete(_)) {
                return Err("Wait for the build to finish before changing source files.".into());
            }
            return Ok(());
        }
        if action == Action::Build {
            if self.child.is_some() {
                return Err("Close the running game editor before rebuilding.".into());
            }
            let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
            source.revision()?.check()?;
            self.prompt = Some(action);
        } else if action == Action::NewFile {
            self.source.as_ref().ok_or("Choose a Rust game.")?;
            self.new_file_name.clear();
            self.new_file_error = None;
            self.prompt = Some(action);
        } else if let Action::Delete(index) = action {
            self.request_delete(index)?;
        } else if self.dirty() {
            self.prompt = Some(action);
        } else {
            self.apply(action)?;
        }
        Ok(())
    }

    fn request_delete(&mut self, index: usize) -> Result<()> {
        let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
        let file = source.files.get(index).ok_or("Choose a source file.")?;
        if file.rel == source::MAIN {
            return Err("src/main.rs is required and cannot be deleted.".into());
        }
        self.prompt = Some(Action::Delete(index));
        Ok(())
    }

    pub(super) fn request_close(&mut self) {
        if let Err(e) = self.request(Action::Close) {
            self.report(e.to_string());
        }
    }

    fn apply(&mut self, action: Action) -> Result<()> {
        self.prompt = None;
        match action {
            Action::Close => {
                if let Some(task) = &self.build {
                    task.cancel();
                    self.notify("Cancelling Cargo…");
                    self.back = false;
                }
                self.done = true;
            }
            Action::Projects => self.back = true,
            Action::New => self.replace(None),
            Action::Reload => self.reload()?,
            Action::NewFile => {}
            Action::Delete(index) => {
                let rel = self
                    .source
                    .as_mut()
                    .ok_or("Choose a Rust game.")?
                    .delete_file(index)?;
                self.file_scroll_to = self.source.as_ref().map(Source::active_index);
                self.notify(&format!("Deleted {rel}"));
            }
            Action::Build => {
                if self.build.is_some() || self.child.is_some() {
                    return Err("A Rust game editor or build is already running.".into());
                }
                let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
                self.build = Some(cargo::Build::start(source.revision()?, self.offline)?);
                self.started = Some(Instant::now());
                self.log.clear();
                self.notify("Building host-game…");
            }
        }
        Ok(())
    }

    fn poll(&mut self) -> Result<()> {
        if let Some(job) = &self.build {
            self.log = job.log();
            if job.done() && self.prompt.is_none() {
                let job = self.build.take().expect("completed Rust build");
                self.log = job.log();
                self.started = None;
                let program = job.finish()?;
                let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
                source.revision()?.check()?;
                if !self.done {
                    let child = Command::new(program)
                        .current_dir(&source.root)
                        .arg("--editor")
                        .arg(source.root.join("project.voxy"))
                        .env_remove("VOXY_EDITOR_LIVE_DIR")
                        .spawn()?;
                    self.child = Some(child);
                    self.notify("Game editor open. Use F6 for Play and F3 for the profiler.");
                }
            }
        }
        if let Some(child) = &mut self.child
            && let Some(exit) = child.try_wait()?
        {
            self.child = None;
            if !exit.success() {
                return Err(format!("Rust game editor exited with {exit}").into());
            }
            self.notify("Game editor closed");
        }
        Ok(())
    }

    pub(super) fn finished(&self) -> bool {
        self.done && self.build.is_none()
    }
}

impl Drop for RustGame {
    fn drop(&mut self) {
        if let Some(build) = &self.build {
            build.cancel();
        }
        // A running game editor owns its unsaved work and its own close prompt.
    }
}
