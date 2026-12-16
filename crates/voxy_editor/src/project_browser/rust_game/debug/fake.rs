//! Scripted debugger backend used by unit and view tests. It never spawns a
//! process; commands and events are deterministic.
use super::{
    BackendEvent, Breakpoint, DebugBackend, DebugCommand, DebugOutput, DebugState, DebugStop,
    InspectValue, LaunchSpec, MemoryDump, Watchpoint,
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
    pub(crate) watchpoints_added: Vec<Watchpoint>,
    pub(crate) watchpoints_removed: Vec<u64>,
    pub(crate) evaluations: Vec<String>,
    pub(crate) memory_reads: Vec<(String, usize)>,
    pub(crate) selections: Vec<(u32, usize)>,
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
    pub(crate) set_breakpoints_error_after: Option<usize>,
    pub(crate) breakpoints_calls: usize,
    pub(crate) launch_delay: Option<Duration>,
    pub(crate) breakpoints_delay: Option<Duration>,
    pub(crate) breakpoints_started: Arc<AtomicBool>,
    pub(crate) command_delay: Option<Duration>,
    pub(crate) watchpoint_error: Option<String>,
    pub(crate) remove_watchpoint_error: Option<String>,
    pub(crate) eval_error: Option<String>,
    pub(crate) eval_value: Option<InspectValue>,
    pub(crate) memory_error: Option<String>,
    pub(crate) memory_dump: Option<MemoryDump>,
    pub(crate) select_error: Option<String>,
    pub(crate) select_stop: Option<DebugStop>,
    /// Optional ordered selection results; each `select_location` pops one
    /// before falling back to `select_stop`.
    pub(crate) select_stops: VecDeque<DebugStop>,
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
            set_breakpoints_error_after: None,
            breakpoints_calls: 0,
            launch_delay: None,
            breakpoints_delay: None,
            breakpoints_started: Arc::new(AtomicBool::new(false)),
            command_delay: None,
            watchpoint_error: None,
            remove_watchpoint_error: None,
            eval_error: None,
            eval_value: None,
            memory_error: None,
            memory_dump: None,
            select_error: None,
            select_stop: None,
            select_stops: VecDeque::new(),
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

    /// Fails breakpoint synchronization exactly once, on call `calls + 1`.
    pub(crate) fn set_breakpoints_error_after(mut self, calls: usize, error: &str) -> Self {
        self.set_breakpoints_error = Some(error.to_owned());
        self.set_breakpoints_error_after = Some(calls);
        self
    }

    pub(crate) fn launch_delay(mut self, delay: Duration) -> Self {
        self.launch_delay = Some(delay);
        self
    }

    pub(crate) fn breakpoints_delay(mut self, delay: Duration) -> Self {
        self.breakpoints_delay = Some(delay);
        self
    }

    pub(crate) fn breakpoints_started(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.breakpoints_started)
    }

    pub(crate) fn command_delay(mut self, delay: Duration) -> Self {
        self.command_delay = Some(delay);
        self
    }

    pub(crate) fn watchpoint_error(mut self, error: &str) -> Self {
        self.watchpoint_error = Some(error.to_owned());
        self
    }

    pub(crate) fn eval_error(mut self, error: &str) -> Self {
        self.eval_error = Some(error.to_owned());
        self
    }

    pub(crate) fn eval_value(mut self, value: InspectValue) -> Self {
        self.eval_value = Some(value);
        self
    }

    pub(crate) fn memory_dump(mut self, dump: MemoryDump) -> Self {
        self.memory_dump = Some(dump);
        self
    }

    pub(crate) fn memory_error(mut self, error: &str) -> Self {
        self.memory_error = Some(error.to_owned());
        self
    }

    pub(crate) fn select_stop(mut self, stop: DebugStop) -> Self {
        self.select_stop = Some(stop);
        self
    }

    pub(crate) fn select_stops(mut self, stops: impl IntoIterator<Item = DebugStop>) -> Self {
        self.select_stops = stops.into_iter().collect();
        self
    }

    pub(crate) fn select_error(mut self, error: &str) -> Self {
        self.select_error = Some(error.to_owned());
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
        self.breakpoints_started.store(true, Ordering::Release);
        if let Some(delay) = self.breakpoints_delay {
            std::thread::sleep(delay);
        }
        self.breakpoints_calls += 1;
        if let Some(error) = &self.set_breakpoints_error
            && self
                .set_breakpoints_error_after
                .is_none_or(|calls| self.breakpoints_calls == calls + 1)
        {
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
        if let Some(delay) = self.launch_delay {
            std::thread::sleep(delay);
        }
        if let Some(error) = &self.launch_error {
            return Err(error.clone());
        }
        self.events.extend(std::mem::take(&mut self.launch_events));
        Ok(())
    }

    fn command(&mut self, command: DebugCommand) -> Result<(), String> {
        if let Some(delay) = self.command_delay {
            std::thread::sleep(delay);
        }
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

    fn add_watchpoint(&mut self, watchpoint: &Watchpoint) -> Result<(), String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .watchpoints_added
            .push(watchpoint.clone());
        if let Some(error) = &self.watchpoint_error {
            return Err(error.clone());
        }
        Ok(())
    }

    fn remove_watchpoint(&mut self, id: u64) -> Result<(), String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .watchpoints_removed
            .push(id);
        if let Some(error) = &self.remove_watchpoint_error {
            return Err(error.clone());
        }
        Ok(())
    }

    fn evaluate(&mut self, expression: &str) -> Result<InspectValue, String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .evaluations
            .push(expression.to_owned());
        if let Some(error) = &self.eval_error {
            return Err(error.clone());
        }
        Ok(self.eval_value.clone().unwrap_or(InspectValue {
            type_name: "int".into(),
            value: "6".into(),
        }))
    }

    fn read_memory(&mut self, target: &str, bytes: usize) -> Result<MemoryDump, String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .memory_reads
            .push((target.to_owned(), bytes));
        if let Some(error) = &self.memory_error {
            return Err(error.clone());
        }
        Ok(self.memory_dump.clone().unwrap_or(MemoryDump {
            address: 0x1000,
            bytes: vec![0x19, 0, 0, 0, 1, 2, 3, 4],
        }))
    }

    fn select_location(&mut self, thread_id: u32, frame_index: usize) -> Result<DebugStop, String> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .selections
            .push((thread_id, frame_index));
        if let Some(error) = &self.select_error {
            return Err(error.clone());
        }
        if let Some(stop) = self.select_stops.pop_front() {
            return Ok(stop);
        }
        self.select_stop
            .clone()
            .ok_or_else(|| "no scripted selection result".to_owned())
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
