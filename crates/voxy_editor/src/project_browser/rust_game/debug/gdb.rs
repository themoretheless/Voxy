//! GDB/MI backend used as the Linux fallback when `gdb` is installed.
//!
//! The MI protocol is line oriented; records are parsed into a small tuple/list
//! tree and converted into the same bounded `BackendEvent` stream as the LLDB
//! adapter. Runtime stepping/interrupt support relies on `mi-async on`.
//! Verified against recorded MI transcripts in unit tests; a live Linux GDB
//! run is an explicit residual (macOS LLDB is the verified path).
use super::{
    BackendEvent, Breakpoint, DebugBackend, DebugCommand, DebugOutput, InspectValue, KillSwitch,
    LaunchSpec, MAX_FRAMES, MAX_LINE, MAX_LOCALS, MAX_THREADS, MAX_WIRE_LINE, MemoryDump, RawFrame,
    RawLocal, RawStop, StopReason, ThreadInfo, Watchpoint, bound_text, kill_group, kill_pid,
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

fn parse_threads(value: Option<&MiValue>) -> (Vec<ThreadInfo>, bool) {
    let Some(MiValue::List(items)) = value else {
        return (Vec::new(), false);
    };
    let mut threads = Vec::new();
    let mut truncated = items.len() > MAX_THREADS;
    for item in items.iter().take(MAX_THREADS) {
        let id = item
            .get("id")
            .and_then(MiValue::as_str)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        let name = item
            .get("name")
            .and_then(MiValue::as_str)
            .or_else(|| item.get("target-id").and_then(MiValue::as_str))
            .unwrap_or("")
            .to_owned();
        threads.push(ThreadInfo { id, name });
    }
    if threads.is_empty() {
        truncated = false;
    }
    (threads, truncated)
}

fn parse_memory_bytes(value: Option<&MiValue>) -> Vec<u8> {
    let Some(MiValue::List(blocks)) = value else {
        return Vec::new();
    };
    let mut bytes = Vec::new();
    for block in blocks {
        let Some(contents) = block.get("contents").and_then(MiValue::as_str) else {
            continue;
        };
        let cleaned: String = contents.chars().filter(char::is_ascii_hexdigit).collect();
        let mut index = 0;
        while index + 1 < cleaned.len() {
            if bytes.len() >= super::inspect::MAX_MEMORY_BYTES {
                return bytes;
            }
            let Some(byte) = u8::from_str_radix(&cleaned[index..index + 2], 16).ok() else {
                return bytes;
            };
            bytes.push(byte);
            index += 2;
        }
    }
    bytes
}

fn parse_gdb_address(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if let Some(position) = trimmed.find("0x").or_else(|| trimmed.find("0X")) {
        let digits: String = trimmed[position + 2..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        if !digits.is_empty() {
            return u64::from_str_radix(&digits, 16).ok();
        }
    }
    None
}

fn gdb_watch_type(size: u8) -> Result<&'static str, String> {
    match size {
        1 => Ok("unsigned char"),
        2 => Ok("unsigned short"),
        4 => Ok("unsigned int"),
        8 => Ok("unsigned long long"),
        _ => Err("GDB watchpoint size must be 1, 2, 4 or 8 bytes.".into()),
    }
}

/// Translates the editor's watchpoint target into a GDB `watch` expression.
/// `&var`/`var` are expression watchpoints (GDB chooses the watched size from
/// the expression type); a `0x...` address becomes a typed dereference using
/// the requested 1/2/4/8-byte size so GDB watches memory instead of a constant.
fn gdb_watch_expression(target: &str, size: u8) -> Result<String, String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Watchpoint target cannot be empty.".into());
    }
    let type_name = gdb_watch_type(size)?;
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if hex.is_empty() || !hex.chars().all(|character| character.is_ascii_hexdigit()) {
            return Err(format!(
                "Invalid GDB watchpoint address {trimmed:?}; expected 0x followed by hex digits."
            ));
        }
        let address = u64::from_str_radix(hex, 16)
            .map_err(|_| format!("Invalid GDB watchpoint address {trimmed:?}."))?;
        return Ok(format!("*({type_name} *)0x{address:x}"));
    }
    let expression = trimmed.trim_start_matches('&');
    if expression.is_empty() {
        return Err("Watchpoint target cannot be empty.".into());
    }
    Ok(expression.to_owned())
}

fn parse_watchpoint_number(fields: &[(String, MiValue)]) -> Option<u64> {
    let wpt = field_value(fields, "wpt")?;
    wpt.get("number")
        .and_then(MiValue::as_str)
        .and_then(|value| value.parse::<u64>().ok())
}

fn parse_watch_value(fields: &[(String, MiValue)]) -> Option<String> {
    let value = field_value(fields, "value")?;
    let new = value.get("new").and_then(MiValue::as_str).unwrap_or("");
    let old = value.get("old").and_then(MiValue::as_str).unwrap_or("");
    match (old.is_empty(), new.is_empty()) {
        (true, true) => None,
        (true, false) => Some(bound_text(new, super::inspect::MAX_CAPTURE_TEXT)),
        (false, true) => Some(bound_text(old, super::inspect::MAX_CAPTURE_TEXT)),
        (false, false) => Some(bound_text(
            &format!("{old} → {new}"),
            super::inspect::MAX_CAPTURE_TEXT,
        )),
    }
}

fn fatal_signal(name: &str) -> bool {
    matches!(
        name,
        "SIGSEGV" | "SIGABRT" | "SIGBUS" | "SIGILL" | "SIGFPE" | "SIGSYS" | "SIGTRAP"
    )
}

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
    watchpoints: Vec<(u64, u64)>,
    kill: Option<Arc<KillSwitch>>,
    interrupted: bool,
    entry_expected: bool,
    launched: bool,
    shutdown: bool,
    root: PathBuf,
}

impl GdbBackend {
    /// Creates the backend and registers its process group in `kill` as soon
    /// as GDB is spawned, so a hung startup can be cancelled from the UI.
    pub(super) fn new_with_kill(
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
        let mut command = Command::new("gdb");
        command
            .args(["--interpreter=mi3", "--quiet", "--nx", "--args"])
            .arg(program);
        Self::spawn(command, root, kill)
    }

    fn spawn(
        mut command: Command,
        root: &Path,
        kill: Option<Arc<KillSwitch>>,
    ) -> Result<Self, String> {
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
        if let Some(switch) = &kill {
            switch.set_debugger(pid);
        }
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
            watchpoints: Vec::new(),
            kill,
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

    #[cfg(all(test, unix))]
    pub(super) fn with_command(command: Command, root: &Path) -> Result<Self, String> {
        Self::spawn(command, root, None)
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

    fn thread_info(&mut self) -> Result<(Vec<ThreadInfo>, bool, u32), String> {
        let result = self.command_and_wait("-thread-info", &["done"])?;
        let (threads, truncated) = parse_threads(field_value(&result, "threads"));
        let current = field_str(&result, "current-thread-id")
            .and_then(|value| value.parse::<u32>().ok())
            .or_else(|| field_str(&result, "thread-id").and_then(|value| value.parse::<u32>().ok()))
            .unwrap_or_else(|| threads.first().map_or(0, |thread| thread.id));
        Ok((threads, truncated, current))
    }

    fn gather_stop(
        &mut self,
        reason: StopReason,
        fields: &[(String, MiValue)],
        frame_index: usize,
        breakpoint: Option<u64>,
        watchpoint: Option<u64>,
        watch_value: Option<String>,
    ) -> super::DebugStop {
        let (threads, threads_truncated, mut thread_id) = self.thread_info().unwrap_or_default();
        if thread_id == 0 {
            thread_id = field_str(fields, "thread-id")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0);
        }
        let thread_name = threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .map_or_else(
                || field_str(fields, "thread-name").unwrap_or("").to_owned(),
                |thread| thread.name.clone(),
            );
        let mut frames = Vec::new();
        if let Ok(result) = self.command_and_wait("-stack-list-frames 0 32", &["done"]) {
            frames = parse_frames(field_value(&result, "stack"));
        }
        let mut locals = Vec::new();
        if let Ok(result) = self.command_and_wait(
            &format!("-stack-list-arguments --simple-values {frame_index} {frame_index}"),
            &["done"],
        ) {
            locals.extend(parse_arguments(field_value(&result, "stack-args")));
        }
        if let Ok(result) = self.command_and_wait("-stack-list-locals --simple-values", &["done"]) {
            locals.extend(parse_simple_vars(field_value(&result, "locals"), false));
        }
        let frames_truncated = frames.len() > MAX_FRAMES;
        let locals_truncated = locals.len() > MAX_LOCALS;
        normalize_stop(
            &self.root,
            RawStop {
                reason,
                thread_id,
                thread_name,
                threads,
                threads_truncated,
                selected_frame: frame_index,
                frames,
                locals,
                frames_truncated,
                locals_truncated,
                breakpoint,
                watchpoint,
                watch_value,
            },
        )
    }

    fn parse_stop_report(
        &mut self,
        reason: StopReason,
        fields: &[(String, MiValue)],
        breakpoint: Option<u64>,
        watchpoint: Option<u64>,
        watch_value: Option<String>,
    ) -> super::DebugStop {
        self.gather_stop(reason, fields, 0, breakpoint, watchpoint, watch_value)
    }

    fn stopped_event(&mut self, fields: &[(String, MiValue)]) -> Result<BackendEvent, String> {
        let reason_text = field_str(fields, "reason").unwrap_or("other");
        let entry = std::mem::take(&mut self.entry_expected);
        let interrupted = std::mem::take(&mut self.interrupted);
        match reason_text {
            "exited-normally" => {
                self.clear_inferior();
                return Ok(BackendEvent::Exited {
                    code: Some(0),
                    success: true,
                });
            }
            "exited" => {
                self.clear_inferior();
                let code = exit_code(fields);
                return Ok(BackendEvent::Exited {
                    code,
                    success: code == Some(0),
                });
            }
            "exited-signalled" => {
                self.clear_inferior();
                return Ok(BackendEvent::Exited {
                    code: None,
                    success: false,
                });
            }
            _ => {}
        }
        let watch_trigger = matches!(
            reason_text,
            "watchpoint-trigger" | "read-watchpoint-trigger" | "access-watchpoint-trigger"
        );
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
        let watchpoint = if watch_trigger {
            parse_watchpoint_number(fields).and_then(|number| {
                self.watchpoints
                    .iter()
                    .find(|(_, gdb)| *gdb == number)
                    .map(|(ours, _)| *ours)
            })
        } else {
            None
        };
        let watch_value = if watch_trigger {
            parse_watch_value(fields)
        } else {
            None
        };
        let signal_name = field_str(fields, "signal-name").unwrap_or("");
        let reason = if entry {
            StopReason::Entry
        } else if watch_trigger {
            StopReason::Watchpoint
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
        let stop = self.parse_stop_report(reason, fields, breakpoint, watchpoint, watch_value);
        if signal_name != "SIGINT" && fatal_signal(signal_name) && !entry {
            self.clear_inferior();
            Ok(BackendEvent::Crashed(stop))
        } else {
            Ok(BackendEvent::Stopped(stop))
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

    fn data_evaluate(&mut self, expression: &str) -> Result<String, String> {
        let result = self.command_and_wait(
            &format!("-data-evaluate-expression {}", mi_quote(expression)),
            &["done"],
        )?;
        field_str(&result, "value")
            .map(str::to_owned)
            .ok_or_else(|| "GDB returned no expression value.".into())
    }

    fn resolve_address(&mut self, target: &str) -> Result<u64, String> {
        let trimmed = target.trim();
        if let Some(address) = parse_gdb_address(trimmed) {
            return Ok(address);
        }
        if !trimmed.is_empty()
            && trimmed.chars().all(|c| c.is_ascii_digit())
            && let Ok(address) = trimmed.parse::<u64>()
            && address > 0xFFFF
        {
            return Ok(address);
        }
        let mut last_error = None;
        for expression in [trimmed.to_owned(), format!("&({trimmed})")] {
            match self.data_evaluate(&expression) {
                Ok(value) => {
                    if let Some(address) = parse_gdb_address(&value) {
                        return Ok(address);
                    }
                }
                Err(error) => {
                    if last_error.is_none() {
                        last_error = Some(error);
                    }
                }
            }
        }
        Err(last_error.unwrap_or_else(|| format!("Cannot resolve an address for {trimmed}.")))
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
            if let Some(condition) = &breakpoint.condition {
                let quoted = mi_quote(condition);
                if let Err(error) =
                    self.command_and_wait(&format!("-break-condition {number} {quoted}"), &["done"])
                {
                    let _ = self.command_and_wait(&format!("-break-delete {number}"), &["done"]);
                    return Err(error);
                }
            }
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
            Ok(fields) => {
                if let Some(pid) =
                    field_str(&fields, "pid").and_then(|value| value.parse::<u32>().ok())
                {
                    self.set_inferior(pid);
                }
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
        let expression = gdb_watch_expression(&watchpoint.target, watchpoint.size)?;
        let result = self.command_and_wait(
            &format!("-break-watch {}", mi_quote(&expression)),
            &["done"],
        )?;
        let Some(number) = parse_watchpoint_number(&result) else {
            return Err(format!(
                "GDB did not report a watchpoint number for {}.",
                watchpoint.target
            ));
        };
        self.watchpoints.push((watchpoint.id, number));
        Ok(())
    }

    fn remove_watchpoint(&mut self, id: u64) -> Result<(), String> {
        let Some(position) = self.watchpoints.iter().position(|(ours, _)| *ours == id) else {
            return Err("GDB watchpoint not found.".into());
        };
        let (_, number) = self.watchpoints.remove(position);
        self.command_and_wait(&format!("-break-delete {number}"), &["done"])?;
        Ok(())
    }

    fn evaluate(&mut self, expression: &str) -> Result<InspectValue, String> {
        let value = self.data_evaluate(expression)?;
        Ok(InspectValue {
            type_name: String::new(),
            value: bound_text(value.trim(), super::inspect::MAX_CAPTURE_TEXT),
        })
    }

    fn read_memory(&mut self, target: &str, bytes: usize) -> Result<MemoryDump, String> {
        let bytes = bytes.min(super::inspect::MAX_MEMORY_BYTES);
        let address = self.resolve_address(target)?;
        let result = self.command_and_wait(
            &format!("-data-read-memory-bytes 0x{address:x} {bytes}"),
            &["done"],
        )?;
        let data = parse_memory_bytes(field_value(&result, "memory"));
        if data.is_empty() {
            return Err("GDB returned no memory bytes.".into());
        }
        Ok(MemoryDump {
            address,
            bytes: data,
        })
    }

    fn select_location(
        &mut self,
        thread_id: u32,
        frame_index: usize,
    ) -> Result<super::DebugStop, String> {
        self.command_and_wait(&format!("-thread-select {thread_id}"), &["done"])?;
        self.command_and_wait(&format!("-stack-select-frame {frame_index}"), &["done"])?;
        Ok(self.gather_stop(StopReason::Other, &[], frame_index, None, None, None))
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
                        let event = self.pending.pop_front();
                        if matches!(
                            event,
                            Some(BackendEvent::Exited { .. } | BackendEvent::Crashed(_))
                        ) {
                            self.clear_inferior();
                        }
                        return Ok(event);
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
        if let Some(kill) = &self.kill {
            kill.clear();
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
watching = False
on_main = False

def threads():
    return 'threads=[{id="1",target-id="Thread 0x1",name="main",state="stopped"},{id="2",target-id="Thread 0x2",name="worker",state="running"}],current-thread-id="1"'

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    if line.startswith("-gdb-set") or line.startswith("-environment-cd"):
        done()
    elif line.startswith("-break-insert"):
        done('bkpt={number="1",type="breakpoint",file="src/main.rs",line="3"}')
    elif line.startswith("-break-condition"):
        done()
    elif line.startswith("-break-watch"):
        watching = True
        if "0x1000" in line:
            if "(unsigned int *)" not in line:
                out('^error,msg="address watchpoint must use typed dereference"')
            else:
                done('wpt={number="3",exp="*(unsigned int *)0x1000"}')
        elif "0x2000" in line:
            if "(unsigned char *)" not in line:
                out('^error,msg="address watchpoint must use typed dereference"')
            else:
                done('wpt={number="4",exp="*(unsigned char *)0x2000"}')
        elif "0x3000" in line:
            if "(unsigned long long *)" not in line:
                out('^error,msg="address watchpoint must use typed dereference"')
            else:
                done('wpt={number="5",exp="*(unsigned long long *)0x3000"}')
        else:
            done('wpt={number="2",exp="total"}')
    elif line.startswith("-break-delete"):
        watching = False
        done()
    elif line == "-thread-info":
        done(threads())
    elif line.startswith("-thread-select") or line.startswith("-stack-select-frame"):
        done()
    elif line == "-exec-arguments":
        done()
    elif line == "-exec-run":
        out("^running")
        out('*running,thread-id="all"')
        out('*stopped,reason="breakpoint-hit",bkptno="1",thread-id="1",frame={level="0",func="main::add",fullname="%s/src/main.rs",line="3"}' % root)
    elif line.startswith("-stack-list-frames"):
        if on_main:
            done('stack=[frame={level="0",func="main::main",fullname="%s/src/main.rs",line="31"},frame={level="1",func="main",file="src/main.rs",line="40"}]' % root)
        else:
            done('stack=[frame={level="0",func="main::add",fullname="%s/src/main.rs",line="3"},frame={level="1",func="main::compute",file="src/main.rs",line="8"}]' % root)
    elif line.startswith("-stack-list-arguments"):
        done('stack-args=[frame={level="0",args=[{name="a",type="i32",value="5"},{name="b",type="i32",value="0"}]}]')
    elif line.startswith("-stack-list-locals"):
        done('locals=[{name="sum",type="i32",value="5"}]')
    elif line.startswith("-data-evaluate-expression"):
        if '"a + 1"' in line:
            done('value="6"')
        elif '"&total"' in line:
            done('value="0x1000"')
        elif '"&a"' in line:
            done('value="0x2000"')
        elif '"total"' in line:
            done('value="18"')
        else:
            out('^error,msg="Cannot evaluate expression"')
    elif line.startswith("-data-read-memory-bytes"):
        done('memory=[{begin="0x1000",offset="0x0",contents="12000000"},{begin="0x1004",offset="0x4",contents="0102"}]')
    elif line == "-exec-continue":
        out("^running")
        out('*running,thread-id="all"')
        if watching:
            watching = False
            on_main = True
            out('*stopped,reason="watchpoint-trigger",wpt={number="2",exp="total"},value={old="18",new="25"},thread-id="1",frame={level="0",func="main::main",file="src/main.rs",line="31"}')
        else:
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
                condition: None,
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

    #[test]
    fn gdb_watch_expressions_use_typed_address_deref() {
        assert_eq!(
            gdb_watch_expression("0x1000", 4).unwrap(),
            "*(unsigned int *)0x1000"
        );
        assert_eq!(
            gdb_watch_expression("0X2000", 1).unwrap(),
            "*(unsigned char *)0x2000"
        );
        assert_eq!(
            gdb_watch_expression("0x3000", 8).unwrap(),
            "*(unsigned long long *)0x3000"
        );
        assert_eq!(
            gdb_watch_expression("0x4000", 2).unwrap(),
            "*(unsigned short *)0x4000"
        );
        assert_eq!(gdb_watch_expression("&total", 4).unwrap(), "total");
        assert_eq!(gdb_watch_expression(" total ", 8).unwrap(), "total");
        assert!(
            gdb_watch_expression("0xzz", 4)
                .unwrap_err()
                .contains("Invalid GDB watchpoint address")
        );
        assert!(
            gdb_watch_expression("0x", 4)
                .unwrap_err()
                .contains("Invalid GDB watchpoint address")
        );
        assert!(
            gdb_watch_expression("&", 4)
                .unwrap_err()
                .contains("cannot be empty")
        );
        assert!(
            gdb_watch_expression("&total", 3)
                .unwrap_err()
                .contains("1, 2, 4 or 8")
        );
    }

    #[test]
    fn mi_phase2_parsers_cover_threads_memory_and_watchpoints() {
        let MiRecord::Result { fields, .. } = parse_mi_line(
            r#"^done,threads=[{id="1",target-id="Thread 0x1",name="main",state="stopped"},{id="2",target-id="Thread 0x2",name="worker",state="running"}],current-thread-id="1""#,
        ) else {
            panic!("expected thread-info result");
        };
        let (threads, truncated) = parse_threads(field_value(&fields, "threads"));
        assert!(!truncated);
        assert_eq!(threads.len(), 2);
        assert_eq!(threads[0].id, 1);
        assert_eq!(threads[0].name, "main");
        assert_eq!(threads[1].id, 2);
        assert_eq!(threads[1].name, "worker");
        assert_eq!(field_str(&fields, "current-thread-id"), Some("1"));

        let MiRecord::Result { fields, .. } = parse_mi_line(
            r#"^done,memory=[{begin="0x1000",offset="0x0",contents="19000000"},{begin="0x1004",offset="0x4",contents="0102"}]"#,
        ) else {
            panic!("expected memory result");
        };
        assert_eq!(
            parse_memory_bytes(field_value(&fields, "memory")),
            vec![0x19, 0, 0, 0, 1, 2]
        );

        let MiRecord::ExecAsync { fields, .. } = parse_mi_line(
            r#"*stopped,reason="watchpoint-trigger",wpt={number="2",exp="total"},value={old="18",new="25"},thread-id="1",frame={func="main::main",file="src/main.rs",line="31"}"#,
        ) else {
            panic!("expected watchpoint stop");
        };
        assert_eq!(field_str(&fields, "reason"), Some("watchpoint-trigger"));
        assert_eq!(parse_watchpoint_number(&fields), Some(2));
        assert_eq!(parse_watch_value(&fields).as_deref(), Some("18 → 25"));

        assert_eq!(
            parse_gdb_address("0x0000000000001000 <total>"),
            Some(0x1000)
        );
        assert_eq!(parse_gdb_address("18"), None);
        assert_eq!(parse_gdb_address("(int *) 0x2000"), Some(0x2000));
    }

    #[cfg(unix)]
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "single MI stub scenario covering condition, expression/address watchpoint, inspection and selection"
    )]
    fn gdb_backend_phase2_condition_watchpoint_inspection_and_selection() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-gdb-p2-stub-{}-{}",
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
                condition: Some("a > 2".into()),
            }])
            .unwrap();
        backend
            .launch(&LaunchSpec {
                program: PathBuf::from("/tmp/voxy-fake-host-game"),
                args: Vec::new(),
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
        assert_eq!(stop.threads.len(), 2);
        assert_eq!(stop.threads[1].name, "worker");
        assert_eq!(stop.thread.id, 1);
        assert_eq!(stop.selected_frame, 0);

        let value = backend.evaluate("a + 1").expect("evaluate");
        assert_eq!(value.value, "6");
        assert!(backend.evaluate("unknown").is_err());
        let dump = backend.read_memory("&total", 6).expect("memory");
        assert_eq!(dump.address, 0x1000);
        assert_eq!(dump.bytes, vec![0x12, 0, 0, 0, 1, 2]);

        let selected = backend.select_location(1, 1).expect("select frame");
        assert_eq!(selected.selected_frame, 1);
        assert_eq!(selected.thread.id, 1);
        assert_eq!(selected.frames.len(), 2);
        assert!(selected.locals.iter().any(|local| local.name == "sum"));

        backend
            .add_watchpoint(&Watchpoint {
                id: 7,
                target: "&total".into(),
                size: 4,
            })
            .expect("add watchpoint");
        backend.command(DebugCommand::Continue).unwrap();
        let event = pump_gdb_until(&mut backend, |event| {
            matches!(
                event,
                BackendEvent::Stopped(_) | BackendEvent::Exited { .. }
            )
        });
        let BackendEvent::Stopped(stop) = event else {
            panic!("expected watchpoint stop, got {event:?}");
        };
        assert_eq!(stop.reason, StopReason::Watchpoint);
        assert_eq!(stop.watchpoint, Some(7));
        assert_eq!(stop.watch_value.as_deref(), Some("18 → 25"));
        assert_eq!(stop.frames[0].function, "main::main");
        assert_eq!(stop.frames[0].line, Some(31));

        backend.remove_watchpoint(7).expect("remove watchpoint");
        // Address watchpoints use a typed dereference sized 1/2/4/8; the stub
        // rejects any bare-address expression.
        backend
            .add_watchpoint(&Watchpoint {
                id: 8,
                target: "0x1000".into(),
                size: 4,
            })
            .expect("typed 4-byte address watchpoint");
        backend
            .remove_watchpoint(8)
            .expect("remove 4-byte watchpoint");
        backend
            .add_watchpoint(&Watchpoint {
                id: 9,
                target: "0X2000".into(),
                size: 1,
            })
            .expect("typed 1-byte address watchpoint");
        backend
            .remove_watchpoint(9)
            .expect("remove 1-byte watchpoint");
        backend
            .add_watchpoint(&Watchpoint {
                id: 10,
                target: "0x3000".into(),
                size: 8,
            })
            .expect("typed 8-byte address watchpoint");
        backend
            .remove_watchpoint(10)
            .expect("remove 8-byte watchpoint");
        assert!(
            backend
                .add_watchpoint(&Watchpoint {
                    id: 11,
                    target: "0xzz".into(),
                    size: 4,
                })
                .unwrap_err()
                .contains("Invalid GDB watchpoint address")
        );
        assert!(
            backend
                .add_watchpoint(&Watchpoint {
                    id: 12,
                    target: "0x1000".into(),
                    size: 3,
                })
                .unwrap_err()
                .contains("1, 2, 4 or 8")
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
