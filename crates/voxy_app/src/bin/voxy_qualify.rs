//! Manual hardware qualification probe for native audio, gamepad and runtime basics.
use serde_json::json;
use std::time::{Duration, Instant};
use voxy_audio_device::{DEFAULT_MIXER_RATE, OutputDeviceWorker, OutputStats};

const HELP: &str = "Usage: voxy_qualify [--require-gamepad]
Check the default audio output with silent PCM and list connected gamepads.
Exit with an error on audio failure, or if a required gamepad is absent.";

#[derive(Debug, PartialEq, Eq)]
enum Probe {
    Help,
    Audio,
    Both,
}

fn options(args: &[std::ffi::OsString]) -> Option<Probe> {
    match args {
        [] => Some(Probe::Audio),
        [arg] if arg == "-h" || arg == "--help" => Some(Probe::Help),
        [arg] if arg == "--require-gamepad" => Some(Probe::Both),
        _ => None,
    }
}

fn main() {
    let require_gamepad = match options(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        Some(Probe::Help) => {
            println!("{HELP}");
            return;
        }
        Some(Probe::Audio) => false,
        Some(Probe::Both) => true,
        None => {
            eprintln!("{HELP}");
            std::process::exit(2);
        }
    };
    let audio = qualify_audio();
    let gamepad = qualify_gamepad();
    let report = json!({
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "audio": audio,
        "gamepad": gamepad,
        "accessibility": {
            "status": "runtime-windowed",
            "note": "AccessKit needs a winit window; use the editor/player qualification run"
        }
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).expect("qualification report")
    );
    let gamepad_missing = require_gamepad && !gamepad_connected(&report["gamepad"]);
    let audio_missing = report["audio"]["status"] != "ok";
    if gamepad_missing || audio_missing {
        std::process::exit(1);
    }
}

fn gamepad_connected(report: &serde_json::Value) -> bool {
    report["status"] == "ok" && report["connected"].as_u64().is_some_and(|n| n > 0)
}

fn audio_status(callbacks: u64, errors: u64) -> &'static str {
    if errors != 0 {
        "failed"
    } else if callbacks == 0 {
        "no_callbacks"
    } else {
        "ok"
    }
}

fn stream_status(callbacks: u64, stats: OutputStats) -> &'static str {
    match audio_status(callbacks, stats.errors) {
        "ok" if stats.supplied == 0 => "no_pcm",
        "ok" if stats.missing != 0 => "underrun",
        status => status,
    }
}

fn qualify_audio() -> serde_json::Value {
    let mut worker = match OutputDeviceWorker::spawn_for_rate(48_000, DEFAULT_MIXER_RATE) {
        Ok(worker) => worker,
        Err(error) => {
            return json!({"status": "unavailable", "error": error});
        }
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut connection = None;
    while Instant::now() < deadline && connection.is_none() {
        match worker.poll() {
            Ok(value) => connection = value,
            Err(error) => {
                return json!({"status": "failed", "error": error});
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let Some(connection) = connection else {
        return json!({"status": "timeout"});
    };
    // Feed a second of silent stereo PCM at the *game* rate. An empty queue
    // would report callback activity even if every requested sample was lost.
    let silence = vec![[0.0; 2]; DEFAULT_MIXER_RATE as usize];
    let queued = connection.sender().submit_frames(&silence);
    if queued.submitted != silence.len() {
        return json!({"status":"queue_failed","submitted":queued.submitted});
    }
    std::thread::sleep(Duration::from_millis(80));
    let initial = connection.stats();
    let warm = connection.callback_stats().callbacks;
    let start = Instant::now();
    std::thread::sleep(Duration::from_millis(400));
    let current = connection.stats();
    let stats = OutputStats {
        supplied: current.supplied.saturating_sub(initial.supplied),
        missing: current.missing.saturating_sub(initial.missing),
        errors: current.errors,
    };
    let callbacks = connection.callback_stats();
    let measured = callbacks.callbacks.saturating_sub(warm);
    json!({
        "status": stream_status(measured, stats),
        "sample_rate": connection.device_sample_rate(),
        "mixer_rate": connection.sample_rate(),
        "measurement_ms": start.elapsed().as_secs_f64() * 1000.0,
        "pcm": "stereo silence",
        "supplied": stats.supplied,
        "missing": stats.missing,
        "startup_missing": initial.missing,
        "underrun_ratio": stats.underrun_ratio(),
        "errors": stats.errors,
        "callbacks": measured,
        "last_callback_age_ms": callbacks.last_callback_age_millis,
        "max_callback_gap_ms": callbacks.max_gap_millis
    })
}

fn qualify_gamepad() -> serde_json::Value {
    match voxy_gamepad::GamepadAdapter::new() {
        Ok(mut adapter) => {
            std::thread::sleep(Duration::from_millis(300));
            adapter.drain();
            json!({
                "status": "ok",
                "connected": adapter.connected_count(),
                "names": adapter.connected_names()
            })
        }
        Err(error) => json!({"status": "unavailable", "error": error}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_and_invalid_arguments_do_not_run_a_probe() {
        assert_eq!(options(&[]), Some(Probe::Audio));
        assert_eq!(options(&["--help".into()]), Some(Probe::Help));
        assert_eq!(options(&["--require-gamepad".into()]), Some(Probe::Both));
        assert_eq!(options(&["--require-gamepads".into()]), None);
        assert_eq!(options(&["--help".into(), "game".into()]), None);
    }

    #[test]
    fn audio_requires_fault_free_callback_activity() {
        assert_ne!(audio_status(0, 0), "ok");
        assert_ne!(audio_status(1, 1), "ok");
        assert_eq!(audio_status(1, 0), "ok");
        let mut stats = OutputStats {
            supplied: 0,
            missing: 512,
            errors: 0,
        };
        assert_eq!(stream_status(1, stats), "no_pcm");
        stats.supplied = 256;
        assert_eq!(stream_status(2, stats), "underrun");
        stats.missing = 0;
        assert_eq!(stream_status(2, stats), "ok");
    }

    #[test]
    fn required_gamepad_needs_a_live_backend_and_positive_count() {
        assert!(!gamepad_connected(&json!({"status":"unavailable"})));
        assert!(!gamepad_connected(
            &json!({"status":"failed","connected":1})
        ));
        assert!(!gamepad_connected(&json!({"status":"ok","connected":0})));
        assert!(gamepad_connected(&json!({"status":"ok","connected":1})));
    }
}
