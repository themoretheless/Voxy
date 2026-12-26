//! The host present call, completion of the render queue and scanout are
//! independent. Keep a warmup anchor for both hardware timelines.
use super::{Gpu, benchmark_cycle};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use voxy_render::DisplayTimestamps;

const MAX_DRAWABLES: u32 = 36_000;
const ANCHOR: u64 = 180;

#[derive(Default)]
pub(super) struct WindowTiming {
    pub smoke_frames: Option<u32>,
    pub smoke_complete: bool,
    display: Option<DisplayTimestamps>,
    completions: Vec<Instant>,
    render_to_completion_ms: Vec<f64>,
    live_headroom: Vec<Option<f32>>,
}

pub(super) struct Evidence {
    pub report: Value,
    pub display_pass: bool,
    pub completion_pass: bool,
}

impl WindowTiming {
    pub fn begin_frame(&mut self, gpu: &Gpu, frame: u64, headroom: Option<f32>) {
        let first = if self.smoke_frames.is_some() {
            1
        } else {
            ANCHOR
        };
        if frame == first {
            self.display = DisplayTimestamps::subscribe(
                &gpu.surface,
                self.smoke_frames.unwrap_or(MAX_DRAWABLES),
            );
        }
        if frame >= first && self.live_headroom.len() < MAX_DRAWABLES as usize {
            self.live_headroom.push(headroom);
        }
    }

    pub fn completed(&mut self, frame: u64, start: Instant, end: Instant) {
        if (self.smoke_frames.is_some() || frame >= ANCHOR)
            && self.completions.len() < MAX_DRAWABLES as usize
        {
            self.completions.push(end);
            self.render_to_completion_ms
                .push((end - start).as_secs_f64() * 1000.);
        }
    }

    pub fn finish(&mut self, intervals: usize) -> Result<Evidence, String> {
        let count = intervals.saturating_add(1);
        let display = match self.display.take() {
            Some(trace) if count <= MAX_DRAWABLES as usize => {
                Some(trace.read_submitted(count as u32, Duration::from_secs(3))?)
            }
            _ => None,
        };
        let display_ms = display.as_deref().and_then(DisplayTimestamps::intervals_ms);
        let completion_ms: Vec<_> = self
            .completions
            .windows(2)
            .map(|pair| pair[1].saturating_duration_since(pair[0]).as_secs_f64() * 1000.)
            .collect();
        let display_pass = display_ms
            .as_ref()
            .is_some_and(|ms| within_budget(ms, intervals));
        let completion_pass = within_budget(&completion_ms, intervals)
            && within_budget(
                self.render_to_completion_ms.get(1..).unwrap_or_default(),
                intervals,
            );
        let report = json!({
            "anchor_frame": if self.smoke_frames.is_some() {1} else {ANCHOR},
            "requested_intervals": intervals,
            "display_clock": display.as_ref().map(|_| "MTLDrawable.presentedTime"),
            "display_seconds": display,
            "display_skipped": display.as_ref().map(|t| t.iter().filter(|v| **v == Some(0.)).count()),
            "display_missing": display.as_ref().map(|t| t.iter().filter(|v| v.is_none()).count()),
            "display_intervals_ms": display_ms,
            "display_p99_ms": display_ms.as_deref().and_then(p99_ms),
            "display_within_budget": display_pass,
            "completion_clock": "on_submitted_work_done host observation after the render submission",
            "render_to_completion_ms": self.render_to_completion_ms,
            "completion_intervals_ms": completion_ms,
            "completion_p99_ms": p99_ms(&completion_ms),
            "completion_within_budget": completion_pass,
            "live_headroom": self.live_headroom,
            "capacity_exceeded": count > MAX_DRAWABLES as usize,
        });
        Ok(Evidence {
            report,
            display_pass,
            completion_pass,
        })
    }

    pub fn save_smoke(
        &mut self,
        gpu: &Gpu,
        steps: u64,
        triangles: usize,
        wind: [f32; 2],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let frames = self.smoke_frames.ok_or("no window smoke requested")?;
        let evidence = self.finish(frames as usize - 1)?;
        if self.completions.len() != frames as usize
            || gpu.renderer.world_ray_query_encoded_frames() != u64::from(frames - 1)
        {
            return Err("window smoke missing a completed world-ray frame".into());
        }
        let report = json!({
            "qualification": "window_warmup_only", "benchmark_complete": false,
            "minimum_120_presented_fps_passed": false,
            "minimum_120_hdr_1080p_world_ray_presented_fps_passed": false,
            "complete_motion_cycles": 0, "frames": frames, "simulation_steps": steps,
            "adapter": format!("{:?}", gpu.adapter.get_info()),
            "output_resolution": [gpu.config.width,gpu.config.height],
            "internal_resolution": gpu.supersample.render_size(),
            "surface_format": format!("{:?}",gpu.config.format),
            "present_mode": format!("{:?}",gpu.config.present_mode),
            "colour_space": format!("{:?}",gpu.config.color_space),
            "validation_headroom": gpu.validation_headroom,
            "antialiasing": format!("{:?}", gpu.renderer.antialiasing()),
            "full_collision_triangles": triangles, "tree_instances_wood_leaves": gpu.tree_instances,
            "wind": wind, "trees_match_static_source": benchmark_cycle::trees_match_static_source(gpu.tree_instances, wind),
            "world_regions": gpu.renderer.world_ray_region_count(),
            "world_query_encoded_frames": gpu.renderer.world_ray_query_encoded_frames(),
            "window_timing": evidence.report,
        });
        let path = std::env::var_os("VOXY_STREET_BENCHMARK_REPORT").map_or_else(
            || std::path::PathBuf::from("/tmp/voxy-street-window-smoke.json"),
            std::path::PathBuf::from,
        );
        std::fs::write(&path, serde_json::to_vec_pretty(&report)?)?;
        self.smoke_complete = true;
        eprintln!("STREET WINDOW WARMUP COMPLETE {report}");
        Ok(())
    }
}

fn p99_ms(samples: &[f64]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    Some(sorted[sorted.len() * 99 / 100])
}

fn within_budget(samples: &[f64], intervals: usize) -> bool {
    samples.len() == intervals
        && samples
            .iter()
            .all(|&ms| ms > 0. && ms <= 1000. * benchmark_cycle::PHYSICS_DT)
        && p99_ms(samples).is_some_and(|p99| p99 <= 8.33)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_clocks_cannot_replace_one_another() {
        let mut timing = WindowTiming::default();
        let start = Instant::now();
        for n in 0..5 {
            let t = start + Duration::from_millis(n * 8);
            timing.completed(ANCHOR - 1 + n, t, t + Duration::from_millis(7));
        }
        let captured = timing.finish(3).unwrap();
        assert!(captured.completion_pass);
        assert!(!captured.display_pass);
        assert!(!timing.finish(4).unwrap().completion_pass);
        timing.render_to_completion_ms[2] = 9.;
        assert!(!timing.finish(3).unwrap().completion_pass);
    }

    #[test]
    fn requires_every_interval_and_the_decimal_p99_limit() {
        assert!(within_budget(&[8.33; 300], 300));
        assert!(!within_budget(&[8.333; 300], 300));
        assert!(!within_budget(&[8.; 300], 299));
        for invalid in [0., f64::NAN, -1., 8.334] {
            let mut samples = [8.; 300];
            samples[3] = invalid;
            assert!(!within_budget(&samples, 300));
        }
        assert!(!within_budget(&[], 0));
    }
}
