#!/usr/bin/env python3
"""Verify graph playback from a project and a relocated desktop game."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

if __package__:
    from .qualify_desktop import ROOT, compare, digest, png_identity, require, same_slot, write_json
else:
    from qualify_desktop import ROOT, compare, digest, png_identity, require, same_slot, write_json

GRAPH = "editor.model-animation-graph.v1"
MODEL = "editor.model.v1"
VIEW = [960, 540]
SPLIT = 13
STEPS = 55


def binding():
    return {
        "document": {
            "entry": 0,
            "states": [{"name": name, "node": i} for name, i in
                       [("Rest", 0), ("Run", 2), ("Walk", 1)]],
            "transitions": [
                {"from": 0, "to": 1, "condition": {"type": "trigger", "param": "go"},
                 "curve": "smooth_step", "duration": .5},
                {"from": 1, "to": 2, "condition": {"type": "phase_at_least", "phase": .08},
                 "duration": .35, "interruptible": True, "sync": {"mode": "preserve"}},
            ],
        },
        "parameters": {"go": {"bool": True}},
    }


def fixture(editor, path):
    subprocess.run([editor, "--create-project", path, "Animation"], check=True, timeout=90,
                   stdout=subprocess.PIPE)
    source = ROOT / "crates/voxy_render/examples/assets/fox/Fox.glb"
    (path / "fox.glb").write_bytes(source.read_bytes())
    write_json(path / "assets.json", {
        "version": 1, "assets": [{"asset": "fox", "source": "fox.glb"}]})
    camera = {"legacy": False, "perspective": True, "target": [0, .4, 0],
              "distance": 2.9, "yaw": 1.33, "pitch": .17}
    obj = {"id": "fox", "parent": None, "name": "Fox", "active": True,
           "translation": [0, 0, 0], "rotation": [0, 0, 0, 1], "scale": [.01] * 3,
           "components": {MODEL: "fox", GRAPH: binding(), "editor.camera.v1": camera}}
    return write_json(path / "main.scene.json", {"version": 1, "objects": [obj]})


def graph_state(slot):
    raw = slot.read_bytes()
    require(raw.startswith(b"VOXYSAV1"), "missing game slot")
    objects = json.loads(raw[40:])["scene"]["scene"]["objects"]
    return next(o for o in objects if o["id"] == "fox")["components"][GRAPH]


def reject_invalid(editor, player, scene, descriptor, tape, package):
    """Invalid bindings must not publish a package, even for dormant owners."""
    original = scene.read_bytes()
    try:
        for case in ("clip", "inactive", "type", "root", "orphan"):
            doc = json.loads(original)
            obj = doc["objects"][0]
            components = obj["components"]
            if case in ("clip", "inactive"):
                components[GRAPH]["document"]["states"][2]["node"] = 37
                obj["active"] = case != "inactive"
            elif case == "type":
                components[GRAPH]["parameters"]["go"] = {"int": 1}
            elif case == "root":
                components["editor.model-animation.v1"] = {
                    "clip": 1, "speed": 1., "root_motion_rotation": True}
            else:
                del components[MODEL]
            write_json(scene, doc)
            for cmd in ([editor, "--validate-project", descriptor],
                        [editor, "--build-project", descriptor, package],
                        [player, descriptor, "--replay", tape]):
                result = subprocess.run(cmd, capture_output=True, timeout=90)
                require(0 < result.returncode < 100 and b"panicked" not in result.stderr and
                        not package.exists(), f"{case} was not rejected cleanly via {cmd}")
    finally:
        scene.write_bytes(original)


def qualify(binary, output, work, capture):
    suffix = ".exe" if os.name == "nt" else ""
    editor = binary / ("voxy_editor" + suffix)
    player = binary / ("voxy_player" + suffix)
    source = work / "Scene"
    scene = fixture(editor, source)
    original = digest(scene)
    package = work / "Game file.voxypkg"
    descriptor = source / "project.voxy"
    steps = [0, 1, 6, 7, SPLIT, 28, 35, STEPS]

    def run(*command):
        result = subprocess.run([str(x) for x in command], check=False, cwd=work,
                                capture_output=True, timeout=180)
        if result.returncode:
            raise RuntimeError(f"{command} failed: {result.stderr.decode(errors='replace')[-2000:]}")
        return result.stdout

    def tape(name, start, end):
        return write_json(output / (name + ".json"), {
            "version": 1, "viewport": VIEW, "ticks": end - start, "watch": ["fox"],
            "samples": [tick-start for tick in steps if start <= tick <= end]})

    full = tape("all", 0, STEPS)
    first = tape("start", 0, SPLIT)
    rest = tape("resume", SPLIT, STEPS)

    def check(label, executable, args, script, load=None):
        slot = output / (label + ".slot")
        inputs = ["--load", load] if load else []
        state = json.loads(run(executable, *args, "--replay", script, *inputs, "--save", slot))
        if executable == editor:
            edit = "--project" in args
            require(state["editor_play"] == edit and state["authoring_restored"] == edit,
                    "wrong host or authoring not restored")
        return state["replay"], slot

    reject_invalid(editor, player, scene, descriptor, full, package)
    run(editor, "--validate-project", descriptor)
    run(editor, "--build-project", descriptor, package)
    play, baseline = check("play", editor, ["--project", source], full)
    direct, end = check("direct", player, [descriptor], full)
    compare(play, direct, "Play and player")
    same_slot(baseline, end)
    a, saved = check("play-pause", editor, ["--project", source], first)
    b, other = check("player-pause", player, [descriptor], first)
    compare(a, b, "pause during interrupted fade")
    same_slot(saved, other)
    active = graph_state(saved)
    require(active["parameters"]["go"]["bool"] is False, "trigger remained set")
    mid = active["clock"]
    require(mid["current"] == 2 and mid["fade"]["source"] == 1 and
            len(mid["fade"]["frozen"]) > 10, "no interrupted skeletal fade")
    finished = graph_state(end)["clock"]
    require(finished["current"] == 2 and "fade" not in finished and
            finished["clocks"][2] != mid["clocks"][2], "target did not finish or move")
    from_project, imported = check("project-resume", editor, ["--project", source], rest, other)
    same_slot(baseline, imported)
    if capture:
        window = output / "play.png"
        report = output / "frame.json"
        run(editor, "--project", source, "--replay", full, "--frame-report", report,
            "--msaa4", "--frame-png", window)
        native = json.loads(report.read_bytes())
        require(native["editor_play"] and native["authoring_restored"], "Play window restore")
        compare(play, native["replay"], "window replay")
    require(digest(scene) == original, "Play or build changed graph inputs")
    archive = work / "mid-fade.voxyedr"
    roundtrip = output / "from-editor-archive.slot"
    run(editor, "--project", descriptor, "--import-slot", saved, archive)
    source.rename(work / "offline")
    run(editor, "--package", package, "--export-slot", archive, roundtrip)
    same_slot(saved, roundtrip)
    resumed_player, p_end = check("resumed-player", player, [package], rest, saved)
    resumed_play, e_end = check("resumed-play", editor, ["--package", package], rest, other)
    compare(resumed_play, resumed_player, "resuming in the other host")
    compare(from_project, resumed_player, "resuming in Play")
    same_slot(baseline, p_end)
    same_slot(baseline, e_end)
    compare([dict(row, step=row["step"]-SPLIT) for row in play if row["step"] >= SPLIT],
            resumed_player, "continuous versus resumed")
    (output / "graph.vpak").write_bytes(package.read_bytes())
    result = dict(rejected_invalid_bindings=5, samples=len(play), split=SPLIT, ticks=STEPS, frozen_joints=len(mid["fade"]["frozen"]),
                  interrupted_slot=digest(saved), final_slot=digest(end), package=digest(package),
                  scene_blake3=play[-1]["scene_blake3"], clip_clocks=finished["clocks"])
    if capture:
        for label, script, extra in [("direct", full, []), ("resumed", rest, ["--load", saved]),
                                     ("pause", first, [])]:
            path = output / (label + ".png")
            run(player, package, "--replay", script, *extra, "--capture", path)
            result[label + "_png"] = png_identity(path, VIEW)
        result["play_png"] = png_identity(window, VIEW)
        require(result["direct_png"] != result["pause_png"], "unchanged rendered pose")
        require(result["direct_png"] == result["resumed_png"] == result["play_png"],
                "Play, player and resumed pixels differ")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--capture", action="store_true")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="voxy-graph-") as tmp:
        result = qualify(args.bin.resolve(), args.output.resolve(), Path(tmp), args.capture)
        write_json(args.output / "summary.json", result)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
