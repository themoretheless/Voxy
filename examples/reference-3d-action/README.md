# Sky Relay

Run through the three gold rings in sequence. Hold **W** to run forward and
tap **Space** just after leaving the pad to clear the hurdle. Head diagonally
forward and right to the second ring, then turn left to find the third.
Use **Relay complete** to see the trophy and **Play again** to start another run.
**Podium** previews the finish. **Reset** restarts the course at any time.

## Try editing

Open `main.scene.json` in the project. The runner uses a character controller
and a follow camera. The amber scout has its own route. Each ring pairs a box
trigger with a switch that activates the next group and its score label.
Move a ring with its trigger, or change the jump and camera settings.
The podium lives in `victory.scene.json`.

## Play and save

Open `project.voxy` in Voxy. **F6** starts and stops Play in the editor.
In the standalone player, **P** pauses, **F5** saves and **F6** loads the
quick slot. The supplied art, sound and font are covered by [CC0](LICENSE.md).

From the engine repository, run the sample or reproduce the test route.

```sh
cargo run --locked -p voxy_app --bin voxy_player -- examples/reference-3d-action
cargo run --locked -p voxy_app --bin voxy_player -- examples/reference-3d-action --replay tools/reference_games/sky-relay.json
```
