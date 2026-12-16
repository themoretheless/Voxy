#!/usr/bin/env python3
"""Headless browser terrain-world audio E2E.

Loads `web/index.html?voxel=1` against a real 27-chunk `voxy_world::World`,
enables the sound button, settles the CharacterBody listener and checks the
terrain audio status binding:
  settled - clear-above source unoccluded (static=1, voxel=1); below source
            occluded by terrain voxels while static stays 1; rear-right-above
            source carries notch + elevation ITD/ILD; idle frames reuse the
            external-world DDA cache without new builds;
  edited  - `#destroy` terrain edit bumps the world revision, invalidates the
            cache and raises the occluded-below gain (fewer solids on the path);
  moved   - holding D moves the listener and rebuilds cache entries.
Captured PCM (`AudioBufferSourceNode.start`) must match rendered fixed ticks.
"""
import argparse
import hashlib
import json
import math
import os
from contextlib import contextmanager
from functools import partial
from http.client import HTTPConnection
import shutil
import subprocess
import tempfile
import threading
from http.server import ThreadingHTTPServer
from pathlib import Path

if __package__:
    from .test_web_browser import Handler, WEB, runtime_hashes
    from .test_web_vmodel import (
        EXPECTED_BACKENDS,
        browser,
        discover_browser,
        read_browser_version,
    )
else:
    from test_web_browser import Handler, WEB, runtime_hashes
    from test_web_vmodel import (
        EXPECTED_BACKENDS,
        browser,
        discover_browser,
        read_browser_version,
    )

ROOT = Path(__file__).resolve().parents[1]
PAGE_ASSETS = ("index.html", "game-sound.mjs", "hdr-environment.mjs", "hdr-recovery-store.mjs")
ROLES = ("clear-above", "occluded-below", "rear-right-above")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def close(value, expected, tolerance=1e-3):
    return isinstance(value, (int, float)) and math.isfinite(value) and abs(value - expected) <= tolerance


def role(state, name):
    matches = [source for source in state.get("sources", []) if source.get("role") == name]
    require(len(matches) == 1, f"expected one {name} source, got {matches}")
    return matches[0]


def validate_common(state, backend):
    require(state.get("backend") == EXPECTED_BACKENDS[backend],
            f"reported backend {state.get('backend')} != {EXPECTED_BACKENDS[backend]}")
    phases = state.get("phases", {})
    for name in ("settled", "idle", "edited", "moved"):
        require(isinstance(phases.get(name), dict), f"missing phase {name}")
    audio = state.get("audio", {})
    require(state.get("ticks", 0) >= 60, f"too few character ticks: {state.get('ticks')}")
    require(state.get("destroyed", 0) > 0, "destroy edit changed no blocks")
    edited = phases["edited"]
    require(edited.get("steps", 0) > 0, "no audio steps rendered")
    require(audio.get("frames") == edited.get("frames"),
            f"captured frames {audio.get('frames')} != rendered {edited.get('frames')}")
    require(audio.get("frames") == edited.get("steps", 0) * 800,
            f"frames {audio.get('frames')} != steps {edited.get('steps')} * 800")
    for key in ("peak", "rms"):
        require(audio.get(key, 0) > 0 and math.isfinite(audio.get(key, math.nan)),
                f"invalid audio {key} {audio.get(key)}")
    for phase in phases.values():
        for name in ROLES:
            source = role(phase, name)
            for key in ("occlusionGain", "staticGain", "voxelGain"):
                require(0.0 <= source.get(key, -1) <= 1.0 and math.isfinite(source[key]),
                        f"{name} invalid {key}: {source.get(key)}")
            combined = source["occlusionGain"]
            expected = min(source["staticGain"], source["voxelGain"])
            require(close(combined, expected, 1e-5),
                    f"{name} combined {combined} != min(static, voxel) {expected}")
            require(close(source["staticGain"], 1.0, 1e-6),
                    f"{name} synthetic static gain should be 1.0: {source['staticGain']}")
    return phases


def validate_state(state, backend):
    phases = validate_common(state, backend)
    settled = phases["settled"]
    idle = phases["idle"]
    edited = phases["edited"]
    moved = phases["moved"]

    clear = role(settled, "clear-above")
    require(close(clear["occlusionGain"], 1.0), f"clear-above should be unoccluded: {clear['occlusionGain']}")
    require(close(clear["voxelGain"], 1.0), f"clear-above voxel gain: {clear['voxelGain']}")
    require(clear["pinnaCutoffHz"] is not None and close(clear["pinnaCutoffHz"], 11000.0, 1e-2),
            f"clear-above pinna cutoff: {clear['pinnaCutoffHz']}")
    require(close(clear["pinnaNotchDepth"], 0.0, 1e-6), f"clear-above notch: {clear['pinnaNotchDepth']}")
    require(close(clear["pinnaElevationItd"], 0.00012, 1e-6),
            f"clear-above elevation ITD: {clear['pinnaElevationItd']}")
    require(close(clear["pinnaElevationIld"], 0.0, 1e-6),
            f"clear-above elevation ILD: {clear['pinnaElevationIld']}")
    require(close(clear["itd"], 0.00012, 1e-6), f"clear-above ITD: {clear['itd']}")

    occ = role(settled, "occluded-below")
    require(occ["occlusionGain"] < 0.5, f"below source should be terrain-occluded: {occ['occlusionGain']}")
    require(close(occ["voxelGain"], occ["occlusionGain"], 1e-5),
            f"below voxel {occ['voxelGain']} != combined {occ['occlusionGain']}")
    require(occ["pinnaCutoffHz"] is not None and close(occ["pinnaCutoffHz"], 6500.0, 1e-2),
            f"below pinna cutoff: {occ['pinnaCutoffHz']}")
    require(close(occ["pinnaElevationItd"], -0.00012, 1e-6),
            f"below elevation ITD: {occ['pinnaElevationItd']}")
    require(close(occ["itd"], -0.00012, 1e-6), f"below ITD: {occ['itd']}")

    rear = role(settled, "rear-right-above")
    require(rear["pinnaNotchDepth"] > 0.3, f"rear notch depth: {rear['pinnaNotchDepth']}")
    require(rear["pinnaCutoffHz"] is not None and 5000.0 < rear["pinnaCutoffHz"] < 12000.0,
            f"rear pinna cutoff: {rear['pinnaCutoffHz']}")
    require(rear["pinnaElevationItd"] > 0.00002, f"rear elevation ITD: {rear['pinnaElevationItd']}")
    require(rear["pinnaElevationIld"] > 0.3, f"rear elevation ILD: {rear['pinnaElevationIld']}")
    require(rear["itd"] > 0.0002, f"rear total ITD: {rear['itd']}")

    cache = settled.get("cache", {})
    idle_cache = idle.get("cache", {})
    require(cache.get("builds", 0) > 0, f"settled cache builds: {cache}")
    require(idle_cache.get("builds") == cache.get("builds"),
            f"idle frames rebuilt cache: {cache} -> {idle_cache}")
    require(idle_cache.get("reuses", 0) > cache.get("reuses", 0),
            f"idle frames did not reuse cache: {cache} -> {idle_cache}")
    require(idle_cache.get("invalidations") == cache.get("invalidations"),
            f"idle frames invalidated cache: {cache} -> {idle_cache}")
    require(idle_cache.get("entries", 99) <= 8, f"cache entries exceed bound: {idle_cache}")
    require(idle.get("frames", 0) > settled.get("frames", 0), "idle audio frames did not advance")

    moved_cache = moved.get("cache", {})
    require(moved.get("frames", 0) > idle.get("frames", 0), "moved audio frames did not advance")
    require(moved_cache.get("builds", 0) > idle_cache.get("builds", 0),
            f"movement did not rebuild cache: {idle_cache} -> {moved_cache}")
    settled_local = settled.get("listenerLocal", [0, 0, 0])
    moved_local = moved.get("listenerLocal", [0, 0, 0])
    require(abs(moved_local[0] - settled_local[0]) > 0.02,
            f"D did not move listener x: {settled_local} -> {moved_local}")
    require(close(role(moved, "clear-above")["occlusionGain"], 1.0),
            "clear-above should stay unoccluded while moving")

    edited_cache = edited.get("cache", {})
    require(edited.get("worldRevision", 0) > moved.get("worldRevision", 0),
            f"destroy did not bump world revision: {moved.get('worldRevision')} -> {edited.get('worldRevision')}")
    require(edited_cache.get("invalidations", 0) > moved_cache.get("invalidations", 0),
            f"destroy did not invalidate cache: {moved_cache} -> {edited_cache}")
    require(edited_cache.get("builds", 0) > moved_cache.get("builds", 0),
            f"edited frames did not rebuild cache: {moved_cache} -> {edited_cache}")
    moved_occ = role(moved, "occluded-below")
    edited_occ = role(edited, "occluded-below")
    require(edited_occ["occlusionGain"] > moved_occ["occlusionGain"] + 1e-6,
            f"terrain edit did not increase below gain: {moved_occ['occlusionGain']} -> {edited_occ['occlusionGain']}")
    require(edited_occ["occlusionGain"] <= 1.0, f"invalid edited occlusion: {edited_occ['occlusionGain']}")
    require(close(role(edited, "clear-above")["occlusionGain"], 1.0),
            "clear-above should stay unoccluded after edit")
    require(edited.get("frames", 0) > moved.get("frames", 0), "edited audio frames did not advance")
    return {"settled": settled, "idle": idle, "edited": edited, "moved": moved}


@contextmanager
def serve_terrain(pkg):
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        (root / "pkg").mkdir()
        for name in ("voxy_web.js", "voxy_web_bg.wasm"):
            shutil.copyfile(pkg / name, root / "pkg" / name)
        for name in PAGE_ASSETS:
            shutil.copyfile(WEB / name, root / name)
        handler = partial(Handler, directory=str(root))
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                connection = HTTPConnection("127.0.0.1", server.server_port, timeout=10)
                try:
                    connection.request("GET", "/index.html")
                    response = connection.getresponse()
                    if response.status != 200 or response.read() != (root / "index.html").read_bytes():
                        raise RuntimeError("terrain page failed its HTTP check")
                finally:
                    connection.close()
                yield f"http://127.0.0.1:{server.server_port}/index.html"
            finally:
                server.shutdown()
                thread.join()


def runtime_hashes_for_page(pkg):
    hashes = runtime_hashes(pkg)
    for name in PAGE_ASSETS:
        key = "page" if name == "index.html" else name.replace(".mjs", "").replace("-", "_")
        hashes[key + "_sha256"] = hashlib.sha256((WEB / name).read_bytes()).hexdigest()
    return hashes


def run_backend(args, browser_path, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    state_path = folder / "state.json"
    for path in (state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node,
            str(WEB / "tests/terrain-audio.mjs"),
            port,
            f"{url}?backend={backend}&voxel=1",
            str(state_path),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(
                command, stdout=log, stderr=subprocess.STDOUT, check=True,
                timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    validate_state(state, backend)
    return version, state


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=240)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm",
                 WEB / "index.html", WEB / "tests/terrain-audio.mjs"):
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
    report = {
        "passed": False,
        "browser": {"executable": str(browser_path)},
        "runtime": runtime_hashes_for_page(args.pkg),
        "results": {},
    }
    with serve_terrain(args.pkg) as url:
        for backend in backends:
            try:
                version, state = run_backend(args, browser_path, url, backend, args.output)
                if not report["browser"].get("version"):
                    report["browser"]["version"] = version
                report["results"][backend] = {"passed": True, "state": state}
                settled = state["phases"]["settled"]
                print(f"{backend}: PASS ticks={state['ticks']} frames={state['audio']['frames']} "
                      f"occ={role(settled, 'occluded-below')['occlusionGain']:.6f} "
                      f"edited={role(state['phases']['edited'], 'occluded-below')['occlusionGain']:.6f} "
                      f"cache={state['phases']['idle']['cache']}", flush=True)
            except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
                print(f"{backend}: FAIL {error}", flush=True)
                report["results"][backend] = {"passed": False, "error": str(error)}
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(
        json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
