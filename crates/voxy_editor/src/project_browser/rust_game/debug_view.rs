//! Debugger actions, session wiring and bounded stop/start orchestration for
//! the Rust game workspace. Panel rendering lives in `debug_panel.rs`; the
//! crate-level scriptable facade lives in `debugger_api.rs`.
use super::debug::{
    self, DebugBackend, DebugCommand, DebugOutput, DebugSession, DebugState, LaunchSpec, STOP_GRACE,
};
use super::debug_panel;
use super::{Action, Result, RustGame, cargo};
use std::path::PathBuf;

pub(super) const PANEL_WIDTH: f32 = debug_panel::PANEL_WIDTH;
#[cfg(test)]
pub(super) use debug_panel::input_id;
pub(super) use debug_panel::{panel_input_focused, panel_rect};

impl RustGame {
    pub(super) fn debug_session_active(&self) -> bool {
        self.debug.session_active()
    }

    pub(super) fn debug_build_active(&self) -> bool {
        self.build.as_ref().is_some_and(cargo::Build::is_debug)
    }

    pub(super) fn debug_active(&self) -> bool {
        self.debug.worker_active() || self.debug_build_active()
    }

    /// Terminates the debuggee without ever blocking the UI for more than
    /// `STOP_GRACE`. Fast backends join normally; a hung worker is detached
    /// after killing the registered debugger/inferior PIDs and reaped in the
    /// background while the panel shows "Stopping…".
    pub(super) fn stop_debug(&mut self) {
        let Some(mut session) = self.debug.session.take() else {
            return;
        };
        self.debug.state = DebugState::Stopping;
        self.error = None;
        self.message = "Stopping debugger…".into();
        session.request_terminate();
        if session.wait_inactive(STOP_GRACE) {
            session.finish();
            let snapshot = session.snapshot();
            self.debug.output = snapshot.output;
            self.debug.notice = snapshot.notice.map(|notice| notice.message);
            self.debug.state = DebugState::Terminated;
            self.message = "Debug session terminated.".into();
        } else {
            session.kill_now();
            self.debug.stopping = Some(session.detach());
            self.message = "Stopping debugger…".into();
        }
    }

    pub(super) fn debug_build_failed(&mut self, error: &str) {
        self.debug.session = None;
        self.debug.state = DebugState::Error(debug::bound_log(error));
    }

    pub(super) fn debug_toggle(&mut self) {
        if self.debug.open {
            if self.build.as_ref().is_some_and(cargo::Build::is_debug) {
                if let Some(build) = &self.build {
                    build.cancel();
                }
                self.debug.state = DebugState::Idle;
                self.notify("Cancelling Cargo…");
            }
            self.stop_debug();
            self.debug.open = false;
        } else {
            self.debug.open = true;
            self.debug.input_error = None;
            self.notify("Debug panel ready. Add breakpoints, then start debugging.");
        }
    }

    pub(super) fn request_debug(&mut self) -> Result<()> {
        if self.build.is_some() {
            return Err("Wait for the build to finish before debugging.".into());
        }
        if self.child.is_some() {
            return Err("Close the running game editor before debugging.".into());
        }
        if self.debug.stopping_active() {
            return Err("The debugger is still stopping. Wait for it to finish.".into());
        }
        if self.debug.session_active() {
            return Err("Stop the current debug session before starting another.".into());
        }
        let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
        if source.dirty() {
            return Err("Save or discard unsaved edits before debugging.".into());
        }
        source.revision()?.check()?;
        self.prompt = Some(Action::Debug);
        Ok(())
    }

    pub(super) fn start_debug_build(&mut self) -> Result<()> {
        if self.build.is_some() || self.child.is_some() || self.debug.session_active() {
            return Err("A Rust game editor, build or debug session is already running.".into());
        }
        if self.debug.stopping_active() {
            return Err("The debugger is still stopping. Wait for it to finish.".into());
        }
        let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
        let revision = source.revision()?;
        self.stop_debug();
        self.debug.open = true;
        self.debug.state = DebugState::Building;
        self.debug.stale = false;
        self.debug.output = DebugOutput::default();
        self.debug.input_error = None;
        self.debug.watch_error = None;
        self.debug.inspect_error = None;
        self.debug.notice = None;
        self.debug.inspect = None;
        self.debug.watchpoints.clear();
        self.debug.watch_next_id = 0;
        match cargo::Build::start_debug(revision, self.offline) {
            Ok(build) => self.build = Some(build),
            Err(error) => {
                self.debug.state = DebugState::Error(debug::bound_log(&error));
                return Err(error.into());
            }
        }
        self.started = Some(std::time::Instant::now());
        self.log.clear();
        self.notify("Building debug host-game…");
        Ok(())
    }

    /// Starts a debug session. Backends supplied by tests/automation are used
    /// directly; production builds LLDB/GDB inside the worker thread via
    /// `start_lazy`, so startup never blocks the UI thread.
    pub(super) fn debug_start_session(
        &mut self,
        spec: LaunchSpec,
        backend: Option<Box<dyn DebugBackend>>,
    ) -> std::result::Result<(), String> {
        self.stop_debug();
        self.debug.stopping = None;
        let breakpoints = self.debug.breakpoints.clone();
        let session = match backend {
            Some(backend) => DebugSession::start(spec, breakpoints, backend),
            None => {
                let program = spec.program.clone();
                let cwd = spec.cwd.clone();
                DebugSession::start_lazy(spec, breakpoints, move |kill| {
                    debug::open_backend(&program, &cwd, kill)
                })
            }
        };
        self.debug.session = Some(session);
        self.debug.state = DebugState::Starting;
        self.debug.output = DebugOutput::default();
        self.debug.stale = false;
        self.debug.open = true;
        self.debug.input_error = None;
        self.debug.watch_error = None;
        self.debug.inspect_error = None;
        self.debug.notice = None;
        self.debug.inspect = None;
        self.debug.watchpoints.clear();
        self.debug.watch_next_id = 0;
        self.notify("Starting debugger…");
        Ok(())
    }

    /// Called when a debug-profile Cargo build completes; verifies the source
    /// revision and spawns the debugger worker asynchronously.
    pub(super) fn finish_debug_build(&mut self, program: PathBuf) -> Result<()> {
        let result = (|| -> std::result::Result<(), String> {
            let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
            source
                .revision()
                .map_err(|error| error.to_string())?
                .check()
                .map_err(|error| error.to_string())?;
            let args = self.debug.launch_args.clone().unwrap_or_else(|| {
                vec![
                    "--editor".into(),
                    source.root.join("project.voxy").display().to_string(),
                ]
            });
            let spec = LaunchSpec {
                program,
                args,
                cwd: source.root.clone(),
                stop_at_entry: self.debug.stop_at_entry,
            };
            self.debug_start_session(spec, None)
        })();
        if let Err(error) = &result {
            self.debug.state = DebugState::Error(debug::bound_log(error));
        }
        result.map_err(Into::into)
    }

    pub(super) fn poll_debug(&mut self) {
        let previous = self.debug.state.clone();
        if let Some(session) = &self.debug.session {
            let snapshot = session.snapshot();
            self.debug.state = snapshot.state.clone();
            self.debug.output = snapshot.output.clone();
            self.debug.notice = snapshot
                .notice
                .as_ref()
                .map(|notice| notice.message.clone());
            if let Some(id) = snapshot
                .notice
                .as_ref()
                .and_then(|notice| notice.watchpoint)
            {
                self.debug
                    .watchpoints
                    .retain(|watchpoint| watchpoint.id != id);
            }
            self.debug.inspect.clone_from(&snapshot.inspect);
            if !snapshot.active
                && let Some(mut session) = self.debug.session.take()
            {
                session.finish();
            }
        }
        if let Some(stopping) = &self.debug.stopping {
            let snapshot = stopping.snapshot();
            if !snapshot.active {
                self.debug.stopping = None;
                self.debug.output = snapshot.output;
                self.debug.notice = snapshot.notice.map(|notice| notice.message);
                self.debug.state = DebugState::Terminated;
            }
        }
        if self.debug.state != previous {
            match &self.debug.state {
                DebugState::Running => {
                    self.error = None;
                    self.message = "Debugging host-game…".into();
                }
                DebugState::Stopping => {
                    self.error = None;
                    self.message = "Stopping debugger…".into();
                }
                DebugState::Stopped(stop) => {
                    self.message = format!("Paused: {}", stop.summary());
                    self.error = stop
                        .condition_error
                        .as_ref()
                        .map(|error| format!("Breakpoint condition error: {error}"));
                }
                DebugState::Crashed(stop) => {
                    self.error = Some(format!("Debugged game crashed: {}", stop.summary()));
                }
                DebugState::Exited { code, success } => {
                    if *success {
                        self.error = None;
                        self.message = "Debugged game exited.".into();
                    } else {
                        self.error = Some(format!(
                            "Debugged game exited with {}.",
                            code.map_or_else(|| "no status".to_owned(), |c| format!("code {c}"))
                        ));
                    }
                }
                DebugState::Terminated => {
                    self.error = None;
                    self.message = "Debug session terminated.".into();
                }
                DebugState::Error(error) => self.error = Some(error.clone()),
                DebugState::Idle | DebugState::Building | DebugState::Starting => {}
            }
        }
    }

    #[cfg(test)]
    pub(super) fn debug_add_breakpoint(
        &mut self,
        rel: &str,
        line: u32,
    ) -> std::result::Result<u64, String> {
        self.debug_add_breakpoint_with_condition(rel, line, None)
    }

    pub(super) fn debug_add_breakpoint_with_condition(
        &mut self,
        rel: &str,
        line: u32,
        condition: Option<&str>,
    ) -> std::result::Result<u64, String> {
        let Some(source) = self.source.as_ref() else {
            return Err("Choose a Rust game first.".into());
        };
        let id = self
            .debug
            .add_breakpoint_with_condition(source, rel, line, condition);
        if id.is_ok() {
            self.debug.input_error = None;
            self.debug.notice = None;
        }
        id
    }

    pub(super) fn debug_add_breakpoint_spec_with_condition(
        &mut self,
        spec: &str,
        condition: Option<&str>,
    ) -> std::result::Result<u64, String> {
        let Some(source) = self.source.as_ref() else {
            return Err("Choose a Rust game first.".into());
        };
        let id = self
            .debug
            .add_breakpoint_spec_with_condition(source, spec, condition);
        if id.is_ok() {
            self.debug.input_error = None;
            self.debug.notice = None;
        }
        id
    }

    #[cfg(test)]
    pub(super) fn debug_add_breakpoint_at_cursor(&mut self) -> std::result::Result<u64, String> {
        self.debug_add_breakpoint_at_cursor_with_condition(None)
    }

    pub(super) fn debug_add_breakpoint_at_cursor_with_condition(
        &mut self,
        condition: Option<&str>,
    ) -> std::result::Result<u64, String> {
        let (rel, line) = match self.source.as_ref() {
            Some(source) => (source.active().rel.clone(), self.debug.cursor_line.max(1)),
            None => return Err("Choose a Rust game first.".into()),
        };
        self.debug_add_breakpoint_with_condition(&rel, line, condition)
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "called by the crate-level scriptable debugger API"
        )
    )]
    pub(super) fn debug_set_breakpoint_condition(
        &mut self,
        id: u64,
        condition: Option<&str>,
    ) -> std::result::Result<bool, String> {
        let result = self.debug.set_breakpoint_condition(id, condition);
        if result.is_ok() {
            self.debug.notice = None;
        }
        result
    }

    pub(super) fn debug_remove_breakpoint(&mut self, id: u64) -> bool {
        self.debug.remove_breakpoint(id)
    }

    pub(super) fn debug_add_watchpoint(
        &mut self,
        target: &str,
        size: u8,
    ) -> std::result::Result<u64, String> {
        if !self.debug.session_active() || !self.debug.state.is_stopped() {
            return Err("Stop the debuggee before adding a watchpoint.".into());
        }
        let id = self.debug.add_watchpoint(target, size)?;
        self.debug.watch_error = None;
        self.debug.notice = None;
        Ok(id)
    }

    pub(super) fn debug_remove_watchpoint(&mut self, id: u64) -> bool {
        self.debug.remove_watchpoint(id)
    }

    pub(super) fn debug_evaluate(&mut self, expression: &str) -> std::result::Result<(), String> {
        let expression = debug::inspect::validate_expression(expression)?;
        let Some(session) = &self.debug.session else {
            return Err("Stop the debuggee before evaluating expressions.".into());
        };
        if !session.active() || !self.debug.state.is_stopped() {
            return Err("Stop the debuggee before evaluating expressions.".into());
        }
        if !session.evaluate(expression) {
            return Err("The debug session is not running.".into());
        }
        self.debug.inspect_error = None;
        Ok(())
    }

    pub(super) fn debug_read_memory(
        &mut self,
        target: &str,
        bytes: usize,
    ) -> std::result::Result<(), String> {
        let target = debug::inspect::validate_memory_target(target)?;
        let bytes = debug::inspect::validate_memory_bytes(bytes)?;
        let Some(session) = &self.debug.session else {
            return Err("Stop the debuggee before reading memory.".into());
        };
        if !session.active() || !self.debug.state.is_stopped() {
            return Err("Stop the debuggee before reading memory.".into());
        }
        if !session.read_memory(target, bytes) {
            return Err("The debug session is not running.".into());
        }
        self.debug.inspect_error = None;
        Ok(())
    }

    pub(super) fn debug_select_thread(&mut self, thread_id: u32) -> bool {
        let Some(session) = &self.debug.session else {
            return false;
        };
        if !session.active() || !self.debug.state.is_stopped() {
            return false;
        }
        session.select_location(thread_id, 0)
    }

    pub(super) fn debug_select_frame(&mut self, frame_index: usize) -> bool {
        let Some(session) = &self.debug.session else {
            return false;
        };
        if !session.active() || !self.debug.state.is_stopped() {
            return false;
        }
        let thread_id = self.debug.state.stop().map_or(0, |stop| stop.thread.id);
        session.select_location(thread_id, frame_index)
    }

    /// Scriptable command entry used by the panel and tests. Commands that do
    /// not match the current session state are rejected deterministically.
    pub(super) fn debug_command(&mut self, command: DebugCommand) -> bool {
        let Some(session) = &self.debug.session else {
            return false;
        };
        if !session.active() {
            return false;
        }
        let allowed = match command {
            DebugCommand::Continue
            | DebugCommand::StepOver
            | DebugCommand::StepInto
            | DebugCommand::StepOut => self.debug.state.is_stopped(),
            DebugCommand::Pause => self.debug.state.is_running(),
            DebugCommand::Terminate => true,
        };
        if !allowed {
            return false;
        }
        if command == DebugCommand::Terminate {
            self.stop_debug();
            return true;
        }
        session.command(command)
    }

    pub(super) fn revalidate_debug_breakpoints(&mut self) {
        if let Some(source) = &self.source {
            let removed = self.debug.retain_valid_breakpoints(source);
            if removed > 0 {
                self.debug.input_error = Some(format!(
                    "Removed {removed} breakpoint(s) that no longer match a source line."
                ));
            }
        }
    }

    pub(super) fn mark_debug_stale(&mut self) {
        if self.debug.session_active() {
            self.debug.stale = true;
        }
    }

    pub(super) fn draw_debug_panel(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        debug_panel::draw(self, ui, rect);
    }
}

/// Sleep helper for view tests waiting on the session worker.
#[cfg(test)]
pub(super) fn wait_until(mut check: impl FnMut() -> bool) -> bool {
    // Real LLDB/debugserver startup can exceed 6 s when the host runs heavy
    // external builds (high load average); assertions on the reached state stay identical.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < deadline {
        if check() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    check()
}
