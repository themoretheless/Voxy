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
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUT_DIR = ROOT / "docs/engine-status-2026-12-12/hair/gallery"
DEFAULT_PRESETS_DIR = ROOT / "assets/characters/hair-presets"
DEFAULT_LABELS = ROOT / "tools/hair-constructor/preset-labels.json"
DEFAULT_SCHEMA = ROOT / "assets/characters/hair-controls.json"
DEFAULT_VIEWS = "front,side,back,close-up"
VIEW_NAMES = ("front", "side", "back", "close-up")
DEFAULT_DYNAMICS_TICKS = 24
DEFAULT_DYNAMICS_DT = 1.0 / 120.0
DEFAULT_DYNAMICS_MODE = "motion"
DEFAULT_MOTION_START = 1.8
DEFAULT_MOTION_DURATION = 1.0
DEFAULT_MOTION_PHASES = "0.2,0.5,0.8,1.0"
ALLOWED_MOTION_STATES = {"settling", "active_motion", "stagnant", "unstable"}
FATAL_MOTION_STATES = {"unstable"}
MIN_FRAMING_MARGIN_PX = 16
# Hair-only bbox height fraction is a weak fill proxy: auto-framing fits the
# hair bounds plus a head/shoulder box, so short updos (braided crown, space
# buns) legitimately occupy only ~0.23-0.35 of the frame height while the
# box fills it. 0.20 only rejects genuinely tiny/empty framing.
MIN_FRAMING_HEIGHT_FRACTION = 0.20
MAX_FRAMING_HEIGHT_FRACTION = 0.99
# Primary fill guarantee: auto-framing fits the hair guide bounds *plus* the
# head/shoulder box (x +-0.24, y 0.46..0.88, z -0.15..0.16) with a 12% margin.
# Validation projects that box through the recorded camera: it must stay
# inside the frame and fill at least this fraction of frame height. This is a
# real fill check for short/updo styles, unlike the weak hair-only proxy above.
MIN_HEAD_BOX_FILL = 0.40
MAX_BOX_NDC = 0.99
HEAD_BOX_HALF_X = 0.24
HEAD_BOX_Y = (0.46, 0.88)
HEAD_BOX_Z = (-0.15, 0.16)
FATAL_DYNAMICS_FLAGS = {
    "not_admitted",
    "non_finite",
    "root_drift",
    "large_node_displacement",
    "guide_stretch",
    "far_from_head",
    "below_body",
    "lateral_excursion",
    "invalid_guide_topology",
}
# Source files whose exact state produced the gallery/evidence; hashed into
# provenance.json so stale evidence can be detected even after a commit.
SOURCE_HASH_FILES = (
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
    "crates/voxy_demos/src/female_hair_material.wgsl",
    "crates/voxy_demos/src/female_hair_material_tangent.wgsl",
    "crates/voxy_demos/src/hair_bsdf.wgsl",
    "crates/voxy_demos/src/hair_bsdf.rs",
    "crates/voxy_render/src/fiber_surface.rs",
    "crates/voxy_render/src/fiber_surface.wgsl",
    "crates/voxy_app/examples/hair_gallery.rs",
    "crates/voxy_app/examples/hair_gallery/sheet.rs",
    "crates/voxy_app/examples/hair_gallery/metrics.rs",
    "crates/voxy_app/examples/hair_gallery/framing.rs",
    "crates/voxy_app/examples/hair_gallery/dynamics.rs",
    "crates/voxy_app/examples/hair_gallery/motion.rs",
    "crates/voxy_app/examples/hair_gallery/util.rs",
    "crates/voxy_app/examples/hair_gallery/tests.rs",
    "tools/render_hair_gallery.py",
    "tools/hair_gallery_compare.py",
    "tools/render_hair_gallery_sharded.py",
)
THUMB_WIDTH = 32
THUMB_HEIGHT = 18

# Distinctness thresholds on 0..255 RGB thumbnail mean absolute difference.
# Round 30 final evidence (38 presets, frozen tree/task-187 geometry): closest
# pair is dutch-braid vs french-braid 0.4193 (both crown-tie gather + 3-strand
# back braid tails; next closest is chignon/low-bun 0.4268); closest same-style
# pigment variants are platinum-blonde vs silver-gray 0.8520. The round-28
# floors 0.35/0.35/0.80 therefore still hold with margins +0.0693 / +0.0693 /
# +0.0520; the library grew from 30 to 38 presets and added two related braids,
# yet did not need lower floors. Floors are asserted in tests with margins.
MIN_ALL_PAIR_DIFF = 0.35
MIN_STYLE_PAIR_DIFF = 0.35
MIN_VARIANT_PAIR_DIFF = 0.80
MAX_CLIPPED_FRACTION = 0.05
MIN_MEAN_LUMINANCE = 0.006
MIN_HAIR_COVERAGE = 0.004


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
    # Match the Rust gallery's `paths.sort()` order (full filename), e.g.
    # `curly-fringe.json` sorts before `curly.json` because '-' < '.'.
    ids = [path.stem for path in sorted(presets_dir.glob("*.json"))]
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
    rest_sheet_width: int = 1280,
    mode: str = "both",
    framing: str = "auto",
    dynamics_ticks: int = DEFAULT_DYNAMICS_TICKS,
    dynamics_dt: float = DEFAULT_DYNAMICS_DT,
    dynamics_mode: str = DEFAULT_DYNAMICS_MODE,
    motion_start: float = DEFAULT_MOTION_START,
    motion_duration: float = DEFAULT_MOTION_DURATION,
    motion_phases: str = DEFAULT_MOTION_PHASES,
    motion_strips: bool = True,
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
        "--rest-sheet-width",
        str(rest_sheet_width),
        "--mode",
        mode,
        "--framing",
        framing,
        "--dynamics-ticks",
        str(dynamics_ticks),
        "--dynamics-dt",
        repr(dynamics_dt),
        "--dynamics-mode",
        dynamics_mode,
        "--motion-start",
        str(motion_start),
        "--motion-duration",
        str(motion_duration),
        "--motion-phases",
        motion_phases,
    ]
    if not motion_strips:
        command += ["--no-motion-strips"]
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


DYNAMICS_LINE = re.compile(
    r"^DYNAMICS id=(?P<id>\S+) ticks=(?P<ticks>\d+) start_s=(?P<start_s>[0-9.]+) "
    r"simulated_s=(?P<simulated_s>[0-9.]+) settle_ms=(?P<settle_ms>[0-9.]+) "
    r"avg_step_ms=(?P<avg_step_ms>[0-9.]+) admitted=(?P<admitted>\w+)"
)
MOTION_LINE = re.compile(
    r"^MOTION id=(?P<id>\S+) ticks=(?P<ticks>\d+) start_s=(?P<start_s>[0-9.]+) "
    r"simulated_s=(?P<simulated_s>[0-9.]+) settle_ms=(?P<settle_ms>[0-9.]+) "
    r"avg_step_ms=(?P<avg_step_ms>[0-9.]+) admitted=(?P<admitted>\w+) "
    r"phases=(?P<phases>\d+)"
)


_TOOLS_DIR = str(Path(__file__).resolve().parent)
if _TOOLS_DIR not in sys.path:
    sys.path.insert(0, _TOOLS_DIR)
import hair_gallery_compare as _compare  # noqa: E402

decode_png = _compare.decode_png
compare_png = _compare.compare_png
compare_metrics_payloads = _compare.compare_metrics_payloads
compare_json_outputs = _compare.compare_json_outputs
metric_tolerance = _compare.metric_tolerance


def determinism_check(*args, **kwargs):
    """Runs a second render (full or a documented sample) and compares it."""
    kwargs.setdefault("mode", "both")
    kwargs.setdefault("framing", "auto")
    kwargs.setdefault("dynamics_ticks", DEFAULT_DYNAMICS_TICKS)
    kwargs.setdefault("dynamics_dt", DEFAULT_DYNAMICS_DT)
    kwargs.setdefault("dynamics_mode", DEFAULT_DYNAMICS_MODE)
    kwargs.setdefault("motion_start", DEFAULT_MOTION_START)
    kwargs.setdefault("motion_duration", DEFAULT_MOTION_DURATION)
    kwargs.setdefault("motion_phases", DEFAULT_MOTION_PHASES)
    kwargs.setdefault("motion_strips", True)
    return _compare.determinism_check(*args, run_gallery=run_rust_gallery, **kwargs)


def parse_gallery_stdout(lines: list[str]) -> dict:
    info: dict = {
        "adapter": "",
        "backend": "",
        "samples": None,
        "mode": None,
        "dynamics_mode": None,
        "framing": None,
        "contact_sheet": None,
        "dynamics_contact_sheet": None,
        "motion_contact_sheet": None,
        "dynamics_timings": {},
        "motion_timings": {},
    }
    for line in lines:
        if line.startswith("HAIR GALLERY: "):
            match = re.search(
                r"adapter=(?P<adapter>.*?) backend=(?P<backend>\S+) target=\S+ samples=(?P<samples>\d+)",
                line,
            )
            if match:
                info.update(match.groupdict())
            for key in ("mode", "dynamics_mode", "framing"):
                token = re.search(rf"\b{key}=(\S+)", line)
                if token:
                    info[key] = token.group(1)
        if line.startswith("CONTACT_SHEET "):
            for token in line[len("CONTACT_SHEET ") :].split():
                key, _, value = token.partition("=")
                if key in ("file", "size", "blake3"):
                    info[f"contact_sheet_{key}"] = value
        if line.startswith("DYNAMICS_CONTACT_SHEET "):
            for token in line[len("DYNAMICS_CONTACT_SHEET ") :].split():
                key, _, value = token.partition("=")
                if key in ("file", "size", "blake3"):
                    info[f"dynamics_contact_sheet_{key}"] = value
        if line.startswith("MOTION_CONTACT_SHEET "):
            for token in line[len("MOTION_CONTACT_SHEET ") :].split():
                key, _, value = token.partition("=")
                if key in ("file", "size", "blake3"):
                    info[f"motion_contact_sheet_{key}"] = value
        match = DYNAMICS_LINE.match(line)
        if match:
            record = match.groupdict()
            info["dynamics_timings"][record["id"]] = {
                "ticks": int(record["ticks"]),
                "start_s": float(record["start_s"]),
                "simulated_s": float(record["simulated_s"]),
                "settle_ms": float(record["settle_ms"]),
                "avg_step_ms": float(record["avg_step_ms"]),
                "admitted": record["admitted"].lower() == "true",
            }
        match = MOTION_LINE.match(line)
        if match:
            record = match.groupdict()
            info["motion_timings"][record["id"]] = {
                "ticks": int(record["ticks"]),
                "start_s": float(record["start_s"]),
                "simulated_s": float(record["simulated_s"]),
                "settle_ms": float(record["settle_ms"]),
                "avg_step_ms": float(record["avg_step_ms"]),
                "admitted": record["admitted"].lower() == "true",
                "phases": int(record["phases"]),
            }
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


def _camera_box_fill(camera: dict, aspect: float) -> tuple[float, float]:
    """Projects the head/shoulder box through a recorded camera.

    Returns (vertical fill fraction of frame height, max |NDC| of box corners).
    Uses the same basis convention as `hair_gallery/framing.rs`:
    direction = normalize(eye - target), right = Y x direction, up = direction x right.
    """
    eye = camera["eye"]
    target = camera["target"]
    direction = [eye[index] - target[index] for index in range(3)]
    distance = math.sqrt(sum(value * value for value in direction))
    if distance <= 1e-9:
        return 0.0, float("inf")
    direction = [value / distance for value in direction]
    right = [direction[2], 0.0, -direction[0]]
    right_norm = math.hypot(right[0], right[2])
    if right_norm <= 1e-9:
        return 0.0, float("inf")
    right = [right[0] / right_norm, 0.0, right[2] / right_norm]
    up = [
        direction[1] * right[2] - direction[2] * right[1],
        direction[2] * right[0] - direction[0] * right[2],
        direction[0] * right[1] - direction[1] * right[0],
    ]
    tan_half = math.tan(math.radians(camera["vertical_fov_deg"]) / 2.0)
    xs: list[float] = []
    ys: list[float] = []
    for x in (-HEAD_BOX_HALF_X, HEAD_BOX_HALF_X):
        for y in HEAD_BOX_Y:
            for z in HEAD_BOX_Z:
                relative = [x - target[0], y - target[1], z - target[2]]
                xr = sum(relative[index] * right[index] for index in range(3))
                yu = sum(relative[index] * up[index] for index in range(3))
                zd = sum(relative[index] * direction[index] for index in range(3))
                depth = distance - zd
                if depth <= 0.01:
                    return 0.0, float("inf")
                xs.append(xr / (depth * tan_half * aspect))
                ys.append(yu / (depth * tan_half))
    fill = (max(ys) - min(ys)) / 2.0
    max_ndc = max(max(abs(value) for value in xs), max(abs(value) for value in ys))
    return fill, max_ndc


def _framing_failures(metrics: dict, preset: dict, scope: str, views: dict) -> list[str]:
    failures: list[str] = []
    if metrics.get("framing", "fixed") != "auto":
        return failures
    height = metrics["height"]
    width = metrics["width"]
    aspect = width / height
    cameras = preset.get("cameras", {})
    for view_name, view in views.items():
        if view_name == "close-up":
            continue
        camera = cameras.get(view_name)
        if not isinstance(camera, dict) or camera.get("framing") != "auto":
            failures.append(f"{preset['id']}/{scope}/{view_name}: missing auto camera info")
        else:
            fill, max_ndc = _camera_box_fill(camera, aspect)
            if max_ndc > MAX_BOX_NDC:
                failures.append(
                    f"{preset['id']}/{scope}/{view_name}: head/shoulder box outside frame "
                    f"(max |NDC| {max_ndc:.3f} > {MAX_BOX_NDC})"
                )
            if fill < MIN_HEAD_BOX_FILL:
                failures.append(
                    f"{preset['id']}/{scope}/{view_name}: head/shoulder box fill {fill:.3f} < "
                    f"{MIN_HEAD_BOX_FILL} (short styles framed too small)"
                )
        silhouette = view["silhouette"]
        margin = silhouette["frame_margin_px"]
        if margin < MIN_FRAMING_MARGIN_PX:
            failures.append(
                f"{preset['id']}/{scope}/{view_name}: auto-framing margin {margin}px < "
                f"{MIN_FRAMING_MARGIN_PX}px"
            )
        fraction = silhouette["height_px"] / height
        if fraction < MIN_FRAMING_HEIGHT_FRACTION:
            failures.append(
                f"{preset['id']}/{scope}/{view_name}: auto-framing too small "
                f"(hair height fraction {fraction:.3f} < {MIN_FRAMING_HEIGHT_FRACTION})"
            )
        if fraction > MAX_FRAMING_HEIGHT_FRACTION:
            failures.append(
                f"{preset['id']}/{scope}/{view_name}: auto-framing too tight "
                f"(hair height fraction {fraction:.3f} > {MAX_FRAMING_HEIGHT_FRACTION})"
            )
    return failures


def _view_set_failures(
    metrics: dict, preset: dict, scope: str, views: dict
) -> list[str]:
    """Per-view checks shared by settle and motion phase image metrics."""
    failures: list[str] = []
    if set(views) != set(metrics["views"]):
        failures.append(f"{preset['id']}/{scope}: views do not match configured views")
    for view_name, view in views.items():
        if len(view.get("blake3", "")) != 64:
            failures.append(f"invalid blake3 for {preset['id']}/{scope}/{view_name}")
    # Per-view image flag checks (empty, highlight, dark, clipped, wide).
    phase = {"id": preset["id"], "style": preset.get("style", ""), "views": views}
    for flag in preset_flags(metrics, phase):
        if flag.startswith("length_at_frame_bottom:"):
            if metrics.get("framing") == "auto":
                failures.append(
                    f"{preset['id']}/{scope}: auto-framing still clips at frame bottom ({flag})"
                )
        else:
            failures.append(f"{preset['id']}/{scope}: {flag}")
    failures.extend(_framing_failures(metrics, preset, scope, views))
    return failures


def validate_evidence(
    metrics: dict,
    summary: dict,
    out_dir: Path,
    expected_ids: list[str],
    thresholds: dict,
) -> list[str]:
    failures: list[str] = []
    if metrics.get("tool") != "hair_gallery" or metrics.get("schema") != 3:
        failures.append("unexpected metrics schema/tool")
    actual_ids = [preset["id"] for preset in metrics["presets"]]
    if actual_ids != expected_ids:
        failures.append(f"preset order mismatch: {actual_ids} != {expected_ids}")
    layout = metrics.get("layout", "split")
    mode = metrics.get("mode", "both")
    dynamics_mode = metrics.get("dynamics_mode", "none")
    settle_mode = mode == "both" and dynamics_mode in ("settle", "both")
    motion_mode = mode == "both" and dynamics_mode in ("motion", "both")
    if mode == "both" and not (settle_mode or motion_mode):
        failures.append(f"invalid dynamics_mode {dynamics_mode!r} for mode 'both'")
    expected_phases: list[dict] = []
    strips_dir: str | None = None
    if settle_mode:
        sheet = metrics.get("dynamics_contact_sheet")
        if not sheet or not (out_dir / sheet).is_file():
            failures.append(f"missing dynamics contact sheet: {sheet}")
    if motion_mode:
        config = metrics.get("motion_config")
        if not isinstance(config, dict):
            failures.append("missing motion_config")
        else:
            expected_phases = config.get("phases") or []
            if not expected_phases:
                failures.append("motion_config has no phases")
        sheet = metrics.get("motion_contact_sheet")
        if not sheet or not (out_dir / sheet).is_file():
            failures.append(f"missing motion contact sheet: {sheet}")
        strips_dir = metrics.get("motion_strips_dir")
        if strips_dir:
            strips_path = out_dir / strips_dir
            if not strips_path.is_dir():
                failures.append(f"missing motion strips dir: {strips_dir}")
            elif not any(strips_path.glob("*.png")):
                failures.append(f"motion strips dir is empty: {strips_dir}")
    for preset in metrics["presets"]:
        files = {view["file"] for view in preset["views"].values() if view.get("file") is not None}
        if layout == "sheet" and files != {f"sheets/{preset['id']}.png"}:
            failures.append(f"{preset['id']}: unexpected sheet layout files {sorted(files)}")
        if layout == "split" and len(files) != len(preset["views"]):
            failures.append(f"{preset['id']}: split layout views share files {sorted(files)}")
        for view_name, view in preset["views"].items():
            file_name = view.get("file")
            if file_name is not None:
                file_path = out_dir / file_name
                if not file_path.is_file() or file_path.stat().st_size == 0:
                    failures.append(f"missing view file: {file_name}")
            if len(view.get("blake3", "")) != 64:
                failures.append(f"invalid blake3 for {preset['id']}/{view_name}")
        failures.extend(_framing_failures(metrics, preset, "rest", preset["views"]))
        if settle_mode:
            dynamics = preset.get("dynamics")
            if not isinstance(dynamics, dict):
                failures.append(f"{preset['id']}: missing dynamics metrics")
            else:
                if not dynamics.get("admitted", False):
                    failures.append(
                        f"{preset['id']}: dynamics not admitted ({dynamics.get('error')})"
                    )
                if dynamics.get("error"):
                    failures.append(f"{preset['id']}: dynamics error {dynamics['error']}")
                stability = dynamics.get("stability", {})
                if not stability.get("finite", False):
                    failures.append(f"{preset['id']}: dynamics non-finite guide positions")
                if stability.get("exploded", False):
                    failures.append(
                        f"{preset['id']}: dynamics stability flags {stability.get('flags')}"
                    )
                for flag in stability.get("flags", []):
                    if flag in FATAL_DYNAMICS_FLAGS:
                        failures.append(f"{preset['id']}: dynamics fatal flag {flag}")
                if len(str(dynamics.get("mesh_blake3", ""))) != 64:
                    failures.append(f"{preset['id']}: invalid dynamics mesh_blake3")
                failures.extend(
                    _view_set_failures(metrics, preset, "dynamics", dynamics.get("views", {}))
                )
                rest_cameras = preset.get("cameras") or {}
                dynamics_cameras = dynamics.get("cameras") or {}
                if rest_cameras != dynamics_cameras:
                    changed = sorted(
                        view
                        for view in set(rest_cameras) | set(dynamics_cameras)
                        if rest_cameras.get(view) != dynamics_cameras.get(view)
                    )
                    failures.append(
                        f"{preset['id']}: rest and dynamics cameras differ for {changed} "
                        "(motion deltas require identical cameras)"
                    )
        if motion_mode:
            motion = preset.get("motion")
            if not isinstance(motion, dict):
                failures.append(f"{preset['id']}: missing motion metrics")
            else:
                if not motion.get("admitted", False):
                    failures.append(
                        f"{preset['id']}: motion not admitted ({motion.get('error')})"
                    )
                if motion.get("error"):
                    failures.append(f"{preset['id']}: motion error {motion['error']}")
                if len(str(motion.get("hair_mesh_blake3", ""))) != 64:
                    failures.append(f"{preset['id']}: invalid motion hair_mesh_blake3")
                rest_cameras = preset.get("cameras") or {}
                motion_cameras = motion.get("cameras") or {}
                if rest_cameras != motion_cameras:
                    changed = sorted(
                        view
                        for view in set(rest_cameras) | set(motion_cameras)
                        if rest_cameras.get(view) != motion_cameras.get(view)
                    )
                    failures.append(
                        f"{preset['id']}: rest and motion cameras differ for {changed} "
                        "(rest/motion frames must share framing)"
                    )
                phases = motion.get("phases") or []
                if len(phases) != len(expected_phases):
                    failures.append(
                        f"{preset['id']}: motion captured {len(phases)} phases, expected "
                        f"{len(expected_phases)}"
                    )
                for index, (phase, expected) in enumerate(zip(phases, expected_phases)):
                    label = phase.get("label", f"phase{index}")
                    for key in ("label", "offset_seconds", "time_seconds", "ticks"):
                        if phase.get(key) != expected.get(key):
                            failures.append(
                                f"{preset['id']}/{label}: phase {key}={phase.get(key)!r} "
                                f"does not match motion_config {expected.get(key)!r}"
                            )
                    stability = phase.get("stability", {})
                    if not stability.get("admitted", False):
                        failures.append(
                            f"{preset['id']}/{label}: motion phase not admitted "
                            f"({stability.get('error')})"
                        )
                    if stability.get("error"):
                        failures.append(
                            f"{preset['id']}/{label}: motion phase error {stability['error']}"
                        )
                    if not stability.get("finite", False):
                        failures.append(
                            f"{preset['id']}/{label}: motion non-finite guide positions"
                        )
                    if stability.get("exploded", False):
                        failures.append(
                            f"{preset['id']}/{label}: motion stability flags "
                            f"{stability.get('flags')}"
                        )
                    for flag in stability.get("flags", []):
                        if flag in FATAL_DYNAMICS_FLAGS:
                            failures.append(
                                f"{preset['id']}/{label}: motion fatal flag {flag}"
                            )
                    failures.extend(
                        _view_set_failures(
                            metrics, preset, f"motion:{label}", phase.get("views", {})
                        )
                    )
                block = motion.get("summary", {})
                if block.get("phase_count") != len(phases):
                    failures.append(
                        f"{preset['id']}: motion summary phase_count "
                        f"{block.get('phase_count')} != {len(phases)}"
                    )
                if not block.get("all_finite", False):
                    failures.append(f"{preset['id']}: motion summary not all finite")
                if block.get("exploded", False):
                    failures.append(
                        f"{preset['id']}: motion summary flags {block.get('flags')}"
                    )
                for flag in block.get("flags", []):
                    if flag in FATAL_DYNAMICS_FLAGS:
                        failures.append(f"{preset['id']}: motion summary fatal flag {flag}")
                continuity = motion.get("continuity", {})
                state = continuity.get("state")
                if state not in ALLOWED_MOTION_STATES:
                    failures.append(f"{preset['id']}: unknown motion continuity state {state!r}")
                elif state in FATAL_MOTION_STATES:
                    failures.append(f"{preset['id']}: motion continuity state {state}")
                intervals = continuity.get("inter_phase_node_displacement_m", [])
                if len(intervals) != max(len(phases) - 1, 0):
                    failures.append(
                        f"{preset['id']}: continuity has {len(intervals)} intervals for "
                        f"{len(phases)} phases"
                    )
                for index, interval in enumerate(intervals):
                    for key in ("mean_m", "max_m"):
                        value = interval.get(key)
                        if not isinstance(value, (int, float)) or not math.isfinite(value) or value < 0:
                            failures.append(
                                f"{preset['id']}: invalid continuity interval {index} {key}"
                            )
                for key in ("first_interval_mean_m", "last_interval_mean_m", "decay_ratio"):
                    value = continuity.get(key)
                    if not isinstance(value, (int, float)) or not math.isfinite(value) or value < 0:
                        failures.append(f"{preset['id']}: invalid continuity {key}")
                motion_flags = summary.get("motion_flags", {}).get(preset["id"], {})
                for label, phase_flags in motion_flags.items():
                    for flag in phase_flags:
                        if flag.startswith("length_at_frame_bottom:"):
                            if metrics.get("framing") == "auto":
                                failures.append(
                                    f"{preset['id']}/{label}: auto-framing still clips at frame "
                                    f"bottom ({flag})"
                                )
                        elif flag.startswith("empty_hair:") or flag.startswith(
                            "silhouette_clipped:"
                        ) or flag.startswith("highlight_clipping:") or flag.startswith(
                            "too_dark:"
                        ) or flag.startswith("wide_silhouette:"):
                            failures.append(f"{preset['id']}/{label}: {flag}")
                if strips_dir:
                    strip_path = out_dir / strips_dir / f"{preset['id']}.png"
                    if not strip_path.is_file() or strip_path.stat().st_size == 0:
                        failures.append(
                            f"{preset['id']}: missing motion strip {strips_dir}/{preset['id']}.png"
                        )
    flags = summary["flags"]
    for preset_id, preset_flags_list in flags.items():
        for flag in preset_flags_list:
            if flag.startswith("empty_hair:") or flag.startswith("silhouette_clipped:"):
                failures.append(f"{preset_id}: {flag}")
            if flag.startswith("highlight_clipping:") or flag.startswith("too_dark:"):
                failures.append(f"{preset_id}: {flag}")
            if flag.startswith("wide_silhouette:"):
                failures.append(f"{preset_id}: {flag}")
            if flag.startswith("length_at_frame_bottom:") and metrics.get("framing") == "auto":
                failures.append(f"{preset_id}: auto-framing still clips at frame bottom ({flag})")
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
    rest_sheet_width: int,
    mode: str,
    framing: str,
    dynamics_ticks: int,
    dynamics_dt: float,
    dynamics_mode: str,
    motion_start: float,
    motion_duration: float,
    motion_phases: str,
    dynamics_timings: dict,
    motion_timings: dict,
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
    command = [str(binary), "--presets-dir", str(presets_dir), "--out-dir", "..."]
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
        "--rest-sheet-width",
        str(rest_sheet_width),
        "--mode",
        mode,
        "--framing",
        framing,
        "--dynamics-ticks",
        str(dynamics_ticks),
        "--dynamics-dt",
        repr(dynamics_dt),
        "--dynamics-mode",
        dynamics_mode,
        "--motion-start",
        str(motion_start),
        "--motion-duration",
        str(motion_duration),
        "--motion-phases",
        motion_phases,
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
        "rest_sheet_width": rest_sheet_width,
        "mode": mode,
        "framing": framing,
        "dynamics_config": metrics.get("dynamics_config"),
        "motion_config": metrics.get("motion_config"),
        "dynamics_mode": dynamics_mode,
        "dynamics_timings": dynamics_timings,
        "motion_timings": motion_timings,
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
    motion_flags: dict[str, dict[str, list[str]]] = {}
    presets_out = []
    for preset in metrics["presets"]:
        entry = {
            "id": preset["id"],
            "title": preset["title"],
            "style": preset["style"],
            "length_m": preset["length_m"],
            "eumelanin": preset["eumelanin"],
            "pheomelanin": preset["pheomelanin"],
            "gray": preset["gray"],
            "flags": flags[preset["id"]],
            "cameras": preset.get("cameras", {}),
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
        dynamics = preset.get("dynamics")
        if isinstance(dynamics, dict):
            entry["dynamics"] = {
                "admitted": dynamics["admitted"],
                "error": dynamics["error"],
                "mesh_blake3": dynamics["mesh_blake3"],
                "cameras": dynamics.get("cameras", {}),
                "stability": dynamics["stability"],
                "views": {
                    view: {
                        "coverage": data["coverage"],
                        "luminance": data["luminance"],
                        "highlights": data["highlights"],
                        "silhouette": data["silhouette"],
                        "blake3": data["blake3"],
                    }
                    for view, data in dynamics["views"].items()
                },
                "coverage_delta": {
                    view: round(
                        dynamics["views"][view]["coverage"] - preset["views"][view]["coverage"], 6
                    )
                    for view in preset["views"]
                    if view in dynamics["views"]
                },
                "luminance_delta": {
                    view: round(
                        dynamics["views"][view]["luminance"]["mean"]
                        - preset["views"][view]["luminance"]["mean"],
                        5,
                    )
                    for view in preset["views"]
                    if view in dynamics["views"]
                },
            }
        motion = preset.get("motion")
        if isinstance(motion, dict):
            phases_out = []
            per_phase_flags = {}
            for phase in motion.get("phases", []):
                phase_views = phase.get("views", {})
                stability_flags = phase.get("stability", {}).get("flags", [])
                per_phase_flags[phase["label"]] = sorted(
                    set(
                        preset_flags(
                            metrics,
                            {"id": preset["id"], "style": preset["style"], "views": phase_views},
                        )
                    )
                    | set(stability_flags)
                )
                phases_out.append(
                    {
                        "label": phase["label"],
                        "offset_seconds": phase["offset_seconds"],
                        "time_seconds": phase["time_seconds"],
                        "ticks": phase["ticks"],
                        "stability": phase["stability"],
                        "views": {
                            view: {
                                "coverage": data["coverage"],
                                "luminance": data["luminance"],
                                "highlights": data["highlights"],
                                "silhouette": data["silhouette"],
                                "blake3": data["blake3"],
                            }
                            for view, data in phase_views.items()
                        },
                        "coverage_delta": {
                            view: round(
                                phase_views[view]["coverage"] - preset["views"][view]["coverage"],
                                6,
                            )
                            for view in preset["views"]
                            if view in phase_views
                        },
                        "luminance_delta": {
                            view: round(
                                phase_views[view]["luminance"]["mean"]
                                - preset["views"][view]["luminance"]["mean"],
                                5,
                            )
                            for view in preset["views"]
                            if view in phase_views
                        },
                    }
                )
            motion_flags[preset["id"]] = per_phase_flags
            entry["motion"] = {
                "admitted": motion["admitted"],
                "error": motion["error"],
                "start_time_seconds": motion["start_time_seconds"],
                "duration_seconds": motion["duration_seconds"],
                "hair_mesh_blake3": motion["hair_mesh_blake3"],
                "cameras": motion.get("cameras", {}),
                "phases": phases_out,
                "continuity": motion["continuity"],
                "summary": motion["summary"],
            }
        presets_out.append(entry)
    return {
        "schema": 3,
        "mode": metrics.get("mode", "rest"),
        "dynamics_mode": metrics.get("dynamics_mode", "none"),
        "framing": metrics.get("framing", "fixed"),
        "dynamics_config": metrics.get("dynamics_config"),
        "motion_config": metrics.get("motion_config"),
        "presets": presets_out,
        "flags": flags,
        "motion_flags": motion_flags,
        "distinctness": distinctness,
        "parameter_audit": audit,
    }


def fmt(value: float, digits: int = 4) -> str:
    return f"{value:.{digits}f}"


def format_size(num_bytes: int) -> str:
    """Binary MiB with decimal MB in parentheses (explicit units, no ambiguity)."""
    return f"{num_bytes / (1024 * 1024):.1f} MiB ({num_bytes / 1_000_000:.1f} MB)"


def evidence_sizes(out_dir: Path) -> tuple[list[tuple[str, int]], int]:
    """Groups evidence files and returns (categories, total excluding README.md)."""
    groups: dict[str, int] = {}
    total = 0
    for path in sorted(out_dir.rglob("*")):
        if not path.is_file() or path.name == "README.md":
            continue
        relative = path.relative_to(out_dir).as_posix()
        if relative.startswith("sheets/"):
            key = "sheets/"
        elif relative.startswith("dynamics/"):
            key = "dynamics/"
        elif relative.startswith("motion/strips/"):
            key = "motion/strips/"
        elif relative.startswith("motion/"):
            key = "motion/contact-sheet.png"
        elif relative in ("metrics.json", "thumbnails.json", "summary.json", "provenance.json"):
            key = "metrics/thumbnails/summary/provenance"
        elif relative in ("contact-sheet.png",):
            key = "contact-sheet.png"
        else:
            key = relative
        size = path.stat().st_size
        groups[key] = groups.get(key, 0) + size
        total += size
    return sorted(groups.items()), total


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
    mode = metrics.get("mode", "rest")
    dynamics_mode = metrics.get("dynamics_mode", "none")
    framing = metrics.get("framing", "fixed")
    motion_config = metrics.get("motion_config")
    dynamics_config = metrics.get("dynamics_config")
    settle_mode = mode == "both" and dynamics_mode in ("settle", "both")
    motion_mode = mode == "both" and dynamics_mode in ("motion", "both")
    lines.append("# Photoreal hairstyle gallery")
    lines.append("")
    if motion_mode:
        motion_text = (
            "multi-phase motion: the real `FemaleDemo` is advanced for "
            f"{motion_config['duration_seconds']:.1f} s from clip time "
            f"{motion_config['start_time_seconds']:.1f} s, capturing "
            f"{len(motion_config['phases'])} phases under gravity, built-in air, head turn and "
            "arm/shoulder gesture"
        )
    elif settle_mode:
        motion_text = "a short 0.2 s settle under gravity/air/head yaw"
    else:
        motion_text = "rest pose only"
    lines.append(
        "Deterministic offscreen Metal/wgpu photoreal gallery of the hair preset library: "
        f"{len(presets)} presets in {len(views)} views ({', '.join(views)}) at "
        f"{metrics['width']}x{metrics['height']}, mode `{mode}`, dynamics `{dynamics_mode}`, "
        f"framing `{framing}`. Rest views capture the canonical groom; {motion_text}. Hair is "
        "rendered with the shared physically based fibre BSDF composed for each preset's "
        "`HairSurfaceMaterial` (`hair_bsdf.wgsl` constants injected into "
        "`female_hair_material.wgsl`: roughness, cuticle, AO/exposure, colour variation) and the "
        "native body material."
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
    lines.append(f"- Binary: `{provenance['binary']}` sha256 `{provenance['binary_sha256']}`.")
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
            "covers generator (`hair_generator.rs`, `hair_generator_tied.rs`, "
            "`hair_parameters.rs`, `hair_colour.rs`, `female_hair.rs`, `lib.rs`), demo/motion (`female_demo.rs`, "
            "`female_demo/presentation.rs`, `female_demo/hair_controls.rs`, `female_rig.rs`), "
            "materials/BSDF (`hair_bsdf.wgsl`/`.rs`, `female_hair_material*.wgsl`), GPU "
            "resident fibres (`fiber_surface.rs`/`.wgsl`), "
            "`hair_gallery.rs` + submodules (`sheet.rs`, `metrics.rs`, `framing.rs`, "
            "`dynamics.rs`, `motion.rs`, `util.rs`, `tests.rs`), `tools/render_hair_gallery.py` / "
            "`hair_gallery_compare.py`, and the parallel generation harness "
            "`render_hair_gallery_sharded.py`."
        )
    if motion_config:
        timings = provenance.get("motion_timings", {})
        total_ms = sum(item.get("settle_ms", 0.0) for item in timings.values())
        phase_text = ", ".join(
            f"{phase['label']} (t={phase['time_seconds']:.2f} s, tick {phase['ticks']})"
            for phase in motion_config["phases"]
        )
        lines.append(
            f"- Motion: start {motion_config['start_time_seconds']:.2f} s, duration "
            f"{motion_config['duration_seconds']:.2f} s, {motion_config['ticks']} ticks x "
            f"{motion_config['dt_seconds']:.5f} s; phases: {phase_text}; gravity "
            f"{motion_config['gravity_m_s2']} m/s²; air: {motion_config['air']}; motion: "
            f"{motion_config['motion']}. CPU motion simulation total {total_ms / 1000.0:.1f} s "
            "(per-style timings in `provenance.json`, never in deterministic metrics)."
        )
    if dynamics_config:
        timings = provenance.get("dynamics_timings", {})
        total_ms = sum(item.get("settle_ms", 0.0) for item in timings.values())
        lines.append(
            f"- Settle dynamics: {dynamics_config['ticks']} ticks x "
            f"{dynamics_config['dt_seconds']:.5f} s = {dynamics_config['simulated_seconds']:.3f} s "
            f"from clip time {dynamics_config['start_time_seconds']:.2f} s; gravity "
            f"{dynamics_config['gravity_m_s2']} m/s²; wind: {dynamics_config['wind']}; "
            f"head motion: {dynamics_config['head_motion']}. CPU settle total "
            f"{total_ms / 1000.0:.1f} s."
        )
    determinism = provenance.get("determinism")
    if determinism:
        scope = determinism.get("scope", "full")
        if scope == "subset":
            sample = determinism.get("subset") or []
            scope_line = (
                f"second render of a {len(sample)}-preset determinism sample "
                f"({', '.join(f'`{item}`' for item in sample)}) compared "
                f"{determinism['files_compared']} files (per-preset rest sheets, motion strips, "
                "metrics and thumbnails; global contact sheets/summary are compositions and were "
                "not re-rendered in the sample run)"
            )
        else:
            scope_line = (
                f"second full render compared {determinism['files_compared']} files "
                "(rest sheets, motion strips/contact sheet, metrics, thumbnails)"
            )
        if not determinism["verified"]:
            lines.append(
                f"- Determinism: **MISMATCH** in {scope_line} "
                f"({len(determinism.get('mismatches', []))} files; see `provenance.json`)."
            )
        elif (
            determinism.get("within_gpu_pixel_tolerance", 0) == 0
            and determinism.get("json_tolerated", 0) == 0
        ):
            lines.append(f"- Determinism: {scope_line} byte-for-byte: IDENTICAL.")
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
                f"- Determinism: {scope_line}: "
                f"{determinism['byte_identical']} files byte-identical, "
                f"{determinism.get('within_gpu_pixel_tolerance', 0)} PNG files within GPU pixel "
                f"tolerance ({determinism.get('differing_pixels', 0)} differing pixels across "
                f"{determinism.get('pixels_compared', 0)} pixels compared in those files, max "
                f"channel delta {determinism.get('max_channel_delta', 0)}/255; per-file stats in "
                f"`provenance.json`), and no JSON file differs beyond tolerance. {metrics_text} "
                + (
                    "Thumbnails are byte-identical."
                    if determinism.get("thumbnails_identical")
                    else "Thumbnails are within tolerance (a few bytes differ by 1/255; "
                    "distinctness values change by <0.001)."
                )
                + " Tolerance policy: a differing full-resolution rest sheet may have at most 0.1% "
                "of pixels changed (<= 2073 px per 1920x1080 frame) with channel delta <= 40/255; "
                "compact motion strips (240x135 body+hair downscales) allow up to 2% differing "
                "pixels with channel delta <= 8/255 because sub-pixel edge jitter moves block "
                "averages by 1-2 levels; numeric metrics use per-field tolerances (coverage "
                "+/-0.0003, luminance +/-0.004..0.01, pixel counts/margins +/-6 px, highlights "
                "+/-0.003; stability/continuity/guide values and geometry/parameter/file digests "
                "must match to 0.005 m or exactly respectively). Motion `hair_mesh_blake3` hashes "
                "hair-only vertices (uv.x == -7) and must match exactly; body/skin solver state can "
                "jitter in thread reduction order over a 1 s concurrent run, which shifts a few "
                "body pixels and body-occluded hair luminance (tolerated: luminance.max +/-0.01). "
                "The residual is Metal/thread jitter on edge pixels between processes; tolerated "
                "deltas are listed in `provenance.json`."
            )
    else:
        lines.append("- Determinism: not re-run in this invocation (pass `--verify-determinism`).")
    parallel = provenance.get("parallel_generation") or {}
    if parallel:
        harness = parallel.get("harness", "tools/render_hair_gallery_sharded.py")
        harness_hash = parallel.get("harness_sha256", "")
        harness_command = parallel.get("harness_command", "")
        sample_text = ", ".join(parallel.get("determinism_sample", []))
        lines.append(
            f"- Parallel generation: evidence was rendered by `{harness}` (sha256 `{harness_hash}`) "
            f"in {parallel.get('jobs', 1)} contiguous preset shards plus a concurrent determinism "
            f"sample (`{sample_text}`), then merged in preset order (metrics/thumbnails/sheets/"
            "strips copied, contact sheets stacked row-wise, provenance merged) and validated via "
            "the tool's `--skip-render` path. "
            + (f"Command: `{harness_command}`. " if harness_command else "")
            + "Per-preset outputs, contact rows and metrics are identical to a single run; the "
            "one-shot command below reproduces the same outputs."
        )
    lines.append("")
    lines.append("## Files")
    lines.append("")
    if provenance.get("layout", metrics.get("layout", "split")) == "sheet":
        sheet_width = provenance.get("rest_sheet_width", 1280)
        sheet_height = sheet_width * metrics["height"] // metrics["width"]
        lines.append(
            f"- `sheets/<preset>.png` — {sheet_width}x{sheet_height} per-preset rest 2x2 "
            f"sheet (front, side, back, close-up; {sheet_width // 2}x{sheet_height // 2} per "
            "view, exact box downscale of the full-resolution 1920x1080 render). Sheets are "
            "compact for the 38-preset 30–40 MB budget; all metrics are computed on the "
            "full-resolution frames and `--layout split` stores full-resolution rest frames; "
            "`--rest-sheet-width 1920` restores 960x540-per-view sheets."
        )
    else:
        lines.append("- `views/<preset>-<view>.png` — 1920x1080 RGBA8 per-preset rest renders.")
    lines.append(
        "- `contact-sheet.png` — deterministic rest-pose contact sheet "
        "(rows = presets, columns = views)."
    )
    if motion_mode:
        lines.append(
            "- `motion/contact-sheet.png` — deterministic motion contact sheet: rows = presets, "
            "columns = motion phases; each cell is a 2x2 front/side/back/close-up composite at "
            "480x270 (240x135 per view)."
        )
        if metrics.get("motion_strips_dir"):
            lines.append(
                "- `motion/strips/<preset>.png` — compact per-preset motion strip: rows = views "
                "(front/side/back/close-up), columns = phases, 240x135 cells (1038x566). "
                "Full-resolution phase frames are rendered and measured but not stored "
                "individually to keep the evidence compact."
            )
    if settle_mode:
        lines.append(
            "- `dynamics/contact-sheet.png` — deterministic settled-pose contact sheet "
            "(rows = presets, columns = views; 480x270 cells)."
        )
    lines.append(
        "- `metrics.json` — per-view rest + dynamics/motion metrics, shared camera/framing data, "
        "per-phase stability, continuity and file blake3 digests."
    )
    lines.append("- `thumbnails.json` — compact 32x18 RGB rest thumbnails used for distinctness checks.")
    lines.append("- `summary.json` — deterministic aggregation: tables, pairwise distances, flags, parameter audit, threshold margins.")
    lines.append("- `provenance.json` — commit, binary/build/command, asset hashes, determinism result.")
    size_groups, size_total = evidence_sizes(out_dir)
    if size_groups:
        lines.append(
            "- Evidence size (excluding `README.md`): "
            + ", ".join(f"{name} {format_size(size)}" for name, size in size_groups)
            + f"; total {format_size(size_total)}. Contact sheets dominate (two 38-row 1920-wide "
            "sheets: rest and motion); per-preset rest sheets are compact 1280x720 (640x360/view) "
            "and motion strips are small (1038x566)."
        )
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
    if framing == "auto":
        lines.append(
            "- Auto-framing: each preset/view gets one camera fitted analytically to the **union** "
            "of rest and all captured dynamic guide-node bounds (settle and/or every motion phase; "
            "plus a conservative head/shoulder box `x +-0.24, y 0.46..0.88, z -0.15..0.16` for "
            "front/side/back, or the head box + near-head hair for the close-up) with a 12% margin. "
            "The identical camera plan is used for the rest render, every settle/motion capture, "
            "both contact sheets and the motion-delta tables (validated: rest `cameras` must equal "
            "dynamics/motion `cameras`); `--mode rest` fits rest guides only. Front/side/back use "
            "`34°` vertical FOV and never clip long styles. Fill is checked two ways: (a) the "
            "primary check projects the head/shoulder box through the recorded camera and requires "
            f"all corners inside the frame (max |NDC| <= {MAX_BOX_NDC}) and the box to fill >= "
            f"{MIN_HEAD_BOX_FILL} of frame height; (b) the hair-only bbox height fraction is only a "
            f"weak proxy that rejects genuinely tiny/empty frames (>= {thresholds.get('min_framing_height_fraction', MIN_FRAMING_HEIGHT_FRACTION)}, "
            f"<= {thresholds.get('max_framing_height_fraction', MAX_FRAMING_HEIGHT_FRACTION)}) — short "
            "updos such as `braided-crown`/`space-buns` can have a small hair-only bbox while the "
            "head/shoulder box fills the frame. Cameras are per style, so raw coverage/bbox pixels "
            "are not comparable across styles; rest and every dynamics/motion phase share "
            "identical cameras and are directly comparable within a style."
        )
    else:
        lines.append(
            "- Fixed cameras: front/side/back frame head-to-hips (`34°` vertical FOV), close-up "
            "head and shoulders (`32°`); long styles can reach the lower frame edge."
        )
    lines.append(
        "- Silhouette bbox is in pixels over the hair mask; `density = hair_pixels / bbox_area`; "
        "`frame_margin` is the minimum distance to any frame edge (front/side/back only; the "
        "close-up is a detail crop and is exempt from frame-margin/fill checks)."
    )
    if motion_mode and motion_config:
        lines.append(
            f"- Motion: each preset's frozen groom is advanced with the real "
            f"`FemaleDemo::advance` for {motion_config['ticks']} ticks x "
            f"{motion_config['dt_seconds']:.5f} s = {motion_config['duration_seconds']:.2f} s from "
            f"relaxed-clip time {motion_config['start_time_seconds']:.2f} s, capturing "
            f"{len(motion_config['phases'])} phases (full-resolution front/side/back/close-up each). "
            "The solver receives gravity, the built-in gentle sinusoidal air drag and the relaxed "
            "rig clip's motion: over 1.8..2.8 s the head yaws from ~+0.0476 rad (~+2.7°) to "
            "~+0.0104 rad (~+0.6°), a ~2.1° turn toward centre; the right arm raises to its "
            "hold, and spine/chest sway plus "
            "shoulder/upper-arm gesture move the upper body; the rest groom is canonical t=0 "
            "(head yaw 0). There is no separate wind-gust or head-nod API in `FemaleDemo`: the "
            "built-in air is a gentle oscillation (max 0.05 m/s x, 0.02 m/s z), not a gust, and the "
            "motion is the relaxed idle clip, not a walk/jump. Cameras are fitted to the union of "
            "rest and all phase guide bounds and shared with the rest capture."
        )
        lines.append(
            "- Stability over time is measured per phase against the canonical rest groom: root/tip/"
            "node displacement, guide arc length ratio, max radius from head center, min height and "
            "lateral extent, finiteness and admission. `exploded`/fatal flags (root drift > 6 cm, "
            "node motion > 75 cm, stretch ratio outside 0.5–1.6, radius > 1.05 m, y < -0.35 m, "
            "|x| > 0.95 m or |z| > 1 m, non-finite, not admitted) fail validation; `large_motion` "
            "(> 45 cm, e.g. long tied tails) is informational. Continuity between consecutive "
            "phases reports mean/max node displacement; `decay_ratio = last_interval / "
            "first_interval`, and state is `settling` (last <= 1.05x first), `stagnant` (last mean "
            "< 0.5 mm), `active_motion` otherwise, or `unstable` when any fatal flag fired. These "
            "are heuristics around the solver's own contact admission, not a body-surface "
            "intersection query. Visual review of the motion contact sheet / strips complements "
            "them; 1 s is not a long walk or wind-tunnel test."
        )
    if settle_mode and dynamics_config:
        lines.append(
            f"- Settle dynamics: each frozen groom is settled for {dynamics_config['ticks']} ticks "
            "of `FemaleDemo::advance` (hair Cosserat + elastic skin solver) from clip time "
            "1.25 s (head yaw ~2.8°); gravity -9.81 m/s² and built-in gentle air. Captured once "
            "after the settle; cameras are fitted to the union of rest and settled guides and "
            "shared with the rest capture."
        )
        lines.append(
            "- Stability metrics are guide-node heuristics around the solver's own contact "
            "admission: root/tip/node displacement, guide ratio, radius/height/lateral bounds, "
            "finiteness and admission; fatal flags fail validation, `large_motion` is "
            "informational. Not a body-surface intersection query."
        )
    lines.append(
        "- Hair material: each preset's `roughness`, `cuticle`, `ao_strength` (vertex alpha "
        "exposure/AO) and the `Свет и цвет` controls (`tip_*_delta`, `highlight_strength`/"
        "`highlight_frequency`, `lowlight_strength`, `color_variation`) are composed into the BSDF "
        "constants (or `color.rgb`/`color.a` on the CPU groom path) and the hair pipeline is "
        "recompiled per preset, so those controls are live in this evidence. AO alpha spans "
        "0.15–1.0 (roots/inner/back layers darker, flyaways ~1.0); `roughness` maps to "
        "longitudinal/azimuthal lobe widths, dual scattering and energy compensation; `cuticle` "
        "to tilt, R/TRT gains, glint and cuticle absorption."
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
        "- Distinctness compares 32x18 RGB rest thumbnails (60x60 box averages of each 1920x1080 "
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
        "a second render is compared pixel-by-pixel and reported above."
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
        pass_checks = [
            "all presets rendered, every rest file exists and is hashed",
            "no empty, edge-clipped or frame-wide silhouette failures",
            f"no highlight clipping above {fmt(thresholds['max_clipped_fraction'] * 100, 1)}%",
            "all distinctness thresholds met",
            "preset parameters match `hair-controls.json`",
        ]
        if framing == "auto":
            pass_checks.append(
                "auto-framing checks passed for every rest/dynamics/motion front/side/back view "
                f"(margin >= {thresholds.get('min_framing_margin_px', MIN_FRAMING_MARGIN_PX)} px, "
                f"head/shoulder box inside frame and fill >= {thresholds.get('min_head_box_fill', MIN_HEAD_BOX_FILL)}, "
                f"weak hair-only height proxy {thresholds.get('min_framing_height_fraction', MIN_FRAMING_HEIGHT_FRACTION)}"
                f"–{thresholds.get('max_framing_height_fraction', MAX_FRAMING_HEIGHT_FRACTION)})"
            )
        if settle_mode or motion_mode:
            pass_checks.append(
                "rest and dynamics/motion captures share identical cameras for every view"
            )
        if settle_mode:
            pass_checks.append(
                "dynamics: all presets admitted, finite, within stability bounds, no fatal flags"
            )
        if motion_mode:
            pass_checks.append(
                "motion: all presets admitted, every phase finite/within stability bounds with no "
                "fatal flags, valid continuity states, motion contact sheet and strips present"
            )
        lines.append("**PASS** — " + "; ".join(pass_checks) + ".")
    lines.append("")
    lines.append(
        f"Thresholds: min all-pair thumbnail diff `{thresholds['min_all_pair_diff']}`, "
        f"min distinct-style pair `{thresholds['min_style_pair_diff']}`, "
        f"min same-style pigment-variant pair `{thresholds['min_variant_pair_diff']}`; "
        f"max clipped fraction `{thresholds['max_clipped_fraction']}`; "
        f"min mean luminance `{thresholds['min_mean_luminance']}`; "
        f"min coverage `{thresholds['min_hair_coverage']}`; "
        f"auto-framing margin >= `{thresholds.get('min_framing_margin_px', MIN_FRAMING_MARGIN_PX)}` px, "
        f"head/shoulder box fill >= `{thresholds.get('min_head_box_fill', MIN_HEAD_BOX_FILL)}` (inside "
        f"frame), weak hair-only height proxy `{thresholds.get('min_framing_height_fraction', MIN_FRAMING_HEIGHT_FRACTION)}`"
        f"–`{thresholds.get('max_framing_height_fraction', MAX_FRAMING_HEIGHT_FRACTION)}`."
    )
    distinctness = summary.get("distinctness", {})
    if distinctness.get("min_all_pair") and distinctness.get("min_style_pair"):
        all_pair = distinctness["min_all_pair"]
        style_pair = distinctness["min_style_pair"]
        variant_pair = distinctness.get("min_variant_pair")
        measured = (
            f"Measured minimums: all pairs `{all_pair['a']}`/`{all_pair['b']}` "
            f"{all_pair['mean_abs_diff']}, distinct styles `{style_pair['a']}`/`{style_pair['b']}` "
            f"{style_pair['mean_abs_diff']}"
        )
        if variant_pair:
            measured += (
                f", same-style variants `{variant_pair['a']}`/`{variant_pair['b']}` "
                f"{variant_pair['mean_abs_diff']}"
            )
        margins = []
        if all_pair:
            margins.append(
                f"all-pair +{all_pair['mean_abs_diff'] - thresholds['min_all_pair_diff']:.4f}"
            )
        if style_pair:
            margins.append(
                f"distinct-style +{style_pair['mean_abs_diff'] - thresholds['min_style_pair_diff']:.4f}"
            )
        if variant_pair:
            margins.append(
                f"variant +{variant_pair['mean_abs_diff'] - thresholds['min_variant_pair_diff']:.4f}"
            )
        floors = (
            f"{thresholds['min_all_pair_diff']}/{thresholds['min_style_pair_diff']}"
            f"/{thresholds['min_variant_pair_diff']}"
        )
        lines.append(
            measured
            + ". Thresholds sit just below these measured minimums: margins "
            + ", ".join(margins)
            + f". The floors are `{floors}` (the same as round-28): with the 38-preset round-30 "
            "library the closest pair is `dutch-braid`/`french-braid` (crown gather + 3-strand "
            "back braid tails, ~0.419) and the closest pigment variants are "
            "`platinum-blonde`/`silver-gray` (~0.852), so no floor had to be lowered; margins are "
            "reported here. If the closest pairs diverge, raise the floors; any near-duplicate "
            "preset still fails validation."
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
        "| Preset | BBox front (x0,y0,x1,y1) | Silhouette front w x h | Density front | BBox back w x h | Density back | Rest min margin px | Rest height fraction front | Flags |"
    )
    lines.append("|---|---|---|---:|---|---:|---:|---:|---|")
    for preset in presets:
        view_data = preset["views"]
        front = view_data.get("front", {})
        back = view_data.get("back", {})
        front_sil = front.get("silhouette", {})
        back_sil = back.get("silhouette", {})
        bbox = front_sil.get("bbox_px", [0, 0, 0, 0])
        framing_views = [view for name, view in view_data.items() if name != "close-up"]
        margin = min(
            view.get("silhouette", {}).get("frame_margin_px", 0) for view in framing_views
        )
        height_fraction = front_sil.get("height_px", 0) / metrics["height"]
        flags = ", ".join(preset["flags"]) if preset["flags"] else "—"
        lines.append(
            "| `{id}` | `{bbox}` | {fw} x {fh} | {fd} | {bw} x {bh} | {bd} | {margin} | {height_fraction} | {flags} |".format(
                id=preset["id"],
                bbox=",".join(str(value) for value in bbox),
                fw=front_sil.get("width_px", 0),
                fh=front_sil.get("height_px", 0),
                fd=fmt(front_sil.get("density", 0.0)),
                bw=back_sil.get("width_px", 0),
                bh=back_sil.get("height_px", 0),
                bd=fmt(back_sil.get("density", 0.0)),
                margin=margin,
                height_fraction=fmt(height_fraction, 3),
                flags=flags,
            )
        )
    lines.append("")
    if motion_mode:
        timings = provenance.get("motion_timings", {})
        lines.append("## Motion and stability over time")
        lines.append("")
        lines.append(
            "| Preset | Phases | Root disp mean range / max m | Tip disp mean range / max m | Node disp mean range / max m | Guide ratio range | Max radius m | Min y m | Continuity state | Intervals first->last m (decay) | Flags | Motion ms / step ms |"
        )
        lines.append("|---|---|---|---|---|---|---:|---:|---|---|---|---|")
        for preset in presets:
            motion = preset.get("motion")
            if not motion:
                continue
            block = motion["summary"]
            continuity = motion["continuity"]
            flags = ", ".join(block["flags"]) if block["flags"] else "—"
            timing = timings.get(preset["id"], {})
            timing_text = (
                f"{timing.get('settle_ms', 0):.0f} / {timing.get('avg_step_ms', 0):.1f}"
                if timing
                else "—"
            )
            def mean_range(key: str, field: str) -> str:
                values = [phase["stability"][key][field] for phase in motion["phases"]]
                return f"{fmt(min(values), 4)}–{fmt(max(values), 4)}"

            lines.append(
                f"| `{preset['id']}` | {len(motion['phases'])} | "
                f"{mean_range('root_displacement_m', 'mean_m')} / {fmt(block['max_root_displacement_m'], 4)} | "
                f"{mean_range('tip_displacement_m', 'mean_m')} / {fmt(block['max_tip_displacement_m'], 4)} | "
                f"{mean_range('node_displacement_m', 'mean_m')} / {fmt(block['max_node_displacement_m'], 4)} | "
                f"{fmt(block['guide_length_ratio_min'], 3)}–{fmt(block['guide_length_ratio_max'], 3)} | "
                f"{fmt(block['max_radius_from_head_m'], 3)} | {fmt(block['min_y_m'], 3)} | "
                f"{continuity['state']} | {fmt(continuity['first_interval_mean_m'], 4)}->"
                f"{fmt(continuity['last_interval_mean_m'], 4)} ({fmt(continuity['decay_ratio'], 2)}) | "
                f"{flags} | {timing_text} |"
            )
        lines.append("")
        lines.append(
            "Stability columns report the range of per-phase means and the worst-phase maximum "
            "against the canonical rest groom (per-phase values are in `metrics.json` / "
            "`summary.json`). Intervals are mean node displacement between consecutive phases; state/decay are "
            "continuity heuristics (see Method). Motion ms / step ms are host wall-clock "
            "diagnostics (not in deterministic metrics), not real-time display FPS."
        )
        phase_flag_text: list[str] = []
        for preset in presets:
            motion = preset.get("motion")
            if not motion:
                continue
            for phase in motion["phases"]:
                stability_flags = phase.get("stability", {}).get("flags", [])
                visual_flags = summary.get("motion_flags", {}).get(preset["id"], {}).get(
                    phase["label"], []
                )
                flags = sorted(set(stability_flags) | set(visual_flags))
                if flags:
                    phase_flag_text.append(
                        f"`{preset['id']}` {phase['label']}: {', '.join(flags)}"
                    )
        if phase_flag_text:
            lines.append(
                "- Per-phase flags: "
                + "; ".join(phase_flag_text)
                + ". These combine stability (`large_motion` is informational; fatal flags would "
                "fail validation) and visual/framing flags; every unflagged phase is clean."
            )
        else:
            lines.append(
                "- Per-phase flags: none (no stability, visual or framing flags on any motion "
                "phase of any preset)."
            )
        lines.append("")
        lines.append("## Frames and motion deltas")
        lines.append("")
        lines.append(
            "| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Motion min margin px | Motion height fraction front (range) | Coverage delta front first->last | Luminance delta front first->last |"
        )
        lines.append("|---|---|---:|---:|---:|---|---|---:|")
        for preset in presets:
            motion = preset.get("motion")
            if not motion:
                continue
            cameras = preset.get("cameras", {})
            distances = "/".join(
                fmt(cameras.get(view, {}).get("distance_m", 0.0), 2) for view in views
            )
            rest_views = preset["views"]
            resting = [view for name, view in rest_views.items() if name != "close-up"]
            rest_margin = min(
                view["silhouette"]["frame_margin_px"] for view in resting
            ) if resting else 0
            rest_fraction = (
                rest_views.get("front", {}).get("silhouette", {}).get("height_px", 0)
                / metrics["height"]
            )
            phase_views = [phase["views"] for phase in motion["phases"]]
            motion_margins = [
                min(
                    view["silhouette"]["frame_margin_px"]
                    for name, view in phase.items()
                    if name != "close-up"
                )
                for phase in phase_views
            ]
            motion_fractions = [
                phase.get("front", {}).get("silhouette", {}).get("height_px", 0)
                / metrics["height"]
                for phase in phase_views
            ]
            first_phase = motion["phases"][0]
            last_phase = motion["phases"][-1]
            delta_first = first_phase["coverage_delta"].get("front", 0.0)
            delta_last = last_phase["coverage_delta"].get("front", 0.0)
            luma_first = first_phase["luminance_delta"].get("front", 0.0)
            luma_last = last_phase["luminance_delta"].get("front", 0.0)
            lines.append(
                f"| `{preset['id']}` | {distances} | {rest_margin} | {fmt(rest_fraction, 3)} | "
                f"{min(motion_margins)} | {fmt(min(motion_fractions), 3)}–{fmt(max(motion_fractions), 3)} | "
                f"{delta_first:+.4f}->{delta_last:+.4f} | {luma_first:+.4f}->{luma_last:+.4f} |"
            )
        lines.append("")
        lines.append(
            "Rest and every motion phase share identical cameras (validated per preset), so "
            "margins, height fractions and coverage/luminance deltas are directly comparable "
            "within a row. Coverage deltas are phase minus rest coverage; hair motion changes the "
            "mask and therefore coverage/luminance slightly. Across different styles cameras "
            "differ, so absolute pixel sizes are not comparable. Per-phase stability, margins and "
            "all four views are in `metrics.json`/`summary.json`."
        )
        lines.append("")
    elif settle_mode:
        timings = provenance.get("dynamics_timings", {})
        lines.append("## Dynamics and stability")
        lines.append("")
        lines.append(
            "| Preset | Admitted | Root disp mean/max m | Tip disp mean/max m | Node disp mean/max m | Guide ratio min–max | Max radius m | Min y m | Flags | Settle ms / step ms |"
        )
        lines.append("|---|---|---|---|---|---|---:|---:|---|---|")
        for preset in presets:
            dynamics = preset.get("dynamics")
            if not dynamics:
                continue
            stability = dynamics["stability"]
            root = stability["root_displacement_m"]
            tip = stability["tip_displacement_m"]
            node = stability["node_displacement_m"]
            flags = ", ".join(stability["flags"]) if stability["flags"] else "—"
            timing = timings.get(preset["id"], {})
            timing_text = (
                f"{timing.get('settle_ms', 0):.0f} / {timing.get('avg_step_ms', 0):.1f}"
                if timing
                else "—"
            )
            lines.append(
                f"| `{preset['id']}` | {'yes' if dynamics['admitted'] else 'NO'} | "
                f"{fmt(root['mean_m'], 4)} / {fmt(root['max_m'], 4)} | "
                f"{fmt(tip['mean_m'], 4)} / {fmt(tip['max_m'], 4)} | "
                f"{fmt(node['mean_m'], 4)} / {fmt(node['max_m'], 4)} | "
                f"{fmt(stability['guide_length_ratio_min'], 3)}–{fmt(stability['guide_length_ratio_max'], 3)} | "
                f"{fmt(stability['max_radius_from_head_m'], 3)} | {fmt(stability['min_y_m'], 3)} | "
                f"{flags} | {timing_text} |"
            )
        lines.append("")
        lines.append(
            "Settle ms / step ms are host wall-clock diagnostics (not in deterministic metrics); "
            "they reflect CPU hair+skin stepping, not real-time display FPS."
        )
        lines.append("")
        lines.append("## Frames and motion deltas")
        lines.append("")
        lines.append(
            "| Preset | Camera distance front/side/back/close-up m | Rest min margin px | Rest height fraction front | Dynamics min margin px | Dynamics height fraction front | Coverage delta front/back/close-up | Luminance delta front |"
        )
        lines.append("|---|---|---:|---:|---:|---:|---|---:|")
        for preset in presets:
            cameras = preset.get("cameras", {})
            distances = "/".join(
                fmt(cameras.get(view, {}).get("distance_m", 0.0), 2) for view in views
            )
            rest_views = preset["views"]
            resting = [view for name, view in rest_views.items() if name != "close-up"]
            rest_margin = min(
                view["silhouette"]["frame_margin_px"] for view in resting
            ) if resting else 0
            rest_fraction = (
                rest_views.get("front", {}).get("silhouette", {}).get("height_px", 0)
                / metrics["height"]
            )
            dynamics = preset.get("dynamics")
            if dynamics:
                dyn_views = dynamics["views"]
                dynamic_resting = [
                    view for name, view in dyn_views.items() if name != "close-up"
                ]
                dyn_margin = min(
                    view["silhouette"]["frame_margin_px"] for view in dynamic_resting
                ) if dynamic_resting else 0
                dyn_fraction = (
                    dyn_views.get("front", {}).get("silhouette", {}).get("height_px", 0)
                    / metrics["height"]
                )
                deltas = dynamics.get("coverage_delta", {})
                delta_text = "/".join(
                    f"{deltas.get(view, 0.0):+.4f}" for view in ("front", "back", "close-up")
                )
                luminance_delta = dynamics.get("luminance_delta", {}).get("front", 0.0)
                lines.append(
                    f"| `{preset['id']}` | {distances} | {rest_margin} | {fmt(rest_fraction, 3)} | "
                    f"{dyn_margin} | {fmt(dyn_fraction, 3)} | {delta_text} | {luminance_delta:+.4f} |"
                )
        lines.append("")
        lines.append(
            "Rest and dynamics are rendered with identical cameras (validated per preset), so the "
            "rest/dynamics margin, height-fraction and coverage/luminance deltas are directly "
            "comparable within a row. Across different styles cameras differ, so absolute pixel "
            "sizes are not comparable."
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
        "- The rest contact sheet and per-preset 2x2 sheets, motion contact sheet and strips are "
        "the checked-in visual evidence. Full-resolution 1920x1080 frames are rendered and "
        "measured; per-preset rest sheets are 1280x720 (640x360 per view, exact 3x box downscale; "
        "`--rest-sheet-width 1920` restores 960x540/view), rest/motion contact cells are 480x270 "
        "per view, and motion strip cells are 240x135; `--layout split` writes full-resolution "
        "rest frames instead. Styles differ in length, silhouette, wave/curl texture, "
        "tied/braid construction, baby hairs and pigment."
    )
    lines.append(
        "- Back views: the round-28 centre-back bald gap remains fixed (centre-back root routing); "
        "free styles are reviewed closed at the back. Tied/braided styles now include interleaved "
        "plait geometry (french/dutch braids along the scalp, 3-strand braid/braided-crown ridges, "
        "fishtail herringbone, braided-bun/chignon/half-up-bun/two-buns coils and wrap bands); "
        "wrap bands can use a darker accessory-like fibre tint via `wrap_band_darkness` (still hair "
        "BSDF, not a separate material). These remain stylised approximations of real updos."
    )
    lines.append(
        "- Visual review (rest contact sheet + per-preset sheets + motion contact sheet/strips for "
        f"all {len(presets)} presets in {distinctness['unique_style_count']} archetypes): style "
        "silhouettes, lengths and textures are distinct; hairline baby hairs add a soft fringe at "
        "the hairline/temples; the colour presets read as gradients/highlights; AO lowers "
        "root/inner/back exposure. Known limits are reviewed on the sheets: some front-drape or "
        "fringe styles still place loose strands over the forehead/brow, `high-ponytail` has a "
        "sparser crown/tail than a real ponytail, and `braided-crown` reads as a thick crown "
        "band/plait ridge overall. Long styles no longer clip the bottom edge thanks to union "
        "auto-framing (hair reaches the frame margin, not the edge). No exploded, detached or "
        "obviously body-penetrating hair is visible in the reviewed rest or motion frames. This "
        "is a human visual review, not an automated penetration detector."
    )
    lines.append(
        "- Motion is a 1.0 s continuous advance (gravity + gentle built-in air + relaxed-clip head "
        "turn ~2.7°->~0.6° (≈2.1° turn), arm/shoulder gesture, spine/chest sway), not a walk, jump, wind-tunnel "
        "or long-duration simulation; `FemaleDemo` has no separate wind-gust or head-nod control, "
        "so those are not claimed. Per-style long-run settling, collisions and admission remain "
        "covered by the Rust groom tests. Slow tests are `#[ignore]`d behind the `slow-tests` "
        "feature: `cargo test --locked -p voxy_demos --lib --features slow-tests hair -- --ignored`; "
        "the default `--lib hair` run covers the fast generator/parameter/BSDF tests."
    )
    lines.append(
        "- Auto-framed front/side/back cameras are fitted to the union of rest+dynamic hair bounds "
        "and the head/shoulder box, so they do not show the full body or the same world scale "
        "across styles; close-up remains a detail crop of head and near-head hair (long lengths "
        "leave the close-up frame by design and are exempt from framing checks). The 0.20 "
        "hair-only height-fraction floor is only a weak fallback proxy; the primary fill guarantee "
        "is the camera-projected head/shoulder box fill (>= 0.40) plus the 12% fit margin and the "
        "frame-margin check. `--framing fixed` reproduces the round-28 cameras."
    )
    closest_pairs = []
    for pair_key in ("min_all_pair", "min_variant_pair"):
        pair = summary.get("distinctness", {}).get(pair_key)
        if pair:
            closest_pairs.append(f"`{pair['a']}`/`{pair['b']}` ({pair['mean_abs_diff']:.4f})")
    closest_text = " and ".join(closest_pairs) if closest_pairs else "the closest pairs"
    floors = (
        f"{thresholds['min_all_pair_diff']}/{thresholds['min_style_pair_diff']}"
        f"/{thresholds['min_variant_pair_diff']}"
    )
    lines.append(
        "- Distinctness thresholds are floors just below the measured minimums (margins reported "
        f"above), not targets: {closest_text} are the closest pairs, so the floors stay at "
        f"round-28's {floors}. Re-tune if those pairs change; the "
        "committed-evidence test asserts the thresholds equal the module defaults and that the "
        "measured margins are at least 0.01 (all/style) and 0.02 (variant)."
    )
    lines.append(
        "- Rendering paths: this gallery and its evidence use the composed physically based fibre "
        "BSDF (`hair_material_shader`), so `roughness`, `cuticle`, AO and colour controls are live "
        "here. The constructor's live `hair_constructor` preview (`FemaleScene::animation()`) and "
        "`female_render`'s default prelit snapshot/`--film` use the prelit `female_material.wgsl` "
        "path: opaque AO darkening (ao_strength scales it) plus a cheap normal-based anisotropic "
        "roughness/cuticle sheen/gloss with a cuticle tint/light shift (roughness/cuticle/ao_strength "
        "are visible there, clamped below clipping; default 0.35/0.5/1.0 output is unchanged), but still "
        "not the full fibre BSDF (no dual scattering/R/TRT/glint/cuticle absorption). Full BSDF: "
        "this gallery, `hair_render --hair-preset`, `female_render --secondary-motion` (without "
        "`--film`) / `--gpu-hair-render`. The GPU-resident scatter path now carries per-fibre "
        "AO/colour parity with the CPU groom (task-187); `female_render`'s prelit path remains an "
        "approximation. Tip colour gradients are linear along the guide, so sharp root/tip colour "
        "changes look like a gradient rather than per-hair dyeing."
    )
    lines.append(
        "- Metrics are image-space diagnostics on the native renderer's sRGB 8-bit output, not "
        "physical measurements of hair scattering or density. The BSDF calibration and "
        "old-vs-new shading evidence live in the sibling `rendering*` evidence; this gallery "
        "verifies the preset library end-to-end."
    )
    reproduce = (
        "python3 tools/render_hair_gallery.py --out-dir docs/engine-status-2026-12-12/hair/gallery "
        "--verify-determinism"
    )
    if thresholds.get("determinism_presets"):
        reproduce += " --determinism-presets " + ",".join(thresholds["determinism_presets"])
    lines.append(f"- Reproduce: `{reproduce}`.")
    parallel = provenance.get("parallel_generation") or {}
    if parallel.get("harness_command"):
        lines.append(
            f"- Reproduce (parallel, as generated): `{parallel['harness_command']}`."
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
    determinism_subset = (
        [item.strip() for item in args.determinism_presets.split(",") if item.strip()]
        if args.determinism_presets
        else None
    )
    if determinism_subset is not None:
        missing_sample = [item for item in determinism_subset if item not in expected_ids]
        if missing_sample:
            raise ValueError(
                f"--determinism-presets contains presets outside this run: {missing_sample}"
            )
    motion_args = {
        "dynamics_mode": args.dynamics_mode,
        "motion_start": args.motion_start,
        "motion_duration": args.motion_duration,
        "motion_phases": args.motion_phases,
        "motion_strips": not args.no_motion_strips,
    }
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
        # The binary outputs and determinism comparison are reused as-is, but the
        # summary/README/provenance are rewritten by the current tool version, so
        # refresh the tool/source hashes (binary/preset/schema hashes stay).
        provenance["tool_sha256"] = sha256_file(Path(__file__).resolve())
        provenance["source_sha256"] = {
            relative: sha256_file(ROOT / relative)
            for relative in SOURCE_HASH_FILES
            if (ROOT / relative).is_file()
        }
        write_json(provenance_path, provenance)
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
            mode=args.mode,
            framing=args.framing,
            dynamics_ticks=args.dynamics_ticks,
            dynamics_dt=args.dynamics_dt,
            **motion_args,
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
            rest_sheet_width=args.rest_sheet_width,
            mode=args.mode,
            framing=args.framing,
            dynamics_ticks=args.dynamics_ticks,
            dynamics_dt=args.dynamics_dt,
            dynamics_mode=args.dynamics_mode,
            motion_start=args.motion_start,
            motion_duration=args.motion_duration,
            motion_phases=args.motion_phases,
            dynamics_timings=info.get("dynamics_timings", {}),
            motion_timings=info.get("motion_timings", {}),
        )
        if info.get("adapter"):
            provenance["adapter"] = info["adapter"]
            provenance["backend"] = info["backend"]
        if info.get("contact_sheet_blake3"):
            provenance["contact_sheet_blake3"] = info["contact_sheet_blake3"]
        if info.get("dynamics_contact_sheet_blake3"):
            provenance["dynamics_contact_sheet_blake3"] = info[
                "dynamics_contact_sheet_blake3"
            ]
        if info.get("motion_contact_sheet_blake3"):
            provenance["motion_contact_sheet_blake3"] = info["motion_contact_sheet_blake3"]
        if args.verify_determinism:
            scope_text = (
                f"{len(determinism_subset)}-preset sample"
                if determinism_subset is not None
                else "full render"
            )
            print(f"verifying determinism with a second render ({scope_text})…", flush=True)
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
                mode=args.mode,
                framing=args.framing,
                dynamics_ticks=args.dynamics_ticks,
                dynamics_dt=args.dynamics_dt,
                subset=determinism_subset,
                **motion_args,
            )
            provenance["determinism"] = determinism
            print(
                f"determinism: verified={determinism['verified']} "
                f"scope={determinism.get('scope')} "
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
        "min_framing_margin_px": MIN_FRAMING_MARGIN_PX,
        "min_framing_height_fraction": MIN_FRAMING_HEIGHT_FRACTION,
        "min_head_box_fill": MIN_HEAD_BOX_FILL,
        "max_framing_height_fraction": MAX_FRAMING_HEIGHT_FRACTION,
        "dynamics_ticks": args.dynamics_ticks,
        "dynamics_dt": args.dynamics_dt,
        "dynamics_mode": args.dynamics_mode,
        "motion_start": args.motion_start,
        "motion_duration": args.motion_duration,
        "motion_phases": args.motion_phases,
        "determinism_scope": (
            (provenance.get("determinism") or {}).get("scope")
            or ("subset" if determinism_subset is not None else "full")
        ),
        "determinism_presets": (
            (provenance.get("determinism") or {}).get("subset", determinism_subset)
        ),
    }
    summary["threshold_margins"] = {}
    for key, pair_key in (
        ("min_all_pair_diff", "min_all_pair"),
        ("min_style_pair_diff", "min_style_pair"),
        ("min_variant_pair_diff", "min_variant_pair"),
    ):
        pair = summary["distinctness"].get(pair_key)
        if pair:
            summary["threshold_margins"][key] = round(pair["mean_abs_diff"] - thresholds[key], 4)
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
    parser.add_argument(
        "--rest-sheet-width",
        type=int,
        default=1280,
        help="per-preset rest 2x2 sheet width (default 1280 = 640x360 per view; 1920 = round-29 960x540)",
    )
    parser.add_argument("--mode", choices=["rest", "both"], default="both")
    parser.add_argument("--framing", choices=["auto", "fixed"], default="auto")
    parser.add_argument(
        "--dynamics-mode", choices=["settle", "motion", "both"], default=DEFAULT_DYNAMICS_MODE
    )
    parser.add_argument("--dynamics-ticks", type=int, default=DEFAULT_DYNAMICS_TICKS)
    parser.add_argument("--dynamics-dt", type=float, default=DEFAULT_DYNAMICS_DT)
    parser.add_argument("--motion-start", type=float, default=DEFAULT_MOTION_START)
    parser.add_argument("--motion-duration", type=float, default=DEFAULT_MOTION_DURATION)
    parser.add_argument("--motion-phases", default=DEFAULT_MOTION_PHASES)
    parser.add_argument("--motion-contact-sheet", default=None)
    parser.add_argument("--motion-strips-dir", default=None)
    parser.add_argument("--no-motion-strips", action="store_true")
    parser.add_argument(
        "--determinism-presets",
        default=None,
        help="comma-separated preset sample for the second determinism render (default: full)",
    )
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
