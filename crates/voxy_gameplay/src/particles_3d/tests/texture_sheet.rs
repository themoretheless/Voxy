//! Texture-sheet UV selection, validation and legacy-compatibility tests.

use super::*;
use voxy_scene::Transform;

fn sheet(tiles_x: u32, tiles_y: u32, frame_count: u32, frame_start: u32) -> ParticleTextureSheet3D {
    ParticleTextureSheet3D {
        tiles_x,
        tiles_y,
        frame_count,
        frame_start,
        ..ParticleTextureSheet3D::default()
    }
}

fn textured_emitter(
    texture: Option<&str>,
    texture_sheet: Option<ParticleTextureSheet3D>,
) -> ParticleEmitter3D {
    ParticleEmitter3D {
        rate: 0.0,
        lifetime: 1.0,
        speed: 0.0,
        gravity: 0.0,
        initial_burst: 1,
        texture: texture.map(str::to_owned),
        texture_sheet,
        ..ParticleEmitter3D::default()
    }
}

fn textured_scene(emitter: ParticleEmitter3D) -> (SceneGraph, NodeId, ParticleSystem) {
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, emitter).unwrap();
    let system = ParticleSystem::build(&scene, 32).unwrap();
    (scene, owner, system)
}

fn assert_uv(actual: [f32; 4], expected: [f32; 4]) {
    for (a, e) in actual.into_iter().zip(expected) {
        assert!((a - e).abs() < 1e-6, "{actual:?} != {expected:?}");
    }
}

#[test]
fn uv_rect_maps_row_major_cells_with_top_left_origin() {
    let grid = sheet(2, 2, 4, 0);
    assert!(grid.valid());
    assert_eq!(grid.tile_count(), 4);
    assert_uv(grid.uv_rect(0).unwrap(), [0.0, 0.0, 0.5, 0.5]);
    assert_uv(grid.uv_rect(1).unwrap(), [0.5, 0.0, 1.0, 0.5]);
    assert_uv(grid.uv_rect(2).unwrap(), [0.0, 0.5, 0.5, 1.0]);
    assert_uv(grid.uv_rect(3).unwrap(), [0.5, 0.5, 1.0, 1.0]);
    assert_eq!(grid.uv_rect(4), None);

    let wide = sheet(4, 1, 4, 0);
    assert_uv(wide.uv_rect(0).unwrap(), [0.0, 0.0, 0.25, 1.0]);
    assert_uv(wide.uv_rect(3).unwrap(), [0.75, 0.0, 1.0, 1.0]);
    let tall = sheet(1, 3, 3, 0);
    assert_uv(tall.uv_rect(2).unwrap(), [0.0, 2.0 / 3.0, 1.0, 1.0]);
    // Manual out-of-range grids never yield UVs or divide by zero.
    assert_eq!(sheet(0, 2, 1, 0).uv_rect(0), None);
    assert_eq!(sheet(2, 0, 1, 0).uv_rect(0), None);
    assert_eq!(sheet(17, 1, 1, 0).uv_rect(0), None);
}

#[test]
fn lifetime_playback_walks_the_sequence_and_stops_on_the_last_frame() {
    let grid = sheet(4, 1, 4, 0);
    for (age, frame) in [
        (0.0, 0),
        (0.249, 0),
        (0.25, 1),
        (0.499, 1),
        (0.5, 2),
        (0.75, 3),
        (0.999, 3),
        (1.0, 3),
        (5.0, 3),
    ] {
        assert_eq!(grid.frame_at(age, 1.0, 0), frame, "age {age}");
    }
    // A sub-sequence starts at `frame_start` and steps across row boundaries.
    let sequence = sheet(2, 2, 3, 1);
    assert_eq!(sequence.frame_at(0.0, 1.0, 0), 1);
    assert_eq!(sequence.frame_at(0.34, 1.0, 0), 2);
    assert_eq!(sequence.frame_at(0.67, 1.0, 0), 3);
    assert_eq!(sequence.frame_at(1.0, 1.0, 0), 3);
    assert_uv(sequence.uv_at(0.67, 1.0, 0).unwrap(), [0.5, 0.5, 1.0, 1.0]);

    // Looping does not wrap lifetime playback before the particle expires; a
    // non-looping sheet stops on its last frame.
    let mut looping = sheet(3, 1, 3, 0);
    looping.looping = true;
    assert_eq!(looping.frame_at(0.0, 1.0, 0), 0);
    assert_eq!(looping.frame_at(0.34, 1.0, 0), 1);
    assert_eq!(looping.frame_at(0.99, 1.0, 0), 2);
    assert_eq!(looping.frame_at(1.0, 1.0, 0), 0);

    // Negative, NaN and infinite ages are treated as zero; a non-positive
    // lifetime keeps the first frame instead of dividing by zero.
    assert_eq!(grid.frame_at(-3.0, 1.0, 0), 0);
    assert_eq!(grid.frame_at(f32::NAN, 1.0, 0), 0);
    assert_eq!(grid.frame_at(f32::INFINITY, 1.0, 0), 0);
    assert_eq!(grid.frame_at(0.5, 0.0, 0), 0);
}

#[test]
fn fps_playback_advances_at_the_fixed_rate_and_wraps_only_when_looping() {
    let mut stop = sheet(4, 1, 4, 0);
    stop.frames_per_second = Some(8.0);
    assert_eq!(stop.frame_at(0.0, 1.0, 0), 0);
    assert_eq!(stop.frame_at(0.0625, 1.0, 0), 0);
    assert_eq!(stop.frame_at(0.125, 1.0, 0), 1);
    assert_eq!(stop.frame_at(0.25, 1.0, 0), 2);
    assert_eq!(stop.frame_at(0.375, 1.0, 0), 3);
    assert_eq!(stop.frame_at(0.5, 1.0, 0), 3);
    assert_eq!(stop.frame_at(100.0, 1.0, 0), 3);

    let mut looping = stop;
    looping.looping = true;
    assert_eq!(looping.frame_at(0.375, 1.0, 0), 3);
    assert_eq!(looping.frame_at(0.5, 1.0, 0), 0);
    assert_eq!(looping.frame_at(0.625, 1.0, 0), 1);
    assert_eq!(looping.frame_at(100.0, 1.0, 0), 0);

    let mut offset_sequence = sheet(2, 2, 3, 1);
    offset_sequence.frames_per_second = Some(8.0);
    offset_sequence.looping = true;
    assert_eq!(offset_sequence.frame_at(0.0, 1.0, 0), 1);
    assert_eq!(offset_sequence.frame_at(0.125, 1.0, 0), 2);
    assert_eq!(offset_sequence.frame_at(0.25, 1.0, 0), 3);
    assert_eq!(offset_sequence.frame_at(0.375, 1.0, 0), 1);
    // An overflowing `age * fps` step still lands on the final frame.
    let mut huge = stop;
    huge.frames_per_second = Some(120.0);
    assert_eq!(huge.frame_at(f32::MAX, 1.0, 0), 3);
}

#[test]
fn random_start_offsets_are_deterministic_and_never_use_the_legacy_rng() {
    // `mix32(0) == 0`, so key 0 maps to the unshifted frame and acts as a
    // deterministic reference for the shifted keys.
    let plain = sheet(4, 1, 4, 0);
    assert_eq!(plain.frame_at(0.0, 1.0, 0), 0);
    let mut random = plain;
    random.random_start = true;
    assert_eq!(random.frame_at(0.0, 1.0, 0), 0);
    let shifted: Vec<u32> = (1..32).map(|key| random.frame_at(0.0, 1.0, key)).collect();
    assert!(
        shifted.iter().any(|frame| *frame != 0),
        "random_start should offset at least one particle"
    );
    assert!(shifted.iter().all(|frame| *frame < 4));
    // Same key and age => same frame; selection keeps no hidden state.
    for key in 1..32 {
        assert_eq!(
            random.frame_at(0.25, 1.0, key),
            random.frame_at(0.25, 1.0, key)
        );
    }
    // Offsets follow the documented `mix32(key) % frame_count` rule.
    for key in 0..32 {
        let offset = super::super::module_step::mix32(key) % 4;
        assert_eq!(random.frame_at(0.0, 1.0, key), offset.min(3), "key {key}");
    }
    // Without random_start the key is ignored entirely.
    for key in 0..32 {
        assert_eq!(plain.frame_at(0.25, 1.0, key), 1);
    }

    // Non-looping random starts play to the end of the sequence, then stop.
    let back = (1..256)
        .find(|key| random.frame_at(0.0, 1.0, *key) == 2)
        .expect("some key offsets to frame 2");
    assert_eq!(random.frame_at(0.25, 1.0, back), 3);
    assert_eq!(random.frame_at(0.5, 1.0, back), 3);

    // Looping random starts keep their phase and wrap around the sequence.
    let mut cycling = random;
    cycling.looping = true;
    assert_eq!(cycling.frame_at(0.0, 1.0, back), 2);
    assert_eq!(cycling.frame_at(0.25, 1.0, back), 3);
    assert_eq!(cycling.frame_at(0.5, 1.0, back), 0);
    assert_eq!(cycling.frame_at(0.75, 1.0, back), 1);

    // Two independently built systems select identical sprite frames, and
    // their particle state matches an untextured twin exactly: texture
    // selection never draws from the legacy RNG or the ForceOverLifetime key.
    let mut offset_emitter = textured_emitter(Some("fx/spark"), Some(random));
    offset_emitter.initial_burst = 6;
    offset_emitter.rate = 20.0;
    offset_emitter.color_jitter = 0.5;
    offset_emitter.rotation_min = -1.0;
    offset_emitter.rotation_max = 1.0;
    let (first_scene, _, mut first) = textured_scene(offset_emitter.clone());
    let (second_scene, _, mut second) = textured_scene(offset_emitter);
    first.step(&first_scene, 0.1).unwrap();
    second.step(&second_scene, 0.1).unwrap();
    assert_eq!(first.particles(), second.particles());
    for particle in 0..first.len() {
        assert_eq!(first.sprite_frame(particle), second.sprite_frame(particle));
    }
    let mut plain_twin = first.emitters[0].emitter.clone();
    plain_twin.texture = None;
    plain_twin.texture_sheet = None;
    let (plain_scene, _, mut twin) = textured_scene(plain_twin);
    twin.step(&plain_scene, 0.1).unwrap();
    assert_eq!(first.particles(), twin.particles());
    assert!(first.has_textured_particles());
    assert!(!twin.has_textured_particles());
    assert_eq!(
        first
            .particle_texture_keys()
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["fx/spark"]
    );
}

#[test]
fn emitter_texture_validation_is_bounded() {
    assert!(sheet(1, 1, 1, 0).valid());
    assert!(sheet(16, 16, 256, 0).valid());
    assert!(sheet(2, 2, 4, 0).valid());
    assert!(sheet(2, 2, 3, 1).valid());
    assert!(!sheet(0, 1, 1, 0).valid());
    assert!(!sheet(1, 0, 1, 0).valid());
    assert!(!sheet(17, 1, 1, 0).valid());
    assert!(!sheet(1, 17, 1, 0).valid());
    assert!(!sheet(2, 2, 0, 0).valid());
    assert!(!sheet(2, 2, 5, 0).valid());
    assert!(!sheet(2, 2, 1, 4).valid());
    assert!(!sheet(2, 2, 2, 3).valid());
    assert!(!sheet(2, 2, 4, 1).valid());
    assert_eq!(sheet(2, 2, 5, 0).uv_at(0.0, 1.0, 0), None);
    assert_eq!(sheet(2, 2, 5, 0).frame_at(0.5, 1.0, 0), 0);

    let mut fps = sheet(2, 1, 2, 0);
    fps.frames_per_second = Some(0.1);
    assert!(fps.valid());
    fps.frames_per_second = Some(120.0);
    assert!(fps.valid());
    for bad in [0.0, 0.09, 120.1, -1.0, f32::NAN, f32::INFINITY] {
        fps.frames_per_second = Some(bad);
        assert!(!fps.valid(), "fps {bad} should be rejected");
    }

    let valid = textured_emitter(Some("fx/spark.png"), Some(sheet(2, 2, 4, 0)));
    assert!(valid.valid());
    assert!(textured_emitter(Some("fx/spark.png"), None).valid());
    assert!(textured_emitter(None, None).valid());
    assert!(
        !textured_emitter(None, Some(sheet(2, 2, 4, 0))).valid(),
        "a sheet without a texture is invalid"
    );
    assert!(!textured_emitter(Some(""), None).valid());
    assert!(!textured_emitter(Some("fx\nspark"), None).valid());
    assert!(!textured_emitter(Some("fx\0spark"), None).valid());
    let longest = "x".repeat(MAX_PARTICLE_TEXTURE_KEY_BYTES);
    assert!(textured_emitter(Some(&longest), None).valid());
    let too_long = "x".repeat(MAX_PARTICLE_TEXTURE_KEY_BYTES + 1);
    assert!(!textured_emitter(Some(&too_long), None).valid());
    assert!(
        !textured_emitter(
            Some("fx/spark"),
            Some(ParticleTextureSheet3D {
                tiles_x: 2,
                tiles_y: 2,
                frame_count: 4,
                frames_per_second: Some(500.0),
                ..ParticleTextureSheet3D::default()
            })
        )
        .valid()
    );
    assert!(
        !textured_emitter(
            Some("fx/spark"),
            Some(ParticleTextureSheet3D {
                tiles_x: 3,
                tiles_y: 1,
                frame_count: 3,
                frame_start: 1,
                ..ParticleTextureSheet3D::default()
            })
        )
        .valid(),
        "frame_start + frame_count must fit in the grid"
    );
    // `deny_unknown_fields` keeps descriptor typos from being silently ignored.
    assert!(serde_json::from_str::<ParticleTextureSheet3D>(r#"{"tiles_x":2,"bogus":1}"#).is_err());
}

#[test]
fn invalid_texture_descriptors_are_rejected_in_build_sync_spawn_and_set_emitter() {
    let invalid = textured_emitter(Some("fx/spark"), Some(sheet(2, 2, 5, 0)));
    assert!(!invalid.valid());

    // build
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene.insert_component(owner, invalid.clone()).unwrap();
    assert!(ParticleSystem::build(&scene, 16).is_err());

    // sync
    let (mut sync_scene, sync_owner, mut system) =
        textured_scene(textured_emitter(Some("fx/spark"), Some(sheet(2, 2, 4, 0))));
    assert_eq!(system.particles().len(), 1);
    sync_scene
        .insert_component(sync_owner, invalid.clone())
        .unwrap();
    assert!(system.sync(&sync_scene).is_err());
    assert_eq!(system.particles().len(), 1);

    // spawn
    let mut empty_scene = SceneGraph::new(2);
    let mut empty = ParticleSystem::build(&empty_scene, 16).unwrap();
    assert!(
        empty
            .spawn(
                &mut empty_scene,
                None,
                Transform::default(),
                invalid.clone()
            )
            .is_err()
    );
    assert_eq!(empty_scene.nodes().count(), 0);
    assert!(empty.is_empty());

    // set_emitter
    let (set_scene, set_owner, mut system) =
        textured_scene(textured_emitter(Some("fx/spark"), None));
    assert!(system.set_emitter(set_owner, invalid.clone()).is_err());
    assert_eq!(system.particles().len(), 1);
    assert!(system.set_emitter(set_owner, invalid).is_err());

    // Bad texture keys are rejected by the same paths.
    let mut bad_key = textured_emitter(Some("bad\ntexture"), None);
    assert!(!bad_key.valid());
    bad_key.texture = Some(String::new());
    assert!(!bad_key.valid());
    drop(set_scene);
}

#[test]
fn emitter_texture_serde_defaults_and_legacy_encoding_are_unchanged() {
    let legacy: ParticleEmitter3D =
        serde_json::from_str(r#"{"rate":1.0,"lifetime":2.0,"speed":0.0}"#).unwrap();
    assert_eq!(legacy.texture, None);
    assert_eq!(legacy.texture_sheet, None);
    assert!(legacy.valid());
    let encoded = serde_json::to_value(&legacy).unwrap();
    assert!(encoded.get("texture").is_none());
    assert!(encoded.get("texture_sheet").is_none());

    let default_sheet: ParticleTextureSheet3D = serde_json::from_str("{}").unwrap();
    assert_eq!(default_sheet, ParticleTextureSheet3D::default());
    assert_eq!(default_sheet.tiles_x, 1);
    assert_eq!(default_sheet.tiles_y, 1);
    assert_eq!(default_sheet.frame_count, 1);
    assert_eq!(default_sheet.frame_start, 0);
    assert_eq!(default_sheet.frames_per_second, None);
    assert!(!default_sheet.random_start);
    assert!(!default_sheet.looping);
    assert!(default_sheet.valid());

    let parsed: ParticleEmitter3D = serde_json::from_str(
        r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/fire",
            "texture_sheet":{"tiles_x":4,"tiles_y":2,"frame_count":6,
            "frame_start":2,"frames_per_second":12.5,"random_start":true,"looping":true}}"#,
    )
    .unwrap();
    assert!(parsed.valid());
    assert_eq!(parsed.texture.as_deref(), Some("fx/fire"));
    let parsed_sheet = parsed.texture_sheet.unwrap();
    assert_eq!(parsed_sheet.tiles_x, 4);
    assert_eq!(parsed_sheet.tiles_y, 2);
    assert_eq!(parsed_sheet.frame_count, 6);
    assert_eq!(parsed_sheet.frame_start, 2);
    assert_eq!(parsed_sheet.frames_per_second, Some(12.5));
    assert!(parsed_sheet.random_start);
    assert!(parsed_sheet.looping);
    let json = serde_json::to_string(&parsed).unwrap();
    let round_trip: ParticleEmitter3D = serde_json::from_str(&json).unwrap();
    assert_eq!(round_trip, parsed);
    // False flags are omitted from the sheet's encoding by default.
    let sparse = serde_json::to_value(sheet(2, 1, 2, 0)).unwrap();
    assert!(sparse.get("random_start").is_none());
    assert!(sparse.get("looping").is_none());
    assert!(sparse.get("frames_per_second").is_none());
}

#[test]
fn system_exposes_texture_frames_for_textured_untextured_and_ringing_sheets() {
    // Textured with a 2x2 sheet: sprite_frame is the selected cell and the
    // texture key is exposed for the host.
    let (scene, _, mut system) =
        textured_scene(textured_emitter(Some("fx/spark"), Some(sheet(2, 2, 4, 0))));
    assert!(system.has_textured_particles());
    assert_eq!(system.particle_texture(0), Some("fx/spark"));
    assert_uv(system.sprite_frame(0).unwrap(), [0.0, 0.0, 0.5, 0.5]);
    system.step(&scene, 0.3).unwrap();
    assert_uv(system.sprite_frame(0).unwrap(), [0.5, 0.0, 1.0, 0.5]);
    assert_eq!(system.sprite_frame(1), None);
    assert_eq!(system.particle_texture(1), None);

    // Textured without a sheet: the whole texture is the UV rectangle.
    let (_, _, system) = textured_scene(textured_emitter(Some("fx/smoke"), None));
    assert_eq!(system.particle_texture(0), Some("fx/smoke"));
    assert_eq!(system.sprite_frame(0), Some([0.0, 0.0, 1.0, 1.0]));

    // Untextured: legacy hosts must be able to keep their old path.
    let (_, _, system) = textured_scene(textured_emitter(None, None));
    assert!(!system.has_textured_particles());
    assert_eq!(system.particle_texture(0), None);
    assert_eq!(system.sprite_frame(0), None);
    assert!(system.particle_texture_keys().is_empty());

    // Untextured emitter with a sheet is invalid; a valid sheet requires a
    // texture, so no partially-textured live particle can exist.
    assert!(!textured_emitter(None, Some(sheet(2, 2, 4, 0))).valid());

    // `set_emitter` can attach or remove a texture for live particles because
    // the sprite frame is derived from the emitter's current descriptor.
    let mut scene = SceneGraph::new(1);
    let owner = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(owner, textured_emitter(None, None))
        .unwrap();
    let mut system = ParticleSystem::build(&scene, 8).unwrap();
    assert_eq!(system.sprite_frame(0), None);
    system
        .set_emitter(
            owner,
            textured_emitter(Some("fx/spark"), Some(sheet(4, 1, 4, 0))),
        )
        .unwrap();
    assert_eq!(system.sprite_frame(0), Some([0.0, 0.0, 0.25, 1.0]));
    assert_eq!(system.particle_texture(0), Some("fx/spark"));
    system
        .set_emitter(owner, textured_emitter(None, None))
        .unwrap();
    assert_eq!(system.sprite_frame(0), None);
    assert!(!system.has_textured_particles());
}
