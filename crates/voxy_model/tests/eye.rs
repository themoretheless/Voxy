use glam::{Quat, Vec3};
use voxy_model::eye::{
    EyeAnimator, EyeConfig, EyeControl, EyePart, EyePose, IrisColor, IrisParams, MeshQuality,
    Rgba8Image, TextureKind, generate, minimum_jerk_saccade_progress, pupil_diameter_mm,
    saccade_peak_angular_velocity_deg_s,
};

fn test_config() -> EyeConfig {
    EyeConfig {
        seed: 42,
        texture_size: 64,
        quality: MeshQuality {
            angular_segments: 32,
            sclera_rings: 12,
            iris_rings: 6,
            cornea_rings: 8,
        },
        ..EyeConfig::default()
    }
}

#[test]
fn generation_is_deterministic_and_seed_changes_only_the_pattern() {
    let config = test_config();
    let first = generate(&config).unwrap();
    let second = generate(&config).unwrap();
    assert_eq!(first.meshes, second.meshes);
    assert_eq!(first.textures, second.textures);
    let mut other = config;
    other.seed += 1;
    let other = generate(&other).unwrap();
    assert_eq!(first.meshes, other.meshes);
    assert_ne!(first.textures.iris_color, other.textures.iris_color);
    assert_ne!(first.textures.sclera_color, other.textures.sclera_color);
}

#[test]
fn all_meshes_have_finite_attributes_and_outward_winding() {
    let eye = generate(&test_config()).unwrap();
    assert_eq!(eye.meshes.len(), 4);
    assert_eq!(eye.triangle_count(), 1_632);
    for mesh in &eye.meshes {
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        for vertex in &mesh.vertices {
            assert!(vertex.position.into_iter().all(f32::is_finite));
            assert!(vertex.uv.into_iter().all(f32::is_finite));
            assert!(
                vertex
                    .uv
                    .into_iter()
                    .all(|value| (0.0..=1.0).contains(&value))
            );
            assert!((Vec3::from_array(vertex.normal).length() - 1.0).abs() < 1e-5);
            assert!(
                (Vec3::from_array(vertex.tangent[..3].try_into().unwrap()).length() - 1.0).abs()
                    < 1e-5
            );
        }
        for triangle in mesh.indices.chunks_exact(3) {
            let [a, b, c] = <[u32; 3]>::try_from(triangle).unwrap();
            let pa = Vec3::from_array(mesh.vertices[a as usize].position);
            let pb = Vec3::from_array(mesh.vertices[b as usize].position);
            let pc = Vec3::from_array(mesh.vertices[c as usize].position);
            let cross = (pb - pa).cross(pc - pa);
            assert!(
                cross.length() > 1e-12,
                "degenerate {} triangle",
                mesh.part.as_str()
            );
            let normal = Vec3::from_array(mesh.vertices[a as usize].normal);
            assert!(
                cross.dot(normal) > 0.0,
                "inverted {} triangle",
                mesh.part.as_str()
            );
        }
    }
}

#[test]
fn anatomy_has_a_recessed_iris_and_matching_corneal_limbus() {
    let config = test_config();
    let eye = generate(&config).unwrap();
    let sclera = eye.mesh(EyePart::Sclera);
    let iris = eye.mesh(EyePart::Iris);
    let cornea = eye.mesh(EyePart::Cornea);
    let pupil = eye.mesh(EyePart::Pupil);
    let backing_radius = pupil
        .vertices
        .iter()
        .map(|vertex| vertex.position[0].hypot(vertex.position[1]))
        .fold(0.0_f32, f32::max);
    assert!((backing_radius - config.anatomy.iris_radius_mm * 0.001).abs() < 1e-6);
    assert_eq!(sclera.part, EyePart::Sclera);
    assert_eq!(cornea.material.ior, 1.376);
    assert_eq!(cornea.material.transmission, 1.0);
    assert!(config.anatomy.iris_z_m() < config.anatomy.limbus_z_m());
    assert!(config.anatomy.cornea_apex_z_m() > config.anatomy.limbus_z_m());
    let limbus = sclera.vertices[0];
    let corneal_edge = &cornea.vertices[cornea.vertices.len() - 1];
    assert!((limbus.position[2] - corneal_edge.position[2]).abs() < 1e-6);
    assert!(
        iris.vertices
            .iter()
            .all(|vertex| vertex.position[2] == config.anatomy.iris_z_m())
    );
    assert!(
        eye.mesh(EyePart::Pupil).material.base_color_factor[..3]
            .iter()
            .all(|channel| *channel < 0.001)
    );
}

#[test]
fn textures_have_expected_layout_variation_and_data_ranges() {
    let eye = generate(&test_config()).unwrap();
    let size = 64;
    for kind in [
        TextureKind::IrisColor,
        TextureKind::IrisNormal,
        TextureKind::IrisOrm,
    ] {
        let image = eye.textures.get(kind);
        assert_eq!((image.width(), image.height()), (size, size));
    }
    for kind in [
        TextureKind::ScleraColor,
        TextureKind::ScleraNormal,
        TextureKind::ScleraOrm,
    ] {
        let image = eye.textures.get(kind);
        assert_eq!((image.width(), image.height()), (size, size / 2));
    }
    assert_eq!(eye.textures.iris_color.pixel(0, 0).unwrap()[3], 0);
    assert_eq!(eye.textures.iris_color.pixel(32, 32).unwrap()[3], 255);
    assert_eq!(eye.textures.iris_color.pixel(44, 32).unwrap()[3], 255);
    let iris_colors: std::collections::BTreeSet<_> = eye
        .textures
        .iris_color
        .as_raw()
        .chunks_exact(4)
        .filter(|pixel| pixel[3] != 0)
        .map(|pixel| &pixel[..3])
        .collect();
    assert!(iris_colors.len() > 100);
    assert!(
        eye.textures
            .sclera_color
            .as_raw()
            .chunks_exact(4)
            .all(|pixel| pixel[3] == 255)
    );
    assert!(
        eye.textures
            .iris_normal
            .as_raw()
            .chunks_exact(4)
            .all(|pixel| pixel[2] >= 128)
    );
}

#[test]
fn generated_assets_pass_voxy_scene_validation() {
    let eye = generate(&test_config()).unwrap();
    let meshes = eye.to_scene_meshes().unwrap();
    assert_eq!(meshes.len(), 4);
    for (generated, scene) in eye.meshes.iter().zip(&meshes) {
        assert_eq!(scene.part, generated.part);
        assert_eq!(scene.geometry.vertices().len(), generated.vertices.len());
        assert_eq!(scene.geometry.indices(), generated.indices);
        assert_eq!(
            scene.geometry.authored_normals().unwrap().len(),
            generated.vertices.len()
        );
    }
    eye.textures
        .iris_color
        .to_image_asset(voxy_render::ImageLimits::default())
        .unwrap();
}

#[test]
fn configuration_rejects_invalid_anatomy_quality_and_pbr_values() {
    let mut config = test_config();
    config.anatomy.pupil_radius_mm = config.anatomy.iris_radius_mm;
    assert!(generate(&config).is_err());
    let mut config = test_config();
    config.anatomy.cornea_radius_mm = config.anatomy.iris_radius_mm;
    assert!(generate(&config).is_err());
    let mut config = test_config();
    config.texture_size = 63;
    assert!(generate(&config).is_err());
    let mut config = test_config();
    config.quality.angular_segments = 8;
    assert!(generate(&config).is_err());
    let mut config = test_config();
    config.iris.roughness = f32::NAN;
    assert!(generate(&config).is_err());
    let mut config = test_config();
    config.iris.photographic_detail = 1.01;
    assert!(generate(&config).is_err());
}

#[test]
fn photographic_detail_is_optional_recolored_and_anatomy_aware() {
    let mut procedural = test_config();
    procedural.iris.photographic_detail = 0.0;
    let procedural = generate(&procedural).unwrap();
    let photographic = generate(&test_config()).unwrap();
    assert_ne!(
        procedural.textures.iris_color,
        photographic.textures.iris_color
    );

    let green = photographic.textures.iris_color;
    let mut blue_config = test_config();
    blue_config.iris = IrisParams::preset(IrisColor::Blue);
    let blue = generate(&blue_config).unwrap();
    assert_ne!(green, blue.textures.iris_color);

    let mut pupil_config = test_config();
    pupil_config.anatomy.pupil_radius_mm *= 1.25;
    let pupil = generate(&pupil_config).unwrap();
    assert_ne!(green, pupil.textures.iris_color);
}

#[test]
fn presets_and_owned_images_have_checked_interfaces() {
    for preset in [
        IrisColor::Brown,
        IrisColor::Amber,
        IrisColor::Hazel,
        IrisColor::Green,
        IrisColor::Blue,
        IrisColor::Gray,
    ] {
        let params = IrisParams::preset(preset);
        assert_ne!(params.base_color, [0.0; 3]);
        assert_ne!(params.base_color, params.limbal_color);
    }
    assert!(Rgba8Image::from_raw(2, 2, vec![0; 16]).is_some());
    assert!(Rgba8Image::from_raw(2, 2, vec![0; 15]).is_none());
}

#[test]
fn gaze_helpers_cover_dark_light_and_invalid_inputs() {
    let dark = pupil_diameter_mm(0.01);
    let bright = pupil_diameter_mm(1_000.0);
    assert!(dark > bright && bright >= 1.8 && dark <= 8.0);
    assert_eq!(pupil_diameter_mm(f32::NAN), 7.75);
    assert!(saccade_peak_angular_velocity_deg_s(15.0) > 300.0);
    assert_eq!(saccade_peak_angular_velocity_deg_s(-1.0), 0.0);
    assert!((minimum_jerk_saccade_progress(0.5) - 0.5).abs() < 1e-6);
    assert_eq!(minimum_jerk_saccade_progress(-1.0), 0.0);
    assert_eq!(minimum_jerk_saccade_progress(2.0), 1.0);
}

#[test]
fn absolute_pose_animates_geometry_without_rebuilding_materials_or_textures() {
    let config = test_config();
    let mut eye = generate(&config).unwrap();
    let rest_meshes = eye.meshes.clone();
    let textures = eye.textures.clone();
    eye.meshes[3].material.base_color_factor[3] = 0.0;
    eye.apply_pose(EyePose::from_gaze_angles(20.0, 10.0, 5.0))
        .unwrap();
    assert_eq!(eye.textures, textures);
    assert_eq!(eye.meshes[3].material.base_color_factor[3], 0.0);
    let inner_radius = eye
        .mesh(EyePart::Iris)
        .vertices
        .iter()
        .map(|vertex| Vec3::from_array(vertex.position).length())
        .fold(f32::INFINITY, f32::min);
    let expected_radius = Vec3::new(0.0025, 0.0, config.anatomy.iris_z_m()).length();
    assert!((inner_radius - expected_radius).abs() < 1e-6);
    let backing_center = eye.mesh(EyePart::Pupil).vertices[0].position;
    let expected_gaze = EyePose::from_gaze_angles(20.0, 10.0, 5.0).gaze_direction();
    assert!(
        Vec3::from_array(backing_center)
            .normalize()
            .distance(expected_gaze)
            < 1e-5
    );
    eye.apply_pose(EyePose::neutral(config.anatomy.pupil_radius_mm * 2.0))
        .unwrap();
    eye.meshes[3].material = rest_meshes[3].material;
    assert_eq!(eye.meshes, rest_meshes);
}

#[test]
fn animator_is_deterministic_and_responds_to_gaze_and_light() {
    let control = EyeControl {
        gaze_direction: Some(Vec3::new(0.32, 0.12, 1.0).normalize()),
        luminance_cd_m2: 12_000.0,
        micro_movements: false,
    };
    let mut first = EyeAnimator::new(42);
    let mut second = EyeAnimator::new(42);
    let initial_pupil = first.update(0.0, control).unwrap().pupil_diameter_mm;
    let mut pose = first.update(0.0, control).unwrap();
    for _ in 0..180 {
        pose = first.update(1.0 / 60.0, control).unwrap();
        let other = second.update(1.0 / 60.0, control).unwrap();
        assert_eq!(pose, other);
    }
    assert!(pose.gaze_direction().x > 0.2);
    assert!(pose.gaze_direction().y > 0.05);
    assert!(pose.pupil_diameter_mm < initial_pupil);

    let automatic = EyeControl {
        gaze_direction: None,
        micro_movements: false,
        ..control
    };
    let mut left = EyeAnimator::new(1);
    let mut right = EyeAnimator::new(2);
    let mut left_pose = left.update(0.0, automatic).unwrap();
    let mut right_pose = right.update(0.0, automatic).unwrap();
    for _ in 0..120 {
        left_pose = left.update(1.0 / 60.0, automatic).unwrap();
        right_pose = right.update(1.0 / 60.0, automatic).unwrap();
    }
    assert_ne!(left_pose.gaze_rotation, right_pose.gaze_rotation);
}

#[test]
fn animation_rejects_invalid_time_pose_and_controls() {
    let mut animator = EyeAnimator::default();
    assert!(animator.update(-1.0, EyeControl::default()).is_err());
    assert!(
        animator
            .update(
                0.0,
                EyeControl {
                    luminance_cd_m2: f32::NAN,
                    ..EyeControl::default()
                },
            )
            .is_err()
    );
    assert!(
        animator
            .update(
                0.0,
                EyeControl {
                    gaze_direction: Some(Vec3::ZERO),
                    ..EyeControl::default()
                },
            )
            .is_err()
    );
    let mut eye = generate(&test_config()).unwrap();
    assert!(
        eye.apply_pose(EyePose {
            gaze_rotation: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
            pupil_diameter_mm: 4.0,
        })
        .is_err()
    );
    assert!(eye.apply_pose(EyePose::neutral(f32::NAN)).is_err());
}
