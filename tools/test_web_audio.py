#!/usr/bin/env python3
"""Headless browser moving-audio E2E (Doppler, occlusion, reverb, pinna cue).

Serves an immutable VPAK fixture and the wasm runtime through web/game.html,
drives a CharacterBody listener with real key events on WebGPU and WebGL, and
checks observable audio status plus captured PCM beyond the browser audio
queue:
  initial  - front source occluded by a wall (0.5), rear source pinna 5 kHz,
             quiet reverb zone wet 0.6, unit Doppler;
  approach - hold W 30 ticks: listener moves toward the front source, Doppler
             pitch > 1, occlusion stays 0.5, listener leaves the reverb zone;
  clear    - hold D 25 ticks: listener moves laterally around the wall,
             occlusion becomes 1.0 (clear), Doppler pitch < 1, pinna rear cue
             remains active while the front source stays bypassed.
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
AUDIO = ROOT / "docs/engine-status-2026-12-12/audio"
DEFAULT_FIXTURE = AUDIO / "browser-audio.vpak"
REQUIRED_ENTRIES = ("project.voxy", "assets.json", "main.scene.json", "audio/tone.wav")
PHASE_TICKS = {"approach": 30, "clear": 25}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def close(value, expected, tolerance=1e-3):
    return isinstance(value, (int, float)) and math.isfinite(value) and abs(value - expected) <= tolerance


def source_at(status, low, high):
    sources = [s for s in status.get("sources", [])
               if isinstance(s.get("position"), list) and low <= s["position"][2] <= high]
    require(len(sources) == 1, f"expected one source with z in [{low},{high}], got {sources}")
    return sources[0]


def validate_state(state, backend, fixture):
    require(state.get("backend") == EXPECTED_BACKENDS[backend],
            f"reported backend {state.get('backend')} != {EXPECTED_BACKENDS[backend]}")
    require(state.get("fixture") == fixture.name, "unexpected loaded package")
    ticks = state.get("ticks")
    require(ticks == sum(PHASE_TICKS.values()), f"unexpected ticks {ticks}")
    audio = state.get("audio", {})
    require(audio.get("frames") == ticks * 800,
            f"audio frames {audio.get('frames')} != {ticks * 800}")
    require(audio.get("peak", 0) > 0 and math.isfinite(audio.get("peak", math.nan)),
            f"invalid peak {audio.get('peak')}")
    require(audio.get("rms", 0) > 0 and math.isfinite(audio.get("rms", math.nan)),
            f"invalid rms {audio.get('rms')}")
    phases = state.get("phases", {})
    for name in ("initial", "approach", "clear"):
        require(isinstance(phases.get(name), dict), f"missing phase {name}")
    phase_audio = state.get("phaseAudio", {})
    for name, expected_ticks in PHASE_TICKS.items():
        entry = phase_audio.get(name, {})
        require(entry.get("frames") == expected_ticks * 800,
                f"{name}: phase audio frames {entry.get('frames')} != {expected_ticks * 800}")
        require(entry.get("energy", 0) > 0, f"{name}: silent PCM window")

    initial = phases["initial"]
    front = source_at(initial, -1, 1)
    rear = source_at(initial, 11, 13)
    require(close(front.get("dopplerPitch"), 1.0, 1e-6),
            f"initial front Doppler {front.get('dopplerPitch')}")
    require(close(front.get("occlusionGain"), 0.5),
            f"initial front occlusion {front.get('occlusionGain')}")
    require(close(rear.get("occlusionGain"), 1.0),
            f"initial rear occlusion {rear.get('occlusionGain')}")
    require(front.get("pinnaCutoffHz") is None,
            f"initial front pinna should bypass: {front.get('pinnaCutoffHz')}")
    require(close(front.get("pinnaNotchDepth"), 0.0, 1e-6),
            f"initial front notch {front.get('pinnaNotchDepth')}")
    require(close(rear.get("pinnaCutoffHz"), 5000.0, 1e-2),
            f"initial rear pinna {rear.get('pinnaCutoffHz')}")
    require(close(rear.get("pinnaNotchDepth"), 0.9, 1e-2),
            f"initial rear notch {rear.get('pinnaNotchDepth')}")
    require(close(rear.get("pinnaElevationItd"), 0.0, 1e-7), "rear elevation ITD")
    require(close(rear.get("pinnaElevationIld"), 0.0, 1e-6), "rear elevation ILD")
    require(close(initial.get("reverbWet"), 0.6, 1e-4),
            f"initial reverb wet {initial.get('reverbWet')}")
    require(close(initial.get("listenerPosition", [None])[2], 6.0, 1e-3),
            f"initial listener {initial.get('listenerPosition')}")

    approach = phases["approach"]
    front = source_at(approach, -1, 1)
    rear = source_at(approach, 11, 13)
    require(approach["listenerPosition"][2] < 4.5,
            f"W did not approach the source: {approach.get('listenerPosition')}")
    require(front.get("dopplerPitch", 0) > 1.005,
            f"approaching Doppler {front.get('dopplerPitch')}")
    require(close(front.get("occlusionGain"), 0.5),
            f"approach occlusion {front.get('occlusionGain')}")
    require(close(approach.get("reverbWet"), 0.0, 1e-6),
            f"approach reverb wet {approach.get('reverbWet')}")
    require(rear.get("dopplerPitch", 1) < 0.995,
            f"receding rear Doppler {rear.get('dopplerPitch')}")
    require(front.get("pinnaCutoffHz") is None,
            f"approach front pinna {front.get('pinnaCutoffHz')}")
    require(close(rear.get("pinnaCutoffHz"), 5000.0, 1e-2),
            f"approach rear pinna {rear.get('pinnaCutoffHz')}")
    require(close(rear.get("pinnaNotchDepth"), 0.9, 1e-2),
            f"approach rear notch {rear.get('pinnaNotchDepth')}")

    clear = phases["clear"]
    front = source_at(clear, -1, 1)
    rear = source_at(clear, 11, 13)
    require(clear["listenerPosition"][0] > 1.0,
            f"D did not clear the wall: {clear.get('listenerPosition')}")
    require(close(front.get("occlusionGain"), 1.0),
            f"clear occlusion {front.get('occlusionGain')}")
    require(0.99 < front.get("dopplerPitch", 0) < 0.998,
            f"lateral receding Doppler {front.get('dopplerPitch')}")
    require(close(clear.get("reverbWet"), 0.0, 1e-6),
            f"clear reverb wet {clear.get('reverbWet')}")
    require(front.get("pinnaCutoffHz") is None,
            f"clear front pinna {front.get('pinnaCutoffHz')}")
    require(5000.0 <= rear.get("pinnaCutoffHz", 0) <= 5500.0,
            f"clear rear pinna {rear.get('pinnaCutoffHz')}")
    require(0.8 <= rear.get("pinnaNotchDepth", 0) <= 0.9,
            f"clear rear notch {rear.get('pinnaNotchDepth')}")
    require(close(front.get("pinnaNotchDepth"), 0.0, 1e-6),
            f"clear front notch {front.get('pinnaNotchDepth')}")
    require(close(front.get("pinnaElevationItd"), 0.0, 1e-7)
            and close(front.get("pinnaElevationIld"), 0.0, 1e-6),
            f"clear front elevation cues {front}")


def run_backend(args, browser_path, fixture, url, backend, output):
    folder = output / backend
    folder.mkdir(parents=True, exist_ok=True)
    state_path = folder / "state.json"
    for path in (state_path, folder / "test.log", folder / "browser.log"):
        path.unlink(missing_ok=True)
    with browser(browser_path, folder / "browser.log") as port:
        version = read_browser_version(port)
        command = [
            args.node,
            str(WEB / "tests/project-audio.mjs"),
            port,
            f"{url}?backend={backend}",
            str(fixture),
            str(state_path),
        ]
        with (folder / "test.log").open("xb") as log:
            subprocess.run(
                command, stdout=log, stderr=subprocess.STDOUT, check=True,
                timeout=args.timeout, env=dict(os.environ, VOXY_WEB_HEADED="0"))
    state = json.loads(state_path.read_bytes())
    validate_state(state, backend, fixture)
    return {
        "passed": True,
        "browser_version": version,
        "state": state,
        "log": (folder / "test.log").read_text(encoding="utf-8", errors="replace"),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pkg", type=Path, default=WEB / "pkg")
    parser.add_argument("--fixture", type=Path, default=DEFAULT_FIXTURE)
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--backends", default="webgpu,webgl")
    parser.add_argument("--node", default="node")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    for item in (args.pkg / "voxy_web.js", args.pkg / "voxy_web_bg.wasm",
                 args.fixture, WEB / "game.html", WEB / "tests/project-audio.mjs"):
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
    fixture = args.fixture.resolve()
    fixture_bytes = fixture.read_bytes()
    for entry in REQUIRED_ENTRIES:
        if entry.encode() not in fixture_bytes:
            parser.error(f"fixture package is missing entry {entry}")
    report = {
        "passed": False,
        "browser": {"executable": str(browser_path)},
        "runtime": runtime_hashes(args.pkg),
        "fixture": {"path": str(fixture), "sha256": hashlib.sha256(fixture_bytes).hexdigest()},
        "results": {},
    }
    with serve_project(args.pkg, fixture) as url:
        for backend in backends:
            try:
                result = run_backend(args, browser_path, fixture, url, backend, args.output)
                if not report["browser"].get("version"):
                    report["browser"]["version"] = result["browser_version"]
                report["results"][backend] = {
                    "passed": True,
                    "state": result["state"],
                }
                print(f"{backend}: PASS ticks={result['state']['ticks']} "
                      f"audioFrames={result['state']['audio']['frames']}", flush=True)
            except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
                print(f"{backend}: FAIL {error}", flush=True)
                report["results"][backend] = {"passed": False, "error": str(error)}
    report["passed"] = all(row["passed"] for row in report["results"].values())
    (args.output / "report.json").write_text(
        json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
