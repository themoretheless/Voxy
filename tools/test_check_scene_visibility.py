import unittest

from tools.check_scene_visibility import (
    FAR_TOLERANCE,
    NEAR_TOLERANCE,
    validate_adaptive,
    validate_control_region,
)


SIZE = (32, 32)


def image(box=None, color=(220, 160, 80)):
    pixels = bytearray([0, 0, 0, 255] * (SIZE[0] * SIZE[1]))
    if box:
        left, top, right, bottom = box
        for y in range(top, bottom):
            for x in range(left, right):
                offset = (y * SIZE[0] + x) * 4
                pixels[offset:offset + 3] = bytes(color)
    return bytes(pixels)


class VisualAssertionsTest(unittest.TestCase):
    def test_nonempty_near_image_passes_exact_comparison(self):
        reference = image((6, 6, 26, 26))
        validate_control_region(SIZE, reference, "reference")
        self.assertEqual(
            validate_adaptive(reference, reference, SIZE, NEAR_TOLERANCE, "near"),
            (0, 0),
        )

    def test_black_frame_is_rejected_even_with_valid_triangle_counts(self):
        reference = image((6, 6, 26, 26))
        black = image()
        with self.assertRaisesRegex(SystemExit, "empty control region"):
            validate_adaptive(reference, black, SIZE, FAR_TOLERANCE, "black")

    def test_wrong_lod_is_rejected_with_nonempty_frame(self):
        reference = image((6, 6, 26, 26))
        wrong_lod = image((8, 8, 28, 28))
        validate_control_region(SIZE, wrong_lod, "wrong LOD")
        with self.assertRaisesRegex(SystemExit, "adaptive visual regression"):
            validate_adaptive(reference, wrong_lod, SIZE, NEAR_TOLERANCE, "wrong LOD")

    def test_far_budget_also_rejects_large_difference(self):
        reference = image((6, 6, 26, 26))
        wrong_lod = image((8, 8, 28, 28))
        with self.assertRaisesRegex(SystemExit, "adaptive visual regression"):
            validate_adaptive(reference, wrong_lod, SIZE, FAR_TOLERANCE, "far wrong LOD")


if __name__ == "__main__":
    unittest.main()
