//! Editor Play accepts a rotated multi-part 3D rigid composite, advances it with
//! the oriented composite solver, publishes its settled assembly orientation
//! and keeps composite angular/root state in checkpoint version 6.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn editor_play_orients_a_rotated_composite_and_saves_v6_checkpoint()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "voxy-oriented-composite-{}-{nonce}",
        std::process::id()
    ));
    let project = voxy_editor::project::create(&root, "oriented composite")?;
    // A two-part 2x1x1 bar tilted 0.5 rad about X: quaternion [sin 0.25, 0, 0, cos 0.25].
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"floor","parent":null,"name":"Floor","active":true,
           "translation":[0,-0.5,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.static-body-3d.v1":{"size":[20,1,20],"restitution":0,"friction":0.8}}},
          {"id":"bar","parent":null,"name":"Bar","active":true,
           "translation":[0,2,0],"rotation":[0.24740396,0,0,0.96891242],"scale":[1,1,1],
           "components":{"game.rigid-composite-3d.v1":{"parts":[
             {"center":[-0.5,0,0],"size":[1,1,1]},
             {"center":[0.5,0,0],"size":[1,1,1]}
           ],"mass":2,"restitution":0,"friction":0.6}}}
        ]}"#,
    )?;
    let authored = glam::Quat::from_rotation_x(0.5);
    let mut game = HeadlessGame::portable_project(&project, None)?;
    for _ in 0..300 {
        game.advance(1.0 / 60.0)?;
    }
    let snapshot = game.snapshot()?;
    let bar = snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "bar")
        .cloned()
        .ok_or("composite missing from snapshot")?;
    // The tilted 2x1x1 bar settles flat: assembly centre y = half height 0.5.
    assert!(
        (bar.translation[1] - 0.5).abs() < 0.1,
        "composite did not settle flat: {:?}",
        bar.translation
    );
    let rotation = glam::Quat::from_array(bar.rotation);
    assert!(
        rotation.angle_between(authored).abs() > 0.2,
        "settled rotation {:?} did not change from the authored tilt",
        bar.rotation
    );
    assert!(
        rotation.angle_between(glam::Quat::IDENTITY).abs() < 0.1,
        "settled composite should lie flat: {:?}",
        bar.rotation
    );

    let bytes = game.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 6);
    let bar_record = value["physics_3d"]["bodies"]
        .as_array()
        .ok_or("bodies missing from checkpoint")?
        .iter()
        .find(|record| record["owner"] == "bar")
        .ok_or("composite record missing from checkpoint")?;
    let parts = bar_record["parts"]
        .as_array()
        .ok_or("composite parts missing")?;
    assert_eq!(parts.len(), 2);
    for part in parts {
        assert!(part.get("orientation").is_some());
        assert!(part.get("angular_velocity").is_some());
    }
    let roots = value["physics_3d"]["composite_roots"]
        .as_array()
        .ok_or("composite roots missing from checkpoint")?;
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["owner"], "bar");

    let mut restored = HeadlessGame::portable_project(&project, Some(&bytes))?;
    restored.advance(1.0 / 60.0)?;
    restored.stop()?;
    game.stop()?;
    cleanup(&root);
    Ok(())
}
