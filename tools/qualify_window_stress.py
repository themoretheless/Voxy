#!/usr/bin/env python3
"""Windowed 1920x1080 frame-budget stress qualification for voxy_app far LOD.

Runs the release app in profile mode (`--profile CSV --profile-scenario terrain|far-edit
--stream-terrain`) in alternating baseline / far-lod+layered arms, parses the frame
profile JSON + CSV + GPU CSV, and reports presented-interval percentiles, strict
8.33 ms / 120 Hz budget misses, CPU preparation stages, GPU pass timings and near/far
workload. Always runs windowed at 1920x1080; an offscreen/headless host cannot run this
tool (use the Metal offscreen tests documented in README output instead).

Examples:
  tools/qualify_window_stress.py --output docs/engine-status-2026-12-12/window-stress --pairs 3
  tools/qualify_window_stress.py --clean --pairs 1            # drop stale runs/summary first
  tools/qualify_window_stress.py --arms baseline,layered,far-lod --pairs 2
  tools/qualify_window_stress.py --profile-scenario far-edit --arms far-sync,far-async --pairs 5
  tools/qualify_window_stress.py --profile-scenario far-edit --arms far-lod,bodycam --pairs 3
  tools/qualify_window_stress.py --compare-before before/summary.json --compare-after after/summary.json
"""
import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shlex
import shutil
import signal
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_APP = ROOT / "target" / "release" / "voxy_app"
DEFAULT_OUTPUT = ROOT / "docs" / "engine-status-2026-12-12" / "window-stress"
REFRESH_HZ = 120.0
REFRESH_MS = 1000.0 / REFRESH_HZ
STRICT_TARGET_MS = 8.33
ARM_ARGS = {
    "baseline": ["--stream-terrain", "--terrain-layers", "1"],
    "layered": ["--stream-terrain", "--terrain-layers", "2"],
    "far-lod": ["--stream-terrain", "--far-lod", "--terrain-layers", "2"],
    "far-async": ["--stream-terrain", "--far-lod", "--terrain-layers", "2"],
    "far-sync": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--far-refresh-sync",
    ],
    "bodycam": ["--stream-terrain", "--far-lod", "--terrain-layers", "2", "--bodycam"],
    "bodycam-fast": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--bodycam",
        "--far-photoreal-fast",
    ],
    "bodycam-75": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--bodycam",
        "--photoreal-scale",
        "0.75",
    ],
    "bodycam-50": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--bodycam",
        "--photoreal-scale",
        "0.5",
    ],
    "bodycam-high": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--bodycam",
        "--bodycam-quality",
        "high",
    ],
    "bodycam-balanced": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--bodycam",
        "--bodycam-quality",
        "balanced",
    ],
    "bodycam-performance": [
        "--stream-terrain",
        "--far-lod",
        "--terrain-layers",
        "2",
        "--bodycam",
        "--bodycam-quality",
        "performance",
    ],
}


def validate_arm_scenario(arms, profile_scenario):
    """Reject arm/scenario combinations that cannot produce a valid profile.

    The bodycam/photoreal arm needs the deterministic `far-edit` scenario: a
    `--profile-scenario terrain --bodycam` run does not cross chunk boundaries
    (profile walking follows the primary camera basis, not the bodycam rig) and
    the app rejects terrain profiles with fewer than two window transitions.
    """
    if any(arm == "bodycam" or arm.startswith("bodycam-") for arm in arms) and profile_scenario != "far-edit":
        raise ValueError(
            "bodycam arm requires --profile-scenario far-edit: terrain bodycam "
            "profiles observe 0 window transitions and are rejected by the app"
        )
DEFAULT_ARMS = ("baseline", "far-lod")


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def percentile(sorted_values, fraction):
    """Nearest-rank percentile matching voxy_shell::frame_profile::percentile."""
    if not sorted_values:
        return None
    index = max(0, min(len(sorted_values) - 1, math.ceil(len(sorted_values) * fraction) - 1))
    return sorted_values[index]


def stats(values):
    if not values:
        return None
    ordered = sorted(values)
    return {
        "samples": len(ordered),
        "p50_ms": percentile(ordered, 0.50),
        "p95_ms": percentile(ordered, 0.95),
        "p99_ms": percentile(ordered, 0.99),
        "max_ms": ordered[-1],
        "min_ms": ordered[0],
        "mean_ms": sum(ordered) / len(ordered),
    }


def presented_intervals(rows):
    """Replicates frame_profile::presented_intervals from CSV rows.

    CSV `frame_ms` is the interval since the previous attempted frame; presented
    intervals sum intervening attempts between two successful presents.
    """
    intervals = []
    previous_presented = False
    elapsed = 0.0
    for row in rows:
        elapsed += row["frame_ms"]
        if row["presented"]:
            if previous_presented:
                intervals.append(elapsed)
            previous_presented = True
            elapsed = 0.0
    return intervals


def parse_csv(path):
    rows = []
    with path.open(newline="", encoding="utf-8") as handle:
        for raw in csv.DictReader(handle):
            def number(key):
                value = raw.get(key, "")
                return float(value) if value not in ("", None) else None

            rows.append(
                {
                    "frame": int(raw["frame"]),
                    "frame_ms": number("frame_ms"),
                    "simulation_ms": number("simulation_ms"),
                    "preparation_ms": number("preparation_ms"),
                    "render_cpu_ms": number("render_cpu_ms"),
                    "acquire_ms": number("acquire_ms"),
                    "presented": raw.get("presented", "").lower() == "true",
                    "gpu_ms": number("gpu_ms"),
                    "upload_bytes": number("upload_bytes"),
                    "peak_memory_bytes": number("peak_memory_bytes"),
                }
            )
    return rows


def parse_gpu_csv(path):
    rows = []
    if not path.exists():
        return rows
    with path.open(newline="", encoding="utf-8") as handle:
        for raw in csv.DictReader(handle):
            def number(key):
                value = raw.get(key, "")
                return float(value) if value not in ("", None) else None

            rows.append(
                {
                    "sample": int(raw["sample"]),
                    "scene_ms": number("scene_or_primary_pass_ms"),
                    "opaque_ms": number("opaque_ms"),
                    "transparent_ms": number("transparent_ms"),
                }
            )
    return rows


def display_signature(display):
    """Stable identity of a reported window placement (monitor, refresh, pos, size)."""
    display = display or {}
    size = display.get("window_size") or [0, 0]
    pos = display.get("window_position") or [0, 0]
    return (
        str(display.get("monitor") or "unknown"),
        round(float(display.get("refresh_hz") or 0.0), 2),
        int(pos[0]),
        int(pos[1]),
        int(size[0]),
        int(size[1]),
    )


def describe_display(display):
    display = display or {}
    return (
        f"monitor={display.get('monitor', 'unknown')!r} "
        f"refresh={float(display.get('refresh_hz') or 0.0):g} Hz "
        f"window={display.get('window_size', [0, 0])} at {display.get('window_position', [0, 0])}"
    )


def display_groups(runs):
    """Groups runs by reported display; mixed groups mean contaminated evidence."""
    groups = {}
    for run in runs:
        display = run.get("display") or {}
        if not display:
            continue
        signature = display_signature(display)
        entry = groups.setdefault(signature, {"display": display, "labels": []})
        entry["labels"].append(run.get("label") or run.get("arm") or "?")
    return groups


def validate_display_consistency(summary):
    """Rejects a summary whose runs landed on more than one display/window geometry."""
    groups = display_groups(summary.get("run_details") or [])
    if len(groups) > 1:
        details = "; ".join(
            f"{describe_display(entry['display'])} runs={entry['labels']}"
            for entry in groups.values()
        )
        raise ValueError(
            "mixed displays in one summary (evidence contamination): " + details
        )


def requested_monitor_mismatch(requested_monitor, display):
    """Returns a mismatch description when a run's reported display contradicts the request."""
    display = display or {}
    if not requested_monitor:
        return None
    monitor = str(display.get("monitor") or "")
    actual_hz = float(display.get("refresh_hz") or 0.0)
    if requested_monitor.startswith("refresh:"):
        try:
            expected_hz = float(requested_monitor.split(":", 1)[1])
        except ValueError:
            expected_hz = 0.0
        if expected_hz > 0.0 and abs(actual_hz - expected_hz) > 0.5:
            return (
                f"requested {requested_monitor!r} but run reported display "
                f"{display.get('monitor')!r} at {actual_hz:g} Hz"
            )
        return None
    if requested_monitor.startswith("size:"):
        # The report records window size, not monitor size; `size:` monitor selection
        # cannot be verified per run. Mixed-display detection in the summary still applies.
        return None
    if requested_monitor not in monitor:
        return (
            f"requested monitor {requested_monitor!r} but run reported display "
            f"{display.get('monitor')!r}"
        )
    return None


def summarize_run(run_dir, args):
    """Parse one profile run directory into a structured summary."""
    run_dir = Path(run_dir)
    report_path = run_dir / "frames.json"
    csv_path = run_dir / "frames.csv"
    log_path = run_dir / "stdout.log"
    report = json.loads(report_path.read_text(encoding="utf-8"))
    rows = parse_csv(csv_path)
    gpu_rows = parse_gpu_csv(run_dir / "frames.gpu.csv")
    log = log_path.read_text(encoding="utf-8", errors="replace") if log_path.exists() else ""
    expected_scenario = args.get("profile_scenario", "terrain")
    if report.get("scenario") != expected_scenario:
        raise ValueError(
            f"{run_dir.name}: expected {expected_scenario} scenario, got {report.get('scenario')}"
        )
    if report.get("frames", 0) <= 0 or report.get("presented_frames", 0) <= 0:
        raise ValueError(f"{run_dir.name}: no measured presented frames")
    workload = report.get("voxel_workload") or {}
    far_refresh = workload.get("far_refresh") or {}
    present_requested = report.get("present_mode_requested") or args.get("present_mode") or "auto"
    present_mode = report.get("present_mode") or "unknown"
    display = report.get("display") or {}
    # Reject silent display-placement fallback: a `--window-monitor` request must land on
    # a matching display (refresh or name), never the main/default display.
    monitor_args = args.get("extra_args") or []
    if "--window-monitor" in monitor_args:
        index = monitor_args.index("--window-monitor")
        requested_monitor = (
            monitor_args[index + 1] if index + 1 < len(monitor_args) else ""
        )
        mismatch = requested_monitor_mismatch(requested_monitor, display)
        if mismatch:
            raise ValueError(
                f"{run_dir.name}: window-monitor fallback: {mismatch}; refusing to "
                "record evidence on the wrong display"
            )
    photoreal_scale = float(report.get("photoreal_scale") or 1.0)
    bodycam_quality = report.get("bodycam_quality") or "full"
    near_photoreal_fast = bool(report.get("photoreal_near_fast", False))
    vegetation_reduced = bool(report.get("vegetation_reduced", False))
    present_fallback = present_requested not in ("auto", "default") and present_mode != present_requested
    transitions = workload.get("terrain_transitions", 0)
    if expected_scenario in ("terrain", "far-edit-race") and transitions < 2:
        raise ValueError(
            f"{run_dir.name}: {expected_scenario} profile observed {transitions} window transitions (<2); "
            "increase --warmup/--seconds or check startup"
        )
    if expected_scenario == "far-edit" and (
        far_refresh.get("edit_commits", 0) <= 0 or far_refresh.get("started", 0) <= 0
    ):
        raise ValueError(
            f"{run_dir.name}: far-edit profile observed no far edits/refreshes "
            f"(commits={far_refresh.get('edit_commits', 0)}, started={far_refresh.get('started', 0)})"
        )
    if expected_scenario == "far-edit-race" and (
        far_refresh.get("edit_commits", 0) <= 0
        or far_refresh.get("started", 0) <= 0
        or far_refresh.get("cancelled", 0) <= 0
    ):
        raise ValueError(
            f"{run_dir.name}: far-edit-race expected far edits, refreshes and cancelled>0; "
            f"commits={far_refresh.get('edit_commits', 0)} started={far_refresh.get('started', 0)} "
            f"cancelled={far_refresh.get('cancelled', 0)}"
        )
    intervals = presented_intervals(rows)
    interval_stats = stats(intervals)
    if interval_stats is None:
        raise ValueError(f"{run_dir.name}: no presented intervals")
    # Cross-check CSV reconstruction against the JSON report percentiles.
    for key in ("p50_ms", "p95_ms", "p99_ms", "max_ms"):
        reported = report.get(key)
        derived = interval_stats[key]
        if reported is None or abs(reported - derived) > max(0.05, abs(reported) * 0.01):
            raise ValueError(
                f"{run_dir.name}: interval {key} mismatch report={reported} csv={derived}"
            )
    over_refresh = [value for value in intervals if value > REFRESH_MS]
    over_strict = [value for value in intervals if value > STRICT_TARGET_MS]
    skipped = report.get("skipped_frames", 0)
    strict_pass = skipped == 0 and len(over_strict) == 0
    refresh_pass = skipped == 0 and len(over_refresh) == 0
    cpu_stages = report.get("cpu_stages") or {}
    gpu_stats = report.get("gpu_pass_statistics") or []
    gpu_primary = gpu_stats[0] if gpu_stats and gpu_stats[0] else None
    gpu_vegetation = report.get("vegetation_gpu_stages") or {}
    stage_stats = {}
    for key in ("simulation_ms", "preparation_ms", "render_cpu_ms", "acquire_ms", "frame_ms"):
        stage_stats[key] = stats([row[key] for row in rows if row[key] is not None])
    spikes = sorted(
        (
            {
                "frame": row["frame"],
                "preparation_ms": row["preparation_ms"],
                "render_cpu_ms": row["render_cpu_ms"],
                "simulation_ms": row["simulation_ms"],
                "frame_ms": row["frame_ms"],
            }
            for row in rows
            if row["preparation_ms"] is not None
        ),
        key=lambda row: row["preparation_ms"],
        reverse=True,
    )[:8]
    render_spikes = sorted(
        (
            {
                "frame": row["frame"],
                "render_cpu_ms": row["render_cpu_ms"],
                "preparation_ms": row["preparation_ms"],
                "frame_ms": row["frame_ms"],
            }
            for row in rows
            if row["render_cpu_ms"] is not None
        ),
        key=lambda row: row["render_cpu_ms"],
        reverse=True,
    )[:8]
    workspace = {
        "near_layers": workload.get("near_layers"),
        "near_quads": workload.get("near_quads"),
        "resident_chunks": workload.get("resident_chunks"),
        "far_lod": workload.get("far_lod"),
        "terrain_transitions": transitions,
        "destruction_commits": workload.get("destruction_commits"),
        "water_commits": workload.get("water_commits"),
        "full_publications": workload.get("full_publications"),
        "partial_publications": workload.get("partial_publications"),
        "far_refresh": far_refresh,
        "terrain": workload.get("terrain"),
    }
    logs = {
        "terrain_prepared": [line for line in log.splitlines() if "terrain window prepared:" in line],
        "terrain_published": [line for line in log.splitlines() if "terrain window published:" in line],
        "far_build": [line for line in log.splitlines() if line.startswith("Voxy far LOD:")],
        "far_refresh": [line for line in log.splitlines() if "far LOD edit refresh" in line],
        "rebuild": [line for line in log.splitlines() if line.startswith("Voxy background rebuild:")],
        "near_upload": [
            line for line in log.splitlines() if "background rebuild near upload" in line
        ],
        "errors": [line for line in log.splitlines() if "Error:" in line or "failed" in line.lower()],
    }
    return {
        "label": run_dir.name,
        "arm": args["arm"],
        "app": args["app"],
        "args": args["extra_args"],
        "profile_scenario": expected_scenario,
        "bodycam": "--bodycam" in args["extra_args"],
        "sync": bool(far_refresh.get("sync", False)),
        "present_mode_requested": present_requested,
        "present_mode": present_mode,
        "present_fallback": present_fallback,
        "display": display,
        "photoreal_scale": photoreal_scale,
        "bodycam_quality": bodycam_quality,
        "near_photoreal_fast": near_photoreal_fast,
        "vegetation_reduced": vegetation_reduced,
        "warmup_seconds": args["warmup"],
        "seconds": args["seconds"],
        "adapter": report.get("adapter"),
        "scenario": report.get("scenario"),
        "frames": report.get("frames"),
        "presented_frames": report.get("presented_frames"),
        "skipped_frames": skipped,
        "presented_intervals": report.get("presented_intervals"),
        "mean_presented_fps": report.get("mean_presented_fps"),
        "sampled_seconds": report.get("sampled_seconds"),
        "intervals": interval_stats,
        "json_report": {
            key: report.get(key)
            for key in (
                "p50_ms",
                "p95_ms",
                "p99_ms",
                "max_ms",
                "attempt_p99_ms",
                "over_120hz",
                "over_60hz",
                "frame_budget_met",
                "gpu_scope",
                "gpu_samples",
                "limitations",
            )
        },
        "budget": {
            "refresh_hz": REFRESH_HZ,
            "refresh_ms": REFRESH_MS,
            "strict_target_ms": STRICT_TARGET_MS,
            "misses_over_refresh": len(over_refresh),
            "misses_over_strict": len(over_strict),
            "over_60hz": report.get("over_60hz"),
            "strict_8_33_pass": strict_pass,
            "refresh_budget_pass": refresh_pass,
            "max_ms": interval_stats["max_ms"],
            "p99_ms": interval_stats["p99_ms"],
        },
        "evidence": {
            "strict_8_33_pass": strict_pass,
            "refresh_budget_pass": refresh_pass,
            "over_10ms": sum(1 for value in intervals if value > 10.0),
            "over_12ms": sum(1 for value in intervals if value > 12.0),
            "over_15ms": sum(1 for value in intervals if value > 15.0),
            "over_20ms": sum(1 for value in intervals if value > 20.0),
            "over_30ms": sum(1 for value in intervals if value > 30.0),
        },
        "cpu_stages": cpu_stages,
        "csv_stages": stage_stats,
        "gpu_primary": gpu_primary,
        "gpu_vegetation": gpu_vegetation,
        "gpu_csv_samples": len(gpu_rows),
        "prepare_spikes": spikes,
        "render_spikes": render_spikes,
        "workload": workspace,
        "logs": logs,
        "adapter_raw": report.get("adapter"),
    }


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return path


def prepare_output_dir(output, clean):
    """Create `output/runs` and optionally drop stale artifacts from an earlier run.

    By default existing per-run artifacts are kept (a re-run overwrites matching
    `pairNN-arm` directories). With `clean=True` the whole `runs/` directory and the
    generated root metadata (`summary.json`, `README.md`, `compare.json`,
    `ab_comparison.json`) are removed first, so re-running with fewer pairs/arms cannot
    leave stale evidence behind.
    """
    output.mkdir(parents=True, exist_ok=True)
    runs_dir = output / "runs"
    if clean:
        if runs_dir.exists():
            shutil.rmtree(runs_dir)
        for name in ("summary.json", "README.md", "compare.json", "ab_comparison.json"):
            stale = output / name
            if stale.exists():
                stale.unlink()
    runs_dir.mkdir(parents=True, exist_ok=True)
    return runs_dir


def median(values):
    ordered = sorted(values)
    if not ordered:
        return None
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) / 2.0


def aggregate_arm(runs):
    """Median-across-runs summary per arm."""
    arms = {}
    for run in runs:
        arms.setdefault(run["arm"], []).append(run)
    summary = {}
    for arm, arm_runs in arms.items():
        def med_runs(extract):
            values = [extract(run) for run in arm_runs]
            values = [value for value in values if value is not None]
            return median(values)

        summary[arm] = {
            "runs": len(arm_runs),
            "p50_ms": med_runs(lambda run: run["intervals"]["p50_ms"]),
            "p95_ms": med_runs(lambda run: run["intervals"]["p95_ms"]),
            "p99_ms": med_runs(lambda run: run["intervals"]["p99_ms"]),
            "max_ms": med_runs(lambda run: run["intervals"]["max_ms"]),
            "worst_max_ms": max(run["intervals"]["max_ms"] for run in arm_runs),
            "mean_presented_fps": med_runs(lambda run: run["mean_presented_fps"]),
            "misses_over_refresh": med_runs(lambda run: run["budget"]["misses_over_refresh"]),
            "misses_over_strict": med_runs(lambda run: run["budget"]["misses_over_strict"]),
            "over_60hz": med_runs(lambda run: run["budget"]["over_60hz"]),
            "over_10ms": med_runs(lambda run: run["evidence"]["over_10ms"]),
            "over_12ms": med_runs(lambda run: run["evidence"]["over_12ms"]),
            "over_15ms": med_runs(lambda run: run["evidence"]["over_15ms"]),
            "over_20ms": med_runs(lambda run: run["evidence"]["over_20ms"]),
            "over_30ms": med_runs(lambda run: run["evidence"]["over_30ms"]),
            "strict_8_33_pass_any": any(
                run["budget"]["strict_8_33_pass"] for run in arm_runs
            ),
            "strict_8_33_pass_all": all(
                run["budget"]["strict_8_33_pass"] for run in arm_runs
            ),
            "refresh_budget_pass_all": all(
                run["budget"]["refresh_budget_pass"] for run in arm_runs
            ),
            "frame_budget_met_any": any(
                run["json_report"].get("frame_budget_met") for run in arm_runs
            ),
        }
        # Median CPU-stage and far/near workload numbers across runs.
        stage_keys = sorted({key for run in arm_runs for key in run["cpu_stages"]})
        stages = {}
        for key in stage_keys:
            values = [
                run["cpu_stages"][key]
                for run in arm_runs
                if key in run["cpu_stages"] and run["cpu_stages"][key]
            ]
            stages[key] = {
                "p50_ms": median([value.get("p50_ms") for value in values]),
                "p99_ms": median([value.get("p99_ms") for value in values]),
                "max_ms": max(value.get("max_ms") for value in values),
                "samples": median([value.get("samples") for value in values]),
            }
        summary[arm]["cpu_stages"] = stages
        summary[arm]["prepare_spike_max_ms"] = max(
            (run["prepare_spikes"][0]["preparation_ms"] for run in arm_runs if run["prepare_spikes"]),
            default=None,
        )
        summary[arm]["prepare_spikes"] = sorted(
            (
                dict(spike, label=run["label"])
                for run in arm_runs
                for spike in run["prepare_spikes"][:3]
            ),
            key=lambda spike: spike["preparation_ms"],
            reverse=True,
        )[:6]
        near_layers = med_runs(lambda run: run["workload"].get("near_layers"))
        near_quads = med_runs(lambda run: run["workload"].get("near_quads"))
        far = [run["workload"].get("far_lod") for run in arm_runs if run["workload"].get("far_lod")]
        summary[arm]["workload"] = {
            "near_layers": near_layers,
            "near_quads": near_quads,
            "far_lod": far[0] if far else None,
            "terrain_transitions": med_runs(
                lambda run: run["workload"].get("terrain_transitions")
            ),
            "resident_chunks": med_runs(lambda run: run["workload"].get("resident_chunks")),
        }
        fr_keys = (
            "edit_commits",
            "started",
            "completed",
            "uploads",
            "stale_discarded",
            "cancelled",
            "coalesced",
            "prepacked",
        )
        fr_runs = [run["workload"].get("far_refresh") or {} for run in arm_runs]
        summary[arm]["far_refresh"] = {
            "sync": all(bool(fr.get("sync", False)) for fr in fr_runs),
            "totals": {key: sum(fr.get(key, 0) or 0 for fr in fr_runs) for key in fr_keys},
            "medians": {
                key: median([fr.get(key, 0) or 0 for fr in fr_runs]) for key in fr_keys
            },
            "per_run": [
                {
                    "label": run["label"],
                    **{
                        key: (run["workload"].get("far_refresh") or {}).get(key, 0) or 0
                        for key in fr_keys
                    },
                }
                for run in arm_runs
            ],
            "stage_max_ms": (stages.get("far_refresh") or {}).get("max_ms"),
        }
        terrain_runs = [run["workload"].get("terrain") or {} for run in arm_runs]
        terrain_runs = [terrain for terrain in terrain_runs if terrain]
        if terrain_runs:
            terrain_sum = lambda key: sum(
                terrain.get(key, 0) or 0 for terrain in terrain_runs
            )
            terrain_max = lambda key: max(
                (terrain.get(key, 0) or 0 for terrain in terrain_runs), default=0
            )
            summary[arm]["terrain"] = {
                "publications": terrain_sum("publications"),
                "near_prepacked": terrain_sum("near_prepacked"),
                "near_raw_fallbacks": terrain_sum("near_raw_fallbacks"),
                "max_near_upload_ms": terrain_max("max_near_upload_ms"),
                "max_near_upload_bytes": terrain_max("max_near_upload_bytes"),
                "max_content_ms": terrain_max("max_content_ms"),
                "max_far_upload_ms": terrain_max("max_far_upload_ms"),
                "max_publish_ms": terrain_max("max_publish_ms"),
                "worker_refresh_rounds": terrain_sum("worker_refresh_rounds"),
                "main_derive_fallbacks": terrain_sum("main_derive_fallbacks"),
                "max_main_derive_ms": terrain_max("max_main_derive_ms"),
                "rebuild_prepacked": terrain_sum("rebuild_prepacked"),
                "rebuild_batches": terrain_sum("rebuild_batches"),
                "rebuild_upload_bytes": terrain_sum("rebuild_upload_bytes"),
                "rebuild_deferred_batches": terrain_sum("rebuild_deferred_batches"),
                "rebuild_full_fallbacks": terrain_sum("rebuild_full_fallbacks"),
            }
        summary[arm]["bodycam"] = any(run.get("bodycam") for run in arm_runs)
        summary[arm]["photoreal_scale"] = arm_runs[0].get("photoreal_scale", 1.0)
        summary[arm]["bodycam_quality"] = arm_runs[0].get("bodycam_quality", "full")
        summary[arm]["near_photoreal_fast"] = all(
            run.get("near_photoreal_fast", False) for run in arm_runs
        )
        summary[arm]["vegetation_reduced"] = all(
            run.get("vegetation_reduced", False) for run in arm_runs
        )
        displays = [run.get("display") or {} for run in arm_runs]
        summary[arm]["display"] = displays[0] if displays and displays[0] else None
        present_modes = {run.get("present_mode", "unknown") for run in arm_runs}
        summary[arm]["present_mode"] = (
            next(iter(present_modes)) if len(present_modes) == 1 else sorted(present_modes)
        )
        summary[arm]["present_mode_requested"] = arm_runs[0].get(
            "present_mode_requested", "auto"
        )
        summary[arm]["present_fallback"] = any(
            run.get("present_fallback", False) for run in arm_runs
        )
        gpu_runs = [run["gpu_primary"] for run in arm_runs if run.get("gpu_primary")]
        summary[arm]["gpu_primary"] = (
            {
                key: median([gpu.get(key) for gpu in gpu_runs])
                for key in ("p50_ms", "p95_ms", "p99_ms", "max_ms")
            }
            if gpu_runs
            else None
        )
    return summary


def compare_pair(summary, left, right):
    """A/B deltas between two arms in an aggregate summary mapping."""
    if left not in summary or right not in summary:
        return None
    a, b = summary[left], summary[right]

    def nested(source, path):
        value = source
        for part in path:
            if not isinstance(value, dict):
                return None
            value = value.get(part)
        return value

    def delta(path):
        av, bv = nested(a, path), nested(b, path)
        if av is None or bv is None:
            return None
        return {
            "a": av,
            "b": bv,
            "abs_delta": bv - av,
            "change_percent": ((bv / av - 1.0) * 100.0) if av else None,
        }

    metric_paths = [
        ("p50_ms", ("p50_ms",)),
        ("p95_ms", ("p95_ms",)),
        ("p99_ms", ("p99_ms",)),
        ("max_ms", ("max_ms",)),
        ("mean_presented_fps", ("mean_presented_fps",)),
        ("misses_over_refresh", ("misses_over_refresh",)),
        ("misses_over_strict", ("misses_over_strict",)),
        ("over_10ms", ("over_10ms",)),
        ("over_12ms", ("over_12ms",)),
        ("over_15ms", ("over_15ms",)),
        ("over_20ms", ("over_20ms",)),
        ("over_30ms", ("over_30ms",)),
        ("far_refresh_stage_max_ms", ("far_refresh", "stage_max_ms")),
        ("far_refresh_edits_total", ("far_refresh", "totals", "edit_commits")),
        ("far_refresh_started_total", ("far_refresh", "totals", "started")),
        ("far_refresh_completed_total", ("far_refresh", "totals", "completed")),
        ("far_refresh_uploads_total", ("far_refresh", "totals", "uploads")),
        ("far_refresh_stale_total", ("far_refresh", "totals", "stale_discarded")),
        ("far_refresh_cancelled_total", ("far_refresh", "totals", "cancelled")),
        ("far_refresh_coalesced_total", ("far_refresh", "totals", "coalesced")),
        ("far_refresh_prepacked_total", ("far_refresh", "totals", "prepacked")),
    ]
    return {
        "a_arm": left,
        "b_arm": right,
        "metrics": {name: delta(path) for name, path in metric_paths},
        "workload": {"a": a.get("workload"), "b": b.get("workload")},
    }


def compare_arms(summary, order):
    """A/B deltas between the first two arms in `order`."""
    arms = [arm for arm in order if arm in summary]
    if len(arms) < 2:
        return None
    return compare_pair(summary, arms[0], arms[1])


def compare_summaries(before, after, label_a="before", label_b="after"):
    """Compare two summary.json documents for optimization A/B evidence."""
    arms_before = before.get("arms") or {}
    arms_after = after.get("arms") or {}
    result = {}
    for arm in sorted(set(arms_before) & set(arms_after)):
        a, b = arms_before[arm], arms_after[arm]
        metrics = {}
        for key in (
            "p50_ms",
            "p95_ms",
            "p99_ms",
            "max_ms",
            "worst_max_ms",
            "mean_presented_fps",
            "misses_over_refresh",
            "over_10ms",
            "over_12ms",
            "over_15ms",
            "over_20ms",
            "over_30ms",
            "prepare_spike_max_ms",
        ):
            av, bv = a.get(key), b.get(key)
            metrics[key] = {
                label_a: av,
                label_b: bv,
                "abs_delta": (bv - av) if av is not None and bv is not None else None,
                "change_percent": (
                    (bv / av - 1.0) * 100.0
                    if av not in (None, 0) and bv is not None
                    else None
                ),
            }
        result[arm] = metrics
    return {
        "before": before.get("output"),
        "after": after.get("output"),
        "arms": result,
    }


def format_readme(summary, compare=None):
    lines = []
    lines.append("# Windowed 1920x1080 frame-budget stress (far LOD + layered near)")
    lines.append("")
    lines.append(f"- Generated: {summary['generated_at']} (local)")
    lines.append(f"- Host: {summary['host']}")
    if isinstance(summary["app_sha256"], dict):
        for arm in summary["arm_order"]:
            lines.append(
                f"- App ({arm}): `{summary['apps'][arm]}` sha256 `{summary['app_sha256'][arm]}`"
            )
    else:
        lines.append(f"- App: `{summary['app']}` sha256 `{summary['app_sha256']}`")
    lines.append(
        f"- Display refresh assumption: {REFRESH_HZ:.0f} Hz (period {REFRESH_MS:.4f} ms); "
        f"strict target {STRICT_TARGET_MS:.2f} ms"
    )
    lines.append(
        f"- Mode: windowed 1920x1080 profile (`--profile-scenario {summary.get('profile_scenario', 'terrain')}`, "
        "physical window; not offscreen)."
    )
    lines.append(f"- Runs: {summary['runs']} ({summary['pairs']} alternating A/B pairs)")
    requested_present = summary.get("present_mode_requested", "auto")
    effective_present = sorted(
        {str(run.get("present_mode", "unknown")) for run in summary.get("run_details", [])}
    )
    lines.append(
        f"- Presentation: requested `{requested_present}`; effective "
        f"{', '.join(f'`{mode}`' for mode in effective_present) or '`unknown`'}"
    )
    runs_with_display = [
        run for run in summary.get("run_details", []) if run.get("display")
    ]
    display_groups_map = display_groups(runs_with_display)
    requested_suffix = (
        f" (requested via `--window-monitor {summary['window_monitor_requested']}`)"
        if summary.get("window_monitor_requested") not in (None, "default")
        else ""
    )
    mixed_displays = len(display_groups_map) > 1
    first_display = None
    if mixed_displays:
        lines.append(
            "- Displays: **MIXED — evidence contaminated / invalid for display-specific claims**"
        )
        for entry in display_groups_map.values():
            lines.append(
                f"  - {describe_display(entry['display'])}: runs {', '.join(entry['labels'])}"
            )
        lines.append(
            "- **Display warning:** runs in this summary landed on different displays or "
            "window geometries; do not attribute results to a single display and exclude the "
            "fallback runs before quoting numbers."
        )
    elif runs_with_display:
        first_display = runs_with_display[0].get("display")
        lines.append(
            "- Display/window: monitor `{monitor}` refresh {refresh:g} Hz, window {w}x{h} at ({x}, {y})".format(
                monitor=first_display.get("monitor", "unknown"),
                refresh=float(first_display.get("refresh_hz") or 0.0),
                w=(first_display.get("window_size") or [0, 0])[0],
                h=(first_display.get("window_size") or [0, 0])[1],
                x=(first_display.get("window_position") or [0, 0])[0],
                y=(first_display.get("window_position") or [0, 0])[1],
            )
            + requested_suffix
        )
    quality_parts = []
    for arm in summary.get("arm_order", []):
        data = summary.get("arms", {}).get(arm) or {}
        if data.get("bodycam"):
            quality_parts.append(
                f"{arm}: scale {data.get('photoreal_scale', 1.0):g}, quality {data.get('bodycam_quality', 'full')}, "
                f"near-LOD {'on' if data.get('near_photoreal_fast') else 'off'}, "
                f"vegetation {'reduced' if data.get('vegetation_reduced') else 'full'}"
            )
    if quality_parts:
        lines.append("- Photoreal/bodycam quality: " + "; ".join(quality_parts))
    if summary.get("extra_args"):
        lines.append(f"- Extra app arguments: `{' '.join(summary['extra_args'])}`")
    provenance = summary.get("provenance") or []
    if isinstance(provenance, str):
        provenance = [provenance]
    for item in provenance:
        lines.append(f"- Provenance: {item}")
    lines.append("")
    lines.append("## Strict 8.33 ms target status")
    lines.append("")
    lines.append(
        "The strict 8.33 ms target requires every presented interval to be below the "
        "120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum "
        "itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer "
        "jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs "
        "faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), "
        "p99/max and long-stall counts (>10/12/15/20/30 ms)."
    )
    lines.append("")
    display_refresh = float(first_display.get("refresh_hz") or 0.0) if first_display else 0.0
    if mixed_displays:
        lines.append(
            "**Mixed displays:** this summary mixes display placements; display-paced "
            "interval claims are invalid until fallback runs are excluded/re-run."
        )
        lines.append("")
    if display_refresh > 0.0 and abs(display_refresh - REFRESH_HZ) > 0.5:
        lines.append(
            f"**Display pacing:** the profile report recorded a {display_refresh:g} Hz display "
            f"(not {REFRESH_HZ:.0f} Hz); FIFO intervals are paced by that refresh quantum "
            f"({1000.0 / display_refresh:.4f} ms). The strict target remains the absolute "
            f"{STRICT_TARGET_MS:.2f} ms budget; compare against the recorded display, not the "
            "120 Hz assumption."
        )
        lines.append("")
    non_vsync_effective = any(
        run.get("present_mode") in ("immediate", "mailbox")
        for run in summary.get("run_details", [])
    )
    if non_vsync_effective:
        lines.append(
            "**Non-vsync presentation:** at least one arm ran with effective "
            "`immediate`/`mailbox`; intervals are no longer quantized by the 120 Hz "
            "vsync/compositor quantum and may exceed the display refresh (tearing / "
            "uncapped pacing). The strict <=8.33 ms target then measures application "
            "frame cost, not display scanout; intervals still end at application "
            "present and are not scanout timestamps. A FIFO run remains the display-"
            "paced evidence."
        )
        lines.append("")
    lines.append("| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |")
    lines.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for arm in summary["arm_order"]:
        data = summary["arms"].get(arm)
        if not data:
            continue
        lines.append(
            "| {arm} | {strict} | {refresh} | {p50:.3f} | {p95:.3f} | {p99:.3f} | {maxmed:.3f} | {worst:.3f} | {mref:.0f} | {mstr:.0f} | {o10:.0f} | {o12:.0f} | {o15:.0f} | {o20:.0f} | {o30:.0f} | {fps:.2f} |".format(
                arm=arm,
                strict="pass" if data["strict_8_33_pass_all"] else "FAIL",
                refresh="pass" if data["refresh_budget_pass_all"] else "FAIL",
                p50=data["p50_ms"],
                p95=data["p95_ms"],
                p99=data["p99_ms"],
                maxmed=data["max_ms"],
                worst=data["worst_max_ms"],
                mref=data["misses_over_refresh"],
                mstr=data["misses_over_strict"],
                o10=data["over_10ms"],
                o12=data["over_12ms"],
                o15=data["over_15ms"],
                o20=data["over_20ms"],
                o30=data["over_30ms"],
                fps=data["mean_presented_fps"],
            )
        )
    lines.append("")
    comparisons = compare if isinstance(compare, list) else ([compare] if compare else [])
    for comparison in comparisons:
        lines.append(f"## A/B comparison: {comparison['a_arm']} vs {comparison['b_arm']} (medians across runs)")
        lines.append("")
        lines.append(f"- A: `{comparison['a_arm']}`")
        lines.append(f"- B: `{comparison['b_arm']}`")
        lines.append("")
        lines.append("| metric | A | B | delta | change % |")
        lines.append("|---|---:|---:|---:|---:|")
        for key, item in comparison["metrics"].items():
            if item is None:
                continue
            change = "n/a" if item["change_percent"] is None else f"{item['change_percent']:+.2f}%"
            lines.append(
                f"| {key} | {item['a']:.3f} | {item['b']:.3f} | {item['abs_delta']:+.3f} | {change} |"
            )
        lines.append("")
    lines.append("## Near / far workload")
    lines.append("")
    for arm in summary["arm_order"]:
        data = summary["arms"].get(arm)
        if not data:
            continue
        workload = data["workload"]
        lines.append(
            f"- **{arm}**: near_layers={workload['near_layers']}, near_quads={workload['near_quads']}, "
            f"resident_chunks={workload['resident_chunks']}, terrain_transitions={workload['terrain_transitions']}"
        )
        if workload.get("far_lod"):
            far = workload["far_lod"]
            lines.append(
                "  - far_lod: layers={layers}, macro_candidates={macro_candidates}, macro_chunks={macro_chunks}, quads={quads}, "
                "masked_cells={masked_cells}, source_generated={source_chunks_generated}, cache_hits={cache_hits}, cache_misses={cache_misses}".format(
                    **far
                )
            )
    lines.append("")
    far_edit_arms = [
        arm
        for arm in summary["arm_order"]
        if (summary["arms"].get(arm, {}).get("far_refresh") or {}).get("totals", {}).get("started", 0) > 0
        or summary.get("profile_scenario") == "far-edit"
    ]
    if far_edit_arms:
        lines.append("## Far edit-refresh workload (genuine far-affecting edits)")
        lines.append("")
        lines.append(
            "Per-arm totals across runs; `far_refresh` CPU stage is the foreground time "
            "spent polling/starting/uploading (async) or building (sync)."
        )
        lines.append("")
        lines.append("| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | prepacked | far_refresh stage max ms |")
        lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for arm in summary["arm_order"]:
            data = summary["arms"].get(arm)
            if not data:
                continue
            fr = data.get("far_refresh") or {}
            totals = fr.get("totals") or {}
            stage_max = fr.get("stage_max_ms")
            lines.append(
                "| {arm} | {sync} | {edits} | {started} | {completed} | {uploads} | {stale} | {cancelled} | {coalesced} | {prepacked} | {stage} |".format(
                    arm=arm,
                    sync="yes" if fr.get("sync") else "no",
                    edits=totals.get("edit_commits", 0),
                    started=totals.get("started", 0),
                    completed=totals.get("completed", 0),
                    uploads=totals.get("uploads", 0),
                    stale=totals.get("stale_discarded", 0),
                    cancelled=totals.get("cancelled", 0),
                    coalesced=totals.get("coalesced", 0),
                    prepacked=totals.get("prepacked", 0),
                    stage="n/a" if stage_max is None else f"{stage_max:.3f}",
                )
            )
        lines.append("")
        lines.append(
            "| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | prepacked | far_refresh max ms | foreground max ms | >12 ms | >20 ms |"
        )
        lines.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for run in summary["run_details"]:
            fr = (run["workload"].get("far_refresh") or {})
            stage = (run["cpu_stages"].get("far_refresh") or {}).get("max_ms")
            lines.append(
                "| {label} | {arm} | {sync} | {edits} | {started} | {completed} | {uploads} | {stale} | {cancelled} | {coalesced} | {prepacked} | {stage} | {fmax:.3f} | {o12} | {o20} |".format(
                    label=run["label"],
                    arm=run["arm"],
                    sync="yes" if fr.get("sync") else "no",
                    edits=fr.get("edit_commits", 0),
                    started=fr.get("started", 0),
                    completed=fr.get("completed", 0),
                    uploads=fr.get("uploads", 0),
                    stale=fr.get("stale_discarded", 0),
                    cancelled=fr.get("cancelled", 0),
                    coalesced=fr.get("coalesced", 0),
                    prepacked=fr.get("prepacked", 0),
                    stage="n/a" if stage is None else f"{stage:.3f}",
                    fmax=run["intervals"]["max_ms"],
                    o12=run["evidence"]["over_12ms"],
                    o20=run["evidence"]["over_20ms"],
                )
            )
        lines.append("")
    lines.append("## CPU preparation stages (median per-run p99 / max across runs)")
    lines.append("")
    for arm in summary["arm_order"]:
        data = summary["arms"].get(arm)
        if not data:
            continue
        lines.append(f"### {arm}")
        lines.append("")
        lines.append("| stage | p50 ms | p99 ms | max ms | samples |")
        lines.append("|---|---:|---:|---:|---:|")
        for name, stage in sorted(data["cpu_stages"].items()):
            lines.append(
                f"| {name} | {stage['p50_ms']:.4f} | {stage['p99_ms']:.4f} | {stage['max_ms']:.4f} | {stage['samples']:.0f} |"
            )
        lines.append("")
        lines.append(
            "Top preparation spikes (ms, CSV frame): "
            + ", ".join(
                f"f{spike['frame']}={spike['preparation_ms']:.2f}"
                for spike in (data.get("prepare_spikes") or [])
            )
        )
        lines.append("")
    lines.append("## Per-run results")
    lines.append("")
    lines.append("| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|")
    for run in summary["run_details"]:
        workload = run["workload"]
        far = workload.get("far_lod")
        far_chunks = far["macro_chunks"] if far else 0
        lines.append(
            "| {label} | {arm} | {frames} | {skipped} | {p50:.3f} | {p95:.3f} | {p99:.3f} | {max:.3f} | {mref} | {mstr} | {o12} | {o20} | {fps:.2f} | {tr} | {near}/{far} |".format(
                label=run["label"],
                arm=run["arm"],
                frames=run["presented_frames"],
                skipped=run["skipped_frames"],
                p50=run["intervals"]["p50_ms"],
                p95=run["intervals"]["p95_ms"],
                p99=run["intervals"]["p99_ms"],
                max=run["intervals"]["max_ms"],
                mref=run["budget"]["misses_over_refresh"],
                mstr=run["budget"]["misses_over_strict"],
                o12=run["evidence"]["over_12ms"],
                o20=run["evidence"]["over_20ms"],
                fps=run["mean_presented_fps"],
                tr=workload["terrain_transitions"],
                near=workload["resident_chunks"],
                far=far_chunks,
            )
        )
    lines.append("")
    lines.append("## GPU (delayed Metal timestamps; primary resident voxel pass)")
    lines.append("")
    for arm in summary["arm_order"]:
        data = summary["arms"].get(arm)
        if not data:
            continue
        gpu = data.get("gpu_primary")
        if gpu:
            lines.append(
                f"- **{arm}**: p50={gpu['p50_ms']:.3f} ms, p95={gpu['p95_ms']:.3f} ms, p99={gpu['p99_ms']:.3f} ms, max={gpu.get('max_ms', float('nan')):.3f} ms"
            )
        else:
            lines.append(f"- **{arm}**: GPU timestamp queries unavailable")
    lines.append("")
    terrain_arms = [
        arm
        for arm in summary.get("arm_order", [])
        if (summary.get("arms", {}).get(arm) or {}).get("terrain")
    ]
    if terrain_arms:
        lines.append("## Terrain publication / near upload")
        lines.append("")
        lines.append(
            "Main-loop publication/near-upload counters (round 25): `near_prepacked` counts "
            "publications using worker-packed near quads, `max_publish_ms` the foreground "
            "publish span, `worker_refresh_rounds`/`main_derive_fallbacks` the source-change "
            "retry path, and `rebuild_*` the worker-packed near-chunk update batches "
            "(bounded chunks/bytes per frame; `full_fallbacks` = stale-layout atomic fallback)."
        )
        lines.append("")
        lines.append(
            "| arm | publications | near prepacked | near raw fallbacks | max near upload ms | max near bytes | max publish ms | max content ms | max far upload ms | worker refreshes | main derive fallbacks | max main derive ms | rebuild prepacked | rebuild batches | rebuild bytes | deferred | full fallbacks |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for arm in terrain_arms:
            terrain = summary["arms"][arm]["terrain"]
            lines.append(
                "| {arm} | {publications} | {near_prepacked} | {near_raw_fallbacks} | {max_near_upload_ms:.3f} | {max_near_upload_bytes} | {max_publish_ms:.3f} | {max_content_ms:.3f} | {max_far_upload_ms:.3f} | {worker_refresh_rounds} | {main_derive_fallbacks} | {max_main_derive_ms:.3f} | {rebuild_prepacked} | {rebuild_batches} | {rebuild_upload_bytes} | {rebuild_deferred_batches} | {rebuild_full_fallbacks} |".format(
                    arm=arm,
                    publications=terrain.get("publications", 0),
                    near_prepacked=terrain.get("near_prepacked", 0),
                    near_raw_fallbacks=terrain.get("near_raw_fallbacks", 0),
                    max_near_upload_ms=float(terrain.get("max_near_upload_ms", 0) or 0),
                    max_near_upload_bytes=terrain.get("max_near_upload_bytes", 0),
                    max_publish_ms=float(terrain.get("max_publish_ms", 0) or 0),
                    max_content_ms=float(terrain.get("max_content_ms", 0) or 0),
                    max_far_upload_ms=float(terrain.get("max_far_upload_ms", 0) or 0),
                    worker_refresh_rounds=terrain.get("worker_refresh_rounds", 0),
                    main_derive_fallbacks=terrain.get("main_derive_fallbacks", 0),
                    max_main_derive_ms=float(terrain.get("max_main_derive_ms", 0) or 0),
                    rebuild_prepacked=terrain.get("rebuild_prepacked", 0),
                    rebuild_batches=terrain.get("rebuild_batches", 0),
                    rebuild_upload_bytes=terrain.get("rebuild_upload_bytes", 0),
                    rebuild_deferred_batches=terrain.get("rebuild_deferred_batches", 0),
                    rebuild_full_fallbacks=terrain.get("rebuild_full_fallbacks", 0),
                )
            )
        lines.append("")
    lines.append("## Notes / limitations")
    lines.append("")
    lines.append("- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.")
    lines.append("- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.")
    lines.append("- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.")
    lines.append("- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.")
    lines.append("- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.")
    lines.append("- `far_refresh.prepacked` counts far builds whose quad packing and fingerprint hashing ran on a worker (round-24 upload-stall removal); `far_refresh stage max ms` is the foreground poll/apply/upload stage, not worker CPU time.")
    lines.append("- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.")
    if summary.get("profile_scenario") == "far-edit-race":
        lines.append("- `far-edit-race` scenario: same corner-halo far edits issued every tick; the character is teleported one chunk (+X) at ticks 300 and 900 to trigger two real terrain-window replacements while continuous edits keep a `PendingFarRefresh` in flight. The window request cancels it via `cancel_pending_far_refresh` (the same call terrain request/publish makes), so `cancelled > 0` is stress-verified; continuous dirty edits keep intermediate builds stale (completed/uploads may stay 0).")
    lines.append("- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.")
    if any(run.get("bodycam") for run in summary["run_details"]):
        lines.append("- Bodycam arm requires `--profile-scenario far-edit` and adds `--bodycam` (photoreal HDR pass with the far photoreal shader + CMOS/ISP post). When GPU timestamp samples are present in a bodycam run they come from the HDR photoreal scene pass timestamp slot (pre-CMOS/ISP post), while the profile's generic `gpu_scope` label still reads 'primary resident voxel pass only'; frame intervals/CPU stages remain the foreground metrics.")
        lines.append("- `bodycam-fast` adds `--far-photoreal-fast` (far-detail LOD: single-octave macro/fine noise and one-octave normal gradient; disables mineral stain, micro noise, specular AA and puddle/water ripples; 2-step dust instead of 8; palette, puddle mask/porous wetness, wet clearcoat, sky reflection, flashlight and fog stay shared). Default `bodycam` keeps full multi-octave detail, specular AA, ripples and 8-step dust.")
        scaled_arms = [
            f"{arm}={summary['arms'][arm].get('photoreal_scale', 1.0):g}"
            for arm in summary.get("arm_order", [])
            if (summary["arms"].get(arm) or {}).get("bodycam")
            and float((summary["arms"].get(arm) or {}).get("photoreal_scale", 1.0)) < 1.0
        ]
        if scaled_arms:
            lines.append("- Scaled photoreal arms render the HDR scene target at the listed fraction of the 1920x1080 output (0.75 = 1440x810, 0.5 = 960x540) and let the bodycam post linear sampler upscale to full output; LCD/default rendering and full-quality output are unchanged. Presets: `full`=1.0/full near+far+vegetation, `high`=0.85/full near+far+veg, `balanced`=0.75+near-PBR LOD+far-detail LOD+full vegetation, `performance`=0.5+near-PBR LOD+far-detail LOD+reduced vegetation (every other active plant instance).")
    if summary.get("profile_scenario") == "far-edit":
        lines.append("- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.")
    fallback_arms = [
        arm
        for arm in summary["arm_order"]
        if (summary["arms"].get(arm) or {}).get("present_fallback")
    ]
    if fallback_arms:
        lines.append(
            f"- Present-mode fallback: requested `{requested_present}` was not available "
            f"on this surface for {', '.join(fallback_arms)}; the effective mode stayed "
            "`fifo` (vsync), so those rows remain display-paced."
        )
    if non_vsync_effective:
        lines.append(
            "- Non-vsync arms (`immediate`/`mailbox` effective) bypass the swapchain "
            "display-sync wait; expect tearing/uncapped pacing (FPS above the display "
            "refresh), not scanout-verified frames. `--present-mode mailbox` falls back "
            "to FIFO on Metal (Mailbox is not advertised); `immediate` is available via "
            "`CAMetalLayer.displaySyncEnabled = false`."
        )
    lines.append("")
    return "\n".join(lines) + "\n"


def run_one(app, arm, run_dir, extra_args, warmup, seconds, timeout, profile_scenario="terrain"):
    run_dir.mkdir(parents=True, exist_ok=True)
    csv_path = run_dir / "frames.csv"
    log_path = run_dir / "stdout.log"
    command = [
        str(app),
        "--profile",
        str(csv_path),
        "--profile-scenario",
        profile_scenario,
        "--profile-warmup",
        str(warmup),
        "--profile-seconds",
        str(seconds),
        *extra_args,
    ]
    started = time.monotonic()
    with log_path.open("wb") as log:
        proc = subprocess.Popen(
            command,
            cwd=ROOT,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            returncode = proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait()
            elapsed = time.monotonic() - started
            raise RuntimeError(
                f"{arm} run timed out after {timeout}s ({elapsed:.1f}s wall); see {log_path}"
            )
    elapsed = time.monotonic() - started
    if returncode != 0:
        text = log_path.read_text(encoding="utf-8", errors="replace")
        tail = "\n".join(text.splitlines()[-12:])
        hint = ""
        if "could not create a desktop window" in text or "no display" in text.lower():
            hint = (
                " (no window/display session: this tool requires a real 1920x1080 "
                "window and GPU; use the Metal offscreen tests for headless hosts)"
            )
        raise RuntimeError(
            f"{arm} run failed with exit {returncode}{hint}; see {log_path}\n{tail}"
        )
    report_path = csv_path.with_suffix(".json")
    if not report_path.exists():
        raise RuntimeError(f"{arm} run exited 0 but produced no report {report_path}")
    return {
        "arm": arm,
        "extra_args": list(extra_args),
        "warmup": warmup,
        "seconds": seconds,
        "app": str(app),
        "wall_seconds": elapsed,
    }


def execute(args):
    present_args = ["--present-mode", args.present_mode] if args.present_mode else []
    monitor_args = ["--window-monitor", args.window_monitor] if args.window_monitor else []
    if args.compare_before and args.compare_after:
        before = json.loads(Path(args.compare_before).read_text(encoding="utf-8"))
        after = json.loads(Path(args.compare_after).read_text(encoding="utf-8"))
        result = compare_summaries(before, after)
        output = args.output if args.output else Path(args.compare_after).parent
        write_json(Path(output) / "compare.json", result)
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0
    if (args.before_app is None) != (args.after_app is None):
        raise SystemExit("--before-app and --after-app must be provided together")
    if args.before_app is not None:
        if args.compare_arm not in ARM_ARGS:
            raise SystemExit(f"unknown --compare-arm {args.compare_arm}")
        try:
            validate_arm_scenario([args.compare_arm], args.profile_scenario)
        except ValueError as error:
            raise SystemExit(str(error)) from error
        arms = ["before", "after"]
        extra = shlex.split(args.extra_args) if args.extra_args else []
        app_config = {
            "before": (
                args.before_app.resolve(),
                [*ARM_ARGS[args.compare_arm], *extra, *present_args, *monitor_args],
            ),
            "after": (
                args.after_app.resolve(),
                [*ARM_ARGS[args.compare_arm], *extra, *present_args, *monitor_args],
            ),
        }
    else:
        app = args.app.resolve()
        if not app.exists():
            raise SystemExit(
                f"app binary not found: {app}; build with `cargo build --locked --release -p voxy_app`"
            )
        if not args.arms:
            raise SystemExit("no arms selected")
        arms = [arm.strip() for arm in args.arms.split(",") if arm.strip()]
        unknown = [arm for arm in arms if arm not in ARM_ARGS]
        if unknown:
            raise SystemExit(f"unknown arm(s) {unknown}; choose from {', '.join(ARM_ARGS)}")
        try:
            validate_arm_scenario(arms, args.profile_scenario)
        except ValueError as error:
            raise SystemExit(str(error)) from error
        extra = shlex.split(args.extra_args) if args.extra_args else []
        app_config = {
            arm: (app, [*ARM_ARGS[arm], *extra, *present_args, *monitor_args])
            for arm in arms
        }
    if len(arms) < 1:
        raise SystemExit("choose at least one arm")
    for arm in arms:
        binary = app_config[arm][0]
        if not binary.exists():
            raise SystemExit(
                f"app binary not found for {arm}: {binary}; build with "
                "`cargo build --locked --release -p voxy_app`"
            )
    if args.pairs < 1:
        raise SystemExit("--pairs must be >= 1")
    output = args.output.resolve()
    runs_dir = prepare_output_dir(output, args.clean)
    run_details = []
    orders = []
    for pair in range(args.pairs):
        order = arms if pair % 2 == 0 else list(reversed(arms))
        orders.append(order)
        for arm in order:
            label = f"pair{pair + 1:02d}-{arm}"
            run_dir = runs_dir / label
            binary, extra_args = app_config[arm]
            meta = run_one(
                binary,
                arm,
                run_dir,
                extra_args,
                args.warmup,
                args.seconds,
                args.timeout,
                args.profile_scenario,
            )
            meta["arm"] = arm
            meta["app"] = str(binary)
            meta["extra_args"] = list(extra_args)
            meta["profile_scenario"] = args.profile_scenario
            run = summarize_run(run_dir, meta)
            run["pair"] = pair + 1
            run["order"] = "".join(arm[0].upper() for arm in order)
            run_details.append(run)
            print(
                f"pair {pair + 1:02d} {run['order']} {arm:8s}: "
                f"p50={run['intervals']['p50_ms']:.3f} p95={run['intervals']['p95_ms']:.3f} "
                f"p99={run['intervals']['p99_ms']:.3f} max={run['intervals']['max_ms']:.3f} ms, "
                f">8.3333={run['budget']['misses_over_refresh']} >12={run['evidence']['over_12ms']} "
                f">20={run['evidence']['over_20ms']} fps={run['mean_presented_fps']:.1f}",
                flush=True,
            )
    if args.before_app is not None:
        app_summary = "; ".join(
            f"{arm}={app_config[arm][0]}" for arm in arms
        )
        app_hashes = {arm: sha256(app_config[arm][0]) for arm in arms}
        apps = {arm: str(app_config[arm][0]) for arm in arms}
    else:
        app_summary = str(app_config[arms[0]][0])
        app_hashes = sha256(app_config[arms[0]][0])
        apps = {arms[0]: str(app_config[arms[0]][0])}
    summary = {
        "generated_at": time.strftime("%Y-%m-%d %H:%M:%S"),
        "host": f"{platform.platform()} ({platform.machine()})",
        "app": app_summary,
        "apps": apps,
        "app_sha256": app_hashes,
        "output": str(output),
        "profile_scenario": args.profile_scenario,
        "present_mode_requested": args.present_mode or "auto",
        "window_monitor_requested": args.window_monitor or "default",
        "pairs": args.pairs,
        "runs": len(run_details),
        "arm_order": arms,
        "orders": orders,
        "warmup_seconds": args.warmup,
        "seconds": args.seconds,
        "extra_args": shlex.split(args.extra_args) if args.extra_args else [],
        "strict_target_ms": STRICT_TARGET_MS,
        "refresh_hz": REFRESH_HZ,
        "refresh_ms": REFRESH_MS,
        "arms": aggregate_arm(run_details),
        "pairs_detail": [
            {
                "pair": pair + 1,
                "order": "".join(arm[0].upper() for arm in order),
                "runs": {
                    run["arm"]: {
                        "label": run["label"],
                        "p50_ms": run["intervals"]["p50_ms"],
                        "p95_ms": run["intervals"]["p95_ms"],
                        "p99_ms": run["intervals"]["p99_ms"],
                        "max_ms": run["intervals"]["max_ms"],
                        "misses_over_refresh": run["budget"]["misses_over_refresh"],
                        "over_12ms": run["evidence"]["over_12ms"],
                        "over_20ms": run["evidence"]["over_20ms"],
                        "mean_presented_fps": run["mean_presented_fps"],
                    }
                    for run in run_details
                    if run["pair"] == pair + 1
                },
            }
            for pair, order in enumerate(orders)
        ],
        "run_details": run_details,
    }
    comparisons = (
        [compare_pair(summary["arms"], arms[0], arm) for arm in arms[1:]]
        if len(arms) >= 2
        else []
    )
    comparisons = [item for item in comparisons if item]
    compare = comparisons[0] if comparisons else None
    if compare:
        summary["compare"] = compare
    if comparisons:
        summary["comparisons"] = comparisons
    validate_display_consistency(summary)
    write_json(output / "summary.json", summary)
    readme = format_readme(summary, comparisons)
    (output / "README.md").write_text(readme, encoding="utf-8")
    print("")
    print(readme)
    print(f"summary: {output / 'summary.json'}")
    print(f"readme:  {output / 'README.md'}")
    # Strict 8.33 ms gate is reported honestly; exit 2 only when --strict is requested.
    failed_strict = any(
        not data["strict_8_33_pass_all"] for data in summary["arms"].values()
    )
    if args.strict and failed_strict:
        print(
            f"STRICT TARGET FAILED: presented intervals exceed {STRICT_TARGET_MS:.2f} ms "
            f"(refresh period {REFRESH_MS:.4f} ms at {REFRESH_HZ:.0f} Hz)",
            file=sys.stderr,
        )
        return 2
    return 0


def build_parser():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--app", type=Path, default=DEFAULT_APP, help="release voxy_app binary")
    parser.add_argument(
        "--before-app",
        type=Path,
        help="optimization A/B: baseline app binary; alternates with --after-app",
    )
    parser.add_argument(
        "--after-app", type=Path, help="optimization A/B: candidate app binary"
    )
    parser.add_argument(
        "--compare-arm",
        default="far-lod",
        help="arm arguments used with --before-app/--after-app (default far-lod)",
    )
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT, help="evidence output dir")
    parser.add_argument(
        "--arms",
        default=",".join(DEFAULT_ARMS),
        help="comma list from baseline,layered,far-lod,far-async,far-sync,bodycam,bodycam-fast (default baseline,far-lod); far-sync/far-async A/B and bodycam/bodycam-fast need --profile-scenario far-edit (bodycam rejects terrain)",
    )
    parser.add_argument("--pairs", type=int, default=3, help="alternating A/B pairs (default 3)")
    parser.add_argument("--warmup", type=float, default=5.0, help="profile warmup seconds")
    parser.add_argument("--seconds", type=float, default=30.0, help="measured seconds")
    parser.add_argument("--timeout", type=float, default=120.0, help="per-run wall timeout seconds")
    parser.add_argument(
        "--extra-args",
        default="",
        help="extra app arguments appended to every arm (e.g. '--terrain-radius 0')",
    )
    parser.add_argument(
        "--profile-scenario",
        default="terrain",
        choices=("terrain", "far-edit", "far-edit-race"),
        help="profile scenario (terrain: walking + >=2 window transitions; far-edit: deterministic far-affecting edit bursts for far-sync/far-async/bodycam arms; far-edit-race: walking transitions + continuous far edits so a pending refresh is cancelled, cancelling>0)",
    )
    parser.add_argument(
        "--window-monitor",
        default=None,
        help="pass --window-monitor <name|refresh:MHZ|size:WxH> to voxy_app so stress windows open on a secondary display instead of the main screen (report records actual monitor/refresh/window size)",
    )
    parser.add_argument(
        "--present-mode",
        choices=("auto", "fifo", "mailbox", "immediate"),
        default=None,
        help="pass --present-mode to voxy_app for every arm (default: app default = FIFO/vsync); immediate/mailbox are non-vsync experiments, effective mode is reported and fallback is flagged",
    )
    parser.add_argument(
        "--clean",
        action="store_true",
        help="remove existing runs/ and generated summary/README metadata before running",
    )
    parser.add_argument("--strict", action="store_true", help="exit 2 when strict 8.33 ms target fails")
    parser.add_argument("--compare-before", type=Path, help="optimization A/B: before summary.json")
    parser.add_argument("--compare-after", type=Path, help="optimization A/B: after summary.json")
    return parser


def main():
    args = build_parser().parse_args()
    args.output = args.output if args.output else None
    return execute(args)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, ValueError) as error:
        print(f"qualify_window_stress: {error}", file=sys.stderr)
        sys.exit(1)
