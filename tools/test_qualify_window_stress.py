#!/usr/bin/env python3
"""Unit tests for tools/qualify_window_stress.py report parsing and A/B summaries."""
import csv
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

TOOL = Path(__file__).resolve().parent / "qualify_window_stress.py"
SPEC = importlib.util.spec_from_file_location("qualify_window_stress", TOOL)
qws = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(qws)


def make_run(
    root,
    intervals,
    *,
    skipped=0,
    transitions=2,
    far=True,
    arm="far-lod",
    far_refresh=None,
    extra_args=None,
    stage_far_refresh=None,
    present_requested="auto",
    present_mode="fifo",
    scenario=None,
    display_refresh_hz=120.0,
    terrain_workload=None,
    photoreal_scale=1.0,
    bodycam_quality="full",
):
    """Write synthetic frames.csv/json/gpu.csv/log matching voxy_shell profile output."""
    samples = []
    for index, interval in enumerate(intervals):
        if skipped and index == 2:
            samples.append((interval / 2.0, False))
            samples.append((interval / 2.0, True))
        else:
            samples.append((interval, True))
    csv_path = root / "frames.csv"
    with csv_path.open("w", newline="", encoding="utf-8") as handle:
        writer = csv.writer(handle)
        writer.writerow(
            [
                "frame",
                "frame_ms",
                "simulation_ms",
                "preparation_ms",
                "render_cpu_ms",
                "acquire_ms",
                "presented",
                "gpu_ms",
                "upload_bytes",
                "peak_memory_bytes",
            ]
        )
        for index, (frame_ms, presented) in enumerate(samples):
            writer.writerow(
                [
                    index,
                    f"{frame_ms:.6f}",
                    "0.100000",
                    "0.200000" if index != 1 else "12.000000",
                    "7.900000",
                    "7.500000",
                    "true" if presented else "false",
                    "",
                    "",
                    "",
                ]
            )
    rows = qws.parse_csv(csv_path)
    presented = qws.presented_intervals(rows)
    stats = qws.stats(presented)
    resolved_scenario = scenario or ("far-edit" if far_refresh else "terrain")
    report = {
        "scenario": resolved_scenario,
        "present_mode_requested": present_requested,
        "present_mode": present_mode,
        "display": {
            "monitor": "test-monitor",
            "refresh_hz": display_refresh_hz,
            "window_position": [100, 50],
            "window_size": [1920, 1080],
        },
        "photoreal_scale": photoreal_scale,
        "bodycam_quality": bodycam_quality,
        "adapter": 'AdapterInfo { name: "Test GPU", backend: Metal }',
        "frames": len(rows),
        "presented_frames": sum(1 for row in rows if row["presented"]),
        "skipped_frames": len(rows) - sum(1 for row in rows if row["presented"]),
        "presented_intervals": len(presented),
        "mean_presented_fps": reported_fps(rows),
        "warmup_seconds": 1.0,
        "measurement_seconds": 1.0,
        "sampled_seconds": sum(row["frame_ms"] for row in rows) / 1000.0,
        "p50_ms": stats["p50_ms"],
        "p95_ms": stats["p95_ms"],
        "p99_ms": stats["p99_ms"],
        "max_ms": stats["max_ms"],
        "attempt_p99_ms": 8.0,
        "over_120hz": sum(1 for value in presented if value > 1000.0 / 120.0),
        "over_60hz": sum(1 for value in presented if value > 1000.0 / 60.0),
        "frame_budget_met": False,
        "gpu_scope": "primary resident voxel pass only",
        "cpu_stages": {
            "rebuild_poll": {"samples": 2, "p50_ms": 0.001, "p95_ms": 0.002, "p99_ms": 0.002, "max_ms": 0.003},
            "far_refresh": {
                "samples": 2,
                "p50_ms": 0.0,
                "p95_ms": 0.0,
                "p99_ms": 0.0,
                "max_ms": 12.0 if stage_far_refresh is None else stage_far_refresh,
            },
        },
        "gpu_samples": 2,
        "gpu_pass_statistics": [
            {"samples": 2, "p50_ms": 1.2, "p95_ms": 2.0, "p99_ms": 2.2, "max_ms": 2.5},
            None,
            None,
        ],
        "gpu_ms": None,
        "upload_bytes": None,
        "peak_memory_bytes": None,
        "limitations": ["test"],
        "voxel_workload": {
            "includes_warmup": True,
            "simulation_ticks": 600,
            "destruction_commits": 1,
            "water_commits": 2,
            "resident_chunks": 18,
            "partial_publications": 1,
            "full_publications": 2,
            "terrain_transitions": transitions,
            "near_layers": 2 if far else 1,
            "near_quads": 2000,
            "far_refresh": far_refresh
            or {
                "sync": False,
                "edit_commits": 0,
                "started": 0,
                "completed": 0,
                "uploads": 0,
                "stale_discarded": 0,
                "cancelled": 0,
                "coalesced": 0,
            },
            "far_lod": {
                "layers": 2,
                "macro_candidates": 49,
                "macro_chunks": 45,
                "quads": 20446,
                "opaque_quads": 19711,
                "cutout_quads": 0,
                "translucent_quads": 735,
                "elided_macro_chunks": 4,
                "masked_cells": 27820,
                "source_chunks_generated": 181,
                "source_chunks_resident": 75,
                "cache_hits": 19,
                "cache_misses": 26,
                "cache_entries": 64,
                "cache_bytes": 449964,
                "cache_volume_entries": 68,
                "cache_volume_bytes": 8912896,
            }
            if far
            else None,
            **({"terrain": terrain_workload} if terrain_workload is not None else {}),
        },
    }
    (root / "frames.json").write_text(json.dumps(report), encoding="utf-8")
    (root / "frames.gpu.csv").write_text(
        "sample,scene_or_primary_pass_ms,opaque_ms,transparent_ms\n0,1.2,0.0,\n", encoding="utf-8"
    )
    (root / "stdout.log").write_text(
        "Voxy terrain window prepared: center=ChunkPos { x: 0, y: 0, z: 0 }\n"
        "Voxy terrain window published: center=ChunkPos { x: 0, y: 0, z: 0 }\n",
        encoding="utf-8",
    )
    return dict(
        arm=arm,
        app="test",
        extra_args=extra_args if extra_args is not None else ["--stream-terrain"],
        profile_scenario=resolved_scenario,
        present_mode=present_requested,
        warmup=1.0,
        seconds=1.0,
    )


def reported_fps(rows):
    presented = sum(1 for row in rows if row["presented"])
    elapsed = sum(row["frame_ms"] for row in rows)
    return presented * 1000.0 / elapsed


class PresentIntervalsTest(unittest.TestCase):
    def test_skipped_attempts_sum_between_presents(self):
        rows = [
            {"frame_ms": 2.0, "presented": True},
            {"frame_ms": 4.0, "presented": False},
            {"frame_ms": 5.0, "presented": True},
            {"frame_ms": 2.0, "presented": True},
            {"frame_ms": 3.0, "presented": False},
            {"frame_ms": 4.0, "presented": False},
            {"frame_ms": 5.0, "presented": True},
        ]
        self.assertEqual(qws.presented_intervals(rows), [9.0, 2.0, 12.0])

    def test_percentile_is_nearest_rank(self):
        values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0]
        self.assertEqual(qws.percentile(values, 0.50), 5.0)
        self.assertEqual(qws.percentile(values, 0.95), 10.0)
        self.assertEqual(qws.percentile(values, 0.99), 10.0)
        self.assertIsNone(qws.percentile([], 0.5))


class SummarizeRunTest(unittest.TestCase):
    def test_strict_and_refresh_budgets(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(root, [8.0, 8.2, 8.4, 9.0, 12.0])
            run = qws.summarize_run(root, meta)
            self.assertEqual(run["intervals"]["p50_ms"], 8.4)
            self.assertEqual(run["intervals"]["max_ms"], 12.0)
            self.assertEqual(run["budget"]["misses_over_refresh"], 3)  # 8.4, 9.0, 12.0
            self.assertEqual(run["budget"]["misses_over_strict"], 3)
            self.assertFalse(run["budget"]["strict_8_33_pass"])
            self.assertFalse(run["budget"]["refresh_budget_pass"])
            self.assertEqual(run["evidence"]["over_10ms"], 1)
            self.assertEqual(run["evidence"]["over_12ms"], 0)
            self.assertEqual(run["workload"]["near_layers"], 2)
            self.assertEqual(run["workload"]["far_lod"]["macro_chunks"], 45)
            self.assertEqual(run["workload"]["terrain_transitions"], 2)
            self.assertEqual(run["gpu_primary"]["p99_ms"], 2.2)
            self.assertIn("rebuild_poll", run["cpu_stages"])
            self.assertEqual(run["prepare_spikes"][0]["preparation_ms"], 12.0)

    def test_strict_pass_when_all_intervals_within_target(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(root, [8.0, 8.1, 8.2])
            run = qws.summarize_run(root, meta)
            self.assertTrue(run["budget"]["strict_8_33_pass"])
            self.assertTrue(run["budget"]["refresh_budget_pass"])
            self.assertEqual(run["budget"]["misses_over_refresh"], 0)

    def test_skipped_frames_prevent_budget_pass(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(root, [8.0, 8.1, 8.2], skipped=1)
            run = qws.summarize_run(root, meta)
            self.assertEqual(run["skipped_frames"], 1)
            self.assertFalse(run["budget"]["strict_8_33_pass"])
            # The intervening attempt is summed into the presented interval.
            self.assertEqual(run["intervals"]["max_ms"], 8.2)

    def test_missing_transitions_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(root, [8.0, 8.1], transitions=1)
            with self.assertRaises(ValueError):
                qws.summarize_run(root, meta)


class AggregateTest(unittest.TestCase):
    def test_aggregate_and_compare_arms(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            runs = []
            for index, (arm, intervals) in enumerate(
                [
                    ("baseline", [8.2, 8.4, 9.0]),
                    ("far-lod", [8.2, 8.5, 12.0]),
                    ("far-lod", [8.2, 8.6, 13.0]),
                ]
            ):
                run_dir = root / f"run{index}"
                run_dir.mkdir()
                meta = make_run(run_dir, intervals, far=arm == "far-lod", arm=arm)
                run = qws.summarize_run(run_dir, meta)
                run["label"] = run_dir.name
                runs.append(run)
        summary = qws.aggregate_arm(runs)
        self.assertEqual(summary["baseline"]["runs"], 1)
        self.assertEqual(summary["far-lod"]["runs"], 2)
        self.assertEqual(summary["far-lod"]["p99_ms"], 12.5)
        self.assertEqual(summary["far-lod"]["max_ms"], 12.5)
        self.assertEqual(summary["far-lod"]["worst_max_ms"], 13.0)
        self.assertEqual(summary["far-lod"]["prepare_spikes"][0]["preparation_ms"], 12.0)
        compare = qws.compare_arms(summary, ["baseline", "far-lod"])
        self.assertEqual(compare["a_arm"], "baseline")
        self.assertEqual(compare["b_arm"], "far-lod")
        self.assertGreater(compare["metrics"]["max_ms"]["abs_delta"], 0)

    def test_compare_summaries_reports_deltas(self):
        before = {
            "output": "before",
            "arms": {
                "far-lod": {
                    "p99_ms": 12.0,
                    "max_ms": 32.0,
                    "worst_max_ms": 35.0,
                    "over_20ms": 3.0,
                    "prepare_spike_max_ms": 32.0,
                }
            },
        }
        after = {
            "output": "after",
            "arms": {
                "far-lod": {
                    "p99_ms": 9.0,
                    "max_ms": 11.0,
                    "worst_max_ms": 12.0,
                    "over_20ms": 0.0,
                    "prepare_spike_max_ms": 2.0,
                }
            },
        }
        result = qws.compare_summaries(before, after)
        metrics = result["arms"]["far-lod"]
        self.assertEqual(metrics["p99_ms"]["abs_delta"], -3.0)
        self.assertEqual(metrics["p99_ms"]["change_percent"], -25.0)
        self.assertEqual(metrics["over_20ms"]["abs_delta"], -3.0)
        self.assertEqual(metrics["over_20ms"]["change_percent"], -100.0)

    def test_readme_contains_target_and_workload(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(root, [8.0, 8.2, 8.4, 8.6], far=True)
            run = qws.summarize_run(root, meta)
            run["label"] = "run"
            summary = {
                "generated_at": "now",
                "host": "test",
                "app": "voxy_app",
                "app_sha256": "0" * 64,
                "output": str(root),
                "pairs": 1,
                "runs": 2,
                "arm_order": ["baseline", "far-lod"],
                "orders": [["baseline", "far-lod"]],
                "arms": qws.aggregate_arm([run]),
                "run_details": [run],
            }
            readme = qws.format_readme(summary)
            self.assertIn("Strict 8.33 ms target status", readme)
            self.assertIn("far-lod", readme)
            self.assertIn("near/far chunks", readme)
            self.assertIn("far_lod", readme)
            self.assertIn("preparation spikes", readme)

    def test_readme_lists_multiple_arm_comparisons_and_app_hashes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            base = qws.summarize_run(root, make_run(root, [8.0, 8.2, 8.4, 8.6], far=False, arm="baseline"))
            base["label"] = "b"
            far = qws.summarize_run(root, make_run(root, [8.0, 8.3, 9.0, 9.2], far=True, arm="far-lod"))
            far["label"] = "f"
            summary = {
                "generated_at": "now",
                "host": "test",
                "app": "a; b",
                "apps": {"baseline": "/tmp/a", "far-lod": "/tmp/b"},
                "app_sha256": {"baseline": "0" * 64, "far-lod": "1" * 64},
                "output": str(root),
                "pairs": 1,
                "runs": 2,
                "arm_order": ["baseline", "far-lod"],
                "orders": [["baseline", "far-lod"]],
                "arms": qws.aggregate_arm([base, far]),
                "run_details": [base, far],
                "extra_args": ["--terrain-radius", "0"],
            }
            comparisons = [qws.compare_pair(summary["arms"], "baseline", "far-lod")]
            readme = qws.format_readme(summary, comparisons)
            self.assertIn("App (baseline): `/tmp/a`", readme)
            self.assertIn("A/B comparison: baseline vs far-lod", readme)
            self.assertIn("--terrain-radius 0", readme)


class OutputDirTest(unittest.TestCase):
    def test_clean_removes_stale_runs_and_generated_metadata(self):
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp)
            (output / "runs" / "pair03-baseline").mkdir(parents=True)
            (output / "runs" / "pair03-baseline" / "frames.csv").write_text("stale")
            (output / "runs" / "pair09-far-lod").mkdir()
            for name in ("summary.json", "README.md", "compare.json", "ab_comparison.json"):
                (output / name).write_text("stale")
            # Default: keep existing artifacts and just ensure runs/ exists.
            runs_dir = qws.prepare_output_dir(output, clean=False)
            self.assertTrue((runs_dir / "pair03-baseline" / "frames.csv").exists())
            self.assertTrue((runs_dir / "pair09-far-lod").exists())
            self.assertTrue((output / "summary.json").exists())
            # Clean: remove runs/ and generated root metadata, then recreate runs/.
            runs_dir = qws.prepare_output_dir(output, clean=True)
            self.assertTrue(runs_dir.is_dir())
            self.assertEqual(list(runs_dir.iterdir()), [])
            for name in ("summary.json", "README.md", "compare.json", "ab_comparison.json"):
                self.assertFalse((output / name).exists())

    def test_clean_flag_defaults_off_and_keep_runs_is_gone(self):
        parser = qws.build_parser()
        args = parser.parse_args(["--output", "/tmp/example"])
        self.assertFalse(args.clean)
        args = parser.parse_args(["--clean", "--output", "/tmp/example"])
        self.assertTrue(args.clean)
        with self.assertRaises(SystemExit):
            parser.parse_args(["--keep-runs", "--output", "/tmp/example"])

    def test_readme_includes_provenance_lines(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            run = qws.summarize_run(root, make_run(root, [8.0, 8.2, 8.4], far=True))
            run["label"] = "r"
            summary = {
                "generated_at": "now",
                "host": "test",
                "app": "target/release/voxy_app",
                "app_sha256": "0" * 64,
                "output": str(root),
                "pairs": 1,
                "runs": 1,
                "arm_order": ["far-lod"],
                "orders": [["far-lod"]],
                "arms": qws.aggregate_arm([run]),
                "run_details": [run],
                "provenance": [
                    "Archived from /tmp/run; hashes recorded.",
                    "ab_comparison.json is summary['compare'].",
                ],
            }
            readme = qws.format_readme(summary)
            self.assertIn("- Provenance: Archived from /tmp/run; hashes recorded.", readme)
            self.assertIn("ab_comparison.json is summary['compare'].", readme)


class FarEditTest(unittest.TestCase):
    def test_present_mode_recorded_with_non_vsync_and_fallback_notes(self):
        parser = qws.build_parser()
        self.assertEqual(parser.parse_args(["--present-mode", "immediate"]).present_mode, "immediate")
        self.assertIsNone(parser.parse_args([]).present_mode)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            immediate_dir = root / "immediate"
            immediate_dir.mkdir()
            meta = make_run(
                immediate_dir,
                [4.0, 4.2, 5.0],
                far=True,
                arm="far-async",
                present_requested="immediate",
                present_mode="immediate",
            )
            run = qws.summarize_run(immediate_dir, meta)
            self.assertEqual(run["present_mode_requested"], "immediate")
            self.assertEqual(run["present_mode"], "immediate")
            self.assertFalse(run["present_fallback"])
            summary = qws.aggregate_arm([run])
            self.assertEqual(summary["far-async"]["present_mode"], "immediate")
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "terrain",
                    "present_mode_requested": "immediate",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["far-async"],
                    "orders": [["far-async"]],
                    "arms": summary,
                    "run_details": [run],
                }
            )
            self.assertIn("Presentation: requested `immediate`; effective `immediate`", readme)
            self.assertIn("**Non-vsync presentation:**", readme)
            self.assertIn("not display scanout", readme)
            self.assertIn("Display/window: monitor `test-monitor` refresh 120 Hz", readme)
            # A 160 Hz secondary display changes the FIFO pacing quantum; the README must
            # record the actual display instead of assuming 120 Hz.
            hz_dir = root / "hz160"
            hz_dir.mkdir()
            meta = make_run(
                hz_dir,
                [6.2, 6.3, 6.4],
                far=True,
                arm="far-async",
                present_requested="fifo",
                present_mode="fifo",
                display_refresh_hz=160.0,
            )
            run160 = qws.summarize_run(hz_dir, meta)
            self.assertEqual(run160["display"]["refresh_hz"], 160.0)
            summary160 = qws.aggregate_arm([run160])
            readme160 = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "terrain",
                    "present_mode_requested": "fifo",
                    "window_monitor_requested": "refresh:160",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["far-async"],
                    "orders": [["far-async"]],
                    "arms": summary160,
                    "run_details": [run160],
                }
            )
            self.assertIn("recorded a 160 Hz display", readme160)
            self.assertIn("requested via `--window-monitor refresh:160`", readme160)
            # Mailbox is not advertised on Metal: effective FIFO is flagged as fallback.
            fallback_dir = root / "fallback"
            fallback_dir.mkdir()
            meta = make_run(
                fallback_dir,
                [8.0, 8.2, 8.4],
                far=True,
                arm="far-async",
                present_requested="mailbox",
                present_mode="fifo",
            )
            run = qws.summarize_run(fallback_dir, meta)
            self.assertTrue(run["present_fallback"])
            summary = qws.aggregate_arm([run])
            self.assertTrue(summary["far-async"]["present_fallback"])
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "terrain",
                    "present_mode_requested": "mailbox",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["far-async"],
                    "orders": [["far-async"]],
                    "arms": summary,
                    "run_details": [run],
                }
            )
            self.assertIn("Present-mode fallback", readme)
            self.assertNotIn("**Non-vsync presentation:**", readme)

    def test_far_edit_race_requires_cancelled_counter_and_readme_note(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            counters = {
                "sync": False,
                "edit_commits": 500,
                "started": 190,
                "completed": 60,
                "uploads": 55,
                "stale_discarded": 200,
                "cancelled": 2,
                "coalesced": 300,
            }
            meta = make_run(
                root,
                [8.0, 8.2, 8.4],
                transitions=2,
                far=2,
                far_refresh=counters,
                scenario="far-edit-race",
            )
            run = qws.summarize_run(root, meta)
            self.assertEqual(run["profile_scenario"], "far-edit-race")
            self.assertEqual(run["workload"]["far_refresh"]["cancelled"], 2)
            summary = qws.aggregate_arm([run])
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "far-edit-race",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["far-async"],
                    "orders": [["far-async"]],
                    "arms": summary,
                    "run_details": [run],
                }
            )
            self.assertIn("`far-edit-race` scenario", readme)
            # cancelled==0 and missing transitions must both be rejected for this scenario.
            no_cancel = dict(counters, cancelled=0)
            meta = make_run(
                root,
                [8.0, 8.2, 8.4],
                transitions=2,
                far=2,
                far_refresh=no_cancel,
                scenario="far-edit-race",
            )
            with self.assertRaises(ValueError):
                qws.summarize_run(root, meta)
            meta = make_run(
                root,
                [8.0, 8.2, 8.4],
                transitions=0,
                far=2,
                far_refresh=counters,
                scenario="far-edit-race",
            )
            with self.assertRaises(ValueError):
                qws.summarize_run(root, meta)

    def test_window_monitor_refresh_fallback_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(
                root,
                [8.0, 8.2, 8.4],
                far=True,
                arm="far-async",
                extra_args=["--stream-terrain", "--window-monitor", "refresh:160"],
                display_refresh_hz=120.0,
            )
            with self.assertRaises(ValueError):
                qws.summarize_run(root, meta)
            meta = make_run(
                root,
                [6.2, 6.3, 6.4],
                far=True,
                arm="far-async",
                extra_args=["--stream-terrain", "--window-monitor", "refresh:160"],
                display_refresh_hz=160.0,
            )
            run = qws.summarize_run(root, meta)
            self.assertEqual(run["display"]["refresh_hz"], 160.0)

    def test_window_monitor_name_and_mixed_display_detection(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            meta = make_run(
                root,
                [8.0, 8.2, 8.4],
                far=True,
                arm="far-async",
                extra_args=["--stream-terrain", "--window-monitor", "Monitor #10100"],
                display_refresh_hz=160.0,
            )
            # make_run reports `test-monitor`; a requested name must match the report.
            with self.assertRaises(ValueError):
                qws.summarize_run(root, meta)
            self.assertIsNone(
                qws.requested_monitor_mismatch("size:3840x2160", {"monitor": "Monitor #41055", "refresh_hz": 120.0})
            )
            self.assertIsNotNone(
                qws.requested_monitor_mismatch("Monitor #10100", {"monitor": "Monitor #41055", "refresh_hz": 120.0})
            )
            good = qws.summarize_run(
                root,
                make_run(
                    root,
                    [8.0, 8.2, 8.4],
                    far=True,
                    arm="far-async",
                    extra_args=["--stream-terrain"],
                    display_refresh_hz=160.0,
                ),
            )
            good["label"] = "pair01-good"
            bad_dir = root / "bad"
            bad_dir.mkdir()
            bad = qws.summarize_run(
                bad_dir,
                make_run(
                    bad_dir,
                    [8.0, 8.2, 8.4],
                    far=True,
                    arm="far-async",
                    extra_args=["--stream-terrain"],
                    display_refresh_hz=120.0,
                ),
            )
            bad["label"] = "pair01-bad"
            summary = {
                "generated_at": "now",
                "host": "test",
                "app": "app",
                "app_sha256": "0" * 64,
                "output": str(root),
                "profile_scenario": "far-edit",
                "pairs": 1,
                "runs": 2,
                "arm_order": ["far-async"],
                "orders": [["far-async"]],
                "arms": qws.aggregate_arm([good, bad]),
                "run_details": [good, bad],
            }
            with self.assertRaises(ValueError):
                qws.validate_display_consistency(summary)
            readme = qws.format_readme(summary)
            self.assertIn("MIXED", readme)
            self.assertIn("pair01-good", readme)
            self.assertIn("pair01-bad", readme)
            self.assertIn("Display warning", readme)
            self.assertNotIn("Display/window: monitor `test-monitor` refresh 160 Hz", readme)

    def test_terrain_telemetry_extracted_into_readme(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            run_dir = root / "terrain"
            run_dir.mkdir()
            terrain = {
                "publications": 3,
                "near_prepacked": 3,
                "near_raw_fallbacks": 0,
                "last_near_upload_ms": 0.4,
                "max_near_upload_ms": 0.52,
                "last_near_upload_bytes": 70000,
                "max_near_upload_bytes": 70400,
                "last_content_ms": 0.4,
                "max_content_ms": 0.45,
                "last_far_upload_ms": 0.25,
                "max_far_upload_ms": 0.3,
                "last_publish_ms": 1.1,
                "max_publish_ms": 1.4,
                "worker_refresh_rounds": 2,
                "main_derive_fallbacks": 0,
                "max_main_derive_ms": 0.0,
                "rebuild_prepacked": 3,
                "rebuild_batches": 2,
                "rebuild_upload_bytes": 12000,
                "rebuild_deferred_batches": 1,
                "rebuild_full_fallbacks": 0,
            }
            meta = make_run(
                run_dir,
                [6.2, 6.3, 6.4],
                transitions=2,
                arm="far-lod",
                extra_args=["--stream-terrain", "--far-lod"],
                terrain_workload=terrain,
            )
            run = qws.summarize_run(run_dir, meta)
            summary = qws.aggregate_arm([run])
            self.assertEqual(summary["far-lod"]["terrain"]["near_prepacked"], 3)
            self.assertEqual(summary["far-lod"]["terrain"]["rebuild_deferred_batches"], 1)
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "terrain",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["far-lod"],
                    "orders": [["far-lod"]],
                    "arms": summary,
                    "run_details": [run],
                }
            )
            self.assertIn("## Terrain publication / near upload", readme)
            self.assertIn("near prepacked", readme)
            self.assertIn("| far-lod | 3 | 3 | 0 | 0.520 | 70400 | 1.400 | 0.450 | 0.300 | 2 | 0 | 0.000 | 3 | 2 | 12000 | 1 | 0 |", readme)

    def test_scaled_photoreal_arms_are_reported(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            run_dir = root / "bodycam-75"
            run_dir.mkdir()
            meta = make_run(
                run_dir,
                [8.0, 8.2, 8.4],
                far=True,
                arm="bodycam-75",
                extra_args=["--stream-terrain", "--far-lod", "--bodycam", "--photoreal-scale", "0.75"],
                photoreal_scale=0.75,
                bodycam_quality="custom",
            )
            run = qws.summarize_run(run_dir, meta)
            self.assertEqual(run["photoreal_scale"], 0.75)
            self.assertEqual(run["bodycam_quality"], "custom")
            summary = qws.aggregate_arm([run])
            self.assertEqual(summary["bodycam-75"]["photoreal_scale"], 0.75)
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "far-edit",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["bodycam-75"],
                    "orders": [["bodycam-75"]],
                    "arms": summary,
                    "run_details": [run],
                }
            )
            self.assertIn(
                "Photoreal/bodycam quality: bodycam-75: scale 0.75, quality custom, near-LOD off, vegetation full",
                readme,
            )
            self.assertIn("Scaled photoreal arms render the HDR scene target", readme)
            self.assertIn("0.75 = 1440x810", readme)

    def test_bodycam_arm_requires_far_edit_scenario(self):
        qws.validate_arm_scenario(["far-async", "far-sync"], "terrain")
        qws.validate_arm_scenario(["far-lod", "bodycam"], "far-edit")
        qws.validate_arm_scenario(["bodycam", "bodycam-fast"], "far-edit")
        qws.validate_arm_scenario(["bodycam-75", "bodycam-50"], "far-edit")
        qws.validate_arm_scenario(["bodycam-balanced"], "far-edit")
        self.assertIn("--photoreal-scale", qws.ARM_ARGS["bodycam-75"])
        self.assertIn("--photoreal-scale", qws.ARM_ARGS["bodycam-50"])
        self.assertIn("--bodycam-quality", qws.ARM_ARGS["bodycam-balanced"])
        with self.assertRaises(ValueError):
            qws.validate_arm_scenario(["bodycam-75"], "terrain")
        with self.assertRaises(ValueError):
            qws.validate_arm_scenario(["bodycam"], "terrain")
        with self.assertRaises(ValueError):
            qws.validate_arm_scenario(["bodycam-fast"], "terrain")
        with self.assertRaises(ValueError):
            qws.validate_arm_scenario(["far-async", "bodycam"], "terrain")
        self.assertIn("--profile-scenario far-edit --arms far-lod,bodycam", qws.__doc__)
        help_text = " ".join(qws.build_parser().format_help().split())
        self.assertIn("bodycam rejects terrain", help_text)
        self.assertIn("far-edit: deterministic far-affecting edit bursts", help_text)

    def test_far_edit_requires_far_refresh_counters(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            zero = {
                "sync": False,
                "edit_commits": 0,
                "started": 0,
                "completed": 0,
                "uploads": 0,
                "stale_discarded": 0,
                "cancelled": 0,
                "coalesced": 0,
            }
            meta = make_run(root, [8.0, 8.2, 8.4], transitions=0, far_refresh=zero)
            with self.assertRaises(ValueError):
                qws.summarize_run(root, meta)
            # Editing/refreshing counters make the far-edit run valid.
            active = dict(zero, edit_commits=12, started=2, completed=1, uploads=1, coalesced=6)
            meta = make_run(root, [8.0, 8.2, 8.4], transitions=0, far_refresh=active)
            run = qws.summarize_run(root, meta)
            self.assertEqual(run["profile_scenario"], "far-edit")
            self.assertEqual(run["workload"]["far_refresh"]["edit_commits"], 12)
            self.assertEqual(run["workload"]["far_refresh"]["coalesced"], 6)
            self.assertFalse(run["sync"])
            self.assertFalse(run["bodycam"])

    def test_far_refresh_aggregate_compare_and_readme(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            runs = []
            for index, (arm, sync, stage, max_ms, counts) in enumerate(
                [
                    ("far-sync", True, 31.0, 32.0, dict(edit_commits=24, started=24, completed=24, uploads=24)),
                    ("far-async", False, 0.2, 10.5, dict(edit_commits=24, started=3, completed=1, uploads=1, stale_discarded=2, coalesced=18, prepacked=1)),
                    ("far-sync", True, 29.0, 30.0, dict(edit_commits=24, started=24, completed=24, uploads=24)),
                    ("far-async", False, 0.1, 9.5, dict(edit_commits=24, started=2, completed=1, uploads=1, stale_discarded=1, coalesced=19, prepacked=1)),
                ]
            ):
                run_dir = root / f"run{index}"
                run_dir.mkdir()
                counters = {
                    "sync": sync,
                    "edit_commits": 0,
                    "started": 0,
                    "completed": 0,
                    "uploads": 0,
                    "stale_discarded": 0,
                    "cancelled": 0,
                    "coalesced": 0,
                    **counts,
                }
                meta = make_run(
                    run_dir,
                    [8.0, 8.3, max_ms],
                    transitions=0,
                    far_refresh=counters,
                    arm=arm,
                    stage_far_refresh=stage,
                )
                run = qws.summarize_run(run_dir, meta)
                run["label"] = f"pair{index // 2 + 1:02d}-{arm}"
                runs.append(run)
            summary = qws.aggregate_arm(runs)
            self.assertEqual(summary["far-sync"]["far_refresh"]["sync"], True)
            self.assertEqual(summary["far-async"]["far_refresh"]["sync"], False)
            self.assertEqual(summary["far-async"]["far_refresh"]["totals"]["coalesced"], 37)
            self.assertEqual(summary["far-async"]["far_refresh"]["totals"]["stale_discarded"], 3)
            self.assertEqual(summary["far-sync"]["far_refresh"]["totals"]["uploads"], 48)
            self.assertEqual(summary["far-async"]["far_refresh"]["totals"]["prepacked"], 2)
            self.assertEqual(summary["far-async"]["far_refresh"]["per_run"][0]["prepacked"], 1)
            self.assertEqual(summary["far-sync"]["far_refresh"]["stage_max_ms"], 31.0)
            self.assertEqual(summary["far-async"]["far_refresh"]["stage_max_ms"], 0.2)
            compare = qws.compare_pair(summary, "far-sync", "far-async")
            metrics = compare["metrics"]
            self.assertEqual(metrics["max_ms"]["a"], 31.0)
            self.assertEqual(metrics["max_ms"]["b"], 10.0)
            self.assertLess(metrics["far_refresh_stage_max_ms"]["b"], metrics["far_refresh_stage_max_ms"]["a"])
            self.assertEqual(metrics["far_refresh_coalesced_total"]["b"] - metrics["far_refresh_coalesced_total"]["a"], 37)
            self.assertEqual(metrics["far_refresh_prepacked_total"]["b"], 2)
            self.assertEqual(metrics["far_refresh_prepacked_total"]["a"], 0)
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "target/release/voxy_app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "far-edit",
                    "pairs": 2,
                    "runs": 4,
                    "arm_order": ["far-sync", "far-async"],
                    "orders": [["far-sync", "far-async"], ["far-async", "far-sync"]],
                    "arms": summary,
                    "run_details": runs,
                },
                [compare],
            )
            self.assertIn("## Far edit-refresh workload", readme)
            self.assertIn("| far-sync | yes | 48 | 48 | 48 | 48 | 0 | 0 | 0 | 0 | 31.000 |", readme)
            self.assertIn("| far-async | no | 48 | 5 | 2 | 2 | 3 | 0 | 37 | 2 | 0.200 |", readme)
            self.assertIn("`far_refresh.prepacked` counts far builds", readme)
            self.assertIn("far_refresh_stage_max_ms", readme)
            self.assertIn("far_refresh_prepacked_total", readme)

    def test_bodycam_arm_flag_and_parser_scenario(self):
        parser = qws.build_parser()
        args = parser.parse_args(["--profile-scenario", "far-edit", "--arms", "far-sync,far-async"])
        self.assertEqual(args.profile_scenario, "far-edit")
        args = parser.parse_args(["--arms", "far-lod,bodycam"])
        self.assertEqual(args.arms, "far-lod,bodycam")
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            run_dir = root / "bodycam"
            run_dir.mkdir()
            meta = make_run(
                run_dir,
                [8.0, 8.2, 8.4],
                far=True,
                arm="bodycam",
                extra_args=["--stream-terrain", "--far-lod", "--bodycam"],
            )
            run = qws.summarize_run(run_dir, meta)
            self.assertTrue(run["bodycam"])
            summary = qws.aggregate_arm([run])
            self.assertTrue(summary["bodycam"]["bodycam"])
            readme = qws.format_readme(
                {
                    "generated_at": "now",
                    "host": "test",
                    "app": "app",
                    "app_sha256": "0" * 64,
                    "output": str(root),
                    "profile_scenario": "terrain",
                    "pairs": 1,
                    "runs": 1,
                    "arm_order": ["far-lod"],
                    "orders": [["far-lod"]],
                    "arms": summary,
                    "run_details": [run],
                }
            )
            self.assertIn(
                "Bodycam arm requires `--profile-scenario far-edit` and adds `--bodycam`",
                readme,
            )


if __name__ == "__main__":
    unittest.main()
