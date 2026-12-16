#!/usr/bin/env python3
"""Headless Chromium E2E for browser decal textures and runtime trigger decals.

Loads docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak through
web/game.html, drives fixed ticks and verifies textured decals, UV orientation,
per-texture groups, untextured/missing/invalid fallbacks and the lifetime and
expiry of a trigger-spawned decal on WebGPU and WebGL.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys

if __package__:
    from .test_web_vmodel import (
        EXPECTED_BACKENDS,
        WEB,
        browser,
        decode_png,
        discover_browser,
        read_browser_version,
        runtime_hashes,
        serve_project,
    )
else:
    from test_web_vmodel import (
        EXPECTED_BACKENDS,
        WEB,
        browser,
        decode_png,
        discover_browser,
        read_browser_version,
        runtime_hashes,
        serve_project,
    )

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FIXTURE = ROOT / "docs/engine-status-2026-12-12/vmodel/decals/browser-decals.vpak"
REQUIRED_ENTRIES = [
    "project.voxy",
    "assets.json",
    "main.scene.json",
    "textures/burn.png",
    "textures/soot.png",
    "textures/trigger.png",
    "textures/broken.png",
]


def classify(r: int, g: int, b: int) -> str:
    if r >= 100 and r >= 1.5 * g and r >= 1.5 * b:
        return "red"
    if g >= 100 and g >= 1.5 * r and g >= 1.5 * b:
        return "green"
    if b >= 100 and b >= 1.4 * r and b >= 1.25 * g:
        return "blue"
    if r >= 100 and g >= 100 and b < 90:
        return "yellow"
    if r >= 100 and b >= 100 and g < 90:
        return "magenta"
    if g >= 100 and b >= 100 and r < 90:
        return "cyan"
    return "other"


def region_pixels(data: bytes, width: int, height: int, center: list[float],
                  size: float, margin: float = 0.12):
    """Project a world-space XY decal quad into the 960x540 canvas capture."""
    # OrbitView camera: eye (0,0,6.5), 60 degrees vertical FOV.
    distance = 6.5
    half_h = distance * math.tan(math.radians(30.0))
    half_w = half_h * width / height
    x0, y0 = center
    def px(x: float, y: float):
        return (
            int(round((x / half_w * 0.5 + 0.5) * width)),
            int(round((0.5 - y / half_h * 0.5) * height)),
        )
    left, top = px(x0 - size / 2, y0 + size / 2)
    right, bottom = px(x0 + size / 2, y0 - size / 2)
    inset_x = max(1, int((right - left) * margin))
    inset_y = max(1, int((bottom - top) * margin))
    return None, None, (left + inset_x, top + inset_y, right - inset_x, bottom - inset_y)


def count_colors(data: bytes, box) -> dict[str, int]:
    width, height, channels, rows = decode_png(data)
    x0, y0, x1, y1 = box
    counts: dict[str, int] = {}
    for y in range(max(0, y0), min(height, y1)):
        row = rows[y]
        for x in range(max(0, x0), min(width, x1)):
            offset = x * channels
            r, g, b = row[offset:offset + 3]
            name = classify(r, g, b)
            counts[name] = counts.get(name, 0) + 1
    return counts


def changed_pixels(before: bytes, after: bytes):
    wa, ha, ca, ra = decode_png(before)
    wb, hb, cb, rb = decode_png(after)
    if (wa, ha) != (wb, hb):
        raise ValueError("capture dimensions differ")
    changed = []
    for y in range(ha):
        for x in range(wa):
            ia = x * ca
            ib = x * cb
            if ra[y][ia:ia + 3] != rb[y][ib:ib + 3]:
                changed.append((x, y))
    if not changed:
        return 0, None
    xs = [point[0] for point in changed]
    ys = [point[1] for point in changed]
    return len(changed), {"x": min(xs), "y": min(ys), "width": max(xs) - min(xs) + 1,
                          "height": max(ys) - min(ys) + 1}


def run_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    initial = folder / "initial.png"
    late = folder / "late.png"
    state_path = folder / "state.json"
    for path in (initial, late, state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node,
            str(WEB / "tests/project-decals.mjs"),
            port,
            f"{url}?backend={backend}",
            str(fixture),
            str(state_path),
            str(initial),
            str(late),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True,
                           timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    if state.get("backend") != EXPECTED_BACKENDS[backend]:
        raise ValueError(f"backend mismatch: {state.get('backend')}")
    if state.get("ticks", 0) <= state.get("firstTicks", 0):
        raise ValueError("decal ticks did not advance")
    initial_bytes = initial.read_bytes()
    late_bytes = late.read_bytes()
    width, height, _, _ = decode_png(initial_bytes)
    # World decal centers and sizes from make_fixture.py.
    regions = {
        "burn": ([-3.6, 1.25], 2.0),
        "soot": ([-0.9, 1.25], 2.0),
        "untextured": ([1.8, 1.25], 2.0),
        "missing": ([-3.6, -1.35], 2.0),
        "broken": ([3.0, -1.35], 1.8),
        "trigger": ([0.5, -1.35], 2.0),
    }
    boxes = {}
    initial_counts = {}
    late_counts = {}
    for name, (center, size) in regions.items():
        _, _, box = region_pixels(initial_bytes, width, height, center, size)
        boxes[name] = box
        initial_counts[name] = count_colors(initial_bytes, box)
        late_counts[name] = count_colors(late_bytes, box)
    # Texel orientation on the burn quad: screen TL red, TR green, BL blue, BR yellow.
    bx0, by0, bx1, by1 = boxes["burn"]
    mx = (bx0 + bx1) // 2
    my = (by0 + by1) // 2
    quadrants = {
        "tl": count_colors(initial_bytes, (bx0, by0, mx, my)),
        "tr": count_colors(initial_bytes, (mx, by0, bx1, my)),
        "bl": count_colors(initial_bytes, (bx0, my, mx, by1)),
        "br": count_colors(initial_bytes, (mx, my, bx1, by1)),
    }
    expected_quadrants = {"tl": "red", "tr": "green", "bl": "blue", "br": "yellow"}
    for quadrant, color in expected_quadrants.items():
        counts = quadrants[quadrant]
        if counts.get(color, 0) < 400:
            raise ValueError(f"burn {quadrant} expected {color} texels, got {counts}")
    if initial_counts["soot"].get("magenta", 0) < 1000:
        raise ValueError(f"soot magenta texture missing: {initial_counts['soot']}")
    if initial_counts["untextured"].get("yellow", 0) < 1000:
        raise ValueError(f"untextured yellow fallback missing: {initial_counts['untextured']}")
    if initial_counts["missing"].get("blue", 0) < 1000:
        raise ValueError(f"missing texture white fallback not blue: {initial_counts['missing']}")
    if initial_counts["broken"].get("green", 0) < 700:
        raise ValueError(f"broken texture white fallback not green: {initial_counts['broken']}")
    if initial_counts["trigger"].get("cyan", 0) < 700:
        raise ValueError(f"trigger-spawned cyan decal missing: {initial_counts['trigger']}")
    if late_counts["trigger"].get("cyan", 0) > 20:
        raise ValueError(f"trigger decal did not expire: {late_counts['trigger']}")
    # Static decals and fallbacks must be byte-identical before/after the trigger expires.
    changed, bbox = changed_pixels(initial_bytes, late_bytes)
    if changed < 1000 or bbox is None:
        raise ValueError(f"expiry produced too few changed pixels: {changed}")
    tx0, ty0, tx1, ty1 = boxes["trigger"]
    if bbox["x"] < tx0 - 40 or bbox["y"] < ty0 - 40 or bbox["x"] + bbox["width"] > tx1 + 40 or bbox["y"] + bbox["height"] > ty1 + 40:
        raise ValueError(f"expiry changed pixels outside trigger region: {bbox} vs {boxes['trigger']}")
    return {
        "passed": True,
        "backend": state["backend"],
        "browser_version": version,
        "ticks": state["ticks"],
        "first_ticks": state["firstTicks"],
        "state": state,
        "captures": {
            "initial": {"sha256": hashlib.sha256(initial_bytes).hexdigest(), "bytes": len(initial_bytes),
                        "path": str(initial.relative_to(output))},
            "late": {"sha256": hashlib.sha256(late_bytes).hexdigest(), "bytes": len(late_bytes),
                     "path": str(late.relative_to(output))},
        },
        "regions": {name: {"box": list(boxes[name]), "initial": initial_counts[name], "late": late_counts[name]}
                    for name in regions},
        "burn_quadrants": quadrants,
        "expiry_changed": {"pixels": changed, "bbox": bbox},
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
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm", args.fixture,
                 WEB / "game.html", WEB / "tests/project-decals.mjs"):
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
        "fixture": {"path": str(args.fixture), "bytes": len(fixture_bytes),
                    "sha256": hashlib.sha256(fixture_bytes).hexdigest(),
                    "verified_entries": REQUIRED_ENTRIES},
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
                folder = args.output / backend
                for name in ("test.log", "browser.log"):
                    path = folder / name
                    if path.is_file():
                        logs.append(f"--- {name} ---\n" + path.read_text(errors="replace")[-4000:])
                result = {"passed": False, "error": f"{type(error).__name__}: {error}", "logs": "\n".join(logs)}
            report["results"][backend] = result
            print(backend, "PASS" if result["passed"] else "FAIL", flush=True)
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
