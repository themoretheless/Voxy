#!/usr/bin/env python3
"""Compare two release builds of the voxy_scene checkpoint_save benchmark.

Build the same fixture in each tree using
cargo bench --locked -p voxy_scene --bench checkpoint_save --no-run
and use the printed executable paths. The thread clock is available on Linux
and macOS. Keep and report elapsed time separately on contended hosts.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import statistics
import subprocess

LOADS = {64: 500, 512: 120, 4096: 30}
PATHS = ("document", "player", "editor")
CLOCKS = ("thread_cpu_ns", "ns")


def require(value, message):
    if not value:
        raise ValueError(message)


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def processor():
    if platform.system() == "Darwin":
        return subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
    if Path("/proc/cpuinfo").exists():
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    return platform.processor() or platform.machine()


def run(label, binary, count):
    raw = subprocess.check_output([binary, str(count), str(LOADS[count])], timeout=1200)
    return {"variant": label, "cases": [json.loads(line) for line in raw.splitlines()],
            "load": os.getloadavg()[0] if hasattr(os, "getloadavg") else None}


def summarize(report):
    names = report["baseline"], report["candidate"]
    require(names[0] != names[1], "ambiguous variant")
    groups, outputs = {}, {}
    runs = report["runs"]
    pairs, partial = divmod(len(runs), len(LOADS))
    require(not partial and pairs >= 5, "need at least five full pairs")
    for index, group in enumerate(runs):
        pair, offset = divmod(index, len(LOADS))
        count = list(LOADS)[offset]
        require((group["pair"], group["objects"]) == (pair + 1, count), "different fixture order")
        order = names[::-1] if pair % 2 else names
        require(tuple(r["variant"] for r in group["runs"]) == order, "wrong pair order")
        for entry in group["runs"]:
            cases = entry["cases"]
            require(tuple(c["path"] for c in cases) == PATHS, "missing or repeated result")
            for case in cases:
                path = case["path"]
                signature = (case["bytes"], case["blake3"])
                require(case["objects"] == count and signature[0] > 0 and len(signature[1]) == 64,
                        "malformed fixture")
                key = (count, "document" if path == "document" else "simulation")
                require(outputs.setdefault(key, signature) == signature,
                        f"{count}/{path} bytes changed across pairs or between player and editor")
                for clock in CLOCKS:
                    row = case[clock]
                    require(len(row) == LOADS[count] and all(type(t) is int and t > 0 for t in row),
                            f"{count}/{path} invalid or unavailable {clock}")
                    group_key = f"{count}/{path}/{clock}"
                    groups.setdefault(group_key, {name: [] for name in names})[entry["variant"]].append(row)

    return summarize_pairs(groups, names)


def summarize_pairs(groups, names):
    """Median per run, paired change and unfiltered p99 over all recorded samples."""
    def stats(samples):
        ordered = sorted(t for run_samples in samples for t in run_samples)
        medians = [statistics.median(run_samples) for run_samples in samples]
        return medians, ordered[math.ceil(len(ordered) * .99) - 1]

    def percent(a, b):
        return (b / a - 1) * 100

    summary = {}
    for key, values in groups.items():
        a, p99a = stats(values[names[0]])
        b, p99b = stats(values[names[1]])
        meda, medb = statistics.median(a), statistics.median(b)
        paired = [percent(old, new) for old, new in zip(a, b)]
        summary[key] = {
            "n_per_variant": sum(map(len, values[names[0]])),
            "median_before_ms": meda / 1e6, "median_after_ms": medb / 1e6,
            "p99_before_ms": p99a / 1e6, "p99_after_ms": p99b / 1e6,
            "median_percent": percent(meda, medb), "p99_percent": percent(p99a, p99b),
            "paired_percent": paired, "paired_median_percent": statistics.median(paired),
            "wins": sum(p < 0 for p in paired),
        }
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--require-cpu-budget", action="store_true")
    args = parser.parse_args()
    require(5 <= args.pairs <= 100, "pairs must be between 5 and 100")
    bins = {"before": args.before.resolve(strict=True), "after": args.after.resolve(strict=True)}
    require(not bins["before"].samefile(bins["after"]), "provide separate executables")
    hashes = {k: sha256(v) for k, v in bins.items()}
    report = {"processor": processor(), "system": platform.platform(),
              "baseline": "before", "candidate": "after", "sha256": hashes, "runs": []}
    with args.output.open("x", encoding="utf-8") as output:
        for pair in range(args.pairs):
            order = list(bins)[::-1] if pair % 2 else list(bins)
            for count in LOADS:
                print(f"pair {pair + 1}  {count} objects  {' '.join(order)}", flush=True)
                report["runs"].append({"pair": pair + 1, "objects": count,
                                       "runs": [run(v, bins[v], count) for v in order]})
        require({k: sha256(v) for k, v in bins.items()} == hashes, "executable changed during test")
        report["summary"] = summarize(report)
        for clock in CLOCKS:
            targets = [report["summary"][f"4096/{path}/{clock}"] for path in ("player", "editor")]
            report["budget_" + clock] = (
                all(row["paired_median_percent"] <= -5 and row["median_percent"] <= -5
                    for row in targets)
                and all(row["p99_percent"] <= 3 for key, row in report["summary"].items()
                        if key.endswith("/" + clock)))
        json.dump(report, output, separators=(",", ":"), allow_nan=False)
        output.write("\n")
    for key, row in report["summary"].items():
        print(f"{key:32} paired {row['paired_median_percent']:+7.2f}%"
              f"   p99 {row['p99_percent']:+7.2f}%   wins {row['wins']}/{args.pairs}")
    if args.require_cpu_budget and not report["budget_thread_cpu_ns"]:
        raise SystemExit("CPU target or control budget missed")


if __name__ == "__main__":
    main()
