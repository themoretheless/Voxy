#!/usr/bin/env python3
"""Exercise local VPAKs in a clean headless Chromium profile on each backend."""
import argparse
from contextlib import contextmanager
from functools import partial
import hashlib
from http.client import HTTPConnection
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ROOT / "docs/engine-status-2026-11-11/web-project-package"
WEB = ROOT / "web"


def runtime_hashes(pkg):
    return {key + "_sha256": hashlib.sha256(p.read_bytes()).hexdigest() for key, p in (
        ("wasm", pkg / "voxy_web_bg.wasm"), ("bindings", pkg / "voxy_web.js"),
        ("loader", WEB / "game-loader.mjs"), ("audio", WEB / "game-sound.mjs"),
        ("page", WEB / "game.html"), ("clock", WEB / "game-clock.mjs"))}


def fixture_path(stem):
    if stem == "morph-mixed":
        return ROOT / "docs/engine-status-2026-12-12/vmodel/morph/morph-mixed.vpak"
    if stem in ("retarget-rigid", "retarget-fade", "retarget-fade-free"):
        return ROOT / "docs/engine-status-2026-12-12/retarget" / (stem + ".vpak")
    if stem == "assembly":
        return ROOT / "docs/engine-status-2026-12-12/dynamics/assembly.vpak"
    path, = PACKAGES.rglob(stem + ".vpak")
    return path


def scenarios():
    for backend in ("webgpu", "webgl"):
        yield backend, "dynamics", "assembly", ""
        for mode in ("", "follow", "gamepad", "touch"):
            yield backend, "character", "follow" if mode else "walk", mode
    for mode in ("auto", "retry"):
        yield "webgpu", "recovery", "gltf", mode
    for stem in ("animated-gltf", "skin", "morph", "events", "morph-transition",
                 "root-motion", "root-basis", "rigid-root", "rigid-fade",
                 "rigid-fade-free", "retarget", "retarget-baked", "retarget-root", "retarget-rigid",
                 "retarget-fade", "retarget-fade-free"):
        if stem in ("retarget", "retarget-baked", "morph-transition"):
            mode = "transition"
        elif stem in ("animated-gltf", "skin", "morph"):
            mode = ""
        else:
            mode = stem
        yield "webgpu", "animation", stem, mode
    for stem, mode in (("morph", ""), ("morph-transition", "transition")):
        yield "webgl", "animation", stem, mode
    for stem in ("animated-gltf", "skin"):
        yield "webgl", "animation", stem, ""
    for backend in ("webgpu", "webgl"):
        yield backend, "animation", "morph-mixed", "morph-mixed"


class Handler(SimpleHTTPRequestHandler):
    def log_message(self, message, *args):
        if os.getenv("VOXY_WEB_TRACE") == "1":
            print(message % args, flush=True)


@contextmanager
def serve(pkg):
    # Serve just the runtime and the one VPAK fetched over HTTP by recovery.
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        (root / "pkg").mkdir()
        for name in ("voxy_web.js", "voxy_web_bg.wasm"):
            shutil.copyfile(pkg / name, root / "pkg" / name)
        for name in ("game.html", "game-clock.mjs", "game-sound.mjs", "game-loader.mjs"):
            shutil.copyfile(WEB / name, root / name)
        shutil.copyfile(PACKAGES / "gltf.vpak", root / "gltf.vpak")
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
                        raise RuntimeError("Local game page failed its HTTP check")
                finally:
                    connection.close()
                yield f"http://127.0.0.1:{server.server_port}/game.html"
            finally:
                server.shutdown()
                thread.join()


@contextmanager
def browser(executable, log):
    # Do not reuse tabs, credentials, automation hooks or a port from a running browser.
    with tempfile.TemporaryDirectory() as profile, log.open("xb") as diagnostics:
        flags = [executable, "--headless=new", "--enable-gpu", "--no-first-run",
                 "--disable-background-networking",
                 "--proxy-bypass-list=localhost;127.0.0.1",
                 "--no-default-browser-check", "--disable-sync", "--window-size=1280,900",
                 "--remote-debugging-address=127.0.0.1", "--remote-debugging-port=0",
                 f"--user-data-dir={profile}", "about:blank"]
        if os.environ.get("VOXY_WEB_NO_SANDBOX") == "1":
            # Disposable test profiles inside an outer process sandbox (for
            # example an agent qualification shell) cannot initialize
            # Chromium's nested GPU/utility sandboxes on macOS.
            flags.extend(["--no-sandbox", "--disable-gpu-sandbox", "--disable-setuid-sandbox"])
        process = subprocess.Popen(flags, stdin=subprocess.DEVNULL, stdout=diagnostics,
                                   stderr=subprocess.STDOUT)
        try:
            address = Path(profile) / "DevToolsActivePort"
            until = time.monotonic() + 45
            while not address.is_file() or not address.stat().st_size:
                if process.poll() is not None or time.monotonic() > until:
                    raise RuntimeError(f"Browser startup failed. See {log}")
                time.sleep(0.1)
            yield str(int(address.read_text().splitlines()[0]))
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def package_cases(args):
    if args.desktop:
        for name in ("atelier", "sky-relay", "river-run"):
            yield "reference", name, ""
    if args.effects:
        for name in ("shadow", "fog"):
            yield "effects", name, name


def package_path(args, suite, stem):
    if suite == "effects":
        fixture = args.effects / (stem + ".vpak")
    elif suite in ("reference", "touch"):
        fixture = args.desktop / stem / "game.vpak"
    else:
        fixture = fixture_path(stem)
    return fixture


def run(args, case, url, name):
    backend, suite, stem, mode = case
    fixture = package_path(args, suite, stem)
    script = WEB / "tests" / f"project-{suite}.mjs"
    folder = args.output / name
    folder.mkdir()
    capture = folder / ("frame" if suite == "animation" else "frame.png")
    extra = [mode, capture] if suite == "recovery" else [capture, mode]
    with browser(args.browser, folder / "browser.log") as port:
        info = HTTPConnection("127.0.0.1", int(port), timeout=15)
        try:
            info.request("GET", "/json/version")
            version = json.loads(info.getresponse().read())["Browser"]
        finally:
            info.close()
        command = ["node", script, port, f"{url}?backend={backend}", fixture, *extra]
        with (folder / "state.json").open("xb") as output, (folder / "test.log").open("xb") as log:
            subprocess.run(command, stdout=output, stderr=log, check=True, timeout=args.timeout)
    result = json.loads((folder / "state.json").read_bytes())
    if not result:
        raise ValueError(f"No game state for {name}")
    if suite in ("character", "dynamics", "reference", "effects", "touch") and not capture.is_file():
        raise ValueError(f"No capture for {name}")
    return {"fixture": fixture.name, "sha256": hashlib.sha256(fixture.read_bytes()).hexdigest(),
            "backend": backend, "browser": version, "passed": True,
            "state_sha256": hashlib.sha256((folder / "state.json").read_bytes()).hexdigest(),
            "captures": {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                         for p in sorted(folder.glob("*.png"))}}


def compare_characters(folder, results):
    comparisons = {}
    for first, gpu in results.items():
        if not first.startswith(("webgpu-character-", "webgpu-dynamics-")):
            continue
        second = first.replace("webgpu-", "webgl-", 1)
        gl = results.get(second)
        if not gl or not gl["passed"] or not gpu["passed"]:
            continue
        states = [json.loads((folder / case / "state.json").read_bytes())
                  for case in (first, second)]
        actual = [state.pop("backend", None) for state in states]
        comparisons[first.removeprefix("webgpu-")] = dict(
            same_fixture=gpu["sha256"] == gl["sha256"],
            backends=actual, same_state=states[0] == states[1] and bool(states[0]),
            same_png=bool(gpu["captures"]) and gpu["captures"] == gl["captures"])
    return comparisons


def compare_motion(folder, results):
    if __package__:
        from .test_retarget_desktop import pose_errors
    else:
        from test_retarget_desktop import pose_errors

    def read(name):
        return json.loads((folder / name / "state.json").read_bytes())

    def poses(state):
        if "snapshots" in state:
            frames = [(i, state["snapshots"][str(i)]) for i in (12, 30, 120)]
        else:
            frames = [(i, state[k]) for i, k in [(12, "before"), (16, "middle"), (96, "late"), (120, "last")]]
        rows = []
        for tick, frame in frames:
            player, = (o for o in frame["objects"] if o["id"] == "player")
            if not player["active"]:
                raise ValueError(f"inactive player at {tick}")
            rows.append(dict(step=tick, watch=dict(player=player)))
        return rows

    pairs = {}
    for source, mapped in [("rigid-root", "retarget-rigid"), ("rigid-fade", "retarget-fade"),
                           ("rigid-fade-free", "retarget-fade-free")]:
        names = ["webgpu-animation-" + name for name in (source, mapped)]
        if not all(results.get(name, {}).get("passed") for name in names):
            continue
        a, b = map(read, names)
        if a.get("received") != b.get("received") or not a["recoveredExact"] or not b["recoveredExact"]:
            raise ValueError("event or recovery mismatch on " + mapped)
        pairs[mapped] = dict(**pose_errors(poses(a), poses(b)), events=a.get("received", []))
    return pairs


def compare_touch(folder, results, reference):
    def read(path):
        return json.loads(path.read_bytes())

    states = []
    package = None
    for backend in ("webgpu", "webgl"):
        name = backend + "-touch-river-run"
        if not results.get(name, {}).get("passed"):
            continue
        case = read(folder / name / "state.json")
        if package is not None and package != results[name]["sha256"]:
            raise ValueError("touch tests used different packages")
        package = results[name]["sha256"]
        states.append(case["endurance"])
    if reference:
        summary = read(reference / "summary.json")["river-run-reset"]
        if summary["package_sha256"] != package or summary["ticks"] != 1800:
            raise ValueError("missing touch case or mismatched desktop package")
        rows = read(reference / "river-run-reset" / "direct-samples.json")
        states.append([row for row in rows if row["step"] >= 422])
    for state in states:
        if (state != states[0] or [r["step"] for r in state] != [422, 423, 424, 573, 723, 1572, 1573, 1574, 1800]):
            raise ValueError("different long-run River Run observations")
    return dict(runs=len(states), samples=len(states[0]) if states else 0, desktop=bool(reference))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--effects", type=Path, help="include the controlled captures from web_effects.py")
    parser.add_argument("--desktop", type=Path, help="include the three package replays from qualify_desktop.py")
    parser.add_argument("--endurance", type=Path, help="require touch parity with the desktop reset replay")
    parser.add_argument("--case", action="append", help="exact scenario name (repeatable)")
    parser.add_argument("--exact-pixels", action="store_true",
                        help="require paired character and dynamics PNGs to match byte for byte")
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    cases = {}
    for case in scenarios():
        backend, suite, stem, mode = case
        name = f"{backend}-{suite}-{stem}"
        if mode and not stem.endswith(mode):
            name += "-" + mode
        if name in cases:
            raise ValueError(f"duplicate case {name}")
        cases[name] = case
    for suite, name, mode in package_cases(args):
        for backend in ("webgpu", "webgl"):
            cases[f"{backend}-{suite}-{name}"] = (backend, suite, name, mode)
    if args.desktop:
        for backend in ("webgpu", "webgl"):
            cases[f"{backend}-touch-river-run"] = (backend, "touch", "river-run", "")
    selected = args.case or list(cases)
    if set(selected) - set(cases) or len(set(selected)) != len(selected):
        parser.error("choose unique names from " + ", ".join(cases))
    args.output.mkdir()
    report = {**runtime_hashes(args.pkg), "selected": selected, "results": {}}
    with serve(args.pkg) as url:
        for name in selected:
            try:
                result = run(args, cases[name], url, name)
            except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
                print(name, error, flush=True)
                result = {"passed": False, "error": type(error).__name__}
            report["results"][name] = result
            print(name, "PASS" if result["passed"] else "FAIL", flush=True)
            (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    comparisons = compare_characters(args.output, report["results"])
    report["character_pairs"] = comparisons
    try:
        report["motion_pairs"] = compare_motion(args.output, report["results"])
        report["touch_continuation"] = compare_touch(args.output, report["results"], args.endurance)
    except (OSError, KeyError, ValueError) as error:
        report["comparison_error"] = str(error)
        print(error, flush=True)
    report["exact_pixels"] = args.exact_pixels
    report["passed"] = (
        "comparison_error" not in report and all(r["passed"] for r in report["results"].values())
        and (not args.exact_pixels or bool(comparisons))
        and all(pair["same_fixture"] and pair["backends"] == ["BrowserWebGpu", "Gl"]
                and pair["same_state"] and (not args.exact_pixels or pair["same_png"])
                for pair in comparisons.values()))
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
