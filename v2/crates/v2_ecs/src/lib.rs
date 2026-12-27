//! Sparse-set ECS, unified Reflect runtime type system, self-written JSON codec,
//! scene/persist snapshots, and Undo/Redo CommandBus.

extern crate self as v2_ecs;

mod command;
mod components;
mod entity;
mod hierarchy;
mod json;
mod layout;
mod pack;
mod reflect;
mod scene;
mod sprites;
mod storage;
mod world;

pub use command::{BlockEdit, CommandBus, CommandError, EditTarget, EditorCommand};
pub use components::{
    Active, Atmosphere, Camera3D, Decal, DirectionalLight, FogVolume, Inactive, MaterialSource,
    MeshRenderer, Name, Palette, Parent, PointLight, PrefabInstance, PrefabPart, SpotLight,
    TransformComponent, TriggerDecal, register_core_types,
};
pub use entity::Entity;
pub use json::{
    JsonError, JsonValue, parse_json, parse_unique_json, to_json_pretty, to_json_string,
};
pub use pack::{Pack, Packer, Unpacker};
pub use reflect::{
    DynamicValue, EntityVisitable, FieldInfo, FieldMeta, Reflect, ReflectError, TypeInfo,
    TypeRegistry, ValueKind, dynamic_from_json, dynamic_to_json, visit_entity_field,
};
pub use scene::{
    EntitySnapshot, WorldSnapshot, capture_entity, capture_persist_snapshot,
    capture_scene_snapshot, clear_dead_refs, restore_snapshot, snapshot_from_json,
    snapshot_from_value, snapshot_to_json, snapshot_to_value,
};
pub use sprites::{MAX_TILES, Sprite, SpriteAnimation, Tilemap, step_sprites};
pub use storage::ComponentStorage;
pub use v2_reflect_derive::Reflect;
pub use world::World;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use v2_math::{Color, DVec3, Quat, Vec3};

    #[derive(Reflect, Clone, Debug, Default, PartialEq)]
    #[reflect(id = "test.patrol", category = "Test", persist, validate = Self::validate, doc = "Patrol component")]
    struct Patrol {
        #[reflect(range = 0.0..=50.0, speed = 0.25, doc = "Movement speed")]
        speed: f32,
        #[reflect(entity)]
        target: Option<Entity>,
        #[reflect(skip_serialize)]
        cached_step: u32,
    }

    impl Patrol {
        fn validate(&mut self) -> Result<(), String> {
            if self.speed < 0.0 || self.speed > 50.0 {
                return Err("speed must be in [0, 50]".into());
            }
            Ok(())
        }
    }

    #[test]
    fn a_save_has_what_files_leave_out() {
        let mut types = TypeRegistry::new();
        types.register::<Patrol>();
        let mut world = World::new();
        let e = world.spawn();
        let patrol = Patrol {
            cached_step: 7,
            ..Patrol::default()
        };
        world.insert(e, patrol.clone());
        let mut to = Packer::default();
        world.pack(&types, &mut to);
        let bytes = to.finish();
        let world = World::unpack(&types, &mut Unpacker::new(&bytes)).unwrap();
        assert_eq!(world.get::<Patrol>(e), Some(&patrol));
    }

    #[derive(Reflect, Clone, Copy, Debug, Default, PartialEq)]
    #[reflect(id = "test.ephemeral", category = "Test")]
    struct EphemeralCache {
        counter: i64,
    }

    #[derive(Reflect, Clone, Copy, Debug, Default, PartialEq)]
    #[reflect(id = "test.mode", category = "Test", persist)]
    enum Mode {
        #[default]
        Idle,
        Chase,
    }

    fn test_registry() -> TypeRegistry {
        let mut r = TypeRegistry::new();
        register_core_types(&mut r);
        r.register::<Patrol>();
        r.register::<EphemeralCache>();
        r.register::<Mode>();
        r
    }

    #[test]
    fn a_camera_has_a_height_without_perspective() {
        let height = |ortho_height| Camera3D {
            ortho_height,
            ..Camera3D::default()
        };
        assert!(Reflect::validate(&mut height(1000.0)).is_ok());
        for wrong in [-1.0, 1000.1, f32::NAN] {
            assert!(Reflect::validate(&mut height(wrong)).is_err());
        }
    }

    #[test]
    fn ecs_change_detection_and_despawn() {
        let mut w = World::new();
        let e = w.spawn();
        w.insert(e, EphemeralCache { counter: 1 });
        assert_eq!(w.added_since::<EphemeralCache>(0).len(), 1);
        w.advance_tick();
        let t = w.tick();
        assert_eq!(w.changed_since::<EphemeralCache>(t).len(), 0);
        w.get_mut::<EphemeralCache>(e).unwrap().counter = 42;
        assert_eq!(w.changed_since::<EphemeralCache>(t).len(), 1);
        assert!(w.despawn(e));
        assert!(!w.is_alive(e));
        assert!(w.get::<EphemeralCache>(e).is_none());
    }

    #[test]
    fn reflect_enum_and_struct_roundtrip() {
        let mut m = Mode::Idle;
        m.apply_dynamic(&DynamicValue::String("Chase".into()))
            .unwrap();
        assert_eq!(m, Mode::Chase);
        assert!(
            m.apply_dynamic(&DynamicValue::String("Unknown".into()))
                .is_err()
        );

        let info = Patrol::type_info();
        assert_eq!(info.id, "test.patrol");
        assert!(info.persist);
        assert_eq!(info.fields.len(), 3);
        assert_eq!(info.fields[0].meta.min, Some(0.0));
        assert_eq!(info.fields[0].meta.max, Some(50.0));
        assert!(info.fields[1].meta.entity_ref);
        assert!(info.fields[2].meta.skip_serialize);
    }

    #[test]
    fn persist_snapshot_filters_and_remaps_entities() {
        let types = test_registry();
        let mut w = World::new();
        let target = w.spawn();
        w.insert(target, Name::new("Target"));
        let e = w.spawn();
        w.insert(e, Name::new("Guard"));
        w.insert(
            e,
            Patrol {
                speed: 7.5,
                target: Some(target),
                cached_step: 99,
            },
        );
        w.insert(e, EphemeralCache { counter: 123 });

        let snap = capture_persist_snapshot(&w, &types);
        let json_text = snapshot_to_json(&snap);
        let decoded = snapshot_from_json(&json_text).unwrap();

        let mut w2 = World::new();
        let _dummy = w2.spawn(); // Shift entity indices to prove remapping works.
        restore_snapshot(&decoded, &mut w2, &types).unwrap();

        let (new_guard, patrol) = w2.iter::<Patrol>().next().unwrap();
        assert_eq!(patrol.speed, 7.5);
        assert_eq!(patrol.cached_step, 0); // skip_serialize omitted
        assert!(w2.get::<EphemeralCache>(new_guard).is_none()); // persist = false omitted

        let remapped_target = patrol.target.expect("target remapped");
        assert_ne!(remapped_target, target);
        assert_eq!(w2.get::<Name>(remapped_target).unwrap().value, "Target");
    }

    #[test]
    fn reference_to_a_deleted_entity_is_not_saved() {
        let types = test_registry();
        let mut w = World::new();
        let target = w.spawn();
        let guard = w.spawn();
        w.insert(
            guard,
            Patrol {
                speed: 1.0,
                target: Some(target),
                cached_step: 0,
            },
        );
        w.despawn(target);
        let newcomer = w.spawn();
        assert_eq!(newcomer.index, target.index);

        let snap = capture_scene_snapshot(&w, &types);
        let mut w2 = World::new();
        restore_snapshot(&snap, &mut w2, &types).unwrap();
        assert_eq!(w2.iter::<Patrol>().next().unwrap().1.target, None);
    }

    #[test]
    fn undo_of_despawn_keeps_older_history_working() {
        let types = test_registry();
        let mut w = World::new();
        let mut bus = CommandBus::new();
        let e = w.spawn();
        w.insert(e, Name::new("Original"));
        let rename = EditorCommand::SetField {
            entity: e,
            component_id: "core.name".into(),
            field: "value".into(),
            new_value: DynamicValue::String("Renamed".into()),
            merge_key: None,
        };
        bus.apply(&mut w, &types, rename).unwrap();
        bus.apply(&mut w, &types, EditorCommand::Despawn { entity: e })
            .unwrap();
        assert!(!w.is_alive(e));

        for _ in 0..2 {
            assert!(bus.undo(&mut w, &types).unwrap());
            assert_eq!(w.get::<Name>(e).unwrap().value, "Renamed");
            assert!(bus.undo(&mut w, &types).unwrap());
            assert_eq!(w.get::<Name>(e).unwrap().value, "Original");
            assert!(bus.redo(&mut w, &types).unwrap());
            assert!(bus.redo(&mut w, &types).unwrap());
            assert!(!w.is_alive(e));
        }

        let blocks = EditorCommand::SetBlocks {
            edits: vec![BlockEdit {
                pos: v2_math::IVec3::ZERO,
                block: 1,
            }],
            stroke: 0,
        };
        let error = bus.apply(&mut w, &types, blocks).unwrap_err();
        assert_eq!(error, CommandError::NoTerrain);
    }

    #[test]
    fn command_bus_undo_redo_coalesce_and_validation() {
        let types = test_registry();
        let mut w = World::new();
        let e = w.spawn();
        w.insert(
            e,
            Patrol {
                speed: 5.0,
                target: None,
                cached_step: 0,
            },
        );
        let mut bus = CommandBus::new();

        // Coalesce two consecutive drags with the same merge_key.
        bus.apply(
            &mut w,
            &types,
            EditorCommand::SetField {
                entity: e,
                component_id: "test.patrol".into(),
                field: "speed".into(),
                new_value: DynamicValue::F32(10.0),
                merge_key: Some(77),
            },
        )
        .unwrap();
        bus.apply(
            &mut w,
            &types,
            EditorCommand::SetField {
                entity: e,
                component_id: "test.patrol".into(),
                field: "speed".into(),
                new_value: DynamicValue::F32(15.0),
                merge_key: Some(77),
            },
        )
        .unwrap();
        assert_eq!(w.get::<Patrol>(e).unwrap().speed, 15.0);
        assert_eq!(bus.undo_len(), 1);

        // Validation failure leaves world untouched.
        assert!(
            bus.apply(
                &mut w,
                &types,
                EditorCommand::SetField {
                    entity: e,
                    component_id: "test.patrol".into(),
                    field: "speed".into(),
                    new_value: DynamicValue::F32(999.0),
                    merge_key: None,
                },
            )
            .is_err()
        );
        assert_eq!(w.get::<Patrol>(e).unwrap().speed, 15.0);

        // Undo restores original 5.0 in a single step; redo reapplies 15.0.
        assert!(bus.undo(&mut w, &types).unwrap());
        assert_eq!(w.get::<Patrol>(e).unwrap().speed, 5.0);
        assert!(bus.redo(&mut w, &types).unwrap());
        assert_eq!(w.get::<Patrol>(e).unwrap().speed, 15.0);
    }

    #[test]
    fn large_whole_numbers_survive_json() {
        for value in [
            DynamicValue::U64(u64::MAX),
            DynamicValue::U64((1 << 53) + 1),
            DynamicValue::I64(i64::MIN),
        ] {
            let text = to_json_string(&dynamic_to_json(&value));
            let back = dynamic_from_json(&parse_json(&text).unwrap());
            let (mut a, mut b) = (0u64, 0u64);
            let (mut c, mut d) = (0i64, 0i64);
            if let DynamicValue::U64(_) = value {
                a.apply_dynamic(&value).unwrap();
                b.apply_dynamic(&back).unwrap();
            } else {
                c.apply_dynamic(&value).unwrap();
                d.apply_dynamic(&back).unwrap();
            }
            assert_eq!((a, c), (b, d), "{text}");
        }
        assert_eq!(parse_json("1e17").unwrap(), JsonValue::Number(1e17));
        let mut f = 0.0f64;
        let whole = parse_json("100000000000000000").unwrap();
        f.apply_dynamic(&dynamic_from_json(&whole)).unwrap();
        assert_eq!(f, 1e17);
    }

    #[test]
    fn json_parser_and_schema_generation() {
        let raw = r#"{"a": [1, -2.5, true, false, null, "hi\n\"ok\""], "b": {"k": 42}}"#;
        let parsed = parse_json(raw).unwrap();
        let re_encoded = to_json_string(&parsed);
        let parsed2 = parse_json(&re_encoded).unwrap();
        assert_eq!(parsed, parsed2);

        let types = test_registry();
        let schema = types.json_schema("test.patrol").unwrap();
        let JsonValue::Object(obj) = schema else {
            panic!("expected schema object");
        };
        assert_eq!(obj.get("title"), Some(&JsonValue::String("Patrol".into())));
        assert!(matches!(obj.get("properties"), Some(JsonValue::Object(_))));

        // Exercise TransformComponent & Color dynamic conversion.
        let tr = TransformComponent {
            position: DVec3::new(1.0, 2.0, 3.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        };
        let mut tr2 = TransformComponent::default();
        tr2.apply_dynamic(&tr.to_dynamic()).unwrap();
        assert_eq!(tr, tr2);
        let _ = (Color::WHITE, BTreeMap::<String, DynamicValue>::new());
    }
}
