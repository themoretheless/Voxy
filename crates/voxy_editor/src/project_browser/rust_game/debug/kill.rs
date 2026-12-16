//! Shared kill handle for the debugger worker. The worker registers the
//! debugger/inferior PIDs; the UI can kill a hung debugger immediately instead
//! of waiting for its timeout.
use std::sync::atomic::{AtomicU32, Ordering};

/// Shared kill handle: the worker registers the debugger/inferior PIDs and the
/// UI can kill a hung debugger immediately instead of waiting for its timeout.
#[derive(Default)]
pub(crate) struct KillSwitch {
    debugger_pid: AtomicU32,
    inferior_pid: AtomicU32,
}

impl KillSwitch {
    pub(crate) fn set_debugger(&self, pid: u32) {
        self.debugger_pid.store(pid, Ordering::Release);
    }

    pub(crate) fn set_inferior(&self, pid: u32) {
        self.inferior_pid.store(pid, Ordering::Release);
    }

    pub(crate) fn clear_inferior(&self) {
        self.inferior_pid.store(0, Ordering::Release);
    }

    pub(crate) fn clear(&self) {
        self.inferior_pid.store(0, Ordering::Release);
        self.debugger_pid.store(0, Ordering::Release);
    }

    /// Kills the inferior and the debugger process group. Safe to call from
    /// the UI thread while the worker is blocked in a backend call.
    pub(crate) fn kill_now(&self) {
        let inferior = self.inferior_pid.swap(0, Ordering::AcqRel);
        if inferior != 0 {
            kill_pid(inferior);
        }
        let debugger = self.debugger_pid.swap(0, Ordering::AcqRel);
        if debugger != 0 {
            kill_group(debugger);
        }
    }
}

#[cfg(unix)]
pub(crate) fn kill_pid(pid: u32) {
    let _ = std::process::Command::new("sh")
        .args([
            "-c",
            "kill -KILL \"$1\" 2>/dev/null",
            "sh",
            &pid.to_string(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(unix)]
pub(crate) fn kill_group(pid: u32) {
    let _ = std::process::Command::new("sh")
        .args([
            "-c",
            "kill -KILL -- \"$1\" 2>/dev/null",
            "sh",
            &format!("-{pid}"),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(unix))]
pub(crate) fn kill_pid(_pid: u32) {}

#[cfg(not(unix))]
pub(crate) fn kill_group(_pid: u32) {}
