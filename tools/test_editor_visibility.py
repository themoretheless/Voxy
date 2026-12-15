#!/usr/bin/env python3
"""Observe native Metal redraws while one isolated editor window is minimized."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

if __package__:
    from .qualify_desktop import digest, require, write_json
else:
    from qualify_desktop import digest, require, write_json

WINDOW = r"""
import AppKit
import ApplicationServices
import Foundation
let args = CommandLine.arguments
guard AXIsProcessTrusted() else { exit(8) }
guard args.count == 4, let pid = pid_t(args[1]), pid > 1,
      let client = NSRunningApplication(processIdentifier:pid),
      let actual = client.executableURL else { exit(9) }
let expected = URL(fileURLWithPath:args[2]).resolvingSymlinksInPath()
guard actual.resolvingSymlinksInPath().path == expected.path,
      expected.lastPathComponent == "voxy_editor" else { exit(10) }
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 5)
var list: CFTypeRef?
guard AXUIElementCopyAttributeValue(app, "AXWindows" as CFString, &list) == .success,
      let windows = list as? [AXUIElement], windows.count == 1 else { exit(11) }
let win = windows[0]
let hidden = args[3] == "minimize"
let flag = NSNumber(value: hidden)
guard AXUIElementSetAttributeValue(win, "AXMinimized" as CFString, flag) == .success
else { exit(12) }
for _ in 0..<100 {
    var value: CFTypeRef?
    if AXUIElementCopyAttributeValue(win, "AXMinimized" as CFString, &value) == .success,
        (value as? Bool) == hidden { exit(0) }
    Thread.sleep(forTimeInterval:0.05)
}
exit(14)
"""


def run(editor, output, window):
    project = output / "project"
    live = output / "live"
    env = dict(os.environ, HOME=str(output), XDG_DATA_HOME=str(output / "data"),
               VOXY_EDITOR_LIVE_DIR=str(live), VOXY_GAME_SMOKE_KEEP_VISIBLE="1", VOXY_UNATTENDED_WINDOW="1")
    subprocess.run([editor, "--create-project", project, "Visibility", "--template", "sky-relay"],
                   env=env, cwd=output, timeout=120, check=True)
    scene = project / "main.scene.json"
    initial_hash = digest(scene)

    def wait(predicate):
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            require(proc.poll() is None, "window exited")
            try:
                state = json.loads((live / "status.json").read_bytes())
            except FileNotFoundError:
                state = None
            if state and state["pid"] == proc.pid and predicate(state):
                return state
            time.sleep(.05)
        raise RuntimeError("editor did not reach the expected state")

    def change(mode):
        subprocess.run([window, str(proc.pid), editor, mode], check=True, timeout=60)

    with (output / "editor.log").open("xb") as log, subprocess.Popen(
            [editor, "--project", project], env=env, cwd=output, stdout=log, stderr=log) as proc:
        try:
            ready = wait(lambda s: s["frames"] > 90 and s["panelsReady"])
            change("minimize")
            settled = time.time() + 1.
            start = wait(lambda s: s["updatedAtUnixSeconds"] >= settled and not s["panelsReady"])
            stop = wait(lambda s: s["updatedAtUnixSeconds"] >= start["updatedAtUnixSeconds"] + 3.)
            elapsed = stop["updatedAtUnixSeconds"] - start["updatedAtUnixSeconds"]
            attempts = stop["frameAttribution"]["framesRecorded"] - start["frameAttribution"]["framesRecorded"]
            change("restore")
            resumed = wait(lambda s: s["frames"] >= stop["frames"] + 30 and s["panelsReady"])
            report = dict(editor_sha256=digest(editor), elapsed_seconds=elapsed, attempts=attempts,
                          attempts_per_second=attempts / elapsed,
                          presented_while_minimized=stop["frames"] - start["frames"],
                          frames=[s["frames"] for s in [ready, start, stop, resumed]],
                          objects=[s["objectCount"] for s in [ready, resumed]])
            write_json(output / "visibility.json", report)
            print(json.dumps(report), flush=True)
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
    require(digest(scene) == initial_hash, "visibility changed stored scene")
    require(report["objects"][0] == report["objects"][1], "visibility changed object count")
    require(report["presented_while_minimized"] == 0, "frames presented while minimized")
    require(0 < attempts <= 20 * elapsed + 1, "hidden redraws exceeded 20 retries per second or stalled")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--editor", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("requires macOS with accessibility access")
    output = args.output.resolve()
    output.mkdir(parents=True)
    source = output / "window.swift"
    source.write_text(WINDOW)
    window = output / "change-window"
    subprocess.run(["swiftc", source, "-o", window], check=True, timeout=180)
    run(args.editor.resolve(strict=True), output, window)


if __name__ == "__main__":
    main()
