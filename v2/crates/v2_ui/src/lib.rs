//! Self-written immediate-mode UI with a persistent glyph atlas and
//! automatic Reflect-driven entity Inspector, and the user interface of games made of components.

mod ctx;
mod draw;
mod font8x8;
pub mod game;
mod inspector;
pub mod locale;
pub mod text;

pub use ctx::{Rect, UiContext, UiInput, UiTextState};
pub use draw::{UiDrawBatch, UiDrawList, UiTexture, UiVertex};
pub use font8x8::{ATLAS_HEIGHT, ATLAS_WIDTH, GLYPH_SIZE, build_font_atlas_rgba, glyph_uv};
pub use inspector::draw_entity_inspector;

#[cfg(test)]
mod tests {
    use super::*;
    use v2_ecs::{
        CommandBus, Name, Reflect, TransformComponent, TypeRegistry, World, register_core_types,
    };
    use v2_math::{Color, DVec3, Vec2};

    #[test]
    fn persistent_atlas_has_expected_size_and_ink() {
        let (w, h, rgba) = build_font_atlas_rgba();
        assert_eq!(w, ATLAS_WIDTH);
        assert_eq!(h, ATLAS_HEIGHT);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        let non_zero = rgba.iter().skip(3).step_by(4).filter(|&&a| a > 0).count();
        assert!(non_zero > 500, "atlas glyphs appear empty: {non_zero}");
    }

    #[test]
    fn button_click_and_reflect_inspector_emit_commands() {
        let mut types = TypeRegistry::new();
        register_core_types(&mut types);
        let mut world = World::new();
        let e = world.spawn();
        world.insert(e, Name::new("Cube"));
        world.insert(
            e,
            TransformComponent::from_position(DVec3::new(1.0, 2.0, 3.0)),
        );
        let mut bus = CommandBus::new();
        let mut text_state = UiTextState::default();

        let mut ui = UiContext::new(UiInput {
            mouse_pos: Vec2::new(50.0, 20.0),
            mouse_pressed: true,
            screen_size: Vec2::new(1280.0, 720.0),
            ..UiInput::default()
        });
        assert!(ui.button_at(
            Rect::new(10.0, 10.0, 100.0, 28.0),
            "Play",
            Color::hex(0x2E7D32)
        ));

        ui.begin_panel(Rect::new(900.0, 40.0, 360.0, 640.0), "Inspector");
        for cmd in draw_entity_inspector(&mut ui, &mut text_state, &world, &types, e) {
            bus.apply(&mut world, &types, cmd).unwrap();
        }
        ui.end_panel();

        let list = ui.finish();
        assert!(!list.vertices.is_empty());
        assert!(!list.indices.is_empty());
        assert!(!list.batches.is_empty());
    }

    #[test]
    fn text_and_number_keyboard_edits_route_through_command_bus() {
        let mut types = TypeRegistry::new();
        register_core_types(&mut types);
        let mut world = World::new();
        let e = world.spawn();
        world.insert(e, Name::new("Cube"));
        let mut bus = CommandBus::new();
        let mut text_state = UiTextState::default();

        // Frame 1: click the Name.value field box to focus it.
        let mut ui = UiContext::new(UiInput {
            mouse_pos: Vec2::new(1080.0, 134.0),
            mouse_pressed: true,
            screen_size: Vec2::new(1280.0, 720.0),
            ..UiInput::default()
        });
        ui.begin_panel(Rect::new(900.0, 40.0, 360.0, 640.0), "Inspector");
        for cmd in draw_entity_inspector(&mut ui, &mut text_state, &world, &types, e) {
            bus.apply(&mut world, &types, cmd).unwrap();
        }
        ui.end_panel();
        assert!(text_state.focused_id.is_some());

        // Frame 2: backspace 4 chars ("Cube"), type "NewName", press Enter -> commits!
        let mut ui = UiContext::new(UiInput {
            typed_chars: "NewName".chars().collect(),
            key_enter: true,
            screen_size: Vec2::new(1280.0, 720.0),
            ..UiInput::default()
        });
        text_state.buffer.clear();
        ui.begin_panel(Rect::new(900.0, 40.0, 360.0, 640.0), "Inspector");
        for cmd in draw_entity_inspector(&mut ui, &mut text_state, &world, &types, e) {
            bus.apply(&mut world, &types, cmd).unwrap();
        }
        ui.end_panel();
        assert_eq!(world.get::<Name>(e).unwrap().value, "NewName");
        assert!(text_state.focused_id.is_none());

        // Undo restores original name.
        bus.undo(&mut world, &types).unwrap();
        assert_eq!(world.get::<Name>(e).unwrap().value, "Cube");

        // Invalid numeric entry and Escape leave value unchanged.
        let mut ui = UiContext::new(UiInput {
            mouse_pos: Vec2::new(200.0, 44.0),
            mouse_pressed: true,
            screen_size: Vec2::new(400.0, 200.0),
            ..UiInput::default()
        });
        ui.begin_panel(Rect::new(0.0, 0.0, 300.0, 120.0), "Num");
        let _ = ui.number_edit_row(
            99,
            "speed",
            5.0,
            0.5,
            Some(0.0),
            Some(10.0),
            false,
            &mut text_state,
        );
        ui.end_panel();
        assert_eq!(text_state.focused_id, Some(99));

        // Escape cancels editing cleanly.
        let mut ui = UiContext::new(UiInput {
            key_escape: true,
            screen_size: Vec2::new(400.0, 200.0),
            ..UiInput::default()
        });
        ui.begin_panel(Rect::new(0.0, 0.0, 300.0, 120.0), "Num");
        let esc = ui.number_edit_row(
            99,
            "speed",
            5.0,
            0.5,
            Some(0.0),
            Some(10.0),
            false,
            &mut text_state,
        );
        ui.end_panel();
        assert_eq!(esc, None);
        assert!(text_state.focused_id.is_none());

        text_state.focused_id = Some(99);
        text_state.buffer = "abc".into();
        let mut ui = UiContext::new(UiInput {
            key_enter: true,
            screen_size: Vec2::new(400.0, 200.0),
            ..UiInput::default()
        });
        ui.begin_panel(Rect::new(0.0, 0.0, 300.0, 120.0), "Num");
        let bad = ui.number_edit_row(
            99,
            "speed",
            5.0,
            0.5,
            Some(0.0),
            Some(10.0),
            false,
            &mut text_state,
        );
        ui.end_panel();
        assert_eq!(bad, None);

        // Valid numeric entry parses and clamps.
        text_state.focused_id = Some(99);
        text_state.buffer = "42.5".into();
        let mut ui = UiContext::new(UiInput {
            key_enter: true,
            screen_size: Vec2::new(400.0, 200.0),
            ..UiInput::default()
        });
        ui.begin_panel(Rect::new(0.0, 0.0, 300.0, 120.0), "Num");
        let ok = ui.number_edit_row(
            99,
            "speed",
            5.0,
            0.5,
            Some(0.0),
            Some(10.0),
            false,
            &mut text_state,
        );
        ui.end_panel();
        assert_eq!(ok, Some(10.0));
    }

    #[test]
    fn a_large_whole_number_keeps_all_its_digits() {
        #[derive(Reflect, Clone, Copy, Default)]
        #[reflect(id = "test.bits", category = "Test")]
        struct Bits {
            bits: u32,
        }
        let mut types = TypeRegistry::new();
        types.register::<Bits>();
        let mut world = World::new();
        let e = world.spawn();
        world.insert(e, Bits { bits: u32::MAX });
        let (mut bus, mut text_state) = (CommandBus::new(), UiTextState::default());
        let mut frame = |world: &mut World, text_state: &mut UiTextState, input: UiInput| {
            let screen_size = Vec2::new(1280.0, 720.0);
            let mut ui = UiContext::new(UiInput {
                screen_size,
                ..input
            });
            ui.begin_panel(Rect::new(900.0, 40.0, 360.0, 640.0), "Inspector");
            for cmd in draw_entity_inspector(&mut ui, text_state, world, &types, e) {
                bus.apply(world, &types, cmd).unwrap();
            }
        };
        // Any click on the value starts with what is there.
        for y in 60..300 {
            let input = UiInput {
                mouse_pos: Vec2::new(1150.0, y as f32),
                mouse_pressed: true,
                ..UiInput::default()
            };
            frame(&mut world, &mut text_state, input);
            if text_state.focused_id.is_some() {
                break;
            }
        }
        assert_eq!(text_state.buffer, "4294967295");
        for (text, bits) in [("4294967293", 4294967293), ("many", 4294967293), ("6", 6)] {
            let id = text_state.focused_id;
            text_state.buffer = text.into();
            let input = UiInput {
                key_enter: true,
                ..UiInput::default()
            };
            frame(&mut world, &mut text_state, input);
            assert_eq!(world.get::<Bits>(e).unwrap().bits, bits);
            text_state.focused_id = id;
        }
    }
}
