#!/usr/bin/env python3
"""Exercise a real editor window with the live commands and inspect F3 frame evidence."""
import argparse
import json
import math
import os
from pathlib import Path
import struct
import subprocess
import sys
import time

if __package__:
    from .qualify_desktop import GAMES, digest, require, write_json
else:
    from qualify_desktop import GAMES, digest, require, write_json


# Check the expanded template, including prefab members and the environment.
# A partial scene can produce plausible frame rates despite missing geometry.
SCENES = {"sky-relay": ("sun", 34, 10, 10), "river-run": ("outpost-env", 44, 6, 21),
          "atelier": ("studio-rig", 16, 5, 5)}


def complete(game, state):
    profile = state["profiler"]
    actual = (state["selectedObjectId"], state["objectCount"], profile["gpuResidentModels"],
              profile["renderInstances"])
    return actual == SCENES[game]


def verify(state, metal):
    report = state["profiler"]
    data = report["presentation"]
    require(data["intervals"] == len(data["submissionIntervalsUs"]) == 120, "short submission trace")
    intervals = data["submissionIntervalsUs"]
    rate = data["submittedFpsX10"]
    require(all(type(t) is int and t > 0 for t in intervals), "invalid intervals")
    require(abs(rate - 10_000_000 * len(intervals) / sum(intervals)) < 1.5, "inconsistent submission rate")
    require(data["submissionP99Us"] == sorted(intervals)[math.ceil(.99 * len(intervals)) - 1],
            "wrong submission p99")
    require(report["mean"]["surfaceAcquireUs"] > 0, "surface acquisition not measured")
    if metal:
        require(data["displayClock"], "no Metal callbacks")
    if not data["displayClock"] or data["missing"] + data["skipped"] + data["invalid"] > 0:
        require(data["displayFpsX10"] is None and data["displayP99Us"] is None,
                "unverified display FPS published")
    else:
        require(data["displayFpsX10"] > 0 and data["displayP99Us"] > 0, "missing display result")
    return data


def run(options, game):
    root = options.output / game
    root.mkdir()
    project = root / "project"
    live = root / "live"
    env = dict(os.environ, HOME=str(root), VOXY_EDITOR_LIVE_DIR=str(live), VOXY_UNATTENDED_WINDOW="1",
               VOXY_GAME_SMOKE_KEEP_VISIBLE="1", XDG_DATA_HOME=str(root / "data"))
    subprocess.run([options.editor, "--create-project", project, game, "--template", game],
                   cwd=root, env=env, timeout=120, check=True)
    scene = project / "main.scene.json"
    original = digest(scene)

    def wait(path, check):
        deadline = time.monotonic() + options.timeout
        while time.monotonic() < deadline:
            require(proc.poll() is None, f"editor exited with {proc.returncode}, see {root / 'editor.log'}")
            try:
                doc = json.loads(path.read_bytes())
            except FileNotFoundError:
                doc = None
            if doc and check(doc):
                return doc
            time.sleep(.05)
        raise RuntimeError(f"{game} timed out waiting for {path.name}")

    def status(check):
        return wait(live / "status.json", lambda s: s["pid"] == proc.pid and check(s))

    def request(name, **params):
        sending = "commands" if params else "requests"
        (live / sending).mkdir(parents=True, exist_ok=True)
        path = live / sending / (name + ".json")
        payload = dict(requestId=name)
        if params:
            payload.update(command=params)
        write_json(path.with_suffix(".tmp"), payload).rename(path)
        reply = live / ("replies/" + name + ".reply.json" if params else "captures/" + name + ".meta.json")
        result = wait(reply, lambda s: s["requestId"] == name)
        require(not result.get("error"), f"{name} failed {result.get('error')}")
        if params:
            require(result["ok"], f"rejected {name}")
        else:
            image = live / "captures" / (name + ".png")
            header = image.read_bytes()[:24]
            require(header.startswith(b"\x89PNG\r\n\x1a\n") and header[12:16] == b"IHDR", "missing capture")
            width, height = struct.unpack(">II", header[16:])
            require((width, height) == (result["width"], result["height"]), "PNG disagrees with receipt")
            x, y = initial["viewportSize"]
            require(max(width, height) <= 2048 and min(width, height) >= 64, "unbounded capture")
            require(abs(width * y - height * x) <= max(x, y), "distorted capture")
            captures[name] = digest(image)
        return result

    timings = {}

    def sample(key, state):
        frame = state["frameAttribution"]
        timings[key] = dict(frame=state["frames"],
                            mean=frame["mean"], p95=frame["p95"], p99=frame["p99"])

    def measure(name, playing):
        if options.controls:
            start = status(lambda s: s["playing"] == playing and complete(game, s))
            idle = status(lambda s: s["frames"] >= start["frames"] + 180)
            require(complete(game, idle) and idle["playing"] == playing and
                    idle["profiler"]["presentation"]["intervals"] == 0, "bad control")
            sample(name.replace("profile", "control"), idle)
        request("open-" + name, action="toggle_profiler")
        state = status(lambda s: s["playing"] == playing and s["panelsReady"] and
                       s["profiler"]["presentation"]["intervals"] == 120)
        require(complete(game, state), "profile captured a partial " + game)
        if options.controls:
            floor = state["frames"] + 120
            state = status(lambda s: s["frames"] >= floor and complete(game, s) and
                           s["playing"] == playing and s["panelsReady"])
        sample(name, state)
        data = verify(state, options.require_metal)
        write_json(root / (name + ".json"), state)
        request(name)
        request("close-" + name, action="toggle_profiler")
        status(lambda s: s["playing"] == playing and s["panelsVisible"] != playing and
               s["profiler"]["presentation"]["intervals"] == 0)
        print(game, name, "display", data["displayFpsX10"], "sent", data["submittedFpsX10"],
              "skipped", data["skipped"], "missing", data["missing"], flush=True)
        return data

    captures = {}
    with (root / "editor.log").open("xb") as log, subprocess.Popen(
            [options.editor, "--project", project], cwd=root, env=env, stdout=log, stderr=log) as proc:
        try:
            initial = status(lambda s: s["panelsReady"] and s["frames"] >= 60 and
                             complete(game, s))
            request("scene")
            edit = measure("edit-profile", False)
            request("start", action="set_play", playing=True)
            status(lambda s: s["playing"] and not s["panelsVisible"] and s["simulationTicks"] >= 10)
            request("play")
            play = measure("play-profile", True)
            request("stop", action="set_play", playing=False)
            stopped = status(lambda s: not s["playing"] and s["panelsReady"])
            require(complete(game, stopped), "Stop did not restore the complete scene")
            request("stopped")
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
    log = (root / "editor.log").read_text()
    if os.environ.get("VOXY_TEST_DISPLAY") == "secondary":
        require("VOXY TEST DISPLAY secondary" in log, "unverified display")
    require("SCENE OPERATION FAILED" not in log, "unexpected editing error")
    require(digest(scene) == original, "changed scene on disk")
    require(captures["scene"] == captures["stopped"], "Stop changed the editor image")
    return dict(edit=edit, play=play, viewport=initial["viewportSize"], captures=captures,
                scene=original, timings=timings)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--editor", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--games", choices=GAMES, nargs="+", default=list(GAMES))
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--require-metal", action="store_true")
    parser.add_argument("--controls", action="store_true",
                        help="also measure the same scenes with F3 closed and warm the counters")
    args = parser.parse_args()
    if args.require_metal and sys.platform != "darwin":
        parser.error("Metal display feedback requires macOS")
    args.output = args.output.resolve()
    args.editor = args.editor.resolve(strict=True)
    args.output.mkdir(parents=True)
    report = dict(editor_sha256=digest(args.editor), games={})
    for name in args.games:
        report["games"][name] = run(args, name)
        write_json(args.output / "report.json", report)


if __name__ == "__main__":
    main()
