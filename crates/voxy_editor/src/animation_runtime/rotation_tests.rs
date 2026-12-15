use crate::ModelAnimation;
use glam::{Quat, Vec3};
use std::sync::Arc;
use voxy_gameplay::{BoxCollider, CharacterBody};

#[test]
fn ordinary_play_rotates_from_rig_limits_at_wall_and_stop_restores_authoring() {
    ordinary_play(false);
}

#[test]
fn ordinary_play_composes_moving_root_and_stop_restores_authoring() {
    ordinary_play(true);
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn ordinary_play(composed: bool) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(if composed {
        "../voxy_render/examples/assets/root-moving-turn.glb"
    } else {
        "../voxy_render/examples/assets/root-pivot-turn.glb"
    });
    let mut app = crate::App::new(&path, false).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .is_none()
    {
        app.tick().unwrap();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.edit_key(winit::keyboard::KeyCode::KeyD).unwrap();
    let owner = app.instances[0];
    let wall = app.instances[1];
    app.scene
        .insert_component(
            owner,
            CharacterBody {
                half_extents: [0.4, 0.1, 0.02],
                speed: 0.,
                gravity: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            owner,
            ModelAnimation {
                root_motion_rotation: true,
                root_motion_axes: [composed; 3],
                root_motion_bone: "root".into(),
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            wall,
            BoxCollider {
                half_extents: [2., 2., 0.02],
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            wall,
            ModelAnimation {
                speed: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .set_local(
            wall,
            voxy_scene::Transform {
                translation: app.scene.local(owner).unwrap().translation + Vec3::Z * 0.25,
                ..Default::default()
            },
        )
        .unwrap();
    app.commit_authoring().unwrap();
    let authored = app.authoring_document().unwrap();
    let start = app.scene.local(owner).unwrap();
    app.toggle_play().unwrap();
    let owner = app.instances[0];
    let wall = app.instances[1];
    let model = app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .unwrap()
        .value()
        .animated
        .as_ref()
        .unwrap()
        .clone();
    for _ in 0..12 {
        app.advance_game(1. / 60.).unwrap();
    }
    let (angle, center) = crate::animation_smoke::rotation_contact(composed);
    let pose = app.scene.local(owner).unwrap();
    assert!(
        pose.rotation
            .abs_diff_eq(Quat::from_rotation_y(angle as f32), 1e-6)
    );
    assert!(
        pose.translation
            .abs_diff_eq(start.translation + center, 1e-6)
    );
    let frame = app.play.animations.frame(owner, &model).unwrap();
    assert_eq!(frame.pose, model.skeleton.bind_pose());
    assert_eq!(app.play.animations.serial(), 12);
    assert_eq!(app.authoring.history.as_ref().unwrap().current(), &authored);
    app.scene
        .component_mut::<BoxCollider>(wall)
        .unwrap()
        .unwrap()
        .half_extents[0] = f32::NAN;
    app.play
        .player_input
        .event(voxy_gameplay::JUMP, 1.)
        .unwrap();
    assert!(app.advance_game(1. / 60.).is_err());
    assert_eq!(app.scene.local(owner).unwrap(), pose);
    assert_eq!(app.play.animations.serial(), 12);
    assert!(Arc::ptr_eq(
        &frame,
        &app.play.animations.frame(owner, &model).unwrap()
    ));
    assert!(app.play.player_input.state("jump").unwrap().pressed);
    app.scene
        .component_mut::<BoxCollider>(wall)
        .unwrap()
        .unwrap()
        .half_extents[0] = 2.;
    app.advance_game(1. / 60.).unwrap();
    assert_eq!(app.play.animations.serial(), 13);
    app.toggle_play().unwrap();
    assert_eq!(app.authoring_document().unwrap(), authored);
    assert_eq!(app.play.animations.serial(), 0);
    app.stop_workers().unwrap();
}
