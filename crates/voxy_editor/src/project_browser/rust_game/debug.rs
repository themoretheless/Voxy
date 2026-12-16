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
    time::Duration,
};

#[cfg(test)]
pub(crate) mod fake;
mod gdb;
mod lldb;

pub(super) const MAX_BREAKPOINTS: usize = 32;
pub(super) const MAX_FRAMES: usize = 32;
pub(super) const MAX_LOCALS: usize = 32;
pub(super) const MAX_TEXT_CHARS: usize = 200;
pub(super) const MAX_FUNCTION_CHARS: usize = 160;
pub(super) const MAX_LOG_BYTES: usize = 64 * 1024;
pub(super) const MAX_LINE: u32 = 1_000_000;
pub(super) const MAX_WIRE_LINE: usize = 1024 * 1024;
pub(super) const WORKER_TICK: Duration = Duration::from_millis(20);
pub(super) const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const LAUNCH_TIMEOUT: Duration = Duration::from_secs(10);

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
}

impl Breakpoint {
    pub(super) fn label(&self) -> String {
        format!("{}:{}", self.rel, self.line)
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
    pub frames: Vec<StackFrame>,
    pub locals: Vec<DebugValue>,
    pub frames_truncated: bool,
    pub locals_truncated: bool,
    pub breakpoint: Option<u64>,
}

impl DebugStop {
    pub(super) fn location(&self) -> Option<String> {
        self.frames.first().and_then(StackFrame::location)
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
}

#[derive(Clone, Debug)]
pub(super) struct DebugSnapshot {
    pub state: DebugState,
    pub output: DebugOutput,
    pub active: bool,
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
}

fn platform_backend(program: &Path, root: &Path) -> Result<Box<dyn DebugBackend>, String> {
    let prefer_gdb = std::env::var_os("VOXY_DEBUG_BACKEND").is_some_and(|value| value == "gdb");
    if prefer_gdb && gdb::available() {
        return gdb::GdbBackend::new(program, root)
            .map(|backend| Box::new(backend) as Box<dyn DebugBackend>);
    }
    #[cfg(target_os = "macos")]
    {
        lldb::LldbBackend::new(program, root)
            .map(|backend| Box::new(backend) as Box<dyn DebugBackend>)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if gdb::available() {
            gdb::GdbBackend::new(program, root)
                .map(|backend| Box::new(backend) as Box<dyn DebugBackend>)
        } else {
            lldb::LldbBackend::new(program, root)
                .map(|backend| Box::new(backend) as Box<dyn DebugBackend>)
        }
    }
}

/// Open a debugger backend for the current platform (LLDB on macOS; GDB/MI on
/// Linux when `gdb` is installed, otherwise LLDB if present).
pub(super) fn open_backend(program: &Path, root: &Path) -> Result<Box<dyn DebugBackend>, String> {
    if !program.is_file() {
        return Err(format!("Debug executable not found: {}", program.display()));
    }
    platform_backend(program, root)
}

enum DebugRequest {
    SetBreakpoints(Vec<Breakpoint>),
    Command(DebugCommand),
    Terminate,
}

struct Shared {
    state: DebugState,
    output: DebugOutput,
    active: bool,
}

/// UI-facing handle to a running debug session worker.
pub(super) struct DebugSession {
    shared: Arc<Mutex<Shared>>,
    requests: Sender<DebugRequest>,
    worker: Option<JoinHandle<()>>,
}

impl DebugSession {
    pub(super) fn start(
        spec: LaunchSpec,
        breakpoints: Vec<Breakpoint>,
        backend: Box<dyn DebugBackend>,
    ) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            state: DebugState::Starting,
            output: DebugOutput::default(),
            active: true,
        }));
        let (requests, receiver) = mpsc::channel();
        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("voxy-rust-debug".into())
            .spawn(move || run_worker(backend, spec, breakpoints, receiver, worker_shared))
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
        }
    }

    pub(super) fn snapshot(&self) -> DebugSnapshot {
        let state = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        DebugSnapshot {
            state: state.state.clone(),
            output: state.output.clone(),
            active: state.active,
        }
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

    pub(super) fn finish(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    /// Terminates the debuggee, joins the worker and returns the final state.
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
    mut backend: Box<dyn DebugBackend>,
    spec: LaunchSpec,
    breakpoints: Vec<Breakpoint>,
    receiver: Receiver<DebugRequest>,
    shared: Arc<Mutex<Shared>>,
) {
    let mut terminate_requested = false;
    let outcome = (|| -> Result<(), String> {
        backend.set_breakpoints(&breakpoints)?;
        set_state(&shared, DebugState::Starting);
        backend.launch(&spec)?;
        loop {
            match receiver.try_recv() {
                Ok(request) => {
                    if handle_request(&mut *backend, request, &shared, &mut terminate_requested) {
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
                    refresh_output(&mut *backend, &shared);
                    if done {
                        break;
                    }
                }
                Ok(None) => refresh_output(&mut *backend, &shared),
                Err(error) => {
                    set_state(&shared, DebugState::Error(bound_log(&error)));
                    break;
                }
            }
        }
        Ok(())
    })();
    let output = backend.drain_output();
    backend.shutdown();
    let mut state = shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.output = output;
    if let Err(error) = outcome {
        state.state = DebugState::Error(bound_log(&error));
    } else if terminate_requested {
        state.state = DebugState::Terminated;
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
        DebugRequest::SetBreakpoints(breakpoints) => {
            if let Err(error) = backend.set_breakpoints(&breakpoints) {
                set_state(shared, DebugState::Error(bound_log(&error)));
                return true;
            }
        }
        DebugRequest::Command(DebugCommand::Terminate) => {
            *terminate_requested = true;
            let _ = backend.command(DebugCommand::Terminate);
            return true;
        }
        DebugRequest::Command(command) => {
            if let Err(error) = backend.command(command) {
                set_state(shared, DebugState::Error(bound_log(&error)));
                return true;
            }
        }
        DebugRequest::Terminate => {
            *terminate_requested = true;
            let _ = backend.command(DebugCommand::Terminate);
            return true;
        }
    }
    false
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
    pub frames: Vec<RawFrame>,
    pub locals: Vec<RawLocal>,
    pub frames_truncated: bool,
    pub locals_truncated: bool,
    pub breakpoint: Option<u64>,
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

/// Converts raw debugger data into a bounded, deterministic `DebugStop`.
pub(super) fn normalize_stop(root: &Path, raw: RawStop) -> DebugStop {
    let mut frames = Vec::new();
    let mut frames_truncated = raw.frames_truncated || raw.frames.len() > MAX_FRAMES;
    for (index, frame) in raw.frames.into_iter().take(MAX_FRAMES).enumerate() {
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
    let mut locals = Vec::new();
    let mut locals_truncated = raw.locals_truncated || raw.locals.len() > MAX_LOCALS;
    let mut seen = std::collections::BTreeSet::new();
    for local in raw.locals.into_iter().take(MAX_LOCALS) {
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
        reason: raw.reason,
        thread: ThreadInfo {
            id: raw.thread_id,
            name: bound_text(&raw.thread_name, 80),
        },
        frames,
        locals,
        frames_truncated,
        locals_truncated,
        breakpoint: raw.breakpoint,
    }
}

/// UI and automation state for the debugger inside the Rust game window.
#[derive(Default)]
pub(super) struct DebugUi {
    pub open: bool,
    pub session: Option<DebugSession>,
    pub state: DebugState,
    pub output: DebugOutput,
    pub breakpoints: Vec<Breakpoint>,
    pub next_id: u64,
    pub input: String,
    pub input_error: Option<String>,
    pub stale: bool,
    pub cursor_line: u32,
    /// Optional launch arguments override (defaults to `--editor project.voxy`).
    pub launch_args: Option<Vec<String>>,
    pub stop_at_entry: bool,
}

impl DebugUi {
    pub(super) fn session_active(&self) -> bool {
        self.session.as_ref().is_some_and(DebugSession::active)
    }

    pub(super) fn add_breakpoint(
        &mut self,
        source: &Source,
        file: &str,
        line: u32,
    ) -> Result<u64, String> {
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
        self.breakpoints.push(Breakpoint { id, rel, line });
        self.sort_breakpoints();
        self.sync_breakpoints();
        Ok(id)
    }

    pub(super) fn add_breakpoint_spec(
        &mut self,
        source: &Source,
        spec: &str,
    ) -> Result<u64, String> {
        let (rel, line) = parse_breakpoint_spec(source, spec)?;
        self.add_breakpoint(source, &rel, line)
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
        self.state = DebugState::Idle;
        self.output = DebugOutput::default();
        self.breakpoints.clear();
        self.next_id = 0;
        self.input.clear();
        self.input_error = None;
        self.stale = false;
        self.open = false;
        self.cursor_line = 0;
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
