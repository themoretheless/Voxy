#!/usr/bin/env python3
"""Headless Chromium E2E for static and skinned certified .vmodel LOD.

Loads a deterministic .vpak through the real web/game.html page, drives fixed
ticks through the game clock and verifies WebGPU and WebGL render the near/far
.vmodel instances, select the expected base/coarse levels and stream level 1.
Skinned mode additionally asserts pose movement between two captures.
"""
import argparse
from contextlib import contextmanager
from functools import partial
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import threading
import time
import zlib

if __package__:
    from .test_web_browser import Handler, WEB, runtime_hashes
else:
    from test_web_browser import Handler, WEB, runtime_hashes

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FIXTURES = {
    "static": ROOT / "docs/engine-status-2026-12-12/vmodel/browser-vmodel.vpak",
    "skinned": ROOT / "docs/engine-status-2026-12-12/vmodel/skinned/browser-skinned-vmodel.vpak",
    "morph-lod": ROOT / "docs/engine-status-2026-12-12/vmodel/morph-lod/browser-morph-lod-vmodel.vpak",
}
REQUIRED_ENTRIES = {
    "static": [
        "project.voxy", "assets.json", "main.scene.json", "model.vmodel",
        "base.obj", "proof.lod", "base.obj.import.json", "model.vmodel.import.json",
    ],
    "skinned": [
        "project.voxy", "assets.json", "main.scene.json", "model.vmodel",
        "base.glb", "proof.lod", "base.glb.import.json", "model.vmodel.import.json",
    ],
    "morph-lod": [
        "project.voxy", "assets.json", "main.scene.json", "model.vmodel",
        "base.glb", "proof.lod", "base.glb.import.json", "model.vmodel.import.json",
    ],
}
DEFAULT_BROWSERS = (
    "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary",
    "/Applications/Google Chrome Dev.app/Contents/MacOS/Google Chrome Dev",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
)
EXPECTED_BACKENDS = {"webgpu": "BrowserWebGpu", "webgl": "Gl"}


def discover_browser(explicit):
    if explicit:
        path = Path(explicit)
        if not path.is_file():
            raise OSError(f"browser not found: {path}")
        return path
    configured = os.environ.get("VOXY_WEB_BROWSER")
    candidates = ([configured] if configured else []) + list(DEFAULT_BROWSERS)
    for candidate in candidates:
        path = Path(candidate)
        if path.is_file():
            return path
    raise OSError("no Chromium browser found; pass --browser")


@contextmanager
def browser(executable, log):
    """Disposable headless profile matching test_web_browser, with sandbox opt-out.

    The headless qualification shell runs inside an outer process sandbox; on
    macOS the Chromium GPU/utility sandbox cannot initialize there unless those
    nested sandboxes are disabled for this disposable test profile.
    """
    with tempfile.TemporaryDirectory() as profile, log.open("xb") as diagnostics:
        flags = [
            executable,
            "--headless=new",
            "--enable-gpu",
            "--no-sandbox",
            "--disable-gpu-sandbox",
            "--disable-setuid-sandbox",
            "--no-first-run",
            "--disable-background-networking",
            "--proxy-bypass-list=localhost;127.0.0.1",
            "--no-default-browser-check",
            "--disable-sync",
            "--window-size=1280,900",
            "--remote-debugging-address=127.0.0.1",
            "--remote-debugging-port=0",
            f"--user-data-dir={profile}",
            "about:blank",
        ]
        process = subprocess.Popen(
            flags, stdin=subprocess.DEVNULL, stdout=diagnostics, stderr=subprocess.STDOUT)
        try:
            address = Path(profile) / "DevToolsActivePort"
            until = time.monotonic() + 45
            while not address.is_file() or not address.stat().st_size:
                if process.poll() is not None or time.monotonic() > until:
                    raise RuntimeError(f"browser startup failed; see {log}")
                time.sleep(0.1)
            yield str(int(address.read_text().splitlines()[0]))
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=10)


@contextmanager
def serve_project(pkg, fixture):
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        (root / "pkg").mkdir()
        for name in ("voxy_web.js", "voxy_web_bg.wasm"):
            shutil.copyfile(pkg / name, root / "pkg" / name)
        for name in ("game.html", "game-clock.mjs", "game-sound.mjs", "game-loader.mjs"):
            shutil.copyfile(WEB / name, root / name)
        shutil.copyfile(fixture, root / fixture.name)
        handler = partial(Handler, directory=str(root))
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                connection = HTTPConnection("127.0.0.1", server.server_port, timeout=10)
                try:
                    connection.request("GET", "/game.html")
                    response = connection.getresponse()
                    if response.status != 200 or response.read() != (root / "game.html").read_bytes():
                        raise RuntimeError("local game page failed its HTTP check")
                finally:
                    connection.close()
                yield f"http://127.0.0.1:{server.server_port}/game.html"
            finally:
                server.shutdown()
                thread.join()


def decode_png(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("capture is not a PNG")
    position = 8
    width = height = channels = 0
    compressed = bytearray()
    while position + 12 <= len(data):
        length = struct.unpack(">I", data[position:position + 4])[0]
        kind = data[position + 4:position + 8]
        payload = data[position + 8:position + 8 + length]
        position += 12 + length
        if kind == b"IHDR":
            width, height, depth, color, compression, filtering, interlace = struct.unpack(
                ">IIBBBBB", payload)
            if depth != 8 or interlace != 0 or color not in (2, 6):
                raise ValueError(f"unsupported PNG format depth={depth} color={color} interlace={interlace}")
            channels = 3 if color == 2 else 4
        elif kind == b"IDAT":
            compressed.extend(payload)
        elif kind == b"IEND":
            break
    if width <= 0 or height <= 0 or channels == 0:
        raise ValueError("PNG missing IHDR")
    raw = zlib.decompress(bytes(compressed))
    stride = width * channels
    previous = bytearray(stride)
    rows = []
    cursor = 0
    for _ in range(height):
        filtering = raw[cursor]
        cursor += 1
        line = bytearray(raw[cursor:cursor + stride])
        cursor += stride
        if filtering == 1:
            for index in range(channels, stride):
                line[index] = (line[index] + line[index - channels]) & 0xFF
        elif filtering == 2:
            for index in range(stride):
                line[index] = (line[index] + previous[index]) & 0xFF
        elif filtering == 3:
            for index in range(stride):
                left = line[index - channels] if index >= channels else 0
                line[index] = (line[index] + ((left + previous[index]) >> 1)) & 0xFF
        elif filtering == 4:
            for index in range(stride):
                left = line[index - channels] if index >= channels else 0
                up = previous[index]
                upper_left = previous[index - channels] if index >= channels else 0
                prediction = left + up - upper_left
                pa = abs(prediction - left)
                pb = abs(prediction - up)
                pc = abs(prediction - upper_left)
                chosen = left if pa <= pb and pa <= pc else up if pb <= pc else upper_left
                line[index] = (line[index] + chosen) & 0xFF
        elif filtering != 0:
            raise ValueError(f"unsupported PNG filter {filtering}")
        rows.append(line)
        previous = line
    return width, height, channels, rows


def image_stats(data):
    width, height, channels, rows = decode_png(data)
    red = 0
    min_x = min_y = None
    max_x = max_y = None
    mask = bytearray(width * height)
    for y, row in enumerate(rows):
        for x in range(width):
            offset = x * channels
            r, g, b = row[offset:offset + 3]
            if r >= 80 and r >= 1.5 * g and r >= 1.5 * b:
                red += 1
                mask[y * width + x] = 1
                min_x = x if min_x is None else min(min_x, x)
                max_x = x if max_x is None else max(max_x, x)
                min_y = y if min_y is None else min(min_y, y)
                max_y = y if max_y is None else max(max_y, y)
    bbox = None if min_x is None else {
        "x": min_x, "y": min_y, "width": max_x - min_x + 1, "height": max_y - min_y + 1,
    }
    components = []
    for start in range(width * height):
        if not mask[start]:
            continue
        mask[start] = 0
        stack = [start]
        area = 0
        component_min_x = component_min_y = None
        component_max_x = component_max_y = None
        while stack:
            position = stack.pop()
            y, x = divmod(position, width)
            area += 1
            component_min_x = x if component_min_x is None else min(component_min_x, x)
            component_max_x = x if component_max_x is None else max(component_max_x, x)
            component_min_y = y if component_min_y is None else min(component_min_y, y)
            component_max_y = y if component_max_y is None else max(component_max_y, y)
            neighbors = []
            if x > 0:
                neighbors.append(position - 1)
            if x + 1 < width:
                neighbors.append(position + 1)
            if y > 0:
                neighbors.append(position - width)
            if y + 1 < height:
                neighbors.append(position + width)
            for neighbor in neighbors:
                if mask[neighbor]:
                    mask[neighbor] = 0
                    stack.append(neighbor)
        if area >= 20:
            components.append({
                "pixels": area,
                "x": component_min_x,
                "y": component_min_y,
                "width": component_max_x - component_min_x + 1,
                "height": component_max_y - component_min_y + 1,
            })
    components.sort(key=lambda component: component["pixels"], reverse=True)
    return {
        "width": width,
        "height": height,
        "channels": channels,
        "red_pixels": red,
        "red_bbox": bbox,
        "red_components": components,
    }


def read_browser_version(port):
    connection = HTTPConnection("127.0.0.1", int(port), timeout=15)
    try:
        connection.request("GET", "/json/version")
        return json.loads(connection.getresponse().read())["Browser"]
    finally:
        connection.close()


def assert_lod_state(lod, label, mode):
    if not isinstance(lod, dict) or not isinstance(lod.get("instances"), list):
        raise ValueError(f"{label}: project state is missing lod selection telemetry")
    policy = lod.get("policy", {})
    target = policy.get("target_pixels")
    hysteresis = policy.get("hysteresis")
    if target != 1.0 or hysteresis != 0.15:
        raise ValueError(f"{label}: unexpected LOD policy {policy}")
    instances = {item.get("object"): item for item in lod["instances"]}
    if set(instances) != {"vmodel-near", "vmodel-far"}:
        raise ValueError(f"{label}: unexpected LOD instances {sorted(instances)}")
    near = instances["vmodel-near"]
    far = instances["vmodel-far"]
    for name, item, desired, selected in (
        ("vmodel-near", near, 0, 0),
        ("vmodel-far", far, 1, 1),
    ):
        errors = item.get("level_errors_px")
        resident = item.get("resident")
        if item.get("desired") != desired or item.get("selected") != selected:
            raise ValueError(
                f"{label}: {name} expected desired={desired} selected={selected}, got "
                f"desired={item.get('desired')} selected={item.get('selected')} ({item})")
        if not isinstance(errors, list) or len(errors) != 2 or not isinstance(resident, list) or len(resident) != 2:
            raise ValueError(f"{label}: {name} missing two certified level records: {item}")
        expected_resident = (
            [True, False] if mode == "skinned" and name == "vmodel-near" else [True, True]
        )
        if errors[0] != 0.0 or resident != expected_resident:
            raise ValueError(
                f"{label}: {name} expected base error 0 and resident={expected_resident}: {item}")
    near_error = near["level_errors_px"][1]
    far_error = far["level_errors_px"][1]
    if not near_error > target * (1.0 + hysteresis):
        raise ValueError(
            f"{label}: near coarse error {near_error}px must exceed {target * (1.0 + hysteresis)}px")
    if not 0.0 < far_error <= target * (1.0 - hysteresis):
        raise ValueError(
            f"{label}: far coarse error {far_error}px must be in "
            f"(0, {target * (1.0 - hysteresis)}]px for stable coarse selection")
    return target, hysteresis, near_error, far_error


def assert_morph_lod_fallback(lod, label):
    """Uncertified morph weights must fall back to exact base geometry (LOD0)."""
    if not isinstance(lod, dict) or not isinstance(lod.get("instances"), list):
        raise ValueError(f"{label}: project state is missing lod selection telemetry")
    policy = lod.get("policy", {})
    if policy.get("target_pixels") != 1.0 or policy.get("hysteresis") != 0.15:
        raise ValueError(f"{label}: unexpected LOD policy {policy}")
    instances = {item.get("object"): item for item in lod["instances"]}
    if set(instances) != {"vmodel-near", "vmodel-far"}:
        raise ValueError(f"{label}: unexpected LOD instances {sorted(instances)}")
    for name, item in instances.items():
        if item.get("desired") != 0 or item.get("selected") != 0:
            raise ValueError(f"{label}: {name} did not fall back to base: {item}")
        if item.get("level_errors_px") != [] or item.get("resident") != [True, False]:
            raise ValueError(f"{label}: {name} expected empty errors and base-only residency: {item}")


def assert_capture(path, label, min_red_pixels):
    data = path.read_bytes()
    stats = image_stats(data)
    if stats["red_pixels"] < min_red_pixels:
        raise ValueError(
            f"{label}: expected at least {min_red_pixels} red model pixels, "
            f"got {stats['red_pixels']} ({stats})")
    if stats["red_bbox"] is None or stats["red_bbox"]["width"] < 8 or stats["red_bbox"]["height"] < 8:
        raise ValueError(f"{label}: red model pixels do not span a visible region: {stats['red_bbox']}")
    components = stats["red_components"]
    if len(components) < 2:
        raise ValueError(
            f"{label}: expected both near and far certified .vmodel instances to render; "
            f"red components: {components}")
    if components[0]["pixels"] < 10_000 or not 20 <= components[-1]["pixels"] <= 5_000:
        raise ValueError(f"{label}: expected one large and one small rendered LOD instance: {components}")
    return data, stats


def run_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    capture = folder / "capture.png"
    posed_capture = folder / "capture-posed.png"
    state_path = folder / "state.json"
    for path in (capture, posed_capture, state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node,
            str(WEB / "tests/project-vmodel.mjs"),
            port,
            f"{url}?backend={backend}",
            str(fixture),
            str(state_path),
            str(capture),
            args.mode,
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
    if state.get("models") != [
        {"id": "vmodel-far", "model": "mesh"},
        {"id": "vmodel-near", "model": "mesh"},
    ]:
        raise ValueError(f"unexpected model objects {state.get('models')}")
    if args.mode == "morph-lod":
        if not isinstance(state.get("lodFirst"), dict):
            raise ValueError("morph-lod state is missing first-frame lod telemetry")
        target, hysteresis, near_error, far_error = assert_lod_state(
            state["lodFirst"], "first", "skinned")
        assert_morph_lod_fallback(state.get("lod"), "posed")
    else:
        target, hysteresis, near_error, far_error = assert_lod_state(
            state.get("lod"), "posed", args.mode)
    policy = {"target_pixels": target, "hysteresis": hysteresis}
    if args.mode != "static":
        if not isinstance(state.get("lodFirst"), dict):
            raise ValueError(f"{args.mode} state is missing first-frame lod telemetry")
        if args.mode == "skinned":
            assert_lod_state(state["lodFirst"], "first", args.mode)
    data, stats = assert_capture(capture, "capture", args.min_red_pixels)
    posed = None
    if args.mode != "static":
        if state.get("poseMoved") is not True:
            raise ValueError("animated capture did not change between animation ticks")
        if state.get("posedCapture") != posed_capture.name:
            raise ValueError(f"unexpected posed capture name {state.get('posedCapture')}")
        posed_data, posed_stats = assert_capture(posed_capture, "posed-capture", args.min_red_pixels)
        posed_hash = hashlib.sha256(posed_data).hexdigest()
        first_hash = hashlib.sha256(data).hexdigest()
        if posed_hash == first_hash:
            raise ValueError("skinned first and posed captures are byte-identical")
        posed = {
            "sha256": posed_hash,
            "bytes": len(posed_data),
            "path": str(posed_capture.relative_to(output)),
            **posed_stats,
        }
    return {
        "passed": True,
        "mode": args.mode,
        **({"morph_lod_fallback": True} if args.mode == "morph-lod" else {}),
        "backend": state["backend"],
        "browser_version": version,
        "lod": {
            "policy": policy,
            "near_coarse_error_px": near_error,
            "far_coarse_error_px": far_error,
        },
        "state": state,
        "capture": {
            "sha256": hashlib.sha256(data).hexdigest(),
            "bytes": len(data),
            "path": str(capture.relative_to(output)),
            **stats,
        },
        **({"posed_capture": posed, "pose_moved": state.get("poseMoved")} if posed else {}),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", type=Path, help="Chromium browser executable")
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--mode", choices=("static", "skinned", "morph-lod"), default="static")
    parser.add_argument("--fixture", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--min-red-pixels", type=int, default=500)
    args = parser.parse_args()
    if args.fixture is None:
        args.fixture = DEFAULT_FIXTURES[args.mode]
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm",
                 args.fixture, WEB / "game.html", WEB / "tests/project-vmodel.mjs"):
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
    fixture_hash = hashlib.sha256(fixture_bytes).hexdigest()
    verified_entries = REQUIRED_ENTRIES[args.mode]
    missing_entries = [name for name in verified_entries if name.encode() not in fixture_bytes]
    if missing_entries:
        parser.error(f"fixture package is missing entries: {', '.join(missing_entries)}")
    report = {
        "passed": False,
        "browser": {"executable": str(browser_path)},
        "mode": args.mode,
        "runtime": runtime_hashes(args.pkg),
        "fixture": {
            "path": str(args.fixture),
            "bytes": args.fixture.stat().st_size,
            "sha256": fixture_hash,
            "verified_entries": verified_entries,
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
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
