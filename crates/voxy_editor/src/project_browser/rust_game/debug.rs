//! Source-line debugging model, backend boundary and session worker for the
//! Rust host-game workspace.
//!
//! The UI never talks to a debugger process directly. `DebugSession` owns a
//! worker thread which forwards commands to a `DebugBackend` (LLDB on macOS,
//! GDB on Linux when available) and publishes a bounded snapshot. Unit tests
//! drive the same session with a scripted fake backend; the LLDB adapter and
//! its Python driver live in [`lldb`], the GDB/MI adapter in [`gdb`].
use super::source::Source;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[cfg(test)]
pub(crate) mod fake;
mod gdb;
pub(crate) mod inspect;
mod kill;
pub(super) mod lldb;

pub(crate) use inspect::{
    DebuggerBreakpoint, DebuggerFrame, DebuggerSnapshot, DebuggerThread, DebuggerWatchpoint,
};
pub(super) use inspect::{InspectResult, InspectValue, MemoryDump, Notice, Watchpoint};
pub(super) use kill::{KillSwitch, kill_group, kill_pid};

pub(super) const MAX_BREAKPOINTS: usize = 32;
pub(super) const MAX_FRAMES: usize = 32;
pub(super) const MAX_LOCALS: usize = 32;
pub(super) const MAX_THREADS: usize = 32;
pub(super) const MAX_TEXT_CHARS: usize = 200;
pub(super) const MAX_FUNCTION_CHARS: usize = 160;
pub(super) const MAX_LOG_BYTES: usize = 64 * 1024;
pub(super) const MAX_LINE: u32 = 1_000_000;
pub(super) const MAX_WIRE_LINE: usize = 1024 * 1024;
pub(super) const WORKER_TICK: Duration = Duration::from_millis(20);
pub(super) const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const LAUNCH_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const STOP_GRACE: Duration = Duration::from_millis(80);

/// Truncates user-visible text to `max_chars` characters and replaces control
/// characters so terminal-style debugger output cannot corrupt the panel.
pub(super) fn bound_text(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (count, ch) in text.chars().enumerate() {
        if count >= max_chars {
            out.push('…');
            break;
        }
        out.push(if ch.is_control() { ' ' } else { ch });
    }
    out
}

pub(super) fn bound_log(text: &str) -> String {
    bound_text(text, MAX_TEXT_CHARS)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Breakpoint {
    pub id: u64,
    pub rel: String,
    pub line: u32,
    pub condition: Option<String>,
}

impl Breakpoint {
    pub(super) fn label(&self) -> String {
        format!("{}:{}", self.rel, self.line)
    }

    pub(super) fn describe(&self) -> String {
        match &self.condition {
            Some(condition) => format!("{} if {}", self.label(), bound_text(condition, 100)),
            None => self.label(),
        }
    }
}

/// Number of source lines shown by the editor, including a trailing empty line.
pub(super) fn line_count(code: &str) -> u32 {
    let lines = code.lines().count();
    let trailing = usize::from(code.ends_with('\n'));
    (lines + trailing).max(1).min(MAX_LINE as usize) as u32
}

pub(super) fn normalize_breakpoint_rel(source: &Source, file: &str) -> Option<String> {
    let file = file.trim();
    if file.is_empty() || file.chars().any(char::is_control) {
        return None;
    }
    let rel = if file.starts_with("src/") {
        file.to_owned()
    } else {
        format!("src/{file}")
    };
    source
        .files
        .iter()
        .any(|item| item.rel == rel)
        .then_some(rel)
}

/// Validates a project-relative source location against the loaded source set.
pub(super) fn validate_breakpoint(
    source: &Source,
    file: &str,
    line: u32,
) -> Result<(String, u32), String> {
    if line == 0 || line > MAX_LINE {
        return Err("Breakpoint line must be a positive line number.".into());
    }
    let rel = normalize_breakpoint_rel(source, file)
        .ok_or_else(|| format!("Unknown source file {:?}.", file.trim()))?;
    let code = source
        .files
        .iter()
        .find(|item| item.rel == rel)
        .map_or("", |item| item.code.as_str());
    let lines = line_count(code);
    if line > lines {
        return Err(format!(
            "Line {line} is past the end of {rel} ({lines} lines)."
        ));
    }
    Ok((rel, line))
}

/// Parses `file:line` (with or without the `src/` prefix) into a validated
/// project-relative breakpoint location.
pub(super) fn parse_breakpoint_spec(source: &Source, spec: &str) -> Result<(String, u32), String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Err("Enter a breakpoint as file:line, for example src/main.rs:42.".into());
    }
    let Some((file, line)) = spec.rsplit_once(':') else {
        return Err("Enter a breakpoint as file:line, for example src/main.rs:42.".into());
    };
    let line: u32 = line
        .trim()
        .parse()
        .map_err(|_| "Breakpoint line must be a positive number.".to_owned())?;
    validate_breakpoint(source, file, line)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum StopReason {
    Entry,
    Breakpoint,
    Watchpoint,
    Step,
    Pause,
    Signal,
    Exception,
    #[default]
    Other,
}

impl StopReason {
    pub(super) fn parse(text: &str) -> Self {
        match text {
            "entry" => Self::Entry,
            "breakpoint" => Self::Breakpoint,
            "watchpoint" => Self::Watchpoint,
            "step" => Self::Step,
            "pause" => Self::Pause,
            "signal" => Self::Signal,
            "exception" => Self::Exception,
            _ => Self::Other,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Breakpoint => "breakpoint",
            Self::Watchpoint => "watchpoint",
            Self::Step => "step",
            Self::Pause => "paused",
            Self::Signal => "signal",
            Self::Exception => "exception",
            Self::Other => "stopped",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct ThreadInfo {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct StackFrame {
    pub index: usize,
    pub function: String,
    pub file: Option<String>,
    pub line: Option<u32>,
}

impl StackFrame {
    pub(super) fn location(&self) -> Option<String> {
        let file = self.file.as_deref()?;
        Some(match self.line {
            Some(line) => format!("{file}:{line}"),
            None => file.to_owned(),
        })
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct DebugValue {
    pub name: String,
    pub type_name: String,
    pub value: String,
    pub argument: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct DebugStop {
    pub reason: StopReason,
    pub thread: ThreadInfo,
    pub threads: Vec<ThreadInfo>,
    pub threads_truncated: bool,
    pub selected_frame: usize,
    pub frames: Vec<StackFrame>,
    pub locals: Vec<DebugValue>,
    pub frames_truncated: bool,
    pub locals_truncated: bool,
    pub breakpoint: Option<u64>,
    pub watchpoint: Option<u64>,
    pub watch_value: Option<String>,
    pub condition_error: Option<String>,
}

impl DebugStop {
    pub(super) fn location(&self) -> Option<String> {
        self.frames
            .get(self.selected_frame.min(self.frames.len().saturating_sub(1)))
            .and_then(StackFrame::location)
    }

    pub(super) fn thread_list(&self) -> Vec<ThreadInfo> {
        if self.threads.is_empty() {
            if self.thread.id == 0 && self.thread.name.is_empty() {
                return Vec::new();
            }
            return vec![self.thread.clone()];
        }
        self.threads.clone()
    }

    pub(super) fn summary(&self) -> String {
        let reason = self.reason.label();
        match self.location() {
            Some(location) => format!("{reason} at {location}"),
            None => reason.to_owned(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct DebugOutput {
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
}

impl DebugOutput {
    #[cfg(test)]
    pub(super) fn append(&mut self, stdout: &[u8], stderr: &[u8]) {
        append_log(&mut self.stdout, &mut self.stdout_truncated, stdout);
        append_log(&mut self.stderr, &mut self.stderr_truncated, stderr);
    }
}

fn append_log(target: &mut String, truncated: &mut bool, chunk: &[u8]) {
    if chunk.is_empty() {
        return;
    }
    target.push_str(&String::from_utf8_lossy(chunk));
    if target.len() > MAX_LOG_BYTES {
        let mut cut = target.len() - MAX_LOG_BYTES;
        while cut < target.len() && !target.is_char_boundary(cut) {
            cut += 1;
        }
        target.drain(..cut);
        *truncated = true;
    }
}

/// Bounded capture of a debuggee's stdout/stderr redirected to files by the
/// backend. Only newly appended bytes are read, keeping the tail of each log.
pub(super) struct OutputFiles {
    stdout: PathBuf,
    stderr: PathBuf,
    stdout_offset: u64,
    stderr_offset: u64,
    pub(super) output: DebugOutput,
}

impl OutputFiles {
    pub(super) fn new(dir: &Path) -> std::io::Result<Self> {
        let stdout = dir.join("debug-stdout.log");
        let stderr = dir.join("debug-stderr.log");
        fs::File::create(&stdout)?;
        fs::File::create(&stderr)?;
        Ok(Self {
            stdout,
            stderr,
            stdout_offset: 0,
            stderr_offset: 0,
            output: DebugOutput::default(),
        })
    }

    pub(super) fn stdout_path(&self) -> &Path {
        &self.stdout
    }

    pub(super) fn stderr_path(&self) -> &Path {
        &self.stderr
    }

    pub(super) fn drain(&mut self) -> DebugOutput {
        drain_file(
            &self.stdout,
            &mut self.stdout_offset,
            &mut self.output.stdout,
            &mut self.output.stdout_truncated,
        );
        drain_file(
            &self.stderr,
            &mut self.stderr_offset,
            &mut self.output.stderr,
            &mut self.output.stderr_truncated,
        );
        self.output.clone()
    }
}

fn drain_file(path: &Path, offset: &mut u64, sink: &mut String, truncated: &mut bool) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    let len = meta.len();
    if len < *offset {
        *offset = 0;
    }
    if len == *offset {
        return;
    }
    // Read at most two bounded chunks per drain so a noisy program cannot
    // stall the UI thread; the next poll continues where this one stopped.
    for _ in 0..2 {
        let len = fs::metadata(path).map_or(0, |meta| meta.len());
        let mut start = *offset;
        if len > start.saturating_add(MAX_LOG_BYTES as u64) {
            start = len - MAX_LOG_BYTES as u64;
            *truncated = true;
        }
        if start >= len {
            break;
        }
        let Ok(mut file) = fs::File::open(path) else {
            break;
        };
        if file.seek(SeekFrom::Start(start)).is_err() {
            break;
        }
        let mut buffer = vec![0u8; MAX_LOG_BYTES.min((len - start) as usize)];
        let Ok(read) = file.read(&mut buffer) else {
            break;
        };
        if read == 0 {
            break;
        }
        *offset = start + read as u64;
        append_log(sink, truncated, &buffer[..read]);
        if *offset >= len {
            break;
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) enum DebugState {
    #[default]
    Idle,
    Building,
    Starting,
    Running,
    Stopping,
    Stopped(DebugStop),
    Crashed(DebugStop),
    Exited {
        code: Option<i32>,
        success: bool,
    },
    Terminated,
    Error(String),
}

impl DebugState {
    pub(super) fn is_stopped(&self) -> bool {
        matches!(self, Self::Stopped(_))
    }

    pub(super) fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }

    pub(super) fn stop(&self) -> Option<&DebugStop> {
        match self {
            Self::Stopped(stop) | Self::Crashed(stop) => Some(stop),
            _ => None,
        }
    }

    pub(super) fn label(&self) -> String {
        match self {
            Self::Idle => "Idle".into(),
            Self::Building => "Building debug host-game…".into(),
            Self::Starting => "Starting debugger…".into(),
            Self::Running => "Running".into(),
            Self::Stopping => "Stopping debugger…".into(),
            Self::Stopped(stop) => match stop.location() {
                Some(location) => format!("{} at {location}", stop.reason.label()),
                None => stop.reason.label().to_owned(),
            },
            Self::Crashed(stop) => match stop.location() {
                Some(location) => format!("crashed at {location}"),
                None => "crashed".into(),
            },
            Self::Exited { code, success } => {
                let status =
                    code.map_or_else(|| "no status".to_owned(), |code| format!("code {code}"));
                if *success {
                    format!("Exited ({status})")
                } else {
                    format!("Exited with error ({status})")
                }
            }
            Self::Terminated => "Terminated".into(),
            Self::Error(error) => format!("Error: {error}"),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct DebugSnapshot {
    pub state: DebugState,
    pub output: DebugOutput,
    pub active: bool,
    pub notice: Option<Notice>,
    pub inspect: Option<InspectResult>,
}

#[derive(Clone, Debug)]
pub(super) struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub stop_at_entry: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DebugCommand {
    Continue,
    Pause,
    StepOver,
    StepInto,
    StepOut,
    Terminate,
}

#[derive(Clone, Debug)]
pub(super) enum BackendEvent {
    Running,
    Stopped(DebugStop),
    Crashed(DebugStop),
    Exited { code: Option<i32>, success: bool },
    Notice(String),
    Error(String),
}

/// Boundary between the session worker and a concrete debugger. Implementations
/// must be bounded, deterministic in their parsing, and never leave child
/// processes behind when `shutdown` returns.
pub(super) trait DebugBackend: Send {
    fn set_breakpoints(&mut self, breakpoints: &[Breakpoint]) -> Result<(), String>;
    fn launch(&mut self, spec: &LaunchSpec) -> Result<(), String>;
    fn command(&mut self, command: DebugCommand) -> Result<(), String>;
    fn poll(&mut self, timeout: Duration) -> Result<Option<BackendEvent>, String>;
    fn drain_output(&mut self) -> DebugOutput;
    fn shutdown(&mut self);

    fn attach_kill_switch(&mut self, _switch: Arc<KillSwitch>) {}

    fn add_watchpoint(&mut self, _watchpoint: &Watchpoint) -> Result<(), String> {
        Err("Data watchpoints are not supported by this debugger.".into())
    }

    fn remove_watchpoint(&mut self, _id: u64) -> Result<(), String> {
        Err("Data watchpoints are not supported by this debugger.".into())
    }

    fn evaluate(&mut self, _expression: &str) -> Result<InspectValue, String> {
        Err("Expression evaluation is not supported by this debugger.".into())
    }

    fn read_memory(&mut self, _target: &str, _bytes: usize) -> Result<MemoryDump, String> {
        Err("Memory reads are not supported by this debugger.".into())
    }

    fn select_location(
        &mut self,
        _thread_id: u32,
        _frame_index: usize,
    ) -> Result<DebugStop, String> {
        Err("Thread/frame selection is not supported by this debugger.".into())
    }
}

fn platform_backend(
    program: &Path,
    root: &Path,
    kill: Arc<KillSwitch>,
) -> Result<Box<dyn DebugBackend>, String> {
    let prefer_gdb = std::env::var_os("VOXY_DEBUG_BACKEND").is_some_and(|value| value == "gdb");
    if prefer_gdb && gdb::available() {
        return gdb::GdbBackend::new_with_kill(program, root, kill)
            .map(|backend| Box::new(backend) as Box<dyn DebugBackend>);
    }
    #[cfg(target_os = "macos")]
    {
        lldb::LldbBackend::new_with_kill(program, root, kill)
            .map(|backend| Box::new(backend) as Box<dyn DebugBackend>)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if gdb::available() {
            gdb::GdbBackend::new_with_kill(program, root, kill)
                .map(|backend| Box::new(backend) as Box<dyn DebugBackend>)
        } else {
            lldb::LldbBackend::new_with_kill(program, root, kill)
                .map(|backend| Box::new(backend) as Box<dyn DebugBackend>)
        }
    }
}

/// Open a debugger backend for the current platform (LLDB on macOS; GDB/MI on
/// Linux when `gdb` is installed, otherwise LLDB if present).
pub(super) fn open_backend(
    program: &Path,
    root: &Path,
    kill: Arc<KillSwitch>,
) -> Result<Box<dyn DebugBackend>, String> {
    if !program.is_file() {
        return Err(format!("Debug executable not found: {}", program.display()));
    }
    platform_backend(program, root, kill)
}

enum DebugRequest {
    SetBreakpoints(Vec<Breakpoint>),
    Command(DebugCommand),
    Terminate,
    AddWatchpoint(Watchpoint),
    RemoveWatchpoint(u64),
    Evaluate(String),
    ReadMemory { target: String, bytes: usize },
    SelectLocation { thread_id: u32, frame_index: usize },
}

struct Shared {
    state: DebugState,
    output: DebugOutput,
    active: bool,
    notice: Option<Notice>,
    inspect: Option<InspectResult>,
}

fn snapshot_of(shared: &Arc<Mutex<Shared>>) -> DebugSnapshot {
    let state = shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    DebugSnapshot {
        state: state.state.clone(),
        output: state.output.clone(),
        active: state.active,
        notice: state.notice.clone(),
        inspect: state.inspect.clone(),
    }
}

/// Handle to a detached session worker after a bounded stop timed out; a
/// reaper thread joins the worker while the UI keeps polling this handle.
pub(super) struct DetachedSession {
    shared: Arc<Mutex<Shared>>,
}

impl DetachedSession {
    pub(super) fn snapshot(&self) -> DebugSnapshot {
        snapshot_of(&self.shared)
    }
}

/// UI-facing handle to a running debug session worker.
pub(super) struct DebugSession {
    shared: Arc<Mutex<Shared>>,
    requests: Sender<DebugRequest>,
    worker: Option<JoinHandle<()>>,
    kill: Arc<KillSwitch>,
}

impl DebugSession {
    pub(super) fn start(
        spec: LaunchSpec,
        breakpoints: Vec<Breakpoint>,
        backend: Box<dyn DebugBackend>,
    ) -> Self {
        Self::spawn(spec, breakpoints, move |_kill| Ok(backend))
    }

    /// Spawns the worker without creating the backend on the caller's thread.
    /// Startup (LLDB/GDB process creation and handshake) happens off the UI
    /// thread; failures surface as the session's `Error` state. The factory
    /// receives the kill switch so a hung startup process can be cancelled by
    /// `stop_debug` after the bounded grace period.
    pub(super) fn start_lazy(
        spec: LaunchSpec,
        breakpoints: Vec<Breakpoint>,
        factory: impl FnOnce(Arc<KillSwitch>) -> Result<Box<dyn DebugBackend>, String> + Send + 'static,
    ) -> Self {
        Self::spawn(spec, breakpoints, factory)
    }

    fn spawn(
        spec: LaunchSpec,
        breakpoints: Vec<Breakpoint>,
        factory: impl FnOnce(Arc<KillSwitch>) -> Result<Box<dyn DebugBackend>, String> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            state: DebugState::Starting,
            output: DebugOutput::default(),
            active: true,
            notice: None,
            inspect: None,
        }));
        let (requests, receiver) = mpsc::channel();
        let worker_shared = Arc::clone(&shared);
        let kill = Arc::new(KillSwitch::default());
        let worker_kill = Arc::clone(&kill);
        let worker = thread::Builder::new()
            .name("voxy-rust-debug".into())
            .spawn(move || {
                run_worker(
                    factory,
                    spec,
                    breakpoints,
                    receiver,
                    worker_shared,
                    worker_kill,
                );
            })
            .ok();
        if worker.is_none() {
            let mut state = shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.state = DebugState::Error("Cannot start the debug session worker.".into());
            state.active = false;
        }
        Self {
            shared,
            requests,
            worker,
            kill,
        }
    }

    pub(super) fn snapshot(&self) -> DebugSnapshot {
        snapshot_of(&self.shared)
    }

    pub(super) fn active(&self) -> bool {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active
    }

    pub(super) fn set_breakpoints(&self, breakpoints: Vec<Breakpoint>) -> bool {
        self.requests
            .send(DebugRequest::SetBreakpoints(breakpoints))
            .is_ok()
    }

    pub(super) fn command(&self, command: DebugCommand) -> bool {
        self.requests.send(DebugRequest::Command(command)).is_ok()
    }

    pub(super) fn add_watchpoint(&self, watchpoint: Watchpoint) -> bool {
        self.requests
            .send(DebugRequest::AddWatchpoint(watchpoint))
            .is_ok()
    }

    pub(super) fn remove_watchpoint(&self, id: u64) -> bool {
        self.requests
            .send(DebugRequest::RemoveWatchpoint(id))
            .is_ok()
    }

    pub(super) fn evaluate(&self, expression: String) -> bool {
        self.requests
            .send(DebugRequest::Evaluate(expression))
            .is_ok()
    }

    pub(super) fn read_memory(&self, target: String, bytes: usize) -> bool {
        self.requests
            .send(DebugRequest::ReadMemory { target, bytes })
            .is_ok()
    }

    pub(super) fn select_location(&self, thread_id: u32, frame_index: usize) -> bool {
        self.requests
            .send(DebugRequest::SelectLocation {
                thread_id,
                frame_index,
            })
            .is_ok()
    }

    pub(super) fn finish(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    pub(super) fn request_terminate(&self) -> bool {
        self.requests.send(DebugRequest::Terminate).is_ok()
    }

    /// Waits up to `timeout` for the worker to finish. UI stop paths use a
    /// short grace period and detach on timeout so a hung debugger cannot
    /// freeze the window.
    pub(super) fn wait_inactive(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if !self.active() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(4));
        }
    }

    pub(super) fn kill_now(&self) {
        self.kill.kill_now();
    }

    /// Kills the debugged processes immediately, moves the join handle to a
    /// background reaper and returns a handle for polling the final state.
    pub(super) fn detach(mut self) -> DetachedSession {
        self.kill.kill_now();
        if let Some(worker) = self.worker.take() {
            let _ = thread::Builder::new()
                .name("voxy-rust-debug-reap".into())
                .spawn(move || {
                    let _ = worker.join();
                });
        }
        DetachedSession {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Terminates the debuggee, joins the worker and returns the final state.
    #[cfg(test)]
    pub(super) fn terminate_and_join(&mut self) -> DebugSnapshot {
        let _ = self.requests.send(DebugRequest::Terminate);
        self.finish();
        self.snapshot()
    }
}

impl Drop for DebugSession {
    fn drop(&mut self) {
        if self.worker.is_some() {
            let _ = self.requests.send(DebugRequest::Terminate);
            self.finish();
        }
    }
}

fn run_worker(
    factory: impl FnOnce(Arc<KillSwitch>) -> Result<Box<dyn DebugBackend>, String>,
    spec: LaunchSpec,
    breakpoints: Vec<Breakpoint>,
    receiver: Receiver<DebugRequest>,
    shared: Arc<Mutex<Shared>>,
    kill: Arc<KillSwitch>,
) {
    let mut terminate_requested = false;
    let mut backend: Option<Box<dyn DebugBackend>> = None;
    let outcome = (|| -> Result<(), String> {
        let mut created = factory(Arc::clone(&kill))?;
        created.attach_kill_switch(Arc::clone(&kill));
        backend = Some(created);
        let backend = backend.as_mut().expect("backend created above");
        backend.set_breakpoints(&breakpoints)?;
        set_state(&shared, DebugState::Starting);
        backend.launch(&spec)?;
        loop {
            match receiver.try_recv() {
                Ok(request) => {
                    if handle_request(&mut **backend, request, &shared, &mut terminate_requested) {
                        break;
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    let _ = backend.command(DebugCommand::Terminate);
                    terminate_requested = true;
                    break;
                }
            }
            if terminate_requested {
                let _ = backend.poll(Duration::from_millis(50));
                break;
            }
            match backend.poll(WORKER_TICK) {
                Ok(Some(event)) => {
                    let done = apply_event(&shared, event);
                    refresh_output(&mut **backend, &shared);
                    if done {
                        break;
                    }
                }
                Ok(None) => refresh_output(&mut **backend, &shared),
                Err(error) => {
                    set_state(&shared, DebugState::Error(bound_log(&error)));
                    break;
                }
            }
        }
        Ok(())
    })();
    while let Ok(request) = receiver.try_recv() {
        if matches!(
            request,
            DebugRequest::Terminate | DebugRequest::Command(DebugCommand::Terminate)
        ) {
            terminate_requested = true;
        }
    }
    let output = backend
        .as_mut()
        .map_or_else(DebugOutput::default, |backend| backend.drain_output());
    if let Some(backend) = backend.as_mut() {
        backend.shutdown();
    }
    kill.clear();
    let mut state = shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.output = output;
    if terminate_requested {
        state.state = DebugState::Terminated;
    } else if let Err(error) = outcome {
        state.state = DebugState::Error(bound_log(&error));
    }
    state.active = false;
}

fn handle_request(
    backend: &mut dyn DebugBackend,
    request: DebugRequest,
    shared: &Arc<Mutex<Shared>>,
    terminate_requested: &mut bool,
) -> bool {
    match request {
        DebugRequest::SetBreakpoints(breakpoints) => match backend.set_breakpoints(&breakpoints) {
            Ok(()) => clear_notice(shared),
            Err(error) => set_notice(shared, bound_log(&error), None),
        },
        DebugRequest::Command(DebugCommand::Terminate) => {
            *terminate_requested = true;
            let _ = backend.command(DebugCommand::Terminate);
            return true;
        }
        DebugRequest::Command(command) => match backend.command(command) {
            Ok(()) => clear_notice(shared),
            Err(error) => set_notice(shared, bound_log(&error), None),
        },
        DebugRequest::Terminate => {
            *terminate_requested = true;
            let _ = backend.command(DebugCommand::Terminate);
            return true;
        }
        DebugRequest::AddWatchpoint(watchpoint) => match backend.add_watchpoint(&watchpoint) {
            Ok(()) => clear_notice(shared),
            Err(error) => set_notice(shared, bound_log(&error), Some(watchpoint.id)),
        },
        DebugRequest::RemoveWatchpoint(id) => match backend.remove_watchpoint(id) {
            Ok(()) => clear_notice(shared),
            Err(error) => set_notice(shared, bound_log(&error), None),
        },
        DebugRequest::Evaluate(expression) => match backend.evaluate(&expression) {
            Ok(value) => {
                set_inspect(shared, InspectResult::Value { expression, value });
                clear_notice(shared);
            }
            Err(error) => set_notice(shared, bound_log(&error), None),
        },
        DebugRequest::ReadMemory { target, bytes } => match backend.read_memory(&target, bytes) {
            Ok(dump) => {
                set_inspect(shared, InspectResult::Memory { target, dump });
                clear_notice(shared);
            }
            Err(error) => set_notice(shared, bound_log(&error), None),
        },
        DebugRequest::SelectLocation {
            thread_id,
            frame_index,
        } => {
            let current = shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .state
                .clone();
            let DebugState::Stopped(old) = current else {
                set_notice(
                    shared,
                    "The debuggee is not stopped, so frames cannot be selected.".into(),
                    None,
                );
                return false;
            };
            match backend.select_location(thread_id, frame_index) {
                Ok(mut stop) => {
                    preserve_stop_metadata(&old, &mut stop);
                    set_state(shared, DebugState::Stopped(stop));
                    clear_notice(shared);
                }
                Err(error) => set_notice(shared, bound_log(&error), None),
            }
        }
    }
    false
}

fn preserve_stop_metadata(old: &DebugStop, new: &mut DebugStop) {
    new.reason = old.reason;
    new.breakpoint = old.breakpoint;
    new.watchpoint = old.watchpoint;
    new.watch_value.clone_from(&old.watch_value);
    new.condition_error.clone_from(&old.condition_error);
}

fn apply_event(shared: &Arc<Mutex<Shared>>, event: BackendEvent) -> bool {
    match event {
        BackendEvent::Running => {
            set_state(shared, DebugState::Running);
            false
        }
        BackendEvent::Stopped(stop) => {
            set_state(shared, DebugState::Stopped(stop));
            false
        }
        BackendEvent::Crashed(stop) => {
            set_state(shared, DebugState::Crashed(stop));
            true
        }
        BackendEvent::Exited { code, success } => {
            set_state(shared, DebugState::Exited { code, success });
            true
        }
        BackendEvent::Notice(message) => {
            set_notice(shared, bound_log(&message), None);
            false
        }
        BackendEvent::Error(message) => {
            set_state(shared, DebugState::Error(bound_log(&message)));
            true
        }
    }
}

fn set_state(shared: &Arc<Mutex<Shared>>, state: DebugState) {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .state = state;
}

fn set_notice(shared: &Arc<Mutex<Shared>>, message: String, watchpoint: Option<u64>) {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .notice = Some(Notice {
        message,
        watchpoint,
    });
}

fn clear_notice(shared: &Arc<Mutex<Shared>>) {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .notice = None;
}

fn set_inspect(shared: &Arc<Mutex<Shared>>, inspect: InspectResult) {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .inspect = Some(inspect);
}

fn refresh_output(backend: &mut dyn DebugBackend, shared: &Arc<Mutex<Shared>>) {
    let output = backend.drain_output();
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .output = output;
}

#[derive(Clone, Debug)]
pub(super) struct RawFrame {
    pub function: String,
    pub file: Option<String>,
    pub line: Option<u32>,
}

#[derive(Clone, Debug)]
pub(super) struct RawLocal {
    pub name: String,
    pub type_name: String,
    pub value: String,
    pub argument: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RawStop {
    pub reason: StopReason,
    pub thread_id: u32,
    pub thread_name: String,
    pub threads: Vec<ThreadInfo>,
    pub threads_truncated: bool,
    pub selected_frame: usize,
    pub frames: Vec<RawFrame>,
    pub locals: Vec<RawLocal>,
    pub frames_truncated: bool,
    pub locals_truncated: bool,
    pub breakpoint: Option<u64>,
    pub watchpoint: Option<u64>,
    pub watch_value: Option<String>,
}

/// Maps a debugger-reported absolute path back to a project-relative source
/// path when it lies inside the project root; external frames keep their
/// basename so runtime/library frames stay readable.
pub(super) fn map_source_file(root: &Path, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let path = Path::new(trimmed);
    let root_canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let candidate = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if let Ok(relative) = candidate.strip_prefix(&root_canonical) {
        let text = relative.to_string_lossy().replace('\\', "/");
        if !text.is_empty() {
            return text;
        }
    }
    if let Ok(relative) = path.strip_prefix(root) {
        let text = relative.to_string_lossy().replace('\\', "/");
        if !text.is_empty() {
            return text;
        }
    }
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| trimmed.to_owned())
}

fn normalize_threads(
    raw_threads: Vec<ThreadInfo>,
    raw_truncated: bool,
    thread: &ThreadInfo,
) -> (Vec<ThreadInfo>, bool) {
    let mut truncated = raw_truncated || raw_threads.len() > MAX_THREADS;
    let mut threads: Vec<ThreadInfo> = raw_threads
        .into_iter()
        .take(MAX_THREADS)
        .map(|item| ThreadInfo {
            id: item.id,
            name: bound_text(&item.name, 80),
        })
        .collect();
    if thread.id != 0 || !thread.name.is_empty() {
        if threads.is_empty() {
            threads.push(thread.clone());
        } else if !threads.iter().any(|item| item.id == thread.id) {
            if threads.len() >= MAX_THREADS {
                threads.pop();
                truncated = true;
            }
            threads.insert(0, thread.clone());
        }
    }
    if threads.is_empty() {
        truncated = false;
    }
    (threads, truncated)
}

/// Converts raw debugger data into a bounded, deterministic `DebugStop`.
pub(super) fn normalize_stop(root: &Path, raw: RawStop) -> DebugStop {
    let RawStop {
        reason,
        thread_id,
        thread_name,
        threads: raw_threads,
        threads_truncated: raw_threads_truncated,
        selected_frame: raw_selected_frame,
        frames: raw_frames,
        locals: raw_locals,
        frames_truncated: raw_frames_truncated,
        locals_truncated: raw_locals_truncated,
        breakpoint,
        watchpoint,
        watch_value,
    } = raw;
    let thread = ThreadInfo {
        id: thread_id,
        name: bound_text(&thread_name, 80),
    };
    let (threads, threads_truncated) =
        normalize_threads(raw_threads, raw_threads_truncated, &thread);
    let mut frames = Vec::new();
    let mut frames_truncated = raw_frames_truncated || raw_frames.len() > MAX_FRAMES;
    for (index, frame) in raw_frames.into_iter().take(MAX_FRAMES).enumerate() {
        let file = frame
            .file
            .as_deref()
            .map(|file| map_source_file(root, file))
            .filter(|file| !file.is_empty());
        frames.push(StackFrame {
            index,
            function: bound_text(&frame.function, MAX_FUNCTION_CHARS),
            file,
            line: frame.line.filter(|line| *line > 0),
        });
    }
    if frames.is_empty() {
        frames_truncated = false;
    }
    let selected_frame = if frames.is_empty() {
        0
    } else {
        raw_selected_frame.min(frames.len() - 1)
    };
    let mut locals = Vec::new();
    let mut locals_truncated = raw_locals_truncated || raw_locals.len() > MAX_LOCALS;
    let mut seen = std::collections::BTreeSet::new();
    for local in raw_locals.into_iter().take(MAX_LOCALS) {
        let name = bound_text(local.name.trim(), MAX_TEXT_CHARS);
        if name.is_empty() || !seen.insert((local.argument, name.clone())) {
            continue;
        }
        locals.push(DebugValue {
            name,
            type_name: bound_text(local.type_name.trim(), MAX_TEXT_CHARS),
            value: bound_text(local.value.trim(), MAX_TEXT_CHARS),
            argument: local.argument,
        });
    }
    locals.sort_by(|a, b| {
        (!a.argument)
            .cmp(&(!b.argument))
            .then_with(|| a.name.cmp(&b.name))
    });
    if locals.is_empty() {
        locals_truncated = false;
    }
    DebugStop {
        reason,
        thread,
        threads,
        threads_truncated,
        selected_frame,
        frames,
        locals,
        frames_truncated,
        locals_truncated,
        breakpoint,
        watchpoint,
        watch_value: watch_value.map(|value| bound_text(value.trim(), MAX_TEXT_CHARS)),
        condition_error: None,
    }
}

/// UI and automation state for the debugger inside the Rust game window.
pub(super) struct DebugUi {
    pub open: bool,
    pub session: Option<DebugSession>,
    /// Set when a bounded stop detached from a slow/hung worker; `poll_debug`
    /// reaps it once the reaper reports the worker inactive.
    pub stopping: Option<DetachedSession>,
    pub state: DebugState,
    pub output: DebugOutput,
    pub breakpoints: Vec<Breakpoint>,
    pub next_id: u64,
    pub input: String,
    pub condition_input: String,
    pub input_error: Option<String>,
    pub stale: bool,
    pub cursor_line: u32,
    /// Optional launch arguments override (defaults to `--editor project.voxy`).
    pub launch_args: Option<Vec<String>>,
    pub stop_at_entry: bool,
    pub watchpoints: Vec<Watchpoint>,
    pub watch_next_id: u64,
    pub watch_input: String,
    pub watch_size: u8,
    pub expr_input: String,
    pub memory_input: String,
    pub inspect: Option<InspectResult>,
    /// Backend-side operation error (condition/watchpoint/memory/frame sync).
    pub notice: Option<String>,
    /// Client-side validation error for watchpoint inputs.
    pub watch_error: Option<String>,
    /// Client-side validation error for expression/memory inputs.
    pub inspect_error: Option<String>,
}

impl Default for DebugUi {
    fn default() -> Self {
        Self {
            open: false,
            session: None,
            stopping: None,
            state: DebugState::Idle,
            output: DebugOutput::default(),
            breakpoints: Vec::new(),
            next_id: 0,
            input: String::new(),
            condition_input: String::new(),
            input_error: None,
            stale: false,
            cursor_line: 0,
            launch_args: None,
            stop_at_entry: false,
            watchpoints: Vec::new(),
            watch_next_id: 0,
            watch_input: String::new(),
            watch_size: 4,
            expr_input: String::new(),
            memory_input: String::new(),
            inspect: None,
            notice: None,
            watch_error: None,
            inspect_error: None,
        }
    }
}

impl DebugUi {
    pub(super) fn session_active(&self) -> bool {
        self.session.as_ref().is_some_and(DebugSession::active)
    }

    pub(super) fn stopping_active(&self) -> bool {
        self.stopping.is_some()
    }

    pub(super) fn worker_active(&self) -> bool {
        self.session_active() || self.stopping_active()
    }

    #[cfg(test)]
    pub(super) fn add_breakpoint(
        &mut self,
        source: &Source,
        file: &str,
        line: u32,
    ) -> Result<u64, String> {
        self.add_breakpoint_with_condition(source, file, line, None)
    }

    pub(super) fn add_breakpoint_with_condition(
        &mut self,
        source: &Source,
        file: &str,
        line: u32,
        condition: Option<&str>,
    ) -> Result<u64, String> {
        let condition = inspect::validate_condition(condition)?;
        let (rel, line) = validate_breakpoint(source, file, line)?;
        if self.breakpoints.len() >= MAX_BREAKPOINTS {
            return Err(format!(
                "At most {MAX_BREAKPOINTS} source breakpoints are supported."
            ));
        }
        if self
            .breakpoints
            .iter()
            .any(|breakpoint| breakpoint.rel == rel && breakpoint.line == line)
        {
            return Err(format!("{rel}:{line} already has a breakpoint."));
        }
        let id = self.next_id.max(1);
        self.next_id = id.wrapping_add(1);
        self.breakpoints.push(Breakpoint {
            id,
            rel,
            line,
            condition,
        });
        self.sort_breakpoints();
        self.sync_breakpoints();
        Ok(id)
    }

    pub(super) fn add_breakpoint_spec_with_condition(
        &mut self,
        source: &Source,
        spec: &str,
        condition: Option<&str>,
    ) -> Result<u64, String> {
        let (rel, line) = parse_breakpoint_spec(source, spec)?;
        self.add_breakpoint_with_condition(source, &rel, line, condition)
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "called by the crate-level scriptable debugger API"
        )
    )]
    pub(super) fn set_breakpoint_condition(
        &mut self,
        id: u64,
        condition: Option<&str>,
    ) -> Result<bool, String> {
        let condition = inspect::validate_condition(condition)?;
        let Some(breakpoint) = self
            .breakpoints
            .iter_mut()
            .find(|breakpoint| breakpoint.id == id)
        else {
            return Ok(false);
        };
        breakpoint.condition = condition;
        self.sync_breakpoints();
        Ok(true)
    }

    pub(super) fn remove_breakpoint(&mut self, id: u64) -> bool {
        let before = self.breakpoints.len();
        self.breakpoints.retain(|breakpoint| breakpoint.id != id);
        let removed = self.breakpoints.len() != before;
        if removed {
            self.sync_breakpoints();
        }
        removed
    }

    /// Drops breakpoints whose file or line no longer exists after a reload,
    /// file deletion, or line-length change. Returns the number removed.
    pub(super) fn retain_valid_breakpoints(&mut self, source: &Source) -> usize {
        let before = self.breakpoints.len();
        self.breakpoints.retain(|breakpoint| {
            validate_breakpoint(source, &breakpoint.rel, breakpoint.line).is_ok()
        });
        let removed = before - self.breakpoints.len();
        if removed > 0 {
            self.sync_breakpoints();
        }
        removed
    }

    pub(super) fn add_watchpoint(&mut self, target: &str, size: u8) -> Result<u64, String> {
        let target = inspect::validate_watch_target(target)?;
        let size = inspect::validate_watch_size(size)?;
        if self.watchpoints.len() >= inspect::MAX_WATCHPOINTS {
            return Err(format!(
                "At most {} watchpoints are supported.",
                inspect::MAX_WATCHPOINTS
            ));
        }
        if self
            .watchpoints
            .iter()
            .any(|watchpoint| watchpoint.target == target)
        {
            return Err(format!("{target} is already watched."));
        }
        let id = self.watch_next_id.max(1);
        self.watch_next_id = id.wrapping_add(1);
        let watchpoint = Watchpoint { id, target, size };
        self.watchpoints.push(watchpoint.clone());
        if let Some(session) = &self.session {
            let _ = session.add_watchpoint(watchpoint);
        }
        Ok(id)
    }

    pub(super) fn remove_watchpoint(&mut self, id: u64) -> bool {
        let before = self.watchpoints.len();
        self.watchpoints.retain(|watchpoint| watchpoint.id != id);
        let removed = self.watchpoints.len() != before;
        if removed && let Some(session) = &self.session {
            let _ = session.remove_watchpoint(id);
        }
        removed
    }

    fn sort_breakpoints(&mut self) {
        self.breakpoints.sort_by(|a, b| {
            a.rel
                .cmp(&b.rel)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    fn sync_breakpoints(&self) {
        if let Some(session) = &self.session {
            let _ = session.set_breakpoints(self.breakpoints.clone());
        }
    }

    pub(super) fn reset(&mut self) {
        self.session = None;
        self.stopping = None;
        self.state = DebugState::Idle;
        self.output = DebugOutput::default();
        self.breakpoints.clear();
        self.next_id = 0;
        self.input.clear();
        self.condition_input.clear();
        self.input_error = None;
        self.stale = false;
        self.open = false;
        self.cursor_line = 0;
        self.watchpoints.clear();
        self.watch_next_id = 0;
        self.watch_input.clear();
        self.watch_size = 4;
        self.expr_input.clear();
        self.memory_input.clear();
        self.inspect = None;
        self.notice = None;
        self.watch_error = None;
        self.inspect_error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{FakeBackend, wait_for_state};
    use super::*;
    use std::sync::atomic::Ordering;

    fn sample_stop(reason: StopReason) -> DebugStop {
        DebugStop {
            reason,
            thread: ThreadInfo {
                id: 1,
                name: "main".into(),
            },
            frames: vec![StackFrame {
                index: 0,
                function: "main::add".into(),
                file: Some("src/main.rs".into()),
                line: Some(12),
            }],
            locals: vec![DebugValue {
                name: "a".into(),
                type_name: "i32".into(),
                value: "1".into(),
                argument: true,
            }],
            ..Default::default()
        }
    }

    fn sample_spec() -> LaunchSpec {
        LaunchSpec {
            program: PathBuf::from("/tmp/voxy-fake-host-game"),
            args: vec!["--editor".into(), "project.voxy".into()],
            cwd: std::env::temp_dir(),
            stop_at_entry: false,
        }
    }

    fn sample_breakpoint() -> Breakpoint {
        Breakpoint {
            id: 1,
            rel: "src/main.rs".into(),
            line: 12,
            condition: None,
        }
    }

    #[test]
    fn fake_session_runs_breaks_steps_exits_and_cleans_up() {
        let stop = sample_stop(StopReason::Breakpoint);
        let step = sample_stop(StopReason::Step);
        let fake = FakeBackend::new()
            .events([BackendEvent::Running, BackendEvent::Stopped(stop)])
            .on_command([BackendEvent::Running, BackendEvent::Stopped(step)])
            .on_command([
                BackendEvent::Running,
                BackendEvent::Exited {
                    code: Some(0),
                    success: true,
                },
            ])
            .output(DebugOutput {
                stdout: "game output\n".into(),
                stderr: "game warning\n".into(),
                ..Default::default()
            });
        let log = fake.log();
        let shutdown = fake.shutdown_seen();
        let mut session =
            DebugSession::start(sample_spec(), vec![sample_breakpoint()], Box::new(fake));
        let snapshot = wait_for_state(&session, Duration::from_secs(2), |state| {
            matches!(state, DebugState::Stopped(_))
        });
        let DebugState::Stopped(found) = snapshot.state else {
            panic!("expected breakpoint stop, got {:?}", snapshot.state);
        };
        assert_eq!(found.reason, StopReason::Breakpoint);
        assert_eq!(found.location().as_deref(), Some("src/main.rs:12"));
        assert_eq!(found.locals.len(), 1);

        assert!(session.command(DebugCommand::StepOver));
        let snapshot = wait_for_state(
            &session,
            Duration::from_secs(2),
            |state| matches!(state, DebugState::Stopped(stop) if stop.reason == StopReason::Step),
        );
        assert!(matches!(
            &snapshot.state,
            DebugState::Stopped(stop) if stop.reason == StopReason::Step
        ));
        assert!(session.command(DebugCommand::Continue));
        let snapshot = wait_for_state(&session, Duration::from_secs(2), |state| {
            matches!(state, DebugState::Exited { .. })
        });
        assert!(matches!(
            snapshot.state,
            DebugState::Exited {
                code: Some(0),
                success: true
            }
        ));
        let finished = wait_for_state(&session, Duration::from_secs(2), |_| false);
        assert!(!finished.active);
        assert_eq!(finished.output.stdout, "game output\n");
        assert_eq!(finished.output.stderr, "game warning\n");
        session.finish();
        {
            let log = log.lock().unwrap();
            assert_eq!(log.breakpoints, vec![vec![sample_breakpoint()]]);
            assert_eq!(
                log.commands,
                vec![DebugCommand::StepOver, DebugCommand::Continue]
            );
            assert!(log.shutdown);
        }
        assert!(shutdown.load(Ordering::Acquire));
    }

    #[test]
    fn fake_session_pause_then_terminate_joins_worker() {
        let fake = FakeBackend::new()
            .events([BackendEvent::Running])
            .on_command([BackendEvent::Stopped(sample_stop(StopReason::Pause))]);
        let log = fake.log();
        let shutdown = fake.shutdown_seen();
        let mut session = DebugSession::start(sample_spec(), Vec::new(), Box::new(fake));
        let running = wait_for_state(&session, Duration::from_secs(2), DebugState::is_running);
        assert!(running.active);
        assert!(session.command(DebugCommand::Pause));
        let paused = wait_for_state(
            &session,
            Duration::from_secs(2),
            |state| matches!(state, DebugState::Stopped(stop) if stop.reason == StopReason::Pause),
        );
        assert!(matches!(
            paused.state,
            DebugState::Stopped(ref stop) if stop.reason == StopReason::Pause
        ));
        let final_snapshot = session.terminate_and_join();
        assert_eq!(final_snapshot.state, DebugState::Terminated);
        assert!(!final_snapshot.active);
        assert!(log.lock().unwrap().shutdown);
        assert!(shutdown.load(Ordering::Acquire));
    }

    #[test]
    fn fake_session_handles_launch_error_and_crash() {
        let failing = FakeBackend::new().launch_error("attach failed");
        let shutdown = failing.shutdown_seen();
        let session = DebugSession::start(sample_spec(), Vec::new(), Box::new(failing));
        let snapshot = wait_for_state(&session, Duration::from_secs(2), |state| {
            matches!(state, DebugState::Error(_))
        });
        let DebugState::Error(error) = snapshot.state else {
            panic!("expected launch error, got {:?}", snapshot.state);
        };
        assert!(error.contains("attach failed"), "{error}");
        assert!(!snapshot.active);
        assert!(shutdown.load(Ordering::Acquire));
        drop(session);

        let crashing = FakeBackend::new().events([
            BackendEvent::Running,
            BackendEvent::Crashed(sample_stop(StopReason::Signal)),
        ]);
        let session = DebugSession::start(sample_spec(), Vec::new(), Box::new(crashing));
        let snapshot = wait_for_state(&session, Duration::from_secs(2), |state| {
            matches!(state, DebugState::Crashed(_))
        });
        assert!(matches!(
            snapshot.state,
            DebugState::Crashed(ref stop) if stop.reason == StopReason::Signal
        ));
        let finished = wait_for_state(&session, Duration::from_secs(2), |_| false);
        assert!(!finished.active);
    }

    #[test]
    fn fake_session_updates_breakpoints_and_cancels_silent_backend() {
        let fake =
            FakeBackend::new().events([BackendEvent::Stopped(sample_stop(StopReason::Entry))]);
        let log = fake.log();
        let mut session =
            DebugSession::start(sample_spec(), vec![sample_breakpoint()], Box::new(fake));
        wait_for_state(&session, Duration::from_secs(2), DebugState::is_stopped);
        let replacement = Breakpoint {
            id: 2,
            rel: "src/player/mod.rs".into(),
            line: 5,
            condition: None,
        };
        assert!(session.set_breakpoints(vec![replacement.clone()]));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            if log.lock().unwrap().breakpoints.last() == Some(&vec![replacement.clone()]) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "breakpoint update not applied"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(
            session.snapshot().state,
            DebugState::Stopped(ref stop) if stop.reason == StopReason::Entry
        ));
        let snapshot = session.terminate_and_join();
        assert_eq!(snapshot.state, DebugState::Terminated);

        let silent = FakeBackend::new().silent();
        let shutdown = silent.shutdown_seen();
        let mut session = DebugSession::start(sample_spec(), Vec::new(), Box::new(silent));
        std::thread::sleep(Duration::from_millis(30));
        let waiting = session.snapshot();
        assert!(waiting.active);
        assert_eq!(waiting.state, DebugState::Starting);
        let snapshot = session.terminate_and_join();
        assert_eq!(snapshot.state, DebugState::Terminated);
        assert!(!snapshot.active);
        assert!(shutdown.load(Ordering::Acquire));
    }

    #[test]
    fn fake_session_drop_terminates_backend() {
        let fake = FakeBackend::new().events([BackendEvent::Running]);
        let shutdown = fake.shutdown_seen();
        let session = DebugSession::start(sample_spec(), Vec::new(), Box::new(fake));
        wait_for_state(&session, Duration::from_secs(2), DebugState::is_running);
        drop(session);
        assert!(shutdown.load(Ordering::Acquire));
    }

    #[test]
    fn debug_ui_breakpoints_are_bounded_and_revalidated() {
        let temp = std::env::temp_dir().join(format!(
            "voxy-debug-ui-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let root = temp.join("Game");
        let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        fs::create_dir_all(&temp).unwrap();
        let mut source = super::super::source::create(&engine, &root).unwrap();
        let mut ui = DebugUi::default();
        let mut last = 0;
        for line in 1..=(MAX_BREAKPOINTS as u32) {
            last = ui.add_breakpoint(&source, "main.rs", line).unwrap();
        }
        assert_eq!(ui.breakpoints.len(), MAX_BREAKPOINTS);
        let error = ui.add_breakpoint(&source, "main.rs", 1).unwrap_err();
        assert!(error.contains("At most"), "{error}");
        assert!(ui.remove_breakpoint(last));
        assert_eq!(ui.breakpoints.len(), MAX_BREAKPOINTS - 1);
        let error = ui.add_breakpoint(&source, "main.rs", 1).unwrap_err();
        assert!(error.contains("already has a breakpoint"), "{error}");
        let error = ui.add_breakpoint(&source, "missing.rs", 1).unwrap_err();
        assert!(error.contains("Unknown source file"), "{error}");
        let error = ui.add_breakpoint(&source, "main.rs", 0).unwrap_err();
        assert!(error.contains("positive"), "{error}");

        let mut ui = DebugUi::default();
        ui.add_breakpoint(&source, "main.rs", 1).unwrap();
        let helper = source.create_file("helper.rs").unwrap();
        ui.add_breakpoint(&source, "helper.rs", 1).unwrap();
        assert_eq!(ui.breakpoints.len(), 2);
        source.delete_file(helper).unwrap();
        assert_eq!(ui.retain_valid_breakpoints(&source), 1);
        assert_eq!(ui.breakpoints.len(), 1);
        assert_eq!(ui.breakpoints[0].rel, "src/main.rs");
        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn line_count_matches_editor_rows() {
        assert_eq!(line_count(""), 1);
        assert_eq!(line_count("a"), 1);
        assert_eq!(line_count("a\n"), 2);
        assert_eq!(line_count("a\nb"), 2);
        assert_eq!(line_count("a\nb\n"), 3);
    }

    #[test]
    fn text_bounds_respect_utf8_and_controls() {
        assert_eq!(bound_text("абв", 2), "аб…");
        assert_eq!(bound_text("a\nb\tc", 16), "a b c");
        assert_eq!(bound_text("hello", 0), "…");
    }

    #[test]
    fn output_log_keeps_bounded_valid_utf8_tail() {
        let mut output = DebugOutput::default();
        let chunk = "абв".repeat(MAX_LOG_BYTES);
        output.append(chunk.as_bytes(), b"err");
        assert!(output.stdout.len() <= MAX_LOG_BYTES);
        assert!(output.stdout_truncated);
        assert!(output.stdout.is_char_boundary(0));
        assert_eq!(output.stderr, "err");
        assert!(!output.stderr_truncated);
    }

    #[test]
    fn breakpoint_spec_parsing_rejects_invalid_and_accepts_relative_paths() {
        let temp = std::env::temp_dir().join(format!(
            "voxy-debug-bp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let root = temp.join("Game");
        let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        fs::create_dir_all(&temp).unwrap();
        let source = super::super::source::create(&engine, &root).unwrap();
        assert_eq!(
            parse_breakpoint_spec(&source, "src/main.rs:12").unwrap(),
            ("src/main.rs".to_owned(), 12)
        );
        assert_eq!(
            parse_breakpoint_spec(&source, "main.rs:1").unwrap(),
            ("src/main.rs".to_owned(), 1)
        );
        for spec in [
            "",
            "main.rs",
            "main.rs:",
            "main.rs:0",
            "main.rs:-1",
            "other.rs:1",
            "main.rs:999999",
        ] {
            assert!(
                parse_breakpoint_spec(&source, spec).is_err(),
                "{spec:?} accepted"
            );
        }
        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn normalize_stop_maps_project_paths_and_bounds_values() {
        let root = std::env::temp_dir();
        let long = "x".repeat(MAX_TEXT_CHARS + 50);
        let raw = RawStop {
            reason: StopReason::Breakpoint,
            thread_id: 7,
            thread_name: "thread\tname".into(),
            threads: Vec::new(),
            threads_truncated: false,
            selected_frame: 0,
            frames: vec![
                RawFrame {
                    function: "game::add".into(),
                    file: Some(format!("{}/src/main.rs", root.display())),
                    line: Some(12),
                },
                RawFrame {
                    function: "std::rt::lang_start".into(),
                    file: Some("/usr/lib/rust/libstd.rlib/std.rs".into()),
                    line: Some(0),
                },
            ],
            locals: vec![
                RawLocal {
                    name: "b".into(),
                    type_name: "i32".into(),
                    value: "2".into(),
                    argument: true,
                },
                RawLocal {
                    name: "a".into(),
                    type_name: "i32".into(),
                    value: "1".into(),
                    argument: true,
                },
                RawLocal {
                    name: "long".into(),
                    type_name: long.clone(),
                    value: long,
                    argument: false,
                },
                RawLocal {
                    name: "a".into(),
                    type_name: "i32".into(),
                    value: "1".into(),
                    argument: true,
                },
            ],
            frames_truncated: false,
            locals_truncated: false,
            breakpoint: Some(3),
            watchpoint: None,
            watch_value: None,
        };
        let stop = normalize_stop(&root, raw);
        assert_eq!(stop.reason, StopReason::Breakpoint);
        assert_eq!(stop.frames[0].file.as_deref(), Some("src/main.rs"));
        assert_eq!(stop.frames[0].line, Some(12));
        assert_eq!(stop.frames[1].file.as_deref(), Some("std.rs"));
        assert_eq!(stop.frames[1].line, None);
        assert_eq!(stop.locals.len(), 3);
        assert!(stop.locals[0].argument && stop.locals[1].argument);
        assert_eq!(stop.locals[0].name, "a");
        assert_eq!(stop.locals[1].name, "b");
        assert!(!stop.locals[2].argument);
        assert!(stop.locals[2].value.chars().count() <= MAX_TEXT_CHARS + 1);
        assert_eq!(stop.thread.name, "thread name");
        assert_eq!(stop.breakpoint, Some(3));
    }
}
