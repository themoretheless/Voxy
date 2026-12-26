//! Clip-space sprite meshes, render modes and ribbons.
use super::*;
use voxy_gameplay::ParticleTrailVertex3D;

/// Untextured overlay of plain particles with the default renderer.
fn build_mesh(
    particles: &[Particle3D],
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, PresentationError> {
    let sprites: Vec<_> = particles
        .iter()
        .filter_map(|particle| {
            let renderer = ParticleRenderer3D::default();
            billboard_for(particle, renderer, view_projection, viewport)
        })
        .map(|(_, quad)| quad)
        .collect();
    Ok(untextured_mesh(&sprites, trails, view_projection, viewport)?.map(|draw| draw.mesh))
}

fn particle() -> voxy_gameplay::Particle3D {
    voxy_gameplay::Particle3D {
        position: [0.0, 0.0, 0.5],
        velocity: [0.0; 3],
        age: 0.0,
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

fn vertex(position: [f32; 3], color: [f32; 4], width: f32) -> ParticleTrailVertex3D {
    ParticleTrailVertex3D {
        position,
        color,
        width,
    }
}

fn logical(vertex: &voxy_render::SceneVertex, viewport: Vec2) -> Vec2 {
    Vec2::new(
        (vertex.position[0] * 0.5 + 0.5) * viewport.x,
        (0.5 - vertex.position[1] * 0.5) * viewport.y,
    )
}

fn textured_system(emitters: &[(f32, &str)]) -> ParticleSystem {
    let mut scene = voxy_scene::SceneGraph::new(8);
    for (z, json) in emitters {
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
        let owner = scene
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: glam::Vec3::new(0.0, 0.0, *z),
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
    }
    ParticleSystem::build(&scene, 64).unwrap()
}

fn uv_range(vertices: &[voxy_render::SceneVertex]) -> [f32; 4] {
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

const SPARK: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
    "color":[1.0,0.5,0.25,1.0],"size":10.0,"initial_burst":1,
    "texture":"fx/spark","texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4}}"#;

const DUST: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
    "color":[1.0,1.0,1.0,1.0],"size":10.0,"initial_burst":1}"#;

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

fn render_mode_renderer(json: &str) -> voxy_gameplay::ParticleRenderer3D {
    serde_json::from_str(json).unwrap()
}

fn render_mode_vp(top_down: bool) -> Mat4 {
    use glam::camera::rh::{proj::directx, view::look_at_mat4};
    let view = if top_down {
        look_at_mat4(
            glam::Vec3::new(0.0, 5.0, 0.0),
            glam::Vec3::ZERO,
            glam::Vec3::new(0.0, 0.0, -1.0),
        )
    } else {
        look_at_mat4(
            glam::Vec3::new(0.0, 0.0, 5.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        )
    };
    directx::perspective(55_f32.to_radians(), 1.0, 0.1, 100.0) * view
}

fn render_mode_system(renderers: &[Option<&str>]) -> ParticleSystem {
    let mut scene = voxy_scene::SceneGraph::new(8);
    for (index, renderer) in renderers.iter().enumerate() {
        let owner = scene
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: glam::Vec3::new((index as f32 - 1.0) * 1.5, 0.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
                "gravity":0.0,"size":10.0,"initial_burst":1}"#,
        )
        .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        if let Some(json) = renderer {
            scene
                .insert_component(owner, render_mode_renderer(json))
                .unwrap();
        }
    }
    ParticleSystem::build(&scene, 64).unwrap()
}

#[test]
fn particle_mesh_projects_screen_quads() {
    let particle = particle();
    let mesh = build_mesh(&[particle], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
        .unwrap()
        .unwrap();
    assert_eq!(mesh.vertices().len(), 4);
    assert_eq!(mesh.indices().len(), 6);
    let offscreen = voxy_gameplay::Particle3D {
        position: [2.0, 0.0, 0.5],
        ..particle
    };
    assert!(
        build_mesh(&[offscreen], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .is_none()
    );
}

#[test]
fn particle_mesh_rotates_billboards_around_their_center() {
    let particle = voxy_gameplay::Particle3D {
        rotation: std::f32::consts::FRAC_PI_2,
        ..particle()
    };
    let mesh = build_mesh(&[particle], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
        .unwrap()
        .unwrap();
    let first = mesh.vertices()[0].position;
    assert!((first[0] - 0.1).abs() < 1e-6);
    assert!((first[1] + 0.1).abs() < 1e-6);
    let center: Vec2 = mesh.vertices().iter().fold(Vec2::ZERO, |sum, vertex| {
        sum + Vec2::new(vertex.position[0], vertex.position[1])
    }) / 4.0;
    assert!(center.length() < 1e-6);
    let unrotated = voxy_gameplay::Particle3D {
        rotation: 0.0,
        ..particle
    };
    let legacy = build_mesh(&[unrotated], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
        .unwrap()
        .unwrap();
    assert!((legacy.vertices()[0].position[0] + 0.1).abs() < 1e-6);
    assert!((legacy.vertices()[0].position[1] + 0.1).abs() < 1e-6);
}

#[test]
fn particle_trails_project_tapered_quads_behind_sprites() {
    let viewport = Vec2::new(100.0, 100.0);
    let strip = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
            vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
        ],
    };
    let particle = voxy_gameplay::Particle3D {
        size: 2.0,
        end_size: 2.0,
        ..particle()
    };
    let mesh = build_mesh(&[particle], &[strip], Mat4::IDENTITY, viewport)
        .unwrap()
        .unwrap();
    assert_eq!(mesh.vertices().len(), 8, "trail quad plus sprite quad");
    assert_eq!(mesh.indices().len(), 12);
    assert!(
        mesh.indices()[..6].iter().all(|index| *index < 4),
        "trail quad is drawn before the sprite"
    );
    // The trail spans x -0.5..0.5 with a mean width of 2 logical pixels and
    // the average of the two endpoint colors.
    for vertex in &mesh.vertices()[..4] {
        let point = logical(vertex, viewport);
        assert!((point.x - 50.0).abs() <= 25.0 + 1e-3);
        assert!((point.y - 50.0).abs() <= 1.0 + 1e-3);
        assert_eq!(vertex.color, [0.5, 0.0, 0.5, 0.5]);
    }
    let center: Vec2 = mesh.vertices()[..4]
        .iter()
        .fold(Vec2::ZERO, |sum, vertex| sum + logical(vertex, viewport))
        / 4.0;
    assert!(center.distance(Vec2::new(50.0, 50.0)) < 1e-4);
    // The sprite still covers its own 2x2 logical-pixel quad on top.
    for vertex in &mesh.vertices()[4..] {
        assert!((logical(vertex, viewport) - center).length() <= 2.0);
    }
}

#[test]
fn particle_trail_quads_follow_diagonal_direction_and_cull_offscreen() {
    let viewport = Vec2::new(100.0, 100.0);
    // Screen points: tail (40, 50) -> head (50, 40), i.e. up-and-right.
    let strip = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.2, 0.0, 0.5], [1.0; 4], 2.0),
            vertex([0.0, 0.2, 0.5], [1.0; 4], 2.0),
        ],
    };
    let mesh = build_mesh(&[], std::slice::from_ref(&strip), Mat4::IDENTITY, viewport)
        .unwrap()
        .unwrap();
    assert_eq!(mesh.vertices().len(), 4);
    let center: Vec2 = mesh
        .vertices()
        .iter()
        .fold(Vec2::ZERO, |sum, vertex| sum + logical(vertex, viewport))
        / 4.0;
    assert!(center.distance(Vec2::new(45.0, 45.0)) < 1e-3);
    let direction = Vec2::new(1.0, -1.0).normalize();
    let farthest = mesh
        .vertices()
        .iter()
        .map(|vertex| (logical(vertex, viewport) - center).dot(direction))
        .fold(0.0_f32, f32::max);
    // Half the diagonal span; the rotated width axis is perpendicular.
    let expected = (200.0_f32).sqrt() * 0.5;
    assert!((farthest - expected).abs() < 1e-2);

    let offscreen = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([2.0, 0.0, 0.5], [1.0; 4], 2.0),
            vertex([3.0, 0.0, 0.5], [1.0; 4], 2.0),
        ],
    };
    assert!(
        build_mesh(&[], &[offscreen], Mat4::IDENTITY, viewport)
            .unwrap()
            .is_none()
    );
    let behind = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([0.0, 0.0, -1.0], [1.0; 4], 2.0),
            vertex([0.0, 0.0, -2.0], [1.0; 4], 2.0),
        ],
    };
    assert!(
        build_mesh(&[], &[behind], Mat4::IDENTITY, viewport)
            .unwrap()
            .is_none()
    );
    // Degenerate zero-width and single-point strips produce no geometry.
    let zero = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.5, 0.0, 0.5], [1.0; 4], 0.0),
            vertex([0.5, 0.0, 0.5], [1.0; 4], 0.0),
        ],
    };
    let single = ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0)],
    };
    assert!(
        build_mesh(&[], &[zero, single], Mat4::IDENTITY, viewport)
            .unwrap()
            .is_none()
    );
}

#[test]
fn textured_batches_keep_the_legacy_path_and_coalesce_texture_runs() {
    // Untextured systems keep the legacy build_mesh path: no texture
    // batches, bit-for-bit old geometry.
    let plain = textured_system(&[(0.5, DUST)]);
    assert!(!plain.has_textured_particles());
    assert!(
        textured_batches(&plain, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .is_empty()
    );
    let legacy = build_mesh(
        plain.particles(),
        &[],
        Mat4::IDENTITY,
        Vec2::new(100.0, 100.0),
    )
    .unwrap()
    .unwrap();
    assert_eq!(legacy.vertices().len(), 4);

    // Mixed depths: far untextured (None texture, full UV) then near spark.
    let mixed = textured_system(&[(0.2, SPARK), (0.8, DUST)]);
    let batches = textured_batches(&mixed, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].texture, None);
    assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
    assert_eq!(uv_range(batches[0].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);

    // Two particles on one textured emitter share a run and each carries
    // the sprite frame selected for its own random-start key.
    let shared = textured_system(&[(
        0.5,
        r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
            "initial_burst":8,"texture":"fx/spark",
            "texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4,
                             "random_start":true}}"#,
    )]);
    let batches = textured_batches(&shared, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].mesh.vertices().len(), 8 * 4);
    let mut distinct_cells = std::collections::BTreeSet::new();
    for index in 0..shared.len() {
        let frame = shared.sprite_frame(index).unwrap();
        let range = uv_range(&batches[0].mesh.vertices()[index * 4..index * 4 + 4]);
        for (actual, expected) in range.into_iter().zip(frame) {
            assert!((actual - expected).abs() < 1e-6);
        }
        distinct_cells.insert([frame[0].to_bits(), frame[1].to_bits()]);
    }
    assert!(distinct_cells.len() > 1);
    assert_eq!(
        particle_texture_keys(&shared)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/spark".to_owned()]
    );
}

#[test]
fn particle_texture_keys_preload_before_the_first_spawn() {
    let emitter: voxy_gameplay::ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/preload"}"#)
            .unwrap();
    let mut scene = voxy_scene::SceneGraph::new(1);
    let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let system = ParticleSystem::build(&scene, 8).unwrap();
    assert!(system.is_empty());
    assert_eq!(
        particle_texture_keys(&system)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/preload".to_owned()]
    );
}

#[test]
fn particle_quads_cover_every_render_mode_and_cull_corners() {
    let viewport = Vec2::new(100.0, 100.0);
    let mut moving = particle();
    moving.position = [0.0, 0.0, 0.0];
    moving.velocity = [1.0, 0.0, 0.0];
    moving.rotation = 0.5;

    let billboard = billboard_for(
        &moving,
        voxy_gameplay::ParticleRenderer3D::default(),
        Mat4::IDENTITY,
        viewport,
    )
    .unwrap();
    assert_eq!(billboard.1.rect, [45.0, 45.0, 10.0, 10.0]);
    assert_eq!(billboard.1.rotation, 0.5);

    // Identity projection: +X velocity stretches along screen +X to
    // size * length_scale * speed = 10 * 2 * 1 = 20 px, width stays 10.
    let stretched = billboard_for(
        &moving,
        render_mode_renderer(r#"{"render_mode":"stretched_billboard"}"#),
        Mat4::IDENTITY,
        viewport,
    )
    .unwrap();
    assert_eq!(stretched.1.rect, [40.0, 45.0, 20.0, 10.0]);
    // Velocity direction (0) plus the particle's own rotation (0.5).
    assert_eq!(stretched.1.rotation, 0.5);

    // Vertical: front camera, upright 10 px quad; a rolled view would
    // rotate it, matched by the shared geometry tests.
    let vertical = billboard_for(
        &moving,
        render_mode_renderer(r#"{"render_mode":"vertical_billboard"}"#),
        render_mode_vp(false),
        viewport,
    )
    .unwrap();
    for (actual, expected) in vertical.1.rect.iter().zip([45.0, 45.0, 10.0, 10.0]) {
        assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
    }
    assert!(vertical.1.rotation.abs() < 1e-4);

    // Horizontal: top-down camera, the XZ plane becomes a 10 px square;
    // camera_scale doubles its projected edge length.
    let horizontal = billboard_for(
        &moving,
        render_mode_renderer(r#"{"render_mode":"horizontal_billboard"}"#),
        render_mode_vp(true),
        viewport,
    )
    .unwrap();
    for (actual, expected) in horizontal.1.rect.iter().zip([45.0, 45.0, 10.0, 10.0]) {
        assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
    }
    let scaled = billboard_for(
        &moving,
        render_mode_renderer(r#"{"render_mode":"horizontal_billboard","camera_scale":2.0}"#),
        render_mode_vp(true),
        viewport,
    )
    .unwrap();
    assert!((scaled.1.rect[2] - 20.0).abs() < 1e-3);
    assert!((scaled.1.rect[3] - 20.0).abs() < 1e-3);

    // The XZ plane is edge-on from the front camera, and a particle
    // behind the camera is culled outright.
    assert!(
        billboard_for(
            &moving,
            render_mode_renderer(r#"{"render_mode":"horizontal_billboard"}"#),
            render_mode_vp(false),
            viewport,
        )
        .is_none()
    );
    let mut behind = moving;
    behind.position = [0.0, 0.0, 6.0];
    assert!(
        billboard_for(
            &behind,
            render_mode_renderer(r#"{"render_mode":"vertical_billboard"}"#),
            render_mode_vp(false),
            viewport,
        )
        .is_none()
    );
}

#[test]
fn overlay_batches_follow_per_particle_render_modes_and_keep_billboard_parity() {
    let viewport = Vec2::new(100.0, 100.0);
    let vp = render_mode_vp(false);
    let system = render_mode_system(&[
        None,
        Some(r#"{"render_mode":"stretched_billboard"}"#),
        Some(r#"{"render_mode":"vertical_billboard"}"#),
    ]);
    assert_eq!(system.len(), 3);
    let batches = particle_batches(&system, &[], vp, viewport).unwrap();
    assert_eq!(batches.len(), 1);
    assert!(batches[0].texture.is_none());
    let vertices = batches[0].mesh.vertices();
    assert_eq!(vertices.len(), 12);
    // Same depth, so painter order is particle order: billboard (x=-1.5),
    // stretched (x=0), vertical (x=1.5). Convert clip x back to logical px.
    let span = |range: std::ops::Range<usize>| {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for vertex in &vertices[range] {
            let x = (vertex.position[0] * 0.5 + 0.5) * viewport.x;
            min = min.min(x);
            max = max.max(x);
        }
        (min, max)
    };
    let billboard = span(0..4);
    assert!(
        (billboard.1 - billboard.0 - 10.0).abs() < 0.05,
        "{billboard:?}"
    );
    let stretched = span(4..8);
    assert!(
        (stretched.1 - stretched.0 - 20.0).abs() < 0.05,
        "{stretched:?}"
    );
    let vertical = span(8..12);
    assert!(
        (vertical.1 - vertical.0 - 10.0).abs() < 0.05,
        "{vertical:?}"
    );
    assert!(billboard.1 < stretched.0 && stretched.1 < vertical.0);

    // An explicit all-default renderer keeps the legacy untextured mesh
    // bit-for-bit (vertex words and index buffer).
    let plain = render_mode_system(&[None, None]);
    let explicit = render_mode_system(&[Some("{}"), Some("{}")]);
    let plain_mesh = particle_batches(&plain, &[], vp, viewport).unwrap();
    let explicit_mesh = particle_batches(&explicit, &[], vp, viewport).unwrap();
    assert_eq!(
        mesh_bits(&plain_mesh[0].mesh),
        mesh_bits(&explicit_mesh[0].mesh)
    );
    let legacy = build_mesh(plain.particles(), &[], vp, viewport)
        .unwrap()
        .unwrap();
    assert_eq!(mesh_bits(&plain_mesh[0].mesh), mesh_bits(&legacy));
}

#[test]
fn particle_trail_quads_project_tapered_rotated_ribbons() {
    let vertex = |position, color, width| voxy_gameplay::ParticleTrailVertex3D {
        position,
        color,
        width,
    };
    let strip = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
            vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
        ],
    };
    let quads = particle_trail_quads(&[strip], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 1);
    for (actual, expected) in quads[0].rect.iter().zip([25.0, 49.0, 50.0, 2.0]) {
        assert!((actual - expected).abs() < 1.0e-4, "{actual} vs {expected}");
    }
    assert_eq!(quads[0].color, [0.5, 0.0, 0.5, 0.5]);
    assert_eq!(quads[0].rotation, 0.0);

    // Screen points (40, 50) -> (50, 40): up-and-right is a positive angle
    // in the sprite's clip-space (y up) rotation convention.
    let diagonal = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.2, 0.0, 0.5], [1.0; 4], 2.0),
            vertex([0.0, 0.2, 0.5], [1.0; 4], 2.0),
        ],
    };
    let quads = particle_trail_quads(&[diagonal], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 1);
    assert!((quads[0].rotation - std::f32::consts::FRAC_PI_4).abs() < 1.0e-5);
    assert!((quads[0].rect[0] - (45.0 - 200.0_f32.sqrt() * 0.5)).abs() < 1.0e-4);
    assert!((quads[0].rect[1] - (45.0 - 1.0)).abs() < 1.0e-4);
}

#[test]
fn particle_trail_quads_sort_far_to_near_and_cull_offscreen() {
    let vertex = |position, color, width| voxy_gameplay::ParticleTrailVertex3D {
        position,
        color,
        width,
    };
    let strip = |z: f32, half_x: f32| voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-half_x, 0.0, z], [1.0; 4], 2.0),
            vertex([half_x, 0.0, z], [1.0; 4], 2.0),
        ],
    };
    let quads = particle_trail_quads(
        &[strip(0.2, 0.5), strip(0.8, 0.25)],
        Mat4::IDENTITY,
        Vec2::new(100.0, 100.0),
    );
    assert_eq!(quads.len(), 2);
    assert!(quads[0].rect[2] < quads[1].rect[2], "far strip is first");
    assert!((quads[0].rect[2] - 25.0).abs() < 1.0e-4);
    assert!((quads[1].rect[2] - 50.0).abs() < 1.0e-4);

    let offscreen = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([2.0, 0.0, 0.5], [1.0; 4], 2.0),
            vertex([3.0, 0.0, 0.5], [1.0; 4], 2.0),
        ],
    };
    let behind = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([0.0, 0.0, -1.0], [1.0; 4], 2.0),
            vertex([0.0, 0.0, -2.0], [1.0; 4], 2.0),
        ],
    };
    let zero_width = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.5, 0.0, 0.5], [1.0; 4], 0.0),
            vertex([0.5, 0.0, 0.5], [1.0; 4], 0.0),
        ],
    };
    let single = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0)],
    };
    assert!(
        particle_trail_quads(
            &[offscreen, behind, zero_width, single],
            Mat4::IDENTITY,
            Vec2::new(100.0, 100.0),
        )
        .is_empty()
    );
}

#[test]
fn particle_trail_quads_keep_the_legacy_untextured_bits() {
    let vertex = |position, color, width| voxy_gameplay::ParticleTrailVertex3D {
        position,
        color,
        width,
    };
    // Horizontal strip: screen (25, 50) -> (75, 50), mean width 2, averaged
    // endpoint colour and average depth 0.5. These are the exact bit values
    // the pre-shared legacy implementation produced.
    let strip = voxy_gameplay::ParticleTrailStrip3D {
        particle_index: 0,
        points: vec![
            vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
            vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
        ],
    };
    let quads = particle_trail_quads(&[strip], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
    assert_eq!(quads.len(), 1);
    assert_eq!(
        quads[0].rect.map(f32::to_bits),
        [25.0_f32, 49.0, 50.0, 2.0].map(f32::to_bits)
    );
    assert_eq!(
        quads[0].color.map(f32::to_bits),
        [0.5_f32, 0.0, 0.5, 0.5].map(f32::to_bits)
    );
    // The legacy vertical sign flip yields -0.0 for a horizontal ribbon.
    assert_eq!(quads[0].rotation.to_bits(), (-0.0_f32).to_bits());
}
