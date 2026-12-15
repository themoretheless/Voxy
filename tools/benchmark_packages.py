#!/usr/bin/env python3
"""Compare two release builds of the voxy_assets package_io example.

Use the game.vpak files from a single successful tools/qualify_desktop.py run.
Publish includes capture, input revalidation, and writing a complete document.
Open reads and verifies the full v1 package. Encode starts with a loaded package.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import subprocess

if __package__:
    from .benchmark_checkpoints import processor, require, sha256, summarize_pairs
    from .qualify_desktop import GAMES
else:
    from benchmark_checkpoints import processor, require, sha256, summarize_pairs
    from qualify_desktop import GAMES

OPERATIONS = ("publish", "open", "encode")
CLOCKS = ("thread_cpu_ns", "wall_ns")
VARIANTS = ("before", "after")


def assess(report):
    samples = report["samples_per_run"]
    require(5 <= report["pairs"] <= 50 and samples >= 10, "insufficient samples")
    require(len(report["runs"]) == report["pairs"] * len(GAMES), "incomplete A/B pairs")
    groups, fixtures = {}, {}
    for index, group in enumerate(report["runs"]):
        pair, offset = divmod(index, len(GAMES))
        game = list(GAMES)[offset]
        require((group["pair"], group["game"]) == (pair + 1, game), "wrong fixture order")
        expected = VARIANTS[::-1] if pair % 2 else VARIANTS
        require(tuple(r["variant"] for r in group["runs"]) == expected, "wrong variant order")
        for run in group["runs"]:
            data = run["result"]
            signature = (data["blake3"], data["bytes"], data["entries"])
            require(len(signature[0]) == 64 and min(signature[1:]) > 0
                    and fixtures.setdefault(game, signature) == signature, "fixture changed")
            for route in OPERATIONS:
                for clock in CLOCKS:
                    row = data[route][clock]
                    require(len(row) == samples and all(type(n) is int and n > 0 for n in row),
                            f"{game} {route} missing or invalid {clock}")
                    key = f"{game}/{route}/{clock}"
                    groups.setdefault(key, {v: [] for v in VARIANTS})[run["variant"]].append(row)
    require(len(set(fixtures.values())) == len(GAMES), "repeated game package")
    result = summarize_pairs(groups, VARIANTS)
    budgets = {}
    for clock in CLOCKS:
        targets = [result[f"{game}/publish/{clock}"] for game in GAMES]
        controls = [key for key, row in result.items()
                    if key.endswith("/" + clock) and "/publish/" not in key and row["p99_percent"] > 3]
        accepted = not controls and all(max(row["paired_median_percent"], row["median_percent"]) <= -5
                                       for row in targets)
        budgets[clock] = dict(accepted=accepted, control_losses=controls)
    return result, budgets


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--packages", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=10)
    parser.add_argument("--samples", type=int, default=30)
    parser.add_argument("--require-cpu-budget", action="store_true")
    args = parser.parse_args()
    if not 5 <= args.pairs <= 50 or not 10 <= args.samples <= 1000:
        parser.error("use 5 to 50 pairs and 10 to 1000 samples")
    bins = {v: getattr(args, v).resolve(strict=True) for v in VARIANTS}
    inputs = {game: args.packages / game / "game.vpak" for game in GAMES}
    hashes = {k: sha256(v) for k, v in {**bins, **inputs}.items()}
    require(hashes["before"] != hashes["after"], "identical executables")
    report = dict(processor=processor(), host=platform.platform(), pairs=args.pairs,
                  samples_per_run=args.samples, sha256=hashes, runs=[])
    with args.output.open("x", encoding="utf-8") as output:
        for pair in range(args.pairs):
            order = VARIANTS[::-1] if pair % 2 else VARIANTS
            for name, fixture in inputs.items():
                print(f"pair {pair + 1} {name} {' '.join(order)}", flush=True)
                runs = []
                for variant in order:
                    data = subprocess.check_output([bins[variant], fixture, str(args.samples)], timeout=900)
                    runs.append(dict(variant=variant, result=json.loads(data),
                                     load=os.getloadavg()[0] if hasattr(os, "getloadavg") else None))
                report["runs"].append(dict(game=name, pair=pair + 1, runs=runs))
        require(hashes == {k: sha256(v) for k, v in {**bins, **inputs}.items()}, "inputs changed")
        report["summary"], report["budgets"] = assess(report)
        json.dump(report, output, allow_nan=False, separators=(",", ":"))
        output.write("\n")
    print(report["budgets"])
    return int(args.require_cpu_budget and not report["budgets"]["thread_cpu_ns"]["accepted"])


if __name__ == "__main__":
    raise SystemExit(main())
