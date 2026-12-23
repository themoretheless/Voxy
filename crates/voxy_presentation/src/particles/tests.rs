//! Particle geometry, order and texture keys.
use super::*;
use glam::Vec3;
use voxy_gameplay::ParticleTrailVertex3D;
use voxy_render::{SceneCamera, SceneProjection};
use voxy_scene::{NodeId, Transform};

fn billboard(
    particle: &Particle3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<(f32, UiQuad)> {
    let renderer = ParticleRenderer3D::default();
    billboard_for(particle, renderer, view_projection, viewport)
}

fn billboards(particles: &[Particle3D], view_projection: Mat4, viewport: Vec2) -> Vec<UiQuad> {
    let mut keyed: Vec<_> = particles
        .iter()
        .enumerate()
        .filter_map(|(index, particle)| {
            let (depth, quad) = billboard(particle, view_projection, viewport)?;
            let renderer = ParticleRenderer3D::default();
            Some((
                ParticleSortItem::new(index, depth, particle.age, renderer),
                quad,
            ))
        })
        .collect();
    voxy_gameplay::sort_particles(&mut keyed, |(sort, _)| *sort);
    keyed.into_iter().map(|(_, quad)| quad).collect()
}

fn particle(position: [f32; 3], age: f32) -> Particle3D {
    Particle3D {
        position,
        velocity: [0.0; 3],
        age,
        lifetime: 1.0,
        color: [1.0; 4],
        end_color: [1.0; 4],
        size: 10.0,
        end_size: 10.0,
        damping: 0.0,
        rotation: 0.0,
        angular_velocity: 0.0,
    }
}

fn perspective_camera() -> SceneCamera {
    SceneCamera {
        eye: Vec3::new(0.0, 0.0, 5.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_3,
            aspect: 2.0,
            near: 0.1,
            far: 100.0,
        },
    }
}

#[test]
fn billboards_project_fade_and_sort_far_to_near() {
    let quads = billboards(
        &[
            particle([0.0, 0.0, 0.2], 0.5),
            particle([2.0, 0.0, 0.5], 0.0),
            particle([0.0, 0.0, 0.8], 0.0),
        ],
        Mat4::IDENTITY,
        Vec2::new(100.0, 100.0),
    );
    assert_eq!(quads.len(), 2);
    assert_eq!(quads[0].rect, [45.0, 45.0, 10.0, 10.0]);
    assert_eq!(quads[0].color[3], 1.0);
    assert_eq!(quads[1].rect, [45.0, 45.0, 10.0, 10.0]);
    assert!((quads[1].color[3] - 0.5).abs() < 1e-6);
    assert_eq!(quads[0].rotation, 0.0);
}

#[test]
fn billboards_interpolate_size_and_color_and_clamp_minimum_size() {
    let mut fading = particle([0.0, 0.0, 0.5], 0.5);
    fading.color = [1.0, 0.0, 0.0, 1.0];
    fading.end_color = [0.0, 0.0, 1.0, 1.0];
    fading.end_size = 20.0;
    let quads = billboards(&[fading], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].rect, [42.5, 42.5, 15.0, 15.0]);
    assert!((quads[0].color[0] - 0.5).abs() < 1e-6);
    assert!((quads[0].color[2] - 0.5).abs() < 1e-6);
    assert!((quads[0].color[3] - 0.5).abs() < 1e-6);

    let mut tiny = particle([0.0, 0.0, 0.5], 0.0);
    tiny.size = 0.1;
    tiny.end_size = 0.1;
    let quads = billboards(&[tiny], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].rect, [49.75, 49.75, 0.5, 0.5]);
}

#[test]
fn billboards_preserve_billboard_rotation() {
    let mut rotated = particle([0.0, 0.0, 0.5], 0.0);
    rotated.rotation = 1.25;
    rotated.angular_velocity = 2.5;
    let quads = billboards(&[rotated], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].rect, [45.0, 45.0, 10.0, 10.0]);
    assert_eq!(quads[0].rotation, 1.25);
}

#[test]
fn cameras_project_center_and_cull_behind_near_far_and_sides() {
    let camera = perspective_camera();
    let vp = camera.view_projection().unwrap();
    let viewport = Vec2::new(200.0, 100.0);
    let center = billboards(&[particle([0.0, 0.0, 0.0], 0.0)], vp, viewport);
    assert_eq!(center.len(), 1);
    assert_eq!(center[0].rect, [95.0, 45.0, 10.0, 10.0]);

    let right = billboards(&[particle([2.0, 0.0, 0.0], 0.0)], vp, viewport);
    assert_eq!(right.len(), 1);
    assert!(right[0].rect[0] > 100.0, "world +x moves right on screen");

    let culled = [
        particle([0.0, 0.0, 10.0], 0.0),   // behind the camera
        particle([0.0, 0.0, 4.95], 0.0),   // in front of the near plane
        particle([0.0, 0.0, -200.0], 0.0), // beyond the far plane
        particle([100.0, 0.0, 0.0], 0.0),  // far outside the frustum
    ];
    assert!(billboards(&culled, vp, viewport).is_empty());
    assert!(billboards(&[particle([0.0, 0.0, 5.0], 0.0)], vp, viewport).is_empty());
}

#[test]
fn empty_particle_slice_projects_no_quads() {
    assert!(billboards(&[], Mat4::IDENTITY, Vec2::new(100.0, 100.0)).is_empty());
}

#[test]
fn scene_emitter_builds_steps_and_projects_until_particles_expire() {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                initial_burst: 2,
                lifetime: 1.0,
                gravity: 0.0,
                size: 2.0,
                ..ParticleEmitter3D::default()
            },
        )
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.emitter_count(), 1);
    assert_eq!(system.len(), 2, "initial burst is live after build");
    system.step(&scene, 1.0 / 60.0).unwrap();
    assert_eq!(system.len(), 2);
    let quads = billboards(system.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 2);
    assert_genuine_quads(&quads);

    // Advancing past the authored lifetime expires every particle and the
    // next overlay build produces nothing for the caller to upload.
    for _ in 0..60 {
        system.step(&scene, 1.0 / 60.0).unwrap();
    }
    assert!(system.is_empty());
    assert!(billboards(system.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0)).is_empty());
}

fn assert_genuine_quads(quads: &[UiQuad]) {
    for quad in quads {
        assert!(quad.rect[2] >= 0.5 && quad.rect[3] >= 0.5);
        assert!(quad.rect[0].is_finite() && quad.rect[1].is_finite());
        assert!(quad.color.iter().all(|channel| channel.is_finite()));
    }
}

#[test]
fn scenes_without_emitters_build_empty_systems_and_no_overlay() {
    let scene = SceneGraph::new(1);
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.emitter_count(), 0);
    assert!(system.is_empty());
    assert!(billboards(system.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0)).is_empty());
}

#[test]
fn rebuild_after_reload_matches_a_fresh_scene_build() {
    // The browser has no checkpoint/portable particle state: opening a
    // scene (including a reload) constructs a fresh `Dynamics` and a fresh
    // `ParticleSystem`, matching the native checkpoint restore. Rebuilding
    // from the authored graph therefore restarts deterministically from the
    // same initial burst instead of carrying old live particles over.
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            ParticleEmitter3D {
                initial_burst: 1,
                lifetime: 1.0,
                speed: 2.0,
                ..ParticleEmitter3D::default()
            },
        )
        .unwrap();
    let mut advanced = ParticleSystem::build(&scene, 8).unwrap();
    advanced.step(&scene, 0.5).unwrap();
    assert_eq!(advanced.len(), 1);

    let rebuilt = ParticleSystem::build(&scene, 8).unwrap();
    let fresh = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(rebuilt.particles(), fresh.particles());
    assert_ne!(rebuilt.particles(), advanced.particles());
    assert_eq!(rebuilt.len(), 1, "authored initial burst is restored");
}

const SPARK: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
    "color":[1.0,0.5,0.25,1.0],"size":10.0,"initial_burst":1,
    "texture":"fx/spark","texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4}}"#;
const SMOKE: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
    "color":[0.25,0.5,1.0,0.8],"size":10.0,"initial_burst":1,"texture":"fx/smoke"}"#;
const DUST: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
    "color":[1.0,1.0,1.0,1.0],"size":10.0,"initial_burst":1}"#;
const SHEETED: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
    "size":10.0,"initial_burst":8,"texture":"fx/sheet",
    "texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4,"random_start":true}}"#;
const PRELOAD: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/preload"}"#;

fn trail_vertex(position: [f32; 3], color: [f32; 4], width: f32) -> ParticleTrailVertex3D {
    ParticleTrailVertex3D {
        position,
        color,
        width,
    }
}

fn trail_strip(z: f32) -> ParticleTrailStrip3D {
    ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            trail_vertex([-0.5, 0.0, z], [1.0, 0.0, 0.0, 0.0], 0.0),
            trail_vertex([0.5, 0.0, z], [0.0, 0.0, 1.0, 1.0], 4.0),
        ],
    }
}

fn textured_system(emitters: &[(f32, &str)]) -> ParticleSystem {
    let mut scene = SceneGraph::new(8);
    for (z, json) in emitters {
        let emitter: ParticleEmitter3D = serde_json::from_str(json).unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, *z),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
    }
    ParticleSystem::build(&scene, 64).unwrap()
}

fn uv_range(vertices: &[SceneVertex]) -> [f32; 4] {
    let mut range = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for vertex in vertices {
        range[0] = range[0].min(vertex.uv[0]);
        range[1] = range[1].min(vertex.uv[1]);
        range[2] = range[2].max(vertex.uv[0]);
        range[3] = range[3].max(vertex.uv[1]);
    }
    range
}

/// Exact float bits plus indices, so legacy parity is bit-for-bit, not
/// approximate equality.
fn mesh_bits(mesh: &SceneMesh) -> (Vec<[u32; 9]>, Vec<u32>) {
    let vertices = mesh
        .vertices()
        .iter()
        .map(|vertex| {
            [
                vertex.position[0].to_bits(),
                vertex.position[1].to_bits(),
                vertex.position[2].to_bits(),
                vertex.uv[0].to_bits(),
                vertex.uv[1].to_bits(),
                vertex.color[0].to_bits(),
                vertex.color[1].to_bits(),
                vertex.color[2].to_bits(),
                vertex.color[3].to_bits(),
            ]
        })
        .collect();
    (vertices, mesh.indices().to_vec())
}

/// The exact CPU loop of the pre-texture web path
/// (`voxy_render::upload_ui_quads`), so legacy parity is checked against the
/// real old geometry algorithm and not a reimplementation of the new one.
fn legacy_ui_quad_mesh(quads: &[UiQuad], viewport: Vec2) -> SceneMesh {
    let mut batch = SpriteBatch::new(quads.len());
    for quad in quads {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(quad.rect[0], quad.rect[1]),
            Vec2::new(quad.rect[2], quad.rect[3]),
            viewport,
            quad.color,
        )
        .unwrap();
        sprite.rotation = quad.rotation;
        batch.push(sprite).unwrap();
    }
    batch.mesh().unwrap()
}

#[test]
fn trail_quads_project_tapered_rotated_ribbons_and_sort_far_to_near() {
    let viewport = Vec2::new(100.0, 100.0);
    let far = trail_strip(0.8);
    let near = ParticleTrailStrip3D {
        particle_index: 1,
        points: vec![
            trail_vertex([-0.2, 0.0, 0.2], [1.0; 4], 2.0),
            trail_vertex([0.0, 0.2, 0.2], [1.0; 4], 2.0),
        ],
    };
    let quads = particle_trail_quads(&[near, far], Mat4::IDENTITY, viewport);
    assert_eq!(quads.len(), 2);

    // Far strip: screen x 25..75, mean width 2, averaged endpoint colours.
    for (actual, expected) in quads[0].rect.iter().zip([25.0, 49.0, 50.0, 2.0]) {
        assert!((actual - expected).abs() < 1e-5, "{:?}", quads[0].rect);
    }
    assert_eq!(quads[0].color, [0.5, 0.0, 0.5, 0.5]);
    assert_eq!(quads[0].rotation, 0.0);

    // Near strip: screen tail (40, 50) -> head (50, 40), so the long axis
    // points up-and-right and the quad rotates counter-clockwise by pi/4.
    let near = &quads[1];
    let center = Vec2::new(
        near.rect[0] + near.rect[2] * 0.5,
        near.rect[1] + near.rect[3] * 0.5,
    );
    assert!(center.distance(Vec2::new(45.0, 45.0)) < 1e-4, "{center:?}");
    assert!((near.rect[2] - 200.0_f32.sqrt()).abs() < 1e-4);
    assert!((near.rect[3] - 2.0).abs() < 1e-5);
    assert!((near.rotation - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
}

#[test]
fn trail_quads_skip_degenerate_and_offscreen_segments_and_average_depth() {
    let viewport = Vec2::new(100.0, 100.0);
    let offscreen = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            trail_vertex([2.0, 0.0, 0.5], [1.0; 4], 2.0),
            trail_vertex([0.5, 0.0, 0.5], [1.0; 4], 2.0),
        ],
    };
    let behind = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            trail_vertex([0.0, 0.0, -1.0], [1.0; 4], 2.0),
            trail_vertex([0.0, 0.0, -2.0], [1.0; 4], 2.0),
        ],
    };
    let zero_width = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            trail_vertex([-0.5, 0.0, 0.5], [1.0; 4], 0.0),
            trail_vertex([0.5, 0.0, 0.5], [1.0; 4], 0.0),
        ],
    };
    let zero_length = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            trail_vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0),
            trail_vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0),
        ],
    };
    let single = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![trail_vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0)],
    };
    assert!(
        particle_trail_quads(
            &[offscreen, behind, zero_width, zero_length, single],
            Mat4::IDENTITY,
            viewport
        )
        .is_empty()
    );

    // A three-point strip yields two quads whose sort key is the average of
    // the two endpoint depths: segment depths 0.5 and 0.6 -> far first.
    let strip = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            trail_vertex([-0.5, 0.0, 0.2], [1.0; 4], 2.0),
            trail_vertex([0.0, 0.0, 0.8], [1.0; 4], 2.0),
            trail_vertex([0.5, 0.0, 0.4], [1.0; 4], 2.0),
        ],
    };
    let quads = particle_trail_quads(&[strip], Mat4::IDENTITY, viewport);
    assert_eq!(quads.len(), 2);
    assert!((quads[0].rect[0] - 50.0).abs() < 1e-4, "far segment first");
    assert!(
        (quads[1].rect[0] - 25.0).abs() < 1e-4,
        "near segment second"
    );
}

#[test]
fn textured_batches_map_sprite_frame_uvs_tint_rotation_and_depth_order() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = textured_system(&[(0.2, SPARK), (0.8, SMOKE)]);
    assert_eq!(system.len(), 2);
    assert!(system.has_textured_particles());
    let batches = textured_batches(&system, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2);
    // Far smoke first, near spark second (same painter order as native).
    assert_eq!(batches[0].texture.as_deref(), Some("fx/smoke"));
    assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
    assert_eq!(batches[0].mesh.vertices().len(), 4);
    assert_eq!(batches[1].mesh.vertices().len(), 4);
    // Frame 0 of the 2x2 sheet is the top-left cell; SpriteBatch maps
    // v_max to the quad's top edge (uv convention shared with UI images).
    for (vertex, expected_uv) in
        batches[1]
            .mesh
            .vertices()
            .iter()
            .zip([[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]])
    {
        for (actual, expected) in vertex.uv.iter().zip(expected_uv) {
            assert!((actual - expected).abs() < 1e-6, "{:?}", vertex.uv);
        }
        assert_eq!(vertex.color, [1.0, 0.5, 0.25, 1.0]);
        assert!((vertex.position[0].abs() - 0.1).abs() < 1e-6);
        assert!((vertex.position[1].abs() - 0.1).abs() < 1e-6);
    }
    assert_eq!(
        uv_range(batches[0].mesh.vertices()),
        [0.0, 0.0, 1.0, 1.0],
        "a textured billboard without a sheet samples the whole texture"
    );

    // Rotated textured billboard: the top-left corner rotates by 1.25 rad.
    let rotated = textured_system(&[(
        0.5,
        r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
            "initial_burst":1,"rotation_min":1.25,"rotation_max":1.25,
            "texture":"fx/spark"}"#,
    )]);
    let batches = textured_batches(&rotated, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    let first = Vec2::from_array([
        batches[0].mesh.vertices()[0].position[0],
        batches[0].mesh.vertices()[0].position[1],
    ]);
    let expected = Vec2::new(
        -0.1 * 1.25_f32.cos() + 0.1 * 1.25_f32.sin(),
        -0.1 * 1.25_f32.sin() - 0.1 * 1.25_f32.cos(),
    );
    assert!(first.distance(expected) < 1e-5, "{first:?} != {expected:?}");

    // UV selection is read from sprite_frame per call: aging the particle
    // to half its lifetime selects sheet cell 2 (row 1, column 0).
    let mut scene = SceneGraph::new(2);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(0.0, 0.0, 0.5),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            serde_json::from_str::<ParticleEmitter3D>(SPARK).unwrap(),
        )
        .unwrap();
    let mut animated = ParticleSystem::build(&scene, 8).unwrap();
    animated.step(&scene, 0.5).unwrap();
    let frame = animated.sprite_frame(0).unwrap();
    assert_eq!(frame, [0.0, 0.5, 0.5, 1.0]);
    let batches = textured_batches(&animated, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(uv_range(batches[0].mesh.vertices()), frame);
}

#[test]
fn textured_batches_coalesce_contiguous_runs_and_keep_untextured_depth_order() {
    let viewport = Vec2::new(100.0, 100.0);
    // Depth order: far spark (0.8), untextured dust (0.5), near spark (0.2).
    let mixed = textured_system(&[(0.2, SPARK), (0.8, SPARK), (0.5, DUST)]);
    let batches = textured_batches(&mixed, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 3);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/spark"));
    assert_eq!(batches[1].texture, None);
    assert_eq!(batches[2].texture.as_deref(), Some("fx/spark"));
    assert_eq!(batches[1].mesh.vertices().len(), 4);
    assert_eq!(uv_range(batches[1].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(batches[1].mesh.vertices()[0].color, [1.0; 4]);
    assert_eq!(
        batches[0].mesh.vertices()[0].position[0],
        batches[2].mesh.vertices()[0].position[0],
        "both spark runs are centred on the same screen point"
    );

    // A shared sprite sheet over several particles stays one coalesced run
    // and each quad carries its own sprite_frame cell.
    let shared = textured_system(&[(0.5, SHEETED)]);
    assert_eq!(shared.len(), 8);
    let batches = textured_batches(&shared, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/sheet"));
    assert_eq!(batches[0].mesh.vertices().len(), 8 * 4);
    let mut cells = BTreeSet::new();
    for index in 0..shared.len() {
        let frame = shared.sprite_frame(index).unwrap();
        let range = uv_range(&batches[0].mesh.vertices()[index * 4..index * 4 + 4]);
        for (actual, expected) in range.into_iter().zip(frame) {
            assert!((actual - expected).abs() < 1e-6);
        }
        cells.insert([frame[0].to_bits(), frame[1].to_bits()]);
    }
    assert!(cells.len() > 1, "random_start picks distinct sheet cells");
}

#[test]
fn overlay_batches_keep_untextured_legacy_geometry_bit_identical() {
    let viewport = Vec2::new(100.0, 100.0);
    let plain = textured_system(&[(0.5, DUST)]);
    assert!(!plain.has_textured_particles());
    assert!(
        textured_batches(&plain, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );

    // No trails: the single untextured batch is bit-for-bit the mesh the
    // old billboards -> upload_ui_quads path produced.
    let legacy = legacy_ui_quad_mesh(
        &billboards(plain.particles(), Mat4::IDENTITY, viewport),
        viewport,
    );
    let batches = particle_batches(&plain, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture, None);
    assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&legacy));

    // Trails: legacy quads come first and the old sprite bytes follow.
    let trails = vec![trail_strip(0.5)];
    let quads: Vec<UiQuad> = particle_trail_quads(&trails, Mat4::IDENTITY, viewport)
        .into_iter()
        .chain(billboards(plain.particles(), Mat4::IDENTITY, viewport))
        .collect();
    let legacy_with_trail = legacy_ui_quad_mesh(&quads, viewport);
    let batches = particle_batches(&plain, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture, None);
    assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&legacy_with_trail));
    assert_eq!(batches[0].mesh.vertices().len(), 8);
    assert!(
        batches[0].mesh.indices()[..6]
            .iter()
            .all(|index| *index < 4)
    );

    // A textured emitter with only preloaded keys (nothing spawned yet)
    // must not switch the untextured path to textured batches.
    let preload = textured_system(&[(0.5, DUST), (0.2, PRELOAD)]);
    assert_eq!(preload.len(), 1);
    assert!(!preload.has_textured_particles());
    let batches = particle_batches(&preload, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture, None);
    assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&legacy));

    // No particles and no trails produce no batch.
    let empty = textured_system(&[]);
    assert!(
        particle_batches(&empty, &[], Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn overlay_batches_paint_trails_before_mixed_textured_billboards() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = textured_system(&[(0.2, SPARK), (0.8, DUST)]);
    let trails = vec![trail_strip(0.5)];
    let trail_mesh = untextured_mesh(&[], &trails, Mat4::IDENTITY, viewport)
        .unwrap()
        .unwrap();
    let batches = particle_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 3, "trail, far untextured, near textured");
    assert_eq!(batches[0].texture, None);
    assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&trail_mesh.mesh));
    assert_eq!(batches[1].texture, None);
    assert_eq!(batches[1].mesh.vertices().len(), 4);
    assert_eq!(batches[2].texture.as_deref(), Some("fx/spark"));
    assert_eq!(batches[2].mesh.vertices().len(), 4);

    // Without trails the same depth order has no empty trail batch.
    let batches = particle_batches(&system, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].texture, None);
    assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
}

#[test]
fn preload_texture_keys_cover_authored_hidden_and_retired_emitters() {
    // Pre-first-spawn: an authored emitter with no live particles still
    // contributes its key to the shared UI image preload.
    let mut scene = SceneGraph::new(8);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    let preload: ParticleEmitter3D = serde_json::from_str(PRELOAD).unwrap();
    scene.insert_component(owner, preload).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.is_empty());
    assert_eq!(
        particle_preload_keys(&scene, &system)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/preload".to_owned()]
    );

    // An emitter hidden in an inactive hierarchy branch is not tracked by
    // the live system, but its authored texture is still preloaded.
    let mut hidden = SceneGraph::new(8);
    let owner = hidden.spawn(None, Transform::default()).unwrap();
    let emitter: ParticleEmitter3D =
        serde_json::from_str(&PRELOAD.replace("preload", "hidden")).unwrap();
    hidden.insert_component(owner, emitter).unwrap();
    hidden.set_active(owner, false).unwrap();
    let system = ParticleSystem::build(&hidden, 8).unwrap();
    assert_eq!(system.emitter_count(), 0);
    assert_eq!(
        particle_preload_keys(&hidden, &system)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/hidden".to_owned()]
    );

    // A retired emitter keeps its texture key while its live particle
    // exists and releases it after the last particle dies.
    let mut scene = SceneGraph::new(8);
    let emitter: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":0.4,"speed":0.0,"gravity":0.0,"size":10.0,
            "initial_burst":1,"texture":"fx/retired"}"#,
    )
    .unwrap();
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.remove(&mut scene, owner).unwrap());
    assert_eq!(system.len(), 1, "retired emitter keeps its live particle");
    assert_eq!(
        particle_preload_keys(&scene, &system)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/retired".to_owned()]
    );
    let batches = particle_batches(&system, &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/retired"));
    for _ in 0..8 {
        system.step(&scene, 0.1).unwrap();
    }
    assert!(system.is_empty());
    system.sync(&scene).unwrap();
    assert!(particle_preload_keys(&scene, &system).is_empty());
}

/// Emitter moving +X at 0.2 u/s with a stretch-textured ribbon and a
/// textured billboard. Three 0.5 s steps leave four strip points at world
/// x = 0, 0.1, 0.2, 0.3 -> screen x 50, 55, 60, 65 under identity
/// projection. Constant 4 px width and full alpha keep the quad arithmetic
/// easy to check.
const TRAIL_STRETCH: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
    "direction":[1.0,0.0,0.0],"gravity":0.0,"size":10.0,"initial_burst":1,
    "texture":"fx/sprite",
    "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
             "max_points":16,"width_start":4.0,"width_end":4.0,
             "alpha_start":1.0,"alpha_end":1.0,
             "texture":"fx/trail","texture_mode":"stretch"}}"#;
/// Same movement with a tiled 2x ribbon (U runs 0 -> 2 across the strip)
/// and a tapered width/alpha gradient.
const TRAIL_TILE: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
    "direction":[1.0,0.0,0.0],"gravity":0.0,"size":10.0,"initial_burst":1,
    "texture":"fx/sprite",
    "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
             "max_points":16,"width_start":4.0,"width_end":0.0,
             "alpha_start":1.0,"alpha_end":0.0,
             "texture":"fx/trail","texture_mode":"tile","texture_scale":2.0}}"#;
/// Same movement with an untextured ribbon (and no billboard texture), to
/// mix with the textured strips in one frame.
const TRAIL_PLAIN: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
    "direction":[1.0,0.0,0.0],"gravity":0.0,"size":10.0,"initial_burst":1,
    "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
             "max_points":16,"width_start":4.0,"width_end":4.0,
             "alpha_start":1.0,"alpha_end":1.0}}"#;

/// Builds emitters at `(z, json)` and steps them three times so each has a
/// four-point (three-segment) ribbon. The z translation sets a distinct
/// clip depth so far-to-near ordering is deterministic.
fn stepped_trail_system(emitters: &[(f32, &str)]) -> ParticleSystem {
    let mut scene = SceneGraph::new(8);
    for (z, json) in emitters {
        let emitter: ParticleEmitter3D = serde_json::from_str(json).unwrap();
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, *z),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
    }
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    for _ in 0..3 {
        system.step(&scene, 0.5).unwrap();
    }
    system
}

fn quad_width(vertices: &[SceneVertex], viewport: Vec2) -> f32 {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for vertex in vertices {
        let y = (0.5 - vertex.position[1] * 0.5) * viewport.y;
        min = min.min(y);
        max = max.max(y);
    }
    max - min
}

#[test]
fn textured_trails_emit_stretch_uvs_and_paint_before_billboards() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = stepped_trail_system(&[(0.0, TRAIL_STRETCH)]);
    assert!(system.has_textured_trails());
    let trails = system.trail_strips();
    let batches = particle_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2, "trail batch then billboard batch");
    assert_eq!(batches[0].texture.as_deref(), Some("fx/trail"));
    assert_eq!(batches[1].texture.as_deref(), Some("fx/sprite"));
    let vertices = batches[0].mesh.vertices();
    assert_eq!(vertices.len(), 3 * 4);
    // Three segments share one 0..=1 U span; V spans the 4 px width.
    let expected = [
        [0.0, 0.0, 1.0 / 3.0, 1.0],
        [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0],
        [2.0 / 3.0, 0.0, 1.0, 1.0],
    ];
    for (segment, expected) in expected.into_iter().enumerate() {
        let quad = &vertices[segment * 4..segment * 4 + 4];
        let range = uv_range(quad);
        for (actual, expected) in range.into_iter().zip(expected) {
            assert!(
                (actual - expected).abs() < 1.0e-6,
                "{range:?} != {expected:?}"
            );
        }
        assert!((quad_width(quad, viewport) - 4.0).abs() < 1.0e-4);
        assert_eq!(quad[0].color, quad[3].color, "constant alpha trail");
    }
    assert_eq!(
        system
            .particle_texture_keys()
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/sprite".to_owned(), "fx/trail".to_owned()]
    );
}

#[test]
fn tiled_trails_split_segments_and_coalesce_mixed_trails() {
    let viewport = Vec2::new(100.0, 100.0);
    // Far untextured ribbon (z 0.2), then the near tiled ribbon (z 0).
    let system = stepped_trail_system(&[(0.0, TRAIL_TILE), (0.2, TRAIL_PLAIN)]);
    assert!(system.has_textured_trails());
    assert!(system.has_textured_particles());
    let trails = system.trail_strips();
    assert_eq!(trails.len(), 2);
    let batches = particle_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.texture.as_deref())
            .collect::<Vec<_>>(),
        vec![None, Some("fx/trail"), None, Some("fx/sprite")],
        "untextured trail, tiled trail, untextured billboard, textured billboard"
    );
    // Untextured trail keeps the legacy one-quad-per-segment geometry.
    assert_eq!(batches[0].mesh.vertices().len(), 3 * 4);
    assert_eq!(uv_range(batches[0].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);
    // Tiled ribbon: U 0 -> 2 crosses U=1 in the middle of segment 1, so the
    // three 5 px segments become four quads (5, 2.5, 2.5, 5 px).
    let vertices = batches[1].mesh.vertices();
    assert_eq!(vertices.len(), 4 * 4);
    let expected = [
        [0.0, 0.0, 2.0 / 3.0, 1.0],
        [2.0 / 3.0, 0.0, 1.0, 1.0],
        [0.0, 0.0, 1.0 / 3.0, 1.0],
        [1.0 / 3.0, 0.0, 1.0, 1.0],
    ];
    let mut widths = Vec::new();
    let mut alphas = Vec::new();
    for (index, expected) in expected.into_iter().enumerate() {
        let quad = &vertices[index * 4..index * 4 + 4];
        let range = uv_range(quad);
        for (actual, expected) in range.into_iter().zip(expected) {
            assert!(
                (actual - expected).abs() < 1.0e-6,
                "{range:?} != {expected:?}"
            );
        }
        assert!(
            quad.iter()
                .all(|vertex| vertex.uv.iter().all(|uv| (0.0..=1.0).contains(uv))),
            "tile UVs stay clamped to 0..=1"
        );
        widths.push(quad_width(quad, viewport));
        alphas.push(quad[0].color[3]);
    }
    assert!(
        widths.windows(2).all(|pair| pair[0] < pair[1]),
        "{widths:?}"
    );
    assert!(
        alphas.windows(2).all(|pair| pair[0] < pair[1]),
        "{alphas:?}"
    );
    assert!((widths[0] - 2.0 / 3.0).abs() < 1.0e-4, "{widths:?}");
    assert!((widths[3] - 10.0 / 3.0).abs() < 1.0e-4, "{widths:?}");
    assert!((alphas[0] - 1.0 / 6.0).abs() < 1.0e-5, "{alphas:?}");
    assert!((alphas[3] - 5.0 / 6.0).abs() < 1.0e-5, "{alphas:?}");
    // The trailing billboard batches are the untextured plain billboard
    // (far) and the textured billboard (near), after every trail quad.
    assert_eq!(batches[2].mesh.vertices().len(), 4);
    assert_eq!(uv_range(batches[2].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(batches[3].mesh.vertices().len(), 4);
}

#[test]
fn untextured_trails_keep_the_legacy_geometry_path() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = stepped_trail_system(&[(0.0, TRAIL_PLAIN)]);
    assert!(!system.has_textured_trails());
    assert!(!system.has_textured_particles());
    let trails = system.trail_strips();
    let legacy = legacy_ui_quad_mesh(
        &particle_trail_quads(&trails, Mat4::IDENTITY, viewport)
            .into_iter()
            .chain(particle_sprite_quads(&system, Mat4::IDENTITY, viewport))
            .collect::<Vec<_>>(),
        viewport,
    );
    let batches = particle_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture, None);
    assert_eq!(mesh_bits(&batches[0].mesh), mesh_bits(&legacy));
}

#[test]
fn preload_texture_keys_include_trail_textures_before_the_first_spawn() {
    let mut scene = SceneGraph::new(4);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    let emitter: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/sprite",
            "trail":{"texture":"fx/trail"}}"#,
    )
    .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.is_empty());
    assert!(!system.has_textured_trails());
    assert_eq!(
        particle_preload_keys(&scene, &system)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/sprite".to_owned(), "fx/trail".to_owned()]
    );
}

fn mode_front_vp() -> Mat4 {
    use glam::camera::rh::{proj::directx, view::look_at_mat4};
    directx::perspective(55_f32.to_radians(), 1.0, 0.1, 100.0)
        * look_at_mat4(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Vec3::Y)
}

fn mode_top_down_vp() -> Mat4 {
    use glam::camera::rh::{proj::directx, view::look_at_mat4};
    directx::perspective(55_f32.to_radians(), 1.0, 0.1, 100.0)
        * look_at_mat4(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -1.0),
        )
}

fn mode_emitter() -> ParticleEmitter3D {
    serde_json::from_str(
        r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
            "gravity":0.0,"size":10.0,"initial_burst":1}"#,
    )
    .unwrap()
}

fn mode_system(renderers: &[Option<&str>]) -> ParticleSystem {
    let mut scene = SceneGraph::new(8);
    for (index, renderer) in renderers.iter().enumerate() {
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new((index as f32 - 1.0) * 1.5, 0.0, 0.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, mode_emitter()).unwrap();
        if let Some(json) = renderer {
            let renderer: ParticleRenderer3D = serde_json::from_str(json).unwrap();
            scene.insert_component(owner, renderer).unwrap();
        }
    }
    ParticleSystem::build(&scene, 64).unwrap()
}

fn centered_mode_system(renderer: &str) -> ParticleSystem {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, mode_emitter()).unwrap();
    let renderer: ParticleRenderer3D = serde_json::from_str(renderer).unwrap();
    scene.insert_component(owner, renderer).unwrap();
    ParticleSystem::build(&scene, 8).unwrap()
}

#[test]
fn render_mode_billboards_follow_per_particle_renderers() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = mode_system(&[
        None,
        Some(r#"{"render_mode":"vertical_billboard"}"#),
        Some(r#"{"render_mode":"stretched_billboard"}"#),
    ]);
    let quads = particle_sprite_quads(&system, mode_front_vp(), viewport);
    assert_eq!(quads.len(), 3);
    // Same depth: painter order is particle order. The upright vertical
    // quad is centered; the stretched +X quad is 20 px wide.
    assert!(
        (quads[0].rect[2] - 10.0).abs() < 0.05,
        "{:?}",
        quads[0].rect
    );
    assert!(
        (quads[1].rect[2] - 10.0).abs() < 0.05,
        "{:?}",
        quads[1].rect
    );
    assert!(quads[1].rotation.abs() < 1e-4);
    assert!(
        (quads[2].rect[2] - 20.0).abs() < 0.05,
        "{:?}",
        quads[2].rect
    );
    assert!(
        (quads[2].rect[3] - 10.0).abs() < 0.05,
        "{:?}",
        quads[2].rect
    );
    assert_eq!(quads[2].rotation, 0.0);
    assert!((quads[0].rect[0] + quads[0].rect[2] * 0.5 - 21.19).abs() < 0.05);
    assert!((quads[1].rect[0] + quads[1].rect[2] * 0.5 - 50.0).abs() < 0.05);
    assert!((quads[2].rect[0] + quads[2].rect[2] * 0.5 - 78.81).abs() < 0.05);
}

#[test]
fn render_mode_horizontal_billboards_project_and_cull_clipped_quads() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = centered_mode_system(r#"{"render_mode":"horizontal_billboard"}"#);
    let quads = particle_sprite_quads(&system, mode_top_down_vp(), viewport);
    assert_eq!(quads.len(), 1);
    assert!(
        (quads[0].rect[2] - 10.0).abs() < 0.05,
        "{:?}",
        quads[0].rect
    );
    assert!(
        (quads[0].rect[3] - 10.0).abs() < 0.05,
        "{:?}",
        quads[0].rect
    );
    assert!(quads[0].rotation.abs() < 1e-4);
    // Front view: the XZ plane is edge-on and the quad is culled.
    assert!(particle_sprite_quads(&system, mode_front_vp(), viewport).is_empty());

    let horizontal: ParticleRenderer3D =
        serde_json::from_str(r#"{"render_mode":"horizontal_billboard"}"#).unwrap();
    // A particle behind the camera is culled; a corner leaving the clip
    // volume culls the whole world-aligned quad.
    assert!(
        billboard_for(
            &particle([0.0, 0.0, 6.0], 0.0),
            horizontal,
            mode_front_vp(),
            viewport,
        )
        .is_none()
    );
    let mut edge = particle([2.3, 0.0, 0.0], 0.0);
    edge.size = 20.0;
    edge.end_size = 20.0;
    assert!(billboard_for(&edge, horizontal, mode_top_down_vp(), viewport).is_none());
}

#[test]
fn render_mode_billboards_keep_legacy_parity_and_zero_velocity_fallback() {
    let viewport = Vec2::new(100.0, 100.0);
    let stretched: ParticleRenderer3D =
        serde_json::from_str(r#"{"render_mode":"stretched_billboard"}"#).unwrap();
    let zero = particle([0.0, 0.0, 0.0], 0.0);
    let billboard = billboard(&zero, mode_front_vp(), viewport).unwrap();
    assert_eq!(
        billboard_for(&zero, stretched, mode_front_vp(), viewport).unwrap(),
        billboard
    );

    let plain = mode_system(&[None, None]);
    let explicit = mode_system(&[Some("{}"), Some("{}")]);
    assert_eq!(
        particle_sprite_quads(&plain, mode_front_vp(), viewport),
        billboards(plain.particles(), mode_front_vp(), viewport)
    );
    assert_eq!(
        particle_sprite_quads(&plain, mode_front_vp(), viewport),
        particle_sprite_quads(&explicit, mode_front_vp(), viewport)
    );
}

#[test]
fn render_mode_textured_batches_use_geometry() {
    let viewport = Vec2::new(100.0, 100.0);
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    let emitter: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
            "gravity":0.0,"size":10.0,"initial_burst":1,"texture":"fx/spark"}"#,
    )
    .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let renderer: ParticleRenderer3D =
        serde_json::from_str(r#"{"render_mode":"stretched_billboard"}"#).unwrap();
    scene.insert_component(owner, renderer).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    let batches = textured_batches(&system, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/spark"));
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for vertex in batches[0].mesh.vertices() {
        let x = (vertex.position[0] * 0.5 + 0.5) * viewport.x;
        min = min.min(x);
        max = max.max(x);
    }
    // identity projection: 10 px wide * length_scale 2 * speed 1 = 20 px.
    assert!((max - min - 20.0).abs() < 1e-3, "{min}..{max}");
}

/// One-burst emitters at `(x, z)` with an optional renderer JSON and
/// `simulation_speed`, optionally advanced one `step` second. Identity
/// projection makes world `z` the `ndc.z` sort depth and maps `x` to
/// screen center `(x * 0.5 + 0.5) * 100`.
fn sort_system(emitters: &[(f32, f32, Option<&str>, f32)], step: f32) -> ParticleSystem {
    let mut scene = SceneGraph::new(16);
    for (x, z, renderer_json, speed) in emitters {
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(*x, 0.0, *z),
                    ..Transform::default()
                },
            )
            .unwrap();
        let emitter = ParticleEmitter3D {
            initial_burst: 1,
            lifetime: 10.0,
            speed: 0.0,
            gravity: 0.0,
            size: 10.0,
            simulation_speed: *speed,
            ..ParticleEmitter3D::default()
        };
        scene.insert_component(owner, emitter).unwrap();
        if let Some(json) = renderer_json {
            let renderer: ParticleRenderer3D = serde_json::from_str(json).unwrap();
            scene.insert_component(owner, renderer).unwrap();
        }
    }
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    if step > 0.0 {
        system.step(&scene, step).unwrap();
    }
    system
}

fn quad_centers_x(quads: &[UiQuad]) -> Vec<f32> {
    quads
        .iter()
        .map(|quad| ((quad.rect[0] + quad.rect[2] * 0.5) * 100.0).round() / 100.0)
        .collect()
}

#[test]
fn billboards_follow_sort_modes_fudge_ties_and_mixed_renderers() {
    let viewport = Vec2::new(100.0, 100.0);
    let sprites = |system: &ParticleSystem| {
        quad_centers_x(&particle_sprite_quads(system, Mat4::IDENTITY, viewport))
    };

    // Emitter 0 near (x = -0.5 -> 25 px, z = 0.2), emitter 1 far
    // (x = 0.5 -> 75 px, z = 0.8): legacy far-to-near.
    let default = sort_system(&[(-0.5, 0.2, None, 1.0), (0.5, 0.8, None, 1.0)], 0.0);
    assert_eq!(sprites(&default), vec![75.0, 25.0]);

    let fudged = sort_system(
        &[
            (-0.5, 0.2, Some(r#"{"sorting_fudge":1.0}"#), 1.0),
            (0.5, 0.8, None, 1.0),
        ],
        0.0,
    );
    assert_eq!(sprites(&fudged), vec![25.0, 75.0]);
    let pulled = sort_system(
        &[
            (-0.5, 0.2, None, 1.0),
            (0.5, 0.8, Some(r#"{"sorting_fudge":-1.0}"#), 1.0),
        ],
        0.0,
    );
    assert_eq!(sprites(&pulled), vec![25.0, 75.0]);

    let unsorted = sort_system(
        &[
            (-0.5, 0.2, Some(r#"{"sort_mode":"none"}"#), 1.0),
            (0.5, 0.8, Some(r#"{"sort_mode":"none"}"#), 1.0),
        ],
        0.0,
    );
    assert_eq!(sprites(&unsorted), vec![25.0, 75.0]);

    // Mixed modes sort globally by mode group: the near by_distance
    // emitter paints before the far none emitter.
    let mixed = sort_system(
        &[
            (-0.5, 0.2, Some("{}"), 1.0),
            (0.5, 0.8, Some(r#"{"sort_mode":"none"}"#), 1.0),
        ],
        0.0,
    );
    assert_eq!(sprites(&mixed), vec![25.0, 75.0]);
    let mixed_again = sort_system(
        &[
            (-0.5, 0.2, Some("{}"), 1.0),
            (0.5, 0.8, Some(r#"{"sort_mode":"none"}"#), 1.0),
        ],
        0.0,
    );
    assert_eq!(
        particle_sprite_quads(&mixed, Mat4::IDENTITY, viewport),
        particle_sprite_quads(&mixed_again, Mat4::IDENTITY, viewport),
        "mixed renderer order is deterministic"
    );
    let mixed_reverse = sort_system(
        &[
            (-0.5, 0.2, Some(r#"{"sort_mode":"none"}"#), 1.0),
            (0.5, 0.8, Some("{}"), 1.0),
        ],
        0.0,
    );
    assert_eq!(sprites(&mixed_reverse), vec![75.0, 25.0]);

    // 0.25 + 0.5 == 0.75 exactly: the fudged near emitter ties the far
    // emitter's raw depth and the live index breaks the tie.
    let tied = sort_system(
        &[
            (-0.5, 0.25, Some(r#"{"sorting_fudge":0.5}"#), 1.0),
            (0.5, 0.75, None, 1.0),
        ],
        0.0,
    );
    assert_eq!(sprites(&tied), vec![25.0, 75.0]);
    let same_depth = sort_system(&[(-0.5, 0.5, None, 1.0), (0.5, 0.5, None, 1.0)], 0.0);
    assert_eq!(sprites(&same_depth), vec![25.0, 75.0]);
}

#[test]
fn billboards_order_age_sort_modes_globally() {
    let viewport = Vec2::new(100.0, 100.0);
    let sorted = |mode: &str| {
        let json = format!(r#"{{"sort_mode":"{mode}"}}"#);
        let system = sort_system(
            &[
                (-0.6, 0.5, Some(json.as_str()), 1.0),
                (0.0, 0.5, Some(json.as_str()), 5.0),
                (0.6, 0.5, Some(json.as_str()), 0.5),
            ],
            0.2,
        );
        quad_centers_x(&particle_sprite_quads(&system, Mat4::IDENTITY, viewport))
    };
    // Ages: index 0 = 0.2 s, index 1 = 1.0 s, index 2 = 0.1 s.
    assert_eq!(sorted("none"), vec![20.0, 50.0, 80.0]);
    assert_eq!(sorted("by_distance"), vec![20.0, 50.0, 80.0]);
    assert_eq!(sorted("oldest_in_front"), vec![80.0, 20.0, 50.0]);
    assert_eq!(sorted("youngest_in_front"), vec![50.0, 20.0, 80.0]);
}

#[test]
fn billboards_apply_per_emitter_size_clamps() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = sort_system(
        &[
            (-0.5, 0.5, Some(r#"{"min_particle_size":24.0}"#), 1.0),
            (0.5, 0.5, Some(r#"{"max_particle_size":4.0}"#), 1.0),
        ],
        0.0,
    );
    let quads = particle_sprite_quads(&system, Mat4::IDENTITY, viewport);
    assert_eq!(quads.len(), 2);
    assert!((quads[0].rect[2] - 24.0).abs() < 1.0e-3);
    assert!((quads[1].rect[2] - 4.0).abs() < 1.0e-3);
}

/// One-burst textured emitters at `(z, texture, renderer_json,
/// simulation_speed)`, optionally advanced one `step` second. Identity
/// projection makes world `z` the `ndc.z` sort depth.
fn textured_sort_system(emitters: &[(f32, &str, Option<&str>, f32)], step: f32) -> ParticleSystem {
    let mut scene = SceneGraph::new(16);
    for (z, texture, renderer_json, speed) in emitters {
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(0.0, 0.0, *z),
                    ..Transform::default()
                },
            )
            .unwrap();
        let emitter = ParticleEmitter3D {
            initial_burst: 1,
            lifetime: 10.0,
            speed: 0.0,
            gravity: 0.0,
            size: 10.0,
            texture: Some((*texture).to_owned()),
            simulation_speed: *speed,
            ..ParticleEmitter3D::default()
        };
        scene.insert_component(owner, emitter).unwrap();
        if let Some(json) = renderer_json {
            let renderer: ParticleRenderer3D = serde_json::from_str(json).unwrap();
            scene.insert_component(owner, renderer).unwrap();
        }
    }
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    if step > 0.0 {
        system.step(&scene, step).unwrap();
    }
    system
}

#[test]
fn textured_batches_follow_sort_modes_fudge_and_size_clamps() {
    let viewport = Vec2::new(100.0, 100.0);
    let textures = |system: &ParticleSystem| {
        textured_batches(system, Mat4::IDENTITY, viewport)
            .unwrap()
            .into_iter()
            .map(|batch| batch.texture.unwrap())
            .collect::<Vec<_>>()
    };
    // Near spark (z=0.2) + far smoke (z=0.8): legacy far-to-near.
    let default = textured_sort_system(
        &[(0.2, "fx/spark", None, 1.0), (0.8, "fx/smoke", None, 1.0)],
        0.0,
    );
    assert_eq!(
        textures(&default),
        vec!["fx/smoke".to_owned(), "fx/spark".to_owned()]
    );

    let fudged = textured_sort_system(
        &[
            (0.2, "fx/spark", Some(r#"{"sorting_fudge":1.0}"#), 1.0),
            (0.8, "fx/smoke", None, 1.0),
        ],
        0.0,
    );
    assert_eq!(
        textures(&fudged),
        vec!["fx/spark".to_owned(), "fx/smoke".to_owned()]
    );

    let unsorted = textured_sort_system(
        &[
            (0.2, "fx/spark", Some(r#"{"sort_mode":"none"}"#), 1.0),
            (0.8, "fx/smoke", Some(r#"{"sort_mode":"none"}"#), 1.0),
        ],
        0.0,
    );
    assert_eq!(
        textures(&unsorted),
        vec!["fx/spark".to_owned(), "fx/smoke".to_owned()]
    );

    let mixed = textured_sort_system(
        &[
            (0.2, "fx/spark", Some("{}"), 1.0),
            (0.8, "fx/smoke", Some(r#"{"sort_mode":"none"}"#), 1.0),
        ],
        0.0,
    );
    assert_eq!(
        textures(&mixed),
        vec!["fx/spark".to_owned(), "fx/smoke".to_owned()]
    );

    // Per-emitter size clamps reach the textured quads too: 24 px floor
    // and 4 px cap on equal-depth emitters (index order).
    let clamped = textured_sort_system(
        &[
            (0.5, "fx/floor", Some(r#"{"min_particle_size":24.0}"#), 1.0),
            (0.5, "fx/cap", Some(r#"{"max_particle_size":4.0}"#), 1.0),
        ],
        0.0,
    );
    let batches = textured_batches(&clamped, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/floor"));
    let span = |batch: &TexturedMesh| {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for vertex in batch.mesh.vertices() {
            let x = (vertex.position[0] * 0.5 + 0.5) * viewport.x;
            min = min.min(x);
            max = max.max(x);
        }
        max - min
    };
    assert!((span(&batches[0]) - 24.0).abs() < 1.0e-3);
    assert!((span(&batches[1]) - 4.0).abs() < 1.0e-3);
}

#[test]
fn billboard_paths_skip_mesh_renderer_particles() {
    let viewport = Vec2::new(100.0, 100.0);
    let emitter: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,"size":10.0,"initial_burst":1,"texture":"fx/sprite"}"#,
    )
    .unwrap();
    let template = voxy_gameplay::ParticleMeshRenderer3D {
        // 0.02 template units × size 10 = 0.2 world units -> 10 px.
        vertices: vec![[0.0, 0.0, 0.0], [0.02, 0.0, 0.0], [0.0, 0.02, 0.0]],
        triangles: vec![[0, 1, 2]],
        uvs: None,
    };
    // Mesh emitter (index 0) at the origin, textured billboard emitter
    // (index 1) at x = 0.5 (inside the identity clip volume -> x 75 px).
    let mut scene = SceneGraph::new(8);
    let mesh_owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(mesh_owner, emitter.clone()).unwrap();
    scene
        .insert_component(mesh_owner, template.clone())
        .unwrap();
    let billboard_owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(0.5, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();
    scene
        .insert_component(billboard_owner, emitter.clone())
        .unwrap();
    let system = ParticleSystem::build(&scene, 16).unwrap();
    assert!(system.has_mesh_particles());
    assert!(system.has_textured_particles());
    let quads = particle_sprite_quads(&system, Mat4::IDENTITY, viewport);
    assert_eq!(quads.len(), 1, "only the billboard particle is a quad");
    assert!(
        (quads[0].rect[2] - 10.0).abs() < 1.0e-4,
        "{:?}",
        quads[0].rect
    );
    let batches = textured_batches(&system, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/sprite"));
    assert_eq!(batches[0].mesh.vertices().len(), 4);
    let overlay = particle_batches(&system, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(overlay.len(), 2, "textured billboard, then mesh triangles");
    assert_eq!(overlay[0].texture.as_deref(), Some("fx/sprite"));
    assert_eq!(overlay[0].mesh.vertices().len(), 4);
    assert_eq!(overlay[1].texture, None);
    assert_eq!(overlay[1].mesh.vertices().len(), 3);
    assert_eq!(overlay[1].mesh.indices(), &[0, 1, 2]);
    let expected_mesh = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
    for (vertex, [x, y]) in overlay[1].mesh.vertices().iter().zip(expected_mesh) {
        assert!((px(vertex)[0] - x).abs() <= 1.0e-4, "{vertex:?}");
        assert!((px(vertex)[1] - y).abs() <= 1.0e-4, "{vertex:?}");
        assert_eq!(vertex.uv, [0.0, 0.0]);
    }

    // A mesh-only textured emitter does not enter the billboard/quad paths
    // at all: its texture is ignored for the billboard path, and the mesh
    // triangles still render through the white fallback.
    let mut mesh_scene = SceneGraph::new(4);
    let owner = mesh_scene.spawn(None, Transform::default()).unwrap();
    mesh_scene.insert_component(owner, emitter).unwrap();
    mesh_scene.insert_component(owner, template).unwrap();
    let mesh_only = ParticleSystem::build(&mesh_scene, 8).unwrap();
    assert!(mesh_only.has_mesh_particles());
    assert!(!mesh_only.has_textured_particles());
    assert!(particle_sprite_quads(&mesh_only, Mat4::IDENTITY, viewport).is_empty());
    assert!(
        textured_batches(&mesh_only, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );
    let overlay = particle_batches(&mesh_only, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(overlay.len(), 1);
    assert_eq!(overlay[0].texture, None);
    assert_eq!(overlay[0].mesh.vertices().len(), 3);
    assert_eq!(overlay[0].mesh.indices(), &[0, 1, 2]);
}

/// Position in logical pixels of the 100x100 test viewport.
fn px(vertex: &SceneVertex) -> [f32; 2] {
    let [x, y, _] = vertex.position;
    [(x + 1.0) * 50.0, (1.0 - y) * 50.0]
}

fn mesh_template() -> voxy_gameplay::ParticleMeshRenderer3D {
    voxy_gameplay::ParticleMeshRenderer3D {
        vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
        triangles: vec![[0, 1, 2]],
        uvs: None,
    }
}

/// The standard 10 px triangle with non-trivial per-vertex template UVs.
fn uv_mesh_template() -> voxy_gameplay::ParticleMeshRenderer3D {
    voxy_gameplay::ParticleMeshRenderer3D {
        vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
        triangles: vec![[0, 1, 2]],
        uvs: Some(vec![[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]]),
    }
}

/// A triangle centred on the template origin, so a particle's screen
/// centre is the mean of its three projected corners.
fn centered_mesh_template() -> voxy_gameplay::ParticleMeshRenderer3D {
    voxy_gameplay::ParticleMeshRenderer3D {
        vertices: vec![[-0.1, -0.1, 0.0], [0.1, -0.1, 0.0], [0.0, 0.1, 0.0]],
        triangles: vec![[0, 1, 2]],
        uvs: None,
    }
}

fn mesh_emitter(size: f32, rotation: f32) -> ParticleEmitter3D {
    ParticleEmitter3D {
        lifetime: 1.0,
        gravity: 0.0,
        speed: 0.0,
        size,
        initial_burst: 1,
        rotation_min: rotation,
        rotation_max: rotation,
        ..ParticleEmitter3D::default()
    }
}

fn add_mesh_emitter(
    scene: &mut SceneGraph,
    translation: [f32; 3],
    emitter: ParticleEmitter3D,
) -> NodeId {
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::from_array(translation),
                ..Transform::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, emitter).unwrap();
    owner
}

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= 1.0e-4
}

/// Unwraps the single mesh batch emitted for an untextured mesh system.
fn single_mesh(batches: Vec<TexturedMesh>) -> SceneMesh {
    assert_eq!(batches.len(), 1, "expected one mesh batch");
    batches.into_iter().next().unwrap().mesh
}

fn mesh_centers_x(mesh: &SceneMesh) -> Vec<f32> {
    mesh.vertices()
        .chunks_exact(3)
        .map(|triangle| triangle.iter().map(|vertex| px(vertex)[0]).sum::<f32>() / 3.0)
        .collect()
}

/// Builds a scene from `(emitter JSON, translation, has mesh template)`
/// tuples. Mesh-renderer emitters use the shared 10 px template at size 1
/// (`0.2` template units -> 10 logical pixels under identity projection).
fn mesh_system(emitters: &[(&str, [f32; 3], bool)]) -> ParticleSystem {
    stepped_mesh_system(emitters, 0)
}

fn stepped_mesh_system(emitters: &[(&str, [f32; 3], bool)], steps: usize) -> ParticleSystem {
    let mut scene = SceneGraph::new(8);
    for (json, translation, mesh) in emitters {
        let emitter: ParticleEmitter3D = serde_json::from_str(json).unwrap();
        let owner = add_mesh_emitter(&mut scene, *translation, emitter);
        if *mesh {
            scene.insert_component(owner, mesh_template()).unwrap();
        }
    }
    let mut system = ParticleSystem::build(&scene, 16).unwrap();
    for _ in 0..steps {
        system.step(&scene, 0.5).unwrap();
    }
    system
}

/// The same emitter without a mesh template, for legacy-bit comparisons.
const MESH_ONLY: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,
    "size":1.0,"initial_burst":1}"#;
const MESH_TEXTURED: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,
    "size":1.0,"initial_burst":1,"texture":"fx/mesh"}"#;
const MESH_TRAIL: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
    "direction":[1.0,0.0,0.0],"gravity":0.0,"size":1.0,"initial_burst":1,
    "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
             "max_points":16,"width_start":4.0,"width_end":4.0,
             "alpha_start":1.0,"alpha_end":1.0}}"#;
const MESH_TEXTURED_TRAIL: &str = r#"{"rate":0.0,"lifetime":10.0,"speed":0.2,
    "direction":[1.0,0.0,0.0],"gravity":0.0,"size":1.0,"initial_burst":1,
    "texture":"fx/sprite",
    "trail":{"enabled":true,"lifetime":10.0,"min_vertex_distance":0.0,
             "max_points":16,"width_start":4.0,"width_end":4.0,
             "alpha_start":1.0,"alpha_end":1.0,
             "texture":"fx/trail","texture_mode":"stretch"}}"#;

#[test]
fn mesh_geometry_projects_transformed_triangles_to_logical_pixels() {
    let viewport = Vec2::new(100.0, 100.0);
    let mut scene = SceneGraph::new(4);
    let owner = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    let mut authored = mesh_template();
    authored.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    scene.insert_component(owner, authored).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();

    let mesh = single_mesh(mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap());
    assert_eq!(mesh.indices(), &[0, 1, 2]);
    assert_eq!(mesh.vertices().len(), 3);
    // Identity projection: x = ndc.x * 50 + 50, y = 50 - ndc.y * 50.
    let expected = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
    for (vertex, [x, y]) in mesh.vertices().iter().zip(expected) {
        assert!(close(px(vertex)[0], x), "{vertex:?}");
        assert!(close(px(vertex)[1], y), "{vertex:?}");
        assert_eq!(vertex.position[2], 0.0);
        assert_eq!(
            vertex.uv,
            [0.0, 0.0],
            "template UVs without an emitter texture keep the legacy [0, 0]"
        );
        assert_eq!(vertex.color, ParticleEmitter3D::default().color);
    }
}

#[test]
fn mesh_geometry_is_in_clip_space_for_a_wide_viewport() {
    let emitter = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":1.0,
        "initial_burst":1}"#;
    let system = mesh_system(&[(emitter, [0.5, 0.25, 0.0], true)]);
    let viewport = Vec2::new(200.0, 100.0);
    let mesh = single_mesh(mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap());
    let expected = [[0.5, 0.25], [0.7, 0.25], [0.5, 0.45]];
    for (vertex, [x, y]) in mesh.vertices().iter().zip(expected) {
        assert!((vertex.position[0] - x).abs() < 1.0e-5, "{vertex:?}");
        assert!((vertex.position[1] - y).abs() < 1.0e-5, "{vertex:?}");
    }
}

#[test]
fn mesh_geometry_applies_rotation_size_and_lifetime_colour() {
    let viewport = Vec2::new(100.0, 100.0);
    let mut scene = SceneGraph::new(4);
    let mut authored_emitter = mesh_emitter(2.0, std::f32::consts::FRAC_PI_2);
    authored_emitter.color = [1.0, 0.0, 0.0, 1.0];
    authored_emitter.color_end = Some([0.0, 0.0, 1.0, 0.0]);
    // The mesh path scales by the live `Particle3D::size` field: the
    // billboard-only `size -> end_size` ramp does not resize the template.
    authored_emitter.size_end = Some(20.0);
    let owner = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.5], authored_emitter);
    scene.insert_component(owner, mesh_template()).unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    system.step(&scene, 0.5).unwrap();
    assert!((system.particles()[0].age - 0.5).abs() < 1.0e-5);

    let mesh = single_mesh(mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap());
    // size 2 × (0.2, 0) = (0.4, 0); +90° about +Z -> (0, 0.4) -> screen y 30.
    // size 2 × (0, 0.2) = (0, 0.4) -> (-0.4, 0) -> screen x 30.
    let expected = [[50.0, 50.0], [50.0, 30.0], [30.0, 50.0]];
    for (vertex, [x, y]) in mesh.vertices().iter().zip(expected) {
        assert!(close(px(vertex)[0], x), "{vertex:?}");
        assert!(close(px(vertex)[1], y), "{vertex:?}");
    }
    // `particle_render_color` at progress 0.5: rgb midway to `color_end`
    // and alpha = (1 + (0 - 1) * 0.5) * (1 - 0.5) = 0.25.
    for vertex in mesh.vertices() {
        assert!(close(vertex.color[0], 0.5), "{:?}", vertex.color);
        assert_eq!(vertex.color[1], 0.0);
        assert!(close(vertex.color[2], 0.5), "{:?}", vertex.color);
        assert!(close(vertex.color[3], 0.25), "{:?}", vertex.color);
    }
}

#[test]
fn mesh_geometry_culls_behind_camera_clipped_and_degenerate_triangles() {
    let viewport = Vec2::new(100.0, 100.0);
    // A particle whose centre is behind the camera / outside the clip
    // volume has no depth key and is dropped whole.
    let mut behind_scene = SceneGraph::new(4);
    let behind = add_mesh_emitter(&mut behind_scene, [0.0, 0.0, -0.5], mesh_emitter(1.0, 0.0));
    behind_scene
        .insert_component(behind, mesh_template())
        .unwrap();
    let behind_system = ParticleSystem::build(&behind_scene, 8).unwrap();
    assert!(
        mesh_particle_batches(&behind_system, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );

    // A triangle with a vertex outside the clip volume is culled whole;
    // another triangle of the same particle that stays fully inside still
    // renders.
    let mut scene = SceneGraph::new(4);
    let owner = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    scene
        .insert_component(
            owner,
            voxy_gameplay::ParticleMeshRenderer3D {
                vertices: vec![
                    [0.0, 0.0, 0.0],
                    [0.2, 0.0, 0.0],
                    [0.0, 0.2, 0.0],
                    [2.0, 0.2, 0.0],
                ],
                triangles: vec![[0, 1, 2], [0, 1, 3]],
                uvs: None,
            },
        )
        .unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    let mesh = single_mesh(mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap());
    assert_eq!(mesh.vertices().len(), 3);
    assert_eq!(mesh.indices(), &[0, 1, 2]);

    // Every triangle outside the clip volume leaves no overlay geometry.
    let mut clipped_scene = SceneGraph::new(4);
    let clipped = add_mesh_emitter(&mut clipped_scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    clipped_scene
        .insert_component(
            clipped,
            voxy_gameplay::ParticleMeshRenderer3D {
                vertices: vec![[1.2, 0.0, 0.0], [1.4, 0.0, 0.0], [1.2, 0.2, 0.0]],
                triangles: vec![[0, 1, 2]],
                uvs: None,
            },
        )
        .unwrap();
    let clipped_system = ParticleSystem::build(&clipped_scene, 8).unwrap();
    assert!(
        mesh_particle_batches(&clipped_system, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );

    // A template that is non-degenerate in 3D but collapses to a line on
    // screen is skipped (zero projected area).
    let mut edge_scene = SceneGraph::new(4);
    let edge = add_mesh_emitter(&mut edge_scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    edge_scene
        .insert_component(
            edge,
            voxy_gameplay::ParticleMeshRenderer3D {
                vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.2, 0.0, 0.2]],
                triangles: vec![[0, 1, 2]],
                uvs: None,
            },
        )
        .unwrap();
    let edge_system = ParticleSystem::build(&edge_scene, 8).unwrap();
    assert!(edge_system.has_mesh_particles());
    assert!(
        mesh_particle_batches(&edge_system, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );

    // A view-projection that pushes the particle out of the depth range
    // also culls it.
    let mut shifted_scene = SceneGraph::new(4);
    let shifted = add_mesh_emitter(&mut shifted_scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    shifted_scene
        .insert_component(shifted, mesh_template())
        .unwrap();
    let shifted_system = ParticleSystem::build(&shifted_scene, 8).unwrap();
    let shifted_vp = Mat4::from_translation(Vec3::new(0.0, 0.0, -2.0));
    assert!(
        mesh_particle_batches(&shifted_system, shifted_vp, viewport)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn mesh_geometry_depth_sorts_by_projected_centre() {
    let viewport = Vec2::new(100.0, 100.0);
    // Near particle is spawned first (index 0) but the far particle must
    // be painted first (bottom): far is size 3 (30 px wide), near size 1
    // (10 px wide). Both centres project to the same pixel.
    let mut scene = SceneGraph::new(8);
    let near = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.3], mesh_emitter(1.0, 0.0));
    scene.insert_component(near, mesh_template()).unwrap();
    let far = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.7], mesh_emitter(3.0, 0.0));
    scene.insert_component(far, mesh_template()).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.particle_is_mesh(0));
    assert!(system.particle_is_mesh(1));

    let mesh = single_mesh(mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap());
    assert_eq!(mesh.vertices().len(), 6);
    assert_eq!(mesh.indices(), &[0, 1, 2, 3, 4, 5]);
    let far_width = px(&mesh.vertices()[1])[0] - px(&mesh.vertices()[0])[0];
    let near_width = px(&mesh.vertices()[4])[0] - px(&mesh.vertices()[3])[0];
    assert!(close(far_width, 30.0), "far first: {far_width}");
    assert!(close(near_width, 10.0), "near second: {near_width}");

    // Equal centre depth keeps the live-particle/index order (ascending
    // index = emission order), still with the shared sort item.
    let mut tied_scene = SceneGraph::new(8);
    let first = add_mesh_emitter(&mut tied_scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    tied_scene.insert_component(first, mesh_template()).unwrap();
    let second = add_mesh_emitter(&mut tied_scene, [0.0, 0.0, 0.5], mesh_emitter(2.0, 0.0));
    tied_scene
        .insert_component(second, mesh_template())
        .unwrap();
    let tied = ParticleSystem::build(&tied_scene, 8).unwrap();
    let tied_mesh = single_mesh(mesh_particle_batches(&tied, Mat4::IDENTITY, viewport).unwrap());
    let first_width = px(&tied_mesh.vertices()[1])[0] - px(&tied_mesh.vertices()[0])[0];
    let second_width = px(&tied_mesh.vertices()[4])[0] - px(&tied_mesh.vertices()[3])[0];
    assert!(close(first_width, 10.0), "{first_width}");
    assert!(close(second_width, 20.0), "{second_width}");
}

/// Two equal-size mesh emitters: index 0 is near (x = -0.5 -> 25 px,
/// z = 0.2), index 1 is far (x = 0.5 -> 75 px, z = 0.8). The centred
/// template makes the mean corner x equal the particle's screen centre.
fn mesh_sort_system(renderers: [Option<&str>; 2]) -> ParticleSystem {
    let mut scene = SceneGraph::new(8);
    for (x, z, renderer) in [(-0.5, 0.2, renderers[0]), (0.5, 0.8, renderers[1])] {
        let owner = add_mesh_emitter(&mut scene, [x, 0.0, z], mesh_emitter(1.0, 0.0));
        scene
            .insert_component(owner, centered_mesh_template())
            .unwrap();
        if let Some(json) = renderer {
            let renderer: ParticleRenderer3D = serde_json::from_str(json).unwrap();
            scene.insert_component(owner, renderer).unwrap();
        }
    }
    ParticleSystem::build(&scene, 8).unwrap()
}

fn mesh_sort_centers_x(system: &ParticleSystem) -> Vec<f32> {
    let mesh = single_mesh(
        mesh_particle_batches(system, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap(),
    );
    mesh_centers_x(&mesh)
}

#[test]
fn mesh_geometry_follows_emitter_sort_mode_fudge_and_mixed_renderers() {
    // Default `by_distance`: far first (bottom), near last.
    assert_eq!(
        mesh_sort_centers_x(&mesh_sort_system([None, None])),
        vec![75.0, 25.0]
    );

    // A positive sorting fudge pushes the near emitter behind the far one.
    assert_eq!(
        mesh_sort_centers_x(&mesh_sort_system([Some(r#"{"sorting_fudge":1.0}"#), None])),
        vec![25.0, 75.0]
    );

    // `sort_mode: none` keeps live-particle/index order regardless of depth.
    assert_eq!(
        mesh_sort_centers_x(&mesh_sort_system([
            Some(r#"{"sort_mode":"none"}"#),
            Some(r#"{"sort_mode":"none"}"#),
        ])),
        vec![25.0, 75.0]
    );

    // Mixed renderers sort globally by mode group: the by_distance emitter
    // paints first even though it is nearer.
    assert_eq!(
        mesh_sort_centers_x(&mesh_sort_system([None, Some(r#"{"sort_mode":"none"}"#)])),
        vec![25.0, 75.0]
    );
}

#[test]
fn mesh_geometry_is_none_without_mesh_particles() {
    let viewport = Vec2::new(100.0, 100.0);
    let mut scene = SceneGraph::new(4);
    add_mesh_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter(1.0, 0.0));
    let plain = ParticleSystem::build(&scene, 8).unwrap();
    assert!(!plain.has_mesh_particles());
    assert!(
        mesh_particle_batches(&plain, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );
    let empty = ParticleSystem::build(&SceneGraph::new(1), 8).unwrap();
    assert!(
        mesh_particle_batches(&empty, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn mesh_only_system_renders_its_triangle_batch() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = mesh_system(&[(MESH_ONLY, [0.0, 0.0, 0.5], true)]);
    assert!(system.has_mesh_particles());
    assert!(!system.has_textured_particles());
    assert!(
        particle_sprite_quads(&system, Mat4::IDENTITY, viewport).is_empty(),
        "mesh particles never become billboard quads"
    );
    let batches = particle_batches(&system, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(
        batches[0].texture, None,
        "mesh draws through the white fallback"
    );
    assert_eq!(batches[0].mesh.vertices().len(), 3);
    assert_eq!(batches[0].mesh.indices(), &[0, 1, 2]);
    let expected = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
    for (vertex, [x, y]) in batches[0].mesh.vertices().iter().zip(expected) {
        assert!(close(px(vertex)[0], x), "{vertex:?}");
        assert!(close(px(vertex)[1], y), "{vertex:?}");
        assert_eq!(vertex.position[2], 0.0);
        assert_eq!(vertex.uv, [0.0, 0.0]);
        assert_eq!(vertex.color, ParticleEmitter3D::default().color);
    }

    // A texture on a mesh-only emitter does not switch to the textured
    // billboard path: the same single `None` mesh batch is produced.
    let textured = mesh_system(&[(MESH_TEXTURED, [0.0, 0.0, 0.5], true)]);
    assert!(textured.has_mesh_particles());
    assert!(!textured.has_textured_particles());
    let textured_batches = particle_batches(&textured, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(textured_batches.len(), 1);
    assert_eq!(textured_batches[0].texture, None);
    assert_eq!(
        mesh_bits(&textured_batches[0].mesh),
        mesh_bits(&batches[0].mesh)
    );

    // Without the mesh component the same emitter is the old untextured
    // system: the legacy single billboard mesh, bit-identical to
    // `upload_ui_quads` over the old `billboards` helper.
    let plain = mesh_system(&[(MESH_ONLY, [0.0, 0.0, 0.5], false)]);
    assert!(!plain.has_mesh_particles());
    let legacy = legacy_ui_quad_mesh(
        &billboards(plain.particles(), Mat4::IDENTITY, viewport),
        viewport,
    );
    let plain_batches = particle_batches(&plain, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(plain_batches.len(), 1);
    assert_eq!(plain_batches[0].texture, None);
    assert_eq!(mesh_bits(&plain_batches[0].mesh), mesh_bits(&legacy));
    assert!(
        mesh_particle_batches(&plain, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn mesh_batch_paints_after_billboards_and_keeps_legacy_bits() {
    let viewport = Vec2::new(100.0, 100.0);
    let billboard_only = mesh_system(&[(DUST, [-0.5, 0.0, 0.5], false)]);
    let mixed = mesh_system(&[
        (DUST, [-0.5, 0.0, 0.5], false),
        (MESH_ONLY, [0.5, 0.0, 0.5], true),
    ]);
    assert!(mixed.has_mesh_particles());
    assert_eq!(mixed.len(), 2);
    assert!(!mixed.particle_is_mesh(0));
    assert!(mixed.particle_is_mesh(1));

    let legacy_quads = billboards(billboard_only.particles(), Mat4::IDENTITY, viewport);
    assert_eq!(legacy_quads.len(), 1);
    assert_eq!(
        particle_sprite_quads(&mixed, Mat4::IDENTITY, viewport),
        legacy_quads,
        "the mesh particle contributes no billboard quad"
    );
    let legacy_mesh = legacy_ui_quad_mesh(&legacy_quads, viewport);

    let batches = particle_batches(&mixed, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2, "billboard batch, then mesh batch");
    assert_eq!(batches[0].texture, None);
    assert_eq!(batches[0].mesh.vertices().len(), 4);
    assert_eq!(batches[0].mesh.indices().len(), 6);
    assert_eq!(
        mesh_bits(&batches[0].mesh),
        mesh_bits(&legacy_mesh),
        "the untextured billboard batch keeps the legacy geometry bit-for-bit"
    );
    assert_eq!(batches[1].texture, None);
    assert_eq!(batches[1].mesh.vertices().len(), 3);
    assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
    // Mesh emitter at x = 0.5: template 0.2 at size 1 -> screen 75..85.
    let expected = [[75.0, 50.0], [85.0, 50.0], [75.0, 40.0]];
    for (vertex, [x, y]) in batches[1].mesh.vertices().iter().zip(expected) {
        assert!(close(px(vertex)[0], x), "{vertex:?}");
        assert!(close(px(vertex)[1], y), "{vertex:?}");
    }

    // No mesh particles -> exactly the old single untextured batch.
    let old = particle_batches(&billboard_only, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(old.len(), 1);
    assert_eq!(mesh_bits(&old[0].mesh), mesh_bits(&legacy_mesh));
}

#[test]
fn mesh_batch_paints_after_trails_and_keeps_legacy_trail_bits() {
    let viewport = Vec2::new(100.0, 100.0);
    let mixed = stepped_mesh_system(&[(MESH_TRAIL, [0.0, 0.0, 0.0], true)], 3);
    assert!(mixed.has_mesh_particles());
    assert!(!mixed.has_textured_particles());
    assert!(!mixed.has_textured_trails());
    let trails = mixed.trail_strips();
    assert_eq!(trails.len(), 1);

    let legacy_trail_mesh = legacy_ui_quad_mesh(
        &particle_trail_quads(&trails, Mat4::IDENTITY, viewport),
        viewport,
    );
    let batches = particle_batches(&mixed, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2, "trail batch, then mesh batch");
    assert_eq!(batches[0].texture, None);
    assert_eq!(batches[0].mesh.vertices().len(), 3 * 4);
    assert_eq!(batches[0].mesh.indices().len(), 3 * 6);
    assert_eq!(
        mesh_bits(&batches[0].mesh),
        mesh_bits(&legacy_trail_mesh),
        "untextured trail geometry is unchanged by the mesh template"
    );
    assert_eq!(batches[1].texture, None);
    assert_eq!(batches[1].mesh.vertices().len(), 3);
    assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);

    // The mesh-less twin stays on the legacy single untextured batch;
    // its trail prefix keeps the same bytes as the mesh system's trail
    // batch (the mesh template does not change trail simulation).
    let plain = stepped_mesh_system(&[(MESH_TRAIL, [0.0, 0.0, 0.0], false)], 3);
    assert!(!plain.has_mesh_particles());
    let plain_trails = plain.trail_strips();
    let old = particle_batches(&plain, &plain_trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].mesh.vertices().len(), 3 * 4 + 4);
    assert_eq!(
        mesh_bits(&old[0].mesh).0[..3 * 4],
        mesh_bits(&batches[0].mesh).0[..3 * 4]
    );
}

#[test]
fn mesh_batch_paints_after_textured_trail_batches() {
    let viewport = Vec2::new(100.0, 100.0);
    let system = stepped_mesh_system(&[(MESH_TEXTURED_TRAIL, [0.0, 0.0, 0.0], true)], 3);
    assert!(system.has_mesh_particles());
    assert!(system.has_textured_trails());
    assert!(!system.has_textured_particles());

    let trails = system.trail_strips();
    let batches = particle_batches(&system, &trails, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 2, "textured trail batch, then mesh");
    assert_eq!(batches[0].texture.as_deref(), Some("fx/trail"));
    assert_eq!(batches[0].mesh.vertices().len(), 3 * 4);
    assert_eq!(batches[1].texture, None);
    assert_eq!(batches[1].mesh.vertices().len(), 3);
    assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
    // After 3 × 0.5 s at +X 0.2 u/s: particle at x = 0.3 -> screen 65..75.
    let expected = [[65.0, 50.0], [75.0, 50.0], [65.0, 40.0]];
    for (vertex, [x, y]) in batches[1].mesh.vertices().iter().zip(expected) {
        assert!(close(px(vertex)[0], x), "{vertex:?}");
        assert!(close(px(vertex)[1], y), "{vertex:?}");
        assert_eq!(vertex.uv, [0.0, 0.0]);
    }
}

#[test]
fn textured_mesh_maps_template_uvs_per_vertex_and_keys_the_batch() {
    let viewport = Vec2::new(100.0, 100.0);
    let mut scene = SceneGraph::new(4);
    let mut mesh_emitter = mesh_emitter(1.0, std::f32::consts::FRAC_PI_2);
    mesh_emitter.texture = Some("fx/mesh".into());
    let owner = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter);
    scene.insert_component(owner, uv_mesh_template()).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.has_mesh_particles());
    assert!(
        !system.has_textured_particles(),
        "a mesh texture does not switch on the billboard path"
    );

    let batches = mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/mesh"));
    let mesh = &batches[0].mesh;
    // The +90° rotation moves the corners, but template UVs stay in
    // vertex order (the particle transform never edits UVs).
    let expected_positions = [[50.0, 50.0], [50.0, 40.0], [40.0, 50.0]];
    let expected_uvs = [[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]];
    for ((vertex, [x, y]), uv) in mesh
        .vertices()
        .iter()
        .zip(expected_positions)
        .zip(expected_uvs)
    {
        assert!(close(px(vertex)[0], x), "{vertex:?}");
        assert!(close(px(vertex)[1], y), "{vertex:?}");
        assert_eq!(vertex.uv, uv);
        assert_eq!(vertex.color, ParticleEmitter3D::default().color);
    }
    assert_eq!(mesh.indices(), &[0, 1, 2]);

    let overlay = particle_batches(&system, &[], Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(overlay.len(), 1);
    assert_eq!(overlay[0].texture.as_deref(), Some("fx/mesh"));
    assert_eq!(mesh_bits(&overlay[0].mesh), mesh_bits(mesh));
    assert!(
        textured_batches(&system, Mat4::IDENTITY, viewport)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        particle_preload_keys(&scene, &system)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/mesh".to_owned()]
    );
}

#[test]
fn textured_mesh_coalesces_contiguous_runs_and_follows_sort_order() {
    let viewport = Vec2::new(100.0, 100.0);
    // Far -> near order is index 2 (fx/a, x = 0.5), index 1 (fx/b, x = 0),
    // index 0 (fx/a, x = -0.5): the fx/a runs are not adjacent.
    let build = |renderers: [Option<&str>; 3]| {
        let mut scene = SceneGraph::new(8);
        for (index, (texture, x, z)) in
            [("fx/a", -0.5, 0.2), ("fx/b", 0.0, 0.5), ("fx/a", 0.5, 0.8)]
                .into_iter()
                .enumerate()
        {
            let mut mesh_emitter = mesh_emitter(1.0, 0.0);
            mesh_emitter.texture = Some(texture.into());
            let owner = add_mesh_emitter(&mut scene, [x, 0.0, z], mesh_emitter);
            scene.insert_component(owner, uv_mesh_template()).unwrap();
            if let Some(json) = renderers[index] {
                let renderer: ParticleRenderer3D = serde_json::from_str(json).unwrap();
                scene.insert_component(owner, renderer).unwrap();
            }
        }
        ParticleSystem::build(&scene, 8).unwrap()
    };

    let system = build([None, None, None]);
    let batches = mesh_particle_batches(&system, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.texture.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("fx/a"), Some("fx/b"), Some("fx/a")]
    );
    let first_x = |batch: &TexturedMesh| px(&batch.mesh.vertices()[0])[0];
    assert!(close(first_x(&batches[0]), 75.0));
    assert!(close(first_x(&batches[1]), 50.0));
    assert!(close(first_x(&batches[2]), 25.0));
    for batch in &batches {
        assert_eq!(batch.mesh.vertices().len(), 3);
        assert_eq!(batch.mesh.indices(), &[0, 1, 2]);
    }

    // Two adjacent same-texture particles coalesce into one sorted run.
    let mut scene = SceneGraph::new(4);
    for (x, z) in [(0.5, 0.8), (-0.5, 0.2)] {
        let mut mesh_emitter = mesh_emitter(1.0, 0.0);
        mesh_emitter.texture = Some("fx/shared".into());
        let owner = add_mesh_emitter(&mut scene, [x, 0.0, z], mesh_emitter);
        scene.insert_component(owner, uv_mesh_template()).unwrap();
    }
    let shared = ParticleSystem::build(&scene, 8).unwrap();
    let batches = mesh_particle_batches(&shared, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/shared"));
    assert_eq!(batches[0].mesh.vertices().len(), 6);
    assert!(close(px(&batches[0].mesh.vertices()[0])[0], 75.0));
    assert!(close(px(&batches[0].mesh.vertices()[3])[0], 25.0));

    // The mesh sort is shared with billboards: `sort_mode: none` keeps
    // emission order and therefore reorders the texture runs.
    let sort_case = |renderer: Option<&str>| {
        let mut scene = SceneGraph::new(4);
        for (texture, x, z) in [("fx/near-b", -0.5, 0.2), ("fx/far-a", 0.5, 0.8)] {
            let mut mesh_emitter = mesh_emitter(1.0, 0.0);
            mesh_emitter.texture = Some(texture.into());
            let owner = add_mesh_emitter(&mut scene, [x, 0.0, z], mesh_emitter);
            scene.insert_component(owner, uv_mesh_template()).unwrap();
            if let Some(json) = renderer {
                let renderer: ParticleRenderer3D = serde_json::from_str(json).unwrap();
                scene.insert_component(owner, renderer).unwrap();
            }
        }
        ParticleSystem::build(&scene, 8).unwrap()
    };
    let textures = |system: &ParticleSystem| {
        mesh_particle_batches(system, Mat4::IDENTITY, viewport)
            .unwrap()
            .into_iter()
            .map(|batch| batch.texture.unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        textures(&sort_case(None)),
        vec!["fx/far-a", "fx/near-b"],
        "default by_distance paints the far emitter first"
    );
    assert_eq!(
        textures(&sort_case(Some(r#"{"sort_mode":"none"}"#))),
        vec!["fx/near-b", "fx/far-a"],
        "sort_mode: none keeps index order for textured mesh runs"
    );
}

#[test]
fn textured_mesh_keeps_legacy_uvs_without_uvs_or_texture_and_ignores_sheet() {
    let viewport = Vec2::new(100.0, 100.0);
    let build = |texture: Option<&str>, uvs: bool, sheet: bool| {
        let mut scene = SceneGraph::new(4);
        let mut mesh_emitter = mesh_emitter(1.0, 0.0);
        mesh_emitter.texture = texture.map(str::to_owned);
        if sheet {
            mesh_emitter.texture_sheet =
                Some(serde_json::from_str(r#"{"tiles_x":2,"tiles_y":2,"frame_count":4}"#).unwrap());
        }
        let owner = add_mesh_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter);
        let authored = if uvs {
            uv_mesh_template()
        } else {
            mesh_template()
        };
        scene.insert_component(owner, authored).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        (scene, system)
    };

    let (_, plain) = build(None, false, false);
    let plain_batches = mesh_particle_batches(&plain, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(plain_batches.len(), 1);
    assert_eq!(plain_batches[0].texture, None);
    let plain_bits = mesh_bits(&plain_batches[0].mesh);
    assert!(
        plain_batches[0]
            .mesh
            .vertices()
            .iter()
            .all(|vertex| vertex.uv == [0.0, 0.0])
    );

    // Emitter texture without template uvs: texture ignored, legacy exact.
    let (_, texture_only) = build(Some("fx/ignored"), false, false);
    let texture_only_batches =
        mesh_particle_batches(&texture_only, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(texture_only_batches.len(), 1);
    assert_eq!(texture_only_batches[0].texture, None);
    assert_eq!(mesh_bits(&texture_only_batches[0].mesh), plain_bits);

    // Template uvs without an emitter texture: still legacy exact.
    let (_, uvs_only) = build(None, true, false);
    let uvs_only_batches = mesh_particle_batches(&uvs_only, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(uvs_only_batches.len(), 1);
    assert_eq!(uvs_only_batches[0].texture, None);
    assert_eq!(mesh_bits(&uvs_only_batches[0].mesh), plain_bits);

    // Texture + texture_sheet + template uvs: template UVs are final (no
    // sprite-sheet frame rectangle is applied); the billboard frame differs.
    let (_, sheeted) = build(Some("fx/sheet"), true, true);
    assert_ne!(sheeted.sprite_frame(0).unwrap(), [0.0, 0.0, 1.0, 1.0]);
    let sheeted_batches = mesh_particle_batches(&sheeted, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(sheeted_batches.len(), 1);
    assert_eq!(sheeted_batches[0].texture.as_deref(), Some("fx/sheet"));
    for (vertex, uv) in
        sheeted_batches[0]
            .mesh
            .vertices()
            .iter()
            .zip([[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]])
    {
        assert_eq!(vertex.uv, uv, "template UVs take precedence over the sheet");
    }

    // A missing texture key stays on the batch (preloaded as an authored
    // key) and the composed display resolves unknown keys to the white
    // fallback while keeping the template UVs and tint.
    let (missing_scene, missing) = build(Some("fx/missing"), true, false);
    assert!(particle_preload_keys(&missing_scene, &missing).contains("fx/missing"));
    let missing_batches = mesh_particle_batches(&missing, Mat4::IDENTITY, viewport).unwrap();
    assert_eq!(missing_batches.len(), 1);
    assert_eq!(missing_batches[0].texture.as_deref(), Some("fx/missing"));
    assert_eq!(missing_batches[0].mesh.vertices()[0].uv, [0.25, 0.5]);
    assert_eq!(
        missing_batches[0].mesh.vertices()[0].color,
        ParticleEmitter3D::default().color
    );
}

#[test]
fn textured_batches_skip_mesh_particles_and_keep_the_mesh_batch_last() {
    let mut scene = SceneGraph::new(8);
    let mut billboard_emitter = mesh_emitter(1.0, 0.0);
    billboard_emitter.texture = Some("fx/billboard".into());
    add_mesh_emitter(&mut scene, [-0.5, 0.0, 0.5], billboard_emitter);
    let mut on_mesh = mesh_emitter(1.0, 0.0);
    on_mesh.texture = Some("fx/mesh".into());
    let mesh_owner = add_mesh_emitter(&mut scene, [0.5, 0.0, 0.5], on_mesh);
    scene.insert_component(mesh_owner, mesh_template()).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.has_textured_particles());

    let textured = textured_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
    assert_eq!(textured.len(), 1);
    assert_eq!(textured[0].texture.as_deref(), Some("fx/billboard"));
    assert_eq!(textured[0].mesh.vertices().len(), 4);
    assert_eq!(textured[0].mesh.indices().len(), 6);

    let batches = particle_batches(&system, &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].texture.as_deref(), Some("fx/billboard"));
    assert!(batches[1].texture.is_none());
    assert_eq!(batches[1].mesh.vertices().len(), 3);
    assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);

    // A texture on a mesh-only emitter does not switch the host to the
    // textured billboard path (no billboard is ever produced for it).
    let mut mesh_only_scene = SceneGraph::new(4);
    let mut textured_mesh = mesh_emitter(1.0, 0.0);
    textured_mesh.texture = Some("fx/mesh-only".into());
    let owner = add_mesh_emitter(&mut mesh_only_scene, [0.0, 0.0, 0.5], textured_mesh);
    mesh_only_scene
        .insert_component(owner, mesh_template())
        .unwrap();
    let mesh_only = ParticleSystem::build(&mesh_only_scene, 8).unwrap();
    assert!(mesh_only.has_mesh_particles());
    assert!(!mesh_only.has_textured_particles());
    assert!(
        textured_batches(&mesh_only, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .is_empty()
    );
    let mesh_only_batches =
        particle_batches(&mesh_only, &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
    assert_eq!(mesh_only_batches.len(), 1);
    assert!(mesh_only_batches[0].texture.is_none());
    assert_eq!(mesh_only_batches[0].mesh.vertices().len(), 3);
}
