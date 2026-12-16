#!/usr/bin/env python3
"""Headless Chromium E2E for browser dynamic navigation replanning.

Loads docs/engine-status-2026-12-12/navigation/browser-navigation.vpak through
web/game.html, drives fixed ticks, and verifies on WebGPU and WebGL that adding
an obstacle behind a moving NPC preserves route progress, moving it ahead
replans a detour, moving it to the back row restores the direct route, removing
it preserves that route, and the NPC reaches the goal. Every stage checks the
wasm navigation status binding, route/obstacle snapshot, and published scene
state; WebGPU and WebGL runs must agree deterministically.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

if __package__:
    from .test_web_vmodel import (
        EXPECTED_BACKENDS,
        WEB,
        browser,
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
        discover_browser,
        read_browser_version,
        runtime_hashes,
        serve_project,
    )

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FIXTURE = ROOT / "docs/engine-status-2026-12-12/navigation/browser-navigation.vpak"
INITIAL_ROUTE = [[0.5, 0.5], [1.5, 0.5], [2.5, 0.5], [3.5, 0.5], [4.5, 0.5]]
DIRECT_ROUTE = [[1.5, 0.5], [2.5, 0.5], [3.5, 0.5], [4.5, 0.5]]
GOAL = [4.5, 0.5]


def xz(waypoints):
    return [[point[0], point[2]] for point in waypoints]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check_published(stage, name):
    snapshot = stage["snapshot"]
    npc = stage["npc"]
    owner = next((item for item in snapshot["owners"] if item["object"] == "npc"), None)
    require(owner is not None, f"{name}: NPC owner missing")
    require(stage["status"] == snapshot["status"], f"{name}: status/snapshot mismatch")
    require(npc["translation"] is not None, f"{name}: NPC translation missing")
    require(
        npc["route"]["waypoints"] == owner["route"]["waypoints"],
        f"{name}: published route differs from navigation snapshot",
    )
    require(
        [round(value, 5) for value in npc["translation"]]
        == [round(value, 5) for value in owner["position"]],
        f"{name}: published translation differs from navigation snapshot: "
        f"{npc['translation']} vs {owner['position']}",
    )
    return owner


def check_stages(state, backend):
    stages = state["stages"]
    for name in ("initial", "progressed", "preserved", "continued", "detour", "direct",
                 "cleared", "final"):
        require(name in stages, f"{backend}: missing stage {name}")
        check_published(stages[name], f"{backend}/{name}")
    for name, stage in stages.items():
        status = stage["status"]
        require(status["rejected_refreshes"] == 0, f"{backend}/{name}: unexpected rejection")
        require(status["last_error"] is None, f"{backend}/{name}: unexpected last error")

    initial = stages["initial"]["status"]
    require(initial["revision"] == 0, f"{backend}: initial revision {initial['revision']}")
    require(initial["last_state"] == "unchanged", f"{backend}: initial state {initial['last_state']}")
    require(initial["route_count"] == 1, f"{backend}: initial routes {initial['route_count']}")
    require(xz(state["initialRoute"]) == INITIAL_ROUTE, f"{backend}: initial route {state['initialRoute']}")
    require(stages["initial"]["snapshot"]["obstacles"] == [], f"{backend}: unexpected initial obstacles")

    progressed = stages["progressed"]["status"]
    require(progressed["revision"] == 0, f"{backend}: progress triggered rebuild")
    require(
        progressed["refresh_attempts"] > initial["refresh_attempts"],
        f"{backend}: refresh attempts did not advance",
    )

    preserved = stages["preserved"]
    require(preserved["status"]["revision"] == 1, f"{backend}: preserved revision")
    require(preserved["status"]["last_state"] == "rebuilt", f"{backend}: preserved state")
    require(preserved["status"]["preserved_routes"] == 1, f"{backend}: preserved count")
    require(preserved["status"]["recomputed_routes"] == 0, f"{backend}: preserved recomputed")
    require(preserved["status"]["route_count"] == 1, f"{backend}: preserved route count")
    require(
        preserved["snapshot"]["owners"][0]["route"]["waypoints"]
        == stages["initial"]["snapshot"]["owners"][0]["route"]["waypoints"],
        f"{backend}: obstacle behind replaced the active route",
    )
    require(
        preserved["snapshot"]["obstacles"][0]["position"] == [0.5, 1.0, 0.5],
        f"{backend}: preserved obstacle position",
    )
    before = stages["preserved"]["snapshot"]["owners"][0]["position"]
    continued = stages["continued"]["snapshot"]["owners"][0]["position"]
    require(
        continued[0] > before[0] + 0.05,
        f"{backend}: NPC did not continue along preserved route: {before} -> {continued}",
    )
    require(stages["continued"]["status"]["revision"] == 1, f"{backend}: continued revision")

    detour = stages["detour"]
    require(detour["status"]["revision"] == 2, f"{backend}: detour revision")
    require(detour["status"]["last_state"] == "rebuilt", f"{backend}: detour state")
    require(detour["status"]["recomputed_routes"] == 1, f"{backend}: detour recomputed")
    require(detour["status"]["preserved_routes"] == 0, f"{backend}: detour preserved")
    require(
        detour["snapshot"]["obstacles"][0]["position"] == [2.5, 1.0, 0.5],
        f"{backend}: detour obstacle position",
    )
    detour_route = detour["snapshot"]["owners"][0]["route"]["waypoints"]
    require(xz(detour_route) != INITIAL_ROUTE, f"{backend}: obstacle ahead did not replan")
    require(any(point[2] > 1.0 for point in detour_route), f"{backend}: detour missed back row")
    for point in detour_route:
        require(
            not (2.1 < point[0] < 2.9 and 0.1 < point[2] < 0.9),
            f"{backend}: detour intersects obstacle: {point}",
        )
    require([detour_route[-1][0], detour_route[-1][2]] == GOAL, f"{backend}: detour goal")
    require(xz(state["detourRoute"]) == xz(detour_route), f"{backend}: detour evidence mismatch")

    direct = stages["direct"]
    require(direct["status"]["revision"] == 3, f"{backend}: direct revision")
    require(direct["status"]["last_state"] == "rebuilt", f"{backend}: direct state")
    require(direct["status"]["recomputed_routes"] == 1, f"{backend}: direct recomputed")
    require(
        direct["snapshot"]["obstacles"][0]["position"] == [2.5, 1.0, 1.5],
        f"{backend}: direct obstacle position",
    )
    direct_route = direct["snapshot"]["owners"][0]["route"]["waypoints"]
    require(xz(direct_route) == DIRECT_ROUTE, f"{backend}: direct route {direct_route}")
    require(xz(state["directRoute"]) == DIRECT_ROUTE, f"{backend}: direct evidence mismatch")

    cleared = stages["cleared"]
    require(cleared["status"]["revision"] == 4, f"{backend}: cleared revision")
    require(cleared["status"]["last_state"] == "rebuilt", f"{backend}: cleared state")
    require(cleared["status"]["preserved_routes"] == 1, f"{backend}: cleared preserved")
    require(cleared["status"]["recomputed_routes"] == 0, f"{backend}: cleared recomputed")
    require(cleared["snapshot"]["obstacles"] == [], f"{backend}: obstacle not removed")
    require(
        cleared["snapshot"]["owners"][0]["route"]["waypoints"] == direct_route,
        f"{backend}: clearing obstacle replaced the valid route",
    )

    final = stages["final"]
    require(final["status"]["revision"] == 4, f"{backend}: final revision")
    require(final["status"]["last_state"] == "unchanged", f"{backend}: final state")
    require(final["status"]["route_count"] == 1, f"{backend}: final route count")
    require(
        final["snapshot"]["owners"][0]["route"]["waypoints"] == direct_route,
        f"{backend}: final route changed",
    )
    position = final["snapshot"]["owners"][0]["position"]
    require(abs(position[0] - GOAL[0]) < 0.15, f"{backend}: final x {position}")
    require(abs(position[2] - GOAL[1]) < 0.12, f"{backend}: final z {position}")
    require(state["handle"] == 0, f"{backend}: obstacle handle {state['handle']}")
    require(state["backend"] == EXPECTED_BACKENDS[backend], f"{backend}: backend {state['backend']}")
    require(state["ticks"] > 0, f"{backend}: no ticks advanced")


def check_cross_backend(results):
    first_backend, first = next(iter(results.items()))
    for backend, other in results.items():
        if backend == first_backend:
            continue
        require(other["ticks"] == first["ticks"], f"{backend}: ticks differ from {first_backend}")
        require(
            other["initialRoute"] == first["initialRoute"],
            f"{backend}: initial route differs from {first_backend}",
        )
        require(
            other["detourRoute"] == first["detourRoute"],
            f"{backend}: detour route differs from {first_backend}",
        )
        require(
            other["directRoute"] == first["directRoute"],
            f"{backend}: direct route differs from {first_backend}",
        )
        for name in first["stages"]:
            left = first["stages"][name]
            right = other["stages"][name]
            require(left["status"] == right["status"], f"{name}: status differs ({backend})")
            require(
                left["snapshot"]["owners"][0]["route"] == right["snapshot"]["owners"][0]["route"],
                f"{name}: route differs ({backend})",
            )
            require(
                left["snapshot"]["obstacles"] == right["snapshot"]["obstacles"],
                f"{name}: obstacles differ ({backend})",
            )
            left_position = left["snapshot"]["owners"][0]["position"]
            right_position = right["snapshot"]["owners"][0]["position"]
            for axis, (a, b) in enumerate(zip(left_position, right_position)):
                require(
                    abs(a - b) <= 1e-4,
                    f"{name}: position axis {axis} differs ({first_backend}={a}, {backend}={b})",
                )


def run_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    state_path = folder / "state.json"
    screenshot = folder / "final.png"
    for path in (state_path, screenshot, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node,
            str(WEB / "tests/project-navigation.mjs"),
            port,
            f"{url}?backend={backend}",
            str(fixture),
            str(state_path),
            str(screenshot),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True,
                           timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    check_stages(state, backend)
    return state, version, screenshot


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", type=Path, help="Chromium browser executable")
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--fixture", type=Path, default=DEFAULT_FIXTURE)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=240)
    args = parser.parse_args()
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm", args.fixture,
                 WEB / "game.html", WEB / "tests/project-navigation.mjs"):
        if not item.is_file():
            parser.error(f"missing required file: {item}")
    backends = [value.strip() for value in args.backends.split(",") if value.strip()]
    if not backends or any(backend not in EXPECTED_BACKENDS for backend in backends):
        parser.error("--backends accepts webgpu,webgl")
    browser_path = discover_browser(args.browser)
    args.output.mkdir(parents=True, exist_ok=True)
    results = {}
    versions = {}
    captures = {}
    with serve_project(args.pkg, args.fixture) as url:
        for backend in backends:
            state, version, screenshot = run_backend(
                args, browser_path, args.fixture, url, backend, args.output)
            results[backend] = state
            versions[backend] = version
            captures[backend] = {
                "screenshot": str(screenshot.relative_to(args.output)),
                "sha256": hashlib.sha256(screenshot.read_bytes()).hexdigest(),
                "bytes": screenshot.stat().st_size,
            }
    check_cross_backend(results)
    summary = {
        "passed": True,
        "fixture": args.fixture.name,
        "fixture_sha256": hashlib.sha256(args.fixture.read_bytes()).hexdigest(),
        "runtime": runtime_hashes(args.pkg),
        "browser": str(browser_path),
        "browser_versions": versions,
        "backends": {
            backend: {
                "backend": state["backend"],
                "ticks": state["ticks"],
                "initial_route": xz(state["initialRoute"]),
                "detour_route": xz(state["detourRoute"]),
                "direct_route": xz(state["directRoute"]),
                "final_position": state["stages"]["final"]["snapshot"]["owners"][0]["position"],
                "capture": captures[backend],
                "state": f"{backend}/state.json",
            }
            for backend, state in results.items()
        },
        "cross_backend_equal": True,
    }
    (args.output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
