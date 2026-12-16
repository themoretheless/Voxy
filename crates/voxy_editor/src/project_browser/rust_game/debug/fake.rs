//! Scripted debugger backend used by unit and view tests. It never spawns a
//! process; commands and events are deterministic.
use super::{
    BackendEvent, Breakpoint, DebugBackend, DebugCommand, DebugOutput, DebugState, LaunchSpec,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

type Log = Arc<Mutex<FakeLog>>;

#[derive(Default)]
pub(crate) struct FakeLog {
    pub(crate) launch: Option<LaunchSpec>,
    pub(crate) breakpoints: Vec<Vec<Breakpoint>>,
    pub(crate) commands: Vec<DebugCommand>,
    pub(crate) shutdown: bool,
}

pub(crate) struct FakeBackend {
    pub(crate) launch_error: Option<String>,
    pub(crate) launch_events: VecDeque<BackendEvent>,
    /// Event batches appended when the corresponding command arrives; the last
    /// batch repeats when more commands arrive.
    pub(crate) command_events: VecDeque<Vec<BackendEvent>>,
    pub(crate) events: VecDeque<BackendEvent>,
    pub(crate) output: DebugOutput,
    pub(crate) log: Log,
    pub(crate) shutdown_flag: Arc<AtomicBool>,
    /// When true, `poll` never produces events (simulates an unresponsive or
    /// failed debugger launch).
    pub(crate) silent: bool,
    pub(crate) set_breakpoints_error: Option<String>,
}

impl Default for FakeBackend {
    fn default() -> Self {
        Self {
            launch_error: None,
            launch_events: VecDeque::new(),
            command_events: VecDeque::new(),
            events: VecDeque::new(),
            output: DebugOutput::default(),
            log: Arc::new(Mutex::new(FakeLog::default())),
            shutdown_flag: Arc::new(AtomicBool::new(false)),
            silent: false,
            set_breakpoints_error: None,
        }
    }
}

impl FakeBackend {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn events(mut self, events: impl IntoIterator<Item = BackendEvent>) -> Self {
        self.launch_events = events.into_iter().collect();
        self
    }

    pub(crate) fn on_command(mut self, events: impl IntoIterator<Item = BackendEvent>) -> Self {
        self.command_events.push_back(events.into_iter().collect());
        self
    }

    pub(crate) fn output(mut self, output: DebugOutput) -> Self {
        self.output = output;
        self
    }

    pub(crate) fn launch_error(mut self, error: &str) -> Self {
        self.launch_error = Some(error.to_owned());
        self
    }

    pub(crate) fn silent(mut self) -> Self {
        self.silent = true;
        self
    }

    pub(crate) fn log(&self) -> Log {
        Arc::clone(&self.log)
    }

    pub(crate) fn shutdown_seen(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.shutdown_flag)
    }

    fn push_command_events(&mut self, command: DebugCommand) {
        if let Some(events) = self.command_events.pop_front() {
            self.events.extend(events);
        } else if matches!(command, DebugCommand::Continue) {
            self.events.push_back(BackendEvent::Running);
        }
    }
}

impl DebugBackend for FakeBackend {
    fn set_breakpoints(&mut self, breakpoints: &[Breakpoint]) -> Result<(), String> {
        if let Some(error) = &self.set_breakpoints_error {
            return Err(error.clone());
        }
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .breakpoints
            .push(breakpoints.to_vec());
        Ok(())
    }

    fn launch(&mut self, spec: &LaunchSpec) -> Result<(), String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .launch = Some(spec.clone());
        if let Some(error) = &self.launch_error {
            return Err(error.clone());
        }
        self.events.extend(std::mem::take(&mut self.launch_events));
        Ok(())
    }

    fn command(&mut self, command: DebugCommand) -> Result<(), String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .commands
            .push(command);
        self.push_command_events(command);
        Ok(())
    }

    fn poll(&mut self, timeout: Duration) -> Result<Option<BackendEvent>, String> {
        if self.silent {
            std::thread::sleep(timeout.min(Duration::from_millis(5)));
            return Ok(None);
        }
        if let Some(event) = self.events.pop_front() {
            return Ok(Some(event));
        }
        std::thread::sleep(timeout.min(Duration::from_millis(2)));
        Ok(None)
    }

    fn drain_output(&mut self) -> DebugOutput {
        self.output.clone()
    }

    fn shutdown(&mut self) {
        self.shutdown_flag.store(true, Ordering::Release);
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .shutdown = true;
    }
}

/// Waits until a `DebugSession` snapshot satisfies `predicate` or the timeout
/// expires; returns the last snapshot for assertions.
pub(crate) fn wait_for_state(
    session: &super::DebugSession,
    timeout: Duration,
    mut predicate: impl FnMut(&DebugState) -> bool,
) -> super::DebugSnapshot {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let snapshot = session.snapshot();
        if predicate(&snapshot.state) || !snapshot.active || std::time::Instant::now() >= deadline {
            return snapshot;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
