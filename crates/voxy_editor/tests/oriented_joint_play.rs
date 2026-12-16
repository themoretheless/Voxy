//! Editor Play on a mesh-free oriented joint scene: a motorised hinge, a
//! rotated capsule weld and a spring-held composite settle together, publish
//! their frames and keep the oriented joint layout in checkpoint version 8.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[allow(clippy::too_many_lines)]
fn editor_play_runs_oriented_joints_and_saves_v8() -> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "voxy-oriented-joints-{}-{nonce}",
        std::process::id()
    ));
    let project = voxy_editor::project::create(&root, "oriented joints")?;
    // floor: static box top at y = 0.
    // hinge_target: plain marker at (0, 4, 0); box hangs on a 1 m arm with a
    //   Z hinge (limits +-0.8 rad, motor 0.8 rad/s, 3 N m).
    // weld_target: plain marker at (3, 2, 0); capsule welded with the authored
    //   Z 0.5 frame and anchors [0,-0.4,0] / [0,0.5,0].
    // spring_target: plain marker at (6, 2, 0); 2-part composite on the floor
    //   with an X 0.4 authored frame and a spring rest length 1.5.
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"floor","parent":null,"name":"Floor","active":true,
           "translation":[0,-0.5,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.static-body-3d.v1":{"size":[20,1,20],"restitution":0,"friction":0.8}}},
          {"id":"hinge_target","parent":null,"name":"Hinge Target","active":true,
           "translation":[0,4,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}},
          {"id":"box","parent":null,"name":"Hinge Box","active":true,
           "translation":[0,3,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{
             "game.rigid-body-3d.v1":{"size":[1,1,1],"mass":1,"restitution":0,"friction":0.6},
             "game.physics-joint.v1":{"target":"hinge_target","target_anchor":[0,0,0],"local_anchor":[0,1,0],
               "kind":{"type":"hinge","axis":[0,0,1],"min_angle_rad":-0.8,"max_angle_rad":0.8,
                 "motor_target_velocity":0.8,"motor_max_torque":3.0}}}},
          {"id":"weld_target","parent":null,"name":"Weld Target","active":true,
           "translation":[3,2,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}},
          {"id":"capsule","parent":null,"name":"Welded Capsule","active":true,
           "translation":[3,0.8,0],"rotation":[0,0,0.24740396,0.96891242],"scale":[1,1,1],
           "components":{
             "game.rigid-capsule-3d.v1":{"radius":0.3,"half_height":0.4,"mass":1,"restitution":0,"friction":0.6},
             "game.physics-joint.v1":{"target":"weld_target","target_anchor":[0,-0.4,0],"local_anchor":[0,0.5,0],
               "kind":{"type":"fixed","relative_rotation":[0,0,0.24740396,0.96891242]}}}},
          {"id":"spring_target","parent":null,"name":"Spring Target","active":true,
           "translation":[6,2,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}},
          {"id":"bar","parent":null,"name":"Spring Bar","active":true,
           "translation":[6,0.8,0],"rotation":[0.19866933,0,0,0.98006658],"scale":[1,1,1],
           "components":{
             "game.rigid-composite-3d.v1":{"parts":[
               {"center":[-0.5,0,0],"size":[1,1,1]},
               {"center":[0.5,0,0],"size":[1,1,1]}
             ],"mass":2,"restitution":0,"friction":0.6},
             "game.physics-joint.v1":{"target":"spring_target","target_anchor":[0,0,0],"local_anchor":[0,0,0],
               "kind":{"type":"distance_spring","rest_length":1.5,"stiffness":120,"damping":8}}}}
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
    // Hinge box: pivot stays at (0, 4, 0) on a 1 m arm and the motor swings it
    // within the authored limits.
    let hinge_box = object("box").ok_or("box missing from snapshot")?;
    let box_center = glam::DVec3::from_array(hinge_box.translation.map(f64::from));
    let arm = (box_center - glam::DVec3::new(0.0, 4.0, 0.0)).length();
    assert!(
        (arm - 1.0).abs() < 0.15,
        "hinge box must stay on its 1 m arm: center={box_center:?} arm={arm}"
    );
    assert!(
        box_center.y > 2.5 && box_center.y < 4.0,
        "hinge box left its pivot range: {box_center:?}"
    );
    let box_rotation = glam::Quat::from_array(hinge_box.rotation);
    let box_angle = box_rotation.angle_between(glam::Quat::IDENTITY);
    assert!(
        box_angle > 0.15 && box_angle <= 0.85,
        "motorised hinge should swing within +-0.8 rad: angle={box_angle} rotation={:?}",
        hinge_box.rotation
    );
    // Welded capsule holds the authored frame and its off-centre anchor.
    let capsule = object("capsule").ok_or("capsule missing from snapshot")?;
    let capsule_center = glam::DVec3::from_array(capsule.translation.map(f64::from));
    let expected_capsule = glam::DVec3::new(3.239713, 1.161180, 0.0);
    assert!(
        (capsule_center - expected_capsule).length() < 0.12,
        "welded capsule drifted: center={capsule_center:?} expected={expected_capsule:?}"
    );
    let capsule_rotation = glam::Quat::from_array(capsule.rotation);
    assert!(
        capsule_rotation
            .angle_between(glam::Quat::from_rotation_z(0.5))
            .abs()
            < 0.05,
        "welded capsule frame changed: {:?}",
        capsule.rotation
    );
    // Spring-held composite settles flat on the floor at the spring rest
    // length from its marker.
    let bar = object("bar").ok_or("composite missing from snapshot")?;
    assert!(
        (bar.translation[1] - 0.5).abs() < 0.15,
        "spring composite did not settle on the floor: {:?}",
        bar.translation
    );
    let bar_rotation = glam::Quat::from_array(bar.rotation);
    assert!(
        bar_rotation.angle_between(glam::Quat::IDENTITY).abs() < 0.15,
        "spring composite did not settle flat: {:?}",
        bar.rotation
    );

    let bytes = game.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 8);
    let bodies = value["physics_3d"]["bodies"]
        .as_array()
        .ok_or("bodies missing from checkpoint")?;
    for owner in ["box", "bar"] {
        let record = bodies
            .iter()
            .find(|record| record["owner"] == owner)
            .ok_or("body record missing from checkpoint")?;
        for part in record["parts"].as_array().ok_or("parts missing")? {
            assert!(part.get("orientation").is_some());
            assert!(part.get("angular_velocity").is_some());
        }
    }
    let capsules = value["physics_3d"]["capsules"]
        .as_array()
        .ok_or("capsules missing from checkpoint")?;
    assert_eq!(capsules.len(), 1);
    assert!(capsules[0]["parts"][0].get("orientation").is_some());
    let roots = value["physics_3d"]["composite_roots"]
        .as_array()
        .ok_or("composite roots missing from checkpoint")?;
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["owner"], "bar");

    // Restoring the v8 checkpoint resumes the joint scene deterministically.
    let mut restored = HeadlessGame::portable_project(&project, Some(&bytes))?;
    restored.advance(1.0 / 60.0)?;
    let restored_snapshot = restored.snapshot()?;
    let restored_box = restored_snapshot
        .objects
        .iter()
        .find(|object| object.id.0 == "box")
        .ok_or("restored box missing")?;
    let delta =
        (glam::DVec3::from_array(restored_box.translation.map(f64::from)) - box_center).length();
    assert!(
        delta < 0.25,
        "restored joint scene diverged in one tick: delta={delta}"
    );
    restored.stop()?;
    game.stop()?;
    cleanup(&root);
    Ok(())
}
