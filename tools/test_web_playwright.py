#!/usr/bin/env python3
"""Play the Chromium fixtures in WebKit or Firefox via optional playwright-core."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

if __package__:
    from .test_web_browser import WEB, package_cases, package_path, runtime_hashes, scenarios, serve
else:
    from test_web_browser import WEB, package_cases, package_path, runtime_hashes, scenarios, serve


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cases(args):
    for backend, suite, stem, mode in scenarios():
        if backend != "webgpu" or mode == "touch":
            continue
        if suite not in ("character", "dynamics") and not args.full:
            continue
        name = f"{suite}-{stem}"
        if mode and not stem.endswith(mode):
            name += "-" + mode
        yield name, suite, stem, mode
    for suite, stem, mode in package_cases(args):
        yield f"{suite}-{stem}", suite, stem, mode
    if args.fallback:
        yield "fallback", "fallback", "walk", ""


def compare(args, reference, key, suite, result, data):
    first = reference["results"][key]
    baseline = args.reference / key / "state.json"
    if not first["passed"] or sha(baseline) != first["state_sha256"]:
        raise ValueError("Failed or modified reference " + key)
    result.update(reference=key, same_fixture=first["sha256"] == result["sha256"])
    if result["captures"]:
        result["same_png"] = first["captures"] == result["captures"]
    result["passed"] &= result["same_fixture"]
    if suite == "recovery":
        # Each browser loses its device at a different wall-clock tick. The
        # scenario checks exact checkpoint restoration and its own uninterrupted replay.
        result["passed"] &= data["matchesUninterrupted"] is True
        return
    expected = json.loads(baseline.read_bytes())
    if suite == "dynamics":
        # Keep every pose and the local zero-difference assertion exact. Record
        # inter-driver raster differences separately from simulation state.
        left, right = expected["pixels"], data["pixels"]
        result["material_pixels"] = [left.copy(), right.copy()]
        result["same_material_pixels"] = left == right
        for colors in (left, right):
            if colors["changed"] or any(colors[key] <= 20 for key in ("pink", "green", "orange", "violet")):
                raise ValueError("mismatched assembly or missing material")
            for key in ("pink", "green", "orange", "violet"):
                colors.pop(key)
    if suite == "animation":
        # The pixel counts vary with canvas dimensions. Both drivers still check
        # the motion mask and require identical PNGs after restoring the device.
        result["same_pixel_delta"] = expected.pop("delta", None) == data.pop("delta", None)
    result["same_state"] = expected == data and bool(data)
    result["passed"] &= result["same_state"]


def scenario(args, url, case, reference):
    name, suite, stem, mode = case
    fixture = package_path(args, suite, stem)
    folder = args.output / name
    folder.mkdir()
    state, diagnostics = folder / "state.json", folder / "test.log"
    capture = folder / ("frame" if suite == "animation" else "frame.png")
    script = WEB / "tests" / f"project-{suite}.mjs"
    target = url if suite == "fallback" else f"{url}?backend={args.backend}"
    extra = [mode, capture] if suite == "recovery" else [capture, mode]
    command = ["node", script, args.engine, target, fixture, *extra]
    with state.open("xb") as output, diagnostics.open("xb") as log:
        subprocess.run(command, stdout=output, stderr=log, check=True, timeout=args.timeout,
                       env=dict(os.environ, VOXY_WEB_HEADED="1" if args.headed else "0"))
    data = json.loads(state.read_bytes())
    captures = {p.name: sha(p) for p in sorted(folder.glob("*.png"))}
    if not data or (suite != "animation" and not captures):
        raise ValueError(f"Missing state or capture for {name}")
    if any(not (folder / p).read_bytes().startswith(b"\x89PNG\r\n\x1a\n") for p in captures):
        raise ValueError(f"Invalid image for {name}")
    result = dict(fixture=fixture.name, sha256=sha(fixture), state_sha256=sha(state),
                  captures=captures, passed=True)
    if suite == "fallback":
        result.update(data)
        return result
    browser, = [json.loads(line) for line in diagnostics.read_text().splitlines()
                if line.startswith('{"browser":')]
    backend = {"Gl": "webgl", "BrowserWebGpu": "webgpu"}[browser["backend"]]
    if (args.backend not in ("auto", backend) or browser["browser"] != args.engine
            or browser["headless"] == args.headed
            or (suite in ("character", "dynamics", "reference", "effects") and browser["backend"] != data["backend"])):
        raise ValueError(f"Invalid browser or backend for {name}")
    result.update(browser)
    if reference is not None:
        compare(args, reference, backend + "-" + name, suite, result, data)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", choices=["webkit", "firefox"], required=True)
    parser.add_argument("--backend", choices=["auto", "webgl", "webgpu"], default="webgl")
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--effects", type=Path, help="include controlled captures from web_effects.py")
    parser.add_argument("--desktop", type=Path, help="include desktop replays from qualify_desktop.py")
    parser.add_argument("--reference", type=Path, help="compare state with test_web_browser.py")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--headed", action="store_true", help="use a visible, disposable profile")
    parser.add_argument("--full", action="store_true", help="include WebGPU recovery and animation")
    parser.add_argument("--fallback", action="store_true", help="also test a missing WebGPU API")
    parser.add_argument("--case", action="append", help="exact case name without backend prefix")
    args = parser.parse_args()
    if args.full and args.backend != "webgpu":
        parser.error("--full requires --backend webgpu")
    available = {case[0]: case for case in cases(args)}
    selected = args.case or list(available)
    if len(set(selected)) != len(selected) or set(selected) - available.keys():
        parser.error("choose unique names from " + ", ".join(available))
    hashes = runtime_hashes(args.pkg)
    report = dict(engine=args.engine, requested=args.backend, headed=args.headed,
                  selected=selected, results={}, passed=False, **hashes)
    reference = None
    if args.reference:
        reference = json.loads((args.reference / "report.json").read_bytes())
        if any(reference.get(k) != v for k, v in hashes.items()):
            parser.error("Chromium and Playwright must load the same runtime and game page")
    args.output.mkdir(parents=True)
    with serve(args.pkg) as url:
        for name in selected:
            try:
                result = scenario(args, url, available[name], reference)
            except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
                print(name, error, flush=True)
                result = {"passed": False, "error": type(error).__name__}
            report["results"][name] = result
            print(name, "PASS" if result["passed"] else "FAIL", flush=True)
            (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
