#!/usr/bin/env python3
"""Compare two release builds of the angular_motion bench on identical actors."""
import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(path):
    env = dict(os.environ, VOXY_ANGULAR_BENCH_TRACE="1")
    trace = subprocess.run([path], env=env, capture_output=True, text=True, timeout=600, check=True)
    samples = {}
    for row in csv.DictReader(trace.stdout.splitlines()):
        key = int(row["objects"]), row["path"], int(row["step"])
        value = int(row["elapsed_ns"])
        if key in samples or value <= 0:
            raise ValueError(f"duplicate step or invalid duration for {key}")
        samples[key] = value

    result = {}
    for count in (1000, 10000, 100000):
        for route in ("behavior", "batch"):
            for phase, steps in (("steady", range(3, 65)), ("changes", range(65, 105))):
                result[f"{count}-{route}-{phase}"] = [
                    samples.pop((count, route, step)) for step in steps
                ]
    if samples:
        raise ValueError("unexpected extra samples")
    return result


def stats(values):
    ordered = sorted(x for sample in values for x in sample)
    # Each per-run series has fewer than 100 values, so its nearest-rank p99 is its max.
    return dict(count=len(ordered), median_ns=statistics.median(ordered),
                p99_ns=ordered[math.ceil(0.99 * len(ordered)) - 1],
                median_of_p99_ns=statistics.median(max(v) for v in values))


def summarize(raw):
    counters = {}
    for label in raw[0]["trace"]:
        a, b = [[row["trace"][label] for row in raw if row["arm"] == arm] for arm in (0, 1)]
        if len(a) != len(b):
            raise ValueError("unmatched pair")
        before, after = stats(a), stats(b)
        change = {key: round(100. * (after[key] / before[key] - 1.), 3)
                  for key in before if key != "count"}
        wins = sum(statistics.median(y) < statistics.median(x) for x, y in zip(a, b))
        counters[label] = dict(before=before, after=after, change=change, wins=wins)
    return counters


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("pairs", type=int)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not 5 <= args.pairs <= 100:
        parser.error("use 5..100 pairs")
    files = [path.resolve(strict=True) for path in (args.baseline, args.candidate)]
    stamps = list(map(digest, files))
    args.output.mkdir()
    samples = []
    with (args.output / "raw.jsonl").open("x", encoding="utf-8") as out:
        for pair in range(args.pairs):
            for arm in ([1, 0] if pair % 2 else [0, 1]):
                load = os.getloadavg() if hasattr(os, "getloadavg") else None
                row = dict(pair=pair, arm=arm, load=load, trace=run(files[arm]))
                print(json.dumps(row), file=out, flush=True)
                samples.append(row)
            print(pair + 1, flush=True)
    if stamps != list(map(digest, files)):
        raise ValueError("changed binary")
    result = dict(binaries=stamps, pairs=args.pairs, results=summarize(samples))
    (args.output / "summary.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    for name, metrics in result["results"].items():
        print(name, metrics["wins"], metrics["change"])


if __name__ == "__main__":
    main()
