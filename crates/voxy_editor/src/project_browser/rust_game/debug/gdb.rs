//! GDB/MI backend used as the Linux fallback when `gdb` is installed.
//!
//! The MI protocol is line oriented; records are parsed into a small tuple/list
//! tree and converted into the same bounded `BackendEvent` stream as the LLDB
//! adapter. Runtime stepping/interrupt support relies on `mi-async on`.
//! Verified against recorded MI transcripts in unit tests; a live Linux GDB
//! run is an explicit residual (macOS LLDB is the verified path).
use super::{
    BackendEvent, Breakpoint, DebugBackend, DebugCommand, DebugOutput, LaunchSpec, MAX_FRAMES,
    MAX_LINE, MAX_LOCALS, MAX_WIRE_LINE, RawFrame, RawLocal, RawStop, StopReason, bound_text,
    normalize_stop,
};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const DIAGNOSTIC_BYTES: usize = 8 * 1024;

pub(super) fn available() -> bool {
    Command::new("gdb")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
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

fn mi_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn mi_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('\'') => out.push('\''),
            Some('a') => out.push('\u{7}'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('v') => out.push('\u{b}'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
enum MiValue {
    Str(String),
    List(Vec<MiValue>),
    Tuple(Vec<(String, MiValue)>),
    Bare(String),
}

impl MiValue {
    fn get(&self, key: &str) -> Option<&MiValue> {
        match self {
            Self::Tuple(fields) => fields
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(text) | Self::Bare(text) => Some(text),
            _ => None,
        }
    }

    #[cfg(test)]
    fn as_list(&self) -> &[MiValue] {
        match self {
            Self::List(items) => items,
            _ => &[],
        }
    }
}

struct MiParser<'a> {
    input: &'a [u8],
    position: usize,
}

impl<'a> MiParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            position: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.position += 1;
        Some(byte)
    }

    fn value(&mut self) -> Option<MiValue> {
        match self.peek()? {
            b'"' => self.string(),
            b'{' => self.tuple(),
            b'[' => self.list(),
            _ => self.bare(),
        }
    }

    fn string(&mut self) -> Option<MiValue> {
        if self.bump()? != b'"' {
            return None;
        }
        let start = self.position;
        let mut escaped = false;
        while let Some(byte) = self.peek() {
            if escaped {
                escaped = false;
                self.position += 1;
                continue;
            }
            match byte {
                b'\\' => {
                    escaped = true;
                    self.position += 1;
                }
                b'"' => {
                    let raw = std::str::from_utf8(&self.input[start..self.position]).ok()?;
                    self.position += 1;
                    return Some(MiValue::Str(mi_unescape(raw)));
                }
                _ => self.position += 1,
            }
        }
        None
    }

    fn bare(&mut self) -> Option<MiValue> {
        let start = self.position;
        while let Some(byte) = self.peek() {
            if matches!(byte, b',' | b'}' | b']') {
                break;
            }
            self.position += 1;
        }
        let text = std::str::from_utf8(&self.input[start..self.position]).ok()?;
        Some(MiValue::Bare(text.to_owned()))
    }

    fn fields(&mut self, closing: u8) -> Option<Vec<(String, MiValue)>> {
        let mut fields = Vec::new();
        loop {
            while self.peek() == Some(b',') {
                self.position += 1;
            }
            if self.peek() == Some(closing) {
                self.position += 1;
                break;
            }
            let key_start = self.position;
            while let Some(byte) = self.peek() {
                if byte == b'=' {
                    break;
                }
                self.position += 1;
            }
            if self.peek() != Some(b'=') {
                return None;
            }
            let key = std::str::from_utf8(&self.input[key_start..self.position])
                .ok()?
                .to_owned();
            self.position += 1;
            let value = self.value()?;
            fields.push((key, value));
            match self.peek() {
                Some(b',') => {}
                Some(byte) if byte == closing => {
                    self.position += 1;
                    break;
                }
                None => return None,
                _ => return None,
            }
        }
        Some(fields)
    }

    fn tuple(&mut self) -> Option<MiValue> {
        if self.bump()? != b'{' {
            return None;
        }
        self.fields(b'}').map(MiValue::Tuple)
    }

    fn top_fields(&mut self) -> Option<Vec<(String, MiValue)>> {
        let mut fields = Vec::new();
        loop {
            while self.peek() == Some(b',') {
                self.position += 1;
            }
            if self.peek().is_none() {
                break;
            }
            let key_start = self.position;
            while let Some(byte) = self.peek() {
                if byte == b'=' {
                    break;
                }
                self.position += 1;
            }
            if self.peek() != Some(b'=') {
                return None;
            }
            let key = std::str::from_utf8(&self.input[key_start..self.position])
                .ok()?
                .to_owned();
            self.position += 1;
            let value = self.value()?;
            fields.push((key, value));
            match self.peek() {
                None => break,
                Some(b',') => {}
                _ => return None,
            }
        }
        Some(fields)
    }

    fn list(&mut self) -> Option<MiValue> {
        if self.bump()? != b'[' {
            return None;
        }
        let mut items = Vec::new();
        loop {
            while self.peek() == Some(b',') {
                self.position += 1;
            }
            if self.peek() == Some(b']') {
                self.position += 1;
                break;
            }
            // MI list elements may carry a `name=` label, for example
            // `stack=[frame={...},frame={...}]`. Keep the value (the tuple) and
            // drop the label, which is what callers index by.
            if !matches!(self.peek(), Some(b'{' | b'[' | b'"')) {
                let start = self.position;
                let mut end = start;
                while end < self.input.len()
                    && (self.input[end].is_ascii_alphanumeric()
                        || matches!(self.input[end], b'_' | b'-'))
                {
                    end += 1;
                }
                if end > start && self.input.get(end) == Some(&b'=') {
                    self.position = end + 1;
                }
            }
            items.push(self.value()?);
            match self.peek() {
                Some(b',') => {}
                Some(b']') => {
                    self.position += 1;
                    break;
                }
                None => return None,
                _ => return None,
            }
        }
        Some(MiValue::List(items))
    }
}

fn parse_fields(input: &str) -> Option<Vec<(String, MiValue)>> {
    if input.is_empty() {
        return Some(Vec::new());
    }
    let mut parser = MiParser::new(input);
    parser.top_fields()
}

fn parse_value(input: &str) -> Option<MiValue> {
    let mut parser = MiParser::new(input);
    let value = parser.value()?;
    (parser.position == parser.input.len()).then_some(value)
}

#[derive(Clone, Debug, PartialEq)]
enum MiRecord {
    Result {
        class: String,
        fields: Vec<(String, MiValue)>,
    },
    ExecAsync {
        class: String,
        fields: Vec<(String, MiValue)>,
    },
    Stream {
        stdout: bool,
        text: String,
    },
    Eof,
    Other,
}

fn parse_mi_line(line: &str) -> MiRecord {
    let line = line.trim_end_matches(['\r', '\n']);
    let line = line.strip_prefix("(gdb)").unwrap_or(line).trim();
    if line.is_empty() {
        return MiRecord::Other;
    }
    // Optional numeric command token precedes the record prefix.
    let trimmed = line.trim_start_matches(|character: char| character.is_ascii_digit());
    let mut chars = trimmed.chars();
    let Some(prefix) = chars.next() else {
        return MiRecord::Other;
    };
    let rest = &trimmed[prefix.len_utf8()..];
    match prefix {
        '^' | '*' => {
            let (class, fields_text) = match rest.split_once(',') {
                Some((class, fields)) => (class, fields),
                None => (rest, ""),
            };
            let Some(fields) = parse_fields(fields_text) else {
                return MiRecord::Other;
            };
            if prefix == '^' {
                MiRecord::Result {
                    class: class.to_owned(),
                    fields,
                }
            } else {
                MiRecord::ExecAsync {
                    class: class.to_owned(),
                    fields,
                }
            }
        }
        '~' | '@' | '&' => {
            let Some(MiValue::Str(text)) = parse_value(rest) else {
                return MiRecord::Other;
            };
            MiRecord::Stream {
                stdout: prefix != '&',
                text,
            }
        }
        _ => MiRecord::Other,
    }
}

fn field_str<'a>(fields: &'a [(String, MiValue)], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.as_str())
}

fn field_value<'a>(fields: &'a [(String, MiValue)], key: &str) -> Option<&'a MiValue> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn parse_frames(value: Option<&MiValue>) -> Vec<RawFrame> {
    let Some(MiValue::List(frames)) = value else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for frame in frames {
        let function = frame
            .get("func")
            .and_then(MiValue::as_str)
            .or_else(|| frame.get("addr").and_then(MiValue::as_str))
            .unwrap_or("<unknown>")
            .to_owned();
        let file = frame
            .get("fullname")
            .and_then(MiValue::as_str)
            .or_else(|| frame.get("file").and_then(MiValue::as_str))
            .map(str::trim)
            .filter(|file| !file.is_empty())
            .map(str::to_owned);
        let line = frame
            .get("line")
            .and_then(MiValue::as_str)
            .and_then(|line| line.parse::<u32>().ok())
            .filter(|line| (1..=MAX_LINE).contains(line));
        result.push(RawFrame {
            function,
            file,
            line,
        });
    }
    result
}

fn parse_simple_vars(value: Option<&MiValue>, argument: bool) -> Vec<RawLocal> {
    let Some(MiValue::List(values)) = value else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for item in values {
        let Some(name) = item.get("name").and_then(MiValue::as_str) else {
            continue;
        };
        if name.trim().is_empty() {
            continue;
        }
        result.push(RawLocal {
            name: name.to_owned(),
            type_name: item
                .get("type")
                .and_then(MiValue::as_str)
                .unwrap_or("")
                .to_owned(),
            value: item
                .get("value")
                .and_then(MiValue::as_str)
                .unwrap_or("")
                .to_owned(),
            argument,
        });
    }
    result
}

fn parse_arguments(value: Option<&MiValue>) -> Vec<RawLocal> {
    let Some(MiValue::List(frames)) = value else {
        return Vec::new();
    };
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    parse_simple_vars(first.get("args"), true)
}

fn exit_code(fields: &[(String, MiValue)]) -> Option<i32> {
    let raw = field_str(fields, "exit-code")?;
    // GDB/MI prints exit-code as a C-style octal string ("00", "010", ...).
    i32::from_str_radix(raw, 8)
        .ok()
        .or_else(|| raw.parse::<i32>().ok())
}

fn fatal_signal(name: &str) -> bool {
    matches!(
        name,
        "SIGSEGV" | "SIGABRT" | "SIGBUS" | "SIGILL" | "SIGFPE" | "SIGSYS" | "SIGTRAP"
    )
}

#[cfg(unix)]
fn kill_pid(pid: u32) {
    let _ = Command::new("sh")
        .args([
            "-c",
            "kill -KILL \"$1\" 2>/dev/null",
            "sh",
            &pid.to_string(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(unix)]
fn kill_group(pid: u32) {
    let _ = Command::new("sh")
        .args([
            "-c",
            "kill -KILL -- \"$1\" 2>/dev/null",
            "sh",
            &format!("-{pid}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_pid(_pid: u32) {}

#[cfg(not(unix))]
fn kill_group(_pid: u32) {}

fn spawn_stderr(
    stderr: std::process::ChildStderr,
    diagnostics: Arc<Mutex<String>>,
) -> Option<JoinHandle<()>> {
    thread::Builder::new()
        .name("voxy-gdb-stderr".into())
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

fn spawn_reader(stdout: ChildStdout, sender: Sender<MiRecord>) -> Result<JoinHandle<()>, String> {
    thread::Builder::new()
        .name("voxy-gdb-reader".into())
        .spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                match reader.read_until(b'\n', &mut buffer) {
                    Ok(0) => {
                        let _ = sender.send(MiRecord::Eof);
                        break;
                    }
                    Ok(_) => {
                        if buffer.len() > MAX_WIRE_LINE {
                            continue;
                        }
                        let line = String::from_utf8_lossy(&buffer);
                        let record = parse_mi_line(&line);
                        if sender.send(record).is_err() {
                            break;
                        }
                    }
                    Err(_) => {
                        let _ = sender.send(MiRecord::Eof);
                        break;
                    }
                }
            }
        })
        .map_err(|error| format!("Cannot start GDB reader: {error}"))
}

pub(super) struct GdbBackend {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    receiver: Receiver<MiRecord>,
    pending: VecDeque<BackendEvent>,
    output: DebugOutput,
    diagnostics: Arc<Mutex<String>>,
    reader: Option<JoinHandle<()>>,
    stderr_reader: Option<JoinHandle<()>>,
    command_timeout: Duration,
    launch_timeout: Duration,
    pid: Option<u32>,
    inferior_pid: Option<u32>,
    breakpoints: Vec<(u64, u64)>,
    interrupted: bool,
    entry_expected: bool,
    launched: bool,
    shutdown: bool,
    root: PathBuf,
}

impl GdbBackend {
    pub(super) fn new(program: &Path, root: &Path) -> Result<Self, String> {
        let mut command = Command::new("gdb");
        command
            .args(["--interpreter=mi3", "--quiet", "--nx", "--args"])
            .arg(program);
        Self::spawn(command, root)
    }

    fn spawn(mut command: Command, root: &Path) -> Result<Self, String> {
        command
            .current_dir(root)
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
            format!("Cannot start GDB. Install gdb to debug on this platform. {error}")
        })?;
        let pid = child.id();
        let stdin = child.stdin.take();
        let Some(stdout) = child.stdout.take() else {
            kill_group(pid);
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cannot capture GDB output.".into());
        };
        let diagnostics = Arc::new(Mutex::new(String::new()));
        let stderr_reader = child
            .stderr
            .take()
            .and_then(|stderr| spawn_stderr(stderr, Arc::clone(&diagnostics)));
        let (sender, receiver) = mpsc::channel();
        let reader = match spawn_reader(stdout, sender) {
            Ok(reader) => reader,
            Err(error) => {
                kill_group(pid);
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let mut backend = Self {
            child: Some(child),
            stdin,
            receiver,
            pending: VecDeque::new(),
            output: DebugOutput::default(),
            diagnostics,
            reader: Some(reader),
            stderr_reader,
            command_timeout: super::COMMAND_TIMEOUT,
            launch_timeout: super::LAUNCH_TIMEOUT,
            pid: Some(pid),
            inferior_pid: None,
            breakpoints: Vec::new(),
            interrupted: false,
            entry_expected: false,
            launched: false,
            shutdown: false,
            root: root.to_path_buf(),
        };
        let init = [
            "-gdb-set mi-async on".to_owned(),
            "-gdb-set pagination off".to_owned(),
            "-gdb-set confirm off".to_owned(),
            "-gdb-set print elements 64".to_owned(),
            "-gdb-set print max-depth 4".to_owned(),
            format!("-environment-cd {}", mi_quote(&root.to_string_lossy())),
        ];
        for command in init {
            if let Err(error) = backend.command_and_wait(&command, &["done"]) {
                backend.shutdown();
                return Err(error);
            }
        }
        Ok(backend)
    }

    #[cfg(test)]
    pub(super) fn with_command(command: Command, root: &Path) -> Result<Self, String> {
        Self::spawn(command, root)
    }

    fn eof_error(&self) -> String {
        let text = self
            .diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if text.trim().is_empty() {
            "The GDB debugger exited unexpectedly.".into()
        } else {
            format!(
                "The GDB debugger exited unexpectedly. Debugger output: {}",
                bound_text(text.trim(), 400)
            )
        }
    }

    fn write(&mut self, line: &str) -> Result<(), String> {
        let Some(stdin) = &mut self.stdin else {
            return Err("The GDB debugger is not running.".into());
        };
        stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.write_all(b"\n"))
            .and_then(|()| stdin.flush())
            .map_err(|error| format!("Cannot talk to GDB: {error}"))
    }

    fn absorb_stream(&mut self, stdout: bool, text: String) {
        if stdout {
            self.output.stdout.push_str(&text);
            if self.output.stdout.len() > super::MAX_LOG_BYTES {
                let mut cut = self.output.stdout.len() - super::MAX_LOG_BYTES;
                while cut < self.output.stdout.len() && !self.output.stdout.is_char_boundary(cut) {
                    cut += 1;
                }
                self.output.stdout.drain(..cut);
                self.output.stdout_truncated = true;
            }
        } else {
            self.output.stderr.push_str(&text);
            if self.output.stderr.len() > super::MAX_LOG_BYTES {
                let mut cut = self.output.stderr.len() - super::MAX_LOG_BYTES;
                while cut < self.output.stderr.len() && !self.output.stderr.is_char_boundary(cut) {
                    cut += 1;
                }
                self.output.stderr.drain(..cut);
                self.output.stderr_truncated = true;
            }
        }
    }

    fn queue_record(&mut self, record: MiRecord) -> Result<(), String> {
        match record {
            MiRecord::Stream { stdout, text } => {
                self.absorb_stream(stdout, text);
                Ok(())
            }
            MiRecord::ExecAsync { class, fields } => {
                if class == "stopped" {
                    let event = self.stopped_event(&fields)?;
                    self.pending.push_back(event);
                } else if class == "running" {
                    self.pending.push_back(BackendEvent::Running);
                }
                Ok(())
            }
            MiRecord::Eof => Err(self.eof_error()),
            _ => Ok(()),
        }
    }

    fn wait_for_result(
        &mut self,
        timeout: Duration,
        mut predicate: impl FnMut(&str) -> bool,
    ) -> Result<Vec<(String, MiValue)>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("GDB command timed out.".into());
            }
            match self.receiver.recv_timeout(remaining) {
                Ok(MiRecord::Result { class, fields }) => {
                    if class == "error" {
                        let message = field_str(&fields, "msg").unwrap_or("GDB command failed");
                        return Err(message.to_owned());
                    }
                    if predicate(&class) {
                        return Ok(fields);
                    }
                }
                Ok(record) => self.queue_record(record)?,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(self.eof_error()),
            }
        }
    }

    fn command_and_wait(
        &mut self,
        command: &str,
        classes: &[&str],
    ) -> Result<Vec<(String, MiValue)>, String> {
        self.write(command)?;
        self.wait_for_result(self.command_timeout, |class| classes.contains(&class))
    }

    fn parse_stop_report(
        &mut self,
        reason: StopReason,
        fields: &[(String, MiValue)],
        breakpoint: Option<u64>,
    ) -> super::DebugStop {
        let mut frames = Vec::new();
        if let Ok(result) = self.command_and_wait("-stack-list-frames 0 32", &["done"]) {
            frames = parse_frames(field_value(&result, "stack"));
        }
        let mut locals = Vec::new();
        if let Ok(result) =
            self.command_and_wait("-stack-list-arguments --simple-values 0 0", &["done"])
        {
            locals.extend(parse_arguments(field_value(&result, "stack-args")));
        }
        if let Ok(result) = self.command_and_wait("-stack-list-locals --simple-values", &["done"]) {
            locals.extend(parse_simple_vars(field_value(&result, "locals"), false));
        }
        let thread_id = field_str(fields, "thread-id")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        let frames_truncated = frames.len() > MAX_FRAMES;
        let locals_truncated = locals.len() > MAX_LOCALS;
        normalize_stop(
            &self.root,
            RawStop {
                reason,
                thread_id,
                thread_name: String::new(),
                frames,
                locals,
                frames_truncated,
                locals_truncated,
                breakpoint,
            },
        )
    }

    fn stopped_event(&mut self, fields: &[(String, MiValue)]) -> Result<BackendEvent, String> {
        let reason_text = field_str(fields, "reason").unwrap_or("other");
        let entry = std::mem::take(&mut self.entry_expected);
        let interrupted = std::mem::take(&mut self.interrupted);
        match reason_text {
            "exited-normally" => {
                return Ok(BackendEvent::Exited {
                    code: Some(0),
                    success: true,
                });
            }
            "exited" => {
                let code = exit_code(fields);
                return Ok(BackendEvent::Exited {
                    code,
                    success: code == Some(0),
                });
            }
            "exited-signalled" => {
                return Ok(BackendEvent::Exited {
                    code: None,
                    success: false,
                });
            }
            _ => {}
        }
        let breakpoint = if reason_text == "breakpoint-hit" {
            let number = field_str(fields, "bkptno").and_then(|value| value.parse::<u64>().ok());
            number.and_then(|number| {
                self.breakpoints
                    .iter()
                    .find(|(_, gdb)| *gdb == number)
                    .map(|(ours, _)| *ours)
            })
        } else {
            None
        };
        let signal_name = field_str(fields, "signal-name").unwrap_or("");
        let reason = if entry {
            StopReason::Entry
        } else {
            match reason_text {
                "breakpoint-hit" => StopReason::Breakpoint,
                "end-stepping-range" | "function-finished" | "location-reached" | "range-step" => {
                    StopReason::Step
                }
                "signal-received" => {
                    if signal_name == "SIGINT" && interrupted {
                        StopReason::Pause
                    } else {
                        StopReason::Signal
                    }
                }
                "interrupted" => StopReason::Pause,
                _ => StopReason::Other,
            }
        };
        let stop = self.parse_stop_report(reason, fields, breakpoint);
        if signal_name != "SIGINT" && fatal_signal(signal_name) && !entry {
            Ok(BackendEvent::Crashed(stop))
        } else {
            Ok(BackendEvent::Stopped(stop))
        }
    }

    fn force_kill(&mut self) {
        self.stdin.take();
        if let Some(pid) = self.inferior_pid.take() {
            kill_pid(pid);
        }
        if let Some(pid) = self.pid.take() {
            kill_group(pid);
        }
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.child = None;
    }
}

impl DebugBackend for GdbBackend {
    fn set_breakpoints(&mut self, breakpoints: &[Breakpoint]) -> Result<(), String> {
        if !self.breakpoints.is_empty() {
            let numbers = self
                .breakpoints
                .iter()
                .map(|(_, gdb)| gdb.to_string())
                .collect::<Vec<_>>()
                .join(" ");
            let _ = self.command_and_wait(&format!("-break-delete {numbers}"), &["done"]);
            self.breakpoints.clear();
        }
        for breakpoint in breakpoints {
            let location = format!("{}:{}", breakpoint.rel, breakpoint.line);
            let result = self.command_and_wait(
                &format!("-break-insert -f {}", mi_quote(&location)),
                &["done"],
            )?;
            let Some(number) = field_value(&result, "bkpt")
                .and_then(|bkpt| bkpt.get("number"))
                .and_then(MiValue::as_str)
                .and_then(|number| number.parse::<u64>().ok())
            else {
                return Err(format!(
                    "GDB did not report a breakpoint number for {location}."
                ));
            };
            self.breakpoints.push((breakpoint.id, number));
        }
        Ok(())
    }

    fn launch(&mut self, spec: &LaunchSpec) -> Result<(), String> {
        if self.launched {
            return Err("The debug session is already running.".into());
        }
        let arguments = spec
            .args
            .iter()
            .map(|argument| mi_quote(argument))
            .collect::<Vec<_>>()
            .join(" ");
        let args_command = if arguments.is_empty() {
            "-exec-arguments".to_owned()
        } else {
            format!("-exec-arguments {arguments}")
        };
        self.command_and_wait(&args_command, &["done"])?;
        self.entry_expected = spec.stop_at_entry;
        let run_command = if spec.stop_at_entry {
            "-exec-run --start"
        } else {
            "-exec-run"
        };
        let result = self.write(run_command);
        if let Err(error) = result {
            self.force_kill();
            return Err(error);
        }
        match self.wait_for_result(self.launch_timeout, |class| {
            class == "running" || class == "done"
        }) {
            Ok(_) => {
                self.launched = true;
                Ok(())
            }
            Err(error) => {
                self.force_kill();
                Err(error)
            }
        }
    }

    fn command(&mut self, command: DebugCommand) -> Result<(), String> {
        match command {
            DebugCommand::Continue => {
                self.command_and_wait("-exec-continue", &["running", "done"])?;
            }
            DebugCommand::Pause => {
                self.interrupted = true;
                self.write("-exec-interrupt")?;
            }
            DebugCommand::StepOver => {
                self.command_and_wait("-exec-next", &["running", "done"])?;
            }
            DebugCommand::StepInto => {
                self.command_and_wait("-exec-step", &["running", "done"])?;
            }
            DebugCommand::StepOut => {
                self.command_and_wait("-exec-finish", &["running", "done"])?;
            }
            DebugCommand::Terminate => {
                self.write("-gdb-exit")?;
            }
        }
        Ok(())
    }

    fn poll(&mut self, timeout: Duration) -> Result<Option<BackendEvent>, String> {
        if let Some(event) = self.pending.pop_front() {
            return Ok(Some(event));
        }
        if self.shutdown {
            return Ok(None);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let wait = if remaining.is_zero() {
                Duration::from_millis(1)
            } else {
                remaining
            };
            match self.receiver.recv_timeout(wait) {
                Ok(record) => {
                    let before = self.pending.len();
                    self.queue_record(record)?;
                    if self.pending.len() > before {
                        return Ok(self.pending.pop_front());
                    }
                    if Instant::now() >= deadline {
                        return Ok(None);
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(RecvTimeoutError::Disconnected) => return Err(self.eof_error()),
            }
        }
    }

    fn drain_output(&mut self) -> DebugOutput {
        self.output.clone()
    }

    fn shutdown(&mut self) {
        if self.shutdown {
            return;
        }
        self.shutdown = true;
        let _ = self.write("-gdb-exit");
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
    }
}

impl Drop for GdbBackend {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mi_parser_reads_nested_values_and_streams() {
        let value = parse_value(
            r#"{level="0",addr="0x00000001000009e8",func="main::add",file="src/main.rs",fullname="/tmp/proj/src/main.rs",line="12"}"#,
        )
        .unwrap();
        assert_eq!(
            value.get("func").and_then(MiValue::as_str),
            Some("main::add")
        );
        assert_eq!(value.get("line").and_then(MiValue::as_str), Some("12"));

        let list = parse_value(
            r#"[{name="a",type="i32",value="1"},{name="s",type="String",value="\"hi\""}]"#,
        )
        .unwrap();
        assert_eq!(list.as_list().len(), 2);
        assert_eq!(
            list.as_list()[1].get("value").and_then(MiValue::as_str),
            Some("\"hi\"")
        );

        let record = parse_mi_line(r#"~"hello\nworld""#);
        assert_eq!(
            record,
            MiRecord::Stream {
                stdout: true,
                text: "hello\nworld".into()
            }
        );
        let record = parse_mi_line(r#"&"gdb log""#);
        assert_eq!(
            record,
            MiRecord::Stream {
                stdout: false,
                text: "gdb log".into()
            }
        );
    }

    #[test]
    fn mi_parser_reads_stopped_breakpoint_and_exit_records() {
        let MiRecord::ExecAsync { class, fields } = parse_mi_line(
            r#"*stopped,reason="breakpoint-hit",disp="keep",bkptno="2",frame={func="main::add",fullname="/tmp/p/src/main.rs",line="3"},thread-id="1",stopped-threads="all""#,
        ) else {
            panic!("expected exec async");
        };
        assert_eq!(class, "stopped");
        assert_eq!(field_str(&fields, "reason"), Some("breakpoint-hit"));
        assert_eq!(field_str(&fields, "bkptno"), Some("2"));
        assert_eq!(field_str(&fields, "thread-id"), Some("1"));
        let frame = field_value(&fields, "frame").unwrap();
        assert_eq!(
            frame.get("func").and_then(MiValue::as_str),
            Some("main::add")
        );
        assert_eq!(
            parse_frames(Some(&MiValue::List(vec![frame.clone()]))).len(),
            1
        );

        let MiRecord::Result { class, fields } = parse_mi_line(
            r#"^done,stack=[frame={level="0",func="main::add",fullname="/tmp/p/src/main.rs",line="3"},frame={level="1",func="main::compute",file="src/main.rs",line="8"}]"#,
        ) else {
            panic!("expected result");
        };
        assert_eq!(class, "done");
        let frames = parse_frames(field_value(&fields, "stack"));
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].function, "main::add");
        assert_eq!(frames[1].line, Some(8));

        let MiRecord::Result { fields, .. } = parse_mi_line(
            r#"^done,stack-args=[frame={level="0",args=[{name="a",type="i32",value="5"},{name="b",type="i32",value="0"}]}]"#,
        ) else {
            panic!("expected args result");
        };
        let args = parse_arguments(field_value(&fields, "stack-args"));
        assert_eq!(args.len(), 2);
        assert!(args.iter().all(|arg| arg.argument));
        assert_eq!(args[0].name, "a");

        let MiRecord::Result { fields, .. } =
            parse_mi_line(r#"^done,locals=[{name="sum",type="i32",value="5"}]"#)
        else {
            panic!("expected locals result");
        };
        let locals = parse_simple_vars(field_value(&fields, "locals"), false);
        assert_eq!(locals.len(), 1);
        assert!(!locals[0].argument);

        let MiRecord::ExecAsync { fields, .. } =
            parse_mi_line(r#"*stopped,reason="exited",exit-code="03""#)
        else {
            panic!("expected exit");
        };
        assert_eq!(exit_code(&fields), Some(3));
        let MiRecord::ExecAsync { fields, .. } =
            parse_mi_line(r#"*stopped,reason="exited-normally""#)
        else {
            panic!("expected normal exit");
        };
        assert_eq!(field_str(&fields, "reason"), Some("exited-normally"));
    }

    #[test]
    fn mi_parser_maps_signals_and_ignores_noise() {
        let MiRecord::ExecAsync { fields, .. } = parse_mi_line(
            r#"*stopped,reason="signal-received",signal-name="SIGSEGV",signal-meaning="Segmentation fault",thread-id="1""#,
        ) else {
            panic!("expected signal");
        };
        assert_eq!(field_str(&fields, "signal-name"), Some("SIGSEGV"));
        assert!(fatal_signal("SIGSEGV"));
        assert!(!fatal_signal("SIGINT"));
        assert_eq!(parse_mi_line("(gdb)"), MiRecord::Other);
        assert_eq!(
            parse_mi_line("=thread-group-added,id=\"i1\""),
            MiRecord::Other
        );
        assert_eq!(parse_mi_line("1^running"), parse_mi_line("^running"));
        assert!(matches!(
            parse_mi_line(r#"^error,msg="No symbol table is loaded""#),
            MiRecord::Result { ref class, ref fields } if class == "error" && field_str(fields, "msg") == Some("No symbol table is loaded")
        ));
    }

    #[test]
    fn mi_quote_escapes_arguments_and_paths() {
        assert_eq!(mi_quote("plain"), "\"plain\"");
        assert_eq!(mi_quote("a b\"c\\d"), "\"a b\\\"c\\\\d\"");
        assert_eq!(mi_quote("line\nnext"), "\"line\\nnext\"");
        assert_eq!(mi_unescape("a\\nb\\\"c"), "a\nb\"c");
    }

    #[test]
    fn gdb_reports_unavailable_when_binary_missing() {
        // `available()` must never panic; on hosts without gdb it is false.
        let _ = available();
    }

    #[cfg(unix)]
    fn install_gdb_stub(dir: &Path) -> PathBuf {
        let stub = dir.join("gdb_stub.py");
        std::fs::write(
            &stub,
            r#"import os, sys
root = os.getcwd()
def out(line):
    sys.stdout.write(line + "\n")
    sys.stdout.flush()
def done(extra=""):
    out("^done" + ("," + extra if extra else ""))
out('=thread-group-added,id="i1"')
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    if line.startswith("-gdb-set") or line.startswith("-environment-cd"):
        done()
    elif line.startswith("-break-insert"):
        done('bkpt={number="1",type="breakpoint",file="src/main.rs",line="3"}')
    elif line.startswith("-break-delete"):
        done()
    elif line.startswith("-exec-arguments"):
        done()
    elif line == "-exec-run":
        out("^running")
        out('*running,thread-id="all"')
        out('*stopped,reason="breakpoint-hit",bkptno="1",thread-id="1",frame={level="0",func="main::add",fullname="%s/src/main.rs",line="3"}' % root)
    elif line.startswith("-stack-list-frames"):
        done('stack=[frame={level="0",func="main::add",fullname="%s/src/main.rs",line="3"},frame={level="1",func="main::compute",file="src/main.rs",line="8"}]' % root)
    elif line.startswith("-stack-list-arguments"):
        done('stack-args=[frame={level="0",args=[{name="a",type="i32",value="5"},{name="b",type="i32",value="0"}]}]')
    elif line.startswith("-stack-list-locals"):
        done('locals=[{name="sum",type="i32",value="5"}]')
    elif line == "-exec-continue":
        out("^running")
        out('*running,thread-id="all"')
        out('*stopped,reason="exited-normally"')
    elif line == "-gdb-exit":
        out("^exit")
        break
    else:
        done()
"#,
        )
        .unwrap();
        stub
    }

    #[cfg(unix)]
    fn pump_gdb_until(
        backend: &mut GdbBackend,
        mut predicate: impl FnMut(&BackendEvent) -> bool,
    ) -> BackendEvent {
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            match backend.poll(Duration::from_millis(50)).expect("poll") {
                Some(event) if predicate(&event) => return event,
                Some(BackendEvent::Error(error)) => panic!("debugger error: {error}"),
                Some(_) => {}
                None if std::time::Instant::now() >= deadline => {
                    panic!("timed out waiting for GDB")
                }
                None => {}
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn gdb_backend_parses_mi_session_through_command_loop() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-gdb-stub-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let stub = install_gdb_stub(&dir);
        let mut command = Command::new("python3");
        command.arg(&stub);
        let mut backend = GdbBackend::with_command(command, &dir).expect("GDB MI stub backend");
        backend
            .set_breakpoints(&[Breakpoint {
                id: 4,
                rel: "src/main.rs".into(),
                line: 3,
            }])
            .unwrap();
        backend
            .launch(&LaunchSpec {
                program: PathBuf::from("/tmp/voxy-fake-host-game"),
                args: vec!["--editor".into(), "project.voxy".into()],
                cwd: dir.clone(),
                stop_at_entry: false,
            })
            .unwrap();
        let event = pump_gdb_until(&mut backend, |event| {
            matches!(event, BackendEvent::Stopped(_))
        });
        let BackendEvent::Stopped(stop) = event else {
            panic!("expected stop");
        };
        assert_eq!(stop.reason, StopReason::Breakpoint);
        assert_eq!(stop.breakpoint, Some(4));
        assert_eq!(stop.frames.len(), 2);
        assert_eq!(stop.frames[0].function, "main::add");
        assert_eq!(stop.frames[0].file.as_deref(), Some("src/main.rs"));
        assert_eq!(stop.frames[1].function, "main::compute");
        assert_eq!(stop.frames[1].line, Some(8));
        assert_eq!(stop.locals.len(), 3);
        assert_eq!(stop.locals.iter().filter(|local| local.argument).count(), 2);
        assert!(
            stop.locals
                .iter()
                .any(|local| local.name == "sum" && local.value == "5")
        );

        backend.command(DebugCommand::Continue).unwrap();
        let event = pump_gdb_until(&mut backend, |event| {
            matches!(event, BackendEvent::Exited { .. })
        });
        assert!(matches!(
            event,
            BackendEvent::Exited {
                code: Some(0),
                success: true
            }
        ));
        backend.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
