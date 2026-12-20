"""PNG/metric comparison and determinism checks for the hair gallery tool.

Split out of ``render_hair_gallery.py`` for readability and single
responsibility: the orchestrator handles CLI/build/rendering/README, while this
module handles PNG decoding, pixel/metric tolerances and second-run comparison.
Python tooling is not covered by the Rust 1500-line file budget (that gate is
for engine/Rust modules); this split is about maintainability, not a line cap.
Pure standard-library Python; the gallery binary is invoked through the
``run_gallery`` callback supplied by the orchestrator.
"""
from __future__ import annotations

import json
import shutil
import struct
import tempfile
import zlib
from pathlib import Path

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
    if key == "bbox_px":
        return 8.0
    if key in ("bbox_normalized", "centroid_normalized"):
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
    first_payload = json.loads(first.read_text(encoding="utf-8"))
    second_payload = json.loads(second.read_text(encoding="utf-8"))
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
        return compare_thumbnail_payloads(first_payload, second_payload)
    equal = first_payload == second_payload
    return {"within_tolerance": equal, "kind": name}


def compare_thumbnail_payloads(first_payload, second_payload) -> dict:
    """Compares 32x18 thumbnail maps; a handful of 1/255 bytes may jitter."""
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


def compare_filtered_metrics(first_payload: dict, second_payload: dict, subset: list[str]) -> dict:
    """Compares metrics with presets filtered to a determinism sample."""
    wanted = set(subset)

    def filtered(payload: dict) -> dict:
        result = {key: value for key, value in payload.items() if key != "presets"}
        result["presets"] = [preset for preset in payload["presets"] if preset["id"] in wanted]
        return result

    comparison = compare_metrics_payloads(filtered(first_payload), filtered(second_payload))
    numeric = comparison["numeric_diffs"]
    beyond = comparison["beyond_tolerance"]
    return {
        "within_tolerance": not beyond,
        "numeric_identical": not numeric and not beyond,
        "numeric_diffs": len(numeric),
        "max_numeric_delta": round(comparison["max_numeric_delta"], 6),
        "details": numeric[:20] + beyond[:20],
        "kind": "metrics",
        "filtered_to": subset,
    }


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
    mode: str = "both",
    framing: str = "auto",
    dynamics_ticks: int = 24,
    dynamics_dt: float = 1.0 / 120.0,
    dynamics_mode: str = "motion",
    motion_start: float = 1.8,
    motion_duration: float = 1.0,
    motion_phases: str = "0.2,0.5,0.8,1.0",
    motion_profiles: str = "relaxed",
    motion_image_profiles: str | None = None,
    motion_strips: bool = True,
    subset: list[str] | None = None,
    run_gallery=None,
) -> dict:
    temp_dir = Path(tempfile.mkdtemp(prefix="hair-gallery-determinism-"))
    try:
        run_gallery(
            binary,
            presets_dir,
            labels,
            temp_dir,
            width=width,
            height=height,
            samples=samples,
            views=views,
            only=subset if subset is not None else only,
            layout=layout,
            mode=mode,
            framing=framing,
            dynamics_ticks=dynamics_ticks,
            dynamics_dt=dynamics_dt,
            dynamics_mode=dynamics_mode,
            motion_start=motion_start,
            motion_duration=motion_duration,
            motion_phases=motion_phases,
            motion_profiles=motion_profiles,
            motion_image_profiles=motion_image_profiles,
            motion_strips=motion_strips,
        )
        subset_set = set(subset) if subset is not None else None
        image_profiles = [
            item.strip()
            for item in (motion_image_profiles or motion_profiles).split(",")
            if item.strip()
        ]
        global_pngs = {"contact-sheet.png", "dynamics/contact-sheet.png"} | {
            f"motion/{profile}/contact-sheet.png" for profile in image_profiles
        }
        # Global contact sheets are compositions of per-preset rows; a subset
        # re-render never redraws them, so report them as skipped even though
        # the subset temp dir does not contain them.
        skipped: list[str] = sorted(global_pngs) if subset_set is not None else []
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
            if subset_set is not None:
                if relative in global_pngs:
                    if relative not in skipped:
                        skipped.append(relative)
                    continue
                if relative.startswith("sheets/"):
                    if Path(relative).stem not in subset_set:
                        skipped.append(relative)
                        continue
                if "/strips/" in relative and relative.startswith("motion/"):
                    if Path(relative).stem not in subset_set:
                        skipped.append(relative)
                        continue
                if relative == "metrics.json":
                    first_stats = compare_filtered_metrics(
                        json.loads(first.read_text(encoding="utf-8")),
                        json.loads(second.read_text(encoding="utf-8")),
                        subset,
                    )
                    files_compared += 1
                    details.append({"file": relative, **first_stats})
                    metrics_identical = bool(first_stats.get("numeric_identical", False))
                    metrics_within_tolerance = bool(first_stats["within_tolerance"])
                    metrics_numeric_diffs = int(first_stats.get("numeric_diffs", 0))
                    metrics_max_delta = float(first_stats.get("max_numeric_delta", 0.0))
                    if not first_stats["within_tolerance"]:
                        mismatches.append(
                            {"file": relative, "reason": "JSON output differs beyond tolerance"}
                        )
                    continue
                if relative == "thumbnails.json":
                    first_thumbnails = json.loads(first.read_text(encoding="utf-8"))
                    second_thumbnails = json.loads(second.read_text(encoding="utf-8"))
                    first_stats = compare_thumbnail_payloads(
                        {k: v for k, v in first_thumbnails.items() if k in subset_set},
                        {k: v for k, v in second_thumbnails.items() if k in subset_set},
                    )
                    files_compared += 1
                    details.append({"file": relative, **first_stats})
                    thumbnails_identical = bool(first_stats.get("byte_identical", False))
                    thumbnails_within_tolerance = bool(first_stats["within_tolerance"])
                    if first_stats["within_tolerance"]:
                        if first_stats.get("byte_identical"):
                            byte_identical += 1
                        else:
                            json_tolerated += 1
                    else:
                        mismatches.append(
                            {"file": relative, "reason": "JSON output differs beyond tolerance"}
                        )
                    continue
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
                if "/strips/" in relative and relative.startswith("motion/"):
                    # Motion strips are 240x135 downscales of body+hair frames.
                    # Sub-pixel solver/GPU jitter on body and hair edges moves
                    # block averages by 1-2 levels across up to ~2% of pixels;
                    # per-preset rest sheets use the strict full-resolution rule.
                    allowed = max(
                        DETERMINISM_MIN_DIFFERING_PIXELS,
                        int(stats.get("pixels_compared", 0) * 0.02),
                    )
                    stats = {
                        **stats,
                        "allowed_differing_pixels": allowed,
                        "within_tolerance": stats.get("max_channel_delta", 0) <= 8
                        and stats.get("differing_pixels", 0) <= allowed,
                    }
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
            "scope": "subset" if subset is not None else "full",
            "subset": subset,
            "skipped_global_files": sorted(set(skipped)),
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
                "motion_strips_max_differing_fraction": 0.02,
                "motion_strips_max_channel_delta": 8,
                "metrics": METRIC_TOLERANCES,
                "thumbnails_max_delta": DETERMINISM_THUMBNAIL_MAX_DELTA,
            },
            "details": details,
            "mismatches": mismatches,
        }
    finally:
        shutil.rmtree(temp_dir, ignore_errors=True)


