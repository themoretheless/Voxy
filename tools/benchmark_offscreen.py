#!/usr/bin/env python3
"""Run the real game renderer without a window. This cannot certify display FPS."""
import argparse
import json
import math
import os
from pathlib import Path
import statistics
import subprocess

if __package__:
    from . import benchmark_presentation as playback, qualify_desktop as qa
else:
    import benchmark_presentation as playback
    import qualify_desktop as qa


def validate(data, tape, warmup, reference, *, hardware):
    frames = tape["ticks"] - warmup
    qa.require(data["mode"] == "offscreen" and data["display"] is None and data["presented"] == 0,
               "offscreen trace must not report displayed frames")
    qa.require(data["rendered"] == data["ticks"] == tape["ticks"] and data["samples"] == frames
               and data["initial_tick"] == 0 and data["warmup"] == warmup, "incomplete frame trace")
    qa.require(data["viewport"] == tape["viewport"] == qa.VIEWPORT and data["world_samples"] == 4
               and data["output_format"] == "Rgba8UnormSrgb" and data["audio_output"] == "offline",
               "render settings changed")
    if hardware:
        qa.require(data["device_type"] in ("DiscreteGpu", "IntegratedGpu"), "physical GPU required")
    qa.require(data["scene_transitions"] == reference["sceneTransitions"], "transition divergence")
    qa.compare(reference["replay"], data["replay"], "rendered state")
    qa.verify_intervals(data["gpu_scene_samples_ms"], data["gpu_scene_ms"], frames=frames)
    intervals = data["submission_intervals_ms"]
    qa.verify_intervals(intervals, data["submission_interval_ms"], frames=frames)
    qa.require(math.isfinite(data["elapsed_ms"]) and data["elapsed_ms"] + 1e-6 >= math.fsum(intervals),
               "elapsed time omits submitted work")
    qa.require(data["capture"] is None, "unexpected image capture during timing")
    result = {k: data[k] for k in ("gpu_scene_ms", "submission_interval_ms", "cpu_update_ms",
                                  "cpu_prepare_and_wait_ms", "cpu_submit_ms", "elapsed_ms")}
    result["gpu_over_budget"] = sum(t > 8.33 for t in data["gpu_scene_samples_ms"])
    return result


def measure(args, game, players):
    folder = args.output / game
    folder.mkdir()
    package = args.reference / game / "game.vpak"
    package_hash = qa.digest(package)
    tape, warmup = playback.repeated(game, args.cycles)
    filename = qa.write_json(folder / "input.json", tape)
    frames = tape["ticks"] - warmup

    def run(player, name, *flags):
        command = [player, package, "--replay", filename, "--slot-dir", folder / name,
                   "--save", folder / (name + ".slot"), *flags]
        with (folder / (name + ".log")).open("xb") as log:
            return subprocess.run(command, cwd=folder, check=True, timeout=args.timeout,
                                  env=dict(os.environ, VOXY_TEST_DISPLAY="secondary",
                                           VOXY_UNATTENDED_WINDOW="1"),
                                  stdout=subprocess.PIPE, stderr=log).stdout

    baseline = json.loads(run(players[0], "reference", "--headless"))
    qa.require([s["step"] for s in baseline["replay"]] == tape["samples"]
               and baseline["ticks"] == tape["ticks"], "incomplete reference")
    metadata = dict(package_sha256=package_hash, input_sha256=qa.digest(filename),
                    state_sha256=qa.digest(folder / "reference.slot"),
                    observations=len(tape["samples"]), frames=frames, warmup=warmup)
    launches = []
    for i in range(args.pairs):
        order = list(enumerate(players))
        if i % 2:
            order.reverse()
        for j, player in order:
            name = "AB"[j] + str(i + 1)
            report = folder / (name + ".json")
            load_before = os.getloadavg()[0]
            run(player, name, "--offscreen-report", report, "--warmup", str(warmup),
                "--frames", str(frames))
            data = json.loads(report.read_bytes())
            playback.require_release(data, args.allow_debug)
            item = validate(data, tape, warmup, baseline, hardware=not args.allow_software)
            qa.same_slot(folder / "reference.slot", folder / (name + ".slot"))
            for k in ("adapter", "backend", "driver", "driver_info", "device_type"):
                qa.require(metadata.setdefault(k, data[k]) == data[k], "device changed")
            item.update(name=name, build_profile=data.get("build_profile"),
                        load_average=[load_before, os.getloadavg()[0]],
                        transition_frames=len(data.get("transition_frames", [])), trace_sha256=qa.digest(report))
            launches.append(item)
            print(game, name, "GPU p50, p99", item["gpu_scene_ms"]["p50"],
                  item["gpu_scene_ms"]["p99"], "late GPU frames", item["gpu_over_budget"], flush=True)
    qa.require(qa.digest(package) == package_hash, "package changed")
    metadata["runs"] = launches
    for j in range(len(players)):
        rows = [r for r in launches if r["name"][0] == "AB"[j]]
        metadata["AB"[j]] = {k: statistics.median(row["gpu_scene_ms"][k] for row in rows)
                              for k in ("p50", "p95", "p99", "max")}
    if len(players) == 2:
        metadata["gpu_delta_percent"] = {
            k: 100 * (metadata["B"][k] / metadata["A"][k] - 1) for k in metadata["A"]}
        for k in ("p50", "p99"):
            metadata[k + "_wins"] = sum(b["gpu_scene_ms"][k] < a["gpu_scene_ms"][k] for a, b in zip(
                (r for r in launches if r["name"][0] == "A"),
                (r for r in launches if r["name"][0] == "B"), strict=True))
    return metadata


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--player", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, help="optional second build, in alternating order")
    parser.add_argument("--reference", required=True, type=Path, help="qualify_desktop.py output")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--cycles", type=int, choices=range(1, 15), default=1)
    parser.add_argument("--pairs", type=int, choices=range(1, 101), default=1)
    parser.add_argument("--games", nargs="+", choices=qa.GAMES, default=list(qa.GAMES))
    parser.add_argument("--timeout", type=int, default=600)
    parser.add_argument("--allow-software", action="store_true", help="functional smoke only")
    parser.add_argument("--allow-debug", action="store_true",
                        help="accept unoptimised or unlabelled players; not a performance result")
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True)
    args.reference = args.reference.resolve(strict=True)
    players = [p.resolve(strict=True) for p in [args.player, args.candidate] if p]
    identities = [qa.digest(p) for p in players]
    for player in players:
        usage = subprocess.check_output([player, "--help"], timeout=30)
        qa.require(b"--offscreen-report" in usage, "build does not support offscreen measurement")
    result = dict(mode="offscreen", display=None, capture=None, players_sha256=identities, games={})
    for game in args.games:
        result["games"][game] = measure(args, game, players)
    qa.require(identities == [qa.digest(p) for p in players], "player changed")
    qa.write_json(args.output / "results.json", result)


if __name__ == "__main__":
    main()
