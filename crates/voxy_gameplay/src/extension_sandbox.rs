//! OS-process sandbox for external extensions.
//!
//! The sandbox runs one child process with piped stdin/stdout, sends one
//! newline-delimited command per request, ignores unrelated harness output and
//! kills the child when a deadline expires. This is a preemptive cancellation
//! boundary for native/script extensions; the WebAssembly host remains planned.
use crate::ExtensionError;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const PROTOCOL_PREFIX: &str = "VOXY:";
const MAX_TIMEOUT: Duration = Duration::from_mins(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessSandboxConfig {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
}

impl ProcessSandboxConfig {
    /// # Errors
    /// Rejects blank programs, oversized arguments and zero/oversized deadlines.
    pub fn validate(&self) -> Result<(), ExtensionError> {
        if self.program.is_empty()
            || self.program.len() > 4096
            || self.program.chars().any(char::is_control)
            || self.args.len() > 256
            || self
                .args
                .iter()
                .any(|arg| arg.len() > 4096 || arg.chars().any(char::is_control))
            || self.env.len() > 64
            || self.env.iter().any(|(name, value)| {
                name.is_empty()
                    || name.len() > 256
                    || value.len() > 4096
                    || name.chars().any(char::is_control)
                    || value.chars().any(char::is_control)
                    || name.contains('=')
            })
            || self.timeout.is_zero()
            || self.timeout > MAX_TIMEOUT
        {
            return Err(ExtensionError::InvalidManifest);
        }
        Ok(())
    }
}

/// Running sandboxed extension process.
#[derive(Debug)]
pub struct ProcessSandbox {
    child: Child,
    stdin: Option<ChildStdin>,
    receiver: Receiver<Result<String, String>>,
    default_timeout: Duration,
}

impl ProcessSandbox {
    /// # Errors
    /// Rejects invalid configuration and native process-spawn failures.
    pub fn spawn(config: &ProcessSandboxConfig) -> Result<Self, ExtensionError> {
        config.validate()?;
        let mut command = Command::new(&config.program);
        command
            .args(&config.args)
            .envs(config.env.iter().map(|(k, v)| (k, v)));
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| ExtensionError::Failure(format!("sandbox spawn: {error}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ExtensionError::Failure("sandbox stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ExtensionError::Failure("sandbox stdout".into()))?;
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        let line = line.trim_end();
                        if let Some(reply) = line.strip_prefix(PROTOCOL_PREFIX) {
                            let _ = sender.send(Ok(reply.to_owned()));
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(Err(error.to_string()));
                        break;
                    }
                }
            }
        });
        Ok(Self {
            child,
            stdin: Some(stdin),
            receiver,
            default_timeout: config.timeout,
        })
    }

    /// Sends one command and waits for its `VOXY:` reply. On timeout or I/O
    /// failure the child is killed, making cancellation preemptive.
    /// # Errors
    /// Rejects oversized commands, timeouts, child exits and protocol errors.
    pub fn request(&mut self, command: &str) -> Result<String, ExtensionError> {
        self.request_with_timeout(command, self.default_timeout)
    }

    /// # Errors
    /// Same as [`ProcessSandbox::request`] with an explicit bounded deadline.
    pub fn request_with_timeout(
        &mut self,
        command: &str,
        timeout: Duration,
    ) -> Result<String, ExtensionError> {
        if command.len() > MAX_MESSAGE_BYTES
            || command
                .chars()
                .any(|ch| ch == '\n' || ch == '\r' || ch.is_control())
            || timeout.is_zero()
            || timeout > MAX_TIMEOUT
        {
            return Err(ExtensionError::Failure("sandbox command bounds".into()));
        }
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| ExtensionError::Failure("sandbox closed".into()))?;
        if writeln!(stdin, "{command}")
            .and_then(|()| stdin.flush())
            .is_err()
        {
            self.kill();
            return Err(ExtensionError::Failure("sandbox write".into()));
        }
        match self.receiver.recv_timeout(timeout) {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(error)) => {
                self.kill();
                Err(ExtensionError::Failure(error))
            }
            Err(RecvTimeoutError::Timeout) => {
                self.kill();
                Err(ExtensionError::TimeBudget)
            }
            Err(RecvTimeoutError::Disconnected) => {
                self.kill();
                Err(ExtensionError::Failure("sandbox disconnected".into()))
            }
        }
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.stdin = None;
    }
}

impl Drop for ProcessSandbox {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_sandbox_helper() {
        if std::env::var_os("VOXY_PROCESS_SANDBOX_HELPER").is_none() {
            return;
        }
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            match line.trim() {
                "tick" => println!("VOXY:ok"),
                "sleep" => std::thread::sleep(Duration::from_secs(5)),
                "stop" => break,
                _ => println!("VOXY:unknown"),
            }
        }
    }

    fn spawn_self() -> ProcessSandbox {
        let exe = std::env::current_exe().expect("test executable");
        ProcessSandbox::spawn(&ProcessSandboxConfig {
            program: exe.to_string_lossy().into_owned(),
            args: vec![
                "--exact".into(),
                "extension_sandbox::tests::process_sandbox_helper".into(),
                "--nocapture".into(),
            ],
            env: vec![("VOXY_PROCESS_SANDBOX_HELPER".into(), "1".into())],
            timeout: Duration::from_secs(2),
        })
        .expect("spawn sandbox")
    }

    #[test]
    fn sandbox_answers_requests_and_kills_on_deadline() {
        let mut sandbox = spawn_self();
        assert_eq!(sandbox.request("tick").unwrap(), "ok");
        let started = std::time::Instant::now();
        assert_eq!(
            sandbox
                .request_with_timeout("sleep", Duration::from_millis(100))
                .unwrap_err(),
            ExtensionError::TimeBudget
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn invalid_configuration_and_commands_are_rejected() {
        assert!(
            ProcessSandboxConfig {
                program: String::new(),
                args: Vec::new(),
                env: Vec::new(),
                timeout: Duration::from_secs(1),
            }
            .validate()
            .is_err()
        );
        assert!(
            ProcessSandboxConfig {
                program: "helper".into(),
                args: Vec::new(),
                env: Vec::new(),
                timeout: Duration::ZERO,
            }
            .validate()
            .is_err()
        );
        let mut sandbox = spawn_self();
        assert!(sandbox.request("bad\ncommand").is_err());
        assert!(
            sandbox
                .request_with_timeout("tick", Duration::ZERO)
                .is_err()
        );
    }
}
