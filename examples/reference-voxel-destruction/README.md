# River Run

Guide the keeper across the river. Move with **WASD** and jump with **Space**.
Walk up to the wall. Click **Clear wall** and **Lay bridge**, then walk through
the opening toward the lanterns. **Repair wall** closes the gate after you pass.
Choose **Trail complete** to visit the lookout. **Crossing** and **Reset** return
to a fresh crossing.

## Try editing

The wall and bridge are one-metre cells. A button's `game.voxel-edit.v1`
component describes the inclusive integer cell range and whether it should
be occupied. Edits commit to a small `voxy_world` world and toggle the
corresponding meshes and colliders together. The active flags in the scene
carry occupancy through a save and restore. Keep block centres on half-metres
and preserve the unit boxes when adding cells. This sample uses a bounded
layout of authored cells.

## Play and save

Open `project.voxy` in Voxy. **F6** starts and stops Play in the editor.
In the standalone player, **P** pauses, **F5** saves and **F6** loads the
quick slot. The supplied art, sound and font are covered by [CC0](LICENSE.md).

From the engine repository, run the sample or reproduce the test route.

```sh
cargo run --locked -p voxy_app --bin voxy_player -- examples/reference-voxel-destruction
cargo run --locked -p voxy_app --bin voxy_player -- examples/reference-voxel-destruction --replay tools/reference_games/river-run.json
```
