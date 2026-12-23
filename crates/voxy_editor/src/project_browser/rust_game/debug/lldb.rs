//! LLDB adapter for the source-line debugger.
//!
//! A small embedded Python driver ([`LLDB_DRIVER`]) runs inside LLDB's Python
//! interpreter and talks line-delimited JSON prefixed with `VOXYDBG ` over
//! stdin/stdout. The driver owns the `SBDebugger`/`SBProcess` interaction, so
//! this module only validates commands, parses bounded events, captures the
//! debuggee's redirected stdout/stderr and guarantees that LLDB, debugserver
//! and the debuggee are cleaned up together.
use super::{
    BackendEvent, Breakpoint, DebugBackend, DebugCommand, DebugOutput, InspectValue, KillSwitch,
    LaunchSpec, MAX_FRAMES, MAX_LINE, MAX_LOCALS, MAX_THREADS, MAX_WIRE_LINE, MemoryDump,
    OutputFiles, RawFrame, RawLocal, RawStop, StopReason, ThreadInfo, Watchpoint, bound_text,
    kill_group, kill_pid, normalize_stop,
};
use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const LLDB_DRIVER: &str = include_str!("lldb_driver.py");
const PREFIX: &str = "VOXYDBG ";
const DIAGNOSTIC_BYTES: usize = 8 * 1024;

fn next_temp_serial() -> u64 {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    SERIAL.fetch_add(1, Ordering::Relaxed)
}

fn unique_temp_dir() -> Result<PathBuf, String> {
    let path = std::env::temp_dir().join(format!(
        "voxy-rust-lldb-{}-{}",
        std::process::id(),
        next_temp_serial()
    ));
    fs::create_dir(&path).map_err(|error| format!("Cannot create debug workspace: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("Cannot secure debug workspace: {error}"))?;
    }
    Ok(path)
}

fn append_diagnostics(buffer: &mut String, bytes: &[u8]) {
    buffer.push_str(&String::from_utf8_lossy(bytes));
    if buffer.len() > DIAGNOSTIC_BYTES {
        let mut cut = buffer.len() - DIAGNOSTIC_BYTES;
        while cut < buffer.len() && !buffer.is_char_boundary(cut) {
            cut += 1;
        }
        buffer.drain(..cut);
    }
}

fn spawn_stderr(
    stderr: std::process::ChildStderr,
    diagnostics: Arc<Mutex<String>>,
) -> Option<JoinHandle<()>> {
    thread::Builder::new()
        .name("voxy-lldb-stderr".into())
        .spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut chunk = [0u8; 2048];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(size) => {
                        let mut text = diagnostics
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        append_diagnostics(&mut text, &chunk[..size]);
                    }
                }
            }
        })
        .ok()
}

fn spawn_reader(
    stdout: ChildStdout,
    sender: Sender<Wire>,
    root: PathBuf,
) -> Result<JoinHandle<()>, String> {
    thread::Builder::new()
        .name("voxy-lldb-reader".into())
        .spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                match reader.read_until(b'\n', &mut buffer) {
                    Ok(0) => {
                        let _ = sender.send(Wire::Eof);
                        break;
                    }
                    Ok(_) => {
                        if buffer.len() > MAX_WIRE_LINE {
                            continue;
                        }
                        let line = String::from_utf8_lossy(&buffer);
                        let Some(payload) = line.trim_end().strip_prefix(PREFIX) else {
                            continue;
                        };
                        let Some(wire) = parse_wire(payload, &root) else {
                            continue;
                        };
                        if sender.send(wire).is_err() {
                            break;
                        }
                    }
                    Err(_) => {
                        let _ = sender.send(Wire::Eof);
                        break;
                    }
                }
            }
        })
        .map_err(|error| format!("Cannot start LLDB reader: {error}"))
}

#[derive(Clone, Debug)]
enum Wire {
    Ready,
    Breakpoint {
        id: u64,
        resolved: bool,
        locations: u32,
    },
    Cleared,
    Launched {
        pid: u32,
    },
    Running,
    Stopped(super::DebugStop),
    Crashed(super::DebugStop),
    Exited {
        code: Option<i32>,
        success: bool,
    },
    Watchpoint {
        id: u64,
    },
    WatchpointRemoved {
        id: u64,
    },
    Evaluation {
        type_name: String,
        value: String,
    },
    Memory {
        address: u64,
        bytes: Vec<u8>,
    },
    Selected(super::DebugStop),
    Notice(String),
    Error(String),
    Eof,
}

fn json_u64(value: Option<&serde_json::Value>, default: u64) -> u64 {
    value
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_i64().and_then(|v| u64::try_from(v).ok()))
        })
        .unwrap_or(default)
}

fn json_bool(value: Option<&serde_json::Value>, default: bool) -> bool {
    value
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(default)
}

fn json_text<'a>(value: Option<&'a serde_json::Value>, default: &'a str) -> &'a str {
    value.and_then(serde_json::Value::as_str).unwrap_or(default)
}

fn parse_exit_code(value: Option<&serde_json::Value>) -> Option<i32> {
    let value = value?;
    if value.is_null() {
        return None;
    }
    value
        .as_i64()
        .and_then(|code| i32::try_from(code).ok())
        .filter(|code| *code >= 0)
}

fn parse_threads(value: &serde_json::Value) -> (Vec<ThreadInfo>, bool) {
    let threads_value: &[serde_json::Value] = value
        .get("threads")
        .and_then(serde_json::Value::as_array)
        .map_or(&[], Vec::as_slice);
    let mut truncated =
        json_bool(value.get("threads_truncated"), false) || threads_value.len() > MAX_THREADS;
    let threads = threads_value
        .iter()
        .take(MAX_THREADS)
        .map(|item| ThreadInfo {
            id: u32::try_from(json_u64(item.get("id"), 0)).unwrap_or(u32::MAX),
            name: json_text(item.get("name"), "").to_owned(),
        })
        .collect::<Vec<_>>();
    if threads.is_empty() {
        truncated = false;
    }
    (threads, truncated)
}

fn parse_stop(value: &serde_json::Value, root: &Path, reason: StopReason) -> super::DebugStop {
    let thread = value.get("thread");
    let thread_id = json_u64(thread.and_then(|t| t.get("id")), 0);
    let thread_name = json_text(thread.and_then(|t| t.get("name")), "").to_owned();
    let (threads, threads_truncated) = parse_threads(value);
    let selected_frame = usize::try_from(json_u64(value.get("selected_frame"), 0)).unwrap_or(0);
    let frames_value: &[serde_json::Value] = value
        .get("frames")
        .and_then(serde_json::Value::as_array)
        .map_or(&[], Vec::as_slice);
    let mut frames_truncated =
        json_bool(value.get("frames_truncated"), false) || frames_value.len() > MAX_FRAMES;
    let mut frames = Vec::new();
    for frame in frames_value.iter().take(MAX_FRAMES) {
        let function = json_text(frame.get("function"), "");
        let file = frame
            .get("file")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|file| !file.is_empty())
            .map(str::to_owned);
        let line = frame
            .get("line")
            .and_then(serde_json::Value::as_u64)
            .and_then(|line| u32::try_from(line).ok())
            .filter(|line| (1..=MAX_LINE).contains(line));
        frames.push(RawFrame {
            function: function.to_owned(),
            file,
            line,
        });
    }
    if frames.is_empty() {
        frames_truncated = false;
    }
    let locals_value: &[serde_json::Value] = value
        .get("locals")
        .and_then(serde_json::Value::as_array)
        .map_or(&[], Vec::as_slice);
    let mut locals_truncated =
        json_bool(value.get("locals_truncated"), false) || locals_value.len() > MAX_LOCALS;
    let mut locals = Vec::new();
    for local in locals_value.iter().take(MAX_LOCALS) {
        let name = json_text(local.get("name"), "").to_owned();
        if name.trim().is_empty() {
            continue;
        }
        let type_name = json_text(local.get("type"), "").to_owned();
        let raw_value = json_text(local.get("value"), "").to_owned();
        locals.push(RawLocal {
            name,
            type_name,
            value: raw_value,
            argument: json_bool(local.get("argument"), false),
        });
    }
    if locals.is_empty() {
        locals_truncated = false;
    }
    let breakpoint = value.get("breakpoint").and_then(serde_json::Value::as_u64);
    let watchpoint = value.get("watchpoint").and_then(serde_json::Value::as_u64);
    let watch_value = value
        .get("watch_value")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let condition_error = value
        .get("condition_error")
        .and_then(serde_json::Value::as_str)
        .map(|error| bound_text(error.trim(), super::inspect::MAX_CAPTURE_TEXT));
    let mut stop = normalize_stop(
        root,
        RawStop {
            reason,
            thread_id: u32::try_from(thread_id).unwrap_or(u32::MAX),
            thread_name,
            threads,
            threads_truncated,
            selected_frame,
            frames,
            locals,
            frames_truncated,
            locals_truncated,
            breakpoint,
            watchpoint,
            watch_value,
        },
    );
    stop.condition_error = condition_error;
    stop
}

fn parse_wire(payload: &str, root: &Path) -> Option<Wire> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let event = value.get("event")?.as_str()?;
    Some(match event {
        "ready" => Wire::Ready,
        "breakpoint" => Wire::Breakpoint {
            id: json_u64(value.get("id"), 0),
            resolved: json_bool(value.get("resolved"), false),
            locations: u32::try_from(json_u64(value.get("locations"), 0)).unwrap_or(u32::MAX),
        },
        "cleared" => Wire::Cleared,
        "launched" => Wire::Launched {
            pid: u32::try_from(json_u64(value.get("pid"), 0)).unwrap_or(0),
        },
        "running" => Wire::Running,
        "stopped" => {
            let reason = StopReason::parse(json_text(value.get("reason"), "other"));
            Wire::Stopped(parse_stop(&value, root, reason))
        }
        "crashed" => Wire::Crashed(parse_stop(&value, root, StopReason::Signal)),
        "selected" => {
            let reason = StopReason::parse(json_text(value.get("reason"), "other"));
            Wire::Selected(parse_stop(&value, root, reason))
        }
        "watchpoint" => Wire::Watchpoint {
            id: json_u64(value.get("id"), 0),
        },
        "watchpoint_removed" => Wire::WatchpointRemoved {
            id: json_u64(value.get("id"), 0),
        },
        "evaluation" => Wire::Evaluation {
            type_name: json_text(value.get("type"), "").to_owned(),
            value: json_text(value.get("value"), "").to_owned(),
        },
        "memory" => Wire::Memory {
            address: json_u64(value.get("address"), 0),
            bytes: value
                .get("bytes")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_u64)
                        .filter_map(|byte| u8::try_from(byte).ok())
                        .take(super::inspect::MAX_MEMORY_BYTES)
                        .collect()
                })
                .unwrap_or_default(),
        },
        "notice" => Wire::Notice(bound_text(
            json_text(value.get("message"), "debugger notice"),
            400,
        )),
        "exited" => Wire::Exited {
            code: parse_exit_code(value.get("code")),
            success: json_bool(value.get("success"), false),
        },
        "error" => Wire::Error(bound_text(
            json_text(value.get("message"), "debugger error"),
            400,
        )),
        _ => return None,
    })
}

fn wire_to_event(wire: Wire) -> Option<BackendEvent> {
    match wire {
        Wire::Running => Some(BackendEvent::Running),
        Wire::Stopped(stop) => Some(BackendEvent::Stopped(stop)),
        Wire::Crashed(stop) => Some(BackendEvent::Crashed(stop)),
        Wire::Exited { code, success } => Some(BackendEvent::Exited { code, success }),
        Wire::Notice(message) => Some(BackendEvent::Notice(message)),
        Wire::Error(message) => Some(BackendEvent::Error(message)),
        Wire::Ready
        | Wire::Breakpoint { .. }
        | Wire::Cleared
        | Wire::Launched { .. }
        | Wire::Watchpoint { .. }
        | Wire::WatchpointRemoved { .. }
        | Wire::Evaluation { .. }
        | Wire::Memory { .. }
        | Wire::Selected(_)
        | Wire::Eof => None,
    }
}

/// Serializes real `lldb` subprocesses across unit tests in this binary.
///
/// Real LLDB instances embed a Python driver and attach a debugserver; running
/// several of them concurrently under full CPU load crashes LLDB or times out
/// launches (stub drivers spawned via `spawn` do not take this lock). Reentrant
/// for one thread because a test may shadow a `LldbBackend` binding while the
/// first value is still alive until scope end.
#[cfg(test)]
mod real_lldb_serial {
    use std::sync::{Condvar, Mutex};
    use std::thread::ThreadId;

    struct SerialState {
        owner: Option<ThreadId>,
        depth: usize,
    }

    static STATE: Mutex<SerialState> = Mutex::new(SerialState {
        owner: None,
        depth: 0,
    });
    static CV: Condvar = Condvar::new();

    pub(super) struct RealLldbGuard;

    pub(super) fn acquire() -> RealLldbGuard {
        let current = std::thread::current().id();
        let mut state = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            match state.owner {
                None => {
                    state.owner = Some(current);
                    state.depth = 1;
                    return RealLldbGuard;
                }
                Some(owner) if owner == current => {
                    state.depth += 1;
                    return RealLldbGuard;
                }
                Some(_) => {
                    state = CV
                        .wait(state)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            }
        }
    }

    impl Drop for RealLldbGuard {
        fn drop(&mut self) {
            let mut state = STATE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.depth > 0 {
                state.depth -= 1;
            }
            if state.depth == 0 {
                state.owner = None;
                CV.notify_one();
            }
        }
    }
}

pub(crate) struct LldbBackend {
    #[cfg(test)]
    real_lldb_guard: Option<real_lldb_serial::RealLldbGuard>,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    receiver: Receiver<Wire>,
    pending: VecDeque<BackendEvent>,
    output: OutputFiles,
    temp: Option<PathBuf>,
    reader: Option<JoinHandle<()>>,
    stderr_reader: Option<JoinHandle<()>>,
    diagnostics: Arc<Mutex<String>>,
    launch_timeout: Duration,
    command_timeout: Duration,
    pid: Option<u32>,
    inferior_pid: Option<u32>,
    breakpoints: Arc<Mutex<Vec<(u64, bool, u32)>>>,
    kill: Option<Arc<KillSwitch>>,
    launched: bool,
    shutdown: bool,
}

impl LldbBackend {
    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn new(program: &Path, root: &Path) -> Result<Self, String> {
        Self::new_impl(program, root, None)
    }

    /// Creates the backend and registers its process group in `kill` as soon
    /// as LLDB is spawned, so a hung startup can be cancelled from the UI.
    pub(crate) fn new_with_kill(
        program: &Path,
        root: &Path,
        kill: Arc<KillSwitch>,
    ) -> Result<Self, String> {
        Self::new_impl(program, root, Some(kill))
    }

    fn new_impl(
        program: &Path,
        root: &Path,
        kill: Option<Arc<KillSwitch>>,
    ) -> Result<Self, String> {
        #[cfg(test)]
        let guard = real_lldb_serial::acquire();
        let temp = unique_temp_dir()?;
        let result = (|| -> Result<Self, String> {
            fs::write(temp.join("voxy_lldb_driver.py"), LLDB_DRIVER)
                .map_err(|error| format!("Cannot write LLDB driver: {error}"))?;
            let output = OutputFiles::new(&temp)
                .map_err(|error| format!("Cannot create debug output files: {error}"))?;
            let script = "script import os, sys; sys.path.insert(0, os.environ['VOXY_LLDB_DRIVER_DIR']); import voxy_lldb_driver as d; d.main()";
            let mut command = Command::new("lldb");
            command
                .arg("-b")
                .arg("-Q")
                .arg("--no-lldbinit")
                .arg("-o")
                .arg(script)
                .arg("--")
                .arg(program);
            Self::spawn(command, root, temp.clone(), output, kill)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&temp);
        }
        #[cfg(test)]
        let result = result.map(|mut backend| {
            backend.real_lldb_guard = Some(guard);
            backend
        });
        result
    }

    fn spawn(
        mut command: Command,
        root: &Path,
        temp: PathBuf,
        output: OutputFiles,
        kill: Option<Arc<KillSwitch>>,
    ) -> Result<Self, String> {
        command
            .current_dir(root)
            .env("VOXY_LLDB_DRIVER_DIR", &temp)
            .env("VOXY_PROJECT_ROOT", root)
            .env("LC_ALL", "C")
            .env("LANG", "C")
            .env_remove("VOXY_EDITOR_LIVE_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|error| {
            format!("Cannot start LLDB. Install Xcode Command Line Tools or LLDB. {error}")
        })?;
        let pid = child.id();
        if let Some(switch) = &kill {
            switch.set_debugger(pid);
        }
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let diagnostics = Arc::new(Mutex::new(String::new()));
        let stderr_reader =
            stderr.and_then(|stderr| spawn_stderr(stderr, Arc::clone(&diagnostics)));
        let Some(stdout) = stdout else {
            kill_group(pid);
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cannot capture LLDB output.".into());
        };
        let (sender, receiver) = mpsc::channel();
        let reader = spawn_reader(stdout, sender, root.to_path_buf());
        let reader = match reader {
            Ok(reader) => reader,
            Err(error) => {
                kill_group(pid);
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let mut backend = Self {
            #[cfg(test)]
            real_lldb_guard: None,
            child: Some(child),
            stdin,
            receiver,
            pending: VecDeque::new(),
            output,
            temp: Some(temp),
            reader: Some(reader),
            stderr_reader,
            diagnostics,
            launch_timeout: super::LAUNCH_TIMEOUT,
            command_timeout: super::COMMAND_TIMEOUT,
            pid: Some(pid),
            inferior_pid: None,
            breakpoints: Arc::new(Mutex::new(Vec::new())),
            kill,
            launched: false,
            shutdown: false,
        };
        if let Err(error) = backend.wait_ready() {
            backend.shutdown();
            return Err(error);
        }
        Ok(backend)
    }

    fn diagnostics_tail(&self) -> String {
        let text = self
            .diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            String::new()
        } else {
            format!(" Debugger output: {}", bound_text(trimmed, 400))
        }
    }

    fn eof_error(&self) -> String {
        format!(
            "The debugger exited unexpectedly.{}",
            self.diagnostics_tail()
        )
    }

    fn hint(&self, message: &str) -> String {
        if message.contains("timed out") || message.to_ascii_lowercase().contains("attach") {
            format!(
                "{message}{} On macOS enable Developer Tools (`sudo DevToolsSecurity -enable`) and run outside restrictive sandboxes so LLDB can attach.",
                self.diagnostics_tail()
            )
        } else {
            message.to_owned()
        }
    }

    fn wait_ready(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + self.command_timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.hint("LLDB did not start in time."));
            }
            match self.receiver.recv_timeout(remaining) {
                Ok(Wire::Ready) => return Ok(()),
                Ok(Wire::Error(message)) => return Err(self.hint(&message)),
                Ok(Wire::Eof) | Err(RecvTimeoutError::Disconnected) => return Err(self.eof_error()),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {
                    return Err(self.hint("LLDB did not start in time."));
                }
            }
        }
    }

    fn write(&mut self, value: &serde_json::Value) -> Result<(), String> {
        let Some(stdin) = &mut self.stdin else {
            return Err("The debugger is not running.".into());
        };
        let mut line = serde_json::to_string(value).map_err(|error| error.to_string())?;
        line.push('\n');
        stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.flush())
            .map_err(|error| {
                format!(
                    "Cannot talk to the debugger: {error}.{}",
                    self.diagnostics_tail()
                )
            })
    }

    fn wait_for_wire(
        &mut self,
        timeout: Duration,
        mut predicate: impl FnMut(&Wire) -> bool,
    ) -> Result<Wire, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Debugger command timed out.".into());
            }
            match self.receiver.recv_timeout(remaining) {
                Ok(Wire::Eof) | Err(RecvTimeoutError::Disconnected) => return Err(self.eof_error()),
                Ok(Wire::Error(message)) => return Err(message),
                Ok(Wire::Notice(message)) => return Err(message),
                Ok(wire) if predicate(&wire) => return Ok(wire),
                Ok(wire) => {
                    if let Some(event) = self.take_event(wire) {
                        self.pending.push_back(event);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn set_inferior(&mut self, pid: u32) {
        self.inferior_pid = (pid > 0).then_some(pid);
        if let (Some(kill), true) = (&self.kill, pid > 0) {
            kill.set_inferior(pid);
        }
    }

    fn clear_inferior(&mut self) {
        self.inferior_pid = None;
        if let Some(kill) = &self.kill {
            kill.clear_inferior();
        }
    }

    fn take_event(&mut self, wire: Wire) -> Option<BackendEvent> {
        match wire {
            Wire::Crashed(stop) => {
                self.clear_inferior();
                Some(BackendEvent::Crashed(stop))
            }
            Wire::Exited { code, success } => {
                self.clear_inferior();
                Some(BackendEvent::Exited { code, success })
            }
            other => wire_to_event(other),
        }
    }

    fn force_kill(&mut self) {
        self.stdin.take();
        if let Some(kill) = &self.kill {
            kill.kill_now();
            self.inferior_pid = None;
            self.pid = None;
        } else {
            if let Some(pid) = self.inferior_pid.take() {
                kill_pid(pid);
            }
            if let Some(pid) = self.pid.take() {
                kill_group(pid);
            }
        }
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.child = None;
    }

    /// Breakpoint resolution state reported by LLDB: `(id, resolved, locations)`.
    #[cfg(test)]
    pub(super) fn breakpoint_states(&self) -> Vec<(u64, bool, u32)> {
        self.breakpoints
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    #[cfg(test)]
    pub(crate) fn set_launch_timeout(&mut self, timeout: Duration) {
        self.launch_timeout = timeout;
    }
}

impl DebugBackend for LldbBackend {
    fn set_breakpoints(&mut self, breakpoints: &[Breakpoint]) -> Result<(), String> {
        self.write(&serde_json::json!({"cmd": "clear_breakpoints"}))?;
        self.wait_for_wire(self.command_timeout, |wire| matches!(wire, Wire::Cleared))?;
        if let Ok(mut states) = self.breakpoints.lock() {
            states.clear();
        }
        for breakpoint in breakpoints {
            self.write(&serde_json::json!({
                "cmd": "set_breakpoint",
                "id": breakpoint.id,
                "file": breakpoint.rel,
                "line": breakpoint.line,
                "condition": breakpoint.condition,
            }))?;
            let wire = self.wait_for_wire(
                self.command_timeout,
                |wire| matches!(wire, Wire::Breakpoint { id, .. } if *id == breakpoint.id),
            )?;
            if let Wire::Breakpoint {
                id,
                resolved,
                locations,
            } = wire
                && let Ok(mut states) = self.breakpoints.lock()
            {
                states.push((id, resolved, locations));
            }
        }
        Ok(())
    }

    fn launch(&mut self, spec: &LaunchSpec) -> Result<(), String> {
        if self.launched {
            return Err("The debug session is already running.".into());
        }
        self.write(&serde_json::json!({
            "cmd": "launch",
            "args": spec.args,
            "cwd": spec.cwd.display().to_string(),
            "stdout": self.output.stdout_path().display().to_string(),
            "stderr": self.output.stderr_path().display().to_string(),
            "stop_at_entry": spec.stop_at_entry,
        }))?;
        let timeout = self.launch_timeout;
        match self.wait_for_wire(timeout, |wire| matches!(wire, Wire::Launched { .. })) {
            Ok(Wire::Launched { pid }) => {
                self.set_inferior(pid);
                self.launched = true;
                Ok(())
            }
            Ok(_) => Err("Unexpected debugger launch response.".into()),
            Err(error) => {
                let message = self.hint(&error);
                self.force_kill();
                Err(message)
            }
        }
    }

    fn command(&mut self, command: DebugCommand) -> Result<(), String> {
        let name = match command {
            DebugCommand::Continue => "continue",
            DebugCommand::Pause => "pause",
            DebugCommand::StepOver => "step_over",
            DebugCommand::StepInto => "step_into",
            DebugCommand::StepOut => "step_out",
            DebugCommand::Terminate => "terminate",
        };
        self.write(&serde_json::json!({"cmd": name}))
    }

    fn attach_kill_switch(&mut self, switch: Arc<KillSwitch>) {
        if let Some(pid) = self.pid {
            switch.set_debugger(pid);
        }
        if let Some(pid) = self.inferior_pid {
            switch.set_inferior(pid);
        }
        self.kill = Some(switch);
    }

    fn add_watchpoint(&mut self, watchpoint: &Watchpoint) -> Result<(), String> {
        self.write(&serde_json::json!({
            "cmd": "watch_add",
            "id": watchpoint.id,
            "target": watchpoint.target,
            "size": watchpoint.size,
        }))?;
        self.wait_for_wire(
            self.command_timeout,
            |wire| matches!(wire, Wire::Watchpoint { id, .. } if *id == watchpoint.id),
        )?;
        Ok(())
    }

    fn remove_watchpoint(&mut self, id: u64) -> Result<(), String> {
        self.write(&serde_json::json!({"cmd": "watch_remove", "id": id}))?;
        self.wait_for_wire(
            self.command_timeout,
            |wire| matches!(wire, Wire::WatchpointRemoved { id: removed } if *removed == id),
        )?;
        Ok(())
    }

    fn evaluate(&mut self, expression: &str) -> Result<InspectValue, String> {
        self.write(&serde_json::json!({"cmd": "eval", "expression": expression}))?;
        let wire = self.wait_for_wire(self.command_timeout, |wire| {
            matches!(wire, Wire::Evaluation { .. })
        })?;
        match wire {
            Wire::Evaluation { type_name, value } => Ok(InspectValue { type_name, value }),
            _ => Err("Unexpected debugger evaluation response.".into()),
        }
    }

    fn read_memory(&mut self, target: &str, bytes: usize) -> Result<MemoryDump, String> {
        self.write(&serde_json::json!({"cmd": "memory", "target": target, "bytes": bytes}))?;
        let wire = self.wait_for_wire(self.command_timeout, |wire| {
            matches!(wire, Wire::Memory { .. })
        })?;
        match wire {
            Wire::Memory { address, bytes } => Ok(MemoryDump { address, bytes }),
            _ => Err("Unexpected debugger memory response.".into()),
        }
    }

    fn select_location(
        &mut self,
        thread_id: u32,
        frame_index: usize,
    ) -> Result<super::DebugStop, String> {
        self.write(&serde_json::json!({
            "cmd": "select",
            "thread": thread_id,
            "frame": frame_index,
        }))?;
        let wire = self.wait_for_wire(self.command_timeout, |wire| {
            matches!(wire, Wire::Selected(_))
        })?;
        match wire {
            Wire::Selected(stop) => Ok(stop),
            _ => Err("Unexpected debugger selection response.".into()),
        }
    }

    fn poll(&mut self, timeout: Duration) -> Result<Option<BackendEvent>, String> {
        if let Some(event) = self.pending.pop_front() {
            return Ok(Some(event));
        }
        if self.shutdown {
            return Ok(None);
        }
        match self.receiver.recv_timeout(timeout) {
            Ok(Wire::Eof) | Err(RecvTimeoutError::Disconnected) => Err(self.eof_error()),
            Ok(wire) => Ok(self.take_event(wire)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
        }
    }

    fn drain_output(&mut self) -> DebugOutput {
        self.output.drain()
    }

    fn shutdown(&mut self) {
        if self.shutdown {
            return;
        }
        self.shutdown = true;
        let _ = self.write(&serde_json::json!({"cmd": "quit"}));
        self.stdin.take();
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(1);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() >= deadline => {
                        if let Some(pid) = self.inferior_pid.take() {
                            kill_pid(pid);
                        }
                        if let Some(pid) = self.pid.take() {
                            kill_group(pid);
                        }
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    Ok(None) => thread::sleep(Duration::from_millis(10)),
                    Err(_) => break,
                }
            }
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        if let Some(stderr) = self.stderr_reader.take() {
            let _ = stderr.join();
        }
        if let Some(temp) = self.temp.take() {
            let _ = fs::remove_dir_all(temp);
        }
        if let Some(kill) = &self.kill {
            kill.clear();
        }
    }
}

impl Drop for LldbBackend {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_browser::rust_game::debug::{MAX_FUNCTION_CHARS, MAX_TEXT_CHARS};
    use std::time::Duration;

    fn root() -> PathBuf {
        std::env::temp_dir()
    }

    #[test]
    fn wire_parser_maps_stops_and_bounds_payloads() {
        let root = root();
        let line = serde_json::json!({
            "event": "stopped",
            "reason": "breakpoint",
            "breakpoint": 7,
            "thread": {"id": 3, "name": "main"},
            "frames": [
                {"index": 0, "function": "main::add", "file": format!("{}/src/main.rs", root.display()), "line": 12},
                {"index": 1, "function": "main::compute", "file": "/usr/lib/rust/std.rs", "line": 4}
            ],
            "locals": [
                {"name": "b", "type": "i32", "value": "2", "argument": true},
                {"name": "a", "type": "i32", "value": "1", "argument": true},
                {"name": "tmp", "type": "String", "value": "x".repeat(1000), "argument": false}
            ],
            "frames_truncated": false,
            "locals_truncated": false
        })
        .to_string();
        let wire = parse_wire(&line, &root).expect("parsed");
        let Wire::Stopped(stop) = wire else {
            panic!("expected stop");
        };
        assert_eq!(stop.reason, StopReason::Breakpoint);
        assert_eq!(stop.thread.id, 3);
        assert_eq!(stop.thread.name, "main");
        assert_eq!(stop.frames[0].function, "main::add");
        assert_eq!(stop.frames[0].file.as_deref(), Some("src/main.rs"));
        assert_eq!(stop.frames[0].line, Some(12));
        assert_eq!(stop.frames[1].file.as_deref(), Some("std.rs"));
        assert_eq!(stop.breakpoint, Some(7));
        assert_eq!(stop.locals[0].name, "a");
        assert_eq!(stop.locals[1].name, "b");
        assert!(stop.locals[2].value.chars().count() <= MAX_TEXT_CHARS + 1);
    }

    #[test]
    fn wire_parser_rejects_bad_and_unknown_events() {
        let root = root();
        assert!(parse_wire("not json", &root).is_none());
        assert!(parse_wire("{}", &root).is_none());
        assert!(parse_wire(r#"{"event":"mystery"}"#, &root).is_none());
        let exited = parse_wire(
            r#"{"event":"exited","code":3,"success":false,"killed":false}"#,
            &root,
        )
        .expect("exited");
        assert!(matches!(
            wire_to_event(exited),
            Some(BackendEvent::Exited {
                code: Some(3),
                success: false
            })
        ));
        let error = parse_wire(r#"{"event":"error","message":"boom"}"#, &root).expect("error");
        assert!(matches!(wire_to_event(error), Some(BackendEvent::Error(ref m)) if m == "boom"));
        let locals: Vec<serde_json::Value> = (0..MAX_LOCALS + 2)
            .map(|index| serde_json::json!({"name": format!("x{index}"), "value": "1"}))
            .collect();
        let truncated = serde_json::json!({
            "event": "stopped",
            "reason": "step",
            "frames": vec![serde_json::json!({"function": "f", "file": "a.rs", "line": 1}); MAX_FRAMES + 2],
            "locals": locals,
        })
        .to_string();
        let Wire::Stopped(stop) = parse_wire(&truncated, &root).expect("stop") else {
            panic!("expected stop");
        };
        assert_eq!(stop.frames.len(), MAX_FRAMES);
        assert_eq!(stop.locals.len(), MAX_LOCALS);
        assert!(stop.frames_truncated);
        assert!(stop.locals_truncated);
    }

    #[test]
    fn wire_parser_clips_thread_and_function_names() {
        let root = root();
        let line = serde_json::json!({
            "event": "stopped",
            "reason": "signal",
            "thread": {"id": 99999999999_u64, "name": "t".repeat(500)},
            "frames": [{"function": "f".repeat(500), "file": "/tmp/x.rs", "line": 0}],
            "locals": [],
        })
        .to_string();
        let Wire::Stopped(stop) = parse_wire(&line, &root).expect("stop") else {
            panic!("expected stop");
        };
        assert_eq!(stop.thread.id, u32::MAX);
        assert!(stop.thread.name.chars().count() <= 81);
        assert!(stop.frames[0].function.chars().count() <= MAX_FUNCTION_CHARS + 1);
        assert_eq!(stop.frames[0].line, None);
        assert_eq!(stop.frames[0].file.as_deref(), Some("x.rs"));
    }

    #[test]
    fn wire_parser_maps_error_and_killed_exit() {
        let root = root();
        let killed = parse_wire(
            r#"{"event":"exited","code":null,"success":false,"killed":true}"#,
            &root,
        )
        .expect("killed");
        assert!(matches!(
            wire_to_event(killed),
            Some(BackendEvent::Exited {
                code: None,
                success: false
            })
        ));
        let crashed = parse_wire(
            r#"{"event":"crashed","reason":"signal","thread":{"id":1,"name":"main"},"frames":[],"locals":[]}"#,
            &root,
        )
        .expect("crashed");
        assert!(matches!(
            wire_to_event(crashed),
            Some(BackendEvent::Crashed(_))
        ));
    }

    #[test]
    fn output_files_capture_bounded_tail() {
        let dir = unique_temp_dir().unwrap();
        let mut files = OutputFiles::new(&dir).unwrap();
        fs::write(files.stdout_path(), "hello ").unwrap();
        fs::write(files.stderr_path(), "warn\n").unwrap();
        let output = files.drain();
        assert_eq!(output.stdout, "hello ");
        assert_eq!(output.stderr, "warn\n");
        let mut extra = fs::OpenOptions::new()
            .append(true)
            .open(files.stdout_path())
            .unwrap();
        extra.write_all(b"world").unwrap();
        let output = files.drain();
        assert_eq!(output.stdout, "hello world");
        let huge = "z".repeat(super::super::MAX_LOG_BYTES + 100);
        fs::write(files.stdout_path(), &huge).unwrap();
        let output = files.drain();
        assert!(output.stdout.len() <= super::super::MAX_LOG_BYTES);
        assert!(output.stdout_truncated);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lldb_backend_handles_protocol_without_launching_when_driver_is_stubbed() {
        // The LLDB executable is not required for wire-framing tests; a stub
        // speaking the same protocol exercises startup, breakpoints and quit.
        let dir = unique_temp_dir().unwrap();
        let stub = dir.join("stub.py");
        fs::write(
            &stub,
            r#"
import json, sys
def emit(x):
    print("VOXYDBG " + json.dumps(x), flush=True)
emit({"event": "ready"})
bps = []
for line in sys.stdin:
    req = json.loads(line)
    cmd = req.get("cmd")
    if cmd == "clear_breakpoints":
        bps = []
        emit({"event": "cleared"})
    elif cmd == "set_breakpoint":
        bps.append(req["id"])
        emit({"event": "breakpoint", "id": req["id"], "resolved": True, "locations": 1})
    elif cmd == "quit":
        break
"#,
        )
        .unwrap();
        let root = root();
        let output_dir = dir.join("out");
        fs::create_dir(&output_dir).unwrap();
        let output = OutputFiles::new(&output_dir).unwrap();
        let mut command = Command::new("python3");
        command.arg(&stub);
        let backend = LldbBackend::spawn(command, &root, dir.clone(), output, None);
        let mut backend = backend.expect("stub backend");
        let breakpoints = vec![Breakpoint {
            id: 1,
            rel: "src/main.rs".into(),
            line: 3,
            condition: None,
        }];
        backend.set_breakpoints(&breakpoints).unwrap();
        assert_eq!(backend.breakpoint_states(), vec![(1, true, 1)]);
        backend.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lldb_backend_times_out_when_driver_never_launches() {
        let dir = unique_temp_dir().unwrap();
        let stub = dir.join("silent.py");
        fs::write(
            &stub,
            r#"
import sys, time
print("VOXYDBG " + '{"event": "ready"}', flush=True)
for line in sys.stdin:
    time.sleep(5)
"#,
        )
        .unwrap();
        let root = root();
        let output_dir = dir.join("out");
        fs::create_dir(&output_dir).unwrap();
        let output = OutputFiles::new(&output_dir).unwrap();
        let mut command = Command::new("python3");
        command.arg(&stub);
        let mut backend =
            LldbBackend::spawn(command, &root, dir.clone(), output, None).expect("stub backend");
        backend.set_launch_timeout(Duration::from_millis(150));
        let spec = LaunchSpec {
            program: PathBuf::from("/nonexistent"),
            args: Vec::new(),
            cwd: root.clone(),
            stop_at_entry: false,
        };
        let error = backend.launch(&spec).unwrap_err();
        assert!(error.contains("timed out"), "{error}");
        assert!(error.contains("Developer Tools"), "{error}");
        backend.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lldb_backend_reports_missing_program_as_error() {
        let dir = unique_temp_dir().unwrap();
        let output_dir = dir.join("out");
        fs::create_dir(&output_dir).unwrap();
        let output = OutputFiles::new(&output_dir).unwrap();
        let stub = dir.join("error.py");
        fs::write(
            &stub,
            "import sys\nprint('VOXYDBG {\"event\": \"ready\"}', flush=True)\nprint('VOXYDBG {\"event\": \"error\", \"message\": \"attach failed\"}', flush=True)\nsys.stdin.read()\n",
        )
        .unwrap();
        let mut command = Command::new("python3");
        command.arg(&stub);
        let mut backend =
            LldbBackend::spawn(command, &root(), dir.clone(), output, None).expect("stub backend");
        let spec = LaunchSpec {
            program: PathBuf::from("/nonexistent"),
            args: Vec::new(),
            cwd: root(),
            stop_at_entry: false,
        };
        let error = backend.launch(&spec).unwrap_err();
        assert!(error.contains("attach failed"), "{error}");
        backend.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    fn compile_fixture(dir: &Path, source: &str) -> Option<PathBuf> {
        fs::create_dir_all(dir.join("src")).ok()?;
        fs::write(dir.join("src/main.rs"), source).ok()?;
        let healthy = Command::new("lldb")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !healthy {
            return None;
        }
        let status = Command::new("rustc")
            .args(["-g", "-C", "opt-level=0", "src/main.rs", "-o", "fixture"])
            .current_dir(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()?;
        status.success().then(|| dir.join("fixture"))
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn lldb_backend_resolves_source_breakpoints_against_real_lldb() {
        let dir = unique_temp_dir().unwrap();
        let Some(program) = compile_fixture(&dir, "fn main() {\n    println!(\"resolved\");\n}\n")
        else {
            let _ = fs::remove_dir_all(&dir);
            return;
        };
        let mut backend = LldbBackend::new(&program, &dir).expect("real LLDB backend");
        backend
            .set_breakpoints(&[Breakpoint {
                id: 7,
                rel: "src/main.rs".into(),
                line: 1,
                condition: None,
            }])
            .expect("resolve breakpoint");
        let states = backend.breakpoint_states();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].0, 7);
        assert!(states[0].1, "breakpoint unresolved: {states:?}");
        assert!(states[0].2 >= 1, "breakpoint locations: {states:?}");
        backend.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    const REAL_SESSION_SOURCE: &str = r#"#[inline(never)]
fn add(a: i32, b: i32) -> i32 {
    let sum = a + b;
    sum
}
#[inline(never)]
fn compute(seed: i32) -> i32 {
    let mut total = seed;
    for i in 0..3 {
        total = add(total, i);
    }
    total
}
fn main() {
    println!("smoke-start");
    let result = compute(5);
    println!("smoke-result={result}");
}
"#;

    #[cfg(target_os = "macos")]
    #[test]
    fn lldb_real_session_stops_at_entry_and_continues_to_exit() {
        let dir = unique_temp_dir().unwrap();
        let program = compile_fixture(&dir, "fn main() {\n    println!(\"entry-ok\");\n}\n")
            .expect("compile fixture");
        let mut backend = LldbBackend::new(&program, &dir).expect("LLDB backend");
        backend.set_launch_timeout(Duration::from_secs(8));
        backend
            .launch(&LaunchSpec {
                program,
                args: Vec::new(),
                cwd: dir.clone(),
                stop_at_entry: true,
            })
            .expect("launch under LLDB");
        let event = pump_lldb_until(&mut backend, |event| {
            matches!(
                event,
                BackendEvent::Stopped(_) | BackendEvent::Exited { .. }
            )
        });
        let BackendEvent::Stopped(stop) = event else {
            panic!("expected entry stop, got {event:?}");
        };
        assert_eq!(stop.reason, StopReason::Entry);
        assert!(
            stop.frames.iter().any(|frame| frame.function == "main"),
            "frames: {:?}",
            stop.frames
        );
        backend.command(DebugCommand::Continue).expect("continue");
        let event = pump_lldb_until(&mut backend, |event| {
            matches!(
                event,
                BackendEvent::Exited { .. } | BackendEvent::Stopped(_)
            )
        });
        let BackendEvent::Exited { code, success } = event else {
            panic!("unexpected stop: {event:?}");
        };
        assert_eq!(code, Some(0));
        assert!(success);
        let output = backend.drain_output();
        assert!(
            output.stdout.contains("entry-ok"),
            "stdout: {:?}",
            output.stdout
        );
        backend.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    fn pump_lldb_until(
        backend: &mut LldbBackend,
        mut predicate: impl FnMut(&BackendEvent) -> bool,
    ) -> BackendEvent {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            match backend.poll(Duration::from_millis(50)).expect("poll") {
                Some(event) if predicate(&event) => return event,
                Some(BackendEvent::Error(error)) => panic!("debugger error: {error}"),
                Some(_) => {}
                None if Instant::now() >= deadline => panic!("timed out waiting for LLDB event"),
                None => {}
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn lldb_real_session_breaks_steps_reports_stack_locals_and_output() {
        let dir = unique_temp_dir().unwrap();
        let program = compile_fixture(&dir, REAL_SESSION_SOURCE).expect("compile fixture");
        let mut backend = LldbBackend::new(&program, &dir).expect("LLDB backend");
        backend.set_launch_timeout(Duration::from_secs(8));
        backend
            .set_breakpoints(&[Breakpoint {
                id: 1,
                rel: "src/main.rs".into(),
                line: 3,
                condition: None,
            }])
            .expect("set breakpoint");
        backend
            .launch(&LaunchSpec {
                program,
                args: Vec::new(),
                cwd: dir.clone(),
                stop_at_entry: false,
            })
            .expect("launch under LLDB");
        let event = pump_lldb_until(&mut backend, |event| {
            matches!(
                event,
                BackendEvent::Stopped(_) | BackendEvent::Exited { .. }
            )
        });
        let BackendEvent::Stopped(stopped) = event else {
            panic!("program exited before breakpoint: {event:?}");
        };
        assert_eq!(stopped.reason, StopReason::Breakpoint);
        assert!(
            stopped
                .frames
                .iter()
                .any(|frame| frame.function.contains("add"))
        );
        assert!(
            stopped
                .frames
                .iter()
                .any(|frame| frame.function.contains("compute"))
        );
        assert!(
            stopped
                .locals
                .iter()
                .any(|local| local.name == "a" && local.argument)
        );
        assert!(
            stopped
                .locals
                .iter()
                .any(|local| local.name == "b" && local.argument)
        );
        let output = backend.drain_output();
        assert!(
            output.stdout.contains("smoke-start"),
            "stdout: {:?}",
            output.stdout
        );
        backend.command(DebugCommand::StepOver).expect("step over");
        let event = pump_lldb_until(&mut backend, |event| {
            matches!(
                event,
                BackendEvent::Stopped(_) | BackendEvent::Exited { .. }
            )
        });
        let BackendEvent::Stopped(step) = event else {
            panic!("exited while stepping: {event:?}");
        };
        assert_eq!(step.reason, StopReason::Step);
        // `add` is called three times; remove the breakpoint before continuing.
        backend.set_breakpoints(&[]).expect("clear breakpoints");
        backend.command(DebugCommand::Continue).expect("continue");
        let event = pump_lldb_until(&mut backend, |event| {
            matches!(
                event,
                BackendEvent::Exited { .. } | BackendEvent::Stopped(_)
            )
        });
        let BackendEvent::Exited { code, success } = event else {
            panic!("unexpected stop: {event:?}");
        };
        assert_eq!(code, Some(0));
        assert!(success);
        let output = backend.drain_output();
        assert!(
            output.stdout.contains("smoke-result=8"),
            "stdout: {:?}",
            output.stdout
        );
        backend.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
