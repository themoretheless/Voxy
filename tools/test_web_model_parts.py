#!/usr/bin/env python3
"""Headless Chromium E2E for `editor.model-part.v1` selection in project games.

Loads the deterministic model-parts `.vpak` through the real web/game.html page,
drives fixed ticks and verifies both WebGPU and WebGL render:
- whole-model certified static LOD with whole-near base / whole-far coarse telemetry;
- direct part selection (vmodel node 2 green, raw GLB node 1 red) without whole-model leakage;
- expanded hierarchy container (node 4294967295) drawing nothing while children draw parts;
- an empty container drawing nothing.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

if __package__:
    from .test_web_browser import WEB, runtime_hashes
    from .test_web_vmodel import (
        DEFAULT_BROWSERS, EXPECTED_BACKENDS, browser, decode_png, discover_browser,
        read_browser_version, serve_project,
    )
else:
    from test_web_browser import WEB, runtime_hashes
    from test_web_vmodel import (
        DEFAULT_BROWSERS, EXPECTED_BACKENDS, browser, decode_png, discover_browser,
        read_browser_version, serve_project,
    )

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FIXTURE = ROOT / "docs/engine-status-2026-12-12/vmodel/parts/browser-model-parts.vpak"
REQUIRED_ENTRIES = [
    "project.voxy", "assets.json", "main.scene.json", "model.vmodel",
    "base.glb", "proof.lod",
]
MAX_PART = 4294967295
# Camera: target [0,0,0], distance 8, perspective vertical_fov 60 degrees.
CAMERA_DISTANCE = 8.0
HALF_FOV_TANGENT = 0.5773502691896257


def world_box(center, half_width, half_height, canvas):
    """Screen-space pixel rectangle for a world XY box on the z=0 plane."""
    width, height = canvas["backingWidth"], canvas["backingHeight"]
    px_per_unit = (height / 2.0) / (CAMERA_DISTANCE * HALF_FOV_TANGENT)
    cx, cy = width / 2.0, height / 2.0
    left = int(cx + (center[0] - half_width) * px_per_unit)
    right = int(cx + (center[0] + half_width) * px_per_unit)
    top = int(cy - (center[1] + half_height) * px_per_unit)
    bottom = int(cy - (center[1] - half_height) * px_per_unit)
    return [left, top, right, bottom]


def color_masks(data):
    width, height, channels, rows = decode_png(data)
    red = bytearray(width * height)
    green = bytearray(width * height)
    for y, row in enumerate(rows):
        for x in range(width):
            offset = x * channels
            r, g, b = row[offset:offset + 3]
            if r >= 70 and r >= 1.4 * g and r >= 1.4 * b:
                red[y * width + x] = 1
            elif g >= 70 and g >= 1.4 * r and g >= 1.4 * b:
                green[y * width + x] = 1
    return width, height, red, green


def components(width, height, mask):
    found = []
    for start in range(width * height):
        if not mask[start]:
            continue
        mask[start] = 0
        stack = [start]
        area = 0
        min_x = min_y = None
        max_x = max_y = None
        while stack:
            position = stack.pop()
            y, x = divmod(position, width)
            area += 1
            min_x = x if min_x is None else min(min_x, x)
            max_x = x if max_x is None else max(max_x, x)
            min_y = y if min_y is None else min(min_y, y)
            max_y = y if max_y is None else max(max_y, y)
            for neighbor in (
                position - 1 if x > 0 else -1,
                position + 1 if x + 1 < width else -1,
                position - width if y > 0 else -1,
                position + width if y + 1 < height else -1,
            ):
                if neighbor >= 0 and mask[neighbor]:
                    mask[neighbor] = 0
                    stack.append(neighbor)
        if area >= 10:
            found.append({
                "pixels": area,
                "x": min_x,
                "y": min_y,
                "width": max_x - min_x + 1,
                "height": max_y - min_y + 1,
            })
    found.sort(key=lambda component: component["pixels"], reverse=True)
    return found


def count_mask(mask, width, rect):
    left, top, right, bottom = rect
    total = 0
    for y in range(max(0, top), min(mask_height(mask, width), bottom)):
        row = y * width
        for x in range(max(0, left), min(width, right)):
            total += mask[row + x]
    return total


def mask_height(mask, width):
    return len(mask) // width


def image_report(data):
    width, height, red, green = color_masks(data)
    red_pixels = sum(red)
    green_pixels = sum(green)
    red_components = components(width, height, red)
    green_components = components(width, height, green)
    if not red_components or not green_components:
        raise ValueError("expected both red and green model pixels")
    return {
        "width": width,
        "height": height,
        "red_pixels": red_pixels,
        "green_pixels": green_pixels,
        "red_components": red_components,
        "green_components": green_components,
        "_masks": (red, green),
    }


def lod_state(lod, label):
    if not isinstance(lod, dict) or not isinstance(lod.get("instances"), list):
        raise ValueError(f"{label}: state missing lod selection telemetry")
    policy = lod.get("policy", {})
    if policy.get("target_pixels") != 1.0 or policy.get("hysteresis") != 0.15:
        raise ValueError(f"{label}: unexpected LOD policy {policy}")
    instances = {item.get("object"): item for item in lod["instances"]}
    if set(instances) != {"whole-near", "whole-far"}:
        raise ValueError(
            f"{label}: selected parts must not appear as whole-model LOD instances: "
            f"{sorted(instances)}")
    near = instances["whole-near"]
    far = instances["whole-far"]
    for name, item, desired, selected in (
        ("whole-near", near, 0, 0),
        ("whole-far", far, 1, 1),
    ):
        if item.get("desired") != desired or item.get("selected") != selected:
            raise ValueError(
                f"{label}: {name} expected desired={desired} selected={selected}, got {item}")
        errors = item.get("level_errors_px")
        if not isinstance(errors, list) or len(errors) != 2 or errors[0] != 0.0:
            raise ValueError(f"{label}: {name} missing two certified level errors: {item}")
        if item.get("resident") != [True, True]:
            raise ValueError(f"{label}: {name} expected shared certified residency: {item}")
    near_error = near["level_errors_px"][1]
    far_error = far["level_errors_px"][1]
    if not near_error > 1.15:
        raise ValueError(f"{label}: near coarse error {near_error}px must stay above 1.15px")
    if not 0.0 < far_error <= 0.85:
        raise ValueError(f"{label}: far coarse error {far_error}px must be in (0, 0.85]px")
    return near_error, far_error


def assert_regions(report, label, canvas):
    red, green = report["_masks"]
    width = report["width"]
    boxes = {
        # object: (world center, half width, half height, expected colors)
        "part-direct": ([5.8, 0.9], 0.75, 0.75, {"green": True, "red": False}),
        "part-raw": ([-5.8, -2.6], 0.75, 0.75, {"red": True, "green": False}),
        "hier-left": ([-0.3, -3.2], 0.75, 0.75, {"red": True, "green": False}),
        "hier-right": ([3.3, -3.2], 0.75, 0.75, {"green": True, "red": False}),
        "container-empty": ([2.4, 2.4], 1.1, 0.6, {"red": False, "green": False}),
    }
    region_report = {}
    for name, (center, hw, hh, expected) in boxes.items():
        rect = world_box(center, hw, hh, canvas)
        red_count = count_mask(red, width, rect)
        green_count = count_mask(green, width, rect)
        region_report[name] = {"rect": rect, "red": red_count, "green": green_count}
        if expected["red"] and red_count < 60:
            raise ValueError(f"{label}: {name} expected red part pixels, got {red_count} {rect}")
        if expected["green"] and green_count < 60:
            raise ValueError(f"{label}: {name} expected green part pixels, got {green_count} {rect}")
        if not expected["red"] and red_count != 0:
            raise ValueError(
                f"{label}: {name} leaked red whole-model pixels ({red_count}) {rect}")
        if not expected["green"] and green_count != 0:
            raise ValueError(
                f"{label}: {name} leaked green whole-model pixels ({green_count}) {rect}")
    return region_report


def run_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    capture = folder / "capture.png"
    state_path = folder / "state.json"
    for path in (capture, state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node,
            str(WEB / "tests/project-model-parts.mjs"),
            port,
            f"{url}?backend={backend}",
            str(fixture),
            str(state_path),
            str(capture),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(
                command, stdout=log, stderr=subprocess.STDOUT, check=True,
                timeout=args.timeout,
                env=dict(os.environ, VOXY_WEB_HEADED="0"),
            )
    state = json.loads(state_path.read_bytes())
    if state.get("backend") != EXPECTED_BACKENDS[backend]:
        raise ValueError(
            f"backend {backend} reported {state.get('backend')} instead of {EXPECTED_BACKENDS[backend]}")
    if state.get("package") != fixture.name:
        raise ValueError(f"unexpected loaded package {state.get('package')}")
    if state.get("ticks", 0) <= 0:
        raise ValueError("no simulation ticks advanced")
    canvas = state.get("canvas", {})
    if canvas.get("backingWidth", 0) < 320 or canvas.get("backingHeight", 0) < 240:
        raise ValueError(f"unexpected canvas size {canvas}")
    expected_parts = [
        {"id": "container-empty", "model": "mesh", "node": MAX_PART},
        {"id": "hier-left", "model": "mesh", "node": 1},
        {"id": "hier-right", "model": "mesh", "node": 2},
        {"id": "hierarchy", "model": "mesh", "node": MAX_PART},
        {"id": "part-direct", "model": "mesh", "node": 2},
        {"id": "part-raw", "model": "raw", "node": 1},
    ]
    if state.get("parts") != expected_parts:
        raise ValueError(f"unexpected captured model parts {state.get('parts')}")
    near_error, far_error = lod_state(state.get("lod"), "posed")
    data = capture.read_bytes()
    report = image_report(data)
    masks = report.pop("_masks")
    del masks
    red_components = report["red_components"]
    green_components = report["green_components"]
    if len(red_components) != 4:
        raise ValueError(
            f"expected four red part components (whole-near, whole-far, part-raw, hier-left): "
            f"{red_components}")
    if len(green_components) != 4:
        raise ValueError(
            f"expected four green part components (whole-near, whole-far, part-direct, "
            f"hier-right): {green_components}")
    # Reconstruct masks for region assertions from the capture.
    width, height, red, green = color_masks(data)
    regions = assert_regions(
        {"width": width, "height": height, "_masks": (red, green)},
        "posed", state["canvas"])
    return {
        "passed": True,
        "backend": state["backend"],
        "browser_version": version,
        "lod": {
            "policy": {"target_pixels": 1.0, "hysteresis": 0.15},
            "near_coarse_error_px": near_error,
            "far_coarse_error_px": far_error,
            "instances": [item["object"] for item in state["lod"]["instances"]],
        },
        "parts": state["parts"],
        "regions": regions,
        "state": state,
        "capture": {
            "sha256": hashlib.sha256(data).hexdigest(),
            "bytes": len(data),
            "path": str(capture.relative_to(output)),
            **report,
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", type=Path, help="Chromium browser executable")
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--fixture", type=Path, default=DEFAULT_FIXTURE)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm",
                 args.fixture, WEB / "game.html", WEB / "tests/project-model-parts.mjs"):
        if not item.is_file():
            parser.error(f"missing required file: {item}")
    backends = [value.strip() for value in args.backends.split(",") if value.strip()]
    if not backends or set(backends) - set(EXPECTED_BACKENDS):
        parser.error("--backends must list webgpu and/or webgl")
    try:
        browser_path = discover_browser(args.browser)
    except OSError as error:
        parser.error(str(error))
    args.output.mkdir(parents=True, exist_ok=True)
    fixture_bytes = args.fixture.read_bytes()
    missing = [name for name in REQUIRED_ENTRIES if name.encode() not in fixture_bytes]
    if missing:
        parser.error(f"fixture package is missing entries: {', '.join(missing)}")
    report = {
        "passed": False,
        "browser": {"executable": str(browser_path)},
        "runtime": runtime_hashes(args.pkg),
        "fixture": {
            "path": str(args.fixture),
            "bytes": args.fixture.stat().st_size,
            "sha256": hashlib.sha256(fixture_bytes).hexdigest(),
            "verified_entries": REQUIRED_ENTRIES,
        },
        "results": {},
    }
    with serve_project(args.pkg, args.fixture) as url:
        for backend in backends:
            try:
                result = run_backend(args, browser_path, args.fixture, url, backend, args.output)
                if not report["browser"].get("version"):
                    report["browser"]["version"] = result["browser_version"]
            except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
                print(f"{backend}: {error}", flush=True)
                logs = []
                for name in ("test.log", "browser.log"):
                    path = args.output / backend / name
                    if path.is_file():
                        logs.append(f"--- {name} ---\n" + path.read_text(errors="replace")[-4000:])
                result = {
                    "passed": False,
                    "error": f"{type(error).__name__}: {error}",
                    "logs": "\n".join(logs),
                }
            report["results"][backend] = result
            print(backend, "PASS" if result["passed"] else "FAIL", flush=True)
    passed = report["results"] and all(row["passed"] for row in report["results"].values())
    if passed and len(backends) > 1:
        hashes = {row["capture"]["sha256"] for row in report["results"].values()}
        if len(hashes) != 1:
            report["capture_mismatch"] = sorted(hashes)
            passed = False
            print("capture hashes differ between backends", flush=True)
    report["passed"] = bool(passed)
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
