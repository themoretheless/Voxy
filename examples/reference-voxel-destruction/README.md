# Reference Voxel Outpost & Destruction (`reference-voxel-destruction`)

Complete voxel outpost & dynamic destruction showcase built on Voxy schemas:
- Modular voxel wall segments (`prefabs/voxel_column.prefab`) with collision layers (`game.collision-layers.v1`).
- Dynamic breaching charge (`game.liquid-body.v1` + `game.liquid-mass.v1`) impacting the fortified wall and blast sensor (`game.box-trigger.v1`).
- Volumetric dust/smoke fog (`scene.fog.v1`), sapper character (`game.character.v1`), and spatial rumble audio (`audio/rumble.wav`).
- The wall is built from 1 m prefab blocks (`editor.model.v1` + `game.box.v1`) and a liquid charge, not from the
  `voxy_world` voxel runtime: the scene runtime used by Play and by `voxy_player` has no voxel world yet.
- Paired with an atomic `physics_voxel::plan_explosion` + `World::commit` breach test (`crates/voxy_app/tests/reference_player.rs`).

## Run
```bash
cargo run -p voxy_app --bin voxy_player -- examples/reference-voxel-destruction
cargo run -p voxy_app --bin voxy_player -- examples/reference-voxel-destruction --headless --ticks 30
```
