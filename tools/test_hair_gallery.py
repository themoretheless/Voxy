"""Unit tests for the hair gallery orchestrator (tools/render_hair_gallery.py)."""
from __future__ import annotations

import importlib.util
import json
import os
import struct
import tempfile
import unittest
import zlib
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


def make_view(metrics_module, coverage=0.1, mean=0.1, clipped=0.0, bbox=None, pixels=5000, path="views/a-front.png"):
    bbox = bbox or [2, 2, 10, 6]
    width_px = bbox[2] - bbox[0] + 1
    height_px = bbox[3] - bbox[1] + 1
    file_path = Path(path)
    return {
        "file": str(file_path),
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
            "frame_margin_px": 2,
            "touches_frame": False,
        },
    }


def make_metrics(module, presets, width=16, height=9):
    return {
        "schema": 1,
        "tool": "hair_gallery",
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


def make_preset(module, preset_id, style="sleek-long", title=None, views=None):
    views = views or {
        view: make_view(module, path=f"views/{preset_id}-{view}.png")
        for view in ("front", "side", "back", "close-up")
    }
    return {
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
        "views": views,
    }


SCHEMA = [
    {
        "key": "style",
        "group": "Причёска",
        "label": "Тип",
        "kind": "enum",
        "options": ["sleek-long", "bob"],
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
        with self.assertRaises(ValueError):
            self.module.discover_presets(self.root, ["missing"])
        empty = self.root / "empty"
        empty.mkdir()
        with self.assertRaises(ValueError):
            self.module.discover_presets(empty)

    def test_parse_gallery_stdout_handles_spaces_in_adapter_name(self):
        lines = [
            "HAIR GALLERY: adapter=Apple M27 Max backend=Metal target=1920x1080 samples=4 presets=18 views=front,side,back,close-up",
            "CONTACT_SHEET file=/tmp/x/contact-sheet.png size=1920x5000 blake3=" + "a" * 64,
        ]
        info = self.module.parse_gallery_stdout(lines)
        self.assertEqual(info["adapter"], "Apple M27 Max")
        self.assertEqual(info["backend"], "Metal")
        self.assertEqual(info["samples"], "4")
        self.assertEqual(info["contact_sheet_size"], "1920x5000")
        self.assertEqual(info["contact_sheet_blake3"], "a" * 64)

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
                "files_compared": 9,
                "byte_identical": 9,
                "within_gpu_pixel_tolerance": 0,
                "json_tolerated": 0,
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
            "# Photoreal hairstyle gallery",
            "abc123",
            "IDENTICAL",
            "**PASS**",
            "| `sleek-long` | Гладкие длинные |",
            "Unique `style` archetypes: 1",
        ):
            self.assertIn(needle, text)
        self.module.write_readme(
            self.root, metrics, summary, provenance, thresholds, ["boom failure"]
        )
        text = (self.root / "README.md").read_text(encoding="utf-8")
        self.assertIn("**FAIL**", text)
        self.assertIn("- boom failure", text)

    def test_committed_evidence_is_consistent_when_present(self):
        evidence = ROOT / "docs/engine-status-2026-12-12/hair/gallery"
        if not (evidence / "metrics.json").exists():
            self.skipTest("gallery evidence not generated yet")
        metrics = json.loads((evidence / "metrics.json").read_text(encoding="utf-8"))
        summary = json.loads((evidence / "summary.json").read_text(encoding="utf-8"))
        thumbnails_raw = json.loads((evidence / "thumbnails.json").read_text(encoding="utf-8"))
        views = metrics["views"]
        ids = [preset["id"] for preset in metrics["presets"]]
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
        thresholds = summary.get(
            "thresholds",
            {
                "min_all_pair_diff": self.module.MIN_ALL_PAIR_DIFF,
                "min_style_pair_diff": self.module.MIN_STYLE_PAIR_DIFF,
                "min_variant_pair_diff": self.module.MIN_VARIANT_PAIR_DIFF,
                "max_clipped_fraction": self.module.MAX_CLIPPED_FRACTION,
                "min_mean_luminance": self.module.MIN_MEAN_LUMINANCE,
                "min_hair_coverage": self.module.MIN_HAIR_COVERAGE,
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
            "crates/voxy_demos/src/hair_parameters.rs",
            "crates/voxy_demos/src/female_hair.rs",
            "crates/voxy_demos/src/hair_bsdf.wgsl",
            "crates/voxy_demos/src/female_hair_material.wgsl",
            "crates/voxy_app/examples/hair_gallery.rs",
            "tools/render_hair_gallery.py",
        ):
            self.assertIn(expected, source_hashes)
            self.assertEqual(
                self.module.sha256_file(ROOT / expected), source_hashes[expected], expected
            )
        self.assertEqual(
            set(provenance["preset_sha256"]),
            set(ids),
            "provenance preset hash manifest must cover every rendered preset",
        )
        for preset_id, digest in provenance["preset_sha256"].items():
            self.assertEqual(
                self.module.sha256_file(ROOT / "assets/characters/hair-presets" / f"{preset_id}.json"),
                digest,
                preset_id,
            )
        readme = (evidence / "README.md").read_text(encoding="utf-8")
        for needle in (
            "Mask visibility caveat",
            "head-to-hips",
            "slow-tests",
            "Back views",
            "braided-crown",
            "Source hashes",
            "Determinism:",
        ):
            self.assertIn(needle, readme)
        self.assertNotIn("head-to-waist", readme)
        self.assertIn("determinism", provenance)
        details = provenance["determinism"]["details"]
        for item in details:
            self.assertIn("file", item)
        for preset in metrics["presets"]:
            for view in preset["views"].values():
                self.assertTrue((evidence / view["file"]).is_file())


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
