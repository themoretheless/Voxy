#!/usr/bin/env python3
"""Run alternating release A/B pairs for the sleep_wake benchmark."""

import argparse
import json
import math
import subprocess
import sys
from pathlib import Path


def percentile(values, quantile):
    ordered = sorted(values)
    rank = math.ceil(quantile * len(ordered))
    return ordered[max(0, min(rank - 1, len(ordered) - 1))]


def run_binary(binary, samples):
    completed = subprocess.run(
        [str(binary), str(samples)],
        check=True,
        capture_output=True,
        text=True,
    )
    rows = [json.loads(line) for line in completed.stdout.splitlines() if line.strip()]
    reports = {row["scenario"]: row for row in rows}
    if len(reports) != len(rows):
        raise AssertionError(f"duplicate scenarios from {binary}")
    for row in rows:
        assert row["samples"] == samples, row
        assert len(row["samples_ms"]) == samples, row
        assert row["sleeping"] == row["bodies"], row
    return reports


def summarize(pairs, targets):
    scenarios = sorted(pairs[0]["baseline"])
    summaries = {}
    for scenario in scenarios:
        baseline_samples = [
            value for pair in pairs for value in pair["baseline"][scenario]["samples_ms"]
        ]
        candidate_samples = [
            value for pair in pairs for value in pair["candidate"][scenario]["samples_ms"]
        ]
        baseline_p50 = percentile(baseline_samples, 0.50)
        candidate_p50 = percentile(candidate_samples, 0.50)
        baseline_p99 = percentile(baseline_samples, 0.99)
        candidate_p99 = percentile(candidate_samples, 0.99)
        improvement = (baseline_p50 - candidate_p50) / baseline_p50 * 100.0
        p99_change = (candidate_p99 - baseline_p99) / baseline_p99 * 100.0
        pair_improvements = []
        for pair in pairs:
            baseline = pair["baseline"][scenario]["p50_ms"]
            candidate = pair["candidate"][scenario]["p50_ms"]
            pair_improvements.append((baseline - candidate) / baseline * 100.0)
        summaries[scenario] = {
            "baseline_p50_ms": baseline_p50,
            "candidate_p50_ms": candidate_p50,
            "p50_improvement_pct": improvement,
            "baseline_p99_ms": baseline_p99,
            "candidate_p99_ms": candidate_p99,
            "p99_change_pct": p99_change,
            "pair_p50_improvement_pct": pair_improvements,
            "passes_p50_gate": scenario not in targets or improvement >= 5.0,
            "passes_p99_gate": p99_change <= 3.0,
        }
    return summaries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--samples", type=int, default=41)
    parser.add_argument("--target", action="append", required=True)
    args = parser.parse_args()
    if args.pairs < 5 or args.samples < 5:
        parser.error("--pairs and --samples must each be at least 5")

    pairs = []
    reference_checksums = None
    for pair_index in range(args.pairs):
        order = ("baseline", "candidate") if pair_index % 2 == 0 else ("candidate", "baseline")
        pair = {"pair": pair_index + 1, "order": order}
        for label in order:
            binary = args.baseline if label == "baseline" else args.candidate
            reports = run_binary(binary, args.samples)
            checksums = {name: row["checksum"] for name, row in reports.items()}
            if reference_checksums is None:
                reference_checksums = checksums
            assert checksums == reference_checksums, (
                f"checkpoint mismatch in pair {pair_index + 1} {label}: "
                f"{checksums} != {reference_checksums}"
            )
            pair[label] = reports
            print(f"pair {pair_index + 1}/{args.pairs} {label} complete", flush=True)
        pairs.append(pair)

    targets = set(args.target)
    assert targets <= set(pairs[0]["baseline"]), (targets, sorted(pairs[0]["baseline"]))
    summaries = summarize(pairs, targets)
    accepted = all(
        summary["passes_p50_gate"] and summary["passes_p99_gate"]
        for summary in summaries.values()
    )
    output = {
        "pairs": pairs,
        "pair_count": args.pairs,
        "samples_per_binary_per_pair": args.samples,
        "targets": sorted(targets),
        "summary": summaries,
        "accepted": accepted,
        "gate": "target p50 improvement >= 5%; every scenario p99 regression <= 3%; identical checkpoints",
    }
    args.output.write_text(json.dumps(output, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"accepted": accepted, "summary": summaries}, indent=2))
    return 0 if accepted else 2


if __name__ == "__main__":
    sys.exit(main())
