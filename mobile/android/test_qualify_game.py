"""Validation for ordinary Android packages and isolated replay and lifecycle checks."""
from pathlib import Path
import json
import struct
import tempfile
import unittest
from unittest.mock import patch
import zipfile
import zlib

import qualify_game as qa


class Qualification(unittest.TestCase):
    def test_control_positions_use_the_reported_content_rectangle(self):
        state = dict(size=[2340,1080], hud=[44,44,2252,926])
        self.assertEqual(qa.hud_point(state, 470, 500), (1146, 901))
        self.assertEqual(qa.hud_point(state, 0, 0), (44, 44))
        for bad in ([0, 0, 0, 100], [120, 0, 2252, 926], [0, -1, 100, 100]):
            with self.assertRaises(ValueError):
                qa.hud_point(dict(state, hud=bad), 470, 500)

    def test_game_and_tape_identity_precede_install(self):
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root)
            game = folder / "game.vpak"
            tape = folder / "tape.json"
            game.write_bytes(b"world")
            tape.write_bytes(b"events")
            name = "dev.voxy.game.g" + qa.digest(game.read_bytes())[:20]

            def create(suffix, replay=None):
                apk = folder / (name + suffix + "-debug.apk")
                with zipfile.ZipFile(apk, "w") as archive:
                    archive.writestr("lib/arm64-v8a/libvoxy_mobile.so", b"abi")
                    archive.write(game, "assets/voxy/game.vpak")
                    if replay:
                        archive.write(replay, "assets/voxy/replay.json")
                return apk

            ordinary = create("")
            live = create(".qa")
            scripted = create(".replay", tape)
            self.assertEqual(qa.identity(ordinary, game, None, True), name)
            self.assertEqual(qa.identity(live, game, None), name + ".qa")
            self.assertEqual(qa.identity(scripted, game, tape), name + ".replay")
            for apk in [ordinary, scripted]:
                with self.assertRaises(ValueError):
                    qa.identity(apk, game, None)
            with self.assertRaises(ValueError):
                qa.identity(live, game, None, True)
            with self.assertRaisesRegex(ValueError, "unexpected replay"):
                qa.identity(create(".qa", tape), game, None)
            tape.write_bytes(b"change")
            with self.assertRaisesRegex(ValueError, "wrong input"):
                qa.identity(scripted, game, tape)
            game.write_bytes(b"other")
            with self.assertRaises(ValueError):
                qa.identity(ordinary, game, None, True)

    def test_strict_replay_checks_every_observation_and_private_state(self):
        samples = [{"tick": 0, "watch": {"camera": [0, 1]}}, {"tick": 10}]
        expected = dict(replay=samples, ticks=10, sceneTransitions=2, scene="level")
        state = dict(samples=samples, tick=10, transitions=2, scene="level", audio_samples=16000,
                     restored=None, save_failed=False, touches=0)
        self.assertEqual(qa.replay_equal(state, expected)["observations"], 2)
        for bad in [dict(samples=[]), dict(samples=[{"tick": 0}, samples[-1]]), dict(tick=9),
                    dict(transitions=1), dict(scene="stale"), dict(audio_samples=15999),
                    dict(restored=0), dict(save_failed=True), dict(touches=1)]:
            with self.subTest(change=bad), self.assertRaises(ValueError):
                qa.replay_equal(state | bad, expected)

    def test_screenshot_excludes_system_chrome_and_rejects_invalid_surface(self):
        w, h = 270, 360
        header = struct.pack("<III", w, h, 2)
        clear = b"\1\2\3\4" * (w * h)
        chrome = bytes(range(256)) * 200
        with self.assertRaises(qa.EmptySurface):
            qa.capture_info(header + chrome + clear[len(chrome):])
        with self.assertRaises(ValueError):
            qa.capture_info(header + clear[:-1])
        rgb = b"".join(struct.pack("<I", i) for i in range(w * h))
        for extra in [b"", b"\0"*4]:
            self.assertEqual(qa.capture_info(header + extra + rgb)["size"], [w, h])
        # RGBX padding must never produce apparent scene detail.
        x = b"".join(struct.pack("<I", (i % 127) << 24) for i in range(w*h))
        with self.assertRaises(qa.EmptySurface):
            qa.capture_info(header + x)

    def test_saved_png_contains_checked_rgb_even_if_next_frame_is_black(self):
        width = height = 180
        header = struct.pack("<4I", width, height, 2, 0)
        blank = header + bytes(4 * width * height)
        pixels = bytes(range(256)) * (4 * width * height // 256 + 1)
        first = header + pixels[:4 * width * height]
        last = header + pixels[:4 * width * height][::-1]
        with tempfile.TemporaryDirectory() as root:
            device = object.__new__(qa.Device)
            device.foreground = lambda: None
            device.timeout, device.out = 10, Path(root)
            reads = iter([first, blank, first, last])
            calls = []

            def command(*args):
                calls.append(args)
                return next(reads)

            device.command = command
            with patch.object(qa.time, "sleep"):
                info = device.capture("surface")
            self.assertEqual(calls, [("exec-out", "screencap")] * 4)
            self.assertEqual(info["blank_reads"], 1)
            self.assertEqual(info["raw_sha256"], qa.digest(last))
            png = (device.out / "surface.png").read_bytes()
            self.assertEqual(info["png_sha256"], qa.digest(png))
            self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
            self.assertEqual(struct.unpack_from(">IIBB", png, 16), (width, height, 8, 2))
            size, = struct.unpack_from(">I", png, 33)
            self.assertEqual(png[37:41], b"IDAT")
            rows = zlib.decompress(png[41:41+size])
            rgb = bytearray()
            for y in range(height):
                rgb.append(0)
                for x in range(width):
                    offset = 16+4*(x+width*y)
                    rgb.extend(last[offset:offset+3])
            self.assertEqual(rows, rgb)

    def test_failed_session_does_not_wait_for_a_live_but_stopped_process(self):
        device = object.__new__(qa.Device)
        device.timeout = 1
        device.app = "game.qa"
        device.private = lambda _: json.dumps(dict(event="failed", failure="collision", tick=256, pid=7))
        device.shell = lambda *args, **kwargs: "7"
        with self.assertRaisesRegex(ValueError, "game stopped at 256: collision"):
            device.wait(lambda row: row["event"] == "presented")

    def test_warm_launch_requires_an_advancing_simulation(self):
        device = object.__new__(qa.Device)
        device.foreground = lambda: None
        device.app = "game.qa"
        device.shell = lambda *args: "Status: ok"
        hidden = dict(pid=7, tick=256, starts=2, frames=44)
        shown = dict(hidden, event="presented", focused=True, starts=3, frames=45)

        def wait(predicate, _):
            self.assertFalse(predicate(shown))
            self.assertFalse(predicate(dict(shown, pid=8, tick=257)))
            advanced = dict(shown, tick=257, frames=46)
            self.assertTrue(predicate(advanced))
            return advanced

        device.wait = wait
        self.assertEqual(device.launch(warm=hidden)["tick"], 257)
