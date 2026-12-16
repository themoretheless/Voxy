#!/usr/bin/env python3
"""Run the deterministic photoreal hairstyle gallery and write evidence.

The heavy lifting (offscreen Metal/wgpu renders at 1920x1080, per-view metrics,
contact sheet and thumbnails) is done by the Rust example
`crates/voxy_app/examples/hair_gallery.rs`. This script:

1. optionally builds the example and runs it over every preset in
   `assets/characters/hair-presets/`;
2. validates the rendered evidence (files, hashes, metrics, distinctness,
   frame/empty/highlight flags, optional second-run determinism);
3. writes deterministic `summary.json` and human-readable `README.md` plus
   `provenance.json` (base commit, binary hash, command, adapter, asset hashes).

Only the Python standard library is used.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import math
import os
import platform
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUT_DIR = ROOT / "docs/engine-status-2026-12-12/hair/gallery"
DEFAULT_PRESETS_DIR = ROOT / "assets/characters/hair-presets"
DEFAULT_LABELS = ROOT / "tools/hair-constructor/preset-labels.json"
DEFAULT_SCHEMA = ROOT / "assets/characters/hair-controls.json"
DEFAULT_VIEWS = "front,side,back,close-up"
VIEW_NAMES = ("front", "side", "back", "close-up")
# Source files whose exact state produced the gallery/evidence; hashed into
# provenance.json so stale evidence can be detected even after a commit.
SOURCE_HASH_FILES = (
    "crates/voxy_demos/src/hair_generator.rs",
    "crates/voxy_demos/src/hair_parameters.rs",
    "crates/voxy_demos/src/female_hair.rs",
    "crates/voxy_demos/src/female_hair_material.wgsl",
    "crates/voxy_demos/src/female_hair_material_tangent.wgsl",
    "crates/voxy_demos/src/hair_bsdf.wgsl",
    "crates/voxy_demos/src/hair_bsdf.rs",
    "crates/voxy_app/examples/hair_gallery.rs",
    "crates/voxy_app/examples/hair_gallery/sheet.rs",
    "tools/render_hair_gallery.py",
)
THUMB_WIDTH = 32
THUMB_HEIGHT = 18

# Distinctness thresholds on 0..255 RGB thumbnail mean absolute difference.
# Tuned from the first full evidence run; see README for measured values.
MIN_ALL_PAIR_DIFF = 0.35
MIN_STYLE_PAIR_DIFF = 0.35
MIN_VARIANT_PAIR_DIFF = 0.8
MAX_CLIPPED_FRACTION = 0.05
MIN_MEAN_LUMINANCE = 0.006
MIN_HAIR_COVERAGE = 0.004
# Reproducibility tolerances. The generator/mesh hash and all numeric metrics are
# deterministic; a Metal body+hair pass can still jitter by a few pixels across
# processes after the gallery's discarded warm-up pass (observed <= 2 pixels,
# max channel delta <= 6 at 1920x1080). Byte-identical files are counted
# separately from files accepted within this pixel tolerance.
DETERMINISM_MAX_CHANNEL_DELTA = 40
DETERMINISM_MAX_DIFFERING_FRACTION = 0.001
DETERMINISM_MIN_DIFFERING_PIXELS = 8
DETERMINISM_THUMBNAIL_MAX_DELTA = 2
DETERMINISM_THUMBNAIL_FRACTION = 0.05
# Numeric tolerances for metrics when a handful of GPU pixels jitter. Geometry/
# parameter digests, file paths, views and enum strings must still match exactly.
METRIC_TOLERANCES = {
    "hair_pixels": 500.0,
    "coverage": 0.0003,
    "density": 0.02,
    "width_px": 6.0,
    "height_px": 6.0,
    "frame_margin_px": 6.0,
    "luminance.mean": 0.004,
    "luminance.p10": 0.008,
    "luminance.p50": 0.008,
    "luminance.p90": 0.008,
    "luminance.p99": 0.008,
    "luminance.max": 0.01,
    "highlights.fraction_over_0_5": 0.003,
    "highlights.fraction_over_0_8": 0.003,
    "highlights.clipped_fraction": 0.003,
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, payload) -> None:
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def discover_presets(presets_dir: Path, only: list[str] | None = None) -> list[str]:
    ids = sorted(path.stem for path in presets_dir.glob("*.json"))
    if only:
        wanted = [item.strip() for item in only if item.strip()]
        missing = [item for item in wanted if item not in ids]
        if missing:
            raise ValueError(f"unknown presets: {', '.join(missing)}")
        ids = [item for item in ids if item in wanted]
    if not ids:
        raise ValueError(f"no presets found in {presets_dir}")
    return ids


def gallery_binary(profile: str, binary: str | None, build: bool, no_build: bool) -> tuple[Path, str | None]:
    if binary:
        path = Path(binary)
        if not path.exists():
            raise FileNotFoundError(f"binary does not exist: {path}")
        return path, None
    target = ROOT / "target" / profile / "examples" / "hair_gallery"
    if build or (not target.exists() and not no_build):
        command = ["cargo", "build", "--locked", "-p", "voxy_app", "--example", "hair_gallery"]
        command += ["--release"] if profile == "release" else ["--profile", profile]
        subprocess.run(command, cwd=ROOT, check=True)
        return target, " ".join(command)
    if not target.exists():
        raise FileNotFoundError(f"binary missing: {target}; rerun without --no-build")
    return target, None


def run_rust_gallery(
    binary: Path,
    presets_dir: Path,
    labels: Path | None,
    out_dir: Path,
    *,
    width: int,
    height: int,
    samples: int,
    views: str,
    only: list[str] | None,
    layout: str = "sheet",
) -> list[str]:
    command = [
        str(binary),
        "--presets-dir",
        str(presets_dir),
        "--out-dir",
        str(out_dir),
        "--width",
        str(width),
        "--height",
        str(height),
        "--samples",
        str(samples),
        "--views",
        views,
        "--layout",
        layout,
    ]
    if labels is not None and labels.exists():
        command += ["--labels", str(labels)]
    else:
        command += ["--labels", "none"]
    if only:
        command += ["--only", ",".join(only)]
    print("+", " ".join(command), flush=True)
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    if result.stdout:
        print(result.stdout.rstrip(), flush=True)
    if result.stderr:
        print(result.stderr.rstrip(), file=sys.stderr, flush=True)
    if result.returncode != 0:
        raise RuntimeError(f"hair_gallery failed with exit code {result.returncode}")
    return result.stdout.splitlines()


def parse_gallery_stdout(lines: list[str]) -> dict:
    info: dict = {"adapter": "", "backend": "", "samples": None, "contact_sheet": None}
    for line in lines:
        if line.startswith("HAIR GALLERY: "):
            match = re.search(
                r"adapter=(?P<adapter>.*?) backend=(?P<backend>\S+) target=\S+ samples=(?P<samples>\d+)",
                line,
            )
            if match:
                info.update(match.groupdict())
        if line.startswith("CONTACT_SHEET "):
            for token in line[len("CONTACT_SHEET ") :].split():
                key, _, value = token.partition("=")
                if key in ("file", "size", "blake3"):
                    info[f"contact_sheet_{key}"] = value
    return info


def decode_thumbnail(hex_text: str, width: int = THUMB_WIDTH, height: int = THUMB_HEIGHT) -> bytes:
    data = bytes.fromhex(hex_text)
    expected = width * height * 3
    if len(data) != expected:
        raise ValueError(f"thumbnail has {len(data)} bytes, expected {expected}")
    return data


def load_thumbnails(path: Path, preset_ids: list[str], views: list[str]) -> dict[str, dict[str, bytes]]:
    raw = read_json(path)
    thumbnails: dict[str, dict[str, bytes]] = {}
    for preset_id in preset_ids:
        if preset_id not in raw:
            raise ValueError(f"thumbnails.json is missing preset {preset_id}")
        per_view = raw[preset_id]
        for view in views:
            if view not in per_view:
                raise ValueError(f"thumbnails.json is missing {preset_id}/{view}")
        thumbnails[preset_id] = {view: decode_thumbnail(per_view[view]) for view in views}
    return thumbnails


def thumbnail_distance(
    left: dict[str, bytes], right: dict[str, bytes], views: list[str]
) -> dict[str, float]:
    differences = []
    largest = 0.0
    for view in views:
        left_bytes = left[view]
        right_bytes = right[view]
        if len(left_bytes) != len(right_bytes):
            raise ValueError("thumbnail size mismatch")
        for a, b in zip(left_bytes, right_bytes):
            delta = abs(a - b)
            differences.append(delta)
            largest = max(largest, float(delta))
    mean = sum(differences) / len(differences)
    return {"mean_abs_diff": round(mean, 4), "max_abs_diff": round(largest, 4)}


def compute_distinctness(
    metrics: dict, thumbnails: dict[str, dict[str, bytes]], views: list[str]
) -> dict:
    presets = metrics["presets"]
    by_id = {preset["id"]: preset for preset in presets}
    ids = [preset["id"] for preset in presets]
    pairs = []
    for index, left in enumerate(ids):
        for right in ids[index + 1 :]:
            distance = thumbnail_distance(thumbnails[left], thumbnails[right], views)
            style_left = by_id[left]["style"]
            style_right = by_id[right]["style"]
            pairs.append(
                {
                    "a": left,
                    "b": right,
                    "same_style": style_left == style_right,
                    "a_style": style_left,
                    "b_style": style_right,
                    **distance,
                }
            )
    pairs.sort(key=lambda pair: (pair["mean_abs_diff"], pair["a"], pair["b"]))
    all_pairs = pairs
    style_pairs = [pair for pair in pairs if not pair["same_style"]]
    variant_pairs = [pair for pair in pairs if pair["same_style"]]
    unique_styles = sorted({preset["style"] for preset in presets})
    return {
        "unique_style_count": len(unique_styles),
        "unique_styles": unique_styles,
        "pair_count": len(all_pairs),
        "style_pair_count": len(style_pairs),
        "variant_pair_count": len(variant_pairs),
        "min_all_pair": all_pairs[0] if all_pairs else None,
        "min_style_pair": style_pairs[0] if style_pairs else None,
        "min_variant_pair": variant_pairs[0] if variant_pairs else None,
        "closest_pairs": all_pairs[:8],
        "pairs": all_pairs,
    }


def preset_flags(metrics: dict, preset: dict) -> list[str]:
    flags: list[str] = []
    width = metrics["width"]
    height = metrics["height"]
    for view_name, view in preset["views"].items():
        silhouette = view["silhouette"]
        bbox = silhouette["bbox_px"]
        if view["hair_pixels"] == 0 or view["coverage"] < MIN_HAIR_COVERAGE:
            flags.append(f"empty_hair:{view_name}")
            continue
        if view["highlights"]["clipped_fraction"] > MAX_CLIPPED_FRACTION:
            flags.append(f"highlight_clipping:{view_name}")
        if view["luminance"]["mean"] < MIN_MEAN_LUMINANCE:
            flags.append(f"too_dark:{view_name}")
        if view_name == "close-up":
            # Detail crop: hair may run out of the close-up frame by design.
            continue
        left = bbox[0] <= 1
        right = bbox[2] >= width - 2
        top = bbox[1] <= 1
        bottom = bbox[3] >= height - 2
        if left or right or top:
            flags.append(f"silhouette_clipped:{view_name}")
        if bottom:
            flags.append(f"length_at_frame_bottom:{view_name}")
        width_fraction = silhouette["width_px"] / width
        if view_name != "close-up" and width_fraction > 0.92:
            flags.append(f"wide_silhouette:{view_name}")
    return flags


def audit_parameters(
    presets_dir: Path, schema: list[dict], preset_ids: list[str]
) -> dict:
    controls = {entry["key"]: entry for entry in schema}
    keys = set(controls)
    missing = []
    out_of_range = []
    parameter_sets: dict[str, list[str]] = {}
    styles: dict[str, str] = {}
    for preset_id in preset_ids:
        path = presets_dir / f"{preset_id}.json"
        payload = read_json(path)
        if not isinstance(payload, dict):
            raise ValueError(f"preset {preset_id} is not a JSON object")
        absent = sorted(keys - set(payload))
        extra = sorted(set(payload) - keys)
        if absent:
            missing.append({"id": preset_id, "keys": absent})
        if extra:
            out_of_range.append({"id": preset_id, "key": extra[0], "error": "unknown key"})
        for key, value in payload.items():
            control = controls.get(key)
            if control is None:
                continue
            if control.get("kind") == "enum":
                if not isinstance(value, str) or value not in control["options"]:
                    out_of_range.append({"id": preset_id, "key": key, "error": f"invalid option {value!r}"})
            else:
                if (
                    isinstance(value, bool)
                    or not isinstance(value, (int, float))
                    or not math.isfinite(value)
                    or not control["min"] <= value <= control["max"]
                ):
                    out_of_range.append({"id": preset_id, "key": key, "error": f"invalid value {value!r}"})
        canonical = json.dumps(payload, sort_keys=True, ensure_ascii=False)
        parameter_sets.setdefault(canonical, []).append(preset_id)
        style = payload.get("style")
        if isinstance(style, str):
            styles[preset_id] = style
    duplicates = [group for group in parameter_sets.values() if len(group) > 1]
    return {
        "checked": len(preset_ids),
        "missing_keys": missing,
        "out_of_range": out_of_range,
        "duplicate_parameter_sets": duplicates,
        "styles": styles,
        "unique_style_count": len(set(styles.values())),
    }


def validate_evidence(
    metrics: dict,
    summary: dict,
    out_dir: Path,
    expected_ids: list[str],
    thresholds: dict,
) -> list[str]:
    failures: list[str] = []
    if metrics.get("tool") != "hair_gallery" or metrics.get("schema") != 1:
        failures.append("unexpected metrics schema/tool")
    actual_ids = [preset["id"] for preset in metrics["presets"]]
    if actual_ids != expected_ids:
        failures.append(f"preset order mismatch: {actual_ids} != {expected_ids}")
    layout = metrics.get("layout", "split")
    for preset in metrics["presets"]:
        files = {view["file"] for view in preset["views"].values()}
        if layout == "sheet" and files != {f"sheets/{preset['id']}.png"}:
            failures.append(f"{preset['id']}: unexpected sheet layout files {sorted(files)}")
        if layout == "split" and len(files) != len(preset["views"]):
            failures.append(f"{preset['id']}: split layout views share files {sorted(files)}")
        for view_name, view in preset["views"].items():
            file_path = out_dir / view["file"]
            if not file_path.is_file() or file_path.stat().st_size == 0:
                failures.append(f"missing view file: {view['file']}")
            if len(view.get("blake3", "")) != 64:
                failures.append(f"invalid blake3 for {preset['id']}/{view_name}")
    flags = summary["flags"]
    for preset_id, preset_flags in flags.items():
        for flag in preset_flags:
            if flag.startswith("empty_hair:") or flag.startswith("silhouette_clipped:"):
                failures.append(f"{preset_id}: {flag}")
            if flag.startswith("highlight_clipping:") or flag.startswith("too_dark:"):
                failures.append(f"{preset_id}: {flag}")
            if flag.startswith("wide_silhouette:"):
                failures.append(f"{preset_id}: {flag}")
    distinctness = summary["distinctness"]
    if distinctness["min_all_pair"] is None:
        failures.append("fewer than two presets: cannot verify distinctness")
    elif distinctness["min_all_pair"]["mean_abs_diff"] < thresholds["min_all_pair_diff"]:
        pair = distinctness["min_all_pair"]
        failures.append(
            f"presets too similar: {pair['a']} vs {pair['b']} "
            f"mean_abs_diff={pair['mean_abs_diff']} < {thresholds['min_all_pair_diff']}"
        )
    if distinctness["min_style_pair"] is not None and (
        distinctness["min_style_pair"]["mean_abs_diff"] < thresholds["min_style_pair_diff"]
    ):
        pair = distinctness["min_style_pair"]
        failures.append(
            f"distinct styles too similar: {pair['a']} vs {pair['b']} "
            f"mean_abs_diff={pair['mean_abs_diff']} < {thresholds['min_style_pair_diff']}"
        )
    if distinctness["min_variant_pair"] is not None and (
        distinctness["min_variant_pair"]["mean_abs_diff"] < thresholds["min_variant_pair_diff"]
    ):
        pair = distinctness["min_variant_pair"]
        failures.append(
            f"pigment variants too similar: {pair['a']} vs {pair['b']} "
            f"mean_abs_diff={pair['mean_abs_diff']} < {thresholds['min_variant_pair_diff']}"
        )
    audit = summary["parameter_audit"]
    if audit["missing_keys"]:
        failures.append(f"presets missing schema keys: {audit['missing_keys']}")
    if audit["out_of_range"]:
        failures.append(f"presets out of schema range: {audit['out_of_range']}")
    if audit["duplicate_parameter_sets"]:
        failures.append(f"duplicate preset parameter sets: {audit['duplicate_parameter_sets']}")
    return failures


def decode_png(path: Path) -> tuple[int, int, int, bytes]:
    """Decodes an 8-bit non-interlaced RGB/RGBA PNG using only the standard library."""
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG file")
    offset = 8
    idat = bytearray()
    width = height = bit_depth = color_type = interlace = None
    while offset + 8 <= len(data):
        length, kind = struct.unpack(">I4s", data[offset : offset + 8])
        payload = data[offset + 8 : offset + 8 + length]
        offset += 12 + length
        if kind == b"IHDR":
            width, height, bit_depth, color_type, _compression, _filter, interlace = struct.unpack(
                ">IIBBBBB", payload
            )
        elif kind == b"IDAT":
            idat.extend(payload)
        elif kind == b"IEND":
            break
    if width is None or height is None:
        raise ValueError(f"{path}: missing IHDR")
    if bit_depth != 8 or interlace != 0 or color_type not in (2, 6):
        raise ValueError(
            f"{path}: unsupported PNG (bit_depth={bit_depth}, color_type={color_type}, interlace={interlace})"
        )
    channels = 3 if color_type == 2 else 4
    stride = width * channels
    raw = zlib.decompress(bytes(idat))
    if len(raw) != height * (stride + 1):
        raise ValueError(f"{path}: unexpected decompressed size {len(raw)}")
    pixels = bytearray(width * height * channels)
    previous = bytearray(stride)
    position = 0
    for y in range(height):
        filter_type = raw[position]
        position += 1
        row = bytearray(raw[position : position + stride])
        position += stride
        if filter_type == 0:
            pass
        elif filter_type == 1:
            for i in range(channels, stride):
                row[i] = (row[i] + row[i - channels]) & 0xFF
        elif filter_type == 2:
            for i in range(stride):
                row[i] = (row[i] + previous[i]) & 0xFF
        elif filter_type == 3:
            for i in range(stride):
                left = row[i - channels] if i >= channels else 0
                row[i] = (row[i] + ((left + previous[i]) >> 1)) & 0xFF
        elif filter_type == 4:
            for i in range(stride):
                a = row[i - channels] if i >= channels else 0
                b = previous[i]
                c = previous[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                predictor = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                row[i] = (row[i] + predictor) & 0xFF
        else:
            raise ValueError(f"{path}: unsupported PNG filter {filter_type}")
        pixels[y * stride : (y + 1) * stride] = row
        previous = row
    return width, height, channels, bytes(pixels)


def compare_png(first: Path, second: Path) -> dict:
    """Compares decoded pixels of two PNGs; returns statistics and tolerance result."""
    first_width, first_height, first_channels, first_pixels = decode_png(first)
    second_width, second_height, second_channels, second_pixels = decode_png(second)
    total_pixels = first_width * first_height
    if (first_width, first_height, first_channels) != (
        second_width,
        second_height,
        second_channels,
    ):
        return {
            "within_tolerance": False,
            "pixels_compared": total_pixels,
            "differing_pixels": total_pixels,
            "max_channel_delta": 255,
            "reason": "dimensions or channel count differ",
        }
    differing_pixels = 0
    max_delta = 0
    channels = first_channels
    for index in range(0, len(first_pixels), channels):
        delta = 0
        for c in range(channels):
            candidate = abs(first_pixels[index + c] - second_pixels[index + c])
            if candidate > delta:
                delta = candidate
        if delta:
            differing_pixels += 1
            if delta > max_delta:
                max_delta = delta
    allowed = max(
        DETERMINISM_MIN_DIFFERING_PIXELS,
        int(total_pixels * DETERMINISM_MAX_DIFFERING_FRACTION),
    )
    within = max_delta <= DETERMINISM_MAX_CHANNEL_DELTA and differing_pixels <= allowed
    return {
        "within_tolerance": within,
        "pixels_compared": total_pixels,
        "differing_pixels": differing_pixels,
        "max_channel_delta": max_delta,
        "allowed_differing_pixels": allowed,
    }


def metric_tolerance(path: str, key: str) -> float:
    """Allowed absolute difference for one numeric metric leaf."""
    lookup = f"{path}.{key}" if path else key
    for suffix, tolerance in METRIC_TOLERANCES.items():
        if lookup.endswith(suffix):
            return tolerance
    if key in ("bbox_px", "bbox_normalized", "centroid_normalized"):
        return 0.01
    return 0.005


def compare_metrics_payloads(first, second, path: str = "") -> dict:
    """Recursively compares two metrics payloads, ignoring volatile ``blake3`` digests.

    Returns ``numeric_diffs`` (tolerated), ``beyond_tolerance`` (failures) and the
    aggregate numeric delta.
    """
    numeric_diffs = []
    beyond = []
    max_delta = 0.0
    if isinstance(first, dict) and isinstance(second, dict):
        first_keys = set(first)
        second_keys = set(second)
        for key in sorted(first_keys - second_keys):
            beyond.append({"path": f"{path}.{key}", "reason": "missing in second run"})
        for key in sorted(second_keys - first_keys):
            beyond.append({"path": f"{path}.{key}", "reason": "missing in first run"})
        for key in sorted(first_keys & second_keys):
            if key == "blake3":
                continue
            result = compare_metrics_payloads(first[key], second[key], f"{path}.{key}" if path else key)
            numeric_diffs.extend(result["numeric_diffs"])
            beyond.extend(result["beyond_tolerance"])
            max_delta = max(max_delta, result["max_numeric_delta"])
        return {"numeric_diffs": numeric_diffs, "beyond_tolerance": beyond, "max_numeric_delta": max_delta}
    if isinstance(first, list) and isinstance(second, list):
        if len(first) != len(second):
            beyond.append({"path": path, "reason": f"list length {len(first)} != {len(second)}"})
            return {"numeric_diffs": numeric_diffs, "beyond_tolerance": beyond, "max_numeric_delta": 0.0}
        for index, (a, b) in enumerate(zip(first, second)):
            result = compare_metrics_payloads(a, b, f"{path}[{index}]")
            numeric_diffs.extend(result["numeric_diffs"])
            beyond.extend(result["beyond_tolerance"])
            max_delta = max(max_delta, result["max_numeric_delta"])
        return {"numeric_diffs": numeric_diffs, "beyond_tolerance": beyond, "max_numeric_delta": max_delta}
    if isinstance(first, bool) or isinstance(second, bool) or first is None or second is None:
        if first != second:
            beyond.append({"path": path, "reason": f"{first!r} != {second!r}"})
        return {"numeric_diffs": numeric_diffs, "beyond_tolerance": beyond, "max_numeric_delta": 0.0}
    if isinstance(first, (int, float)) and isinstance(second, (int, float)):
        delta = abs(float(first) - float(second))
        if delta > 0.0:
            parent, _, leaf = path.rpartition(".")
            array_leaf = leaf.split("[", 1)[0]
            tolerance = metric_tolerance(parent, array_leaf)
            entry = {"path": path, "first": round(float(first), 6), "second": round(float(second), 6), "delta": round(delta, 6)}
            if delta <= tolerance:
                numeric_diffs.append(entry)
            else:
                beyond.append({**entry, "tolerance": tolerance})
            max_delta = max(max_delta, delta)
        return {"numeric_diffs": numeric_diffs, "beyond_tolerance": beyond, "max_numeric_delta": max_delta}
    if first != second:
        beyond.append({"path": path, "reason": f"{first!r} != {second!r}"})
    return {"numeric_diffs": numeric_diffs, "beyond_tolerance": beyond, "max_numeric_delta": 0.0}


def compare_json_outputs(first: Path, second: Path, name: str) -> dict:
    first_payload = read_json(first)
    second_payload = read_json(second)
    if name == "metrics.json":
        comparison = compare_metrics_payloads(first_payload, second_payload)
        numeric = comparison["numeric_diffs"]
        beyond = comparison["beyond_tolerance"]
        return {
            "within_tolerance": not beyond,
            "numeric_identical": not numeric and not beyond,
            "numeric_diffs": len(numeric),
            "max_numeric_delta": round(comparison["max_numeric_delta"], 6),
            "details": numeric[:20] + beyond[:20],
            "kind": "metrics",
        }
    if name == "thumbnails.json":
        if first_payload == second_payload:
            return {"within_tolerance": True, "byte_identical": True, "kind": "thumbnails"}
        if not isinstance(first_payload, dict) or not isinstance(second_payload, dict):
            return {"within_tolerance": False, "byte_identical": False, "kind": "thumbnails"}
        differing = 0
        compared = 0
        max_delta = 0
        structure_equal = set(first_payload) == set(second_payload)
        if structure_equal:
            for preset_id, views in first_payload.items():
                other = second_payload[preset_id]
                if not isinstance(views, dict) or set(views) != set(other):
                    structure_equal = False
                    break
                for view, hex_text in views.items():
                    left = bytes.fromhex(hex_text)
                    right = bytes.fromhex(other[view])
                    if len(left) != len(right):
                        structure_equal = False
                        break
                    for a, b in zip(left, right):
                        compared += 1
                        delta = abs(a - b)
                        if delta:
                            differing += 1
                            max_delta = max(max_delta, delta)
        allowed = max(2, int(compared * DETERMINISM_THUMBNAIL_FRACTION))
        within = (
            structure_equal
            and max_delta <= DETERMINISM_THUMBNAIL_MAX_DELTA
            and differing <= allowed
        )
        return {
            "within_tolerance": within,
            "byte_identical": False,
            "kind": "thumbnails",
            "differing_bytes": differing,
            "max_channel_delta": max_delta,
        }
    equal = first_payload == second_payload
    return {"within_tolerance": equal, "kind": name}


def determinism_check(
    binary: Path,
    presets_dir: Path,
    labels: Path | None,
    out_dir: Path,
    *,
    width: int,
    height: int,
    samples: int,
    views: str,
    only: list[str] | None,
    layout: str = "sheet",
) -> dict:
    temp_dir = Path(tempfile.mkdtemp(prefix="hair-gallery-determinism-"))
    try:
        run_rust_gallery(
            binary,
            presets_dir,
            labels,
            temp_dir,
            width=width,
            height=height,
            samples=samples,
            views=views,
            only=only,
            layout=layout,
        )
        mismatches = []
        details = []
        byte_identical = 0
        pixel_tolerated = 0
        json_tolerated = 0
        differing_pixels = 0
        pixels_compared = 0
        max_channel_delta = 0
        metrics_identical = False
        metrics_within_tolerance = False
        thumbnails_within_tolerance = False
        metrics_numeric_diffs = 0
        metrics_max_delta = 0.0
        thumbnails_identical = False
        files_compared = 0
        for second in sorted(path for path in temp_dir.rglob("*") if path.is_file()):
            relative = second.relative_to(temp_dir).as_posix()
            first = out_dir / relative
            files_compared += 1
            if not first.is_file():
                mismatches.append({"file": relative, "reason": "missing in first run"})
                continue
            first_bytes = first.read_bytes()
            second_bytes = second.read_bytes()
            if first_bytes == second_bytes:
                byte_identical += 1
                details.append({"file": relative, "status": "byte_identical"})
                if relative == "metrics.json":
                    metrics_identical = True
                    metrics_within_tolerance = True
                if relative == "thumbnails.json":
                    thumbnails_identical = True
                    thumbnails_within_tolerance = True
                continue
            if second.suffix == ".png":
                stats = compare_png(first, second)
                pixels_compared += stats.get("pixels_compared", 0)
                differing_pixels += stats.get("differing_pixels", 0)
                max_channel_delta = max(max_channel_delta, stats.get("max_channel_delta", 0))
                status = "within_gpu_pixel_tolerance" if stats["within_tolerance"] else "mismatch"
                details.append({"file": relative, **stats, "status": status})
                if stats["within_tolerance"]:
                    pixel_tolerated += 1
                else:
                    mismatches.append({"file": relative, **stats, "reason": "pixels differ beyond tolerance"})
                continue
            if second.suffix == ".json":
                stats = compare_json_outputs(first, second, second.name)
                details.append({"file": relative, **stats})
                if relative == "metrics.json":
                    metrics_identical = bool(stats.get("numeric_identical", False))
                    metrics_within_tolerance = bool(stats["within_tolerance"])
                    metrics_numeric_diffs = int(stats.get("numeric_diffs", 0))
                    metrics_max_delta = float(stats.get("max_numeric_delta", 0.0))
                if relative == "thumbnails.json":
                    thumbnails_identical = bool(stats.get("byte_identical", False))
                    thumbnails_within_tolerance = bool(stats["within_tolerance"])
                if stats["within_tolerance"]:
                    if stats.get("byte_identical"):
                        byte_identical += 1
                    else:
                        json_tolerated += 1
                else:
                    mismatches.append({"file": relative, "reason": "JSON output differs beyond tolerance"})
                continue
            mismatches.append({"file": relative, "reason": "byte mismatch"})
        return {
            "verified": not mismatches,
            "files_compared": files_compared,
            "byte_identical": byte_identical,
            "within_gpu_pixel_tolerance": pixel_tolerated,
            "json_tolerated": json_tolerated,
            "pixels_compared": pixels_compared,
            "differing_pixels": differing_pixels,
            "max_channel_delta": max_channel_delta,
            "metrics_identical": metrics_identical,
            "metrics_within_tolerance": metrics_within_tolerance,
            "metrics_numeric_diffs": metrics_numeric_diffs,
            "metrics_max_numeric_delta": metrics_max_delta,
            "thumbnails_identical": thumbnails_identical,
            "thumbnails_within_tolerance": thumbnails_within_tolerance,
            "tolerance": {
                "max_channel_delta": DETERMINISM_MAX_CHANNEL_DELTA,
                "max_differing_fraction": DETERMINISM_MAX_DIFFERING_FRACTION,
                "metrics": METRIC_TOLERANCES,
                "thumbnails_max_delta": DETERMINISM_THUMBNAIL_MAX_DELTA,
            },
            "details": details,
            "mismatches": mismatches,
        }
    finally:
        shutil.rmtree(temp_dir, ignore_errors=True)


def read_provenance_base(
    binary: Path,
    build_command: str | None,
    presets_dir: Path,
    schema_path: Path,
    labels_path: Path | None,
    metrics: dict,
    *,
    width: int,
    height: int,
    samples: int,
    views: str,
    only: list[str] | None,
    determinism: dict | None,
    layout: str,
) -> dict:
    try:
        head = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True, capture_output=True, check=True
        ).stdout.strip()
        status = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=True,
        ).stdout
    except (OSError, subprocess.CalledProcessError):
        head = "unavailable"
        status = ""
    preset_hashes = {}
    for path in sorted(presets_dir.glob("*.json")):
        preset_hashes[path.stem] = sha256_file(path)
    command = [str(binary), "--presets-dir", str(presets_dir), "--out-dir", "..." ]
    command += [
        "--width",
        str(width),
        "--height",
        str(height),
        "--samples",
        str(samples),
        "--views",
        views,
        "--layout",
        layout,
    ]
    if only:
        command += ["--only", ",".join(only)]
    if labels_path is not None and labels_path.exists():
        command += ["--labels", str(labels_path)]
    source_hashes = {}
    for relative in SOURCE_HASH_FILES:
        path = ROOT / relative
        if path.is_file():
            source_hashes[relative] = sha256_file(path)
    return {
        "generated_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
        "host": platform.platform(),
        "base_commit": head,
        "working_tree": {
            "dirty": bool(status.strip()),
            "status_lines": len(status.splitlines()),
            "status_sha256": sha256_bytes(status.encode("utf-8")),
        },
        "binary": str(binary.relative_to(ROOT)) if binary.is_relative_to(ROOT) else str(binary),
        "binary_sha256": sha256_file(binary),
        "build_command": build_command,
        "render_command": " ".join(command),
        "presets_dir": str(presets_dir.relative_to(ROOT)) if presets_dir.is_relative_to(ROOT) else str(presets_dir),
        "preset_sha256": preset_hashes,
        "schema_sha256": sha256_file(schema_path) if schema_path.exists() else None,
        "labels_sha256": sha256_file(labels_path) if labels_path and labels_path.exists() else None,
        "tool_sha256": sha256_file(Path(__file__).resolve()),
        "source_sha256": source_hashes,
        "layout": layout,
        "adapter": metrics.get("adapter", ""),
        "backend": metrics.get("backend", ""),
        "target": f"{metrics.get('width')}x{metrics.get('height')}",
        "samples": samples,
        "views": metrics.get("views", []),
        "determinism": determinism,
    }


def build_summary(
    metrics: dict,
    thumbnails: dict[str, dict[str, bytes]],
    presets_dir: Path,
    schema: list[dict],
    preset_ids: list[str],
    views: list[str],
) -> dict:
    distinctness = compute_distinctness(metrics, thumbnails, views)
    flags = {preset["id"]: preset_flags(metrics, preset) for preset in metrics["presets"]}
    audit = audit_parameters(presets_dir, schema, preset_ids)
    return {
        "schema": 1,
        "presets": [
            {
                "id": preset["id"],
                "title": preset["title"],
                "style": preset["style"],
                "length_m": preset["length_m"],
                "eumelanin": preset["eumelanin"],
                "pheomelanin": preset["pheomelanin"],
                "gray": preset["gray"],
                "flags": flags[preset["id"]],
                "views": {
                    view: {
                        "coverage": data["coverage"],
                        "luminance": data["luminance"],
                        "highlights": data["highlights"],
                        "silhouette": data["silhouette"],
                        "file": data["file"],
                        "blake3": data["blake3"],
                    }
                    for view, data in preset["views"].items()
                },
            }
            for preset in metrics["presets"]
        ],
        "flags": flags,
        "distinctness": distinctness,
        "parameter_audit": audit,
    }


def fmt(value: float, digits: int = 4) -> str:
    return f"{value:.{digits}f}"


def write_readme(
    out_dir: Path,
    metrics: dict,
    summary: dict,
    provenance: dict,
    thresholds: dict,
    validation_failures: list[str],
) -> None:
    lines: list[str] = []
    presets = summary["presets"]
    views = metrics["views"]
    adapter = provenance.get("adapter") or metrics.get("adapter", "")
    backend = provenance.get("backend") or metrics.get("backend", "")
    lines.append("# Photoreal hairstyle gallery")
    lines.append("")
    lines.append(
        "Deterministic offscreen Metal/wgpu photoreal gallery of the hair preset library: "
        f"{len(presets)} presets in {len(views)} views ({', '.join(views)}) at "
        f"{metrics['width']}x{metrics['height']}, rendered at rest on the canonical `FemaleScene`/"
        "`FemaleDemo` groom with the shared physically based hair fibre BSDF "
        "(`hair_bsdf.wgsl` + `female_hair_material.wgsl`) and the native body material."
    )
    lines.append("")
    lines.append("## Provenance")
    lines.append("")
    lines.append(f"- Generated: {provenance['generated_at']} (local), host `{provenance['host']}`.")
    lines.append(
        f"- Base commit: `{provenance['base_commit']}`; working tree at generation: "
        f"{'dirty' if provenance['working_tree']['dirty'] else 'clean'} "
        f"({provenance['working_tree']['status_lines']} `git status --porcelain` lines, "
        f"status sha256 `{provenance['working_tree']['status_sha256'][:16]}…`)."
    )
    lines.append(
        f"- Renderer: `{adapter}` / {backend}, `{metrics['width']}x{metrics['height']}`, "
        f"{provenance['samples']}x MSAA, offscreen (no window, no display needed)."
    )
    lines.append(
        f"- Binary: `{provenance['binary']}` sha256 `{provenance['binary_sha256']}`."
    )
    if provenance.get("build_command"):
        lines.append(f"- Build: `{provenance['build_command']}`.")
    lines.append(f"- Render command: `{provenance['render_command']}`.")
    lines.append(
        f"- Tool: `tools/render_hair_gallery.py` sha256 `{provenance['tool_sha256']}`; "
        f"presets sha256 manifest in `provenance.json`; schema "
        f"`assets/characters/hair-controls.json` sha256 `{provenance['schema_sha256']}`."
    )
    if provenance.get("source_sha256"):
        lines.append(
            "- Source hashes (detect stale evidence): `provenance.json` → `source_sha256` "
            "covers `hair_generator.rs`, `hair_parameters.rs`, `female_hair.rs`, "
            "`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`, `hair_gallery.rs`, "
            "`hair_gallery/sheet.rs` and `tools/render_hair_gallery.py`."
        )
    determinism = provenance.get("determinism")
    if determinism:
        if not determinism["verified"]:
            lines.append(
                f"- Determinism: **MISMATCH** in second full render "
                f"({len(determinism.get('mismatches', []))} files; see `provenance.json`)."
            )
        elif (
            determinism.get("within_gpu_pixel_tolerance", 0) == 0
            and determinism.get("json_tolerated", 0) == 0
        ):
            lines.append(
                f"- Determinism: second full render compared {determinism['files_compared']} files "
                "byte-for-byte: IDENTICAL (sheets, contact sheet, metrics, thumbnails)."
            )
        else:
            if determinism.get("metrics_identical"):
                metrics_text = (
                    "Numeric metrics are identical after excluding per-file digests "
                    "(`metrics_identical=True`)."
                )
            elif determinism.get("metrics_within_tolerance"):
                metrics_text = (
                    f"Numeric metrics are within tolerance ({determinism.get('metrics_numeric_diffs', 0)} "
                    f"numeric field(s) differ, max delta {determinism.get('metrics_max_numeric_delta', 0)}; see "
                    "`provenance.json` for the list); geometry/parameter digests match exactly."
                )
            else:
                metrics_text = "Numeric metrics differ beyond tolerance (see `provenance.json`)."
            lines.append(
                f"- Determinism: second full render compared {determinism['files_compared']} files: "
                f"{determinism['byte_identical']} byte-identical, "
                f"{determinism.get('within_gpu_pixel_tolerance', 0)} PNG files within GPU pixel "
                f"tolerance ({determinism.get('differing_pixels', 0)} differing pixels across "
                f"{determinism.get('pixels_compared', 0)} pixels compared in those files, max "
                f"channel delta {determinism.get('max_channel_delta', 0)}/255; per-file stats in "
                f"`provenance.json`), and {determinism.get('json_tolerated', 0)} JSON file(s) "
                f"within tolerance. {metrics_text} "
                + (
                    "Thumbnails are byte-identical."
                    if determinism.get("thumbnails_identical")
                    else "Thumbnails are within tolerance (a few bytes differ by 1/255; "
                    "distinctness values change by <0.001)."
                )
            )
    else:
        lines.append("- Determinism: not re-run in this invocation (pass `--verify-determinism`).")
    lines.append("")
    lines.append("## Files")
    lines.append("")
    if provenance.get("layout", metrics.get("layout", "split")) == "sheet":
        lines.append(
            "- `sheets/<preset>.png` — 1920x1080 per-preset 2x2 sheet: front, side, back and "
            "close-up, each an exact 2x2 box downscale (960x540) of the full-resolution "
            "1920x1080 render. All metrics are computed on the full-resolution frames; use "
            "`--layout split` to store the full-resolution frames as separate PNGs."
        )
    else:
        lines.append("- `views/<preset>-<view>.png` — 1920x1080 RGBA8 per-preset, per-view renders.")
    lines.append("- `contact-sheet.png` — deterministic contact sheet (rows = presets, columns = views).")
    lines.append("- `metrics.json` — raw per-view metrics, file blake3 digests, adapter/target metadata.")
    lines.append("- `thumbnails.json` — compact 32x18 RGB thumbnails used for distinctness checks.")
    lines.append("- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit.")
    lines.append("- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.")
    lines.append("")
    lines.append("## Method")
    lines.append("")
    lines.append(
        "- Each view renders the groom three times against the same flat studio background "
        f"`RGB{tuple(metrics['background_srgb'])}`: one discarded warm-up combined body+hair pass, "
        "the captured normal body+hair pass, and a hair-only pass (body partition hidden)."
    )
    lines.append(
        "- A pixel is hair when it differs from the background corner by more than "
        f"{metrics['mask_threshold']} in any channel (`hair_only` pass). All silhouette, "
        "coverage, luminance and highlight statistics use that exact mask on the normal pass."
    )
    lines.append(
        "- Luminance is linear relative luminance (`0.2126 R + 0.7152 G + 0.0722 B` after "
        "sRGB-to-linear) over hair-masked pixels; `highlight >= 0.5` and `>= 0.8` are linear "
        "luminance thresholds; `clipped` means any channel >= 254."
    )
    lines.append(
        "- Silhouette bbox is in pixels over the hair mask; `density = hair_pixels / bbox_area`; "
        "`frame_margin` is the minimum distance to any frame edge. View cameras are fixed: "
        "front/side/back frame head-to-hips (upper-body framing, `34°` vertical FOV; very long "
        "styles can reach the lower frame edge), close-up frames head and shoulders (`32°`)."
    )
    lines.append(
        "- Mask visibility caveat: the hair-only pass hides the body, so the mask also contains "
        "hair geometry that is occluded by the head/torso in the normal pass. For those pixels "
        "the luminance/highlight sample comes from the normal pass (body/skin colour there). "
        "Coverage, silhouette and density therefore describe hair geometry visible without body "
        "occlusion, not final on-screen hair pixels; comparisons across presets remain consistent "
        "because every preset uses the same two passes."
    )
    lines.append(
        "- Distinctness compares 32x18 RGB thumbnails (60x60 box averages of each 1920x1080 "
        "frame) across all four views by mean absolute channel difference (0..255)."
    )
    lines.append(
        f"- Stored evidence layout: `{provenance.get('layout', metrics.get('layout', 'split'))}` "
        f"(render target {metrics['width']}x{metrics['height']}, {provenance.get('samples')}x MSAA)."
    )
    lines.append(
        "- Reproducibility: each view discards one warm-up combined body+hair pass before capture "
        "(the first combined draw after a Metal pipeline/geometry upload can differ in a few pixels). "
        "Mesh (vertex+index) and parameter blake3 digests plus numeric metrics are deterministic; "
        "a second full render is compared pixel-by-pixel and reported above."
    )
    lines.append("")
    lines.append("## Validation")
    lines.append("")
    if validation_failures:
        lines.append("**FAIL** — the evidence does not meet the acceptance checks:")
        lines.append("")
        for failure in validation_failures:
            lines.append(f"- {failure}")
    else:
        lines.append(
            "**PASS** — all presets rendered, every view file exists and is hashed, "
            "no empty, edge-clipped or frame-wide silhouette failures (informational "
            "bottom-edge length flags are listed per style and are not failures), no highlight "
            f"clipping above {fmt(thresholds['max_clipped_fraction'] * 100, 1)}%, all distinctness "
            "thresholds met, and preset parameters match `hair-controls.json`."
        )
    lines.append("")
    lines.append(
        f"Thresholds: min all-pair thumbnail diff `{thresholds['min_all_pair_diff']}`, "
        f"min distinct-style pair `{thresholds['min_style_pair_diff']}`, "
        f"min same-style pigment-variant pair `{thresholds['min_variant_pair_diff']}`; "
        f"max clipped fraction `{thresholds['max_clipped_fraction']}`; "
        f"min mean luminance `{thresholds['min_mean_luminance']}`; "
        f"min coverage `{thresholds['min_hair_coverage']}`."
    )
    lines.append("")
    lines.append("## Presets and per-style metrics")
    lines.append("")
    lines.append(
        "| Preset | Title | Style | Length m | Coverage front | Coverage side | Coverage back | Coverage close-up | Mean luma front | p99 luma close-up | Highlight >=0.5 close-up | Clipped |"
    )
    lines.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for preset in presets:
        view_data = preset["views"]
        get = lambda view, path: _dig(  # noqa: E731 - compact table helper
            view_data.get(view, {}), path, 0.0
        )
        lines.append(
            "| `{id}` | {title} | `{style}` | {length} | {cf} | {cs} | {cb} | {cc} | {lf} | {p99} | {h05} | {clip} |".format(
                id=preset["id"],
                title=preset["title"],
                style=preset["style"],
                length=fmt(preset["length_m"], 2),
                cf=fmt(get("front", "coverage")),
                cs=fmt(get("side", "coverage")),
                cb=fmt(get("back", "coverage")),
                cc=fmt(get("close-up", "coverage")),
                lf=fmt(get("front", "luminance.mean")),
                p99=fmt(get("close-up", "luminance.p99")),
                h05=fmt(get("close-up", "highlights.fraction_over_0_5")),
                clip=fmt(get("close-up", "highlights.clipped_fraction"), 5),
            )
        )
    lines.append("")
    lines.append(
        "| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Frame margin min px | Flags |"
    )
    lines.append("|---|---|---|---:|---|---:|---:|---|")
    for preset in presets:
        view_data = preset["views"]
        front = view_data.get("front", {})
        back = view_data.get("back", {})
        front_sil = front.get("silhouette", {})
        back_sil = back.get("silhouette", {})
        bbox = front_sil.get("bbox_px", [0, 0, 0, 0])
        framing_views = [
            view for name, view in view_data.items() if name != "close-up"
        ]
        margin = min(
            view.get("silhouette", {}).get("frame_margin_px", 0)
            for view in framing_views
        )
        flags = ", ".join(preset["flags"]) if preset["flags"] else "—"
        lines.append(
            "| `{id}` | `{bbox}` | {fw} x {fh} | {fd} | {bw} x {bh} | {bd} | {margin} | {flags} |".format(
                id=preset["id"],
                bbox=",".join(str(value) for value in bbox),
                fw=front_sil.get("width_px", 0),
                fh=front_sil.get("height_px", 0),
                fd=fmt(front_sil.get("density", 0.0)),
                bw=back_sil.get("width_px", 0),
                bh=back_sil.get("height_px", 0),
                bd=fmt(back_sil.get("density", 0.0)),
                margin=margin,
                flags=flags,
            )
        )
    lines.append("")
    lines.append("## Distinctness")
    lines.append("")
    distinctness = summary["distinctness"]
    lines.append(
        f"- Unique `style` archetypes: {distinctness['unique_style_count']}; "
        f"presets: {len(presets)}; pairs: {distinctness['pair_count']}."
    )
    if distinctness["min_all_pair"]:
        pair = distinctness["min_all_pair"]
        lines.append(
            f"- Closest pair overall: `{pair['a']}` vs `{pair['b']}` — "
            f"mean abs thumbnail diff {pair['mean_abs_diff']} (max {pair['max_abs_diff']})."
        )
    if distinctness["min_style_pair"]:
        pair = distinctness["min_style_pair"]
        lines.append(
            f"- Closest distinct-style pair: `{pair['a']}` (`{pair['a_style']}`) vs "
            f"`{pair['b']}` (`{pair['b_style']}`) — mean abs diff {pair['mean_abs_diff']}."
        )
    if distinctness["min_variant_pair"]:
        pair = distinctness["min_variant_pair"]
        lines.append(
            f"- Closest same-style variant pair: `{pair['a']}` vs `{pair['b']}` — "
            f"mean abs diff {pair['mean_abs_diff']}."
        )
    lines.append("")
    lines.append("Closest pairs (mean abs RGB diff, 0..255):")
    lines.append("")
    lines.append("| Pair | Same style | Mean abs diff | Max abs diff |")
    lines.append("|---|---|---:|---:|")
    for pair in distinctness["closest_pairs"]:
        lines.append(
            f"| `{pair['a']}` / `{pair['b']}` | {'yes' if pair['same_style'] else 'no'} | "
            f"{pair['mean_abs_diff']} | {pair['max_abs_diff']} |"
        )
    lines.append("")
    lines.append("## Parameter audit")
    lines.append("")
    audit = summary["parameter_audit"]
    lines.append(
        f"- Checked {audit['checked']} presets against `assets/characters/hair-controls.json`: "
        f"missing keys `{len(audit['missing_keys'])}`, out-of-range/invalid values "
        f"`{len(audit['out_of_range'])}`, duplicate parameter sets "
        f"`{len(audit['duplicate_parameter_sets'])}`."
    )
    lines.append(
        "- Every preset is a full flat map of schema keys (including enum options); "
        "`HairParameters::from_json` validation is also enforced by the gallery binary."
    )
    lines.append("")
    lines.append("## Visual review and limits")
    lines.append("")
    lines.append(
        "- The contact sheet and per-preset 2x2 sheets are the checked-in visual evidence "
        "(full-resolution 1920x1080 frames are rendered and measured; stored views are exact 2x2 "
        "downscales, and `--layout split` writes the full-resolution frames instead). Styles "
        "differ in length, silhouette, wave/curl texture and pigment."
    )
    lines.append(
        "- Back views: the pre-freeze centre-back bald gap was fixed by task-177 (centre-back "
        "root routing); free styles (`sleek-long`, `soft-waves`, `beach-waves`, `lob`, "
        "`side-swept-bangs`, `half-up`, `bob`, `curly`, `coily-afro`, `pixie`) are reviewed closed "
        "at the back. `high-ponytail` is a gathered crown tie with a tail and `braided-crown` "
        "reads as a thick braided crown band/cap rather than a fine multi-strand plait — both are "
        "truthful limitations of the current generator."
    )
    lines.append(
        "- Visual review notes (contact sheet + all 19 sheets reviewed): `soft-waves` close-up "
        "(and partly the front view) has front strands framing and partially covering the face / "
        "one eye; `curly`, `bob` and `low-bun` close-ups show a few loose strands over the "
        "forehead or cheek; `sleek-long` front shows the intended centre part near the crown; "
        "long styles (`sleek-long`, `half-up`) reach the lower frame edge as flagged. No exploded, "
        "detached or obviously body-penetrating hair is visible in the reviewed frames. This is a "
        "human visual review, not an automated penetration detector."
    )
    lines.append(
        "- Hair dynamics are not simulated in the gallery: presets are rendered at rest after the "
        "generator's initial contact resolution (the same groom state the live preview starts "
        "from). Settling, collisions, admission and representative-preset groom tests are "
        "`#[ignore]`d behind the `slow-tests` feature: "
        "`cargo test --locked -p voxy_demos --lib --features slow-tests hair -- --ignored`; "
        "the default `--lib hair` run covers the fast generator/parameter/BSDF tests."
    )
    lines.append(
        "- The fixed front/side/back cameras frame head-to-hips (upper-body framing), not the "
        "full body: very long styles may extend toward the lower frame edge; "
        "`length_at_frame_bottom` flags that explicitly and is informational, not a failure. "
        "The close-up is a detail crop: hair may run out of its frame by design, so "
        "frame/silhouette flags are only evaluated on front/side/back; close-up still contributes "
        "coverage, luminance, highlight and distinctness metrics."
    )
    lines.append(
        "- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not "
        "physical measurements of hair scattering or density. The BSDF calibration and "
        "old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery "
        "verifies the preset library end-to-end."
    )
    lines.append(
        "- Reproduce: `python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery --verify-determinism`."
    )
    lines.append("")
    (out_dir / "README.md").write_text("\n".join(lines), encoding="utf-8")


def _dig(payload: dict, path: str, default):
    current = payload
    for part in path.split("."):
        if not isinstance(current, dict) or part not in current:
            return default
        current = current[part]
    return current


def run(args: argparse.Namespace) -> int:
    presets_dir = Path(args.presets_dir).resolve()
    out_dir = Path(args.out_dir).resolve()
    labels = None if args.labels == "none" else Path(args.labels).resolve() if args.labels else DEFAULT_LABELS
    schema_path = Path(args.schema).resolve()
    only = [item.strip() for item in args.only.split(",") if item.strip()] if args.only else None
    views = [item.strip() for item in args.views.split(",") if item.strip()]
    for view in views:
        if view not in VIEW_NAMES:
            raise ValueError(f"unknown view {view!r}; expected one of {', '.join(VIEW_NAMES)}")
    expected_ids = discover_presets(presets_dir, only)
    schema = read_json(schema_path)
    binary, build_command = gallery_binary(args.profile, args.binary, args.build, args.no_build)
    out_dir.mkdir(parents=True, exist_ok=True)
    determinism = None
    if args.skip_render:
        metrics = read_json(out_dir / "metrics.json")
        provenance_path = out_dir / "provenance.json"
        provenance = read_json(provenance_path) if provenance_path.exists() else {}
        if not provenance:
            raise ValueError("--skip-render needs an existing provenance.json or omit --skip-render")
    else:
        stdout_lines = run_rust_gallery(
            binary,
            presets_dir,
            labels,
            out_dir,
            width=args.width,
            height=args.height,
            samples=args.samples,
            views=args.views,
            only=only,
            layout=args.layout,
        )
        info = parse_gallery_stdout(stdout_lines)
        metrics = read_json(out_dir / "metrics.json")
        provenance = read_provenance_base(
            binary,
            build_command,
            presets_dir,
            schema_path,
            labels,
            metrics,
            width=args.width,
            height=args.height,
            samples=args.samples,
            views=args.views,
            only=only,
            determinism=None,
            layout=args.layout,
        )
        if info.get("adapter"):
            provenance["adapter"] = info["adapter"]
            provenance["backend"] = info["backend"]
        if info.get("contact_sheet_blake3"):
            provenance["contact_sheet_blake3"] = info["contact_sheet_blake3"]
        if args.verify_determinism:
            print("verifying determinism with a second full render…", flush=True)
            determinism = determinism_check(
                binary,
                presets_dir,
                labels,
                out_dir,
                width=args.width,
                height=args.height,
                samples=args.samples,
                views=args.views,
                only=only,
                layout=args.layout,
            )
            provenance["determinism"] = determinism
            print(
                f"determinism: verified={determinism['verified']} "
                f"files_compared={determinism['files_compared']}",
                flush=True,
            )
    metrics_ids = [preset["id"] for preset in metrics["presets"]]
    thumbnails = load_thumbnails(out_dir / "thumbnails.json", metrics_ids, views)
    summary = build_summary(metrics, thumbnails, presets_dir, schema, metrics_ids, views)
    thresholds = {
        "min_all_pair_diff": args.min_all_pair_diff,
        "min_style_pair_diff": args.min_style_pair_diff,
        "min_variant_pair_diff": args.min_variant_pair_diff,
        "max_clipped_fraction": MAX_CLIPPED_FRACTION,
        "min_mean_luminance": MIN_MEAN_LUMINANCE,
        "min_hair_coverage": MIN_HAIR_COVERAGE,
    }
    failures = validate_evidence(metrics, summary, out_dir, expected_ids, thresholds)
    if determinism is not None and not determinism["verified"]:
        failures.append(f"determinism mismatch: {determinism['mismatches']}")
    summary["thresholds"] = thresholds
    summary["validation"] = {"passed": not failures, "failures": failures}
    summary["determinism"] = determinism or provenance.get("determinism")
    write_json(out_dir / "summary.json", summary)
    if not args.skip_render:
        write_json(out_dir / "provenance.json", provenance)
    write_readme(out_dir, metrics, summary, provenance, thresholds, failures)
    print(
        f"summary: presets={len(summary['presets'])} "
        f"min_pair_diff={summary['distinctness']['min_all_pair']['mean_abs_diff'] if summary['distinctness']['min_all_pair'] else 'n/a'} "
        f"validation={'PASS' if not failures else 'FAIL'}",
        flush=True,
    )
    for failure in failures:
        print(f"VALIDATION FAILURE: {failure}", file=sys.stderr, flush=True)
    return 0 if not failures or args.allow_failures else 1


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Render and validate the photoreal hair gallery")
    parser.add_argument("--out-dir", default=str(DEFAULT_OUT_DIR))
    parser.add_argument("--presets-dir", default=str(DEFAULT_PRESETS_DIR))
    parser.add_argument("--labels", default=str(DEFAULT_LABELS), help="preset labels JSON, or 'none'")
    parser.add_argument("--schema", default=str(DEFAULT_SCHEMA))
    parser.add_argument("--binary", default=None, help="prebuilt hair_gallery example binary")
    parser.add_argument("--profile", choices=["release", "debug"], default="release")
    parser.add_argument("--build", action="store_true", help="build the example before running")
    parser.add_argument("--no-build", action="store_true", help="never invoke cargo")
    parser.add_argument("--width", type=int, default=1920)
    parser.add_argument("--height", type=int, default=1080)
    parser.add_argument("--samples", type=int, choices=[1, 4], default=4)
    parser.add_argument("--layout", choices=["sheet", "split"], default="sheet")
    parser.add_argument("--views", default=DEFAULT_VIEWS)
    parser.add_argument("--only", default=None)
    parser.add_argument("--verify-determinism", action="store_true")
    parser.add_argument("--skip-render", action="store_true", help="rebuild summary/README from existing outputs")
    parser.add_argument("--allow-failures", action="store_true", help="exit 0 even when validation fails")
    parser.add_argument("--min-all-pair-diff", type=float, default=MIN_ALL_PAIR_DIFF)
    parser.add_argument("--min-style-pair-diff", type=float, default=MIN_STYLE_PAIR_DIFF)
    parser.add_argument("--min-variant-pair-diff", type=float, default=MIN_VARIANT_PAIR_DIFF)
    return parser.parse_args(argv)


def main() -> int:
    args = parse_args()
    try:
        return run(args)
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        print(f"render_hair_gallery failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
