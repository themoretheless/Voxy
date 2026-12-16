//! Editor Play on a composite with capsule and locally rotated parts: the
//! capsule+rotated-box assembly and a historical box-only composite settle on a
//! static floor, publish their root poses and keep checkpoint version 10.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[allow(clippy::too_many_lines)]
fn editor_play_settles_capsule_and_rotated_composite_parts_and_saves_v10()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "voxy-oriented-composite-capsule-{}-{nonce}",
        std::process::id()
    ));
    let project = voxy_editor::project::create(&root, "oriented capsule composite")?;
    // floor: static box top at y = 0.
    // bar: composite with a rotated box part (Z 0.4) and a capsule part
    //   (radius 0.3, half_height 0.6, local Z 0.3) dropped from y = 2.
    // legacy: box-only composite (Z 0.2 root) alongside it.
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"floor","parent":null,"name":"Floor","active":true,
           "translation":[0,-0.5,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.static-body-3d.v1":{"size":[30,1,30],"restitution":0,"friction":0.8}}},
          {"id":"bar","parent":null,"name":"Capsule Bar","active":true,
           "translation":[0,2,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.rigid-composite-3d.v1":{"parts":[
             {"center":[-0.6,0,0],"size":[0.8,1.2,0.8],"local_rotation":[0,0,0.19866933,0.98006658]},
             {"center":[0.6,0.2,0],"shape":"capsule","radius":0.3,"half_height":0.6,
              "local_rotation":[0,0,0.14943813,0.98877108]}
           ],"mass":2,"restitution":0,"friction":0.7}}},
          {"id":"legacy","parent":null,"name":"Legacy Bar","active":true,
           "translation":[5,2,0],"rotation":[0,0,0.09983342,0.99500417],"scale":[1,1,1],
           "components":{"game.rigid-composite-3d.v1":{"parts":[
             {"center":[-0.5,0,0],"size":[1,1,1]},
             {"center":[0.5,0,0],"size":[1,1,1]}
           ],"mass":2,"restitution":0,"friction":0.7}}}
        ]}"#,
    )?;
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
    let bar = object("bar").ok_or("bar missing from snapshot")?;
    assert!(
        (bar.translation[1] - 0.6).abs() < 0.35,
        "capsule/rotated-box composite did not settle on the floor: {:?}",
        bar.translation
    );
    for axis in 0..3 {
        assert!(bar.translation[axis].is_finite());
        assert!(bar.rotation[axis].is_finite());
    }
    let legacy = object("legacy").ok_or("legacy composite missing from snapshot")?;
    assert!(
        (legacy.translation[1] - 0.5).abs() < 0.12,
        "legacy box composite did not settle on the floor: {:?}",
        legacy.translation
    );
    let bar_center = glam::DVec3::from_array(bar.translation.map(f64::from));
    let legacy_center = glam::DVec3::from_array(legacy.translation.map(f64::from));

    let bytes = game.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 10);
    let bodies = value["physics_3d"]["bodies"]
        .as_array()
        .ok_or("bodies missing from checkpoint")?;
    let bar_record = bodies
        .iter()
        .find(|record| record["owner"] == "bar")
        .ok_or("bar record missing from checkpoint")?;
    let bar_parts = bar_record["parts"].as_array().ok_or("bar parts missing")?;
    assert_eq!(bar_parts.len(), 2);
    for part in bar_parts {
        assert!(part.get("orientation").is_some());
        assert!(part.get("angular_velocity").is_some());
    }
    let legacy_record = bodies
        .iter()
        .find(|record| record["owner"] == "legacy")
        .ok_or("legacy record missing from checkpoint")?;
    assert_eq!(legacy_record["parts"].as_array().ok_or("parts")?.len(), 2);
    let roots = value["physics_3d"]["composite_roots"]
        .as_array()
        .ok_or("composite roots missing from checkpoint")?;
    assert_eq!(roots.len(), 2);
    let bar_root = roots
        .iter()
        .find(|root| root["owner"] == "bar")
        .ok_or("bar root missing")?;
    assert!(bar_root.get("orientation").is_some());
    let legacy_root = roots
        .iter()
        .find(|root| root["owner"] == "legacy")
        .ok_or("legacy root missing")?;
    assert!(legacy_root.get("orientation").is_none());

    // Restoring the v10 checkpoint resumes both composite layouts
    // deterministically; the capsule/rotated assembly keeps its root pose.
    let mut restored = HeadlessGame::portable_project(&project, Some(&bytes))?;
    restored.advance(1.0 / 60.0)?;
    let restored_snapshot = restored.snapshot()?;
    let restored_bar = restored_snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "bar")
        .ok_or("restored bar missing")?;
    let bar_delta =
        (glam::DVec3::from_array(restored_bar.translation.map(f64::from)) - bar_center).length();
    assert!(
        bar_delta < 0.2,
        "restored capsule composite diverged in one tick: delta={bar_delta}"
    );
    let restored_legacy = restored_snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "legacy")
        .ok_or("restored legacy missing")?;
    let legacy_delta = (glam::DVec3::from_array(restored_legacy.translation.map(f64::from))
        - legacy_center)
        .length();
    assert!(
        legacy_delta < 0.2,
        "restored legacy composite diverged in one tick: delta={legacy_delta}"
    );
    restored.stop()?;
    game.stop()?;
    cleanup(&root);
    Ok(())
}

#[test]
fn editor_play_settles_non_uniform_capsule_and_rotated_composite_parts()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "voxy-oriented-composite-nonuniform-{}-{nonce}",
        std::process::id()
    ));
    let project = voxy_editor::project::create(&root, "oriented non-uniform composite")?;
    // Root scale [2, 1.5, 2]: the rotated box part scales per axis in its local
    // frame before its Z quarter turn; the capsule part stretches its local +Y
    // half-height by 1.5 and scales its radius by the equal x/z factor 2.
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"floor","parent":null,"name":"Floor","active":true,
           "translation":[0,-0.5,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.static-body-3d.v1":{"size":[30,1,30],"restitution":0,"friction":0.8}}},
          {"id":"bar","parent":null,"name":"Scaled Capsule Bar","active":true,
           "translation":[0,2.5,0],"rotation":[0,0,0.09983342,0.99500417],"scale":[2,1.5,2],
           "components":{"game.rigid-composite-3d.v1":{"parts":[
             {"center":[-0.5,0,0],"size":[1,2,0.6],"local_rotation":[0,0,0.70710678,0.70710678]},
             {"center":[0.6,0,0],"shape":"capsule","radius":0.2,"half_height":0.4,
              "local_rotation":[0,0.14943813,0,0.98877108]}
           ],"mass":2,"restitution":0,"friction":0.7}}}
        ]}"#,
    )?;
    let mut game = HeadlessGame::portable_project(&project, None)?;
    for _ in 0..300 {
        game.advance(1.0 / 60.0)?;
    }
    let snapshot = game.snapshot()?;
    let bar = snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "bar")
        .ok_or("bar missing from snapshot")?;
    assert!(
        bar.translation[1] > 0.3 && bar.translation[1] < 2.0,
        "non-uniform capsule/rotated-box composite did not settle on the floor: {:?}",
        bar.translation
    );
    for axis in 0..3 {
        assert!(bar.translation[axis].is_finite());
        assert!(bar.rotation[axis].is_finite());
    }
    let bytes = game.portable_checkpoint()?;
    let slot = voxy_player::desktop::save::Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 10);
    let bar_record = value["physics_3d"]["bodies"]
        .as_array()
        .ok_or("bodies missing")?
        .iter()
        .find(|record| record["owner"] == "bar")
        .ok_or("bar record missing")?;
    assert_eq!(bar_record["parts"].as_array().ok_or("parts")?.len(), 2);
    assert!(
        value["physics_3d"]["composite_roots"][0]
            .get("orientation")
            .is_some()
    );
    // Restoring resumes the scaled composite near its settled pose.
    let bar_center = glam::DVec3::from_array(bar.translation.map(f64::from));
    let mut restored = HeadlessGame::portable_project(&project, Some(&bytes))?;
    restored.advance(1.0 / 60.0)?;
    let restored_snapshot = restored.snapshot()?;
    let restored_bar = restored_snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "bar")
        .ok_or("restored bar missing")?;
    let delta =
        (glam::DVec3::from_array(restored_bar.translation.map(f64::from)) - bar_center).length();
    assert!(
        delta < 0.25,
        "restored scaled composite diverged: delta={delta}"
    );
    restored.stop()?;
    game.stop()?;
    cleanup(&root);
    Ok(())
}
