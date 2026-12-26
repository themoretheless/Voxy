//! A timed diagnostic owns one child. Metal can block in queue.submit before
//! the render thread reaches device.poll, so measure from outside that process.
use std::{
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    time::{Duration, Instant},
};

const CHILD: &str = "STREET_TIMED_RENDER_CHILD";
const BEGIN: &str = "STREET WATCHDOG BEGIN ";
const END: &str = "STREET WATCHDOG END";

pub(super) fn interrupted_path(benchmark: bool) -> PathBuf {
    let (variable, default) = if benchmark {
        (
            "VOXY_STREET_BENCHMARK_REPORT",
            "/tmp/voxy-street-benchmark.json",
        )
    } else {
        (
            "VOXY_STREET_WORLD_RAY_AUDIT_REPORT",
            "/tmp/voxy-street-world-ray-audit.json",
        )
    };
    std::env::var_os(variable)
        .map_or_else(|| PathBuf::from(default), PathBuf::from)
        .with_extension("interrupted.json")
}

/// The ordinary example, exports and runs without a diagnostic deadline stay
/// in the original process. The child performs normal configuration validation.
pub(super) fn supervise() -> io::Result<bool> {
    if std::env::var_os(CHILD).is_some() {
        return Ok(false);
    }
    let Some(limit) = std::env::var("VOXY_STREET_WORLD_RAY_GPU_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<std::num::NonZeroU64>().ok())
    else {
        return Ok(false);
    };
    let audit = std::env::args_os().any(|s| s == "--world-ray-audit-frames");
    if !audit && !std::env::args_os().any(|s| s == "--benchmark") {
        return Ok(false);
    }
    let mut command = Command::new(std::env::current_exe()?);
    command.args(std::env::args_os().skip(1)).env(CHILD, "1");
    monitor(
        &mut command,
        Duration::from_millis(limit.get()),
        &interrupted_path(!audit),
    )?;
    Ok(true)
}

pub(super) fn begin(report: &serde_json::Value) {
    eprintln!("{BEGIN}{report}");
}
pub(super) fn complete() {
    eprintln!("{END}");
}

enum Event {
    Start(Instant, serde_json::Value),
    Complete,
}

fn forward_logs(
    stderr: std::process::ChildStderr,
    sender: mpsc::SyncSender<Event>,
) -> io::Result<()> {
    for line in io::BufReader::new(stderr).split(b'\n') {
        let line = line?;
        let event = if let Some(payload) = line.strip_prefix(BEGIN.as_bytes())
            && let Ok(report @ serde_json::Value::Object(_)) = serde_json::from_slice(payload)
        {
            Event::Start(Instant::now(), report)
        } else if line == END.as_bytes() {
            Event::Complete
        } else {
            let mut dest = io::stderr().lock();
            let _ = dest.write_all(&line);
            let _ = dest.write_all(b"\n");
            continue;
        };
        if sender.send(event).is_err() {
            break;
        }
    }
    Ok(())
}

fn monitor(command: &mut Command, budget: Duration, path: &Path) -> io::Result<()> {
    let mut child = command.stderr(Stdio::piped()).spawn()?;
    let stderr = child.stderr.take().expect("piped child stderr");
    let (sender, receiver) = mpsc::sync_channel(4);
    let reader = std::thread::Builder::new()
        .name("street diagnostic log".into())
        .spawn(move || forward_logs(stderr, sender))
        .inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
    let mut active: Option<(Instant, serde_json::Value)> = None;
    loop {
        let wait = active
            .as_ref()
            .map_or(Duration::from_secs(1), |(start, _)| {
                budget.saturating_sub(start.elapsed())
            });
        match receiver.recv_timeout(wait) {
            Ok(Event::Start(start, report)) => active = Some((start, report)),
            Ok(Event::Complete) => active = None,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                let Some((start, mut report)) = active.take() else {
                    continue;
                };
                if child.try_wait()?.is_some() {
                    break;
                }
                // Only this run's direct child is terminated, never a process
                // group or another renderer. Wait before writing its report.
                child.kill()?;
                child.wait()?;
                let elapsed = start.elapsed().as_millis();
                report["failure"] = format!(
                    "world ray frame timed out during submission or completion after {elapsed} ms"
                )
                .into();
                report["gpu_wait_limit_ms"] =
                    u64::try_from(budget.as_millis()).unwrap_or(u64::MAX).into();
                report["watchdog_elapsed_ms"] = u64::try_from(elapsed).unwrap_or(u64::MAX).into();
                report["watchdog_timeout"] = true.into();
                report["qualified"] = false.into();
                report["minimum_120_presented_fps_passed"] = false.into();
                report["minimum_120_hdr_1080p_world_ray_presented_fps_passed"] = false.into();
                std::fs::write(path, serde_json::to_vec_pretty(&report)?)?;
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!(
                        "world ray watchdog timed out after {elapsed} ms, report {}",
                        path.display()
                    ),
                ));
            }
        }
    }
    reader
        .join()
        .map_err(|_| io::Error::other("diagnostic log reader stopped"))
        .and_then(std::convert::identity)
        .inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "street diagnostic exited with {status}"
        )))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn blocked_submission_is_stopped_and_reported() {
        let root = std::env::temp_dir().join(format!("voxy-watchdog-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("interrupted.json");
        let mut child = Command::new("/bin/sh");
        child
            .arg("-c")
            .arg(r#"echo 'STREET WATCHDOG BEGIN {"frames":1}' >&2; exec /bin/sleep 5"#);
        let error = monitor(&mut child, Duration::from_millis(50), &path).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        let report: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
        assert_eq!(report["frames"], 1);
        assert_eq!(report["watchdog_timeout"], true);
        assert_eq!(report["qualified"], false);
        assert_eq!(report["gpu_wait_limit_ms"], 50);
    }
    #[test]
    fn completed_frame_disarms_before_idle_time() {
        let mut child = Command::new("/bin/sh");
        child.arg("-c").arg(r"echo 'STREET WATCHDOG BEGIN {}' >&2; echo 'STREET WATCHDOG END' >&2; exec /bin/sleep 0.2");
        monitor(&mut child, Duration::from_millis(100), Path::new("")).unwrap();
    }
}
