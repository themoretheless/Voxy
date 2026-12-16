#!/usr/bin/env python3
"""Headless Chromium E2E for browser decal textures, trigger-exit and limits.

Loads deterministic .vpak fixtures through web/game.html and verifies, on
WebGPU and WebGL:
  basic  - textured decals, UV quadrants, per-texture grouping, untextured /
           missing / invalid-image fallbacks, trigger lifetime fade + expiry;
  exit   - trigger-enter spawning, tick-2 trigger-exit despawn (owned collider
           group disabled by SceneSwitch), despawn_on_exit=false retention,
           timer/fade/expiry and oversized-dimension fallback;
  limits - 65-key count budget and 64 MiB mip-chain byte budget failures,
           clean recovery to valid packages and per-package texture replacement.
  walk   - CharacterBody movement through trigger volumes (KeyD): enter spawn,
           fade/timer expiry while inside, movement-driven exit despawn,
           untextured exit decal, and despawn_on_exit=false retention.
"""
import argparse
from contextlib import contextmanager
from functools import partial
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading

if __package__:
    from .test_web_browser import Handler
    from .test_web_vmodel import (
        EXPECTED_BACKENDS,
        WEB,
        browser,
        decode_png,
        discover_browser,
        read_browser_version,
        runtime_hashes,
    )
else:
    from test_web_browser import Handler
    from test_web_vmodel import (
        EXPECTED_BACKENDS,
        WEB,
        browser,
        decode_png,
        discover_browser,
        read_browser_version,
        runtime_hashes,
    )

ROOT = Path(__file__).resolve().parents[1]
DECALS = ROOT / "docs/engine-status-2026-12-12/vmodel/decals"
DEFAULT_FIXTURE = DECALS / "browser-decals.vpak"
DEFAULT_EXIT_FIXTURE = DECALS / "browser-decals-exit.vpak"
DEFAULT_OVER_BUDGET_FIXTURE = DECALS / "browser-decals-over-budget.vpak"
DEFAULT_BYTE_BUDGET_FIXTURE = DECALS / "browser-decals-byte-budget.vpak"
DEFAULT_WALK_FIXTURE = DECALS / "browser-decals-walk.vpak"
REQUIRED_ENTRIES = {
    "basic": [
        "project.voxy", "assets.json", "main.scene.json", "textures/burn.png",
        "textures/soot.png", "textures/trigger.png", "textures/broken.png",
    ],
    "exit": [
        "project.voxy", "assets.json", "main.scene.json", "textures/trigger.png",
        "textures/soot.png", "textures/oversized.png",
    ],
    "count_budget": ["project.voxy", "assets.json", "main.scene.json",
                     "textures/tex-00.png", "textures/tex-64.png"],
    "byte_budget": ["project.voxy", "assets.json", "main.scene.json",
                    "textures/big-a.png", "textures/big-b.png"],
    "walk": ["project.voxy", "assets.json", "main.scene.json",
             "textures/trigger.png", "textures/soot.png"],
}
BASIC_REGIONS = {
    "burn": ([-3.6, 1.25], 2.0),
    "soot": ([-0.9, 1.25], 2.0),
    "untextured": ([1.8, 1.25], 2.0),
    "missing": ([-3.6, -1.35], 2.0),
    "broken": ([3.0, -1.35], 1.8),
    "trigger": ([0.5, -1.35], 2.0),
}
EXIT_REGIONS = {
    "hold": ([-4.5, 0.9], 1.8),
    "exit_textured": ([-1.5, 0.9], 1.8),
    "exit_untextured": ([1.5, 0.9], 1.8),
    "exit_keep": ([4.5, 0.9], 1.8),
    "missing": ([-2.2, -1.35], 2.0),
    "oversized": ([2.2, -1.35], 2.0),
}
WALK_REGIONS = {
    "fade": ([-2.5, 0.2], 0.65),
    "textured": ([-2.5, 0.9], 0.65),
    "untextured": ([0.0, 0.5], 0.9),
    "keep": ([2.5, 0.5], 0.9),
}


@contextmanager
def serve_decals(pkg, fixtures):
    """Serve the wasm package, game page and every fixture from one localhost root."""
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        (root / "pkg").mkdir()
        for name in ("voxy_web.js", "voxy_web_bg.wasm"):
            shutil.copyfile(pkg / name, root / "pkg" / name)
        for name in ("game.html", "game-clock.mjs", "game-sound.mjs", "game-loader.mjs"):
            shutil.copyfile(WEB / name, root / name)
        for fixture in fixtures:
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


def region_pixels(width: int, height: int, center: list[float], size: float,
                  margin: float = 0.12):
    """Project a world-space XY decal quad into the browser canvas capture."""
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
    return (left + inset_x, top + inset_y, right - inset_x, bottom - inset_y)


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


def mean_luma(data: bytes, box) -> float:
    width, height, channels, rows = decode_png(data)
    x0, y0, x1, y1 = box
    total = 0
    count = 0
    for y in range(max(0, y0), min(height, y1)):
        row = rows[y]
        for x in range(max(0, x0), min(width, x1)):
            offset = x * channels
            r, g, b = row[offset:offset + 3]
            total += r + g + b
            count += 1
    return total / (3 * count) if count else 0.0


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


def changed_outside(before: bytes, after: bytes, boxes, margin: int = 40):
    """Counts changed pixels and how many fall outside the allowed region boxes."""
    wa, ha, ca, ra = decode_png(before)
    wb, hb, cb, rb = decode_png(after)
    if (wa, ha) != (wb, hb):
        raise ValueError("capture dimensions differ")
    allowed = [(x0 - margin, y0 - margin, x1 + margin, y1 + margin)
               for x0, y0, x1, y1 in boxes]
    changed = 0
    outside = 0
    for y in range(ha):
        for x in range(wa):
            ia = x * ca
            ib = x * cb
            if ra[y][ia:ia + 3] == rb[y][ib:ib + 3]:
                continue
            changed += 1
            if not any(x0 <= x < x1 and y0 <= y < y1 for x0, y0, x1, y1 in allowed):
                outside += 1
    return changed, outside


def fail_logs(folder: Path, error: Exception):
    logs = []
    for name in ("test.log", "browser.log"):
        path = folder / name
        if path.is_file():
            logs.append(f"--- {name} ---\n" + path.read_text(errors="replace")[-4000:])
    return {"passed": False, "error": f"{type(error).__name__}: {error}", "logs": "\n".join(logs)}


def basic_regions(data: bytes):
    width, height, _, _ = decode_png(data)
    boxes = {}
    for name, (center, size) in BASIC_REGIONS.items():
        boxes[name] = region_pixels(width, height, center, size)
    return width, height, boxes


def validate_basic_counts(data: bytes, boxes, stage: str):
    counts = {name: count_colors(data, box) for name, box in boxes.items()}
    if stage == "initial":
        bx0, by0, bx1, by1 = boxes["burn"]
        mx, my = (bx0 + bx1) // 2, (by0 + by1) // 2
        quadrants = {
            "tl": count_colors(data, (bx0, by0, mx, my)),
            "tr": count_colors(data, (mx, by0, bx1, my)),
            "bl": count_colors(data, (bx0, my, mx, by1)),
            "br": count_colors(data, (mx, my, bx1, by1)),
        }
        for quadrant, color in {"tl": "red", "tr": "green", "bl": "blue", "br": "yellow"}.items():
            if quadrants[quadrant].get(color, 0) < 400:
                raise ValueError(f"burn {quadrant} expected {color} texels, got {quadrants[quadrant]}")
        if counts["soot"].get("magenta", 0) < 1000:
            raise ValueError(f"soot magenta texture missing: {counts['soot']}")
        if counts["untextured"].get("yellow", 0) < 1000:
            raise ValueError(f"untextured yellow fallback missing: {counts['untextured']}")
        if counts["missing"].get("blue", 0) < 1000:
            raise ValueError(f"missing texture white fallback not blue: {counts['missing']}")
        if counts["broken"].get("green", 0) < 700:
            raise ValueError(f"broken texture white fallback not green: {counts['broken']}")
        if counts["trigger"].get("cyan", 0) < 700:
            raise ValueError(f"trigger-spawned cyan decal missing: {counts['trigger']}")
    else:
        for name, expected in (("soot", ("magenta", 1000)), ("untextured", ("yellow", 1000)),
                               ("missing", ("blue", 1000)), ("broken", ("green", 700))):
            if counts[name].get(expected[0], 0) < expected[1]:
                raise ValueError(f"{stage} static {name} regressed: {counts[name]}")
        if counts["trigger"].get("cyan", 0) > 50:
            raise ValueError(f"trigger decal did not expire: {counts['trigger']}")
    return counts, quadrants if stage == "initial" else None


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
            args.node, str(WEB / "tests/project-decals.mjs"), port,
            f"{url}?backend={backend}", str(fixture), str(state_path),
            str(initial), str(late),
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
    width, height, boxes = basic_regions(initial_bytes)
    initial_counts, quadrants = validate_basic_counts(initial_bytes, boxes, "initial")
    late_counts, _ = validate_basic_counts(late_bytes, boxes, "late")
    changed, bbox = changed_pixels(initial_bytes, late_bytes)
    if changed < 1000 or bbox is None:
        raise ValueError(f"expiry produced too few changed pixels: {changed}")
    tx0, ty0, tx1, ty1 = boxes["trigger"]
    if (bbox["x"] < tx0 - 40 or bbox["y"] < ty0 - 40
            or bbox["x"] + bbox["width"] > tx1 + 40
            or bbox["y"] + bbox["height"] > ty1 + 40):
        raise ValueError(f"expiry changed pixels outside trigger region: {bbox} vs {boxes['trigger']}")
    return {
        "passed": True,
        "backend": state["backend"],
        "browser_version": version,
        "ticks": state["ticks"],
        "first_ticks": state["firstTicks"],
        "state": state,
        "captures": {
            "initial": {"sha256": hashlib.sha256(initial_bytes).hexdigest(),
                        "bytes": len(initial_bytes), "path": str(initial.relative_to(output))},
            "late": {"sha256": hashlib.sha256(late_bytes).hexdigest(),
                     "bytes": len(late_bytes), "path": str(late.relative_to(output))},
        },
        "regions": {name: {"box": list(boxes[name]), "initial": initial_counts[name],
                           "late": late_counts[name]} for name in BASIC_REGIONS},
        "burn_quadrants": quadrants,
        "expiry_changed": {"pixels": changed, "bbox": bbox},
    }


def exit_regions(data: bytes):
    width, height, _, _ = decode_png(data)
    return {name: region_pixels(width, height, center, size)
            for name, (center, size) in EXIT_REGIONS.items()}


def validate_exit_stage(data: bytes, boxes, stage: str):
    counts = {name: count_colors(data, box) for name, box in boxes.items()}
    if stage == "enter":
        for name, color, minimum in (
            ("hold", "cyan", 500), ("exit_textured", "cyan", 500),
            ("exit_untextured", "yellow", 500), ("exit_keep", "magenta", 500),
            ("missing", "blue", 1000), ("oversized", "green", 1000),
        ):
            if counts[name].get(color, 0) < minimum:
                raise ValueError(f"exit-enter {name} expected {color} >= {minimum}: {counts[name]}")
    elif stage == "after":
        for name, color, minimum in (
            ("hold", "cyan", 500), ("exit_keep", "magenta", 500),
            ("missing", "blue", 1000), ("oversized", "green", 1000),
        ):
            if counts[name].get(color, 0) < minimum:
                raise ValueError(f"exit-after {name} expected {color} >= {minimum}: {counts[name]}")
        for name, color in (("exit_textured", "cyan"), ("exit_untextured", "yellow")):
            if counts[name].get(color, 0) > 50:
                raise ValueError(f"exit-after {name} decal should be removed: {counts[name]}")
    else:
        for name, color in (("hold", "cyan"), ("exit_textured", "cyan"),
                            ("exit_untextured", "yellow")):
            if counts[name].get(color, 0) > 50:
                raise ValueError(f"exit-late {name} decal should be gone: {counts[name]}")
        for name, color, minimum in (
            ("exit_keep", "magenta", 500), ("missing", "blue", 1000),
            ("oversized", "green", 1000),
        ):
            if counts[name].get(color, 0) < minimum:
                raise ValueError(f"exit-late {name} expected {color} >= {minimum}: {counts[name]}")
    return counts


def run_exit_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend / "exit"
    folder.mkdir(parents=True, exist_ok=True)
    enter = folder / "enter.png"
    after = folder / "after.png"
    late = folder / "late.png"
    state_path = folder / "state.json"
    for path in (enter, after, late, state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node, str(WEB / "tests/project-decals-exit.mjs"), port,
            f"{url}?backend={backend}", str(fixture), str(state_path),
            str(enter), str(after), str(late),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True,
                           timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    if state.get("backend") != EXPECTED_BACKENDS[backend]:
        raise ValueError(f"exit backend mismatch: {state.get('backend')}")
    if state["ticks"] != {"enter": 1, "after": 2, "late": state["ticks"]["late"]}:
        raise ValueError(f"unexpected exit trigger ticks: {state['ticks']}")
    if state["ticks"]["late"] < 62:
        raise ValueError(f"exit late ticks too early: {state['ticks']}")
    if [len(state["runtime"][stage]) for stage in ("enter", "after", "late")] != [4, 2, 2]:
        raise ValueError(f"unexpected exit runtime counts: {state['runtime']}")
    ids = state["ids"]
    enter_ids = {item["id"] for item in state["runtime"]["enter"]}
    after_ids = {item["id"] for item in state["runtime"]["after"]}
    if enter_ids != {ids["hold"], ids["exitTextured"], ids["exitUntextured"], ids["keep"]}:
        raise ValueError(f"unexpected enter runtime ids: {state['runtime']['enter']}")
    if after_ids != {ids["hold"], ids["keep"]}:
        raise ValueError(f"unexpected after runtime ids: {state['runtime']['after']}")
    if state["colliders"]["enter"] != {"hold": True, "exitTextured": False,
                                       "exitUntextured": False, "exitKeep": False}:
        raise ValueError(f"unexpected enter collider state: {state['colliders']['enter']}")
    enter_bytes = enter.read_bytes()
    after_bytes = after.read_bytes()
    late_bytes = late.read_bytes()
    boxes = exit_regions(enter_bytes)
    enter_counts = validate_exit_stage(enter_bytes, boxes, "enter")
    after_counts = validate_exit_stage(after_bytes, boxes, "after")
    late_counts = validate_exit_stage(late_bytes, boxes, "late")
    hold_enter_luma = mean_luma(enter_bytes, boxes["hold"])
    hold_after_luma = mean_luma(after_bytes, boxes["hold"])
    if not hold_enter_luma > hold_after_luma:
        raise ValueError(f"hold decal fade did not reduce brightness: "
                         f"{hold_enter_luma} -> {hold_after_luma}")
    # Enter->after: exit removals plus the still-fading hold decal may change.
    enter_after, enter_after_outside = changed_outside(
        enter_bytes, after_bytes,
        [boxes["hold"], boxes["exit_textured"], boxes["exit_untextured"]])
    if enter_after < 500 or enter_after_outside != 0:
        raise ValueError(f"tick-2 exit changed unexpected pixels: changed={enter_after} "
                         f"outside={enter_after_outside}")
    # After->late: only the hold decal fades out and expires.
    after_late, after_late_outside = changed_outside(after_bytes, late_bytes, [boxes["hold"]])
    if after_late < 500 or after_late_outside != 0:
        raise ValueError(f"hold expiry changed unexpected pixels: changed={after_late} "
                         f"outside={after_late_outside}")
    return {
        "passed": True,
        "backend": state["backend"],
        "browser_version": version,
        "ticks": state["ticks"],
        "state": state,
        "captures": {
            "enter": {"sha256": hashlib.sha256(enter_bytes).hexdigest(),
                      "bytes": len(enter_bytes), "path": str(enter.relative_to(output))},
            "after": {"sha256": hashlib.sha256(after_bytes).hexdigest(),
                      "bytes": len(after_bytes), "path": str(after.relative_to(output))},
            "late": {"sha256": hashlib.sha256(late_bytes).hexdigest(),
                     "bytes": len(late_bytes), "path": str(late.relative_to(output))},
        },
        "regions": {name: {"box": list(boxes[name]), "enter": enter_counts[name],
                           "after": after_counts[name], "late": late_counts[name]}
                    for name in EXIT_REGIONS},
        "hold_fade_luma": {"enter": hold_enter_luma, "after": hold_after_luma},
        "changes": {
            "enter_to_after": {"pixels": enter_after, "outside_allowed": enter_after_outside},
            "after_to_late": {"pixels": after_late, "outside_allowed": after_late_outside},
        },
    }


def validate_limits_capture(data: bytes, regions, stage: str):
    boxes = {name: region_pixels(*decode_png(data)[:2], *value)
             for name, value in regions.items()}
    counts = {name: count_colors(data, box) for name, box in boxes.items()}
    if stage == "basic":
        for name, color, minimum in (
            ("soot", "magenta", 1000), ("untextured", "yellow", 1000),
            ("missing", "blue", 1000), ("broken", "green", 700),
            ("trigger", "cyan", 700),
        ):
            if counts[name].get(color, 0) < minimum:
                raise ValueError(f"recovery basic {name} expected {color}: {counts[name]}")
    else:
        for name, color, minimum in (
            ("hold", "cyan", 500), ("exit_textured", "cyan", 500),
            ("exit_untextured", "yellow", 500), ("exit_keep", "magenta", 500),
            ("missing", "blue", 1000), ("oversized", "green", 1000),
        ):
            if counts[name].get(color, 0) < minimum:
                raise ValueError(f"recovery exit {name} expected {color}: {counts[name]}")
    return counts


def run_limits_backend(args, browser_path, over_fixture, byte_fixture,
                       basic_fixture, exit_fixture, url, backend, output):
    folder = output / backend / "limits"
    folder.mkdir(parents=True, exist_ok=True)
    basic_png = folder / "recovery-basic.png"
    exit_png = folder / "recovery-exit.png"
    state_path = folder / "state.json"
    for path in (basic_png, exit_png, state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node, str(WEB / "tests/project-decals-limits.mjs"), port,
            f"{url}?backend={backend}", str(over_fixture), str(byte_fixture),
            str(basic_fixture), str(exit_fixture), str(state_path),
            str(basic_png), str(exit_png),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True,
                           timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    if state.get("backend") != EXPECTED_BACKENDS[backend]:
        raise ValueError(f"limits backend mismatch: {state.get('backend')}")
    count_text = state["statuses"]["count"]["text"]
    byte_text = state["statuses"]["byte"]["text"]
    if (state["statuses"]["count"]["file"] not in count_text
            or "decal texture count budget exceeded" not in count_text):
        raise ValueError(f"unexpected count-budget status: {count_text}")
    if (state["statuses"]["byte"]["file"] not in byte_text
            or "decal texture byte budget exceeded" not in byte_text):
        raise ValueError(f"unexpected byte-budget status: {byte_text}")
    if len(state["basicRuntime"]) != 1 or state["basicRuntime"][0]["texture"] != "decal-trigger":
        raise ValueError(f"unexpected basic recovery runtime: {state['basicRuntime']}")
    if len(state["exitRuntime"]) != 4:
        raise ValueError(f"unexpected exit recovery runtime: {state['exitRuntime']}")
    basic_bytes = basic_png.read_bytes()
    exit_bytes = exit_png.read_bytes()
    basic_counts = validate_limits_capture(basic_bytes, BASIC_REGIONS, "basic")
    exit_counts = validate_limits_capture(exit_bytes, EXIT_REGIONS, "exit")
    changed, bbox = changed_pixels(basic_bytes, exit_bytes)
    if changed < 1000 or bbox is None:
        raise ValueError(f"package replacement did not change the rendered scene: {changed}")
    return {
        "passed": True,
        "backend": state["backend"],
        "browser_version": version,
        "ticks": state["ticks"],
        "state": state,
        "captures": {
            "recovery_basic": {"sha256": hashlib.sha256(basic_bytes).hexdigest(),
                               "bytes": len(basic_bytes),
                               "path": str(basic_png.relative_to(output))},
            "recovery_exit": {"sha256": hashlib.sha256(exit_bytes).hexdigest(),
                              "bytes": len(exit_bytes),
                              "path": str(exit_png.relative_to(output))},
        },
        "regions": {"basic": basic_counts, "exit": exit_counts},
        "recovery_changed": {"pixels": changed, "bbox": bbox},
    }


def walk_regions(data: bytes):
    width, height, _, _ = decode_png(data)
    return {name: region_pixels(width, height, center, size)
            for name, (center, size) in WALK_REGIONS.items()}


def validate_walk_stage(data: bytes, boxes, stage: str):
    counts = {name: count_colors(data, box) for name, box in boxes.items()}
    expected = {
        "enter": {"fade": ("blue", 150), "textured": ("cyan", 150)},
        "faded": {"fade": (None, 0), "textured": ("cyan", 150)},
        "after_exit": {},
        "untextured": {"untextured": ("yellow", 400)},
        "keep": {"keep": ("magenta", 400)},
        "keep_exit": {"keep": ("magenta", 400)},
    }[stage]
    for name, (color, minimum) in expected.items():
        if counts[name].get(color, 0) < minimum:
            raise ValueError(f"walk {stage} {name} expected {color}>={minimum}: {counts[name]}")
    for name in ("fade", "textured", "untextured", "keep"):
        if name in expected:
            continue
        for color in ("blue", "cyan", "yellow", "magenta"):
            if counts[name].get(color, 0) > 20:
                raise ValueError(f"walk {stage} {name} expected empty, got {counts[name]}")
    return counts


def run_walk_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend / "walk"
    folder.mkdir(parents=True, exist_ok=True)
    names = {
        "enter": "enter.png", "faded": "faded.png", "after_exit": "after-exit.png",
        "untextured": "untextured.png", "keep": "keep.png", "keep_exit": "keep-exit.png",
    }
    paths = {key: folder / name for key, name in names.items()}
    state_path = folder / "state.json"
    for path in (*paths.values(), state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node, str(WEB / "tests/project-decals-walk.mjs"), port,
            f"{url}?backend={backend}", str(fixture), str(state_path),
            *(str(paths[key]) for key in ("enter", "faded", "after_exit",
                                          "untextured", "keep", "keep_exit")),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True,
                           timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    if state.get("backend") != EXPECTED_BACKENDS[backend]:
        raise ValueError(f"walk backend mismatch: {state.get('backend')}")
    milestones = state["milestones"]
    authored = state["authored"]
    if authored["walk-fade-trigger"]["despawn_on_exit"] is not True:
        raise ValueError("walk-fade trigger must use despawn_on_exit")
    if authored["walk-textured-trigger"]["despawn_on_exit"] is not True:
        raise ValueError("walk-textured trigger must use despawn_on_exit")
    if authored["walk-untextured-trigger"]["despawn_on_exit"] is not True:
        raise ValueError("walk-untextured trigger must use despawn_on_exit")
    if authored["walk-keep-trigger"]["despawn_on_exit"] is not False:
        raise ValueError("walk-keep trigger must not use despawn_on_exit")
    start, enter, faded = milestones["start"], milestones["enter"], milestones["faded"]
    after_exit, untextured = milestones["after_exit"], milestones["untextured"]
    keep, keep_exit = milestones["keep"], milestones["keep_exit"]
    if start["runtime"] or start["player"][0] >= -3.9:
        raise ValueError(f"unexpected walk start: {start}")
    if len(enter["runtime"]) != 2 or not (-3.46 <= enter["player"][0] <= -1.54):
        raise ValueError(f"unexpected walk enter: {enter}")
    fade = next((item for item in enter["runtime"]
                 if item["texture"] is None and item["lifetime"] == 0.5), None)
    textured = next((item for item in enter["runtime"]
                     if item["texture"] == "decal-trigger"), None)
    if fade is None or textured is None or fade["color"] != [0.25, 0.5, 1, 1]:
        raise ValueError(f"unexpected enter decals: {enter['runtime']}")
    if sorted(item["id"] for item in faded["runtime"]) != sorted(
            item["id"] for item in enter["runtime"]):
        raise ValueError(f"expired fade node was not kept suppressed: {faded}")
    if not (-3.46 <= faded["player"][0] <= -1.54):
        raise ValueError(f"player left station 1 during fade wait: {faded}")
    if after_exit["runtime"] or after_exit["player"][0] <= -1.6:
        raise ValueError(f"station 1 exit did not remove decals: {after_exit}")
    if len(untextured["runtime"]) != 1 or untextured["runtime"][0]["texture"] is not None:
        raise ValueError(f"unexpected untextured station: {untextured}")
    if untextured["runtime"][0]["color"] != [1, 1, 0, 1]:
        raise ValueError(f"untextured station color mismatch: {untextured}")
    if not (-0.96 <= untextured["player"][0] <= 0.96):
        raise ValueError(f"player not inside station 2: {untextured}")
    if len(keep["runtime"]) != 1 or keep["runtime"][0]["texture"] != "decal-soot":
        raise ValueError(f"unexpected keep station: {keep}")
    if not (1.54 <= keep["player"][0] <= 3.46):
        raise ValueError(f"player not inside station 3: {keep}")
    if (len(keep_exit["runtime"]) != 1
            or keep_exit["runtime"][0]["id"] != keep["runtime"][0]["id"]
            or keep_exit["runtime"][0] != keep["runtime"][0]):
        raise ValueError(f"despawn_on_exit=false decal did not survive exit: {keep_exit}")
    if keep_exit["player"][0] <= 3.6:
        raise ValueError(f"player did not exit station 3: {keep_exit}")
    ticks = {name: milestones[name]["ticks"] for name in
             ("start", "enter", "faded", "after_exit", "untextured", "keep", "keep_exit")}
    if not (ticks["start"] < ticks["enter"] < ticks["faded"] < ticks["after_exit"]
            < ticks["untextured"] < ticks["keep"] < ticks["keep_exit"]):
        raise ValueError(f"milestone ticks not monotonic: {ticks}")

    captures = {key: path.read_bytes() for key, path in paths.items()}
    boxes = walk_regions(captures["enter"])
    counts = {stage: validate_walk_stage(captures[stage], boxes, stage) for stage in paths}
    enter_faded, enter_faded_outside = changed_outside(
        captures["enter"], captures["faded"], [boxes["fade"], boxes["textured"]])
    faded_exit, faded_exit_outside = changed_outside(
        captures["faded"], captures["after_exit"], [boxes["fade"], boxes["textured"]])
    exit_untextured, exit_untextured_outside = changed_outside(
        captures["after_exit"], captures["untextured"], [boxes["untextured"]])
    untextured_keep, untextured_keep_outside = changed_outside(
        captures["untextured"], captures["keep"], [boxes["untextured"], boxes["keep"]])
    keep_exit_changed, keep_exit_outside = changed_outside(
        captures["keep"], captures["keep_exit"], [boxes["keep"]])
    if enter_faded < 100 or enter_faded_outside != 0:
        raise ValueError(f"fade changed unexpected pixels: {enter_faded}/{enter_faded_outside}")
    if faded_exit < 100 or faded_exit_outside != 0:
        raise ValueError(f"walk exit changed unexpected pixels: {faded_exit}/{faded_exit_outside}")
    if exit_untextured < 100 or exit_untextured_outside != 0:
        raise ValueError(f"untextured enter changed unexpected pixels: "
                         f"{exit_untextured}/{exit_untextured_outside}")
    if untextured_keep < 100 or untextured_keep_outside != 0:
        raise ValueError(f"keep enter changed unexpected pixels: "
                         f"{untextured_keep}/{untextured_keep_outside}")
    if keep_exit_outside != 0 or keep_exit_changed != 0:
        raise ValueError(f"keep decal changed after exit: {keep_exit_changed}/{keep_exit_outside}")
    return {
        "passed": True,
        "backend": state["backend"],
        "browser_version": version,
        "ticks": ticks,
        "milestones": milestones,
        "authored": authored,
        "captures": {
            key: {"sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data),
                  "path": str(paths[key].relative_to(output))}
            for key, data in captures.items()
        },
        "regions": {stage: {"boxes": {name: list(box) for name, box in boxes.items()},
                            "counts": counts[stage]} for stage in paths},
        "changes": {
            "enter_to_faded": {"pixels": enter_faded, "outside": enter_faded_outside},
            "faded_to_after_exit": {"pixels": faded_exit, "outside": faded_exit_outside},
            "after_exit_to_untextured": {"pixels": exit_untextured,
                                         "outside": exit_untextured_outside},
            "untextured_to_keep": {"pixels": untextured_keep,
                                   "outside": untextured_keep_outside},
            "keep_to_keep_exit": {"pixels": keep_exit_changed,
                                  "outside": keep_exit_outside},
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", type=Path, help="Chromium browser executable")
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--fixture", type=Path, default=DEFAULT_FIXTURE)
    parser.add_argument("--exit-fixture", type=Path, default=DEFAULT_EXIT_FIXTURE)
    parser.add_argument("--over-budget-fixture", type=Path, default=DEFAULT_OVER_BUDGET_FIXTURE)
    parser.add_argument("--byte-budget-fixture", type=Path, default=DEFAULT_BYTE_BUDGET_FIXTURE)
    parser.add_argument("--walk-fixture", type=Path, default=DEFAULT_WALK_FIXTURE)
    parser.add_argument("--cases", default="basic,exit,limits,walk",
                        help="comma-separated subset of basic,exit,limits,walk")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    cases = [value.strip() for value in args.cases.split(",") if value.strip()]
    if not cases or set(cases) - {"basic", "exit", "limits", "walk"}:
        parser.error("--cases must list basic, exit, limits and/or walk")
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm", args.fixture,
                 args.exit_fixture, args.over_budget_fixture, args.byte_budget_fixture,
                 args.walk_fixture,
                 WEB / "game.html", WEB / "tests/project-decals.mjs",
                 WEB / "tests/project-decals-exit.mjs", WEB / "tests/project-decals-limits.mjs",
                 WEB / "tests/project-decals-walk.mjs"):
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
    fixture_paths = {
        "basic": args.fixture,
        "exit": args.exit_fixture,
        "count_budget": args.over_budget_fixture,
        "byte_budget": args.byte_budget_fixture,
        "walk": args.walk_fixture,
    }
    fixture_info = {}
    for name, path in fixture_paths.items():
        data = path.read_bytes()
        missing = [entry for entry in REQUIRED_ENTRIES[name] if entry.encode() not in data]
        if missing:
            parser.error(f"{name} fixture is missing entries: {', '.join(missing)}")
        fixture_info[name] = {"path": str(path), "bytes": len(data),
                              "sha256": hashlib.sha256(data).hexdigest(),
                              "verified_entries": REQUIRED_ENTRIES[name]}
    report = {
        "passed": False,
        "browser": {"executable": str(browser_path)},
        "runtime": runtime_hashes(args.pkg),
        "fixtures": fixture_info,
        "cases": cases,
        "results": {},
    }
    with serve_decals(args.pkg, list(fixture_paths.values())) as url:
        for backend in backends:
            row = {"passed": True}
            runners = {
                "basic": lambda: run_backend(args, browser_path, args.fixture, url, backend, args.output),
                "exit": lambda: run_exit_backend(args, browser_path, args.exit_fixture, url, backend, args.output),
                "limits": lambda: run_limits_backend(
                    args, browser_path, args.over_budget_fixture, args.byte_budget_fixture,
                    args.fixture, args.exit_fixture, url, backend, args.output),
                "walk": lambda: run_walk_backend(
                    args, browser_path, args.walk_fixture, url, backend, args.output),
            }
            for case in cases:
                try:
                    result = runners[case]()
                    if not report["browser"].get("version"):
                        report["browser"]["version"] = result["browser_version"]
                except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
                    print(f"{backend} {case}: {error}", flush=True)
                    folder = args.output / backend / ("" if case == "basic" else case)
                    result = fail_logs(folder, error)
                row[case] = result
                row["passed"] = row["passed"] and result["passed"]
            report["results"][backend] = row
            print(backend, "PASS" if row["passed"] else "FAIL", flush=True)
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
