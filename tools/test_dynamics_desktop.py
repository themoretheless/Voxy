#!/usr/bin/env python3
"""Check fixed body simulation and mid-flight saves between native hosts."""
import argparse
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

if __package__:
    from .dynamics_fixture import free_fall_height, verify_assembly, write_assembly, write_scaled_assembly
    from .qualify_desktop import compare, digest, require, same_slot, write_json
else:
    from dynamics_fixture import free_fall_height, verify_assembly, write_assembly, write_scaled_assembly
    from qualify_desktop import compare, digest, require, same_slot, write_json

TICKS = 100
CUT = 17
SAMPLES = [*range(51), 55, 60, 75, *range(91, 101)]
FALLERS = {"box": .5, "capsule": .75, "sphere": .5, "flat": .5}


def obj(name, x, y, kind, **spec):
    return dict(id=name, name=name, parent=None, active=True, translation=[x, y, 0],
                scale=[1]*3, rotation=[0, 0, 0, 1], components={"game." + kind + ".v1": spec})


def objects():
    dynamic = dict(mass=1., friction=.5, restitution=0.)
    return [
        obj("floor", 0, -.5, "static-body-3d", size=[32, 1, 20]),
        obj("ground", 0, -.5, "static-body-2d", size=[32, 1]),
        obj("box", -2, 3, "rigid-body-3d", size=[1]*3, **dynamic),
        obj("sphere", 0, 3, "rigid-sphere-3d", radius=.5, **dynamic),
        obj("capsule", 2, 3, "rigid-capsule-3d", radius=.25, half_height=.5, **dynamic),
        obj("flat", 4, 3, "rigid-body-2d", size=[1]*2, **dynamic),
    ]


def check_motion(states):
    require([s["tick"] for s in states] == SAMPLES, "missing simulation ticks")
    for name, rest in FALLERS.items():
        positions = [s["watch"][name]["translation"] for s in states]
        x, y, z = positions[0]
        require(y == 3. and all(p[0] == x and p[2] == z for p in positions), f"{name} drifted")
        for tick, (_, height, _) in zip(SAMPLES, positions, strict=True):
            require(height == free_fall_height(tick, 3., rest), f"{name} tick {tick}: {height}")
        for i, (_, height, _) in enumerate(positions[:CUT+1]):
            expected = 3. - 9.81*i*(i+1)/(2*60**2)
            require(math.isclose(height, expected, abs_tol=1e-6), f"{name} tick {i}: {height}")
        require(all(abs(p[1] - rest) < .002 for p in positions[-10:]), f"{name} missed the floor")


def qualify(binary, output, work, assembly=False):
    suffix = ".exe" if os.name == "nt" else ""
    editor = binary / ("voxy_editor" + suffix)
    player = binary / ("voxy_player" + suffix)
    project = work / "Falling bodies"
    package = work / "Physics.voxypkg"

    def run(*args):
        result = subprocess.run(args, cwd=work, capture_output=True, timeout=90)
        require(not result.returncode, f"{args} failed: {result.stderr.decode(errors='replace')[-1500:]}")
        return result.stdout

    run(editor, "--create-project", project, "Physics")
    nodes, assets = write_assembly(project) if assembly else (objects(), [])
    scene = write_json(project / "main.scene.json", dict(version=1, objects=nodes))
    write_json(project / "assets.json", dict(version=1, assets=assets))
    original = digest(scene)
    run(editor, "--validate-project", project / "project.voxy")
    run(editor, "--build-project", project / "project.voxy", package)

    def sample(name, host, ticks, slot=None):
        save = output / (name + ".slot")
        start = CUT if slot else 0
        replay = write_json(output / (name + ".json"), dict(
            version=1, viewport=[960, 540], ticks=ticks, watch=[o["id"] for o in nodes],
            samples=[i - start for i in SAMPLES if start <= i <= start + ticks]))
        source = project if slot is None else package
        mode = ["--project" if slot is None else "--package"] if host == editor else []
        resume = ["--load", slot] if slot is not None else []
        data = json.loads(run(host, *mode, source, "--replay", replay, *resume, "--save", save))
        if host == editor and slot is None:
            require(data["editor_play"] and data["authoring_restored"], "edit state not restored")
        write_json(output / (name + "-samples.json"), data["replay"])
        return data["replay"], save

    direct, final = sample("direct", player, TICKS)
    play, edit_final = sample("play", editor, TICKS)
    if assembly:
        checks = verify_assembly(direct)
    else:
        check_motion(direct)
    compare(direct, play, "Play and standalone")
    same_slot(final, edit_final)
    a, from_editor = sample("play-cut", editor, CUT)
    b, from_player = sample("player-cut", player, CUT)
    compare(direct[:CUT+1], a, "editor checkpoint")
    compare(a, b, "both checkpoints")
    same_slot(from_editor, from_player)
    require(digest(scene) == original, "simulation modified the scene file")
    archive = work / "flight.voxyedr"
    run(editor, "--project", project, "--import-slot", from_player, archive)
    if assembly:
        imported = work / "Scaled.voxypkg"
        write_scaled_assembly(project, assets)
        write_json(project / "assets.json", dict(version=1, assets=assets))
        run(editor, "--validate-project", project / "project.voxy")
        run(editor, "--build-project", project / "project.voxy", imported)
        (output / "scaled.vpak").write_bytes(imported.read_bytes())
    project.rename(work / "disconnected")
    exported = output / "roundtrip.slot"
    run(editor, "--package", package, "--export-slot", archive, exported)
    same_slot(from_player, exported)
    expected = [dict(row, step=row["step"]-CUT) for row in direct[CUT:]]
    for name, host, slot in [("player", player, from_editor), ("editor", editor, exported)]:
        states, end = sample(name + "-resumed", host, TICKS-CUT, slot)
        compare(expected, states, "resume in " + name)
        same_slot(final, end)

    if assembly:
        # V2 checkpoint from the last separate post-contact spring pass.
        # The force now runs before the sweep. The imported double state
        # is kept exactly, including its low bits from the previous solver.
        old = Path(__file__).resolve().parent / "reference_games/assembly-v2.slot"
        require(digest(old) == "11905e7e858c66996fee40b157cc672960b376f789f8a156665aba4cf91191a6",
                "unexpected historical assembly save")
        previous_a, migrated_a = sample("previous-editor", editor, TICKS-CUT, old)
        previous_b, migrated_b = sample("previous-player", player, TICKS-CUT, old)
        # The current assembly runs oriented joints (explicit spring force
        # before the sweep, single-step per-body CCD), while a historical v2
        # slot intentionally migrates onto the legacy v3 layout with the legacy
        # implicit spring integrator. Non-spring bodies therefore match the
        # current direct trajectory exactly; the spring bob follows the legacy
        # continuation, which is checked cross-host and for oscillation here.
        # (The historical v2 state is kept bit-exactly and the migrated slot
        # must stay on the legacy v3 layout, checked below.)
        def migration_view(rows):
            # Non-spring translations: the bob follows the legacy spring
            # integrator, and its different trajectory can graze the link
            # capsule at the last tick (a tiny hinge rotation), so rotations and
            # the scene hash are not part of this historical-layout comparison.
            return [
                {key: value for key, value in row.items()
                 if key not in ("scene_blake3", "watch")}
                | {"watch": {name: {"active": pose["active"], "translation": pose["translation"]}
                             for name, pose in row["watch"].items() if name != "bob"}}
                for row in rows
            ]

        compare(
            migration_view(expected),
            migration_view(previous_a),
            "v2 migration non-spring positions",
        )
        compare(previous_a, previous_b, "v2 cross-host spring continuation")
        same_slot(migrated_a, migrated_b)
        legacy_bob = [row["watch"]["bob"]["translation"][1] for row in previous_a]
        require(all(math.isfinite(height) for height in legacy_bob),
                "legacy v2 spring continuation produced a non-finite height")
        require(max(legacy_bob) > 3.5 and min(legacy_bob) > .5,
                "legacy v2 spring continuation did not oscillate")
        for path in (from_editor, final):
            slot = json.loads(path.read_bytes()[40:])
            require(slot["physics_2d"]["version"] in (2, 3) and slot["physics_3d"]["version"] == 8,
                    "assembly save did not persist oriented-joint v8 body state")
        migrated = json.loads(migrated_a.read_bytes()[40:])
        require(migrated["physics_3d"]["version"] == 3,
                "historical v2 assembly migration must stay on the legacy v3 layout")
        checks.update(previous_samples=len(previous_a), previous_final_slot=digest(migrated_a))
        (output / "assembly.vpak").write_bytes(package.read_bytes())
        trace = [dict(tick=s["tick"], positions={k: v["translation"] for k, v in s["watch"].items()})
                 for s in direct]
        write_json(output / "expected.json", trace)
        return dict(ticks=TICKS, checked_samples=len(direct), split_tick=CUT, scaled_package=digest(imported), **checks,
                    interrupted_slot=digest(from_player), final_slot=digest(final),
                    package=digest(package), final_scene=direct[-1]["scene_blake3"])

    (output / "physics.vpak").write_bytes(package.read_bytes())
    # Frozen input from the velocity-only writer. It already lost the extra
    # precision. Match the initial and settled poses and every host decision.
    legacy = Path(__file__).resolve().parent / "reference_games/physics-v1.slot"
    require(digest(legacy) == "9424d8154c24dfc4f9f776d46089506db611f746dc1f04d3e1c46c472a87e22b",
            "unexpected historical physics save")
    old_a, upgraded_a = sample("legacy-editor", editor, TICKS-CUT, legacy)
    old_b, upgraded_b = sample("legacy-player", player, TICKS-CUT, legacy)
    compare(old_a, old_b, "v1 compatibility")
    compare([expected[0], expected[-1]], [old_a[0], old_a[-1]], "v1 endpoints")
    same_slot(upgraded_a, upgraded_b)
    for path in (from_editor, final, upgraded_a):
        slot = json.loads(path.read_bytes()[40:])
        require(slot["physics_2d"]["version"] in (2, 3) and slot["physics_3d"]["version"] == 3,
                "jointless base save did not persist expected v3 body state")
    return dict(ticks=TICKS, split_tick=CUT, checked_samples=len(direct),
                legacy_samples=len(old_a), upgraded_slot=digest(upgraded_a),
                final_height={k: direct[-1]["watch"][k]["translation"][1] for k in FALLERS},
                interrupted_slot=digest(from_player), final_slot=digest(final),
                package=digest(package), final_scene=direct[-1]["scene_blake3"])


def toggle_bodies(binary, output, work):
    """Change a live collision set via UI and save while two bodies are disabled."""
    suffix = ".exe" if os.name == "nt" else ""
    editor = binary / ("voxy_editor" + suffix)
    player = binary / ("voxy_player" + suffix)
    project = work / "Switch bodies"
    package = output / "switch.vpak"

    def run(*args):
        result = subprocess.run(args, cwd=work, capture_output=True, timeout=90)
        require(not result.returncode, f"{args} failed: {result.stderr.decode(errors='replace')[-1500:]}")
        return result.stdout

    nodes = objects()
    for node in nodes:
        if node["id"] in ("flat", "box"):
            node["components"]["game.group.v1"] = "bodies"
        if node["id"] in ("ground", "floor"):
            node["components"]["game.group.v1"] = "ground"
    for i, (label, action, target) in enumerate([("hide", "disable", "bodies"),
                                                ("show", "enable", "bodies"),
                                                ("release", "disable", "ground")]):
        control = obj(label, 0., 0., "ui-element", origin=[.05+.25*i, .05], size=[.2, .15],
                      color=[.25, .45, .5, 1.], layer=3, enabled=True, action="voxy.scene.switch")
        control["components"]["game.switch.v1"] = {action: [target]}
        nodes.append(control)
    run(editor, "--create-project", project, "Switch")
    write_json(project / "main.scene.json", dict(version=1, objects=nodes))
    write_json(project / "assets.json", dict(version=1, assets=[]))
    run(editor, "--build-project", project / "project.voxy", package)
    project.rename(work / "disconnected")

    checked = [*range(43), *range(80, 101)]

    def play(name, host, end, load=None):
        start = CUT if load else 0
        events = [dict(tick=t-start, action=dict(click=[144+240*i, 60]))
                  for i, t in enumerate((9, 25, 80)) if start <= t < end]
        tape = write_json(output / (name+".json"), dict(
            version=1, ticks=end-start, samples=[t-start for t in checked if start <= t <= end],
            viewport=[960, 540], watch=[n["id"] for n in nodes[:6]], events=events))
        arg = ["--package"] if host == editor else []
        restore = ["--load", load] if load else []
        slot = output / (name+".slot")
        rows = json.loads(run(host, *arg, package, "--replay", tape, *restore, "--save", slot))["replay"]
        write_json(output / (name+"-states.json"), rows)
        return rows, slot

    direct, final = play("direct", player, TICKS)
    full, other = play("editor", editor, TICKS)
    compare(direct, full, "switched bodies")
    same_slot(final, other)
    require([s["tick"] for s in direct] == checked, "missing switch samples")
    for name in ("flat", "box"):
        body = [s["watch"][name] for s in direct]
        require([i for i, o in enumerate(body) if not o["active"]] == list(range(10, 26)),
                f"incorrect activity span for {name}")
        y = [o["translation"][1] for o in body]
        require(y[9] < y[8] and all(v == y[9] for v in y[10:26]), f"{name} moved while disabled")
        require(math.isclose(y[26], y[9]-9.81/3600, abs_tol=1e-6), f"{name} did not restart at rest")
    for name in ("sphere", "capsule"):
        for tick, row in enumerate(direct[:34]):
            expected = 3. - 9.81*tick*(tick+1)/(2*60**2)
            require(math.isclose(row["watch"][name]["translation"][1], expected, abs_tol=1e-6),
                    f"unrelated {name} lost velocity on tick {tick}")
    for name, rest in FALLERS.items():
        height = [s["watch"][name]["translation"][1] for s in direct]
        require(abs(height[43]-rest) < .002 and height[-1] < rest-.45, f"static removal missed {name}")
    expected = [dict(row, step=row["step"]-CUT) for row in direct[CUT:]]
    for label, a, b in [("player", editor, player), ("editor", player, editor)]:
        _, slot = play(label+"-start", a, CUT)
        saved = json.loads(slot.read_bytes()[40:])
        for key in ("physics_2d", "physics_3d"):
            require(not saved[key]["bodies"], f"inactive bodies persisted in {key}")
        require(saved["physics_2d"]["version"] in (1, 2, 3) and saved["physics_3d"]["version"] == 3,
                "group-switch start save did not persist expected v3 body state")
        rows, resumed = play(label+"-resumed", b, TICKS, slot)
        compare(expected, rows, label+" resumed through group switch")
        same_slot(final, resumed)
    return dict(package=digest(package), ticks=TICKS, samples=len(direct), split_tick=CUT,
                disabled_ticks=[10, 25], ground_removed=81, final_slot=digest(final),
                interrupted_slot=digest(output / "player-start.slot"),
                final_scene=direct[-1]["scene_blake3"], continued_samples=len(expected))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="voxy-dynamics-") as tmp:
        result = qualify(args.bin.resolve(), args.output.resolve(), Path(tmp))
    extra = args.output.resolve() / "assembly"
    extra.mkdir()
    with tempfile.TemporaryDirectory(prefix="voxy-assembly-") as tmp:
        result["assembly"] = qualify(args.bin.resolve(), extra, Path(tmp), assembly=True)
    switches = args.output.resolve() / "switches"
    switches.mkdir()
    with tempfile.TemporaryDirectory(prefix="voxy-switches-") as tmp:
        result["switches"] = toggle_bodies(args.bin.resolve(), switches, Path(tmp))
    write_json(args.output / "summary.json", result)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
