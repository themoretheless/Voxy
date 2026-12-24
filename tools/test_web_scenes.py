#!/usr/bin/env python3
"""Headless Chromium E2E for scene changes in browser projects.

Walks every scene of a multi-scene .vpak in laps through the real web/game.html
page on WebGPU and WebGL. A scene seen before must look the same, select the
same levels of detail and upload none of its models again. A second check
switches a light off at run time and compares the frame with a scene that never
had one.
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
DEFAULT_FIXTURE = ROOT / "docs/engine-status-2026-12-12/vmodel/scenes/browser-scenes.vpak"
SCENES = 6
# Uniforms, poses and (on WebGL) skinned vertices, but not the 24 KiB of the
# certified model.
REVISIT_BYTES = 16 * 1024


def run_script(args, browser_path, url, backend, folder, script, extra=()):
    with browser(browser_path, folder / f"{script}-browser.log") as port:
        version = read_browser_version(port)
        head = [args.node, str(WEB / f"tests/project-{script}.mjs"), port,
                f"{url}?backend={backend}", str(args.fixture)]
        with (folder / f"{script}.log").open("xb") as log:
            subprocess.run([*head, *extra], stdout=log, stderr=subprocess.STDOUT,
                           check=True, timeout=args.timeout,
                           env=dict(os.environ, VOXY_WEB_HEADED="0"))
    return version


def run_backend(args, browser_path, url, backend):
    folder = args.output / backend
    folder.mkdir(parents=True)
    version = run_script(args, browser_path, url, backend, folder, "scenes",
                         (str(SCENES), str(folder), str(args.laps), str(REVISIT_BYTES)))
    run_script(args, browser_path, url, backend, folder, "light", (str(folder),))
    state = json.loads((folder / "visits.json").read_bytes())
    if state["backend"] != EXPECTED_BACKENDS[backend]:
        raise ValueError(f"backend {backend} reported {state['backend']}")
    if len(state["visits"]) != SCENES * args.laps:
        raise ValueError(f"only {len(state['visits'])} scenes visited")
    return {"passed": True, "browser_version": version, **state}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", type=Path, help="Chromium browser executable")
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--fixture", type=Path, default=DEFAULT_FIXTURE)
    parser.add_argument("--output", type=Path, required=True, help="new folder")
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--laps", type=int, default=2)
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args()
    backends = args.backends.split(",")
    if args.laps < 2 or not set(backends) <= set(EXPECTED_BACKENDS):
        parser.error("needs at least two laps and the webgpu or webgl backend")
    args.fixture = args.fixture.resolve(strict=True)
    args.output.mkdir(parents=True)
    browser_path = discover_browser(args.browser)
    report = {
        "browser": str(browser_path),
        "runtime": runtime_hashes(args.pkg),
        "fixture": {"path": args.fixture.name,
                    "sha256": hashlib.sha256(args.fixture.read_bytes()).hexdigest()},
        "results": {},
    }
    with serve_project(args.pkg, args.fixture) as url:
        for backend in backends:
            try:
                result = run_backend(args, browser_path, url, backend)
            except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
                result = {"passed": False, "error": f"{type(error).__name__}: {error}"}
                print(f"{backend}: {error}")
                for script in ("light", "scenes"):  # the one that failed ran last
                    log = args.output / backend / f"{script}.log"
                    if log.is_file():
                        print(log.read_text(errors="replace")[-2000:])
                        break
            report["results"][backend] = result
            print(backend, "PASS" if result["passed"] else "FAIL", flush=True)
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
