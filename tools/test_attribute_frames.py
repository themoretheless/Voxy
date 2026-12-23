"""Regression checks for slow-frame attribution."""
import unittest

if __package__:
    from .attribute_frames import attribute
    from .benchmark_presentation import require_release
else:
    from attribute_frames import attribute
    from benchmark_presentation import require_release


def report(**changed):
    data = dict(project="p", build_profile="release", intervals_ms=[5.0] * 5,
                cpu_update_samples_ms=[1.0] * 5, cpu_prepare_samples_ms=[1.0] * 5,
                cpu_submit_samples_ms=[1.0] * 5, surface_acquire_samples_ms=[0.5] * 5,
                gpu_scene_samples_ms=[2.0] * 5, transition_frames=[])
    data.update(changed)
    return data


class AttributionChecks(unittest.TestCase):
    def labels(self, **changed):
        return [f["label"] for f in attribute(report(**changed))["frames"]]

    def test_each_slow_frame_gets_its_largest_component(self):
        self.assertEqual(self.labels(), [])
        slow = [5.0, 5.0, 20.0, 5.0, 5.0]
        spike = [1.0, 1.0, 15.0, 1.0, 1.0]
        self.assertEqual(self.labels(intervals_ms=slow, cpu_update_samples_ms=spike), ["update"])
        self.assertEqual(self.labels(intervals_ms=slow, cpu_prepare_samples_ms=spike), ["prepare"])
        self.assertEqual(self.labels(intervals_ms=slow), ["outside_frame"])
        self.assertEqual(self.labels(intervals_ms=slow, cpu_submit_samples_ms=spike,
                                     surface_acquire_samples_ms=[0.5, 0.5, 14.5, 0.5, 0.5]),
                         ["acquire"])

    def test_gpu_and_transitions_take_precedence_over_waits(self):
        slow = [5.0, 5.0, 20.0, 5.0, 5.0]
        self.assertEqual(self.labels(intervals_ms=slow,
                                     gpu_scene_samples_ms=[2.0, 2.0, 18.0, 2.0, 2.0]), ["gpu"])
        result = attribute(report(intervals_ms=slow, transition_frames=[2]))
        self.assertEqual(result["over_budget_by_label"], {"transition": 1})
        self.assertEqual(result["interval_ms"]["steady_max"], 5.0)
        self.assertEqual(result["interval_ms"]["transition_max"], 20.0)

    def test_vsync_jitter_is_not_late_but_a_missed_refresh_is(self):
        def windowed(times, **changed):
            return attribute(report(intervals_ms=[8.4] * 5, present_mode="Fifo",
                                    display={"seconds_including_anchor": times}, **changed))
        steady = [i / 120 for i in range(6)]
        self.assertEqual(windowed(steady)["over_budget"], 0)
        self.assertEqual(windowed(steady)["missed_refreshes"], 0)
        gap = [0, 1 / 120, 2 / 120, 3 / 120, 6 / 120, 7 / 120]
        self.assertEqual(windowed(gap)["missed_refreshes_by_cause"], {"not_explained_by_game": 2})
        self.assertEqual([f["frame"] for f in windowed(gap)["frames"]], [3])
        self.assertEqual(windowed(gap, gpu_scene_samples_ms=[2.0, 9.0, 2.0, 2.0, 2.0])
                         ["missed_refreshes_by_cause"], {"gpu": 2})
        self.assertEqual(windowed(gap, transition_frames=[2])["missed_refreshes_by_cause"],
                         {"transition": 2})
        with self.assertRaises(ValueError):
            windowed(steady[:-1])

    def test_partial_series_and_debug_players_are_rejected(self):
        with self.assertRaises(ValueError):
            attribute(report(gpu_scene_samples_ms=[2.0] * 4))
        require_release(report())
        require_release(report(build_profile="debug"), allow_debug=True)
        for profile in ("debug", None):
            with self.assertRaises(ValueError):
                require_release(report(build_profile=profile))


if __name__ == "__main__":
    unittest.main()
