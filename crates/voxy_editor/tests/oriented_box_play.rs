//! Editor Play accepts a rotated 3D box, advances it with the oriented solver,
//! publishes its settled orientation and keeps box angular state in checkpoint
//! version 4.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn editor_play_orients_a_rotated_3d_box_and_saves_v4_checkpoint()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("voxy-oriented-box-{}-{nonce}", std::process::id()));
    let project = voxy_editor::project::create(&root, "oriented box")?;
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"floor","parent":null,"name":"Floor","active":true,
           "translation":[0,-0.5,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.static-body-3d.v1":{"size":[20,1,20],"restitution":0,"friction":0.8}}},
          {"id":"box","parent":null,"name":"Box","active":true,
           "translation":[0,2,0],"rotation":[0,0,0.3428978,0.9393727],"scale":[1,1,1],
           "components":{"game.rigid-body-3d.v1":{"size":[1,1,1],"mass":1,"restitution":0,"friction":0.6}}}
        ]}"#,
    )?;
    let authored = glam::Quat::from_rotation_z(0.7);
    let mut game = HeadlessGame::portable_project(&project, None)?;
    for _ in 0..180 {
        game.advance(1.0 / 60.0)?;
    }
    let snapshot = game.snapshot()?;
    let body = snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "box")
        .ok_or("box missing from snapshot")?;
    assert!(
        (body.translation[1] - 0.5).abs() < 0.08,
        "box did not settle on the floor: {:?}",
        body.translation
    );
    assert!(
        glam::Quat::from_array(body.rotation)
            .angle_between(authored)
            .abs()
            > 0.2,
        "settled rotation {:?} did not change from the authored tilt",
        body.rotation
    );
    let bytes = game.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 4);
    let box_part = &value["physics_3d"]["bodies"][0]["parts"][0];
    assert!(box_part.get("orientation").is_some());
    assert!(box_part.get("angular_velocity").is_some());
    let mut restored = HeadlessGame::portable_project(&project, Some(&bytes))?;
    restored.advance(1.0 / 60.0)?;
    restored.stop()?;
    game.stop()?;
    cleanup(&root);
    Ok(())
}
