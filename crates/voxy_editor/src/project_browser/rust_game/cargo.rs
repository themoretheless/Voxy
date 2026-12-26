//! Only an explicit local action on a reviewed Rust project may start Cargo.
//! The editor never selects an executable based on the contents of project.voxy.
use super::source::Revision;
use std::{
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

type BuildResult<T> = Result<T, String>;
const LOG_BYTES: usize = 32 * 1024;
const MAX_MESSAGE: usize = 256 * 1024;
pub(super) const CANCELLED: &str = "Build cancelled.";

#[derive(Default, Clone)]
struct Output(Arc<Mutex<String>>);

impl Output {
    fn append(&self, bytes: &[u8]) {
        let mut text = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        text.push_str(&String::from_utf8_lossy(bytes));
        if text.len() > LOG_BYTES {
            let from = text.ceil_char_boundary(text.len() - LOG_BYTES);
            text.drain(..from);
        }
    }

    fn tail(&self) -> String {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

pub(super) struct Build {
    cancelled: Arc<AtomicBool>,
    output: Output,
    task: JoinHandle<BuildResult<PathBuf>>,
    debug: bool,
}

impl Build {
    pub(super) fn start(revision: Revision, offline: bool) -> BuildResult<Self> {
        Self::start_profile(revision, offline, false)
    }

    /// Builds the debug profile (`target/debug/host-game`) with debug symbols
    /// for the source-line debugger. Release and debug artifacts use distinct
    /// Cargo profile directories and never overwrite each other.
    pub(super) fn start_debug(revision: Revision, offline: bool) -> BuildResult<Self> {
        Self::start_profile(revision, offline, true)
    }

    fn start_profile(revision: Revision, offline: bool, debug: bool) -> BuildResult<Self> {
        let output = Output::default();
        let cancelled = Arc::new(AtomicBool::new(false));
        let (stop, log) = (cancelled.clone(), output.clone());
        let task = thread::Builder::new()
            .name("voxy-rust-game-build".into())
            .spawn(move || compile(&revision, offline, debug, &stop, &log))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            cancelled,
            output,
            task,
            debug,
        })
    }

    pub(super) fn is_debug(&self) -> bool {
        self.debug
    }

    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub(super) fn done(&self) -> bool {
        self.task.is_finished()
    }

    pub(super) fn log(&self) -> String {
        self.output.tail()
    }

    pub(super) fn finish(self) -> BuildResult<PathBuf> {
        let result = self.task.join().map_err(|_| "Rust build worker failed")?;
        if self.cancelled.load(Ordering::Acquire) {
            return Err(CANCELLED.into());
        }
        result
    }
}

fn artifact(input: impl Read) -> BuildResult<PathBuf> {
    let mut input = BufReader::new(input);
    let mut line = Vec::new();
    let mut game = None;
    loop {
        line.clear();
        let size = (&mut input)
            .take(MAX_MESSAGE as u64)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?;
        if size == 0 {
            break;
        }
        if size == MAX_MESSAGE && !line.ends_with(b"\n") {
            input.skip_until(b'\n').map_err(|e| e.to_string())?;
            continue;
        }
        let Ok(message) = serde_json::from_slice::<serde_json::Value>(&line) else {
            continue;
        };
        if message["reason"] == "compiler-artifact"
            && message["target"]["name"] == "host-game"
            && message["target"]["kind"][0] == "bin"
            && let Some(file) = message["executable"].as_str()
        {
            let path = PathBuf::from(file);
            let name = format!("host-game{}", std::env::consts::EXE_SUFFIX);
            if !path.is_absolute() || path.file_name() != Some(name.as_ref()) || game.is_some() {
                return Err("Unexpected or ambiguous host-game executable from Cargo.".into());
            }
            game = Some(path);
        }
    }
    game.ok_or_else(|| "Cargo did not report the host-game executable.".into())
}

fn diagnostics(mut reader: impl Read, output: &Output) -> BuildResult<()> {
    let mut chunk = [0; 8192];
    loop {
        let size = reader.read(&mut chunk).map_err(|e| e.to_string())?;
        if size == 0 {
            return Ok(());
        }
        output.append(&chunk[..size]);
    }
}

fn compile(
    revision: &Revision,
    offline: bool,
    debug: bool,
    stop: &AtomicBool,
    log: &Output,
) -> BuildResult<PathBuf> {
    revision.check().map_err(|e| e.to_string())?;
    if stop.load(Ordering::Acquire) {
        return Err(CANCELLED.into());
    }
    let mut command = build_command(&revision.root, offline, debug);
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start Cargo. Check the Rust installation and PATH. {e}"))?;
    let stdout = child.stdout.take().ok_or("Missing Cargo output")?;
    let stderr = child.stderr.take().ok_or("Missing Cargo diagnostics")?;
    let program = thread::scope(|scope| {
        let files = scope.spawn(move || artifact(stdout));
        let messages = scope.spawn(move || diagnostics(stderr, log));
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                break status;
            }
            if stop.load(Ordering::Acquire) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CANCELLED.to_owned());
            }
            thread::sleep(Duration::from_millis(80));
        };
        messages
            .join()
            .map_err(|_| "Cannot read Cargo diagnostics")??;
        if !status.success() {
            return Err(format!("Build failed ({status}). See Cargo output."));
        }
        files.join().map_err(|_| "Cannot read Cargo artifact")?
    })?;
    revision.check().map_err(|e| e.to_string())?;
    if !program
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0)
    {
        return Err("Cargo did not produce a regular executable.".into());
    }
    Ok(program)
}

fn build_command(root: &std::path::Path, offline: bool, debug: bool) -> Command {
    let mut command = Command::new("cargo");
    command.current_dir(root).args([
        "build",
        "--locked",
        "--bin",
        "host-game",
        "--message-format=json-render-diagnostics",
        "--color",
        "never",
    ]);
    if debug {
        command.args(["--profile", "dev"]);
    } else {
        command.arg("--release");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_remove("VOXY_EDITOR_LIVE_DIR");
    if offline {
        command.arg("--offline");
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cargo_output_is_bounded_and_requires_one_exact_binary() {
        let output = Output::default();
        output.append("абв".repeat(LOG_BYTES).as_bytes());
        output.append(b"\ncompiler failed");
        assert!(output.tail().len() <= LOG_BYTES);
        assert!(output.tail().ends_with("compiler failed"));
        let name = format!("host-game{}", std::env::consts::EXE_SUFFIX);
        let path = std::env::temp_dir().join(name);
        let record = format!(
            "{}\n",
            serde_json::json!({
                "reason":"compiler-artifact", "target":{"kind":["bin"],"name":"host-game"},
                "executable":path,
            })
        );
        let mut stream = vec![b'x'; MAX_MESSAGE + 17];
        stream.push(b'\n');
        stream.extend(record.as_bytes());
        assert_eq!(artifact(stream.as_slice()).unwrap(), path);
        assert!(artifact(record.repeat(2).as_bytes()).is_err());
        assert!(artifact(record.replace("host-game", "another").as_bytes()).is_err());
        assert!(artifact(b"{}".as_slice()).is_err());
    }

    #[test]
    fn debug_build_uses_dev_profile_and_keeps_release_args() {
        let root = std::env::temp_dir();
        let args = |command: &Command| -> Vec<String> {
            command
                .get_args()
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect()
        };
        let debug = build_command(&root, true, true);
        let debug_args = args(&debug);
        assert!(debug_args.iter().any(|arg| arg == "--profile"));
        assert!(debug_args.iter().any(|arg| arg == "dev"));
        assert!(debug_args.iter().any(|arg| arg == "--offline"));
        assert!(debug_args.iter().any(|arg| arg == "--locked"));
        assert!(debug_args.iter().any(|arg| arg == "host-game"));
        assert!(!debug_args.iter().any(|arg| arg == "--release"));
        assert_eq!(debug.get_current_dir(), Some(root.as_path()));

        let release = build_command(&root, false, false);
        let release_args = args(&release);
        assert!(release_args.iter().any(|arg| arg == "--release"));
        assert!(!release_args.iter().any(|arg| arg == "--profile"));
        assert!(!release_args.iter().any(|arg| arg == "--offline"));
    }
}
