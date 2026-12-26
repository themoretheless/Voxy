//! Phase-2 debugger tests: conditions, watchpoints, bounded memory/expression
//! reads, thread/frame selection, async stop and the crate-level API.
use super::debug::{
    BackendEvent, Breakpoint, DebugBackend, DebugCommand, DebugSession, DebugState, DebugStop,
    DebugValue, InspectValue, LaunchSpec, MemoryDump, StackFrame, StopReason, ThreadInfo,
    Watchpoint,
    fake::{FakeBackend, wait_for_state},
};
use super::*;
#[cfg(unix)]
use std::sync::Arc;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

static PHASE2_SERIAL: AtomicU64 = AtomicU64::new(0);

fn phase2_serial() -> u64 {
    PHASE2_SERIAL.fetch_add(1, Ordering::Relaxed)
}

#[cfg(target_os = "macos")]
const FIXTURE: &str = r#"use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[inline(never)]
fn worker(stop: &AtomicBool) {
    let mut spin: u64 = 0;
    while !stop.load(Ordering::Relaxed) {
        spin = spin.wrapping_add(1);
        std::hint::black_box(spin);
    }
}

#[inline(never)]
fn add(a: i32, b: i32) -> i32 {
    let sum = a + b;
    sum
}

fn main() {
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = Arc::clone(&stop);
    let handle = std::thread::Builder::new()
        .name("worker".into())
        .spawn(move || worker(&stop2))
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(80));
    let mut total: i32 = 0;
    for i in 1..=6 {
        let value = add(i, 2);
        total += value;
        println!("i={i} value={value} total={total}");
    }
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
    println!("done total={total}");
}
"#;

#[cfg(target_os = "macos")]
const STEP_FIXTURE: &str = r#"#[inline(never)]
fn inner(x: i32) -> i32 {
    let doubled = x * 2;
    doubled
}

#[inline(never)]
fn outer(x: i32) -> i32 {
    let step = inner(x);
    step + 10
}

fn slow() {
    // Wide window (up to 30 s) for hosts with heavy external CPU load; after
    // the pause assertions the test writes `release-pause` for fast exit.
    for _ in 0..3000 {
        if std::path::Path::new("release-pause").exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn main() {
    println!("step-start");
    let result = outer(3);
    println!("step-result={result}");
    slow();
    println!("step-done");
}
"#;

#[cfg(target_os = "macos")]
fn is_main_function(function: &str) -> bool {
    function == "main" || function.ends_with("::main")
}

#[cfg(target_os = "macos")]
fn phase2_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "voxy-debug-p2-{tag}-{}-{}",
        std::process::id(),
        phase2_serial()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(target_os = "macos")]
fn compile_phase2_fixture(dir: &Path, source: &str) -> Option<PathBuf> {
    fs::create_dir_all(dir.join("src")).ok()?;
    fs::write(dir.join("src/main.rs"), source).ok()?;
    let status = std::process::Command::new("rustc")
        .args(["-g", "-C", "opt-level=0", "src/main.rs", "-o", "fixture"])
        .current_dir(dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?;
    status.success().then(|| dir.join("fixture"))
}

#[cfg(target_os = "macos")]
fn pump(
    backend: &mut debug::lldb::LldbBackend,
    mut predicate: impl FnMut(&BackendEvent) -> bool,
) -> BackendEvent {
    let deadline = Instant::now() + Duration::from_secs(10);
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
#[expect(
    clippy::too_many_lines,
    reason = "real LLDB end-to-end scenario for conditions, watchpoints, memory, frames and threads"
)]
fn lldb_real_condition_error_watchpoint_memory_frames_and_threads() {
    let dir = phase2_dir("all");
    let program = compile_phase2_fixture(&dir, FIXTURE).expect("compile fixture");
    let mut backend = debug::lldb::LldbBackend::new(&program, &dir).expect("LLDB backend");
    backend.set_launch_timeout(Duration::from_secs(8));
    // First use an invalid condition: LLDB stops at the first hit and reports
    // the condition evaluation error on stderr.
    backend
        .set_breakpoints(&[Breakpoint {
            id: 1,
            rel: "src/main.rs".into(),
            line: 15,
            condition: Some("a ==".into()),
        }])
        .expect("set invalid condition");
    backend
        .launch(&LaunchSpec {
            program,
            args: Vec::new(),
            cwd: dir.clone(),
            stop_at_entry: false,
        })
        .expect("launch");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected stop");
    };
    assert_eq!(stop.reason, StopReason::Breakpoint);
    assert!(
        stop.condition_error
            .as_deref()
            .is_some_and(|error| error.contains("evaluating breakpoint condition")),
        "condition error: {:?}",
        stop.condition_error
    );
    assert!(
        stop.locals
            .iter()
            .any(|local| local.name == "a" && local.value == "1")
    );
    assert!(stop.threads.iter().any(|thread| thread.name == "worker"));
    assert!(stop.threads.iter().any(|thread| thread.name == "main"));

    // Fix the condition to `a == 5`: the loop calls add(1..=6, 2).
    backend
        .set_breakpoints(&[Breakpoint {
            id: 1,
            rel: "src/main.rs".into(),
            line: 15,
            condition: Some("a == 5".into()),
        }])
        .expect("set valid condition");
    backend.command(DebugCommand::Continue).expect("continue");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected condition stop");
    };
    assert_eq!(stop.reason, StopReason::Breakpoint);
    assert!(stop.condition_error.is_none(), "{:?}", stop.condition_error);
    assert!(
        stop.locals
            .iter()
            .any(|local| local.name == "a" && local.value == "5")
    );
    assert!(
        stop.locals
            .iter()
            .any(|local| local.name == "b" && local.value == "2")
    );
    assert!(
        stop.frames
            .iter()
            .any(|frame| frame.function.contains("add"))
    );
    assert!(
        stop.frames
            .iter()
            .any(|frame| frame.function.contains("main"))
    );
    let main_frame = stop
        .frames
        .iter()
        .position(|frame| is_main_function(&frame.function))
        .expect("main frame");

    // Select the main frame and inspect its locals, expression and memory.
    let thread_id = stop.thread.id;
    let selected = backend
        .select_location(thread_id, main_frame)
        .expect("select main frame");
    assert_eq!(selected.selected_frame, main_frame);
    assert_eq!(selected.thread.id, thread_id);
    assert!(
        selected
            .locals
            .iter()
            .any(|local| local.name == "total" && local.value == "18"),
        "main locals: {:?}",
        selected.locals
    );
    let total = backend.evaluate("total").expect("eval total");
    assert_eq!(total.value, "18", "{total:?}");
    let dump = backend.read_memory("&total", 4).expect("read total");
    assert_eq!(dump.bytes, vec![18, 0, 0, 0], "{dump:?}");
    assert!(backend.evaluate("total +").is_err());
    assert!(backend.read_memory("no_such_address + 1", 4).is_err());

    // Select frame 0 again: evaluate `a + 1` and read `&a`.
    let top = backend
        .select_location(thread_id, 0)
        .expect("select top frame");
    assert_eq!(top.selected_frame, 0);
    assert!(
        top.locals
            .iter()
            .any(|local| local.name == "a" && local.value == "5")
    );
    let evaluated = backend.evaluate("a + 1").expect("eval a + 1");
    assert_eq!(evaluated.value, "6", "{evaluated:?}");
    assert!(evaluated.type_name.contains("int"), "{evaluated:?}");
    let dump = backend.read_memory("&a", 4).expect("read a");
    assert_eq!(dump.bytes, vec![5, 0, 0, 0], "{dump:?}");

    // Watch main's `total`: at the next loop iteration it becomes 25.
    let watch_id = 7;
    backend
        .select_location(thread_id, main_frame)
        .expect("select main frame for watch");
    backend
        .add_watchpoint(&Watchpoint {
            id: watch_id,
            target: "&total".into(),
            size: 4,
        })
        .expect("add watchpoint");
    backend
        .set_breakpoints(&[])
        .expect("clear source breakpoints");
    backend
        .command(DebugCommand::Continue)
        .expect("continue to watchpoint");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected watchpoint stop");
    };
    assert_eq!(stop.reason, StopReason::Watchpoint);
    assert_eq!(stop.watchpoint, Some(watch_id));
    let watch_value = stop.watch_value.clone().unwrap_or_default();
    assert!(watch_value.contains("25"), "watch value: {watch_value:?}");
    assert!(
        stop.frames[0].function.contains("main"),
        "{:?}",
        stop.frames
    );
    assert!(
        stop.locals
            .iter()
            .any(|local| local.name == "total" && local.value == "25"),
        "locals: {:?}",
        stop.locals
    );

    // Switch to the worker thread and select its `worker` frame.
    let worker_id = stop
        .threads
        .iter()
        .find(|thread| thread.name == "worker")
        .map(|thread| thread.id)
        .expect("worker thread in list");
    let worker_stop = backend
        .select_location(worker_id, 0)
        .expect("select worker thread");
    assert_eq!(worker_stop.thread.id, worker_id);
    let worker_frame = worker_stop
        .frames
        .iter()
        .position(|frame| frame.function.contains("worker"))
        .expect("worker frame");
    let selected_worker = backend
        .select_location(worker_id, worker_frame)
        .expect("select worker frame");
    assert_eq!(selected_worker.selected_frame, worker_frame);
    assert!(
        selected_worker
            .locals
            .iter()
            .any(|local| local.name == "spin" || local.name == "stop"),
        "worker locals: {:?}",
        selected_worker.locals
    );

    // Return to the main thread, remove the watchpoint and run to exit.
    backend
        .select_location(thread_id, 0)
        .expect("select main thread");
    backend
        .remove_watchpoint(watch_id)
        .expect("remove watchpoint");
    backend
        .command(DebugCommand::Continue)
        .expect("continue to exit");
    let event = pump(&mut backend, |event| {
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
        output.stdout.contains("done total=33"),
        "stdout: {:?}",
        output.stdout
    );
    backend.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(target_os = "macos")]
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "real LLDB scenario for skipped conditions plus step into/out/over and pause"
)]
fn lldb_real_condition_false_skips_and_step_into_out_pause_work() {
    // Part 1: a condition that is never true skips every add() hit.
    let dir = phase2_dir("false");
    let program = compile_phase2_fixture(&dir, FIXTURE).expect("compile fixture");
    let mut backend = debug::lldb::LldbBackend::new(&program, &dir).expect("LLDB backend");
    backend.set_launch_timeout(Duration::from_secs(8));
    backend
        .set_breakpoints(&[Breakpoint {
            id: 1,
            rel: "src/main.rs".into(),
            line: 15,
            condition: Some("a > 100".into()),
        }])
        .expect("set false condition");
    backend
        .launch(&LaunchSpec {
            program,
            args: Vec::new(),
            cwd: dir.clone(),
            stop_at_entry: false,
        })
        .expect("launch");
    let event = pump(&mut backend, |event| {
        matches!(
            event,
            BackendEvent::Exited { .. } | BackendEvent::Stopped(_)
        )
    });
    let BackendEvent::Exited { code, success } = event else {
        panic!("condition a > 100 should never stop: {event:?}");
    };
    assert_eq!(code, Some(0));
    assert!(success);
    backend.shutdown();
    let _ = fs::remove_dir_all(&dir);

    // Part 2: step into, step out, step over and pause/interrupt.
    let dir = phase2_dir("steps");
    let program = compile_phase2_fixture(&dir, STEP_FIXTURE).expect("compile fixture");
    let mut backend = debug::lldb::LldbBackend::new(&program, &dir).expect("LLDB backend");
    backend.set_launch_timeout(Duration::from_secs(8));
    backend
        .set_breakpoints(&[Breakpoint {
            id: 1,
            rel: "src/main.rs".into(),
            line: 9,
            condition: None,
        }])
        .expect("set step breakpoint");
    backend
        .launch(&LaunchSpec {
            program,
            args: Vec::new(),
            cwd: dir.clone(),
            stop_at_entry: false,
        })
        .expect("launch");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected outer stop");
    };
    assert!(
        stop.frames[0].function.contains("outer"),
        "{:?}",
        stop.frames
    );

    backend.command(DebugCommand::StepInto).expect("step into");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected step-into stop");
    };
    assert_eq!(stop.reason, StopReason::Step);
    assert!(
        stop.frames[0].function.contains("inner"),
        "{:?}",
        stop.frames
    );

    backend.command(DebugCommand::StepOut).expect("step out");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected step-out stop");
    };
    assert_eq!(stop.reason, StopReason::Step);
    assert!(
        stop.frames[0].function.contains("outer"),
        "{:?}",
        stop.frames
    );

    backend.command(DebugCommand::StepOver).expect("step over");
    let event = pump(&mut backend, |event| {
        matches!(event, BackendEvent::Stopped(_))
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("expected step-over stop");
    };
    assert_eq!(stop.reason, StopReason::Step);
    assert!(
        stop.frames[0].function.contains("outer"),
        "{:?}",
        stop.frames
    );

    backend.set_breakpoints(&[]).expect("clear breakpoints");
    backend.command(DebugCommand::Continue).expect("continue");
    let event = pump(&mut backend, |event| matches!(event, BackendEvent::Running));
    assert!(matches!(event, BackendEvent::Running));
    backend
        .command(DebugCommand::Pause)
        .expect("pause while running");
    let event = pump(&mut backend, |event| {
        matches!(
            event,
            BackendEvent::Stopped(_) | BackendEvent::Exited { .. }
        )
    });
    let BackendEvent::Stopped(stop) = event else {
        panic!("pause should stop the running debuggee, got {event:?}");
    };
    assert_eq!(stop.reason, StopReason::Pause);
    assert!(!stop.frames.is_empty());

    fs::write(dir.join("release-pause"), b"1").expect("write release-pause marker");
    backend
        .command(DebugCommand::Continue)
        .expect("continue after pause");
    let event = pump(&mut backend, |event| {
        matches!(
            event,
            BackendEvent::Exited { .. } | BackendEvent::Stopped(_)
        )
    });
    let BackendEvent::Exited { code, success } = event else {
        panic!("unexpected stop after pause: {event:?}");
    };
    assert_eq!(code, Some(0));
    assert!(success);
    let output = backend.drain_output();
    assert!(
        output.stdout.contains("step-result=16"),
        "stdout: {:?}",
        output.stdout
    );
    assert!(
        output.stdout.contains("step-done"),
        "stdout: {:?}",
        output.stdout
    );
    backend.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "voxy-debug-p2-game-{}-{}",
            std::process::id(),
            phase2_serial()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn engine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn template(temp: &Temp, name: &str) -> PathBuf {
    let root = temp.0.join(name);
    source::create(&engine(), &root).unwrap();
    root
}

fn fake_stop() -> DebugStop {
    DebugStop {
        reason: StopReason::Breakpoint,
        thread: ThreadInfo {
            id: 1,
            name: "main".into(),
        },
        threads: vec![
            ThreadInfo {
                id: 1,
                name: "main".into(),
            },
            ThreadInfo {
                id: 2,
                name: "worker".into(),
            },
        ],
        frames: vec![
            StackFrame {
                index: 0,
                function: "main::add".into(),
                file: Some("src/main.rs".into()),
                line: Some(12),
            },
            StackFrame {
                index: 1,
                function: "main::compute".into(),
                file: Some("src/main.rs".into()),
                line: Some(8),
            },
        ],
        locals: vec![DebugValue {
            name: "a".into(),
            type_name: "i32".into(),
            value: "5".into(),
            argument: true,
        }],
        breakpoint: Some(1),
        ..Default::default()
    }
}

fn fake_spec() -> LaunchSpec {
    LaunchSpec {
        program: PathBuf::from("/tmp/voxy-fake-host-game"),
        args: vec!["--editor".into(), "project.voxy".into()],
        cwd: std::env::temp_dir(),
        stop_at_entry: false,
    }
}

fn fake_game_spec(root: &Path) -> LaunchSpec {
    LaunchSpec {
        program: root.join("target/debug/host-game"),
        args: vec!["--editor".into(), "project.voxy".into()],
        cwd: root.to_path_buf(),
        stop_at_entry: false,
    }
}

fn conditional_breakpoint(condition: &str) -> Breakpoint {
    Breakpoint {
        id: 1,
        rel: "src/main.rs".into(),
        line: 12,
        condition: Some(condition.into()),
    }
}

fn poll_until(game: &mut RustGame, mut predicate: impl FnMut(&RustGame) -> bool) -> bool {
    super::debug_view::wait_until(|| {
        game.poll_debug();
        predicate(game)
    })
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers breakpoint conditions plus watchpoint and inspection validation together"
)]
fn debug_ui_conditions_watchpoints_and_inspection_validation() {
    let temp = Temp::new();
    let root = template(&temp, "Rust");
    let mut game = RustGame::new(Some(&root)).unwrap();
    let id = game
        .debug_add_breakpoint_with_condition("main.rs", 2, Some("  a > 2  "))
        .unwrap();
    assert_eq!(
        game.debug.breakpoints[0].condition.as_deref(),
        Some("a > 2")
    );
    assert_eq!(
        game.debug.breakpoints[0].describe(),
        "src/main.rs:2 if a > 2"
    );
    assert!(
        game.debug_add_breakpoint_with_condition("main.rs", 2, Some("b"))
            .unwrap_err()
            .contains("already has a breakpoint")
    );
    assert!(
        game.debug_add_breakpoint_with_condition("main.rs", 3, Some("a\nb"))
            .unwrap_err()
            .contains("single line")
    );
    assert!(
        game.debug_add_breakpoint_with_condition("main.rs", 3, Some(&"x".repeat(200)))
            .unwrap_err()
            .contains("too long")
    );
    assert!(
        game.debug_set_breakpoint_condition(id, Some("a == 1"))
            .unwrap()
    );
    assert_eq!(
        game.debug.breakpoints[0].condition.as_deref(),
        Some("a == 1")
    );
    assert!(game.debug_set_breakpoint_condition(id, None).unwrap());
    assert_eq!(game.debug.breakpoints[0].condition, None);
    assert!(!game.debug_set_breakpoint_condition(999, Some("a")).unwrap());
    assert!(
        game.debug_set_breakpoint_condition(id, Some("bad\n"))
            .unwrap_err()
            .contains("single line")
    );

    // Watchpoints require a stopped session and bounded target/size.
    assert!(
        game.debug_add_watchpoint("&total", 4)
            .unwrap_err()
            .contains("Stop the debuggee")
    );
    let fake = FakeBackend::new().events([BackendEvent::Stopped(fake_stop())]);
    let log = fake.log();
    game.debug_start_session(fake_spec(), Some(Box::new(fake)))
        .unwrap();
    assert!(poll_until(&mut game, |game| game.debug.state.is_stopped()));
    assert!(
        game.debug_add_watchpoint("", 4)
            .unwrap_err()
            .contains("cannot be empty")
    );
    assert!(
        game.debug_add_watchpoint("&total", 3)
            .unwrap_err()
            .contains("1, 2, 4 or 8")
    );
    let first = game.debug_add_watchpoint("&total", 4).unwrap();
    assert!(
        game.debug_add_watchpoint("&total", 8)
            .unwrap_err()
            .contains("already watched")
    );
    for index in 0..7 {
        game.debug_add_watchpoint(&format!("&slot{index}"), 8)
            .unwrap();
    }
    assert!(
        game.debug_add_watchpoint("&overflow", 4)
            .unwrap_err()
            .contains("At most 8")
    );
    game.debug_remove_watchpoint(first);
    assert!(
        game.debug_add_watchpoint("&overflow", 4).is_ok(),
        "a slot freed by remove is reusable"
    );
    assert!(!game.debug_remove_watchpoint(first));

    // Validation errors for expression/memory requests.
    assert!(
        game.debug_evaluate("  ")
            .unwrap_err()
            .contains("cannot be empty")
    );
    assert!(
        game.debug_read_memory("&a", 0)
            .unwrap_err()
            .contains("between 1 and 64")
    );
    assert!(
        game.debug_read_memory("", 4)
            .unwrap_err()
            .contains("cannot be empty")
    );
    assert!(game.debug_evaluate("a + 1").is_ok());
    assert!(game.debug_read_memory("&a", 4).is_ok());
    assert!(super::debug_view::wait_until(|| {
        game.poll_debug();
        let log = log.lock().unwrap();
        log.evaluations == vec!["a + 1"] && log.memory_reads == vec![("&a".into(), 4)]
    }));
    assert!(game.debug.inspect.is_some());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "single session scenario covering conditions, watchpoints, inspection and selection"
)]
fn fake_session_supports_conditions_watchpoints_inspection_and_selection() {
    let stop = fake_stop();
    let select_stop = DebugStop {
        reason: StopReason::Other,
        selected_frame: 1,
        locals: vec![DebugValue {
            name: "total".into(),
            type_name: "i32".into(),
            value: "18".into(),
            argument: false,
        }],
        ..fake_stop()
    };
    let fake = FakeBackend::new()
        .events([BackendEvent::Stopped(stop.clone())])
        .eval_value(InspectValue {
            type_name: "int".into(),
            value: "6".into(),
        })
        .memory_dump(MemoryDump {
            address: 0x1000,
            bytes: vec![5, 0, 0, 0],
        })
        .select_stop(select_stop);
    let log = fake.log();
    let mut session = DebugSession::start(
        fake_spec(),
        vec![conditional_breakpoint("a > 2")],
        Box::new(fake),
    );
    let snapshot = wait_for_state(&session, Duration::from_secs(2), DebugState::is_stopped);
    assert!(snapshot.active);
    assert_eq!(
        log.lock().unwrap().breakpoints[0][0].condition.as_deref(),
        Some("a > 2")
    );
    assert!(session.set_breakpoints(vec![conditional_breakpoint("a == 5")]));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if log.lock().unwrap().breakpoints.len() >= 2 {
            break;
        }
        assert!(Instant::now() < deadline, "condition update not applied");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        log.lock().unwrap().breakpoints[1][0].condition.as_deref(),
        Some("a == 5")
    );

    let watchpoint = Watchpoint {
        id: 3,
        target: "&total".into(),
        size: 4,
    };
    assert!(session.add_watchpoint(watchpoint.clone()));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if log.lock().unwrap().watchpoints_added == vec![watchpoint.clone()] {
            break;
        }
        assert!(Instant::now() < deadline, "watchpoint add not handled");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(session.remove_watchpoint(3));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if log.lock().unwrap().watchpoints_removed == vec![3] {
            break;
        }
        assert!(Instant::now() < deadline, "watchpoint remove not handled");
        std::thread::sleep(Duration::from_millis(5));
    }

    assert!(session.evaluate("a + 1".into()));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let snapshot = session.snapshot();
        if let Some(debug::InspectResult::Value { expression, value }) = snapshot.inspect {
            assert_eq!(expression, "a + 1");
            assert_eq!(value.value, "6");
            break;
        }
        assert!(Instant::now() < deadline, "evaluation result missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(session.read_memory("&a".into(), 4));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let snapshot = session.snapshot();
        if let Some(debug::InspectResult::Memory { target, dump }) = snapshot.inspect {
            assert_eq!(target, "&a");
            assert_eq!(dump.bytes, vec![5, 0, 0, 0]);
            break;
        }
        assert!(Instant::now() < deadline, "memory result missing");
        std::thread::sleep(Duration::from_millis(5));
    }

    assert!(session.select_location(1, 1));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let snapshot = session.snapshot();
        if let DebugState::Stopped(stop) = &snapshot.state
            && stop.selected_frame == 1
        {
            assert_eq!(stop.reason, StopReason::Breakpoint, "reason preserved");
            assert!(
                stop.locals
                    .iter()
                    .any(|local| local.name == "total" && local.value == "18")
            );
            break;
        }
        assert!(Instant::now() < deadline, "selection result missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(log.lock().unwrap().selections, vec![(1, 1)]);
    let final_snapshot = session.terminate_and_join();
    assert_eq!(final_snapshot.state, DebugState::Terminated);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers all nonfatal notice paths in one session scenario"
)]
fn fake_session_operation_errors_become_nonfatal_notices() {
    let fake = FakeBackend::new()
        .events([BackendEvent::Stopped(fake_stop())])
        .set_breakpoints_error_after(1, "sync failed")
        .watchpoint_error("watch failed")
        .eval_error("eval failed")
        .memory_error("memory failed")
        .select_error("select failed");
    let log = fake.log();
    let mut session = DebugSession::start(fake_spec(), Vec::new(), Box::new(fake));
    wait_for_state(&session, Duration::from_secs(2), DebugState::is_stopped);
    assert!(session.snapshot().notice.is_none());

    assert!(session.set_breakpoints(vec![conditional_breakpoint("a == 5")]));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let snapshot = session.snapshot();
        if snapshot
            .notice
            .as_ref()
            .is_some_and(|notice| notice.message == "sync failed")
        {
            assert!(snapshot.active, "sync failure must not end the session");
            assert!(snapshot.state.is_stopped());
            break;
        }
        assert!(Instant::now() < deadline, "sync notice missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(log.lock().unwrap().breakpoints, vec![Vec::new()]);

    // The next successful sync clears the notice.
    assert!(session.set_breakpoints(Vec::new()));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if session.snapshot().notice.is_none() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "successful sync did not clear notice"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    assert!(session.add_watchpoint(Watchpoint {
        id: 9,
        target: "&total".into(),
        size: 4,
    }));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let snapshot = session.snapshot();
        if let Some(notice) = &snapshot.notice {
            assert_eq!(notice.message, "watch failed");
            assert_eq!(notice.watchpoint, Some(9), "failed watchpoint id reported");
            assert!(snapshot.active);
            break;
        }
        assert!(Instant::now() < deadline, "watch notice missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(session.evaluate("a".into()));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if session
            .snapshot()
            .notice
            .as_ref()
            .is_some_and(|notice| notice.message == "eval failed")
        {
            break;
        }
        assert!(Instant::now() < deadline, "eval notice missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(session.read_memory("&a".into(), 4));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if session
            .snapshot()
            .notice
            .as_ref()
            .is_some_and(|notice| notice.message == "memory failed")
        {
            break;
        }
        assert!(Instant::now() < deadline, "memory notice missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(session.select_location(1, 0));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if session
            .snapshot()
            .notice
            .as_ref()
            .is_some_and(|notice| notice.message == "select failed")
        {
            break;
        }
        assert!(Instant::now() < deadline, "select notice missing");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(session.active());
    assert_eq!(session.terminate_and_join().state, DebugState::Terminated);
}

#[test]
fn fake_rust_game_shows_condition_errors_and_rolls_back_failed_watchpoints() {
    let temp = Temp::new();
    let root = template(&temp, "Rust");
    let mut game = RustGame::new(Some(&root)).unwrap();
    let mut error_stop = fake_stop();
    error_stop.condition_error =
        Some("error evaluating breakpoint condition: expected expression".into());
    let fake = FakeBackend::new().events([BackendEvent::Stopped(error_stop)]);
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(poll_until(&mut game, |game| game.debug.state.is_stopped()));
    assert!(
        game.error
            .as_deref()
            .is_some_and(|error| error.contains("Breakpoint condition error")),
        "{:?}",
        game.error
    );
    assert!(
        game.debug
            .state
            .stop()
            .and_then(|stop| stop.condition_error.as_ref())
            .is_some()
    );
    game.stop_debug();
    assert!(poll_until(&mut game, |game| !game.debug.stopping_active()));

    let mut game = RustGame::new(Some(&root)).unwrap();
    let fake = FakeBackend::new()
        .events([BackendEvent::Stopped(fake_stop())])
        .watchpoint_error("watchpoint failed")
        .eval_error("eval failed");
    let log = fake.log();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(poll_until(&mut game, |game| game.debug.state.is_stopped()));
    assert!(game.debug_add_watchpoint("&total", 4).is_ok());
    assert_eq!(game.debug.watchpoints.len(), 1);
    assert!(poll_until(&mut game, |game| {
        game.debug.notice.is_some() && game.debug.watchpoints.is_empty()
    }));
    assert_eq!(game.debug.notice.as_deref(), Some("watchpoint failed"));
    assert!(
        game.debug.state.is_stopped(),
        "failed watchpoint is nonfatal"
    );
    assert!(game.debug_session_active());
    assert_eq!(log.lock().unwrap().watchpoints_added.len(), 1);

    assert!(game.debug_evaluate("a + 1").is_ok());
    assert!(poll_until(&mut game, |game| {
        game.debug.notice.as_deref() == Some("eval failed")
    }));
    assert!(game.debug.inspect.is_none());
    assert!(game.debug.state.is_stopped());
    game.stop_debug();
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers lazy startup, endpoint errors and bounded stop/close/drop in one timeline scenario"
)]
fn async_start_stop_and_drop_are_bounded_on_slow_backends() {
    let temp = Temp::new();
    let root = template(&temp, "Rust");

    // Lazy backend creation happens in the worker, never on the UI thread.
    let start = Instant::now();
    let mut session = DebugSession::start_lazy(fake_spec(), Vec::new(), |_kill| {
        std::thread::sleep(Duration::from_millis(350));
        Ok(Box::new(FakeBackend::new()) as Box<dyn DebugBackend>)
    });
    assert!(
        start.elapsed() < Duration::from_millis(120),
        "start_lazy blocked {:?}",
        start.elapsed()
    );
    assert!(session.active());
    assert!(matches!(session.snapshot().state, DebugState::Starting));
    assert!(session.request_terminate());
    assert!(
        session.wait_inactive(Duration::from_secs(3)),
        "lazy startup did not settle"
    );
    let snapshot = session.snapshot();
    assert_eq!(snapshot.state, DebugState::Terminated);
    session.finish();

    // A missing real debugger executable fails asynchronously.
    let mut game = RustGame::new(Some(&root)).unwrap();
    let start = Instant::now();
    game.debug_start_session(
        LaunchSpec {
            program: root.join("missing-host-game"),
            args: Vec::new(),
            cwd: root.clone(),
            stop_at_entry: false,
        },
        None,
    )
    .unwrap();
    assert!(
        start.elapsed() < Duration::from_millis(120),
        "debug_start_session blocked {:?}",
        start.elapsed()
    );
    assert!(
        poll_until(&mut game, |game| matches!(
            game.debug.state,
            DebugState::Error(_)
        )),
        "expected async backend error, got {:?}",
        game.debug.state
    );
    assert!(
        game.error
            .as_deref()
            .is_some_and(|error| error.contains("Debug executable not found")),
        "{:?}",
        game.error
    );

    // Stopping a backend blocked in launch returns within the grace window.
    let mut game = RustGame::new(Some(&root)).unwrap();
    let fake = FakeBackend::new().launch_delay(Duration::from_millis(450));
    let log = fake.log();
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(super::debug_view::wait_until(|| {
        log.lock().unwrap().launch.is_some()
    }));
    let start = Instant::now();
    game.stop_debug();
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(150),
        "stop_debug blocked {elapsed:?} on a slow launch"
    );
    assert_eq!(game.debug.state, DebugState::Stopping);
    assert!(game.debug.stopping_active());
    assert!(
        poll_until(&mut game, |game| !game.debug.stopping_active()),
        "detached stop was not reaped"
    );
    assert_eq!(game.debug.state, DebugState::Terminated);
    assert!(
        super::debug_view::wait_until(|| shutdown.load(Ordering::Acquire)),
        "slow backend was not shut down"
    );

    // Stopping while the worker is blocked in a command dispatch is bounded.
    let mut game = RustGame::new(Some(&root)).unwrap();
    let fake = FakeBackend::new()
        .events([BackendEvent::Stopped(fake_stop())])
        .command_delay(Duration::from_millis(450));
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(poll_until(&mut game, |game| game.debug.state.is_stopped()));
    let start = Instant::now();
    assert!(game.debug_command(DebugCommand::Continue));
    assert!(
        start.elapsed() < Duration::from_millis(120),
        "command dispatch blocked {:?}",
        start.elapsed()
    );
    std::thread::sleep(Duration::from_millis(30));
    let start = Instant::now();
    game.stop_debug();
    assert!(
        start.elapsed() < Duration::from_millis(150),
        "stop_debug blocked {:?} while a command was in flight",
        start.elapsed()
    );
    assert!(poll_until(&mut game, |game| !game.debug.stopping_active()));
    assert_eq!(game.debug.state, DebugState::Terminated);
    assert!(super::debug_view::wait_until(
        || shutdown.load(Ordering::Acquire)
    ));

    // Closing the window and dropping the game are bounded too.
    let mut game = RustGame::new(Some(&root)).unwrap();
    let fake = FakeBackend::new().launch_delay(Duration::from_millis(450));
    let log = fake.log();
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(super::debug_view::wait_until(|| {
        log.lock().unwrap().launch.is_some()
    }));
    let start = Instant::now();
    game.request_close();
    assert!(
        start.elapsed() < Duration::from_millis(150),
        "request_close blocked {:?}",
        start.elapsed()
    );
    assert!(game.done && game.finished());
    assert!(game.debug.stopping_active());
    assert!(poll_until(&mut game, |game| !game.debug.stopping_active()));
    assert_eq!(game.debug.state, DebugState::Terminated);
    assert!(super::debug_view::wait_until(
        || shutdown.load(Ordering::Acquire)
    ));

    let mut game = RustGame::new(Some(&root)).unwrap();
    let fake = FakeBackend::new().launch_delay(Duration::from_millis(450));
    let log = fake.log();
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(super::debug_view::wait_until(|| {
        log.lock().unwrap().launch.is_some()
    }));
    let start = Instant::now();
    drop(game);
    assert!(
        start.elapsed() < Duration::from_millis(150),
        "drop blocked {:?}",
        start.elapsed()
    );
    assert!(
        super::debug_view::wait_until(|| shutdown.load(Ordering::Acquire)),
        "detached worker after drop was not shut down"
    );

    // Breakpoint synchronization also runs in the worker; a slow sync cannot
    // block Stop.
    let mut game = RustGame::new(Some(&root)).unwrap();
    let fake = FakeBackend::new().breakpoints_delay(Duration::from_millis(450));
    let started = fake.breakpoints_started();
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(super::debug_view::wait_until(
        || started.load(Ordering::Acquire)
    ));
    let start = Instant::now();
    game.stop_debug();
    assert!(
        start.elapsed() < Duration::from_millis(150),
        "stop_debug blocked {:?} during breakpoint sync",
        start.elapsed()
    );
    assert!(poll_until(&mut game, |game| !game.debug.stopping_active()));
    assert_eq!(game.debug.state, DebugState::Terminated);
    assert!(super::debug_view::wait_until(
        || shutdown.load(Ordering::Acquire)
    ));
}

#[cfg(unix)]
#[test]
fn kill_switch_kills_debugger_group_and_inferior() {
    use std::os::unix::process::CommandExt as _;
    use std::process::{Command, Stdio};
    let child = Command::new("sh")
        .args(["-c", "exec sleep 30"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let inferior = Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let switch = Arc::new(debug::KillSwitch::default());
    switch.set_debugger(child.id());
    switch.set_inferior(inferior.id());
    switch.kill_now();
    let mut child = child;
    let mut inferior = inferior;
    let deadline = Instant::now() + Duration::from_secs(3);
    let (mut child_done, mut inferior_done) = (false, false);
    while Instant::now() < deadline && (!child_done || !inferior_done) {
        if !child_done {
            child_done = child.try_wait().unwrap().is_some();
        }
        if !inferior_done {
            inferior_done = inferior.try_wait().unwrap().is_some();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(child_done, "debugger process group survived kill_now");
    assert!(inferior_done, "inferior survived kill_now");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "crate API scenario covering snapshot, breakpoints, watchpoints, selection, inspection and exit"
)]
fn crate_debugger_api_exposes_snapshot_and_controls() {
    let temp = Temp::new();
    let root = template(&temp, "Rust");
    let mut game: crate::project_browser::RustGame = RustGame::new(Some(&root)).unwrap();
    game.debugger_poll();
    let snapshot = game.debugger_snapshot();
    assert_eq!(snapshot.state, "Idle");
    assert!(!snapshot.stopped && !snapshot.running);

    let id = game
        .debugger_add_breakpoint("main.rs:2", Some("a > 1"))
        .unwrap();
    let snapshot = game.debugger_snapshot();
    assert_eq!(snapshot.breakpoints.len(), 1);
    assert_eq!(snapshot.breakpoints[0].spec, "src/main.rs:2");
    assert_eq!(snapshot.breakpoints[0].condition.as_deref(), Some("a > 1"));
    assert!(
        game.debugger_set_breakpoint_condition(id, Some("a == 5"))
            .unwrap()
    );
    assert!(
        game.debugger_set_breakpoint_condition(id, Some("bad\n"))
            .is_err()
    );
    assert_eq!(
        game.debugger_snapshot().breakpoints[0].condition.as_deref(),
        Some("a == 5")
    );

    let main_frame_one = DebugStop {
        reason: StopReason::Other,
        selected_frame: 1,
        locals: vec![DebugValue {
            name: "total".into(),
            type_name: "i32".into(),
            value: "18".into(),
            argument: false,
        }],
        ..fake_stop()
    };
    let worker_top = DebugStop {
        reason: StopReason::Other,
        thread: ThreadInfo {
            id: 2,
            name: "worker".into(),
        },
        threads: vec![
            ThreadInfo {
                id: 1,
                name: "main".into(),
            },
            ThreadInfo {
                id: 2,
                name: "worker".into(),
            },
        ],
        selected_frame: 0,
        frames: vec![
            StackFrame {
                index: 0,
                function: "main::worker".into(),
                file: Some("src/main.rs".into()),
                line: Some(24),
            },
            StackFrame {
                index: 1,
                function: "main::main".into(),
                file: Some("src/main.rs".into()),
                line: Some(25),
            },
        ],
        locals: vec![DebugValue {
            name: "spin".into(),
            type_name: "u64".into(),
            value: "41".into(),
            argument: false,
        }],
        ..fake_stop()
    };
    let fake = FakeBackend::new()
        .events([BackendEvent::Stopped(fake_stop())])
        .eval_value(InspectValue {
            type_name: "int".into(),
            value: "6".into(),
        })
        .memory_dump(MemoryDump {
            address: 0x1000,
            bytes: vec![5, 0, 0, 0],
        })
        .select_stops([main_frame_one, worker_top])
        .on_command([
            BackendEvent::Running,
            BackendEvent::Exited {
                code: Some(0),
                success: true,
            },
        ]);
    let log = fake.log();
    game.debug_start_session(fake_game_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        game.debugger_snapshot().stopped
    }));
    let snapshot = game.debugger_snapshot();
    assert!(snapshot.stopped);
    assert_eq!(snapshot.state, "breakpoint at src/main.rs:12");
    assert_eq!(snapshot.reason.as_deref(), Some("breakpoint"));
    assert_eq!(snapshot.location.as_deref(), Some("src/main.rs:12"));
    assert_eq!(snapshot.threads.len(), 2);
    assert!(
        snapshot
            .threads
            .iter()
            .any(|thread| thread.id == 1 && thread.selected)
    );
    assert_eq!(snapshot.frames.len(), 2);
    assert!(snapshot.frames[0].selected);
    assert!(
        snapshot
            .locals
            .iter()
            .any(|local| local == "arg a: i32 = 5")
    );
    assert_eq!(snapshot.breakpoints[0].condition.as_deref(), Some("a == 5"));

    let watch = game.debugger_add_watchpoint("&total", 4).unwrap();
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        game.debugger_snapshot().watchpoints.len() == 1
            && log.lock().unwrap().watchpoints_added.len() == 1
    }));
    let snapshot = game.debugger_snapshot();
    assert_eq!(snapshot.watchpoints[0].id, watch);
    assert_eq!(snapshot.watchpoints[0].target, "&total");
    assert_eq!(snapshot.watchpoints[0].size, 4);
    assert_eq!(log.lock().unwrap().watchpoints_added.len(), 1);

    assert!(game.debugger_select_frame(1));
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        let snapshot = game.debugger_snapshot();
        log.lock().unwrap().selections == vec![(1, 1)]
            && snapshot
                .threads
                .iter()
                .any(|thread| thread.id == 1 && thread.selected)
            && snapshot
                .frames
                .iter()
                .any(|frame| frame.selected && frame.index == 1)
    }));
    let snapshot = game.debugger_snapshot();
    assert!(
        snapshot
            .locals
            .iter()
            .any(|local| local == "let total: i32 = 18")
    );

    // Selecting thread 2 switches the selected thread, backtrace and locals to
    // the worker thread returned by the fake backend.
    assert!(game.debugger_select_thread(2));
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        let snapshot = game.debugger_snapshot();
        log.lock().unwrap().selections == vec![(1, 1), (2, 0)]
            && snapshot
                .threads
                .iter()
                .any(|thread| thread.id == 2 && thread.selected)
            && snapshot
                .threads
                .iter()
                .all(|thread| !(thread.id == 1 && thread.selected))
            && snapshot
                .frames
                .first()
                .is_some_and(|frame| frame.selected && frame.function.contains("worker"))
    }));
    let snapshot = game.debugger_snapshot();
    assert_eq!(snapshot.reason.as_deref(), Some("breakpoint"));
    assert_eq!(snapshot.location.as_deref(), Some("src/main.rs:24"));
    assert!(
        snapshot
            .locals
            .iter()
            .any(|local| local == "let spin: u64 = 41"),
        "{:?}",
        snapshot.locals
    );

    assert!(game.debugger_evaluate("a + 1").is_ok());
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        game.debugger_snapshot()
            .inspect
            .as_deref()
            .is_some_and(|text| text.contains('6'))
    }));
    assert!(game.debugger_read_memory("&total", 4).is_ok());
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        game.debugger_snapshot()
            .inspect
            .as_deref()
            .is_some_and(|text| text.contains("05 00 00 00"))
    }));
    assert!(game.debugger_command("step_over"));
    assert!(super::debug_view::wait_until(|| {
        game.debugger_poll();
        game.debugger_snapshot().state.starts_with("Exited")
    }));
    assert!(!game.debugger_command("not-a-command"));
    assert!(game.debugger_remove_watchpoint(watch));
    assert!(!game.debugger_remove_breakpoint(999));
    assert!(game.debugger_remove_breakpoint(id));
}

#[cfg(target_os = "macos")]
#[test]
fn lldb_real_rust_game_stop_terminates_running_debuggee_quickly() {
    let temp = Temp::new();
    let root = template(&temp, "Rust");
    fs::write(
        root.join("src/main.rs"),
        "fn main() {\n    for _ in 0..200 {\n        std::thread::sleep(std::time::Duration::from_millis(10));\n    }\n}\n",
    )
    .unwrap();
    let status = std::process::Command::new("rustc")
        .args(["-g", "-C", "opt-level=0", "src/main.rs", "-o", "fixture"])
        .current_dir(&root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if !status.is_ok_and(|status| status.success()) {
        return;
    }
    let mut game = RustGame::new(Some(&root)).unwrap();
    game.debug_start_session(
        LaunchSpec {
            program: root.join("fixture"),
            args: Vec::new(),
            cwd: root.clone(),
            stop_at_entry: false,
        },
        None,
    )
    .unwrap();
    assert!(
        super::debug_view::wait_until(|| {
            game.poll_debug();
            game.debug.state.is_running()
        }),
        "debuggee did not start: {:?}",
        game.debug.state
    );
    let start = Instant::now();
    game.stop_debug();
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(300),
        "stop_debug on a running real debuggee took {elapsed:?}"
    );
    assert!(
        super::debug_view::wait_until(|| {
            game.poll_debug();
            !game.debug.stopping_active() && !game.debug_session_active()
        }),
        "stopped session was not reaped: {:?}",
        game.debug.state
    );
    assert_eq!(game.debug.state, DebugState::Terminated);
    let _ = fs::remove_dir_all(&root);
}
