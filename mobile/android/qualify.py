#!/usr/bin/env python3
"""Check a fresh running NativeActivity on an explicitly selected Android device."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import time

APP = "dev.voxy.engine"
ACTIVITY = APP + "/android.app.NativeActivity"


class EmptySurface(RuntimeError):
    """The new NativeActivity surface has no visible frame yet."""


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def center(frame):
    """Hash the central half of the display, excluding clock and navigation overlays."""
    require(len(frame) >= 12, "truncated screencap header")
    width, height, fmt = struct.unpack_from("<III", frame)
    require(fmt in (1, 2) and min(width, height) >= 64, "need RGBA or RGBX screencap")
    offset = len(frame) - width * height * 4
    require(offset in (12, 16), "unrecognized screencap header")
    # RGBX's unused byte can change between reads of the same pose.
    start = offset + (height // 4) * width * 4
    end = offset + (3 * height // 4) * width * 4
    band = bytearray(frame[start:end])
    band[3::4] = b"\xff" * (len(band) // 4)
    left, right = width // 4, 3 * width // 4
    padding = max(1, width // 50)
    black = b"\0\0\0\xff" * padding
    rows = []
    for index in range(0, len(band), width * 4):
        row = memoryview(band)[index:index + width * 4]
        require(row[:padding * 4] == black and row[-padding * 4:] == black,
                "cube or overlay touches a horizontal screen boundary")
        rows.append(row[left * 4:right * 4])
    data = b"".join(rows)
    colors = Counter(memoryview(data).cast("I"))
    if len(colors) == 1:
        raise EmptySurface("no visible geometry in center")
    require(len(colors) >= 3 and max(colors.values()) * 100 < sum(colors.values()) * 99,
            "no visible geometry in center")
    return dict(size=[width, height], colors=len(colors), clear_side_pixels=padding,
                sha256=hashlib.sha256(data).hexdigest())


class Device:
    def __init__(self, args):
        self.command = [args.adb, "-s", args.serial]
        self.output = args.output

    def run(self, *args):
        return subprocess.check_output(self.command + list(map(str, args)), timeout=45)

    def shell(self, *args):
        return self.run("shell", *args).decode().strip()

    def focused(self):
        return any(APP + "/" in line and "mCurrentFocus" in line
                   for line in self.shell("dumpsys", "window", "displays").splitlines())

    def check_pid(self, pid):
        require(self.shell("pidof", APP) == pid, "process changed during the test")

    def sample(self, report, name):
        self.check_pid(report["pid"])
        require(self.focused(), "Voxy is no longer in the foreground")
        reading = center(self.run("exec-out", "screencap"))
        self.check_pid(report["pid"])
        require(self.focused(), "application lost focus during capture")
        report["captures"][name] = reading
        print(name, reading, flush=True)
        return reading["sha256"]

    def first_visible(self, report, name):
        # Android can report focus while Vulkan is still attaching the new
        # surface. Compare the first nonblank image, even if it is wrong.
        start = time.monotonic()
        for attempt in range(10):
            try:
                result = self.sample(report, name)
            except EmptySurface:
                if attempt == 9 or time.monotonic() - start >= 45:
                    raise
                time.sleep(0.25)
            else:
                report["captures"][name]["blank_reads"] = attempt
                return result

    def wait_focus(self, expected):
        until = time.monotonic() + 45
        while self.focused() != expected:
            require(time.monotonic() < until, "window focus did not change")
            time.sleep(0.25)

    def start(self):
        return self.shell("am", "start", "-W", "-a", "android.intent.action.MAIN",
                          "-c", "android.intent.category.LAUNCHER", "-f", "0x10200000",
                          "-n", ACTIVITY)

    def exercise(self, report):
        require(self.run("get-state").strip() == b"device", "ADB device is not ready")
        report["api"] = int(self.shell("getprop", "ro.build.version.sdk"))
        report["abi"] = self.shell("getprop", "ro.product.cpu.abi")
        report["emulator"] = self.shell("getprop", "ro.kernel.qemu") == "1"
        require(self.focused(), "start the freshly installed Voxy activity before running this test")
        report["pid"] = self.shell("pidof", APP)
        require(report["pid"].isdigit(), "expected one Voxy process")
        initial = self.first_visible(report, "running")
        time.sleep(0.5)
        require(self.sample(report, "animated") != initial, "no animation before touch")
        width, height = report["captures"]["animated"]["size"]
        self.shell("input", "tap", width // 2, height // 2)
        time.sleep(1)
        paused = self.sample(report, "paused")
        time.sleep(0.5)
        require(self.sample(report, "paused_again") == paused, "tap did not stop animation")
        self.shell("input", "swipe", width // 3, height // 2, width * 2 // 3, height // 2, 700)
        time.sleep(1)
        rotated = self.sample(report, "rotated")
        require(rotated != paused, "drag did not rotate the scene")
        require(self.sample(report, "rotated_again") == rotated, "drag resumed playback")
        self.shell("input", "keyevent", "KEYCODE_HOME")
        self.wait_focus(False)
        time.sleep(1)
        self.check_pid(report["pid"])
        self.start()
        self.wait_focus(True)
        time.sleep(1)
        require(self.first_visible(report, "foreground") == rotated, "pose changed over backgrounding")
        self.shell("input", "tap", width // 2, height // 2)
        time.sleep(1)
        resumed = self.sample(report, "resumed")
        require(resumed != rotated and self.sample(report, "advancing") != resumed,
                "animation failed to restart")
        report["passed"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--serial", required=True)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    args.output.mkdir()
    report = dict(passed=False, captures={})
    try:
        Device(args).exercise(report)
    finally:
        (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
