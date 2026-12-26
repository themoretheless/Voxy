"""Admission checks for the measured physical desktop workload."""
import json
import math
from pathlib import Path
import struct
import tempfile
import unittest

if __package__:
    from .benchmark_presentation import repeated
    from .benchmark_desktop import assess, caret_tape, verify_caret
    from .qualify_desktop import (
        FRAMES, display_result, verify_audio_rms, verify_intervals, within_frame_budget)
else:
    from benchmark_presentation import repeated
    from benchmark_desktop import assess, caret_tape, verify_caret
    from qualify_desktop import (
        FRAMES, display_result, verify_audio_rms, verify_intervals, within_frame_budget)


class FrameBudget(unittest.TestCase):
    def setUp(self):
        self.samples = [8.0] * FRAMES
        self.summary = dict(mean=8.0, p50=8.0, p95=8.0, p99=8.0, max=8.0)
        self.data = dict(device_type="IntegratedGpu", measured_retries=0,
                         interval_ms=self.summary, gpu_scene_ms=self.summary.copy())

    def test_caret_benchmark_requires_focus_at_the_end_and_each_scheduled_sample(self):
        ui = dict(text_focus=8, elements=[dict(id=8, owner="qa-callsign", text="Pilot")])
        with tempfile.TemporaryDirectory() as folder:
            save = Path(folder) / "field.slot"
            save.write_bytes(b"VOXYSAV1" + bytes(32) + json.dumps(dict(ui=ui)).encode())
            tape = caret_tape("focused")
            samples = [dict(tick=t, step=t, scene="main.scene.json", active_objects=2)
                       for t in tape["samples"]]
            verify_caret("focused", samples, tape, save)
            with self.assertRaises(ValueError):
                verify_caret("idle", samples, caret_tape("idle"), save)
            with self.assertRaises(ValueError):
                verify_caret("focused", samples[1:], tape, save)
            ui.pop("text_focus")
            save.write_bytes(b"VOXYSAV1" + bytes(32) + json.dumps(dict(ui=ui)).encode())
            verify_caret("idle", samples, caret_tape("idle"), save)
            with self.assertRaises(ValueError):
                verify_caret("focused", samples, tape, save)

    def test_caret_control_loses_if_idle_preparation_or_presentation_regresses(self):
        for metric in ("cpu_prepare_ms", "interval_ms"):
            cases = {case: dict(metrics={key: dict(p50=dict(change_percent=-5),
                                                     p99=dict(change_percent=3))
                                         for key in ("cpu_prepare_ms", "interval_ms")})
                     for case in ("focused", "idle")}
            self.assertTrue(assess(cases, "caret")["accepted"])
            cases["idle"]["metrics"][metric]["p99"]["change_percent"] = 3.01
            self.assertFalse(assess(cases, "caret")["accepted"])

    def test_pair_budgets_guard_the_other_two_games_and_the_submission_tail(self):
        games = {
            name: {"metrics": {
                key: {"p50": {"change_percent": -5}, "p99": {"change_percent": 3}}
                for key in ("cpu_prepare_ms", "gpu_scene_ms", "interval_ms")}}
            for name in ("sky-relay", "river-run", "atelier")
        }
        for mode, target, metric, other in [
                ("ui", "sky-relay", "cpu_prepare_ms", "river-run"),
                ("fog", "river-run", "gpu_scene_ms", "sky-relay")]:
            self.assertTrue(assess(games, mode)["accepted"])
            center = games[target]["metrics"][metric]["p50"]
            center["change_percent"] = -4.99
            self.assertFalse(assess(games, mode)["accepted"])
            center["change_percent"] = -5
            for name in ("atelier", other):
                for key in (metric, "interval_ms"):
                    tail = games[name]["metrics"][key]["p99"]
                    tail["change_percent"] = 3.01
                    self.assertEqual(assess(games, mode)["control_losses"], [f"{name} {key}"])
                    self.assertFalse(assess(games, mode)["accepted"])
                    tail["change_percent"] = 3

    def test_sustained_trace_repeats_real_inputs_and_rejects_truncation(self):
        for game in ("sky-relay", "river-run", "atelier"):
            tape, period = repeated(game, 10)
            self.assertEqual(tape["ticks"], period * 11)
            self.assertEqual(tape["samples"][-1], period * 11)
            self.assertLessEqual(len(tape["samples"]), 64)
            initial = [e for e in tape["events"] if e["tick"] < period]
            self.assertTrue(initial)
            self.assertEqual(tape["events"], [
                dict(e, tick=e["tick"] + period * cycle)
                for cycle in range(11) for e in initial])
        for count in (0, 15):
            with self.assertRaises(ValueError):
                repeated("river-run", count)
        count = 3600
        clock = dict(source="MTLDrawable.presentedTime",
                     seconds_including_anchor=[12 + i / 128 for i in range(count + 1)],
                     interval_ms={key: 1000 / 128 for key in self.summary})
        data = {**self.data, "backend": "Metal", "display": clock}
        self.assertTrue(display_result(data, frames=count)["budget_met"])
        with self.assertRaises(ValueError):
            display_result(data)
        with self.assertRaises(ValueError):
            verify_intervals(self.samples[:-1], self.summary, frames=FRAMES - 1)
        clock["seconds_including_anchor"][-1] = 0
        with self.assertRaises(ValueError):
            display_result(data, frames=count)
        clock["interval_ms"] = None
        bad = display_result(data, frames=count)
        self.assertFalse(bad["budget_met"])
        self.assertEqual(bad["visible"], count - 1)

    def test_requires_all_samples_and_consistent_metrics(self):
        verify_intervals(self.samples, self.summary)
        for wrong in (math.nan, math.inf, -1, 0, True):
            with self.assertRaises(ValueError):
                verify_intervals([wrong] + self.samples[1:], self.summary)
        with self.assertRaises(ValueError):
            verify_intervals(self.samples[:-1], self.summary)
        for key in self.summary:
            with self.assertRaises(ValueError):
                verify_intervals(self.samples, {**self.summary, key: 8.1})

    def test_display_timestamps_are_recomputed_with_last_warmup_frame(self):
        step = 1 / 128
        clock = dict(source="MTLDrawable.presentedTime",
                     seconds_including_anchor=[12 + i * step for i in range(FRAMES + 1)],
                     interval_ms={key: 1000 * step for key in self.summary})
        data = {**self.data, "backend": "Metal", "display": clock}
        self.assertTrue(display_result(data)["budget_met"])
        self.assertEqual(display_result(data)["frames_per_second"], 128)
        self.assertFalse(display_result({**data, "measured_retries": 1})["budget_met"])
        self.assertFalse(display_result({**data, "device_type": "Cpu"})["budget_met"])
        self.assertFalse(display_result(self.data)["budget_met"])
        clock["interval_ms"]["p99"] = 7
        with self.assertRaises(ValueError):
            display_result(data)
        with self.assertRaises(ValueError):
            display_result({**data, "backend": "Vulkan"})

    def test_one_missing_skipped_or_misordered_drawable_rejects_the_trace(self):
        times = [12 + i / 128 for i in range(FRAMES + 1)]
        clock = dict(source="MTLDrawable.presentedTime", seconds_including_anchor=times,
                     interval_ms=None)
        data = {**self.data, "backend": "Metal", "display": clock}
        for index, stamp in [(0, None), (0, 0), (1, 12), (42, 11), (-1, None), (-1, 0)]:
            saved = times[index]
            times[index] = stamp
            self.assertFalse(display_result(data)["budget_met"])
            times[index] = saved
        for bad in [True, -1, "12", math.inf, math.nan]:
            times[1] = bad
            with self.assertRaises(ValueError):
                display_result(data)
        times.pop()
        with self.assertRaises(ValueError):
            display_result(data)

    def test_single_stall_affects_throughput_even_when_p99_passes(self):
        self.samples[-1] = 300
        self.summary.update(max=300, mean=sum(self.samples) / FRAMES)
        verify_intervals(self.samples, self.summary)
        self.assertFalse(within_frame_budget(self.data, "interval_ms"))
        self.assertTrue(within_frame_budget(self.data, "gpu_scene_ms"))

    def test_both_measurements_need_hardware_without_retries(self):
        for metric in ("interval_ms", "gpu_scene_ms"):
            self.assertTrue(within_frame_budget(self.data, metric))
            for change in (dict(device_type="Cpu"), dict(measured_retries=1),
                           {metric: dict(mean=7, p99=8.331)}):
                self.assertFalse(within_frame_budget({**self.data, **change}, metric))

    def test_portable_audio_rms_must_match_native_doppler_report(self):
        rms = 0.0123456789
        bits = struct.unpack("<Q", struct.pack("<d", rms))[0]

        def write_slot(value):
            return b"VOXYSAV1" + bytes(32) + json.dumps(value).encode()

        with tempfile.TemporaryDirectory() as folder:
            slot = Path(folder) / "portable.slot"
            slot.write_bytes(write_slot({"rms": bits}))
            self.assertEqual(verify_audio_rms({"audioRms": rms}, slot), rms)
            # Non-Doppler portable playback used to fail later as a slot diff
            # ["audio", "rms"]; it is now rejected explicitly at the RMS boundary.
            with self.assertRaisesRegex(ValueError, "audio RMS mismatch"):
                verify_audio_rms({"audioRms": rms + 1e-4}, slot)
            for bad in (None, math.nan, math.inf, -1, "0.01"):
                with self.assertRaises(ValueError):
                    verify_audio_rms({"audioRms": bad}, slot)
            for bad_bits in (None, -1, 1 << 64, "123"):
                slot.write_bytes(write_slot({"rms": bad_bits}))
                with self.assertRaises(ValueError):
                    verify_audio_rms({"audioRms": rms}, slot)
            slot.write_bytes(b"VOXYSAV1" + bytes(32) + b"{}")
            with self.assertRaises(ValueError):
                verify_audio_rms({"audioRms": rms}, slot)
            slot.write_bytes(b"not a slot")
            with self.assertRaises(ValueError):
                verify_audio_rms({"audioRms": rms}, slot)


if __name__ == "__main__":
    unittest.main()
