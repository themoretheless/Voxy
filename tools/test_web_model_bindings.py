#!/usr/bin/env python3
"""Headless Chromium E2E for round-27 model bindings.

Modes:
- `textures`: textured certified `.vmodel` fixtures over embedded-texture GLB
  (auto whole binding) and OBJ (recipe `texture` binding); verifies base/coarse
  levels keep the same texture in WebGPU/WebGL and LOD telemetry.
- `part-lod`: per-part certified static LOD (`--certify-lod --part` and recipe
  `parts`); verifies per-part level selection/fallback for near/far parts and
  the un-certified raw-GLB base fallback.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

if __package__:
    from .test_web_browser import WEB, runtime_hashes
    from .test_web_model_parts import color_masks, components, count_mask, world_box
    from .test_web_vmodel import (
        EXPECTED_BACKENDS, browser, discover_browser, read_browser_version, serve_project,
    )
else:
    from test_web_browser import WEB, runtime_hashes
    from test_web_model_parts import color_masks, components, count_mask, world_box
    from test_web_vmodel import (
        EXPECTED_BACKENDS, browser, discover_browser, read_browser_version, serve_project,
    )

ROOT = Path(__file__).resolve().parents[1]
VM = ROOT / "docs/engine-status-2026-12-12/vmodel"
MODES = {
    "textures": {
        "fixture": VM / "textured/browser-textured-vmodel.vpak",
        "entries": ["base.glb", "base.obj", "tex.png", "model.vmodel", "obj.vmodel",
                    "proof.lod", "obj.lod", "main.scene.json"],
        "objects": ["camera", "gltf-far", "gltf-near", "obj-far", "obj-near", "sun"],
        "lod": {"gltf-near": (0, 0), "obj-near": (0, 0),
                "gltf-far": (1, 1), "obj-far": (1, 1)},
        # name: (center, half width, half height, expected red, expected green)
        "regions": {
            "gltf-near-left": ([-4.6, 0.5], 0.8, 1.8, True, False),
            "gltf-near-right": ([-2.6, 0.5], 0.8, 1.8, False, True),
            "obj-near-left": ([2.6, 0.5], 0.8, 1.8, True, False),
            "obj-near-right": ([4.6, 0.5], 0.8, 1.8, False, True),
            "gltf-far-left": ([-5.125, -3.6], 0.1, 0.18, True, False),
            "gltf-far-right": ([-4.875, -3.6], 0.1, 0.18, False, True),
            "obj-far-left": ([4.875, -3.6], 0.1, 0.18, True, False),
            "obj-far-right": ([5.125, -3.6], 0.1, 0.18, False, True),
        },
        "min_pixels": {"gltf-near": 300, "obj-near": 300, "gltf-far": 20, "obj-far": 20},
    },
    "part-lod": {
        "fixture": VM / "parts-lod/browser-parts-lod.vpak",
        "entries": ["base.glb", "model.vmodel", "proof.lod", "left.lod", "right.lod",
                    "main.scene.json"],
        "objects": ["camera", "part-fallback", "part-far", "part-near", "sun"],
        "lod": {"part-near": (0, 0), "part-far": (1, 1)},
        # Separate per-part bundles: the near part only requests LOD0, so its
        # coarse level is evicted; the far part keeps both levels resident.
        "residency": {"part-near": [True, False], "part-far": [True, True]},
        "regions": {
            "part-near": ([3.6, 0.5], 2.0, 2.0, False, True),
            "part-far": ([-5.5, -3.7], 0.4, 0.4, True, False),
            "part-fallback": ([-3.6, 0.5], 2.0, 2.0, False, True),
        },
        "min_pixels": {"part-near": 200, "part-far": 20, "part-fallback": 200},
    },
}
VIEW = {"gltf-near": "mesh", "obj-near": "obj", "gltf-far": "mesh", "obj-far": "obj"}
PARTS = {"part-near": 2, "part-far": 1, "part-fallback": 2}


def validate(mode, state, data):
    spec = MODES[mode]
    if state.get("package") != spec["fixture"].name:
        raise ValueError(f"unexpected package {state.get('package')}")
    if state.get("ticks", 0) <= 0:
        raise ValueError("no simulation ticks advanced")
    objects = state.get("objects", [])
    if [row["id"] for row in objects] != spec["objects"]:
        raise ValueError(f"unexpected objects: {[row['id'] for row in objects]}")
    rendered = [row for row in objects if row["model"] is not None]
    if mode == "textures":
        for row in rendered:
            if row["part"] is not None:
                raise ValueError(f"textures fixture must not select parts: {row}")
            if row["model"] != VIEW.get(row["id"]):
                raise ValueError(f"unexpected model binding: {row}")
    else:
        expected = {"part-lod": {"part-near": ("mesh", 2), "part-far": ("mesh", 1),
                                 "part-fallback": ("raw", 2)}}
        for row in rendered:
            if (row["model"], row["part"]) != expected["part-lod"].get(row["id"], (None, None)):
                raise ValueError(f"unexpected part binding: {row}")
    canvas = state.get("canvas", {})
    if canvas.get("backingWidth", 0) < 320 or canvas.get("backingHeight", 0) < 240:
        raise ValueError(f"canvas too small: {canvas}")
    lod = state.get("lod")
    if not isinstance(lod, dict) or lod.get("policy") != {"target_pixels": 1.0, "hysteresis": 0.15}:
        raise ValueError(f"unexpected lod policy: {lod}")
    instances = {row["object"]: row for row in lod.get("instances", [])}
    if set(instances) != set(spec["lod"]):
        raise ValueError(f"unexpected LOD instances: {sorted(instances)}")
    near_errors = []
    far_errors = []
    for name, (desired, selected) in spec["lod"].items():
        row = instances[name]
        if row.get("desired") != desired or row.get("selected") != selected:
            raise ValueError(f"{name}: expected desired={desired} selected={selected}, got {row}")
        errors = row.get("level_errors_px")
        if not isinstance(errors, list) or len(errors) != 2 or errors[0] != 0.0:
            raise ValueError(f"{name}: missing two certified level errors: {row}")
        expected_residency = spec.get("residency", {}).get(name, [True, True])
        if row.get("resident") != expected_residency:
            raise ValueError(
                f"{name}: expected residency {expected_residency}: {row}")
        if desired == 0:
            if not errors[1] > 1.15:
                raise ValueError(f"{name}: near coarse error {errors[1]}px must stay above 1.15px")
            near_errors.append(errors[1])
        else:
            if not 0.0 < errors[1] <= 0.85:
                raise ValueError(f"{name}: far coarse error {errors[1]}px must be in (0, 0.85]px")
            far_errors.append(errors[1])
        if mode == "part-lod":
            if row.get("part") != PARTS.get(name):
                raise ValueError(f"{name}: missing/wrong part telemetry: {row}")
        elif "part" in row:
            raise ValueError(f"{name}: whole-model LOD row must not carry part: {row}")
    width, height, red, green = color_masks(data)
    red_pixels = sum(red)
    green_pixels = sum(green)
    red_components = components(width, height, bytearray(red))
    green_components = components(width, height, bytearray(green))
    if red_pixels == 0 or green_pixels == 0:
        raise ValueError(f"expected textured red and green pixels, got {red_pixels}/{green_pixels}")
    regions = {}
    for name, (center, hw, hh, want_red, want_green) in spec["regions"].items():
        rect = world_box(center, hw, hh, canvas)
        red_count = count_mask(red, width, rect)
        green_count = count_mask(green, width, rect)
        regions[name] = {"rect": rect, "red": red_count, "green": green_count}
        limit = spec["min_pixels"].get(name.split("-left")[0].split("-right")[0], 20)
        if want_red and red_count < limit:
            raise ValueError(f"{name}: expected red pixels >= {limit}, got {red_count} {rect}")
        if want_green and green_count < limit:
            raise ValueError(f"{name}: expected green pixels >= {limit}, got {green_count} {rect}")
        if not want_red and red_count != 0:
            raise ValueError(f"{name}: leaked red pixels ({red_count}) {rect}")
        if not want_green and green_count != 0:
            raise ValueError(f"{name}: leaked green pixels ({green_count}) {rect}")
    return {
        "passed": True,
        "backend": state["backend"],
        "lod": {
            "near_coarse_errors_px": near_errors,
            "far_coarse_errors_px": far_errors,
            "instances": sorted(instances),
        },
        "regions": regions,
        "capture": {
            "sha256": hashlib.sha256(data).hexdigest(),
            "bytes": len(data),
            "width": width,
            "height": height,
            "red_pixels": red_pixels,
            "green_pixels": green_pixels,
            "red_components": len(red_components),
            "green_components": len(green_components),
        },
    }


def run_backend(args, mode, browser_path, fixture, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    capture = folder / "capture.png"
    state_path = folder / "state.json"
    for path in (capture, state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node, str(WEB / "tests/project-model-inspect.mjs"), port,
            f"{url}?backend={backend}", str(fixture), str(state_path), str(capture),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True,
                           timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    if state.get("backend") != EXPECTED_BACKENDS[backend]:
        raise ValueError(f"backend {backend} reported {state.get('backend')}")
    if state.get("cameraTarget") != [0, 0, 0]:
        raise ValueError(f"unexpected camera target {state.get('cameraTarget')}")
    data = capture.read_bytes()
    result = validate(mode, state, data)
    result["browser_version"] = version
    result["state"] = state
    result["capture"]["path"] = str(capture.relative_to(output))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=tuple(MODES), required=True)
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--fixture", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    spec = MODES[args.mode]
    fixture = args.fixture or spec["fixture"]
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm", fixture,
                 WEB / "game.html", WEB / "tests/project-model-inspect.mjs"):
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
    fixture_bytes = fixture.read_bytes()
    missing = [name for name in spec["entries"] if name.encode() not in fixture_bytes]
    if missing:
        parser.error(f"fixture package is missing entries: {', '.join(missing)}")
    report = {
        "passed": False,
        "mode": args.mode,
        "browser": {"executable": str(browser_path)},
        "runtime": runtime_hashes(args.pkg),
        "fixture": {
            "path": str(fixture),
            "bytes": fixture.stat().st_size,
            "sha256": hashlib.sha256(fixture_bytes).hexdigest(),
            "verified_entries": spec["entries"],
        },
        "results": {},
    }
    with serve_project(args.pkg, fixture) as url:
        for backend in backends:
            try:
                result = run_backend(args, args.mode, browser_path, fixture, url, backend,
                                     args.output)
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
