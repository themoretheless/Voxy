use super::*;
use voxy_scene::SceneGraph;

fn fox() -> Arc<ModelAsset> {
    Arc::new(
        ModelAsset::parse_animated(
            include_bytes!("../../../voxy_render/examples/assets/fox/Fox.glb"),
            &[],
            crate::ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap(),
    )
}

fn machine() -> ModelAnimationGraph {
    ModelAnimationGraph::new(
        StateMachineDocument::from_json(
            r#"{
        "entry":0, "states":[{"name":"rest","node":2},{"name":"go","node":0}],
        "transitions":[
            {"from":0,"to":1,"condition":{"type":"trigger","param":"start"},
             "duration":0.3,"curve":"smooth_step", "sync":{"mode":"preserve"}},
            {"from":1,"to":0,"condition":{"type":"float_gt","param":"stop","value":1},
             "duration":0.2,"interruptible":true}
        ]}"#,
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn interrupted_fox_roundtrips_and_restoring_does_not_consume_a_trigger() {
    let model = fox();
    let mut live = machine();
    live.set("start", GraphParameter::Bool(true)).unwrap();
    live.bind(&model).unwrap();
    assert_eq!(live.state_name(), Some("rest"));
    assert_eq!(live.target(), Some((2, 0.)));
    assert!(live.set("start", GraphParameter::Float(1.)).is_err());
    assert!(live.set("stop", GraphParameter::Float(f32::NAN)).is_err());
    assert!(live.set("bad", GraphParameter::Bool(false)).is_err());
    assert!(live.step(&model, f64::INFINITY).is_err());
    live = live.step(&model, 0.).unwrap();
    assert_eq!(live.parameters()["start"], GraphParameter::Bool(true));
    live = live.step(&model, 0.11).unwrap();
    assert_eq!(live.state_name(), Some("go"));
    assert_eq!(live.parameters()["start"], GraphParameter::Bool(false));
    live.set("stop", GraphParameter::Float(1.5)).unwrap();
    live = live.step(&model, 0.04).unwrap();
    live.set("start", GraphParameter::Bool(true)).unwrap();
    let bytes = serde_json::to_vec(&live).unwrap();
    let revision = fox();
    assert!(live.frame_for(&revision).is_none());
    let mut other: ModelAnimationGraph = serde_json::from_slice(&bytes).unwrap();
    assert!(other.frame().is_none());
    other.bind(&revision).unwrap();
    for _ in 0..45 {
        assert_eq!(live.parameters(), other.parameters());
        assert_eq!(live.target(), other.target());
        assert_eq!(live.status(), other.status());
        assert_eq!(
            live.frame().unwrap().skin_matrices,
            other.frame().unwrap().skin_matrices
        );
        assert_eq!(
            serde_json::to_vec(&live).unwrap(),
            serde_json::to_vec(&other).unwrap()
        );
        live = live.step(&model, 1. / 60.).unwrap();
        other = other.step(&revision, 1. / 60.).unwrap();
    }
}

#[test]
fn inactive_owners_hold_and_rejected_batch_does_not_advance_or_consume_input() {
    let model = fox();
    let mut scene = SceneGraph::new(8);
    let a = scene.spawn(None, Default::default()).unwrap();
    let b = scene.spawn(None, Default::default()).unwrap();
    for node in [a, b] {
        scene.insert_component(node, machine()).unwrap();
    }
    let stage =
        |g: &SceneGraph, dt| ModelGraphBatch::prepare(g, dt, |_| Ok(model.clone())).unwrap();
    stage(&scene, 0.).publish(&mut scene).unwrap();
    let staged = stage(&scene, 0.01);
    scene
        .component_mut::<ModelAnimationGraph>(b)
        .unwrap()
        .unwrap()
        .set("start", GraphParameter::Bool(true))
        .unwrap();
    assert!(staged.publish(&mut scene).is_err());
    assert_eq!(
        scene
            .component::<ModelAnimationGraph>(a)
            .unwrap()
            .unwrap()
            .target(),
        Some((2, 0.))
    );
    let mut active = false;
    let failed = ModelGraphBatch::prepare(&scene, 0.01, |_| {
        if std::mem::replace(&mut active, true) {
            Err("no asset".into())
        } else {
            Ok(model.clone())
        }
    });
    assert!(failed.is_err());
    assert_eq!(
        scene
            .component::<ModelAnimationGraph>(b)
            .unwrap()
            .unwrap()
            .parameters()["start"],
        GraphParameter::Bool(true)
    );
    scene.set_active(b, false).unwrap();
    stage(&scene, 0.02).publish(&mut scene).unwrap();
    assert_eq!(
        scene
            .component::<ModelAnimationGraph>(b)
            .unwrap()
            .unwrap()
            .target(),
        Some((2, 0.))
    );
    assert!(
        scene
            .component::<ModelAnimationGraph>(a)
            .unwrap()
            .unwrap()
            .target()
            .unwrap()
            .1
            > 0.
    );
    scene.set_active(b, true).unwrap();
    stage(&scene, 0.02).publish(&mut scene).unwrap();
    assert_eq!(
        scene
            .component::<ModelAnimationGraph>(b)
            .unwrap()
            .unwrap()
            .state_name(),
        Some("go")
    );
}
