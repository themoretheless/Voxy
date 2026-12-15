# Atelier

Compare the **Jade**, **Copper** and **Pearl** finishes on the rotating trefoil.
Click the title banner to dismiss it. Use **Detail** to move closer, then
**Gallery** to return. Changing views starts the new scene in Jade.
Use **Tab** or **Shift+Tab** to focus a control and **Enter** to activate it.

## Try editing

In `main.scene.json`, the three finishes share a rotating parent.
Each button uses a scene switch to activate exactly one finish. Adjust the
material colours, the turntable speed or the spring that suspends the lamp.
The second view has its own camera in `closeup.scene.json`.

## Play and save

Open `project.voxy` in Voxy. **F6** starts and stops Play in the editor.
In the standalone player, **P** pauses, **F5** saves and **F6** loads the
quick slot. The supplied art, sound and font are covered by [CC0](LICENSE.md).

From the engine repository, run the sample or reproduce the test route.

```sh
cargo run --locked -p voxy_app --bin voxy_player -- examples/reference-interactive-scene
cargo run --locked -p voxy_app --bin voxy_player -- examples/reference-interactive-scene --replay tools/reference_games/atelier.json
```
