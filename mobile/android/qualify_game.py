#!/usr/bin/env python3
"""Run one Voxy APK on a selected Android device. Diagnostic builds have isolated state."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import time
import zipfile
import zlib

ROOT = Path(__file__).resolve().parents[2]


def require(test, message):
    if not test:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def identity(apk, source, replay, smoke=False):
    sha = digest(source.read_bytes())
    require(not (smoke and replay), "ordinary packages cannot have a tape")
    suffix = "" if smoke else (".replay" if replay else ".qa")
    app = "dev.voxy.game.g" + sha[:20] + suffix
    require(apk.name == app+"-debug.apk", f"expected a dedicated {app} package")
    with zipfile.ZipFile(apk) as contents:
        member = "assets/voxy/game.vpak"
        require(contents.namelist().count("lib/arm64-v8a/libvoxy_mobile.so") == 1,
                "missing or duplicate native library")
        require(contents.namelist().count(member) == 1, "missing or duplicate game")
        require(contents.getinfo(member).file_size == source.stat().st_size and
                digest(contents.read(member)) == sha, "APK game differs from desktop")
        watch_count = contents.namelist().count("assets/voxy/watch.json")
        require(watch_count <= int(not replay and not smoke), "unexpected live watch asset")
        key = "assets/voxy/replay.json"
        require(contents.namelist().count(key) == int(bool(replay)), "unexpected replay asset")
        if replay:
            require(contents.getinfo(key).file_size == replay.stat().st_size and
                    contents.read(key) == replay.read_bytes(), "wrong input tape")
    return app


def replay_equal(result, reference):
    samples = result["samples"]
    require(samples and samples == reference["replay"], "Android replay differs from native")
    require(result["tick"] == reference["ticks"] == samples[-1]["tick"], "different tick")
    require(result["transitions"] == reference["sceneTransitions"], "different scene loads")
    require(result["scene"] == reference["scene"], "different final scene")
    require(result["audio_samples"] == result["tick"] * 1600, "wrong stereo sample count")
    require(result["touches"] == 0, "touch changed a scripted run")
    require(result["restored"] is None and not result["save_failed"], "replay affected resume slot")
    return dict(observations=len(samples), sample_sha256=digest(json.dumps(samples, sort_keys=True).encode()),
                equal=True)


class EmptySurface(ValueError):
    """Wait for the launcher to finish its transition to the playing surface."""


def capture_info(data):
    require(len(data) >= 16, "no screenshot")
    w, h, fmt = struct.unpack_from("<III", data)
    base = len(data) - w*h*4
    require(min(w, h) >= 180 and fmt in (1, 2) and base in (12, 16), "invalid screen buffer")
    colors = {data[i:i+3] for y in range(h//4, h*3//4, 9)
              for i in range(base+4*(w*y+w//4), base+4*(w*y+w*3//4), 4*9)}
    if len(colors) < 20:
        raise EmptySurface("missing world content in the middle of the screen")
    return {"size": [w, h], "center_colors": len(colors)}


def encode_screen(data, size):
    """Encode the checked screenshot itself, discarding Android's alpha/padding byte."""
    def chunk(kind, payload):
        return (struct.pack(">I", len(payload)) + kind + payload
                + struct.pack(">I", zlib.crc32(kind + payload)))

    width, height = size
    offset = len(data) - width * height * 4
    stride = 1 + 3 * width
    rows = bytearray(height * stride)
    for y in range(height):
        start = 1 + y * stride
        for channel in range(3):
            rows[start+channel:start+3*width:3] = data[offset+channel:offset+width*4:4]
        offset += 4 * width
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 3)) + chunk(b"IEND", b""))


class Device:
    def __init__(self, args, app):
        self.app = app
        self.prefix = [args.adb, "-s", args.serial]
        self.out = args.output
        self.timeout = args.timeout

    def command(self, *args, check=True):
        result = subprocess.run(self.prefix + list(map(str, args)), stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, timeout=self.timeout)
        if check and result.returncode:
            reason = (result.stderr or result.stdout).decode(errors="replace")[:800].strip()
            raise RuntimeError(f"adb {args[0]} failed ({result.returncode}) {reason}")
        return result.stdout

    def shell(self, *args, check=True):
        return self.command("shell", *args, check=check).decode(errors="replace").strip()

    def private(self, path):
        return self.command("exec-out", "run-as", self.app, "cat", path, check=False)

    def foreground(self):
        focus = self.shell("dumpsys", "window")
        require(any(self.app+"/android.app.NativeActivity" in row and "mCurrentFocus" in row
                    for row in focus.splitlines()), "game lost foreground")

    def wait(self, predicate, previous=None):
        end = time.monotonic() + self.timeout
        latest = {}
        while time.monotonic() < end:
            try:
                latest = json.loads(self.private("files/qa-state.json"))
            except (json.JSONDecodeError, UnicodeError):
                time.sleep(.4)
                continue
            failed = latest.get("event") == "failed"
            if latest.get("pid") != previous and (failed or predicate(latest)):
                live = self.shell("pidof", self.app, check=False)
                if live == str(latest["pid"]):
                    require(not failed, f"game stopped at {latest['tick']}: {latest.get('failure')}")
                    require(not latest["save_failed"], "the Android resume slot failed")
                    return latest
            time.sleep(.4)
        raise TimeoutError(f"no expected state, last report {summary(latest)}")

    def launch(self, previous=None, warm=None):
        output = self.shell("am", "start", "-W", "-n", self.app+"/android.app.NativeActivity")
        require("Status: ok" in output, output)
        state = self.wait(lambda r: r["event"] == "presented" and r["focused"] and r["frames"] >= 3
                          and (warm is None or (r["pid"] == warm["pid"] and r["starts"] > warm["starts"]
                                               and r["frames"] > warm["frames"]
                                               and r["tick"] > warm["tick"])),
                          previous)
        self.foreground()
        return state

    def capture(self, name):
        self.foreground()
        # NativeActivity can gain focus while the launcher is still fading out.
        end = time.monotonic() + min(40, self.timeout)
        blanks = 0
        previous_size = None
        while True:
            frame = self.command("exec-out", "screencap")
            self.foreground()
            try:
                proof = capture_info(frame)
                if proof["size"] == previous_size:
                    break
                previous_size = proof["size"]
            except EmptySurface:
                blanks += 1
                previous_size = None
            require(time.monotonic() < end, "no two consecutive nonempty game frames of the same size")
            time.sleep(.4)
        png = encode_screen(frame, proof["size"])
        (self.out/(name+".png")).write_bytes(png)
        return proof | dict(blank_reads=blanks, raw_sha256=digest(frame), png_sha256=digest(png))

    def ordinary(self):
        # Ordinary builds never expose the private checkpoint or a diagnostic report.
        details = self.shell("dumpsys", "package", self.app)
        flags = [line for line in details.splitlines() if "flags=[" in line or "pkgFlags=[" in line]
        require(flags and all("DEBUGGABLE" not in row for row in flags), "debuggable game")
        output = self.shell("am", "start", "-W", "-n", self.app+"/android.app.NativeActivity")
        require("Status: ok" in output, output)
        end = time.monotonic() + self.timeout
        while True:
            try:
                self.foreground()
                break
            except ValueError:
                if time.monotonic() >= end:
                    raise
                time.sleep(.4)
        pid = self.shell("pidof", self.app)
        require(pid.isdigit(), "expected one process")
        capture = self.capture("game")
        self.foreground()
        require(self.shell("pidof", self.app) == pid, "game process changed")
        return dict(pid=int(pid), debuggable=False, capture=capture)

    def tap(self, previous, x, y, predicate):
        self.foreground()
        self.shell("input", "tap", *hud_point(previous, x, y))
        return self.wait(lambda r: r["event"] == "presented" and r["pid"] == previous["pid"]
                         and r["touches"] > previous["touches"] and r["tick"] > previous["tick"]
                         and predicate(r))

    def back(self, previous):
        self.foreground()
        self.shell("input", "keyevent", "KEYCODE_HOME")
        return self.wait(lambda r: r["event"] == "suspended" and r["pid"] == previous["pid"])

    def slot(self):
        names = self.shell("run-as", self.app, "find", "files", "-name", "resume.voxyslot")
        require(re.fullmatch(r"files/[a-f0-9]{64}/saves/resume\.voxyslot", names),
                "expected exactly one private resume slot")
        payload = self.private(names)
        require(payload.startswith(b"VOXYSLOT"), "bad Android save envelope")
        (self.out/"resume.voxyslot").write_bytes(payload)
        return digest(payload)


def hud_point(state, x, y):
    """Project a reference control into the same rectangle as its displayed label."""
    screen_w, screen_h = state["size"]
    left, top, width, height = state["hud"]
    require(0 <= left < left + width <= screen_w and 0 <= top < top + height <= screen_h,
            "HUD outside window")
    require(0 <= x < 960 and 0 <= y < 540, "control outside HUD")
    return left + width*x//960, top + height*y//540


def summary(state):
    return {k:v for k,v in state.items() if k != "samples"}


LIVE_WATCH = {
    "sky-relay": ["hero"],
    "river-run": ["sapper", "wall-2-0", "wall-2-1", "wall-3-0", "wall-3-1", "wall-4-1",
                  "bridge-0-0", "bridge-0-1", "bridge-1-0", "bridge-1-1", "complete"],
    "atelier": ["jade-loop", "pearl-loop", "copper-loop", "ui-welcome-banner", "turntable",
                "closeup-turntable"],
}


def active(state, name):
    watched = state["observation"]["watch"][name]
    require(watched is not None, f"missing object {name}")
    return watched["active"]


def river(device, start):
    walls = ["wall-2-0", "wall-2-1", "wall-3-0", "wall-3-1"]
    bridge = ["bridge-0-0", "bridge-0-1", "bridge-1-0", "bridge-1-1"]

    def topology(state, solid, crossing):
        return (all(active(state, name) == solid for name in walls)
                and all(active(state, name) == crossing for name in bridge)
                and active(state, "wall-4-1"))

    if start["scene"] != "main.scene.json":
        start = device.tap(start, 60, 30, lambda s: s["scene"] == "main.scene.json")
    ready = device.tap(start, 882, 38, lambda s: s["transitions"] > start["transitions"]
                       and s["scene"] == "main.scene.json" and topology(s, True, False))
    opened = device.tap(ready, 300, 500, lambda s: topology(s, False, False))
    built = device.tap(opened, 470, 500, lambda s: topology(s, False, True))
    bridge_view = device.capture("bridge")
    repaired = device.tap(built, 663, 500, lambda s: topology(s, True, True))
    return [ready, opened, built, repaired], {"bridge":bridge_view}


def atelier(device, start):
    def selection(state, target):
        return all(active(state, name+"-loop") == (name == target)
                   for name in ("jade", "copper", "pearl"))

    if start["scene"] != "main.scene.json":
        start = device.tap(start, 60, 30, lambda s: s["scene"] == "main.scene.json")
    # Re-entering the room also resets the dismissible banner after interrupted tests.
    if not active(start, "ui-welcome-banner"):
        detail = device.tap(start, 60, 30, lambda s: s["scene"] == "closeup.scene.json")
        start = device.tap(detail, 60, 30, lambda s: s["scene"] == "main.scene.json")
    copper = device.tap(start, 478, 493, lambda s: selection(s, "copper"))
    hidden = device.tap(copper, 790, 34, lambda s: not active(s, "ui-welcome-banner"))
    detail = device.tap(hidden, 60, 30, lambda s: s["scene"] == "closeup.scene.json"
                        and active(s, "closeup-turntable") and selection(s, "jade"))
    pearl = device.tap(detail, 625, 493, lambda s: selection(s, "pearl"))
    return [copper, hidden, detail, pearl], {"detail":device.capture("detail")}


def sky_relay(device, start):
    if start["scene"] != "main.scene.json":
        start = device.tap(start, 60, 30, lambda s: s["scene"] == "main.scene.json")
    opened = device.tap(start, 60, 30, lambda r: r["transitions"] > start["transitions"] and
                        r["scene"] != start["scene"])
    podium = device.capture("podium")
    returned = device.tap(opened, 60, 30, lambda r: r["transitions"] > opened["transitions"] and
                          r["scene"] == start["scene"])
    device.shell("input", "swipe", *hud_point(returned, 240, 405), *hud_point(returned, 240, 270), 800)
    device.shell("input", "tap", *hud_point(returned, 768, 405))
    moved = device.wait(lambda r:r["touches"] >= returned["touches"]+2 and r["tick"] > returned["tick"])
    before = returned["observation"]["watch"]["hero"]["translation"]
    after_move = moved["observation"]["watch"]["hero"]["translation"]
    require(any(abs(before[i]-after_move[i]) > .01 for i in (0, 2)), "hero did not move")
    return [opened, returned, moved], {"podium":podium}


def live(device, start, source, player, game):
    watch = list(start["observation"]["watch"])
    require(set(LIVE_WATCH[game]) <= set(watch),
            "live APK needs --watch for " + ", ".join(LIVE_WATCH[game]))
    actions = {"sky-relay":sky_relay, "river-run":river, "atelier":atelier}
    states, captures = actions[game](device, start)
    hidden = device.back(states[-1])
    warm = device.launch(warm=hidden)
    require(warm["scene"] == hidden["scene"] and warm["tick"] > hidden["tick"]
            and warm["touches"] == hidden["touches"], "session did not continue after backgrounding")
    require(warm["on_resume"] == hidden["observation"], "warm resume changed scene data")
    paused = device.back(warm)
    slot_digest = device.slot()
    # Only this explicit QA package is stopped, after its private save completed.
    device.shell("am", "force-stop", device.app)
    resumed = device.launch(previous=paused["pid"])
    require(resumed["restored"] == paused["tick"] and resumed["scene"] == paused["scene"],
            "the cold Android start did not load the saved session")
    require(resumed["on_resume"] == paused["observation"], "cold resume changed scene data")
    after = device.wait(lambda r:r["tick"] > resumed["tick"] and r["pid"] == resumed["pid"])
    saved = device.capture("resumed")
    tape = device.out / "continuation.json"
    tape.write_text(json.dumps(dict(version=1, viewport=[960, 540], ticks=1,
                                    samples=[0], watch=watch)))
    continued = subprocess.check_output([player, source, "--slot-dir", device.out, "--load-slot",
                                         "resume", "--headless", "--replay", tape], timeout=device.timeout)
    host = json.loads(continued)
    require(host["replay"][0] == paused["observation"], "desktop restored a different scene")
    require(host["ticks"] == paused["tick"] + 1 and host["scene"] == paused["scene"],
            "native player failed to continue the Android slot")
    return dict(**captures, checkpoints=list(map(summary, [*states, hidden, warm, paused, resumed, after])),
                slot_sha256=slot_digest, resumed=saved, native=host)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--apk", required=True, type=Path)
    parser.add_argument("--desktop", required=True, type=Path)
    parser.add_argument("--game", choices=["sky-relay","river-run","atelier"], required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--live", action="store_true", help="exercise touch and resume in a live QA build")
    mode.add_argument("--smoke", action="store_true", help="launch an ordinary game and check visible output")
    parser.add_argument("--player", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    if args.live and not args.player:
        parser.error("--live requires --player PATH")
    folder = args.desktop/args.game
    game = folder/"game.vpak"
    replay = None if args.live or args.smoke else ROOT/"tools/reference_games"/(args.game+".json")
    app = identity(args.apk, game, replay, args.smoke)
    args.output.mkdir(parents=True, exist_ok=False)
    device = Device(args, app)
    require(device.command("get-state").strip()==b"device", "offline device")
    report = dict(game=args.game, app=app, apk_sha256=digest(args.apk.read_bytes()),
                  game_sha256=digest(game.read_bytes()), api=device.shell("getprop","ro.build.version.sdk"),
                  abi=device.shell("getprop","ro.product.cpu.abi"),
                  model=device.shell("getprop","ro.product.model"), live=args.live,
                  emulator=device.shell("getprop", "ro.kernel.qemu") == "1", smoke=args.smoke)
    print(app, "install", flush=True)
    require(b"Success" in device.command("install", "-r", args.apk), "installation failed")
    if args.smoke:
        report["launch"] = device.ordinary()
    else:
        exercise(args, report, device, folder, replay, game)
    device.foreground()
    device.shell("input", "keyevent", "KEYCODE_HOME")
    (args.output/"report.json").write_text(json.dumps(report, indent=2)+"\n")
    print("passed", args.game, report.get("start", {}).get("tick"), args.output)


def exercise(args, report, device, folder, replay, game):
    start = device.launch()
    report["start"] = summary(start)
    report["capture"] = device.capture("game")
    if replay:
        report["replay"] = replay_equal(start, json.loads((folder/"player-package.json").read_bytes()))
        (args.output/"samples.json").write_text(json.dumps(start["samples"],indent=2)+"\n")
    else:
        report["interaction"] = live(device, start, game, args.player, args.game)


if __name__ == "__main__":
    main()
