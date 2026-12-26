use super::{SchemaEntry, entry};
use crate::ModelAnimationGraph;
use voxy_animation::{StateDocument, StateMachineDocument};
use voxy_gameplay::{
    ActiveCamera, Decal3D, NavBoundsElement, NavGroupElement, NavLinkElement, ParticleEmitter3D,
    SceneGroup, SceneStreamViewer, SceneStreamZone, SceneSwitch, SecondaryCamera, Sprite2D,
    SpriteAnimation2D, SpriteFrame2D, Tile2D, TileMap2D, TriggerDecal3D, VoxelCell, VoxelEdit,
};

#[expect(
    clippy::too_many_lines,
    reason = "one built-in catalog function lists scene, navigation, effects and sprite schemas"
)]
pub(super) fn entries() -> Vec<SchemaEntry> {
    let graph = ModelAnimationGraph::new(StateMachineDocument {
        entry: Some(0),
        states: vec![StateDocument {
            name: "Idle".into(),
            node: 0,
            position: None,
        }],
        transitions: vec![],
    })
    .expect("single state graph");
    let mut output = vec![
        entry(
            ModelAnimationGraph::CODEC,
            "editor",
            "Clip graph with an entry state and named live parameters. Requires an animated model.",
            &graph,
        ),
        entry(
            "game.active-camera.v1",
            "gameplay",
            "Primary follow-camera marker. Serialized as null.",
            &ActiveCamera,
        ),
        entry(
            "game.secondary-camera.v1",
            "gameplay",
            "Secondary split-screen follow-camera marker. Serialized as null.",
            &SecondaryCamera,
        ),
        entry(
            "game.group.v1",
            "gameplay",
            "Named scene group for activation switches.",
            &SceneGroup("detail".into()),
        ),
        entry(
            "game.switch.v1",
            "gameplay",
            "Group activation from a trigger or voxy.scene.switch button.",
            &SceneSwitch {
                actor: None,
                enable: vec!["detail".into()],
                disable: Vec::new(),
            },
        ),
        entry(
            "game.scene-stream-viewer.v1",
            "gameplay",
            "Marker on the scene node whose world position drives streamed groups.",
            &SceneStreamViewer,
        ),
        entry(
            "game.scene-stream-zone.v1",
            "gameplay",
            "Radius around this node that loads a scene group within load_distance and releases it beyond unload_distance.",
            &SceneStreamZone {
                group: "detail".into(),
                load_distance: 16.,
                unload_distance: 24.,
            },
        ),
        entry(
            "game.voxel-cell.v1",
            "voxel",
            "Editable cell marker on a world-aligned block.",
            &VoxelCell {},
        ),
        entry(
            "game.voxel-edit.v1",
            "voxel",
            "Toggle authored cells in an inclusive region through voxy.voxel.edit.",
            &VoxelEdit {
                min: [0; 3],
                max: [0; 3],
                filled: false,
            },
        ),
        entry(
            "game.nav-link.v1",
            "navigation",
            "Authored grid off-mesh link between world-space from/to endpoints (cost 1..1e6, optional bidirectional). Optional width 0..100 m (validated metadata; grid links are exact cell pairs), optional active NavAreaElement name `area` whose cost multiplies link traversal cost (clamped to >=1.0), and optional active NavGroupElement name `agent_group` gating use to destinations resolving to that group.",
            &NavLinkElement {
                from: [0.; 3],
                to: [1., 0., 0.],
                cost: 1.,
                bidirectional: true,
                width: 1.0,
                area: Some("road".into()),
                agent_group: Some("default".into()),
            },
        ),
        entry(
            "game.nav-group.v1",
            "navigation",
            "Named navigation agent profile overriding destination height/climb/slope/radius, plus Unity NavMeshBuildSettings parity: ledge_drop_height 0..100 m and max_jump_across_distance 0..100 m (grid connectivity), min_region_area 0..1e6 m² (4-neighbour walkable region pruning), override_voxel_size/voxel_size 0.01..10, override_tile_size/tile_size 1..1024, max_job_workers 0..64 and build_height_mesh (validated build metadata).",
            &NavGroupElement {
                name: "default".into(),
                height: 1.8,
                max_climb_height: 0.35,
                max_slope_degrees: 45.0,
                radius: 0.4,
                ledge_drop_height: 0.5,
                max_jump_across_distance: 2.0,
                min_region_area: 1.0,
                override_voxel_size: true,
                voxel_size: 0.25,
                override_tile_size: true,
                tile_size: 128,
                max_job_workers: 4,
                build_height_mesh: true,
            },
        ),
        entry(
            "game.nav-bounds.v1",
            "navigation",
            "World-space axis-aligned bounds limiting polygon navmesh geometry/queries and grid endpoints.",
            &NavBoundsElement {
                min: [-4.0, -1.0, -4.0],
                max: [4.0, 3.0, 4.0],
            },
        ),
    ];
    output.extend(effects());
    output.extend(sprites());
    output
}

#[expect(
    clippy::too_many_lines,
    reason = "one built-in catalog function lists effect schemas"
)]
fn effects() -> Vec<SchemaEntry> {
    let decal = Decal3D {
        texture: Some("decal".into()),
        size: [1.; 2],
        color: [1.; 4],
        lifetime: Some(2.),
        fade: true,
    };
    vec![
        entry(
            "game.particle-emitter-3d.v1",
            "effects",
            "Particle source with rate, lifetime, shape, color, rotation, noise, sub-emitters and optional force-field/collider modules; optional Unity TrailModule ribbon (texture key, stretch/tile texture_mode, texture_scale 0.01..100, tapered width/alpha). TrailModule parity: width_over_trail is a ParticleCurve3D multiplier sampled at the normalised along-trail position (0 = oldest tail, 1 = newest head) and multiplies the width_end..width_start taper (0..16); color_over_trail is a ParticleGradient3D RGBA multiplier sampled at the same along position after the alpha_end..alpha_start ramp (final alpha = particle alpha x alpha ramp x gradient alpha); size_affects_width multiplies the width by the particle's current size in logical px and clamps the result to 0..=1024; size_affects_lifetime scales the trail vertex lifetime by particle.size, clamped to 0.01..=60 s; inherit_particle_color=false replaces the inherited color->end_color interpolation with neutral white so only the alpha ramp and color_over_trail apply. All new fields default to the legacy behaviour (no curves, false, false, true); dieWithParticles=false is not modelled (a trail always dies with its particle).",
            &ParticleEmitter3D {
                rate: 8.,
                lifetime: 1.,
                speed: 1.,
                spread: 0.1,
                gravity: -9.81,
                color: [1.; 4],
                size: 0.1,
                color_end: None,
                size_end: None,
                color_over_lifetime: Some(voxy_gameplay::ParticleGradient3D {
                    constant: [1.0; 4],
                    keys: vec![
                        voxy_gameplay::ParticleGradientKey3D {
                            time: 0.0,
                            color: [1.0, 0.8, 0.3, 1.0],
                        },
                        voxy_gameplay::ParticleGradientKey3D {
                            time: 0.6,
                            color: [1.0, 0.35, 0.1, 0.6],
                        },
                        voxy_gameplay::ParticleGradientKey3D {
                            time: 1.0,
                            color: [0.2, 0.1, 0.05, 0.0],
                        },
                    ],
                }),
                size_over_lifetime: Some(voxy_gameplay::ParticleCurve3D {
                    constant: 1.0,
                    keys: vec![
                        voxy_gameplay::ParticleCurveKey3D {
                            time: 0.0,
                            value: 0.5,
                        },
                        voxy_gameplay::ParticleCurveKey3D {
                            time: 0.4,
                            value: 1.5,
                        },
                        voxy_gameplay::ParticleCurveKey3D {
                            time: 1.0,
                            value: 0.25,
                        },
                    ],
                }),
                rotation_over_lifetime: Some(voxy_gameplay::ParticleCurve3D {
                    constant: 1.0,
                    keys: vec![
                        voxy_gameplay::ParticleCurveKey3D {
                            time: 0.0,
                            value: 0.25,
                        },
                        voxy_gameplay::ParticleCurveKey3D {
                            time: 1.0,
                            value: 2.0,
                        },
                    ],
                }),
                texture: Some("particles/ember".into()),
                texture_sheet: Some(voxy_gameplay::ParticleTextureSheet3D {
                    tiles_x: 4,
                    tiles_y: 4,
                    frame_count: 16,
                    frame_start: 0,
                    frames_per_second: Some(12.0),
                    random_start: false,
                    looping: true,
                }),
                shape: Default::default(),
                direction: None,
                cone_angle: None,
                enabled: true,
                initial_burst: 0,
                duration: 0.,
                looping: true,
                start_delay: 0.,
                prewarm: false,
                simulation_speed: 1.,
                simulation_space: voxy_gameplay::ParticleSimulationSpace3D::Local,
                rate_over_distance: 0.,
                bursts: vec![],
                damping: 0.,
                color_jitter: 0.,
                size_jitter: 0.,
                name: Some("embers".into()),
                rotation_min: -0.5,
                rotation_max: 0.5,
                angular_velocity_min: -1.,
                angular_velocity_max: 1.,
                modules: vec![
                    voxy_gameplay::ParticleModule3D::ForceField {
                        shape: voxy_gameplay::ParticleFieldShape3D::Sphere { radius: 1. },
                        offset: [0.; 3],
                        strength_inside: 1.,
                        strength_outside: 0.,
                        falloff_start: 0.,
                        falloff_end: 1.,
                        directed: 1.,
                        vortex: 0.,
                        repulsive: 0.,
                        fixed: [0.; 3],
                        energy_conservation: 1.,
                    },
                    voxy_gameplay::ParticleModule3D::Collider {
                        shape: voxy_gameplay::ParticleFieldShape3D::Box {
                            half_extents: [1.; 3],
                        },
                        offset: [0.; 3],
                        hollow: false,
                        kill: false,
                        restitution: 0.5,
                        friction: 0.1,
                    },
                    voxy_gameplay::ParticleModule3D::Noise {
                        strength: 1.,
                        frequency: 1.,
                        scroll: [0.; 3],
                        seed: 0,
                        octaves: 1,
                    },
                    voxy_gameplay::ParticleModule3D::VelocityOverLifetime {
                        linear: [0.0, 1.0, 0.0],
                        orbital: [0.0; 3],
                        orbital_offset: [0.0; 3],
                        radial: 0.0,
                        speed_modifier: 1.0,
                        space: voxy_gameplay::ParticleModuleSpace3D::World,
                    },
                    voxy_gameplay::ParticleModule3D::ForceOverLifetime {
                        force: [0.0, -1.0, 0.0],
                        randomized: false,
                        space: voxy_gameplay::ParticleModuleSpace3D::World,
                    },
                    voxy_gameplay::ParticleModule3D::LimitVelocityOverLifetime {
                        limit: 4.0,
                        dampen: 1.0,
                        drag: 0.1,
                    },
                    voxy_gameplay::ParticleModule3D::InheritVelocity { multiplier: 0.5 },
                    voxy_gameplay::ParticleModule3D::ColorBySpeed {
                        speed_range: [0.0, 10.0],
                        tint_min: [1.0; 4],
                        tint_max: [1.0, 1.0, 1.0, 0.5],
                    },
                    voxy_gameplay::ParticleModule3D::SizeBySpeed {
                        speed_range: [0.0, 10.0],
                        scale: [1.0, 1.5],
                    },
                    voxy_gameplay::ParticleModule3D::RotationBySpeed {
                        speed_range: [0.0, 10.0],
                        angular_velocity: [0.0, 2.0],
                    },
                    voxy_gameplay::ParticleModule3D::WorldCollision {
                        bounce: 0.5,
                        dampen: 0.1,
                        lifetime_loss: 0.05,
                        kill: false,
                        collides_with: None,
                    },
                    voxy_gameplay::ParticleModule3D::Trigger {
                        shape: voxy_gameplay::ParticleFieldShape3D::Sphere { radius: 1.0 },
                        offset: [0.0; 3],
                        kill_on_enter: false,
                        kill_on_exit: false,
                        emit_on_enter: None,
                        emit_on_exit: None,
                        emit_count: 1,
                        emit_max_depth: 1,
                        emit_inherit_velocity: 0.0,
                    },
                    voxy_gameplay::ParticleModule3D::ExternalForces { multiplier: 1.0 },
                    voxy_gameplay::ParticleModule3D::LifetimeByEmitterSpeed {
                        speed_range: [0.0, 10.0],
                        lifetime_multiplier: [1.0, 2.0],
                    },
                    voxy_gameplay::ParticleModule3D::CustomData {
                        vector0: [1.0; 4],
                        vector1: [1.0; 4],
                        vector2: [1.0; 4],
                        vector3: [1.0; 4],
                    },
                    voxy_gameplay::ParticleModule3D::Lights {
                        color: [1.0; 4],
                        range: 5.0,
                        intensity: 1.0,
                        max_lights: 8,
                        use_particle_color: true,
                        size_affects_range: false,
                        alpha_affects_intensity: false,
                    },
                ],
                sub_emitters: vec![voxy_gameplay::ParticleSubEmitter3D {
                    target: "embers".into(),
                    on_birth: false,
                    on_death: true,
                    count: 1,
                    max_depth: 1,
                    inherit_velocity: 0.,
                }],
                trail: Some(voxy_gameplay::ParticleTrail3D {
                    enabled: true,
                    lifetime: 0.5,
                    min_vertex_distance: 0.05,
                    max_points: 16,
                    width_start: 3.0,
                    width_end: 0.0,
                    alpha_start: 1.0,
                    alpha_end: 0.0,
                    width_over_trail: Some(voxy_gameplay::ParticleCurve3D {
                        constant: 1.0,
                        keys: vec![
                            voxy_gameplay::ParticleCurveKey3D {
                                time: 0.0,
                                value: 0.25,
                            },
                            voxy_gameplay::ParticleCurveKey3D {
                                time: 0.5,
                                value: 1.0,
                            },
                            voxy_gameplay::ParticleCurveKey3D {
                                time: 1.0,
                                value: 0.75,
                            },
                        ],
                    }),
                    color_over_trail: Some(voxy_gameplay::ParticleGradient3D {
                        constant: [1.0; 4],
                        keys: vec![
                            voxy_gameplay::ParticleGradientKey3D {
                                time: 0.0,
                                color: [1.0, 1.0, 1.0, 0.3],
                            },
                            voxy_gameplay::ParticleGradientKey3D {
                                time: 1.0,
                                color: [1.0, 0.8, 0.6, 1.0],
                            },
                        ],
                    }),
                    size_affects_width: true,
                    size_affects_lifetime: true,
                    inherit_particle_color: false,
                    texture: Some("particles/trail".into()),
                    texture_mode: voxy_gameplay::ParticleTrailTextureMode::Tile,
                    texture_scale: 2.0,
                }),
            },
        ),
        entry(
            "game.particle-renderer-3d.v1",
            "effects",
            "Optional ParticleSystemRenderer mode on a same-owner ParticleEmitter3D: billboard (legacy default), stretched_billboard (length_scale 0.1..20, velocity_scale 0..10, world-speed stretched screen quad), horizontal_billboard or vertical_billboard (camera_scale 0..10; logical-pixel size mapped to a world-space quad). sort_mode by_distance (legacy far-to-near), none, oldest_in_front or youngest_in_front; sorting_fudge -1000..1000 biases the by_distance depth (positive = farther, painted earlier); min_particle_size/max_particle_size 0..1000 clamp rendered logical size in every mode (0 = off; min <= max when max > 0).",
            &voxy_gameplay::ParticleRenderer3D {
                render_mode: voxy_gameplay::ParticleRenderMode3D::StretchedBillboard,
                length_scale: 2.0,
                velocity_scale: 1.0,
                camera_scale: 1.0,
                sort_mode: voxy_gameplay::ParticleSortMode3D::OldestInFront,
                sorting_fudge: -5.0,
                min_particle_size: 2.0,
                max_particle_size: 64.0,
            },
        ),
        entry(
            "game.particle-mesh-renderer-3d.v1",
            "effects",
            "Optional mesh-template ParticleRenderer on a same-owner ParticleEmitter3D (ParticleRenderer3D optional; its sort_mode/sorting_fudge still order the mesh particles, billboard modes are ignored). vertices 3..=64 finite points with |v| <= 100 in template units; triangles 1..=128 index triples into vertices, each with area > 1e-6; optional uvs with one finite [u, v] per vertex. Template units are scaled by particle.size, rotated counter-clockwise around +Z by the particle rotation radians and translated to the particle position. A textured mesh particle requires both template uvs and a non-empty emitter texture key: the template uvs are sampled per vertex (unaffected by the transform) and the emitter texture key batches contiguous runs; texture_sheet frames apply to billboards only, so template uvs take precedence; missing or undecodable keys fall back to white retaining uvs and tint. Without template uvs or an emitter texture the legacy untextured path keeps uv [0,0] and texture None (an emitter texture without uvs is ignored). Editor, native player and browser player paint flat unlit depth-sorted vertex-colour triangles in texture-coalesced batches appended after every trail/billboard batch; billboard paths skip mesh particles.",
            &voxy_gameplay::ParticleMeshRenderer3D {
                vertices: vec![[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 0.5, 0.0]],
                triangles: vec![[0, 1, 2]],
                uvs: Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
            },
        ),
        entry(
            "game.particle-external-force.v1",
            "effects",
            "World-space constant force volume for ParticleModule3D::ExternalForces: ParticleFieldShape3D volume at node world translation + world-axis offset (rotation/scale ignored), force acceleration ±10000, enabled.",
            &voxy_gameplay::ParticleExternalForceElement {
                shape: voxy_gameplay::ParticleFieldShape3D::Sphere { radius: 2.0 },
                offset: [0.0, 0.0, 0.0],
                force: [0.0, 4.0, 0.0],
                enabled: true,
            },
        ),
        entry(
            "game.decal-3d.v1",
            "effects",
            "Surface decal with timed fading and optional project texture asset key.",
            &decal,
        ),
        entry(
            "game.trigger-decal-3d.v1",
            "effects",
            "Spawn a textured or untextured decal on trigger entry.",
            &TriggerDecal3D {
                decal,
                despawn_on_exit: true,
            },
        ),
    ]
}

fn sprites() -> Vec<SchemaEntry> {
    let texture = String::from("sprites");
    let uv_min = [0.; 2];
    let uv_max = [1.; 2];
    let color = [1.; 4];
    vec![
        entry(
            "game.sprite-2d.v1",
            "2d",
            "World-space textured sprite. Use a registered texture ID.",
            &Sprite2D {
                texture: texture.clone(),
                size: [1.; 2],
                pivot: [0.5; 2],
                uv_min,
                uv_max,
                color,
                layer: 0,
                order: 0,
                flip_x: false,
                flip_y: false,
            },
        ),
        entry(
            "game.sprite-animation-2d.v1",
            "2d",
            "Frame-based playback on an existing sprite.",
            &SpriteAnimation2D {
                frames: vec![SpriteFrame2D { uv_min, uv_max }],
                fps: 12.,
                speed: 1.,
                looping: true,
                playing: true,
                events: vec![],
            },
        ),
        entry(
            "game.tilemap-2d.v1",
            "2d",
            "Row-major tile map with a shared texture ID.",
            &TileMap2D {
                texture,
                width: 1,
                height: 1,
                tile_size: [1.; 2],
                origin: [0.; 2],
                layer: 0,
                order: 0,
                tiles: vec![Some(Tile2D {
                    uv_min,
                    uv_max,
                    color,
                })],
            },
        ),
    ]
}
