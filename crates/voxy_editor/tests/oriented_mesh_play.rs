//! Editor Play advances an oriented scene against a static triangle mesh:
//! rotated box, composite bar and sphere settle on the mesh floor, publish
//! orientations and keep the oriented mesh layout in checkpoint version 7.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn editor_play_settles_oriented_bodies_on_a_triangle_mesh_and_saves_v7()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("voxy-oriented-mesh-{}-{nonce}", std::process::id()));
    let project = voxy_editor::project::create(&root, "oriented mesh")?;
    // Mesh floor: two world-space triangles covering [-8, 8]^2 at y = 0.
    // Rotated box tilted 0.5 rad about X: quaternion [sin 0.25, 0, 0, cos 0.25].
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"mesh","parent":null,"name":"Mesh","active":true,
           "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.triangle-mesh-3d.v1":{"triangles":[
             [[-8,0,-8],[8,0,-8],[8,0,8]],
             [[-8,0,-8],[8,0,8],[-8,0,8]]
           ]}}},
          {"id":"box","parent":null,"name":"Box","active":true,
           "translation":[0,2,0],"rotation":[0.24740396,0,0,0.96891242],"scale":[1,1,1],
           "components":{"game.rigid-body-3d.v1":{"size":[1,1,1],"mass":1,"restitution":0,"friction":0.6}}},
          {"id":"bar","parent":null,"name":"Bar","active":true,
           "translation":[3,2,0],"rotation":[0.24740396,0,0,0.96891242],"scale":[1,1,1],
           "components":{"game.rigid-composite-3d.v1":{"parts":[
             {"center":[-0.5,0,0],"size":[1,1,1]},
             {"center":[0.5,0,0],"size":[1,1,1]}
           ],"mass":2,"restitution":0,"friction":0.6}}},
          {"id":"ball","parent":null,"name":"Ball","active":true,
           "translation":[-3,2,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.rigid-sphere-3d.v1":{"radius":0.5,"mass":1,"restitution":0,"friction":0.6}}}
        ]}"#,
    )?;
    let authored = glam::Quat::from_rotation_x(0.5);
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
    let box_object = object("box").ok_or("box missing from snapshot")?;
    assert!(
        (box_object.translation[1] - 0.5).abs() < 0.1,
        "box did not settle on the mesh floor: {:?}",
        box_object.translation
    );
    let box_rotation = glam::Quat::from_array(box_object.rotation);
    assert!(
        box_rotation.angle_between(authored).abs() > 0.2,
        "box rotation {:?} did not change from the authored tilt",
        box_object.rotation
    );
    let bar = object("bar").ok_or("composite missing from snapshot")?;
    assert!(
        (bar.translation[1] - 0.5).abs() < 0.1,
        "composite did not settle on the mesh floor: {:?}",
        bar.translation
    );
    let bar_rotation = glam::Quat::from_array(bar.rotation);
    assert!(
        bar_rotation.angle_between(authored).abs() > 0.2,
        "composite rotation {:?} did not change from the authored tilt",
        bar.rotation
    );
    let ball = object("ball").ok_or("sphere missing from snapshot")?;
    assert!(
        (ball.translation[1] - 0.5).abs() < 0.08,
        "sphere did not settle on the mesh floor: {:?}",
        ball.translation
    );

    let bytes = game.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&bytes)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(value["physics_3d"]["version"], 7);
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
