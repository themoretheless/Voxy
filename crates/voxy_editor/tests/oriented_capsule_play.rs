//! Editor Play accepts rotated 3D capsules, advances them with the oriented
//! capsule solver, publishes their settled orientation and keeps capsule
//! angular state in checkpoint version 5.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn editor_play_orients_a_rotated_capsule_and_saves_v5_checkpoint()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "voxy-oriented-capsule-{}-{nonce}",
        std::process::id()
    ));
    let project = voxy_editor::project::create(&root, "oriented capsule")?;
    // Capsule tilted by 0.9 rad about X: quaternion [sin 0.45, 0, 0, cos 0.45].
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"floor","parent":null,"name":"Floor","active":true,
           "translation":[0,-0.5,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.static-body-3d.v1":{"size":[20,1,20],"restitution":0,"friction":0.8}}},
          {"id":"tilted","parent":null,"name":"Tilted","active":true,
           "translation":[0,2,0],"rotation":[0.4349655,0,0,0.9004471],"scale":[1,1,1],
           "components":{"game.rigid-capsule-3d.v1":{"radius":0.3,"half_height":0.5,"mass":1,"restitution":0,"friction":0.6}}},
          {"id":"upright","parent":null,"name":"Upright","active":true,
           "translation":[2.5,2,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.rigid-capsule-3d.v1":{"radius":0.3,"half_height":0.5,"mass":1,"restitution":0,"friction":0.6}}}
        ]}"#,
    )?;
    let authored = glam::Quat::from_rotation_x(0.9);
    let mut game = HeadlessGame::portable_project(&project, None)?;
    for _ in 0..300 {
        game.advance(1.0 / 60.0)?;
    }
    let snapshot = game.snapshot()?;
    let object = |id: &str| {
        snapshot
            .objects
            .iter()
            .find(|object| object.id.0 == id)
            .cloned()
    };
    let tilted = object("tilted").ok_or("tilted capsule missing from snapshot")?;
    // A capsule tilted about X settles lying on its side: centre y = radius 0.3.
    assert!(
        (tilted.translation[1] - 0.3).abs() < 0.1,
        "tilted capsule did not settle on its side: {:?}",
        tilted.translation
    );
    let rotation = glam::Quat::from_array(tilted.rotation);
    assert!(
        rotation.angle_between(authored).abs() > 0.3,
        "settled rotation {:?} did not change from the authored tilt",
        tilted.rotation
    );
    let axis = rotation * glam::Vec3::Y;
    assert!(
        axis.y.abs() < 0.25,
        "settled capsule axis should be horizontal: {axis:?}"
    );
    let upright = object("upright").ok_or("upright capsule missing from snapshot")?;
    assert!(
        (upright.translation[1] - 0.8).abs() < 0.08,
        "upright capsule did not settle: {:?}",
        upright.translation
    );
    assert!(
        glam::Quat::from_array(upright.rotation)
            .angle_between(glam::Quat::IDENTITY)
            .abs()
            < 0.05,
        "upright capsule should stay vertical: {:?}",
        upright.rotation
    );

    let bytes = game.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 5);
    let capsules = value["physics_3d"]["capsules"]
        .as_array()
        .ok_or("capsules missing from checkpoint")?;
    let tilted_record = capsules
        .iter()
        .find(|record| record["owner"] == "tilted")
        .ok_or("tilted capsule missing from checkpoint")?;
    let part = &tilted_record["parts"][0];
    assert!(part.get("orientation").is_some());
    assert!(part.get("angular_velocity").is_some());

    let mut restored = HeadlessGame::portable_project(&project, Some(&bytes))?;
    restored.advance(1.0 / 60.0)?;
    restored.stop()?;
    game.stop()?;
    cleanup(&root);
    Ok(())
}
