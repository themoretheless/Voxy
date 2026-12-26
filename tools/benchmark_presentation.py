#!/usr/bin/env python3
"""Measure sustained presentation in the desktop player with repeated real inputs."""
import argparse
import json
import os
from pathlib import Path
import subprocess

if __package__:
    from . import qualify_desktop as qa
else:
    import qualify_desktop as qa


def repeated(game, cycles):
    """One entire input cycle warms the caches. Every later cycle is measured."""
    qa.require(type(cycles) is int and 1 <= cycles <= 14, "expected 1 to 14 measured cycles")
    tape = qa.workload(game)
    period = tape["ticks"]
    events = [dict(event, tick=event["tick"] + repeat * period)
              for repeat in range(cycles + 1) for event in tape["events"]]
    samples = [0]
    for repeat in range(cycles + 1):
        samples.extend(repeat * period + t for t in (60, 120, 180, period))
    return dict(tape, events=events, samples=samples, ticks=period * (cycles + 1)), period


def require_release(report, allow_debug=False):
    """Debug timings once reached the performance notes without a label."""
    qa.require(allow_debug or report.get("build_profile") == "release",
               "performance runs need a release player that reports its build profile")


def summarize(report, frames, warmup):
    qa.require(report["presented"] == warmup + frames and report["samples"] == frames
               and report["warmup"] == warmup and report["initial_tick"] == 0
               and report["ticks"] == warmup + frames, "incomplete workload")
    qa.require(report["viewport"] == qa.VIEWPORT and report["world_samples"] == 4
               and report["audio_output"] == "offline", "unexpected render settings")
    qa.require(report["device_type"] in ("IntegratedGpu", "DiscreteGpu"), "physical GPU required")
    qa.verify_intervals(report["intervals_ms"], report["interval_ms"], frames=frames)
    qa.verify_intervals(report["gpu_scene_samples_ms"], report["gpu_scene_ms"], frames=frames)
    display = qa.display_result(report, frames=frames)
    gpu = qa.within_frame_budget(report, "gpu_scene_ms")
    submit = qa.within_frame_budget(report, "interval_ms")
    result = {key: report[key] for key in (
        "adapter", "backend", "device_type", "present_mode", "world_samples", "viewport",
        "warmup", "samples", "surface_retries", "measured_retries", "interval_ms",
        "gpu_scene_ms", "surface_acquire_ms", "cpu_submit_excluding_acquire_ms",
        "cpu_update_ms", "cpu_prepare_ms", "scene_transitions")}
    result.update(display=display, gpu_budget_met=gpu, submission_budget_met=submit,
                  budget_met=gpu and submit and display["budget_met"])
    return result


def measure(args, game):
    folder = args.output / game
    folder.mkdir()
    package = args.reference / game / "game.vpak"
    fingerprint = qa.digest(package)
    tape, warmup = repeated(game, args.cycles)
    replay = qa.write_json(folder / "input.json", tape)
    frames = tape["ticks"] - warmup

    def run(label, *extra):
        with (folder / (label + ".log")).open("xb") as output:
            subprocess.run([args.player, package, "--replay", replay, "--slot-dir", folder / label,
                            "--save", folder / (label + ".slot"), *extra], check=True, timeout=args.timeout,
                           cwd=folder, stdout=output, stderr=folder_log,
                           env=dict(os.environ, VOXY_UNATTENDED_WINDOW="1", VOXY_GAME_SMOKE_KEEP_VISIBLE="1"))

    with (folder / "player.log").open("xb") as folder_log:
        run("reference")
        baseline = json.loads((folder / "reference.log").read_bytes())
        qa.require([s["step"] for s in baseline["replay"]] == tape["samples"]
                   and baseline["ticks"] == tape["ticks"], "incorrect reference sample set")
        launches = []
        for repeat in range(args.pairs):
            for mode in (("fifo", "immediate") if repeat % 2 == 0 else ("immediate", "fifo")):
                label = f"{repeat}-{mode}"
                path = folder / (label + ".json")
                load_before = os.getloadavg()[0]
                run(label, "--frame-report", path, "--gpu-timing", "--warmup", str(warmup),
                    "--frames", str(frames), *(["--unthrottled"] if mode == "immediate" else []))
                report = json.loads(path.read_bytes())
                require_release(report, args.allow_debug)
                allowed = ("Immediate", "Mailbox") if mode == "immediate" else ("Fifo",)
                qa.require(report["present_mode"] in allowed, "requested presentation mode unavailable")
                qa.require(baseline["sceneTransitions"] == report["scene_transitions"],
                           "transition count changed")
                qa.compare(baseline["replay"], report["replay"], label)
                qa.same_slot(folder / "reference.slot", folder / (label + ".slot"))
                result = summarize(report, frames, warmup)
                result.update(name=label, build_profile=report.get("build_profile"),
                              load_average=[load_before, os.getloadavg()[0]],
                              transition_frames=len(report.get("transition_frames", [])), raw_sha256=qa.digest(path))
                launches.append(result)
                print(game, label, result["display"].get("visible"), "/", frames,
                      "p99 GPU", result["gpu_scene_ms"]["p99"], "budget", result["budget_met"], flush=True)
                qa.write_json(folder / "launches.json", launches)
    if os.environ.get("VOXY_TEST_DISPLAY") == "secondary":
        qa.require((folder / "player.log").read_text().count("VOXY TEST DISPLAY secondary") == len(launches),
                   "unverified display")
    qa.require(qa.digest(package) == fingerprint, "package modified during playback")
    return dict(package_sha256=fingerprint, input_sha256=qa.digest(replay),
                checkpoint_sha256=qa.digest(folder / "reference.slot"), observations=len(tape["samples"]),
                launches=launches, budget_met=all(r["budget_met"] for r in launches))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--player", required=True, type=Path)
    parser.add_argument("--reference", required=True, type=Path, help="qualify_desktop.py output")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--cycles", type=int, choices=range(1, 15), default=10)
    parser.add_argument("--pairs", type=int, choices=range(1, 101), default=1)
    parser.add_argument("--games", nargs="+", choices=qa.GAMES, default=list(qa.GAMES))
    parser.add_argument("--timeout", type=int, default=600)
    parser.add_argument("--require-budget", action="store_true")
    parser.add_argument("--allow-debug", action="store_true",
                        help="accept unoptimised or unlabelled players; not a performance result")
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True)
    args.player = args.player.resolve(strict=True)
    args.reference = args.reference.resolve(strict=True)
    summary = dict(player_sha256=qa.digest(args.player), cycles=args.cycles,
                   pairs=args.pairs, games={}, completed=False, budget_met=False)
    for game in args.games:
        summary["games"][game] = measure(args, game)
        qa.write_json(args.output / "summary.json", summary)
    summary["completed"] = True
    summary["budget_met"] = all(v["budget_met"] for v in summary["games"].values())
    qa.require(qa.digest(args.player) == summary["player_sha256"], "player changed during run")
    qa.write_json(args.output / "summary.json", summary)
    if args.require_budget and not summary["budget_met"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
