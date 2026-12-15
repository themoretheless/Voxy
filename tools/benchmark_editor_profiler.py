#!/usr/bin/env python3
"""Compare profiler overhead on matched templates and check the F3-off controls."""
import argparse
from pathlib import Path
from statistics import median
import sys

if __package__:
    from .test_editor_profiler import GAMES, digest, require, run, write_json
else:
    from test_editor_profiler import GAMES, digest, require, run, write_json


def compare(pairs, key, quantile, metric):
    def values(tag):
        return [pair[tag]["timings"][key][quantile][metric] for pair in pairs]
    a, b = values("before"), values("after")
    base, test = median(a), median(b)
    return dict(before=base, after=test, wins=sum(y < x for x, y in zip(a, b)),
                change_percent=100 * (test / base - 1.) if base else None)


def summarize(pairs):
    result = {}
    for phase in ("edit", "play"):
        for mode in ("profile", "control"):
            key = phase + "-" + mode
            result[key] = dict(
                ui_mean_us=compare(pairs, key, "mean", "uiLayoutUs"),
                ui_p99_us=compare(pairs, key, "p99", "uiLayoutUs"),
                cpu_p99_us=compare(pairs, key, "p99", "totalCpuUs"),
                acquire_p99_us=compare(pairs, key, "p99", "surfaceAcquireUs"),
            )
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--games", choices=GAMES, nargs="+", default=list(GAMES))
    parser.add_argument("--pairs", type=int, choices=range(5, 101), default=6)
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True)
    editors = {tag: getattr(args, tag).resolve(strict=True) for tag in ["before", "after"]}
    hashes = {tag: digest(path) for tag, path in editors.items()}
    report = dict(sha256=hashes, pairs=args.pairs, games={}, complete=False)
    args.controls = True
    args.require_metal = sys.platform == "darwin"
    for game in args.games:
        pairs = []
        report["games"][game] = dict(samples=pairs)
        for i in range(args.pairs):
            pair = {}
            for tag in (["before", "after"] if i % 2 == 0 else ["after", "before"]):
                args.editor = editors[tag]
                args.output = root / f"{game}-{i}-{tag}"
                args.output.mkdir()
                print(game, i, tag, flush=True)
                result = run(args, game)
                # Retain the full trace next to the sources, plus the compact comparison.
                write_json(args.output / "report.json", result)
                for phase in ("edit", "play"):
                    result[phase].pop("submissionIntervalsUs")
                pair[tag] = result
            a, b = pair["before"], pair["after"]
            require(a["scene"] == b["scene"] and a["viewport"] == b["viewport"], "template mismatch")
            require(a["captures"]["scene"] == b["captures"]["scene"], "authoring image changed")
            pairs.append(pair)
            report["games"][game]["summary"] = summarize(pairs)
            write_json(root / "summary.json", report)
    require({tag: digest(path) for tag, path in editors.items()} == hashes, "binary changed")
    report["complete"] = True
    write_json(root / "summary.json", report)


if __name__ == "__main__":
    main()
