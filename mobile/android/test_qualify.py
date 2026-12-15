"""Regression tests for raw ADB screencaps of the NativeActivity demo."""
import importlib.util
from pathlib import Path
import struct
import unittest

spec = importlib.util.spec_from_file_location("android_qualify", Path(__file__).with_name("qualify.py"))
qualify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(qualify)


def screenshot(*, fmt=1, header=16, fill=0xff, edge=None):
    buf = bytearray(4 * 100 * 100)
    buf[3::4] = bytes([fill]) * 10000
    for row in range(40, 60):
        for col in range(35, 65):
            buf[4 * (row * 100 + col) + (col < 50)] = 190
    if edge is not None:
        buf[(50 * 100 + edge) * 4] = 255
    return struct.pack("<III", 100, 100, fmt) + bytes(header - 12) + buf


class FrameValidation(unittest.TestCase):
    def test_formats_and_unused_channels(self):
        reading = qualify.center(screenshot())
        self.assertEqual(reading["colors"], 3)
        self.assertEqual(reading["clear_side_pixels"], 2)
        self.assertEqual(qualify.center(screenshot(fmt=2, header=12, fill=0)), reading)

    def test_black_or_degenerate(self):
        frame = bytearray(screenshot())
        frame[16:] = bytes(40000)
        for pixels in range(3):
            with self.assertRaisesRegex(RuntimeError, "geometry"):
                qualify.center(frame)
            frame[16 + 4 * (5050 + pixels)] = 1 + pixels

    def test_both_side_margins(self):
        for edge in (0, 1, 98, 99):
            with self.assertRaisesRegex(RuntimeError, "boundary"):
                qualify.center(screenshot(edge=edge))

    def test_malformed_frames(self):
        for frame in (b"", bytes(12), screenshot()[:-1], screenshot(fmt=4), screenshot(header=20)):
            with self.assertRaises(RuntimeError):
                qualify.center(frame)


if __name__ == "__main__":
    unittest.main()
