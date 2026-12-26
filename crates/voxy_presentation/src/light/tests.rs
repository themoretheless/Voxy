use super::*;
use voxy_render::ShadowFilter;
use voxy_scene::Transform;

fn node(scene: &mut SceneGraph) -> NodeId {
    scene.spawn(None, Transform::default()).unwrap()
}

fn shadow_camera(enabled: bool) -> DirectionalShadowCamera {
    DirectionalShadowCamera {
        enabled,
        center: [0.0; 3],
        extent: [10.0; 3],
        up: [0.0, 0.0, 1.0],
        resolution: 64,
        bias: 0.001,
        filter: ShadowFilter::Hard,
    }
}

#[test]
fn fog_is_one_uniform_cell_and_scatters_only_an_authored_light() {
    let volume = FogVolume {
        extinction_m_inverse: 0.25,
        single_scattering_albedo: 0.75,
        asymmetry: 0.5,
        samples: 24,
        ..FogVolume::default()
    };
    let bounds = FogBounds {
        origin: [-1.0, -2.0, -3.0],
        extent: [2.0, 4.0, 6.0],
    };
    let mut fog = FogScene {
        volume,
        bounds,
        light: None,
    };
    let grid = fog.grid();
    assert_eq!((grid.origin, grid.spacing), (bounds.origin, bounds.extent));
    assert_eq!(grid.shape, [1; 3]);
    assert_eq!(grid.extinction_m_inverse, [0.25]);
    assert!(fog.scattering().is_none());

    fog.light = Some(DirectionalLight {
        direction: [0.0, 2.0, 1.0],
        color: [1.0, 0.5, 0.25],
        intensity: 2.0,
    });
    let scattering = fog.scattering().unwrap();
    assert_eq!(scattering.direction_to_light, [0.0, 2.0, 1.0]);
    assert_eq!(scattering.irradiance_rgb, [2.0, 1.0, 0.5]);
    assert_eq!((scattering.albedo, scattering.asymmetry), (0.75, 0.5));
    assert_eq!(scattering.samples, 24);
}

#[test]
fn a_shadow_needs_an_active_light_with_an_enabled_camera() {
    let mut scene = SceneGraph::new(2);
    let lamp = node(&mut scene);
    // A camera without a light on the same node casts nothing.
    scene.insert_component(lamp, shadow_camera(true)).unwrap();
    assert_eq!(active_shadow(&scene).unwrap(), None);

    let light = DirectionalLight {
        direction: [0.0, 1.0, 0.0],
        ..DirectionalLight::default()
    };
    scene.insert_component(lamp, light).unwrap();
    assert_eq!(
        active_shadow(&scene).unwrap(),
        Some((shadow_camera(true), light.direction))
    );
    scene.insert_component(lamp, shadow_camera(false)).unwrap();
    assert_eq!(active_shadow(&scene).unwrap(), None);
    scene.insert_component(lamp, shadow_camera(true)).unwrap();
    // Only the light that lights the scene casts, not another one with a camera.
    scene.insert_component(lamp, shadow_camera(false)).unwrap();
    let other = node(&mut scene);
    scene.insert_component(other, light).unwrap();
    scene.insert_component(other, shadow_camera(true)).unwrap();
    assert_eq!(DirectionalLight::active(&scene).unwrap().0, lamp);
    assert_eq!(active_shadow(&scene).unwrap(), None);
    scene.set_active(lamp, false).unwrap();
    assert!(active_shadow(&scene).unwrap().is_some());
    scene.set_active(other, false).unwrap();
    assert_eq!(active_shadow(&scene).unwrap(), None);
}

#[test]
fn only_visible_lit_models_receive_light() {
    let mut scene = SceneGraph::new(3);
    let unlit = SceneMaterial {
        lit: false,
        ..SceneMaterial::default()
    };
    // A material alone is not a model.
    let empty = node(&mut scene);
    scene
        .insert_component(empty, SceneMaterial::default())
        .unwrap();
    let model = node(&mut scene);
    scene.insert_component(model, "crate".to_owned()).unwrap();
    // A model without a material uses the default one, which is lit.
    assert!(has_lit_receiver(&scene));
    scene.insert_component(model, unlit).unwrap();
    assert!(!has_lit_receiver(&scene));
    let other = node(&mut scene);
    scene.insert_component(other, "crate".to_owned()).unwrap();
    assert!(has_lit_receiver(&scene));
    scene.set_active(other, false).unwrap();
    assert!(!has_lit_receiver(&scene));
}

#[test]
fn casting_is_opt_in() {
    let mut scene = SceneGraph::new(1);
    let model = node(&mut scene);
    assert!(!casts_shadow(&scene, model).unwrap());
    scene
        .insert_component(model, OpaqueShadowCaster { enabled: false })
        .unwrap();
    assert!(!casts_shadow(&scene, model).unwrap());
    scene
        .insert_component(model, OpaqueShadowCaster::default())
        .unwrap();
    assert!(casts_shadow(&scene, model).unwrap());
}
