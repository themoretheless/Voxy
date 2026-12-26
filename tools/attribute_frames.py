#!/usr/bin/env python3
"""Name the largest measured cost of every frame over budget in voxy_player reports.

The label is the biggest component, not proof of a cause. Components overlap (the GPU
runs while the CPU waits for a drawable), so they are compared and never added up.

With vsync, submission intervals jitter around the refresh period. A windowed frame is
therefore late only when the display clock shows a missed refresh.
"""
import argparse
from collections import Counter
import json
from pathlib import Path

BUDGET_MS = 8.33
QUEUED_FRAMES = 2  # earlier frames whose cost can still delay a presentation


def percentile(values, p):
    ordered = sorted(values)
    return ordered[-(-len(ordered) * p // 100) - 1] if ordered else None


def missed_refreshes(report):
    """Map each late frame to its skipped refreshes, or None without a complete display clock."""
    times = (report.get("display") or {}).get("seconds_including_anchor") or []
    if len(times) < 2 or None in times or report.get("present_mode") != "Fifo":
        return None
    gaps = [b - a for a, b in zip(times, times[1:])]
    period = percentile(gaps, 50)
    if period <= 0:
        return None
    return {i: round(gap / period) - 1 for i, gap in enumerate(gaps) if gap > 1.5 * period}


def explain_misses(missed, transitions, gpu, work, budget):
    """Count skipped refreshes by what the late frame or the ones queued before it cost."""
    counts = Counter()
    for frame, skipped in missed.items():
        near = range(max(0, frame - QUEUED_FRAMES), frame + 1)
        if any(i in transitions for i in near):
            label = "transition"
        elif any(gpu[i] > budget for i in near):
            label = "gpu"
        elif any(work[i] > budget for i in near):
            label = "cpu"
        else:
            label = "not_explained_by_game"
        counts[label] += skipped
    return dict(counts.most_common())


def attribute(report, budget=BUDGET_MS):
    offscreen = report.get("mode") == "offscreen"
    intervals = report["submission_intervals_ms" if offscreen else "intervals_ms"]
    count = len(intervals)
    update, prepare = report["cpu_update_samples_ms"], report["cpu_prepare_samples_ms"]
    submit = report["cpu_submit_samples_ms"]
    acquire = report.get("surface_acquire_samples_ms", [0.0] * count)
    gpu = report.get("gpu_scene_samples_ms") or [0.0] * count
    if any(len(s) != count for s in (update, prepare, submit, acquire, gpu)):
        raise ValueError("per-frame series differ in length")
    transitions = set(report["transition_frames"])
    # Offscreen preparation includes the wait for an earlier GPU frame.
    waiting = "prepare_or_gpu_wait" if offscreen else "prepare"
    missed = missed_refreshes(report)
    if missed is not None and len(report["display"]["seconds_including_anchor"]) != count + 1:
        raise ValueError("display clock and per-frame series differ in length")
    works = [update[i] + prepare[i] + submit[i] - acquire[i] for i in range(count)]
    frames = []
    for i, interval in enumerate(intervals):
        work = works[i]
        parts = {"update": update[i], waiting: prepare[i],
                 "submit": max(0.0, submit[i] - acquire[i]), "acquire": acquire[i],
                 "outside_frame": max(0.0, interval - update[i] - prepare[i] - submit[i])}
        late = interval > budget if missed is None else i in missed
        if late or gpu[i] > budget or work > budget:
            name = max(parts, key=parts.get)
            if gpu[i] > budget and name in ("acquire", "outside_frame", waiting):
                name = "gpu"
            frames.append(dict(frame=i, label="transition" if i in transitions else name,
                               largest=name, interval_ms=interval, gpu_ms=gpu[i],
                               work_ms=work, **parts))
    steady = [i for i in range(count) if i not in transitions]

    def split(series):
        return {"steady_p50": percentile([series[i] for i in steady], 50),
                "steady_p99": percentile([series[i] for i in steady], 99),
                "steady_max": max((series[i] for i in steady), default=None),
                "transition_p50": percentile([series[i] for i in transitions], 50),
                "transition_max": max((series[i] for i in transitions), default=None)}

    return dict(project=report["project"], build_profile=report.get("build_profile"),
                samples=count, transitions=len(transitions), over_budget=len(frames),
                over_budget_by_label=dict(Counter(f["label"] for f in frames).most_common()),
                interval_ms=split(intervals), gpu_ms=split(gpu),
                missed_refreshes=None if missed is None else sum(missed.values()),
                missed_refreshes_by_cause=None if missed is None else explain_misses(
                    missed, transitions, gpu, works, budget),
                cpu_work_ms=split(works),
                update_ms=split(update), prepare_ms=split(prepare),
                acquire_ms=split(acquire), frames=frames)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", nargs="+", type=Path)
    parser.add_argument("--output", type=Path, help="write the full per-frame result here")
    args = parser.parse_args()
    results = {}
    for path in args.reports:
        result = results[str(path)] = attribute(json.loads(path.read_bytes()))
        print(path, json.dumps({k: v for k, v in result.items() if k != "frames"}, indent=1))
    if args.output:
        with args.output.open("x", encoding="utf-8") as file:
            json.dump(results, file, indent=1)


if __name__ == "__main__":
    main()
