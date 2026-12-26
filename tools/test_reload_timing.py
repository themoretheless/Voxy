import json
import math
import unittest

if __package__:
    from .reload_timing import grid_obj, presentation_ms, summarize
else:
    from reload_timing import grid_obj, presentation_ms, summarize


class ReloadTiming(unittest.TestCase):
    def test_mesh_moves_without_turning_inside_out(self):
        for offset in (-.5, -.25, -.1, 0.):
            obj = grid_obj(180, offset)
            vertices = [list(map(float, row.split()[1:])) for row in obj.splitlines()
                        if row.startswith("v ")]
            self.assertEqual(len(vertices), 181**2)
            self.assertEqual(obj.count("\nf "), 64800)
            self.assertEqual(vertices[0], [offset, -.5, 0.])
            self.assertEqual(vertices[-1], [offset + 1., .5, 0.])
            for row in obj.splitlines():
                if row.startswith("f "):
                    a, b, c = [vertices[int(i)-1] for i in row.split()[1:]]
                    self.assertGreater((b[0]-a[0])*(c[1]-a[1]) - (b[1]-a[1])*(c[0]-a[0]), 0)
        for side in (-1, 0, 181):
            with self.assertRaises(ValueError):
                grid_obj(side)

    def test_missing_display_data_never_counts_as_fps(self):
        for bad in (None, [], [1., 1.], [0., 1.], [1., None], [1., 2., 3.],
                    [2., 1.], [math.nan, 1.], [1., math.inf], [True, 1.1]):
            self.assertIsNone(presentation_ms(bad, 2))
        self.assertAlmostEqual(presentation_ms([1., 1.008], 2)[0], 8.)

    def test_require_both_clocks_and_the_actual_publication_frames(self):
        surface = dict(resolution=[1920, 1080], frames=301, skipped=0, resized=False,
                       device_type="DiscreteGpu", display_seconds=[1 + i * .008 for i in range(301)])
        events = [
            "MODEL GPU STAGE frames=1 asset=q stage_us=20 accepted=true",
            "MODEL PUBLISHED frames=2 first_x=-0.5 asset=q publication_us=10",
            "MODEL FAILED frames=25 last_good=true asset=q publication_us=30",
            "MODEL GPU STAGE frames=110 asset=q stage_us=21 accepted=true",
            "MODEL PUBLISHED frames=111 first_x=0 asset=q publication_us=14",
        ]
        frames = [f"MODEL FRAME frame={i} interval_us=8000 tick_us=10 draw_us=7950 acquire_us=110"
                  for i in range(2, 302)]

        def run(**options):
            header = "MODEL DISPLAY " + json.dumps(surface | options)
            return summarize("\n".join([header, *frames, *events]), "a", 180)

        result = run()
        self.assertTrue(result["reload_budget_passed"])
        self.assertEqual(result["changes"][-1]["host_sample"]["frame"], 112)
        for variant in [dict(device_type="Cpu"), dict(skipped=1), dict(display_seconds=None)]:
            self.assertFalse(run(**variant)["reload_budget_passed"])
        late = surface["display_seconds"].copy()
        late[111] += .002
        self.assertFalse(run(display_seconds=late)["reload_budget_passed"])
        frames[110] = frames[110].replace("8000", "9200")
        self.assertFalse(run()["reload_budget_passed"])
        del frames[110]
        with self.assertRaisesRegex(ValueError, "missing host"):
            run()

    def test_warmup_keeps_startup_failures_and_requires_the_entire_edit(self):
        surface = dict(resolution=[1920, 1080], frames=301, skipped=0, resized=False,
                       device_type="IntegratedGpu", display_seconds=[0., *[1+i*.008 for i in range(300)]])
        events = [
            "MODEL GPU STAGE frames=0 asset=q stage_us=25 accepted=true",
            "MODEL PUBLISHED frames=1 first_x=-0.5 asset=q publication_us=10",
            "MODEL FAILED frames=124 last_good=true asset=q publication_us=45",
            "MODEL GPU STAGE frames=140 asset=q stage_us=42 accepted=true",
            "MODEL PUBLISHED frames=141 first_x=0 asset=q publication_us=12",
        ]
        frames = [f"MODEL FRAME frame={i} interval_us=8000 tick_us=10 draw_us=7950 acquire_us=110"
                  for i in range(2, 302)]

        def run(warmup=120):
            lines = ["MODEL DISPLAY " + json.dumps(surface), *frames, *events]
            return summarize("\n".join(lines), "obj", 180, warmup)

        result = run()
        self.assertFalse(result["reload_budget_passed"])
        self.assertTrue(result["warm"]["reload_budget_passed"])
        self.assertEqual(result["warm"]["edit_after_frame"], 122)
        self.assertEqual(result["warm"]["host_ms"]["interval"]["n"], 179)
        self.assertEqual(result["warm"]["changes"][0]["host_sample"]["frame"], 125)
        with self.assertRaisesRegex(ValueError, "source changed"):
            run(130)
        with self.assertRaisesRegex(ValueError, "too few"):
            run(200)
        surface["display_seconds"][121] = 0.
        self.assertFalse(run()["warm"]["reload_budget_passed"])
        surface["display_seconds"][121] = 1 + 120*.008
        frames[123] = frames[123].replace("8000", "8500")
        self.assertFalse(run()["warm"]["reload_budget_passed"])


if __name__ == "__main__":
    unittest.main()
