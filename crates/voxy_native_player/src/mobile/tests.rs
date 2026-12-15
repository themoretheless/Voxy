use super::*;
use crate::runtime::StandaloneRuntime;
use voxy_gameplay::{FORWARD, JUMP};
use voxy_player::{desktop::KeyEdge, replay::ReplayHost};
use winit::{
    event::{ElementState, TouchPhase},
    keyboard::KeyCode,
};

const ASSEMBLY: &[u8] =
    include_bytes!("../../../../docs/engine-status-2026-12-12/dynamics/assembly.vpak");

fn isolated(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("voxy-mobile-{}-{name}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

fn tick(runtime: &mut StandaloneRuntime, n: usize) {
    for _ in 0..n {
        runtime.step([1280, 720]).unwrap();
    }
}

#[test]
fn private_package_resumes_at_saved_tick_and_tracks_an_uninterrupted_run() {
    let root = isolated("resume");
    let mut first = MobileGame::open(ASSEMBLY, &root).unwrap();
    let mut control = save::Session::start(ASSEMBLY, None).unwrap();
    tick(&mut first.session.runtime, 19);
    tick(&mut control.runtime, 19);
    first.session.suspend();
    assert!(!first.session.save_failed);
    drop(first);
    let mut next = MobileGame::open(ASSEMBLY, &root).unwrap();
    assert_eq!(next.session.restored, Some(19));
    assert!(next.session.runtime.input.focused());
    tick(&mut next.session.runtime, 45);
    tick(&mut control.runtime, 45);
    assert_eq!(
        next.session.runtime.save_bytes().unwrap(),
        control.runtime.save_bytes().unwrap()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn corrupted_resume_stays_untouched_after_starting_and_suspending_again() {
    let root = isolated("damaged");
    let mut game = MobileGame::open(ASSEMBLY, &root).unwrap();
    tick(&mut game.session.runtime, 4);
    game.session.suspend();
    let dir = std::fs::read_dir(&root)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let slot = dir.join("saves/resume.voxyslot");
    assert!(slot.metadata().unwrap().len() > 10);
    std::fs::write(&slot, b"damaged").unwrap();
    let mut recovered = MobileGame::open(ASSEMBLY, &root).unwrap();
    assert!(recovered.session.save_failed);
    assert_eq!(recovered.session.restored, None);
    tick(&mut recovered.session.runtime, 2);
    recovered.session.suspend();
    assert_eq!(std::fs::read(slot).unwrap(), b"damaged");
    assert!(MobileGame::open(b"bad game", &root).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn two_fingers_keyboard_and_focus_loss_release_only_their_own_sources() {
    let session = save::Session::start(ASSEMBLY, None).unwrap();
    let mut app = MobileGame::new(session);
    app.focus(true);
    let controls = &mut app.controls;
    let runtime = &mut app.session.runtime;
    let size = Vec2::new(1280.0, 720.0);
    let p = Vec2::new(200.0, 550.0);
    controls
        .touch(runtime, 4, TouchPhase::Started, p, size)
        .unwrap();
    controls
        .touch(runtime, 4, TouchPhase::Moved, p - Vec2::Y * 200.0, size)
        .unwrap();
    assert_eq!(runtime.input.control_value(FORWARD), 1.0);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        controls
            .touch(runtime, 9, phase, Vec2::new(1030.0, 540.0), size)
            .unwrap();
    }
    assert_eq!(runtime.input.control_value(JUMP), 1.0);
    tick(runtime, 1);
    controls.after_step(runtime).unwrap();
    assert_eq!(runtime.input.control_value(JUMP), 0.0);
    let edge = KeyEdge {
        code: KeyCode::KeyW,
        state: ElementState::Pressed,
        repeat: false,
        reverse: false,
    };
    controls.key(runtime, edge, size).unwrap();
    controls
        .touch(runtime, 4, TouchPhase::Cancelled, p, size)
        .unwrap();
    assert_eq!(runtime.input.control_value(FORWARD), 1.0);
    app.focus(false);
    app.focus(true);
    assert_eq!(app.session.runtime.input.control_value(FORWARD), 0.0);
    assert_eq!(app.session.runtime.input.control_value(JUMP), 0.0);
}

#[test]
fn rotation_cancels_old_drag_and_tap_and_preserves_keyboard() {
    let mut app = MobileGame::new(save::Session::start(ASSEMBLY, None).unwrap());
    app.focus(true);
    let controls = &mut app.controls;
    let runtime = &mut app.session.runtime;
    let before = Vec2::new(1280.0, 720.0);
    let after = Vec2::new(720.0, 1280.0);
    let start = Vec2::new(200.0, 550.0);
    let other = Vec2::new(1030.0, 540.0);
    for held in [false, true] {
        controls
            .touch(runtime, 12, TouchPhase::Started, start, before)
            .unwrap();
        controls
            .touch(
                runtime,
                12,
                TouchPhase::Moved,
                start - Vec2::Y * 180.0,
                before,
            )
            .unwrap();
        controls
            .touch(runtime, 14, TouchPhase::Started, other, before)
            .unwrap();
        assert_eq!(runtime.input.control_value(FORWARD), 1.0);
        let mut key = KeyEdge {
            code: KeyCode::KeyW,
            state: ElementState::Pressed,
            repeat: false,
            reverse: false,
        };
        if held {
            controls.key(runtime, key, before).unwrap();
        }
        controls.resized(runtime).unwrap();
        controls
            .touch(
                runtime,
                12,
                TouchPhase::Moved,
                start - Vec2::Y * 240.0,
                after,
            )
            .unwrap();
        controls
            .touch(runtime, 14, TouchPhase::Ended, other, after)
            .unwrap();
        assert_eq!(
            runtime.input.control_value(FORWARD),
            if held { 1.0 } else { 0.0 }
        );
        assert_eq!(runtime.input.control_value(JUMP), 0.0);
        key.state = ElementState::Released;
        controls.key(runtime, key, after).unwrap();
        assert_eq!(runtime.input.control_value(FORWARD), 0.0);
    }
}

#[test]
fn navigation_margin_cannot_start_a_tap_or_keep_a_drag_alive() {
    let mut app = MobileGame::new(save::Session::start(ASSEMBLY, None).unwrap());
    app.focus(true);
    let controls = &mut app.controls;
    let runtime = &mut app.session.runtime;
    let size = Vec2::new(1000., 480.);
    let right = Vec2::new(800., 490.);
    let left = Vec2::new(200., 490.);
    let inside = left - Vec2::Y * 100.;
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        controls.touch(runtime, 1, phase, right, size).unwrap();
    }
    assert_eq!(runtime.input.control_value(JUMP), 0.);
    controls
        .touch(runtime, 2, TouchPhase::Started, left, size)
        .unwrap();
    controls
        .touch(runtime, 2, TouchPhase::Moved, inside, size)
        .unwrap();
    assert_eq!(runtime.input.control_value(FORWARD), 0.);
    controls
        .touch(runtime, 3, TouchPhase::Started, inside, size)
        .unwrap();
    controls
        .touch(runtime, 3, TouchPhase::Moved, inside - Vec2::Y * 80., size)
        .unwrap();
    assert_eq!(runtime.input.control_value(FORWARD), 1.);
    controls
        .touch(runtime, 3, TouchPhase::Cancelled, left, size)
        .unwrap();
    assert_eq!(runtime.input.control_value(FORWARD), 0.);
}
