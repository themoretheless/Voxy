"""Regression checks for frame and replay admission in offscreen measurements."""
import unittest

if __package__:
    from .benchmark_offscreen import validate
    from .benchmark_presentation import summarize
else:
    from benchmark_offscreen import validate
    from benchmark_presentation import summarize


class OffscreenChecks(unittest.TestCase):
    def setUp(self):
        self.tape = dict(ticks=720, viewport=[1920, 1080])
        self.reference = dict(sceneTransitions=2, replay=[dict(tick=720, scene="finish")])
        self.summary = dict(mean=5.0, p50=5, p95=5, p99=5, max=5)
        self.data = dict(mode="offscreen", presented=0, rendered=720, display=None,
                         initial_tick=0, warmup=360, samples=360, audio_output="offline",
                         world_samples=4, output_format="Rgba8UnormSrgb", capture=None,
                         device_type="IntegratedGpu", scene_transitions=2,
                         gpu_scene_samples_ms=[5.] * 360, gpu_scene_ms=self.summary,
                         elapsed_ms=1800., submission_intervals_ms=[5.] * 360,
                         submission_interval_ms=self.summary, replay=self.reference["replay"],
                         cpu_update_ms={}, cpu_prepare_and_wait_ms={}, cpu_submit_ms={}, **self.tape)

    def check(self, hardware=True, **changed):
        return validate(dict(self.data, **changed), self.tape, 360, self.reference, hardware=hardware)

    def test_complete_render_can_never_pass_the_presentation_gate(self):
        self.assertEqual(self.check()["gpu_over_budget"], 0)
        with self.assertRaises(ValueError):
            summarize(self.data, 360, 360)
        for field, value in [("display", {}), ("presented", 720), ("mode", "window"),
                             ("device_type", "Cpu"), ("world_samples", 1)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check(**{field: value})
        self.check(device_type="Cpu", hardware=False)

    def test_partial_or_inconsistent_frames_are_rejected(self):
        for field, value in [("gpu_scene_samples_ms", [5.] * 359), ("elapsed_ms", 1799.),
                             ("gpu_scene_ms", dict(self.summary, p99=4.9)),
                             ("submission_intervals_ms", [float("nan")] + [5.] * 359),
                             ("rendered", 719), ("ticks", 719), ("capture", dict(frame=719)),
                             ("capture", dict(frame=720)),
                             ("scene_transitions", 1), ("replay", [])]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check(**{field: value})

