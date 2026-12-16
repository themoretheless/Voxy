//! A well-formed envelope may still describe an impossible split between the
//! scene transform and the solver. Test the same portable reader as Play.
use std::path::Path;
use voxy_editor::{EditorCamera, HeadlessGame};
use voxy_player::desktop::save::Slot;

#[test]
fn checked_envelope_cannot_move_any_body_away_from_its_scene_pose()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/engine-status-2026-12-12/dynamics/assembly.vpak");
    let mut original = HeadlessGame::portable_package(&fixture, None)?;
    for _ in 0..17 {
        original.advance(1. / 60.)?;
    }
    let snapshot = original.portable_checkpoint()?;
    original.stop()?;
    let reloaded = HeadlessGame::portable_package(&fixture, Some(&snapshot))?;
    assert_eq!(reloaded.portable_checkpoint()?, snapshot);
    reloaded.stop()?;
    let mut admitted = Vec::new();
    for (dimension, family, name) in [
        ("physics_2d", "bodies", "plate"),
        ("physics_3d", "bodies", "drop"),
        ("physics_3d", "bodies", "fork"),
        ("physics_3d", "spheres", "bob"),
        ("physics_3d", "capsules", "link"),
    ] {
        let slot = Slot::<EditorCamera>::decode(&snapshot)?;
        let mut data = serde_json::to_value(&slot)?;
        let body = data[dimension][family]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|b| b["owner"] == name)
            .unwrap();
        // Move both members of the compound so the shape itself stays valid.
        for part in body["parts"].as_array_mut().unwrap() {
            let x = f64::from_bits(part["center"][0].as_u64().unwrap());
            part["center"][0] = (x + 17.).to_bits().into();
        }
        let bytes = serde_json::from_value::<Slot<EditorCamera>>(data)?.encode()?;
        let _valid_envelope = Slot::<EditorCamera>::decode(&bytes)?;
        match HeadlessGame::portable_package(&fixture, Some(&bytes)) {
            Ok(game) => {
                admitted.push(name);
                game.stop()?;
            }
            Err(error) => assert!(
                error.to_string().contains("body position"),
                "{name}: {error}"
            ),
        }
    }
    assert!(
        admitted.is_empty(),
        "accepted inconsistent owners {admitted:?}"
    );
    Ok(())
}

#[test]
fn portable_slot_roundtrip_preserves_decal_timers_expiry_and_legacy_absence()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "voxy-portable-decal-{}-{nonce}",
        std::process::id()
    ));
    let project = voxy_editor::project::create(&root, "portable decal")?;
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"decal","parent":null,"name":"Decal","active":true,
           "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true}}}
        ]}"#,
    )?;
    let mut original = HeadlessGame::portable_project(&project, None)?;
    for _ in 0..30 {
        original.advance(1.0 / 60.0)?;
    }
    let snapshot = original.portable_checkpoint()?;
    original.stop()?;
    let slot = Slot::<EditorCamera>::decode(&snapshot)?;
    let value = serde_json::to_value(&slot)?;
    let entries = value["decals"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    let remaining = f32::from_bits(entries[0]["remaining_bits"].as_u64().unwrap() as u32);
    assert!(
        remaining > 1.0 && remaining < 1.9,
        "mid-fade timer was not captured: {remaining}"
    );
    let mut reloaded = HeadlessGame::portable_project(&project, Some(&snapshot))?;
    assert_eq!(reloaded.portable_checkpoint()?, snapshot);
    for _ in 0..120 {
        reloaded.advance(1.0 / 60.0)?;
    }
    let expired_snapshot = reloaded.portable_checkpoint()?;
    reloaded.stop()?;
    let expired = serde_json::to_value(Slot::<EditorCamera>::decode(&expired_snapshot)?)?;
    assert!(expired["decals"]["entries"].as_array().unwrap().is_empty());
    assert_eq!(expired["decals"]["suppressed"].as_array().unwrap().len(), 1);
    let mut legacy = serde_json::to_value(Slot::<EditorCamera>::decode(&snapshot)?)?;
    legacy.as_object_mut().unwrap().remove("decals");
    let legacy_bytes = serde_json::from_value::<Slot<EditorCamera>>(legacy)?.encode()?;
    let legacy_game = HeadlessGame::portable_project(&project, Some(&legacy_bytes))?;
    let legacy = legacy_game.portable_checkpoint()?;
    let legacy = serde_json::to_value(Slot::<EditorCamera>::decode(&legacy)?)?;
    let entries = legacy["decals"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        f32::from_bits(entries[0]["remaining_bits"].as_u64().unwrap() as u32),
        2.0
    );
    legacy_game.stop()?;
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn portable_editor_archive_roundtrip_preserves_runtime_trigger_decals()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("voxy-editor-decal-{}-{nonce}", std::process::id()));
    let project = voxy_editor::project::create(&root, "editor decal")?;
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"trigger","parent":null,"name":"Trigger","active":true,
           "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{
             "game.box-trigger.v1":{"half_extents":[1,1,1]},
             "game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true,"texture":"decal-trigger"},"despawn_on_exit":true}
           }},
          {"id":"collider","parent":null,"name":"Collider","active":true,
           "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{"game.box.v1":{"half_extents":[1,1,1]}}}
        ]}"#,
    )?;
    let mut original = HeadlessGame::portable_project(&project, None)?;
    original.advance(1.0 / 60.0)?;
    let snapshot = original.portable_checkpoint()?;
    let slot = Slot::<EditorCamera>::decode(&snapshot)?;
    let value = serde_json::to_value(&slot)?;
    assert_eq!(
        value["decals"]["entries"].as_array().unwrap().len(),
        1,
        "trigger enter did not spawn a runtime decal"
    );
    assert_eq!(
        value["decals"]["triggered"][0]["trigger"],
        serde_json::json!("trigger")
    );
    assert!(
        value.to_string().contains("decal-trigger"),
        "portable slot did not retain runtime decal texture key"
    );
    let archive = original.portable_editor_archive(std::time::Duration::from_secs(10))?;
    original.stop()?;
    let archive_path = root.join("decal.voxyedr");
    std::fs::write(&archive_path, archive)?;
    let slot_bytes = HeadlessGame::game_from_editor_archive(&archive_path)?;
    let mut reloaded = HeadlessGame::portable_project(&project, Some(&slot_bytes))?;
    for _ in 0..30 {
        reloaded.advance(1.0 / 60.0)?;
    }
    let after = reloaded.portable_checkpoint()?;
    let after = serde_json::to_value(Slot::<EditorCamera>::decode(&after)?)?;
    let entries = after["decals"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    let remaining = f32::from_bits(entries[0]["remaining_bits"].as_u64().unwrap() as u32);
    assert!(
        remaining > 1.0 && remaining < 1.9,
        "editor archive did not preserve the runtime decal timer: {remaining}"
    );
    for _ in 0..150 {
        reloaded.advance(1.0 / 60.0)?;
    }
    let expired_snapshot = reloaded.portable_checkpoint()?;
    reloaded.stop()?;
    let expired = serde_json::to_value(Slot::<EditorCamera>::decode(&expired_snapshot)?)?;
    assert!(expired["decals"]["entries"].as_array().unwrap().is_empty());
    assert_eq!(
        expired["decals"]["suppressed"],
        serde_json::json!(["runtime-decal-000000"])
    );
    assert_eq!(expired["decals"]["triggered"][0]["trigger"], "trigger");
    let restored_expired = HeadlessGame::portable_project(&project, Some(&expired_snapshot))?;
    let restored_expired_slot = restored_expired.portable_checkpoint()?;
    restored_expired.stop()?;
    let restored_expired_value =
        serde_json::to_value(Slot::<EditorCamera>::decode(&restored_expired_slot)?)?;
    assert!(
        restored_expired_value["decals"]["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        restored_expired_value["decals"]["suppressed"],
        expired["decals"]["suppressed"]
    );
    assert_eq!(
        restored_expired_value["decals"]["triggered"],
        expired["decals"]["triggered"]
    );
    assert!(
        restored_expired_value.to_string().contains("decal-trigger"),
        "restored portable slot lost decal texture key"
    );
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn portable_slot_after_trigger_exit_despawn_does_not_resurrect_runtime_decal()
-> Result<(), Box<dyn std::error::Error>> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("voxy-portable-exit-{}-{nonce}", std::process::id()));
    let project = voxy_editor::project::create(&root, "portable exit despawn")?;
    std::fs::write(
        root.join("main.scene.json"),
        r#"{"version":1,"objects":[
          {"id":"trigger","parent":null,"name":"Trigger","active":true,
           "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{
             "game.box-trigger.v1":{"half_extents":[1,1,1]},
             "game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true,"texture":"decal-trigger"},"despawn_on_exit":true},
             "game.switch.v1":{"actor":"exit-actor","enable":[],"disable":["exit-actor"]}
           }},
          {"id":"collider","parent":null,"name":"Collider","active":true,
           "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],
           "components":{
             "game.box.v1":{"half_extents":[0.25,0.25,0.25]},
             "game.group.v1":"exit-actor"
           }}
        ]}"#,
    )?;
    let mut original = HeadlessGame::portable_project(&project, None)?;
    // Tick 1: trigger enter disables the actor group and spawns the decal.
    original.advance(1.0 / 60.0)?;
    let entered = original.portable_checkpoint()?;
    let entered_slot = serde_json::to_value(Slot::<EditorCamera>::decode(&entered)?)?;
    assert_eq!(
        entered_slot["decals"]["entries"].as_array().unwrap().len(),
        1,
        "trigger enter did not spawn a runtime decal"
    );
    assert_eq!(
        entered_slot["decals"]["triggered"][0]["trigger"],
        serde_json::json!("trigger")
    );
    // Tick 2: the disabled collider exits the trigger; despawn_on_exit removes
    // the runtime node and its trigger binding.
    original.advance(1.0 / 60.0)?;
    let exited = original.portable_checkpoint()?;
    original.stop()?;
    let exited_slot = serde_json::to_value(Slot::<EditorCamera>::decode(&exited)?)?;
    assert!(
        exited_slot["decals"]["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        exited_slot["decals"]["triggered"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        exited_slot["decals"]["suppressed"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        !exited_slot.to_string().contains("runtime-decal-000000"),
        "despawned runtime decal remained in the saved scene"
    );
    // Restoring the post-exit slot must not resurrect the decal or its binding.
    let mut restored = HeadlessGame::portable_project(&project, Some(&exited))?;
    for _ in 0..30 {
        restored.advance(1.0 / 60.0)?;
    }
    let after = restored.portable_checkpoint()?;
    restored.stop()?;
    let after_slot = serde_json::to_value(Slot::<EditorCamera>::decode(&after)?)?;
    assert!(
        after_slot["decals"]["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        after_slot["decals"]["triggered"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        after_slot["decals"]["suppressed"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        !after_slot.to_string().contains("runtime-decal-000000"),
        "despawned runtime decal resurrected after restore and ticks"
    );
    std::fs::remove_dir_all(&root)?;
    Ok(())
}
