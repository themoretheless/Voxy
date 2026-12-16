//! Crate-level scriptable facade for the Rust game debugger.
//!
//! The Rust game workspace is a separate native project-browser screen, not
//! part of the MCP/headless `App` state, so there is no safe place to attach an
//! `editor_debug_*` tool without building a new desktop-command transport and
//! bypassing the trust modal that gates Cargo runs. These `pub(crate)` methods
//! on `RustGame` expose read/control access to crate code and tests instead.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "crate-level scriptable debugger API; exercised by tests and available to crate callers"
    )
)]
use super::RustGame;
use super::debug::{
    self, DebugCommand, DebugState, DebuggerBreakpoint, DebuggerFrame, DebuggerSnapshot,
    DebuggerThread, DebuggerWatchpoint,
};

impl RustGame {
    /// Reaps worker state and refreshes the snapshot; mirrors one UI frame's
    /// `poll_debug` for scriptable callers.
    pub(crate) fn debugger_poll(&mut self) {
        self.poll_debug();
    }

    pub(crate) fn debugger_snapshot(&self) -> DebuggerSnapshot {
        let state = &self.debug.state;
        let stop = state.stop();
        let mut threads = Vec::new();
        let mut frames = Vec::new();
        let mut locals = Vec::new();
        if let Some(stop) = stop {
            for thread in stop.thread_list() {
                threads.push(DebuggerThread {
                    id: thread.id,
                    name: thread.name,
                    selected: thread.id == stop.thread.id,
                });
            }
            for frame in &stop.frames {
                frames.push(DebuggerFrame {
                    index: frame.index,
                    location: frame.location().unwrap_or_default(),
                    function: frame.function.clone(),
                    selected: frame.index == stop.selected_frame,
                });
            }
            for local in &stop.locals {
                let type_name = if local.type_name.is_empty() {
                    String::new()
                } else {
                    format!(": {}", local.type_name)
                };
                locals.push(format!(
                    "{}{}{} = {}",
                    if local.argument { "arg " } else { "let " },
                    local.name,
                    type_name,
                    local.value
                ));
            }
        }
        DebuggerSnapshot {
            state: state.label(),
            running: state.is_running(),
            stopped: state.is_stopped(),
            starting: matches!(state, DebugState::Starting | DebugState::Building),
            stopping: matches!(state, DebugState::Stopping) || self.debug.stopping_active(),
            location: stop.and_then(debug::DebugStop::location),
            reason: stop.map(|stop| stop.reason.label().to_owned()),
            threads,
            frames,
            locals,
            breakpoints: self
                .debug
                .breakpoints
                .iter()
                .map(|breakpoint| DebuggerBreakpoint {
                    id: breakpoint.id,
                    spec: breakpoint.label(),
                    condition: breakpoint.condition.clone(),
                })
                .collect(),
            watchpoints: self
                .debug
                .watchpoints
                .iter()
                .map(|watchpoint| DebuggerWatchpoint {
                    id: watchpoint.id,
                    target: watchpoint.target.clone(),
                    size: watchpoint.size,
                })
                .collect(),
            stdout: self.debug.output.stdout.clone(),
            stderr: self.debug.output.stderr.clone(),
            notice: self.debug.notice.clone().or_else(|| {
                stop.and_then(|stop| {
                    stop.condition_error
                        .as_ref()
                        .map(|error| format!("Breakpoint condition error: {error}"))
                })
            }),
            inspect: self
                .debug
                .inspect
                .as_ref()
                .map(|inspect| inspect.lines().join("\n")),
        }
    }

    pub(crate) fn debugger_add_breakpoint(
        &mut self,
        spec: &str,
        condition: Option<&str>,
    ) -> Result<u64, String> {
        let (rel, line) = {
            let source = self.source.as_ref().ok_or("Choose a Rust game first.")?;
            debug::parse_breakpoint_spec(source, spec)?
        };
        self.debug_add_breakpoint_with_condition(&rel, line, condition)
    }

    pub(crate) fn debugger_remove_breakpoint(&mut self, id: u64) -> bool {
        self.debug_remove_breakpoint(id)
    }

    pub(crate) fn debugger_set_breakpoint_condition(
        &mut self,
        id: u64,
        condition: Option<&str>,
    ) -> Result<bool, String> {
        self.debug_set_breakpoint_condition(id, condition)
    }

    pub(crate) fn debugger_add_watchpoint(
        &mut self,
        target: &str,
        size: u8,
    ) -> Result<u64, String> {
        self.debug_add_watchpoint(target, size)
    }

    pub(crate) fn debugger_remove_watchpoint(&mut self, id: u64) -> bool {
        self.debug_remove_watchpoint(id)
    }

    /// Maps `continue`, `pause`, `step_over`, `step_into`, `step_out` and
    /// `stop` to the active session's command gate.
    pub(crate) fn debugger_command(&mut self, command: &str) -> bool {
        let mapped = match command.trim().to_ascii_lowercase().as_str() {
            "continue" | "resume" => DebugCommand::Continue,
            "pause" | "interrupt" => DebugCommand::Pause,
            "step_over" | "next" => DebugCommand::StepOver,
            "step_into" | "step" => DebugCommand::StepInto,
            "step_out" | "finish" => DebugCommand::StepOut,
            "stop" | "terminate" => DebugCommand::Terminate,
            _ => return false,
        };
        self.debug_command(mapped)
    }

    pub(crate) fn debugger_evaluate(&mut self, expression: &str) -> Result<(), String> {
        self.debug_evaluate(expression)
    }

    pub(crate) fn debugger_read_memory(
        &mut self,
        target: &str,
        bytes: usize,
    ) -> Result<(), String> {
        self.debug_read_memory(target, bytes)
    }

    pub(crate) fn debugger_select_thread(&mut self, thread_id: u32) -> bool {
        self.debug_select_thread(thread_id)
    }

    pub(crate) fn debugger_select_frame(&mut self, frame_index: usize) -> bool {
        self.debug_select_frame(frame_index)
    }
}
