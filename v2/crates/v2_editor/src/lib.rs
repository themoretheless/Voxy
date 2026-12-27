//! Thin Editor shell wrapping `EngineRuntime`, plus Play-in-Editor snapshot isolation
//! and a ~400 LOC MCP JSON-RPC 2.0 server backed by `TypeRegistry` + `CommandBus`.

mod animation;
mod app;
mod camera;
mod edit;
mod input;
mod mcp;
mod pack;
mod panels;
mod prefabs;
mod record;
mod scenes;
mod ui;

pub use app::{EditorMode, EditorState, run_editor, run_editor_screenshot};
pub use camera::EditorCamera;
pub use edit::Tool;
pub use mcp::{McpServer, run_mcp_stdio};
pub use winit::keyboard::KeyCode;

#[cfg(test)]
mod tests {
    use super::*;
    use v2_ecs::{Name, TransformComponent, dynamic_from_json, parse_json};
    use v2_math::{DVec3, IVec3};
    use v2_runtime::{EngineContext, GamePlugin};
    use v2_world::{BlockId, VoxelWorld};

    struct TestPlugin;
    impl GamePlugin for TestPlugin {
        fn name(&self) -> &'static str {
            "TestGame"
        }
        fn setup_world(&mut self, world: &mut v2_ecs::World, voxels: &mut VoxelWorld) {
            voxels.set_block(IVec3::new(0, 0, 0), BlockId::STONE);
            let e = world.spawn();
            world.insert(e, Name::new("Beacon"));
            world.insert(
                e,
                TransformComponent::from_position(DVec3::new(1.0, 2.0, 3.0)),
            );
        }
        fn fixed_update(
            &mut self,
            world: &mut v2_ecs::World,
            voxels: &mut VoxelWorld,
            _input: &v2_runtime::InputState,
            dt: f32,
        ) {
            for (_, tr) in world.iter_mut::<TransformComponent>() {
                tr.position.x += 1.0 * dt as f64;
            }
            voxels.set_block(IVec3::new(0, 0, 0), BlockId::AIR);
        }
    }

    #[test]
    fn play_in_editor_isolates_world_and_voxels() {
        let mut plugin = TestPlugin;
        let ctx = EngineContext::new_headless().unwrap();
        let mut state = EditorState::new(ctx, &mut plugin).unwrap();

        let beacon = state.edit_runtime.world.entities()[0];
        let orig_x = state
            .edit_runtime
            .world
            .get::<TransformComponent>(beacon)
            .unwrap()
            .position
            .x;

        state.enter_play(&mut plugin).unwrap();
        for _ in 0..20 {
            state.step_once(&mut plugin);
        }
        let play_ent = state.play_runtime.as_ref().unwrap().world.entities()[0];
        let play_x = state
            .play_runtime
            .as_ref()
            .unwrap()
            .world
            .get::<TransformComponent>(play_ent)
            .unwrap()
            .position
            .x;
        assert!(play_x > orig_x + 0.2);
        assert_eq!(
            state
                .play_runtime
                .as_ref()
                .unwrap()
                .voxels
                .get_block(IVec3::new(0, 0, 0)),
            BlockId::AIR
        );

        state.stop_play();
        assert!(state.play_runtime.is_none());
        let after_x = state
            .edit_runtime
            .world
            .get::<TransformComponent>(beacon)
            .unwrap()
            .position
            .x;
        assert_eq!(after_x, orig_x);
        assert_eq!(
            state.edit_runtime.voxels.get_block(IVec3::new(0, 0, 0)),
            BlockId::STONE
        );
    }

    #[test]
    fn mcp_workflow_reflects_schemas_mutates_and_undoes() {
        let mut plugin = TestPlugin;
        let ctx = EngineContext::new_headless().unwrap();
        let mut state = EditorState::new(ctx, &mut plugin).unwrap();
        let mut mcp = McpServer;

        let init = mcp
            .handle_line(
                &mut state,
                &mut plugin,
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            )
            .unwrap();
        assert!(init.contains("voxy-v2-mcp"));

        let list = mcp
            .handle_line(
                &mut state,
                &mut plugin,
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            )
            .unwrap();
        assert!(list.contains("entity.patch"));
        assert!(list.contains("schema.describe"));

        let schema = mcp
            .handle_line(
                &mut state,
                &mut plugin,
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"schema.describe","arguments":{"id":"core.transform"}}}"#,
            )
            .unwrap();
        assert!(schema.contains("position"));

        let patch = mcp
            .handle_line(
                &mut state,
                &mut plugin,
                r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"entity.patch","arguments":{"entity":0,"component":"core.name","field":"value","value":"RenamedBeacon"}}}"#,
            )
            .unwrap();
        assert!(patch.contains("ok"));
        let e0 = state.edit_runtime.world.entities()[0];
        assert_eq!(
            state.edit_runtime.world.get::<Name>(e0).unwrap().value,
            "RenamedBeacon"
        );

        let _ = mcp.handle_line(
            &mut state,
            &mut plugin,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"editor.undo","arguments":{}}}"#,
        );
        assert_eq!(
            state.edit_runtime.world.get::<Name>(e0).unwrap().value,
            "Beacon"
        );

        let _ = mcp.handle_line(
            &mut state,
            &mut plugin,
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"voxel.set","arguments":{"x":2,"y":3,"z":4,"block":5}}}"#,
        );
        assert_eq!(
            state.edit_runtime.voxels.get_block(IVec3::new(2, 3, 4)),
            BlockId::BRICK
        );

        let _ = mcp.handle_line(
            &mut state,
            &mut plugin,
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"editor.play","arguments":{}}}"#,
        );
        assert_eq!(state.mode, EditorMode::Play);
        let _ = mcp.handle_line(
            &mut state,
            &mut plugin,
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"editor.step","arguments":{"ticks":5}}}"#,
        );
        let _ = mcp.handle_line(
            &mut state,
            &mut plugin,
            r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"editor.stop","arguments":{}}}"#,
        );
        assert_eq!(state.mode, EditorMode::Edit);

        let pak_path = std::env::temp_dir().join("voxy_v2_mcp_test.pak");
        let pack_req = format!(
            r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"project.pack","arguments":{{"path":"{}"}}}}}}"#,
            pak_path.display()
        );
        let packed = mcp.handle_line(&mut state, &mut plugin, &pack_req).unwrap();
        assert!(packed.contains("ok"));
        let reader = v2_assets::PakReader::open(&pak_path).unwrap();
        let scene_bytes = reader.get("scene.v2.json").unwrap();
        assert!(String::from_utf8_lossy(scene_bytes).contains("Beacon"));
        let _ = std::fs::remove_file(&pak_path);

        let _ = dynamic_from_json(&parse_json("1").unwrap());
    }
}
