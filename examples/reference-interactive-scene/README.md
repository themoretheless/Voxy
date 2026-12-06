# Reference Non-Voxel Interactive Studio (`reference-interactive-scene`)

Non-voxel interactive product/architectural diorama demonstrating general 3D authoring:
- Custom `<model>.import.json` import sidecar (`sculpture.obj.import.json` with `uniform_scale: 1.5`).
- Compliant `DistanceSpring` physical joint (`game.physics-joint.v1`) suspending a studio pendant lamp from an overhead rig.
- Motorized display turntable (`game.angular-motion.v1`) and lit material presets (`editor.material.v1`).
- Interactive UI camera preset switching (`main.scene.json` <-> `closeup.scene.json`) + `voxy.ui.hide` banner dismissal.

## Run
```bash
cargo run -p voxy_app --bin voxy_player -- examples/reference-interactive-scene
cargo run -p voxy_app --bin voxy_player -- examples/reference-interactive-scene --headless --ticks 30
```
