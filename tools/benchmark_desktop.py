#!/usr/bin/env python3
"""Alternate two release players on identical 1080p game replays and verify their output."""
import argparse
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys

if __package__:
    from .qualify_desktop import (FRAMES, GAMES, VIEWPORT, WARMUP, compare, digest, gameplay,
                                  png_identity, require, verify_intervals, workload, write_json)
else:
    from qualify_desktop import (FRAMES, GAMES, VIEWPORT, WARMUP, compare, digest, gameplay,
                                 png_identity, require, verify_intervals, workload, write_json)


METRICS = ("cpu_prepare_ms", "interval_ms", "cpu_update_ms", "cpu_submit_ms")
IDENTITY = ("project", "adapter", "backend", "device_type", "surface_format", "present_mode",
            "world_samples", "viewport", "audio_output", "scene", "scene_transitions", "initial_tick", "ticks")


CARET_CASES = ("focused", "idle")
TARGETS = {"caret": (CARET_CASES[0], "cpu_prepare_ms"),
           "ui": ("sky-relay", "cpu_prepare_ms"), "fog": ("river-run", "gpu_scene_ms")}


def cases(target):
    return CARET_CASES if target == "caret" else GAMES


def caret_tape(game):
    click = dict(tick=5, action={"click": [472, 462]})
    return dict(version=1, viewport=VIEWPORT, ticks=WARMUP + FRAMES,
                events=[click] if game == "focused" else [], samples=[1, 6, 60, 180, WARMUP + FRAMES])


def verify_caret(game, samples, tape, slot):
    require([s["tick"] for s in samples] == tape["samples"], "missing caret sample")
    require(all(s["step"] == s["tick"] and s["active_objects"] > 0
                and s["scene"] == "main.scene.json" for s in samples), "different scene")
    data = slot.read_bytes()
    require(data.startswith(b"VOXYSAV1"), "unexpected save envelope")
    ui = json.loads(data[40:])["ui"]
    callsign, = (e for e in ui["elements"] if e["owner"] == "qa-callsign")
    require(callsign["text"] == "Pilot", "different field content")
    expected = callsign["id"] if game == "focused" else None
    require(ui.get("text_focus") == expected, "wrong field focus")


def assess(games, target):
    game, metric = TARGETS[target]
    change = games[game]["metrics"][metric]["p50"]["change_percent"]
    losses = [f"{name} {key}" for name in cases(target) if name != game
              for key in (metric, "interval_ms")
              if games[name]["metrics"][key]["p99"]["change_percent"] > 3]
    return dict(completed=True, target_change_percent=change, control_losses=losses,
                accepted=change <= -5 and not losses)


def execute(player, game, package, tape, root, label, capture, options):
    log = root / (label + ".json")
    slot = root / (label + ".slot")
    command = [player, package, "--replay", root / "replay.json", "--warmup", str(WARMUP),
               "--frames", str(FRAMES), "--unthrottled", "--frame-report", log, "--save", slot,
               "--slot-dir", root / "saves"]
    if capture:
        command.extend(["--frame-png", root / (label + ".png")])
    elif options.target == "fog":
        command.append("--gpu-timing")
    with (root / (label + ".log")).open("xb") as output:
        proc = subprocess.run(command, cwd=root, timeout=options.timeout, stdout=output,
                              stderr=subprocess.STDOUT)
    require(proc.returncode == 0, f"{game} {label} failed, see {label}.log")
    report = json.loads(log.read_text(encoding="utf-8"))
    require(report["device_type"] in ("IntegratedGpu", "DiscreteGpu"), "physical adapter required")
    require(report["present_mode"] in ("Immediate", "Mailbox") and report["audio_output"] == "offline",
            "expected unthrottled presentation and offline audio")
    require(report["world_samples"] == 4 and report["viewport"] == VIEWPORT,
            "different quality or resolution")
    require(report["warmup"] == WARMUP and report["presented"] == WARMUP + FRAMES
            and report["samples"] == len(report["intervals_ms"]) == FRAMES, "incomplete workload")
    verify_intervals(report["intervals_ms"], report["interval_ms"])
    if not capture:
        require(report["measured_retries"] == 0, "presentation retried in a measured frame")
        if options.target == "fog":
            verify_intervals(report["gpu_scene_samples_ms"], report["gpu_scene_ms"])
    if options.target == "caret":
        verify_caret(game, report["replay"], tape, slot)
    else:
        gameplay(game, report["replay"], tape)
    report["checkpoint"] = digest(slot)
    if capture:
        report["frame"] = png_identity(root / (label + ".png"), VIEWPORT)
        require(report["capture"]["png_blake3"], "no actual surface capture")
    return report


def equivalent(reference, sample, label):
    for key in [*IDENTITY, "checkpoint"]:
        require(reference[key] == sample[key], f"{label}: different {key}")
    compare(reference["replay"], sample["replay"], label)
    if "frame" in sample:
        require(reference["frame"] == sample["frame"], f"{label}: different presented pixels")


def summarize(results, metrics):
    """Medians across launches. P99 is calculated inside each launch before aggregation."""
    summary = {}
    for metric in metrics:
        summary[metric] = {}
        for rank in ("p50", "p95", "p99"):
            pairs = [[case[arm][metric][rank] for arm in ("A", "B")] for case in results]
            a, b = [median(values) for values in zip(*pairs)]
            summary[metric][rank] = dict(pairs=pairs, a=a, b=b, change_percent=(b / a - 1) * 100,
                                         wins=sum(x > y for x, y in pairs))
    return summary


def measure(game, players, options):
    folder = "fields-player" if options.target == "caret" else game
    package = (options.packages / folder / "game.vpak").resolve(strict=True)
    root = (options.output / game).resolve()
    root.mkdir()
    tape = caret_tape(game) if options.target == "caret" else workload(game)
    replay = write_json(root / "replay.json", tape)
    game_hash = digest(package)
    reference = None
    # The readback configures COPY_SRC and maps the surface after the last frame.
    # Run it once per arm, outside the timed series.
    for arm, player in players.items():
        sample = execute(player, game, package, tape, root, arm + "-capture", True, options)
        if reference is None:
            reference = sample
        equivalent(reference, sample, arm + " readback")
    metrics = (*METRICS, "gpu_scene_ms") if options.target == "fog" else METRICS
    results = []
    orders = []
    for index in range(options.pairs):
        order = "AB" if index % 2 == 0 else "BA"
        orders.append(order)
        pair = {}
        for arm in order:
            label = f"{index+1:02}-{arm}"
            sample = execute(players[arm], game, package, tape, root, label, False, options)
            equivalent(reference, sample, label)
            require(sample.get("capture") is None, "timing included capture")
            pair[arm] = {k: sample[k] for k in [*metrics, "surface_retries", "measured_retries"]}
        results.append(pair)
        metric = TARGETS[options.target][1]
        print(game, index + 1, order, metric, "p50 / interval p99, ms",
              [(arm, round(pair[arm][metric]["p50"], 4),
                round(pair[arm]["interval_ms"]["p99"], 3)) for arm in order], flush=True)
    require(digest(package) == game_hash, "package changed during comparison")
    return dict(identity={k: reference[k] for k in IDENTITY}, archive_sha256=game_hash,
                input_sha256=digest(replay), checkpoint_sha256=reference["checkpoint"],
                final_surface_png_sha256=reference["frame"], samples=len(reference["replay"]),
                orders=orders, metrics=summarize(results, metrics),
                measured_retries=[[p["A"]["measured_retries"], p["B"]["measured_retries"]]
                                  for p in results])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--packages", type=Path, required=True, help="qualify_desktop.py output or parent of fields-player/ for caret")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--timeout", type=int, default=210)
    parser.add_argument("--target", choices=TARGETS, default="ui",
                        help="ui and caret compare CPU preparation, fog compares full GPU scene timestamps")
    options = parser.parse_args()
    target_game, target_metric = TARGETS[options.target]
    controls = " and ".join(name for name in cases(options.target) if name != target_game)
    if not 5 <= options.pairs <= 50 or options.timeout <= 0:
        parser.error("provide 5 to 50 pairs and a positive per-run timeout")
    players = dict(A=options.before.resolve(strict=True), B=options.after.resolve(strict=True))
    hashes = {k: digest(p) for k, p in players.items()}
    require(hashes["A"] != hashes["B"], "identical players")
    options.output.mkdir(parents=True)
    report = dict(accepted=False, completed=False, host=platform.platform(),
                  load_at_start=os.getloadavg() if hasattr(os, "getloadavg") else None,
                  player_sha256=hashes, warmup=WARMUP, frames=FRAMES, pairs=options.pairs,
                  target=f"{target_game} {target_metric} p50",
                  controls=f"{controls} {target_metric} and interval_ms p99",
                  timing="Intervals end at submission. GPU pass timestamps are separate.",
                  games={})
    path = options.output / "comparison.json"
    try:
        for game in cases(options.target):
            report["games"][game] = measure(game, players, options)
            write_json(path, report)
        require(hashes == {k: digest(p) for k, p in players.items()}, "player changed")
        if options.target == "caret":
            for key in ("checkpoint_sha256", "final_surface_png_sha256"):
                require(report["games"]["focused"][key] != report["games"]["idle"][key],
                        f"focus made no change in {key}")
        report.update(assess(report["games"], options.target))
    except (ValueError, OSError, KeyError, subprocess.TimeoutExpired) as error:
        report["error"] = str(error)
        print(error, file=sys.stderr)
    finally:
        write_json(path, report)
        print(path)
    return 0 if report["accepted"] else 1


if __name__ == "__main__":
    sys.exit(main())
