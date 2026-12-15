# Build a Voxy game in Rust

This small desktop game moves a triangle using a Rust behavior owned by the game.
Its Cargo workspace has its own lockfile. You can change the behavior, open the
project in the editor and ship a matching executable and asset package without
editing Voxy sources.

## Create an independent project

Open **Rust game…** in the Voxy project chooser. Choose a new folder name,
the parent directory and the Voxy source directory that contains `crates` and
`vendor`. **Create Rust game** copies the starter into its own folder. Use
**Open Cargo.toml…** to return later. Opening a file leaves Cargo idle.

For the command line, use Python 3.9 or later from a trusted Voxy checkout.

```sh
python3 tools/create-rust-game.py "$HOME/My Voxy Game"
cd "$HOME/My Voxy Game"
```

If you already have the generated project, start with the next section. The
generator only writes starter files. It refuses existing directories and never
runs Cargo or the generated program. Review Rust code and dependencies before
building a project you received from someone else.

The generated `Cargo.toml` records absolute paths to the local Voxy checkout,
including its patched wgpu crates. Keep that checkout for development. If it
moves, adjust all four paths in the game's manifest. Keep `Cargo.lock` with
the game. The first build may download the pinned Rust toolchain, Cargo
packages and a Git dependency. Use the same native desktop build dependencies
as the Voxy editor.

## Edit and run

In the Rust window, edit `src/main.rs` and save with Ctrl/Cmd+S.
**Build & open…** starts a release build after you confirm that you trust
the code. Cargo may run build scripts. **Offline build** passes `--offline`
to Cargo and requires cached dependencies. Install the toolchain first.
The log shows the latest compiler messages. Close the game editor before
building another version. You can also start the source editor with
`voxy_editor --rust-game /path/to/project.voxy`.

In the game editor, F6 starts Play. The triangle reverses after two seconds.
Press Ctrl/Cmd+P to pause, then Ctrl/Cmd+period to advance one tick. F3
shows the selected object's local position, tick count and Pause, Resume
and Step controls. F6 restores the authored scene. Use F5 to save scene
changes before choosing **Build saved game**, then **Run built game**.

Run these commands from the game directory. The commands also work inside
`examples/host-game` using its relative paths.

```sh
cargo build --locked
cargo run --locked -- --check project.voxy
cargo run --locked -- --behavior-check project.voxy
cargo run --locked -- --editor project.voxy
cargo run --locked -- --game project.voxy
```

`--check` runs 120 fixed steps without a window. Look for `GAME CHECK PASS`
and a triangle at approximately x = 2 in `GAME STATE`. Set `speed` under
`sample.move.v1` in `main.scene.json` to -1 to reverse it. Change
`Move::fixed_update` in `src/main.rs` to customize the Rust behavior.
`game_host()` registers the component, attaches behaviors and supplies a codec
for their saved state. `--behavior-check` tests the behavior checkpoint codec.

The project's executable registers the game-specific types. It opts into
in-editor export through `run_editor_with_host_factory`. Each build uses
a fresh registry and behavior setup. The executable must support launching
its own adjacent package and `--package FILE --game`.

## Ship the game

The editor creates a new `game.vpak` and a matching `game.app` on macOS
or `game.portable` directory on Linux and Windows. It numbers subsequent
builds. Copy the entire application or directory to the target machine.
The CLI equivalent for an existing archive is
`host-game --bundle game.vpak MyGame.portable` (use `MyGame.app` on macOS).
The macOS signature is ad hoc for local testing. Add the notices for all
your dependencies and complete platform signing before distribution.

With Cargo's default target directory on macOS or Linux, run the following
once for a fresh output directory. On Windows use `host-game.exe` and the
corresponding PowerShell file commands. If you set `CARGO_TARGET_DIR`, use
that directory in place of `target`.

```sh
cargo build --release --locked
mkdir dist
cp target/release/host-game dist/
dist/host-game --build project.voxy dist/game.vpak
dist/host-game --package-check dist/game.vpak
dist/host-game --embedded-game-check
dist/host-game
```

Export refuses to overwrite a package. Use a fresh output path for each
build. Distribute the matching executable and `game.vpak` together. A launch
without arguments finds the package next to the executable, independently of
the working directory. `--package FILE` also accepts `--game`, `--game-check`
or `--game-native-smoke`. The package contains resources and a launch
descriptor. The Rust code is linked into the executable. No checkout or Cargo
is required on the target machine.

For macOS bundles, run
`tools/macos/package-game.sh BINARY GAME.vpak OUTPUT.app --direct` from Voxy.
For Linux and Windows use
`python3 tools/package-desktop-game.py --platform linux BINARY GAME.vpak OUTPUT.zip`
with the corresponding native binary and platform (`linux` or `windows`).

## Smoke test for maintainers

From Voxy, run `python3 tools/test-rust-game.py` and repeat with `--release`.
Each test creates its own external project, builds it with `--locked`, checks
behavior, moves the project out of reach and runs the packaged game from
another working directory. It also rejects an invalid speed, duplicate
export and truncated package. Set an absolute `CARGO_TARGET_DIR` to reuse a
build cache. These headless checks do not qualify a GPU or a native window.
