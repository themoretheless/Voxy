"""Unit tests for the hair gallery orchestrator (tools/render_hair_gallery.py)."""
from __future__ import annotations

import importlib.util
import json
import os
import shutil
import struct
import tempfile
import unittest
import zlib
from unittest import mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tools/render_hair_gallery.py"


def load_module():
    spec = importlib.util.spec_from_file_location("render_hair_gallery", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def thumb(seed: int) -> bytes:
    return bytes((seed * 17 + index * 3) % 256 for index in range(32 * 18 * 3))


def make_view(
    metrics_module,
    coverage=0.1,
    mean=0.1,
    clipped=0.0,
    bbox=None,
    pixels=5000,
    path="views/a-front.png",
    margin=2,
):
    bbox = bbox or [2, 2, 10, 6]
    width_px = bbox[2] - bbox[0] + 1
    height_px = bbox[3] - bbox[1] + 1
    return {
        "file": str(Path(path)) if path is not None else None,
        "blake3": "0" * 64,
        "coverage": coverage,
        "hair_pixels": pixels,
        "luminance": {
            "mean": mean,
            "p10": 0.01,
            "p50": 0.08,
            "p90": 0.25,
            "p99": 0.5,
            "max": 0.8,
        },
        "highlights": {
            "fraction_over_0_5": 0.01,
            "fraction_over_0_8": 0.0,
            "clipped_fraction": clipped,
        },
        "silhouette": {
            "bbox_px": bbox,
            "bbox_normalized": [0.1, 0.2, 0.6, 0.8],
            "width_px": width_px,
            "height_px": height_px,
            "centroid_normalized": [0.4, 0.5],
            "density": 0.5,
            "frame_margin_px": margin,
            "touches_frame": margin <= 1,
        },
    }


def make_metrics(
    module,
    presets,
    width=16,
    height=9,
    mode="rest",
    framing="fixed",
    dynamics_mode="none",
    **extra,
):
    payload = {
        "schema": 4,
        "tool": "hair_gallery",
        "mode": mode,
        "dynamics_mode": dynamics_mode,
        "framing": framing,
        "width": width,
        "height": height,
        "layout": "split",
        "background_srgb": [93, 97, 105],
        "mask_threshold": 8,
        "adapter": "Apple M27 Max",
        "backend": "Metal",
        "views": ["front", "side", "back", "close-up"],
        "presets": presets,
    }
    payload.update(extra)
    return payload


def make_preset(module, preset_id, style="sleek-long", title=None, views=None, dynamics=None, cameras=None):
    views = views or {
        view: make_view(module, path=f"views/{preset_id}-{view}.png")
        for view in ("front", "side", "back", "close-up")
    }
    preset = {
        "id": preset_id,
        "title": title or preset_id,
        "description": f"{preset_id} description",
        "style": style,
        "length_m": 0.5,
        "eumelanin": 0.8,
        "pheomelanin": 0.2,
        "gray": 0.0,
        "preset_file_blake3": "1" * 64,
        "parameters_blake3": "2" * 64,
        "cameras": cameras or {},
        "views": views,
    }
    if dynamics is not None:
        preset["dynamics"] = dynamics
    return preset


SCHEMA = [
    {
        "key": "style",
        "group": "Причёска",
        "label": "Тип",
        "kind": "enum",
        "options": ["sleek-long", "bob", "pixie"],
        "default": "sleek-long",
    },
    {
        "key": "length_m",
        "group": "Причёска",
        "label": "Длина",
        "default": 0.3,
        "min": 0.06,
        "max": 0.85,
        "step": 0.005,
        "unit": "m",
    },
]


class ThumbnailTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()

    def test_decode_thumbnail_rejects_wrong_size_and_hex(self):
        valid = "00" * (32 * 18 * 3)
        self.assertEqual(len(self.module.decode_thumbnail(valid)), 32 * 18 * 3)
        for bad in ("00", "zz" * (32 * 18 * 3), "00" * 10):
            with self.subTest(bad=bad[:8]), self.assertRaises(ValueError):
                self.module.decode_thumbnail(bad)

    def test_thumbnail_distance_averages_all_views_and_channels(self):
        left = {view: bytes([10, 20, 30]) for view in ("front", "side")}
        right = {view: bytes([14, 16, 34]) for view in ("front", "side")}
        distance = self.module.thumbnail_distance(left, right, ["front", "side"])
        expected = (4 + 4 + 4 + 4 + 4 + 4) / 6
        self.assertAlmostEqual(distance["mean_abs_diff"], round(expected, 4))
        self.assertEqual(distance["max_abs_diff"], 4.0)

    def test_compute_distinctness_groups_styles_and_variants(self):
        presets = [
            make_preset(self.module, "a", style="sleek-long"),
            make_preset(self.module, "b", style="sleek-long"),
            make_preset(self.module, "c", style="bob"),
        ]
        metrics = make_metrics(self.module, presets)
        views = ["front"]
        thumbnails = {
            "a": {"front": bytes([10] * 100)},
            "b": {"front": bytes([12] * 100)},
            "c": {"front": bytes([200] * 100)},
        }
        result = self.module.compute_distinctness(metrics, thumbnails, views)
        self.assertEqual(result["unique_style_count"], 2)
        self.assertEqual(result["unique_styles"], ["bob", "sleek-long"])
        self.assertEqual(result["pair_count"], 3)
        self.assertEqual(result["variant_pair_count"], 1)
        self.assertEqual(result["style_pair_count"], 2)
        self.assertEqual(
            (result["min_all_pair"]["a"], result["min_all_pair"]["b"], result["min_all_pair"]["mean_abs_diff"]),
            ("a", "b", 2.0),
        )
        self.assertTrue(result["min_variant_pair"]["same_style"])
        self.assertFalse(result["min_style_pair"]["same_style"])
        self.assertEqual(
            [pair["mean_abs_diff"] for pair in result["closest_pairs"]], [2.0, 188.0, 190.0]
        )


class FlagsTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()

    def test_clean_preset_has_no_flags(self):
        metrics = make_metrics(self.module, [make_preset(self.module, "a")])
        self.assertEqual(self.module.preset_flags(metrics, metrics["presets"][0]), [])

    def test_empty_clipped_wide_and_frame_flags(self):
        views = {
            "front": make_view(self.module, pixels=0, coverage=0.0, path="views/a-front.png"),
            "side": make_view(self.module, clipped=0.2, mean=0.001, bbox=[0, 1, 15, 8], path="views/a-side.png"),
            "back": make_view(self.module, bbox=[2, 2, 13, 6], path="views/a-back.png"),
            "close-up": make_view(self.module, bbox=[2, 2, 10, 8], path="views/a-close-up.png"),
        }
        metrics = make_metrics(self.module, [make_preset(self.module, "a", views=views)])
        flags = self.module.preset_flags(metrics, metrics["presets"][0])
        self.assertIn("empty_hair:front", flags)
        self.assertIn("highlight_clipping:side", flags)
        self.assertIn("too_dark:side", flags)
        self.assertIn("silhouette_clipped:side", flags)
        self.assertIn("wide_silhouette:side", flags)
        self.assertIn("length_at_frame_bottom:side", flags)
        # Close-up is a detail crop: bottom-edge crop is not flagged.
        self.assertNotIn("length_at_frame_bottom:close-up", flags)
        self.assertNotIn("silhouette_clipped:close-up", flags)


class AuditTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)

    def write(self, preset_id, payload):
        (self.root / f"{preset_id}.json").write_text(json.dumps(payload), encoding="utf-8")

    def test_valid_presets_pass(self):
        self.write("a", {"style": "sleek-long", "length_m": 0.5})
        self.write("b", {"style": "bob", "length_m": 0.2})
        audit = self.module.audit_parameters(self.root, SCHEMA, ["a", "b"])
        self.assertEqual(audit["checked"], 2)
        self.assertEqual(audit["missing_keys"], [])
        self.assertEqual(audit["out_of_range"], [])
        self.assertEqual(audit["duplicate_parameter_sets"], [])
        self.assertEqual(audit["unique_style_count"], 2)

    def test_missing_invalid_duplicate_and_extra(self):
        self.write("a", {"style": "sleek-long"})
        self.write("b", {"style": "mohawk", "length_m": 0.5})
        self.write("c", {"style": "bob", "length_m": 9.0})
        self.write("d", {"style": "bob", "length_m": 0.2, "extra": 1})
        self.write("e", {"style": "bob", "length_m": 0.2})
        self.write("f", {"style": "bob", "length_m": 0.2})
        audit = self.module.audit_parameters(self.root, SCHEMA, ["a", "b", "c", "d", "e", "f"])
        self.assertEqual([item["id"] for item in audit["missing_keys"]], ["a"])
        errors = {(item["id"], item["key"]) for item in audit["out_of_range"] if "key" in item}
        self.assertIn(("b", "style"), errors)
        self.assertIn(("c", "length_m"), errors)
        self.assertIn(("d", "extra"), {(item["id"], item.get("key")) for item in audit["out_of_range"]})
        self.assertEqual(audit["duplicate_parameter_sets"], [["e", "f"]])


class EvidenceValidationTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)
        self.thresholds = {
            "min_all_pair_diff": 1.0,
            "min_style_pair_diff": 1.0,
            "min_variant_pair_diff": 0.5,
            "max_clipped_fraction": 0.05,
            "min_mean_luminance": 0.006,
            "min_hair_coverage": 0.004,
        }

    def build(self, ids, styles, thumb_values):
        presets = [
            make_preset(self.module, preset_id, style=style)
            for preset_id, style in zip(ids, styles)
        ]
        for preset_id, style in zip(ids, styles):
            (self.root / f"{preset_id}.json").write_text(
                json.dumps({"style": style, "length_m": 0.5}), encoding="utf-8"
            )
        metrics = make_metrics(self.module, presets)
        for preset in presets:
            for view in preset["views"].values():
                path = self.root / view["file"]
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"png")
        thumbnails = {preset_id: {"front": bytes([value] * 100)} for preset_id, value in zip(ids, thumb_values)}
        summary = self.module.build_summary(
            metrics,
            {
                preset_id: {f"{view}": thumbnails[preset_id]["front"] for view in ("front", "side", "back", "close-up")}
                for preset_id in ids
            },
            self.root,
            SCHEMA,
            ids,
            ["front"],
        )
        return metrics, summary

    def test_passing_evidence(self):
        metrics, summary = self.build(["a", "b"], ["sleek-long", "bob"], [10, 200])
        failures = self.module.validate_evidence(metrics, summary, self.root, ["a", "b"], self.thresholds)
        self.assertEqual(failures, [])
        self.assertTrue(summary["validation"]["passed"] if "validation" in summary else True)

    def test_similar_presets_and_missing_view_file_fail(self):
        metrics, summary = self.build(["a", "b"], ["sleek-long", "bob"], [10, 10])
        failures = self.module.validate_evidence(metrics, summary, self.root, ["a", "b"], self.thresholds)
        self.assertTrue(any("presets too similar" in failure for failure in failures))
        self.assertTrue(any("distinct styles too similar" in failure for failure in failures))
        (self.root / "views/a-front.png").unlink()
        failures = self.module.validate_evidence(metrics, summary, self.root, ["a", "b"], self.thresholds)
        self.assertTrue(any("missing view file" in failure for failure in failures))

    def test_variant_threshold(self):
        metrics, summary = self.build(["a", "b"], ["sleek-long", "sleek-long"], [10, 10])
        failures = self.module.validate_evidence(metrics, summary, self.root, ["a", "b"], self.thresholds)
        self.assertTrue(any("pigment variants too similar" in failure for failure in failures))

    def test_expected_order_mismatch_and_bad_hash(self):
        metrics, summary = self.build(["a", "b"], ["sleek-long", "bob"], [10, 200])
        metrics["presets"][0]["views"]["front"]["blake3"] = "short"
        failures = self.module.validate_evidence(metrics, summary, self.root, ["b", "a"], self.thresholds)
        self.assertTrue(any("preset order mismatch" in failure for failure in failures))
        self.assertTrue(any("invalid blake3" in failure for failure in failures))


class OrchestratorHelperTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)

    def test_discover_presets_sorted_filters_and_errors(self):
        for name in ("b", "a", "c"):
            (self.root / f"{name}.json").write_text("{}", encoding="utf-8")
        (self.root / "README.md").write_text("x", encoding="utf-8")
        self.assertEqual(self.module.discover_presets(self.root), ["a", "b", "c"])
        self.assertEqual(self.module.discover_presets(self.root, ["c", "a"]), ["a", "c"])
        # Match the Rust binary's full-filename sort: '-' sorts before '.'.
        for name in ("curly", "curly-fringe", "curly-waves"):
            (self.root / f"{name}.json").write_text("{}", encoding="utf-8")
        self.assertEqual(
            self.module.discover_presets(self.root),
            ["a", "b", "c", "curly-fringe", "curly-waves", "curly"],
        )
        with self.assertRaises(ValueError):
            self.module.discover_presets(self.root, ["missing"])
        empty = self.root / "empty"
        empty.mkdir()
        with self.assertRaises(ValueError):
            self.module.discover_presets(empty)

    def test_parse_gallery_stdout_handles_spaces_in_adapter_name(self):
        lines = [
            "HAIR GALLERY: adapter=Apple M27 Max backend=Metal target=1920x1080 samples=4 layout=sheet mode=both dynamics_mode=both motion_profiles=relaxed,walk,jog motion_image_profiles=relaxed,walk framing=auto presets=46 views=front,side,back,close-up",
            "CONTACT_SHEET file=/tmp/x/contact-sheet.png size=1920x5000 blake3=" + "a" * 64,
            "DYNAMICS_CONTACT_SHEET file=/tmp/x/dynamics/contact-sheet.png size=1920x8000 blake3=" + "b" * 64,
            "MOTION_CONTACT_SHEET profile=relaxed file=/tmp/x/motion/relaxed/contact-sheet.png size=1920x9000 blake3=" + "c" * 64,
            "MOTION_CONTACT_SHEET profile=walk file=/tmp/x/motion/walk/contact-sheet.png size=1920x9000 blake3=" + "d" * 64,
            "DYNAMICS id=sleek-long ticks=24 start_s=1.250 simulated_s=0.200 settle_ms=3500.4 avg_step_ms=145.85 admitted=true",
            "MOTION profile=relaxed id=sleek-long ticks=120 start_s=1.800 simulated_s=1.000 settle_ms=21000.0 avg_step_ms=175.00 admitted=true phases=4",
            "MOTION profile=walk id=sleek-long ticks=120 start_s=0.000 simulated_s=1.000 settle_ms=31000.0 avg_step_ms=258.33 admitted=true phases=4",
        ]
        info = self.module.parse_gallery_stdout(lines)
        self.assertEqual(info["adapter"], "Apple M27 Max")
        self.assertEqual(info["backend"], "Metal")
        self.assertEqual(info["samples"], "4")
        self.assertEqual(info["mode"], "both")
        self.assertEqual(info["dynamics_mode"], "both")
        self.assertEqual(info["framing"], "auto")
        self.assertEqual(info["contact_sheet_size"], "1920x5000")
        self.assertEqual(info["contact_sheet_blake3"], "a" * 64)
        self.assertEqual(info["dynamics_contact_sheet_blake3"], "b" * 64)
        self.assertEqual(info["motion_contact_sheets"]["relaxed"]["blake3"], "c" * 64)
        self.assertEqual(info["motion_contact_sheets"]["walk"]["blake3"], "d" * 64)
        self.assertEqual(info["motion_profiles"], ["relaxed", "walk", "jog"])
        self.assertEqual(info["motion_image_profiles"], ["relaxed", "walk"])
        timing = info["dynamics_timings"]["sleek-long"]
        self.assertEqual(timing["ticks"], 24)
        self.assertEqual(timing["start_s"], 1.25)
        self.assertEqual(timing["settle_ms"], 3500.4)
        self.assertTrue(timing["admitted"])
        motion = info["motion_timings"]["relaxed"]["sleek-long"]
        self.assertEqual(motion["ticks"], 120)
        self.assertEqual(motion["phases"], 4)
        self.assertEqual(motion["start_s"], 1.8)
        self.assertEqual(motion["simulated_s"], 1.0)
        self.assertTrue(motion["admitted"])
        walk = info["motion_timings"]["walk"]["sleek-long"]
        self.assertEqual(walk["start_s"], 0.0)
        self.assertTrue(walk["admitted"])

    def test_dig_helper(self):
        payload = {"views": {"front": {"luminance": {"mean": 0.25}}}}
        self.assertEqual(self.module._dig(payload, "views.front.luminance.mean", 0.0), 0.25)
        self.assertEqual(self.module._dig(payload, "views.missing", "x"), "x")

    def test_summary_is_deterministic(self):
        presets = [
            make_preset(self.module, "a", style="sleek-long"),
            make_preset(self.module, "b", style="bob"),
        ]
        metrics = make_metrics(self.module, presets)
        for preset in presets:
            (self.root / f"{preset['id']}.json").write_text(
                json.dumps({"style": preset["style"], "length_m": 0.5}), encoding="utf-8"
            )
        thumbnails = {
            "a": {view: bytes([10] * 100) for view in ("front", "side", "back", "close-up")},
            "b": {view: bytes([200] * 100) for view in ("front", "side", "back", "close-up")},
        }
        views = ["front", "side", "back", "close-up"]
        first = self.module.build_summary(metrics, thumbnails, self.root, SCHEMA, ["a", "b"], views)
        second = self.module.build_summary(metrics, thumbnails, self.root, SCHEMA, ["a", "b"], views)
        self.assertEqual(
            json.dumps(first, sort_keys=True, ensure_ascii=False),
            json.dumps(second, sort_keys=True, ensure_ascii=False),
        )
        self.assertEqual(first["flags"], {"a": [], "b": []})

    def test_write_readme_contains_tables_provenance_and_status(self):
        presets = [make_preset(self.module, "sleek-long", style="sleek-long", title="Гладкие длинные")]
        metrics = make_metrics(self.module, presets)
        summary = {
            "presets": [
                {
                    **presets[0],
                    "flags": [],
                    "views": presets[0]["views"],
                }
            ],
            "flags": {"sleek-long": []},
            "distinctness": {
                "unique_style_count": 1,
                "pair_count": 0,
                "style_pair_count": 0,
                "variant_pair_count": 0,
                "min_all_pair": None,
                "min_style_pair": None,
                "min_variant_pair": None,
                "closest_pairs": [],
            },
            "parameter_audit": {
                "checked": 1,
                "missing_keys": [],
                "out_of_range": [],
                "duplicate_parameter_sets": [],
            },
        }
        provenance = {
            "generated_at": "2026-12-16T20:00:00+04:00",
            "host": "macOS-test",
            "base_commit": "abc123",
            "working_tree": {"dirty": True, "status_lines": 3, "status_sha256": "d" * 64},
            "binary": "target/release/examples/hair_gallery",
            "binary_sha256": "e" * 64,
            "build_command": "cargo build --locked -p voxy_app --example hair_gallery --release",
            "render_command": "hair_gallery --presets-dir assets/characters/hair-presets",
            "preset_sha256": {"sleek-long": "f" * 64},
            "schema_sha256": "1" * 64,
            "labels_sha256": "2" * 64,
            "tool_sha256": "3" * 64,
            "adapter": "Apple M27 Max",
            "backend": "Metal",
            "target": "1920x1080",
            "samples": 4,
            "views": ["front", "side", "back", "close-up"],
            "determinism": {
                "verified": True,
                "scope": "full",
                "files_compared": 9,
                "byte_identical": 9,
                "within_gpu_pixel_tolerance": 0,
                "json_tolerated": 0,
                "metrics_identical": True,
                "thumbnails_identical": True,
                "mismatches": [],
            },
        }
        thresholds = {
            "min_all_pair_diff": 0.8,
            "min_style_pair_diff": 0.8,
            "min_variant_pair_diff": 0.35,
            "max_clipped_fraction": 0.05,
            "min_mean_luminance": 0.006,
            "min_hair_coverage": 0.004,
        }
        self.module.write_readme(self.root, metrics, summary, provenance, thresholds, [])
        text = (self.root / "README.md").read_text(encoding="utf-8")
        for needle in (
            "# Procedural hair look-dev gallery (stylised, not photorealistic)",
            "Photorealism status and limits",
            "NOT photorealistic",
            "abc123",
            "9 files byte-identical",
            "**PASS**",
            "| `sleek-long` | Гладкие длинные |",
            "Unique `style` archetypes: 1",
            "Reproduce:",
        ):
            self.assertIn(needle, text)
        self.module.write_readme(
            self.root, metrics, summary, provenance, thresholds, ["boom failure"]
        )
        text = (self.root / "README.md").read_text(encoding="utf-8")
        self.assertIn("**FAIL**", text)
        self.assertIn("- boom failure", text)

    def test_run_rust_gallery_forwards_rest_sheet_width(self):
        calls = []

        class Result:
            returncode = 0
            stdout = ""
            stderr = ""

        def fake_run(command, **kwargs):
            calls.append(command)
            return Result()

        with mock.patch.object(self.module.subprocess, "run", side_effect=fake_run):
            self.module.run_rust_gallery(
                Path("/bin/true"),
                self.root,
                None,
                self.root / "out",
                width=160,
                height=90,
                samples=1,
                views="front,side,back,close-up",
                only=None,
                rest_sheet_width=960,
            )
            self.module.run_rust_gallery(
                Path("/bin/true"),
                self.root,
                None,
                self.root / "out",
                width=160,
                height=90,
                samples=1,
                views="front,side,back,close-up",
                only=None,
            )
        self.assertEqual(
            calls[0][calls[0].index("--rest-sheet-width") + 1], "960"
        )
        self.assertEqual(
            calls[1][calls[1].index("--rest-sheet-width") + 1], "1280"
        )
        # `run_rust_gallery` defaults to 1280-wide sheets; the committed round-34
        # evidence uses the sharded harness default compact 960-wide sheets
        # (asserted against provenance in the committed-evidence test below).

    def test_committed_evidence_is_consistent_when_present(self):
        evidence = ROOT / "docs/engine-status-2026-12-12/hair/gallery"
        if not (evidence / "metrics.json").exists():
            self.skipTest("gallery evidence not generated yet")
        metrics = json.loads((evidence / "metrics.json").read_text(encoding="utf-8"))
        summary = json.loads((evidence / "summary.json").read_text(encoding="utf-8"))
        thumbnails_raw = json.loads((evidence / "thumbnails.json").read_text(encoding="utf-8"))
        views = metrics["views"]
        ids = [preset["id"] for preset in metrics["presets"]]
        self.assertGreaterEqual(len(ids), 44, "round-32 gallery must cover >=44 presets")
        thumbnails = self.module.load_thumbnails(evidence / "thumbnails.json", ids, views)
        self.assertEqual(set(thumbnails_raw), set(ids))
        recomputed = self.module.build_summary(
            metrics,
            thumbnails,
            ROOT / "assets/characters/hair-presets",
            json.loads((ROOT / "assets/characters/hair-controls.json").read_text(encoding="utf-8")),
            ids,
            views,
        )
        self.assertEqual(
            json.dumps(recomputed["distinctness"], sort_keys=True),
            json.dumps(summary["distinctness"], sort_keys=True),
        )
        self.assertEqual(
            json.dumps(recomputed["flags"], sort_keys=True),
            json.dumps(summary["flags"], sort_keys=True),
        )
        self.assertEqual(
            json.dumps(recomputed["motion_flags"], sort_keys=True),
            json.dumps(summary["motion_flags"], sort_keys=True),
        )
        thresholds = summary.get(
            "thresholds",
            {
                "min_all_pair_diff": self.module.MIN_ALL_PAIR_DIFF,
                "min_style_pair_diff": self.module.MIN_STYLE_PAIR_DIFF,
                "min_variant_pair_diff": self.module.MIN_VARIANT_PAIR_DIFF,
                "max_clipped_fraction": self.module.MAX_CLIPPED_FRACTION,
                "min_mean_luminance": self.module.MIN_MEAN_LUMINANCE,
                "min_hair_coverage": self.module.MIN_HAIR_COVERAGE,
                "min_framing_margin_px": self.module.MIN_FRAMING_MARGIN_PX,
                "min_framing_height_fraction": self.module.MIN_FRAMING_HEIGHT_FRACTION,
                "min_head_box_fill": self.module.MIN_HEAD_BOX_FILL,
                "max_framing_height_fraction": self.module.MAX_FRAMING_HEIGHT_FRACTION,
                "dynamics_ticks": 24,
                "dynamics_dt": 1.0 / 120.0,
                "dynamics_mode": "motion",
                "motion_start": 1.8,
                "motion_duration": 1.0,
                "motion_phases": "0.2,0.5,0.8,1.0",
                "motion_profiles": ["relaxed"],
                "motion_image_profiles": ["relaxed"],
                "determinism_scope": "subset",
                "determinism_presets": None,
            },
        )
        failures = self.module.validate_evidence(metrics, recomputed, evidence, ids, thresholds)
        self.assertEqual(failures, [])
        self.assertTrue(summary["validation"]["passed"])
        readme = (evidence / "README.md").read_text(encoding="utf-8")
        self.assertIn("**PASS**", readme)
        for preset_id in ids:
            self.assertIn(f"`{preset_id}`", readme)
        provenance = json.loads((evidence / "provenance.json").read_text(encoding="utf-8"))
        self.assertEqual(provenance["binary_sha256"], self.module.sha256_file(ROOT / provenance["binary"]))
        self.assertTrue(provenance["determinism"]["verified"])
        self.assertIn("working_tree", provenance)
        self.assertEqual(len(provenance["working_tree"]["status_sha256"]), 64)
        self.assertEqual(provenance["tool_sha256"], self.module.sha256_file(Path(self.module.__file__).resolve()))
        source_hashes = provenance.get("source_sha256", {})
        for expected in (
            "crates/voxy_demos/src/hair_generator.rs",
            "crates/voxy_demos/src/hair_generator_tied.rs",
            "crates/voxy_demos/src/hair_parameters.rs",
            "crates/voxy_demos/src/hair_colour.rs",
            "crates/voxy_demos/src/female_hair.rs",
            "crates/voxy_demos/src/lib.rs",
            "crates/voxy_demos/src/female_demo/hair_controls.rs",
            "crates/voxy_demos/src/female_demo/presentation.rs",
            "crates/voxy_demos/src/female_demo.rs",
            "crates/voxy_demos/src/female_rig.rs",
            "crates/voxy_demos/src/hair_bsdf.wgsl",
            "crates/voxy_demos/src/hair_bsdf.rs",
            "crates/voxy_render/src/fiber_surface.rs",
            "crates/voxy_render/src/fiber_surface.wgsl",
            "crates/voxy_demos/src/female_hair_material.wgsl",
            "crates/voxy_app/examples/hair_gallery.rs",
            "crates/voxy_app/examples/hair_gallery/metrics.rs",
            "crates/voxy_app/examples/hair_gallery/framing.rs",
            "crates/voxy_app/examples/hair_gallery/dynamics.rs",
            "crates/voxy_app/examples/hair_gallery/motion.rs",
            "crates/voxy_app/examples/hair_gallery/options.rs",
            "crates/voxy_app/examples/hair_gallery/outputs.rs",
            "crates/voxy_app/examples/hair_gallery/util.rs",
            "crates/voxy_app/examples/hair_gallery/tests.rs",
            "tools/render_hair_gallery.py",
            "tools/hair_gallery_compare.py",
            "tools/render_hair_gallery_sharded.py",
        ):
            self.assertIn(expected, source_hashes)
            self.assertEqual(
                self.module.sha256_file(ROOT / expected), source_hashes[expected], expected
            )
        self.assertEqual(set(provenance["preset_sha256"]), set(ids))
        for preset_id, digest in provenance["preset_sha256"].items():
            self.assertEqual(
                self.module.sha256_file(ROOT / "assets/characters/hair-presets" / f"{preset_id}.json"),
                digest,
                preset_id,
            )
        for needle in (
            "Mask visibility caveat",
            "Auto-framing",
            "union",
            "head/shoulder box",
            "weak fallback proxy",
            "Closest pairs:",
            "margins",
            "share identical cameras",
            "Motion and stability over time",
            "Frames and motion deltas",
            "Per-phase flags",
            "determinism sample",
            "prelit",
            "MiB (",
            "slow-tests",
            "Back views",
            "braided-crown",
            "Source hashes",
            "Parallel generation:",
            "render_hair_gallery_sharded.py",
            "Determinism:",
        ):
            self.assertIn(needle, readme)
        self.assertNotIn("head-to-waist", readme)
        self.assertEqual(metrics["mode"], "both")
        self.assertEqual(metrics["dynamics_mode"], "motion")
        self.assertEqual(metrics["framing"], "auto")
        self.assertEqual(provenance["mode"], "both")
        self.assertEqual(provenance["framing"], "auto")
        self.assertEqual(provenance["dynamics_mode"], "motion")
        rest_width = provenance.get("rest_sheet_width")
        self.assertEqual(
            rest_width,
            960,
            "round-34 evidence uses the sharded harness default compact 960x540 sheets",
        )
        self.assertEqual(metrics.get("layout", "sheet"), "sheet")
        for preset_id in ids:
            header = (evidence / "sheets" / f"{preset_id}.png").read_bytes()[:24]
            sheet_w, sheet_h = struct.unpack(">II", header[16:24])
            self.assertEqual(sheet_w, rest_width, preset_id)
            self.assertEqual(
                sheet_h,
                rest_width * metrics["height"] // metrics["width"],
                preset_id,
            )
        self.assertEqual(metrics.get("schema"), 4)
        profiles = {config["profile"]: config for config in metrics.get("motion_profiles", [])}
        self.assertIn("relaxed", profiles)
        image_profiles = metrics.get("motion_image_profiles", [])
        self.assertIn("relaxed", image_profiles)
        expected_phases = {
            profile: config["phases"] for profile, config in profiles.items()
        }
        self.assertGreaterEqual(len(expected_phases["relaxed"]), 2)
        for profile in expected_phases:
            self.assertIn(profile, self.module.ALLOWED_MOTION_PROFILES)
        motion_sheets = metrics.get("motion_contact_sheets", {})
        for profile in image_profiles:
            self.assertTrue((evidence / motion_sheets[profile]).is_file(), profile)
        strips_dirs = metrics.get("motion_strips_dirs", {})
        for profile, strips_dir in strips_dirs.items():
            self.assertTrue((evidence / strips_dir).is_dir(), profile)
        timings = provenance["motion_timings"]
        self.assertEqual(set(timings), set(profiles))
        for profile, config in profiles.items():
            self.assertEqual(set(timings.get(profile, {})), set(ids), profile)
            for entry in timings[profile].values():
                self.assertTrue(entry["admitted"], profile)
                self.assertEqual(entry["phases"], len(expected_phases[profile]))
                self.assertEqual(entry["ticks"], config["ticks"])
        parallel = provenance.get("parallel_generation", {})
        self.assertEqual(parallel.get("harness"), "tools/render_hair_gallery_sharded.py")
        self.assertEqual(
            parallel.get("harness_sha256"),
            self.module.sha256_file(ROOT / parallel["harness"]),
        )
        self.assertIn("--jobs", parallel.get("harness_command", ""))
        self.assertIn("--determinism-presets", parallel.get("harness_command", ""))
        det = provenance["determinism"]
        self.assertEqual(det.get("scope"), "subset")
        self.assertTrue(det.get("subset"))
        self.assertIn("contact-sheet.png", det.get("skipped_global_files", []))
        for item in det["details"]:
            self.assertIn("file", item)
        for preset in metrics["presets"]:
            for view in preset["views"].values():
                self.assertTrue((evidence / view["file"]).is_file())
            self.assertNotIn("dynamics", preset)
            motions = preset.get("motions")
            self.assertIsInstance(motions, dict)
            self.assertEqual(set(motions), set(profiles), preset["id"])
            rest_cameras = preset["cameras"]
            for profile, config in profiles.items():
                motion = motions[profile]
                self.assertTrue(motion["admitted"], f"{preset['id']}/{profile}")
                self.assertEqual(
                    rest_cameras,
                    motion["cameras"],
                    f"{preset['id']}/{profile}: rest and motion must share cameras",
                )
                self.assertEqual(len(motion["phases"]), len(expected_phases[profile]))
                self.assertGreaterEqual(
                    len(motion["continuity"]["inter_phase_node_displacement_m"]), 1
                )
                self.assertIn(motion["continuity"]["state"], self.module.ALLOWED_MOTION_STATES)
                self.assertFalse(motion["summary"]["exploded"])
                self.assertTrue(motion["summary"]["all_finite"])
                for phase in motion["phases"]:
                    self.assertTrue(phase["stability"]["admitted"])
                    self.assertTrue(phase["stability"]["finite"])
                    self.assertFalse(phase["stability"]["exploded"])
                    if profile in image_profiles:
                        for view in phase["views"].values():
                            self.assertIsNone(view.get("file"))
                            self.assertEqual(len(view["blake3"]), 64)
                    else:
                        self.assertEqual(phase.get("views"), {})
                if profile in image_profiles:
                    self.assertTrue((evidence / motion_sheets[profile]).is_file())
                    if profile in strips_dirs:
                        self.assertTrue(
                            (evidence / strips_dirs[profile] / f"{preset['id']}.png").is_file()
                        )
        for key, attr in (
            ("min_all_pair_diff", "MIN_ALL_PAIR_DIFF"),
            ("min_style_pair_diff", "MIN_STYLE_PAIR_DIFF"),
            ("min_variant_pair_diff", "MIN_VARIANT_PAIR_DIFF"),
        ):
            self.assertEqual(summary["thresholds"][key], getattr(self.module, attr), key)
        self.assertGreaterEqual(
            summary["distinctness"]["min_all_pair"]["mean_abs_diff"]
            - summary["thresholds"]["min_all_pair_diff"],
            0.01,
        )
        self.assertGreaterEqual(
            summary["distinctness"]["min_variant_pair"]["mean_abs_diff"]
            - summary["thresholds"]["min_variant_pair_diff"],
            0.02,
        )
        self.assertGreaterEqual(summary["threshold_margins"]["min_all_pair_diff"], 0.01)
        self.assertGreaterEqual(summary["threshold_margins"]["min_style_pair_diff"], 0.01)
        self.assertGreaterEqual(summary["threshold_margins"]["min_variant_pair_diff"], 0.02)

def png_bytes(width, height, channels, rows, filter_types=None):
    """Builds a minimal valid 8-bit PNG (filter 0 by default) for decoder tests."""
    color_type = 2 if channels == 3 else 6
    raw = bytearray()
    for index, row in enumerate(rows):
        filter_type = 0 if filter_types is None else filter_types[index]
        raw.append(filter_type)
        raw.extend(row)

    def chunk(kind, payload):
        return (
            struct.pack(">I", len(payload))
            + kind
            + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw)))
        + chunk(b"IEND", b"")
    )


def filtered_png(width, height, channels, pixels, filter_types):
    """Applies the forward PNG filters 0..4 to known pixels, then encodes the result."""
    stride = width * channels
    previous = bytes(stride)
    raw = bytearray()
    for y in range(height):
        row = pixels[y * stride : (y + 1) * stride]
        filter_type = filter_types[y]
        raw.append(filter_type)
        encoded = bytearray(row)
        for i in range(stride):
            a = row[i - channels] if i >= channels else 0
            b = previous[i]
            c = previous[i - channels] if i >= channels else 0
            if filter_type == 0:
                predictor = 0
            elif filter_type == 1:
                predictor = a
            elif filter_type == 2:
                predictor = b
            elif filter_type == 3:
                predictor = (a + b) >> 1
            else:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                predictor = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
            encoded[i] = (row[i] - predictor) & 0xFF
        raw.extend(encoded)
        previous = row

    def chunk(kind, payload):
        return (
            struct.pack(">I", len(payload))
            + kind
            + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", width, height, 8, 2 if channels == 3 else 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw)))
        + chunk(b"IEND", b"")
    )


class FramingDynamicsTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)
        self.thresholds = {
            "min_all_pair_diff": 0.35,
            "min_style_pair_diff": 0.35,
            "min_variant_pair_diff": 0.8,
            "max_clipped_fraction": 0.05,
            "min_mean_luminance": 0.006,
            "min_hair_coverage": 0.004,
            "min_framing_margin_px": self.module.MIN_FRAMING_MARGIN_PX,
            "min_framing_height_fraction": self.module.MIN_FRAMING_HEIGHT_FRACTION,
            "max_framing_height_fraction": self.module.MAX_FRAMING_HEIGHT_FRACTION,
            "dynamics_ticks": 24,
            "dynamics_dt": 1.0 / 120.0,
        }

    def auto_cameras(self, front_distance=1.0, framing="auto"):
        """Cameras that frame the 0.48 m head/shoulder box in the 160x90 test frame."""
        target = [0.0, 0.67, 0.03]
        return {
            "front": {
                "eye": [0.0, 0.67, target[2] + front_distance],
                "target": target,
                "vertical_fov_deg": 34.0,
                "distance_m": front_distance,
                "framing": framing,
            },
            "side": {
                "eye": [front_distance, 0.67, 0.03],
                "target": target,
                "vertical_fov_deg": 34.0,
                "distance_m": front_distance,
                "framing": framing,
            },
            "back": {
                "eye": [0.0, 0.67, target[2] - front_distance],
                "target": target,
                "vertical_fov_deg": 34.0,
                "distance_m": front_distance,
                "framing": framing,
            },
            "close-up": {
                "eye": [0.14, 0.75, 0.66],
                "target": [0.0, 0.71, 0.03],
                "vertical_fov_deg": 32.0,
                "distance_m": 0.79,
                "framing": framing,
            },
        }

    def auto_preset(
        self, preset_id, style, bbox_front=None, margin=24, dynamics=True, cameras=None, **dynamics_extra
    ):
        width, height = 160, 90
        views = {}
        for view in ("front", "side", "back", "close-up"):
            box = bbox_front if (view == "front" and bbox_front) else [25, 10, 135, 80]
            views[view] = make_view(
                self.module,
                bbox=box,
                margin=margin if view != "close-up" else 0,
                path=f"views/{preset_id}-{view}.png",
            )
        cameras = cameras or self.auto_cameras()
        static_views = {
            view: make_view(self.module, bbox=[25, 10, 135, 80], margin=margin, path=None)
            for view in ("front", "side", "back", "close-up")
        }
        for view in static_views:
            static_views[view]["file"] = None
        payload = make_preset(self.module, preset_id, style=style, views=views, cameras=cameras)
        if dynamics:
            stability = {
                "admitted": True,
                "error": None,
                "finite": True,
                "root_displacement_m": {"mean_m": 0.005, "max_m": 0.01},
                "tip_displacement_m": {"mean_m": 0.02, "max_m": 0.05},
                "node_displacement_m": {"mean_m": 0.01, "max_m": 0.05},
                "guide_length_ratio_min": 0.999,
                "guide_length_ratio_max": 1.001,
                "max_radius_from_head_m": 0.5,
                "min_y_m": 0.1,
                "max_abs_x_m": 0.2,
                "max_abs_z_m": 0.2,
                "exploded": False,
                "flags": [],
                "notes": "",
            }
            stability.update(dynamics_extra)
            payload["dynamics"] = {
                "admitted": stability["admitted"],
                "error": stability["error"],
                "mesh_blake3": "3" * 64,
                "cameras": json.loads(json.dumps(cameras)),
                "stability": stability,
                "views": static_views,
            }
        return payload, width, height

    def motion_block(self, cameras, phase_count=2, **overrides):
        phases = []
        for index in range(phase_count):
            offset = round(0.2 * (index + 1), 1)
            stability = {
                "admitted": True,
                "error": None,
                "finite": True,
                "root_displacement_m": {"mean_m": 0.005, "max_m": 0.01},
                "tip_displacement_m": {"mean_m": 0.02, "max_m": 0.05},
                "node_displacement_m": {"mean_m": 0.01, "max_m": 0.04},
                "guide_length_ratio_min": 0.999,
                "guide_length_ratio_max": 1.001,
                "max_radius_from_head_m": 0.5,
                "min_y_m": 0.1,
                "max_abs_x_m": 0.2,
                "max_abs_z_m": 0.2,
                "exploded": False,
                "flags": [],
                "notes": "",
            }
            stability.update(overrides.get("phase_stability", {}))
            views = {
                view: make_view(
                    self.module,
                    bbox=[25, 10, 135, 80],
                    margin=24,
                    path=None,
                )
                for view in ("front", "side", "back", "close-up")
            }
            for view in views:
                views[view]["file"] = None
            phases.append(
                {
                    "label": f"+{offset:.1f}s",
                    "offset_seconds": offset,
                    "time_seconds": round(1.8 + offset, 3),
                    "ticks": int(round(offset * 120)),
                    "stability": stability,
                    "views": views,
                }
            )
        intervals = [{"mean_m": 0.006, "max_m": 0.012} for _ in range(max(phase_count - 1, 0))]
        continuity = {
            "inter_phase_node_displacement_m": intervals,
            "first_interval_mean_m": 0.006,
            "last_interval_mean_m": 0.004,
            "decay_ratio": 0.6667,
            "state": "settling",
            "notes": "",
        }
        continuity.update(overrides.get("continuity", {}))
        summary = {
            "phase_count": phase_count,
            "all_finite": True,
            "exploded": False,
            "flags": [],
            "max_node_displacement_m": 0.04,
            "max_tip_displacement_m": 0.05,
            "max_root_displacement_m": 0.01,
            "max_radius_from_head_m": 0.5,
            "min_y_m": 0.1,
            "guide_length_ratio_min": 0.999,
            "guide_length_ratio_max": 1.001,
            "notes": "",
        }
        summary.update(overrides.get("summary", {}))
        block = {
            "admitted": True,
            "error": None,
            "start_time_seconds": 1.8,
            "duration_seconds": 0.4,
            "hair_mesh_blake3": "3" * 64,
            "cameras": json.loads(json.dumps(cameras)),
            "phases": phases,
            "continuity": continuity,
            "summary": summary,
        }
        block.update(overrides.get("motion", {}))
        return block

    def motion_preset(self, preset_id, style, cameras=None, **overrides):
        preset, width, height = self.auto_preset(preset_id, style, cameras=cameras)
        preset["motions"] = {"relaxed": self.motion_block(preset["cameras"], **overrides)}
        return preset, width, height

    def build(self, presets, width, height, mode="both", framing="auto", **extra):
        motion_presets = [preset for preset in presets if preset.get("motions")]
        image_profiles: list[str] = []
        if motion_presets:
            profiles: list[str] = []
            for preset in motion_presets:
                for profile in preset["motions"]:
                    if profile not in profiles:
                        profiles.append(profile)
            extra.setdefault("dynamics_mode", "motion")
            image_profiles = list(
                extra.setdefault("motion_image_profiles", profiles)
            )
            extra.setdefault(
                "motion_contact_sheets",
                {profile: f"motion/{profile}/contact-sheet.png" for profile in image_profiles},
            )
            extra.setdefault(
                "motion_strips_dirs",
                {profile: f"motion/{profile}/strips" for profile in image_profiles},
            )
            configs = []
            for profile in profiles:
                first = next(
                    preset["motions"][profile]
                    for preset in motion_presets
                    if profile in preset["motions"]
                )
                start = 1.8 if profile == "relaxed" else 0.0
                configs.append(
                    {
                        "profile": profile,
                        "mode": {
                            "relaxed": "relaxed_idle_clip",
                            "walk": "authored_gait_walk_in_place",
                            "jog": "authored_gait_jog_in_place",
                        }[profile],
                        "start_time_seconds": start,
                        "duration_seconds": first["duration_seconds"],
                        "dt_seconds": 1.0 / 120.0,
                        "ticks": 48,
                        "phases": [
                            {
                                "label": phase["label"],
                                "offset_seconds": phase["offset_seconds"],
                                "time_seconds": phase["time_seconds"],
                                "ticks": phase["ticks"],
                            }
                            for phase in first["phases"]
                        ],
                        "gravity_m_s2": 9.81,
                        "air": "test air",
                        "motion": "test motion",
                        "solver": "test solver",
                    }
                )
            extra.setdefault("motion_profiles", configs)
        elif mode == "both":
            extra.setdefault("dynamics_mode", "settle")
        if extra.get("dynamics_mode") in ("settle", "both"):
            extra.setdefault("dynamics_contact_sheet", "dynamics/contact-sheet.png")
            (self.root / "dynamics").mkdir(parents=True, exist_ok=True)
            (self.root / "dynamics" / "contact-sheet.png").write_bytes(b"png")
        metrics = make_metrics(
            self.module, presets, width=width, height=height, mode=mode, framing=framing, **extra
        )
        for preset in presets:
            for view in preset["views"].values():
                if view.get("file"):
                    path = self.root / view["file"]
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b"png")
        for profile in image_profiles:
            strips_path = self.root / "motion" / profile / "strips"
            strips_path.mkdir(parents=True, exist_ok=True)
            contact_path = self.root / "motion" / profile / "contact-sheet.png"
            contact_path.write_bytes(b"png")
            for preset in motion_presets:
                if profile in preset["motions"]:
                    (strips_path / f"{preset['id']}.png").write_bytes(b"png")
        for preset_id, _style in ((p["id"], p["style"]) for p in presets):
            (self.root / f"{preset_id}.json").write_text(
                json.dumps({"style": _style, "length_m": 0.5}), encoding="utf-8"
            )
        thumbnails = {
            preset["id"]: {
                view: bytes([(index * 37 + index % 7) % 256] * 100)
                for index, view in enumerate(("front", "side", "back", "close-up"))
            }
            for preset in presets
        }
        # Distinct thumbnails per preset for the distinctness checks.
        for index, preset_id in enumerate(thumbnails):
            thumbnails[preset_id] = {
                view: bytes([(10 + index * 60) % 256] * 100)
                for view in ("front", "side", "back", "close-up")
            }
        summary = self.module.build_summary(
            metrics,
            thumbnails,
            self.root,
            SCHEMA,
            [preset["id"] for preset in presets],
            ["front", "side", "back", "close-up"],
        )
        return metrics, summary

    def test_auto_framing_accepts_good_margins_and_fill(self):
        preset, width, height = self.auto_preset("a", "sleek-long")
        other, _, _ = self.auto_preset("b", "bob", bbox_front=[35, 18, 125, 72], margin=30)
        metrics, summary = self.build([preset, other], width, height)
        self.assertEqual(
            self.module.validate_evidence(
                metrics, summary, self.root, ["a", "b"], self.thresholds
            ),
            [],
        )

    def test_auto_framing_rejects_bottom_clip_and_tiny_short_style(self):
        clipped, width, height = self.auto_preset("a", "sleek-long", margin=4)
        tiny, _, _ = self.auto_preset("b", "pixie", bbox_front=[70, 40, 90, 48], margin=24)
        metrics, summary = self.build([tiny, clipped], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["b", "a"], self.thresholds
        )
        self.assertTrue(
            any("a/rest/front: auto-framing margin 4px" in failure for failure in failures),
            failures,
        )
        self.assertTrue(
            any("b/rest/front: auto-framing too small" in failure for failure in failures),
            failures,
        )
        self.assertFalse(any("b/rest/front: auto-framing margin" in failure for failure in failures))

    def test_close_up_is_exempt_from_framing_margin_checks(self):
        preset, width, height = self.auto_preset("a", "sleek-long", margin=24)
        other, _, _ = self.auto_preset("b", "bob", margin=24)
        preset["views"]["close-up"]["silhouette"]["frame_margin_px"] = 0
        preset["dynamics"]["views"]["close-up"]["silhouette"]["frame_margin_px"] = 0
        metrics, summary = self.build([preset, other], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertEqual(failures, [])

    def test_fixed_framing_skips_auto_margin_checks(self):
        preset, width, height = self.auto_preset("a", "sleek-long", margin=2)
        other, _, _ = self.auto_preset("b", "bob", margin=2)
        metrics, summary = self.build([preset, other], width, height, framing="fixed")
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertEqual(failures, [])

    def test_dynamics_validation_rejects_failures(self):
        good, width, height = self.auto_preset("a", "sleek-long")
        bad, _, _ = self.auto_preset(
            "b",
            "bob",
            admitted=False,
            error="solver rejected",
            exploded=True,
            flags=["root_drift", "guide_stretch"],
        )
        metrics, summary = self.build([good, bad], width, height, framing="fixed")
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        joined = "\n".join(failures)
        self.assertIn("b: dynamics not admitted", joined)
        self.assertIn("b: dynamics stability flags", joined)
        self.assertIn("b: dynamics fatal flag root_drift", joined)
        self.assertIn("b: dynamics fatal flag guide_stretch", joined)

    def test_missing_dynamics_contact_sheet_is_rejected(self):
        preset, width, height = self.auto_preset("a", "sleek-long")
        other, _, _ = self.auto_preset("b", "bob")
        metrics, summary = self.build([preset, other], width, height, framing="fixed")
        (self.root / "dynamics" / "contact-sheet.png").unlink()
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(any("missing dynamics contact sheet" in failure for failure in failures))

    def test_summary_includes_motion_and_coverage_deltas(self):
        preset, width, height = self.auto_preset("a", "sleek-long")
        other, _, _ = self.auto_preset("b", "bob")
        metrics, summary = self.build([preset, other], width, height, framing="fixed")
        entry = summary["presets"][0]
        self.assertIn("dynamics", entry)
        self.assertIn("coverage_delta", entry["dynamics"])
        self.assertIn("luminance_delta", entry["dynamics"])
        self.assertIn("front", entry["dynamics"]["coverage_delta"])
        self.assertEqual(entry["dynamics"]["stability"]["root_displacement_m"]["mean_m"], 0.005)
        self.assertNotIn("settle_ms", json.dumps(summary))


    def test_rest_and_dynamics_cameras_must_match(self):
        preset, width, height = self.auto_preset("a", "sleek-long")
        other, _, _ = self.auto_preset("b", "bob")
        preset["dynamics"]["cameras"]["front"]["eye"][2] += 0.25
        metrics, summary = self.build([preset, other], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(
            any("rest and dynamics cameras differ for ['front']" in failure for failure in failures),
            failures,
        )

    def test_head_box_fill_and_frame_bounds_are_validated(self):
        small, width, height = self.auto_preset(
            "a", "sleek-long", cameras=self.auto_cameras(front_distance=3.0)
        )
        other, _, _ = self.auto_preset("b", "bob")
        metrics, summary = self.build([small, other], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(
            any("a/rest/front: head/shoulder box fill" in failure for failure in failures),
            failures,
        )
        near, _, _ = self.auto_preset(
            "c", "bob", cameras=self.auto_cameras(front_distance=0.55)
        )
        metrics, summary = self.build([near, other], width, height)
        # Preset order in metrics must match expected ids.
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["c", "b"], self.thresholds
        )
        self.assertTrue(
            any("c/rest/front: head/shoulder box outside frame" in failure for failure in failures),
            failures,
        )

    def test_parse_args_defaults_match_threshold_constants(self):
        args = self.module.parse_args([])
        self.assertEqual(args.min_all_pair_diff, self.module.MIN_ALL_PAIR_DIFF)
        self.assertEqual(args.min_style_pair_diff, self.module.MIN_STYLE_PAIR_DIFF)
        self.assertEqual(args.min_variant_pair_diff, self.module.MIN_VARIANT_PAIR_DIFF)
        self.assertEqual(args.dynamics_ticks, self.module.DEFAULT_DYNAMICS_TICKS)
        self.assertEqual(args.dynamics_dt, self.module.DEFAULT_DYNAMICS_DT)
        self.assertEqual(args.dynamics_mode, self.module.DEFAULT_DYNAMICS_MODE)
        self.assertEqual(args.motion_start, self.module.DEFAULT_MOTION_START)
        self.assertEqual(args.motion_duration, self.module.DEFAULT_MOTION_DURATION)
        self.assertEqual(args.motion_phases, self.module.DEFAULT_MOTION_PHASES)
        self.assertEqual(args.motion_profiles, self.module.DEFAULT_MOTION_PROFILES)
        self.assertIsNone(args.motion_image_profiles)
        self.assertIsNone(args.determinism_presets)


    def test_motion_phase_validation_passes_and_cameras_match(self):
        first, width, height = self.motion_preset("a", "sleek-long")
        second, _, _ = self.motion_preset("b", "bob")
        metrics, summary = self.build([first, second], width, height)
        self.assertEqual(
            self.module.validate_evidence(metrics, summary, self.root, ["a", "b"], self.thresholds),
            [],
        )
        self.assertIn("motions", summary["presets"][0])
        self.assertEqual(
            [phase["label"] for phase in summary["presets"][0]["motions"]["relaxed"]["phases"]],
            ["+0.2s", "+0.4s"],
        )
        self.assertIn("front", summary["presets"][0]["motions"]["relaxed"]["phases"][0]["coverage_delta"])

    def test_motion_validation_rejects_camera_phase_and_strip_failures(self):
        first, width, height = self.motion_preset("a", "sleek-long")
        second, _, _ = self.motion_preset("b", "bob")
        first["motions"]["relaxed"]["cameras"]["front"]["eye"][2] += 0.2
        metrics, summary = self.build([first, second], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(
            any("rest and motion cameras differ for ['front']" in failure for failure in failures),
            failures,
        )
        # Missing strip file.
        first, width, height = self.motion_preset("a", "sleek-long")
        second, _, _ = self.motion_preset("b", "bob")
        metrics, summary = self.build([first, second], width, height)
        (self.root / "motion" / "relaxed" / "strips" / "a.png").unlink()
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(any("missing motion strip" in failure for failure in failures), failures)
        # Phase label mismatch + missing phase in summary.
        first, width, height = self.motion_preset("a", "sleek-long")
        second, _, _ = self.motion_preset("b", "bob")
        first["motions"]["relaxed"]["phases"][1]["label"] = "+9.9s"
        metrics, summary = self.build([first, second], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(any("phase label" in failure for failure in failures), failures)

    def test_motion_validation_rejects_stability_and_continuity_failures(self):
        bad, width, height = self.motion_preset(
            "a",
            "sleek-long",
            phase_stability={
                "exploded": True,
                "flags": ["guide_stretch"],
                "admitted": False,
                "error": "solver rejected",
            },
            summary={"exploded": True, "flags": ["guide_stretch"], "all_finite": True},
            continuity={"state": "unstable"},
        )
        good, _, _ = self.motion_preset("b", "bob")
        metrics, summary = self.build([bad, good], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        joined = "\n".join(failures)
        self.assertIn("a/motion:relaxed/+0.2s: phase not admitted", joined)
        self.assertIn("a/motion:relaxed/+0.2s: stability flags", joined)
        self.assertIn("a/motion:relaxed/+0.2s: fatal flag guide_stretch", joined)
        self.assertIn("a/motion:relaxed: summary flags", joined)
        self.assertIn("a/motion:relaxed: summary fatal flag guide_stretch", joined)
        self.assertIn("a/motion:relaxed: continuity state unstable", joined)

    def test_motion_phase_framing_margin_is_validated(self):
        first, width, height = self.motion_preset("a", "sleek-long")
        second, _, _ = self.motion_preset("b", "bob")
        first["motions"]["relaxed"]["phases"][0]["views"]["front"]["silhouette"]["frame_margin_px"] = 4
        metrics, summary = self.build([first, second], width, height)
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(
            any(
                "a/motion:relaxed:+0.2s/front: auto-framing margin 4px" in failure
                for failure in failures
            ),
            failures,
        )

    def test_motion_missing_contact_sheet_is_rejected(self):
        first, width, height = self.motion_preset("a", "sleek-long")
        second, _, _ = self.motion_preset("b", "bob")
        metrics, summary = self.build([first, second], width, height)
        (self.root / "motion" / "relaxed" / "contact-sheet.png").unlink()
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(any("missing motion contact sheet" in failure for failure in failures))

    def test_motion_config_phase_count_mismatch_is_rejected(self):
        first, width, height = self.motion_preset("a", "sleek-long", phase_count=2)
        second, _, _ = self.motion_preset("b", "bob", phase_count=3)
        metrics, summary = self.build([first, second], width, height)
        # Put the first preset's 2-phase config in place and validate a 3-phase preset.
        metrics["motion_profiles"][0]["phases"] = metrics["motion_profiles"][0]["phases"][:2]
        failures = self.module.validate_evidence(
            metrics, summary, self.root, ["a", "b"], self.thresholds
        )
        self.assertTrue(
            any(
                "b/motion:relaxed: captured 3 phases, expected 2" in failure
                for failure in failures
            ),
            failures,
        )


class PngDeterminismTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)

    def test_decode_png_handles_all_filters_and_rgb_rgba(self):
        for channels in (3, 4):
            width, height = 4, 5
            pixels = bytes(
                (index * 37 + channel * 91 + 13) % 256
                for index in range(width * height)
                for channel in range(channels)
            )
            for filters in ([0, 0, 0, 0, 0], [1, 2, 3, 4, 1], [4, 3, 2, 1, 0]):
                data = filtered_png(width, height, channels, pixels, filters)
                path = self.root / f"filters-{channels}.png"
                path.write_bytes(data)
                decoded_w, decoded_h, decoded_channels, decoded = self.module.decode_png(path)
                self.assertEqual((decoded_w, decoded_h, decoded_channels), (width, height, channels))
                self.assertEqual(decoded, pixels, f"channels={channels} filters={filters}")
                os.unlink(path)
        simple = self.root / "simple.png"
        simple.write_bytes(png_bytes(2, 2, 4, [bytes([1, 2, 3, 4, 5, 6, 7, 8]), bytes([9, 10, 11, 12, 13, 14, 15, 16])]))
        self.assertEqual(self.module.decode_png(simple)[3][:8], bytes([1, 2, 3, 4, 5, 6, 7, 8]))

    def test_decode_png_rejects_unsupported_input(self):
        bad = self.root / "bad.png"
        bad.write_bytes(b"not a png")
        with self.assertRaises(ValueError):
            self.module.decode_png(bad)
        grayscale = self.root / "gray.png"
        header = struct.pack(">IIBBBBB", 1, 1, 8, 0, 0, 0, 0)
        crc = zlib.crc32(b"IHDR" + header) & 0xFFFFFFFF
        grayscale.write_bytes(
            b"\x89PNG\r\n\x1a\n"
            + struct.pack(">I", len(header))
            + b"IHDR"
            + header
            + struct.pack(">I", crc)
            + struct.pack(">I", 0)
            + b"IEND"
            + struct.pack(">I", zlib.crc32(b"IEND") & 0xFFFFFFFF)
        )
        with self.assertRaises(ValueError):
            self.module.decode_png(grayscale)

    def test_compare_png_tolerance(self):
        first = self.root / "first.png"
        second = self.root / "second.png"
        original = bytes([100, 110, 120, 255] * 16)
        first.write_bytes(png_bytes(4, 4, 4, [original[y * 16 : (y + 1) * 16] for y in range(4)]))
        second.write_bytes(png_bytes(4, 4, 4, [original[y * 16 : (y + 1) * 16] for y in range(4)]))
        self.assertTrue(self.module.compare_png(first, second)["within_tolerance"])
        changed = bytearray(original)
        changed[4:7] = bytes([101, 110, 120])
        second.write_bytes(png_bytes(4, 4, 4, [bytes(changed[y * 16 : (y + 1) * 16]) for y in range(4)]))
        stats = self.module.compare_png(first, second)
        self.assertTrue(stats["within_tolerance"])
        self.assertEqual(stats["differing_pixels"], 1)
        self.assertEqual(stats["max_channel_delta"], 1)
        big = bytearray(original)
        for index in range(0, 64):
            big[index] = 0
        second.write_bytes(png_bytes(4, 4, 4, [bytes(big[y * 16 : (y + 1) * 16]) for y in range(4)]))
        stats = self.module.compare_png(first, second)
        self.assertFalse(stats["within_tolerance"])
        self.assertEqual(stats["differing_pixels"], 16)
        small = self.root / "small.png"
        small.write_bytes(png_bytes(2, 2, 4, [bytes([0] * 8), bytes([0] * 8)]))
        self.assertFalse(self.module.compare_png(first, small)["within_tolerance"])

    def test_metrics_comparison_ignores_digests_and_tolerates_gpu_jitter(self):
        first = {
            "presets": [
                {
                    "id": "a",
                    "mesh_blake3": "m" * 64,
                    "views": {
                        "front": {
                            "file": "sheets/a.png",
                            "blake3": "x" * 64,
                            "coverage": 0.100000,
                            "hair_pixels": 200000,
                            "luminance": {"mean": 0.150000, "p99": 0.500000},
                            "highlights": {"fraction_over_0_5": 0.0100},
                            "silhouette": {"bbox_px": [100, 100, 500, 600], "density": 0.5},
                        }
                    },
                }
            ]
        }
        same = json.loads(json.dumps(first))
        same["presets"][0]["views"]["front"]["blake3"] = "y" * 64
        comparison = self.module.compare_metrics_payloads(first, same)
        self.assertEqual(comparison["beyond_tolerance"], [])
        self.assertEqual(comparison["numeric_diffs"], [])
        jittered = json.loads(json.dumps(first))
        jittered["presets"][0]["views"]["front"]["coverage"] = 0.100020
        jittered["presets"][0]["views"]["front"]["hair_pixels"] = 200040
        jittered["presets"][0]["views"]["front"]["luminance"]["mean"] = 0.151000
        comparison = self.module.compare_metrics_payloads(first, jittered)
        self.assertEqual(comparison["beyond_tolerance"], [])
        self.assertEqual(len(comparison["numeric_diffs"]), 3)
        broken = json.loads(json.dumps(first))
        broken["presets"][0]["mesh_blake3"] = "z" * 64
        broken["presets"][0]["views"]["front"]["coverage"] = 0.5
        broken["presets"][0]["views"]["front"]["file"] = "views/a.png"
        comparison = self.module.compare_metrics_payloads(first, broken)
        paths = {item["path"] for item in comparison["beyond_tolerance"]}
        self.assertIn("presets[0].mesh_blake3", paths)
        self.assertIn("presets[0].views.front.coverage", paths)
        self.assertIn("presets[0].views.front.file", paths)

    def _template(self, root: Path, pixel_value: int, coverage: float, blake3: str):
        (root / "sheets").mkdir(parents=True, exist_ok=True)
        pixels = bytes([pixel_value, pixel_value, pixel_value, 255] * 4)
        (root / "sheets/a.png").write_bytes(
            png_bytes(2, 2, 4, [pixels[0:8], pixels[8:16]])
        )
        (root / "contact-sheet.png").write_bytes(png_bytes(2, 1, 3, [bytes([pixel_value] * 6)]))
        metrics = {
            "schema": 1,
            "tool": "hair_gallery",
            "layout": "sheet",
            "presets": [
                {
                    "id": "a",
                    "views": {
                        "front": {
                            "file": "sheets/a.png",
                            "blake3": blake3,
                            "coverage": coverage,
                        }
                    },
                }
            ],
        }
        (root / "metrics.json").write_text(json.dumps(metrics), encoding="utf-8")
        (root / "thumbnails.json").write_text(
            json.dumps({"a": {"front": "00" * 8}}), encoding="utf-8"
        )

    def _fake_binary(self, template: Path) -> Path:
        script = self.root / "fake_gallery.py"
        script.write_text(
            "#!/usr/bin/env python3\n"
            "import shutil, sys\n"
            "args = sys.argv[1:]\n"
            "out = args[args.index('--out-dir') + 1]\n"
            f"shutil.copytree(r'{template}', out, dirs_exist_ok=True)\n"
            "print('HAIR GALLERY PASS')\n",
            encoding="utf-8",
        )
        script.chmod(0o755)
        return script

    def test_determinism_subset_skips_global_files_and_filters_metrics(self):
        compare = self.module._compare
        first = self.root / "first"
        second = self.root / "second"
        for directory in (first, second):
            (directory / "sheets").mkdir(parents=True)
            (directory / "motion" / "relaxed" / "strips").mkdir(parents=True)
        template_png = png_bytes(1, 1, 3, [[0, 0, 0]])
        for directory in (first, second):
            for name in (
                "sheets/a.png",
                "sheets/b.png",
                "motion/relaxed/strips/a.png",
                "motion/relaxed/strips/b.png",
            ):
                (directory / name).write_bytes(template_png)
        # Global contact sheets differ but are skipped for a subset sample.
        (first / "contact-sheet.png").write_bytes(png_bytes(2, 1, 3, [[0, 0, 0, 0, 0, 0]]))
        (second / "contact-sheet.png").write_bytes(png_bytes(2, 1, 3, [[9, 9, 9, 9, 9, 9]]))
        for directory, pixel in ((first, 0), (second, 9)):
            contact = directory / "motion" / "relaxed" / "contact-sheet.png"
            contact.parent.mkdir(parents=True, exist_ok=True)
            contact.write_bytes(png_bytes(2, 1, 3, [[pixel, pixel, pixel, pixel, pixel, pixel]]))
        # Preset b differs (and must be filtered out); preset a matches.
        (first / "metrics.json").write_text(
            json.dumps({"top": 1, "presets": [{"id": "a", "value": 1.0}, {"id": "b", "value": 2.0}]}),
            encoding="utf-8",
        )
        (second / "metrics.json").write_text(
            json.dumps({"top": 1, "presets": [{"id": "a", "value": 1.0}, {"id": "b", "value": 9.0}]}),
            encoding="utf-8",
        )
        (first / "thumbnails.json").write_text(
            json.dumps({"a": {"front": "00" * 100}, "b": {"front": "11" * 100}}), encoding="utf-8"
        )
        (second / "thumbnails.json").write_text(
            json.dumps({"a": {"front": "00" * 100}, "b": {"front": "22" * 100}}), encoding="utf-8"
        )

        def copy_second(binary, presets_dir, labels, temp_dir, **kwargs):
            shutil.copytree(second, temp_dir, dirs_exist_ok=True)

        result = compare.determinism_check(
            Path("/bin/true"),
            self.root,
            None,
            first,
            width=2,
            height=2,
            samples=1,
            views="front",
            only=None,
            subset=["a"],
            run_gallery=copy_second,
        )
        self.assertTrue(result["verified"], result["mismatches"])
        self.assertEqual(result["scope"], "subset")
        self.assertEqual(result["subset"], ["a"])
        self.assertEqual(result["files_compared"], 4)
        self.assertEqual(result["metrics_identical"], True)
        self.assertIn("contact-sheet.png", result["skipped_global_files"])
        self.assertIn("motion/relaxed/contact-sheet.png", result["skipped_global_files"])
        # A differing per-preset sheet for the sampled preset must fail.
        (second / "sheets" / "a.png").write_bytes(png_bytes(1, 1, 3, [[200, 200, 200]]))
        result = compare.determinism_check(
            Path("/bin/true"),
            self.root,
            None,
            first,
            width=2,
            height=2,
            samples=1,
            views="front",
            only=None,
            subset=["a"],
            run_gallery=copy_second,
        )
        self.assertFalse(result["verified"])
        self.assertTrue(any(item["file"] == "sheets/a.png" for item in result["mismatches"]))

    def test_determinism_check_byte_identical_and_tolerant(self):
        base = self.root / "base"
        self._template(base, 40, 0.5, "a" * 64)
        out_dir = self.root / "out"
        self._template(out_dir, 40, 0.5, "a" * 64)
        (out_dir / "README.md").write_text("extra file ignored", encoding="utf-8")
        (out_dir / "provenance.json").write_text("{}", encoding="utf-8")
        binary = self._fake_binary(base)
        result = self.module.determinism_check(
            binary, self.root, None, out_dir, width=2, height=2, samples=1, views="front", only=None
        )
        self.assertTrue(result["verified"])
        self.assertEqual(result["files_compared"], 4)
        self.assertEqual(result["byte_identical"], 4)
        self.assertEqual(result["within_gpu_pixel_tolerance"], 0)
        self.assertTrue(result["metrics_identical"])
        self.assertTrue(result["thumbnails_identical"])

        variant = self.root / "variant"
        self._template(variant, 41, 0.5, "b" * 64)
        binary = self._fake_binary(variant)
        result = self.module.determinism_check(
            binary, self.root, None, out_dir, width=2, height=2, samples=1, views="front", only=None
        )
        self.assertTrue(result["verified"], result["mismatches"])
        self.assertEqual(result["within_gpu_pixel_tolerance"], 2)
        self.assertEqual(result["json_tolerated"], 1)
        self.assertEqual(result["differing_pixels"], 6)
        self.assertEqual(result["max_channel_delta"], 1)
        self.assertTrue(result["metrics_identical"])
        self.assertTrue(result["thumbnails_identical"])

    def test_determinism_check_reports_pixel_and_metric_mismatches(self):
        base = self.root / "base"
        self._template(base, 40, 0.5, "a" * 64)
        out_dir = self.root / "out"
        self._template(out_dir, 40, 0.5, "a" * 64)
        variant = self.root / "variant"
        self._template(variant, 200, 0.7, "b" * 64)
        binary = self._fake_binary(variant)
        result = self.module.determinism_check(
            binary, self.root, None, out_dir, width=2, height=2, samples=1, views="front", only=None
        )
        self.assertFalse(result["verified"])
        self.assertGreaterEqual(len(result["mismatches"]), 3)
        self.assertFalse(result["metrics_identical"])
        self.assertTrue(any(item["file"] == "sheets/a.png" for item in result["mismatches"]))


if __name__ == "__main__":
    unittest.main()
