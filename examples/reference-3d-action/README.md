# Reference 3D Action Arena (`reference-3d-action`)

Complete reference 3D action game authored exclusively with public Voxy schemas:
- Swept character controller (`game.character.v1`) + smooth follow camera (`game.follow-camera.v1`).
- The amber arena scout follows a planned route from (1, 3) to (3, 3) on the arena floor.
- Kinematic moving shuttle platform (`game.kinematic-body.v1`) and spinning beacon (`game.angular-motion.v1`).
- Reusable obstacle prefab (`prefabs/obstacle.prefab`) instantiated with per-instance overrides.
- Goal trigger zone (`game.box-trigger.v1`), directional sun shadow (`editor.light.v1`, `editor.directional-shadow.v1`), and spatial audio (`game.audio-source.v1`).
- Multi-scene UI transition (`main.scene.json` -> `victory.scene.json` via `voxy.scene.load:victory.scene.json`).

## Run
```bash
cargo run -p voxy_app --bin voxy_player -- examples/reference-3d-action
cargo run -p voxy_app --bin voxy_player -- examples/reference-3d-action --headless --ticks 30 --key W
```
