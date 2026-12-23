//! Bounded windowed qualification. A sample ends at successful present submission.
//! Wall intervals include event-loop pacing and are separate from CPU draw work.
//! A supported display clock additionally checks whether the submitted frames appeared.
#[path = "frame_report/offscreen.rs"]
mod offscreen;
use super::{PlayerCli, StandaloneRuntime};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Instant};
use voxy_player::replay::{Observation, Replay};
use voxy_render::{RenderOutcome, SceneSurface};

#[derive(Debug, Default)]
pub(super) struct FrameOptions {
    pub output: Option<PathBuf>,
    pub image: Option<PathBuf>,
    pub tape_path: Option<PathBuf>,
    pub warmup: Option<u32>,
    pub frames: Option<u32>,
    pub offscreen: bool,
    pub unthrottled: bool,
    pub gpu_timing: bool,
}

#[derive(Debug)]
pub(super) struct FrameReport {
    path: PathBuf,
    image: Option<PathBuf>,
    viewport: [u32; 2],
    warmup: u32,
    total: u32,
    completed: u32,
    initial_tick: u64,
    mode: wgpu::PresentMode,
    tape: Option<Replay>,
    observations: Vec<Observation>,
    retry: Option<Frame>,
    retries: u32,
    last_outcome: Option<RenderOutcome>,
    measured_retries: u32,
    last_transitions: u64,
    last_present: Instant,
    samples: Vec<Frame>,
    pub(super) gpu_timing: bool,
    timestamps: Option<voxy_render::FrameTimestampBatch>,
    display: Option<voxy_render::DisplayTimestamps>,
}

#[derive(Debug, Default)]
struct Frame {
    interval: f64,
    update: f64,
    prepare: f64,
    submit: f64,
    acquire: f64,
    /// The simulation replaced the active scene during this frame.
    transition: bool,
}

/// Timings from unoptimised builds must stay distinguishable from release ones.
const BUILD_PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

fn statistics(mut data: Vec<f64>) -> Value {
    data.sort_unstable_by(f64::total_cmp);
    let percentile = |p: usize| data[(data.len() * p).div_ceil(100) - 1];
    json!({
        "p50": percentile(50_usize), "p95": percentile(95), "p99": percentile(99),
        "max": data.last(), "mean": data.iter().sum::<f64>() / data.len() as f64,
    })
}

/// Indices into the measured samples, so the warmup is already excluded.
fn transition_frames(samples: &[Frame]) -> Vec<usize> {
    samples
        .iter()
        .enumerate()
        .filter_map(|(index, frame)| frame.transition.then_some(index))
        .collect()
}

fn display_evidence(times: &[Option<f64>], warmup: u32) -> Value {
    // The last warmup drawable anchors the first measured interval. Never
    // bridge a skipped drawable with the next successful callback.
    let series = &times[warmup as usize - 1..];
    let intervals = voxy_render::DisplayTimestamps::intervals_ms(series);
    json!({
        "source": "MTLDrawable.presentedTime",
        "seconds_including_anchor": series,
        "interval_ms": intervals.map(statistics),
    })
}

fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    fn resolved(path: &std::path::Path) -> Option<PathBuf> {
        path.canonicalize().ok().or_else(|| {
            let parent = path.parent()?;
            let parent = if parent.as_os_str().is_empty() {
                std::path::Path::new(".")
            } else {
                parent
            };
            Some(parent.canonicalize().ok()?.join(path.file_name()?))
        })
    }
    a == b || resolved(a).is_some_and(|file| Some(file) == resolved(b))
}

impl FrameOptions {
    pub fn check(&self, cli: &PlayerCli) -> Result<(), String> {
        if self.output.is_none() {
            if self.warmup.is_some()
                || self.frames.is_some()
                || self.gpu_timing
                || self.unthrottled
                || self.image.is_some()
            {
                return Err(
                    "--frames, --warmup, --frame-png, --gpu-timing and --unthrottled require --frame-report FILE"
                        .into(),
                );
            }
            return Ok(());
        }
        if self.offscreen && (self.unthrottled || !self.gpu_timing) {
            return Err(
                "--offscreen-report requires timestamps and has no presentation mode".into(),
            );
        }
        if cli.headless
            || cli.capture.is_some()
            || cli.paused
            || cli.fullscreen
            || cli.ticks > 0
            || cli.ui_click.is_some()
            || !cli.press_keys.is_empty()
            || !(320..=3840).contains(&cli.width)
            || !(240..=2160).contains(&cli.height)
        {
            return Err(
                "frame profiling requires a bounded, running game. Use --replay for input".into(),
            );
        }
        let (warmup, frames) = self.counts(cli.replay.as_ref());
        if warmup == 0 || frames == 0 || warmup.saturating_add(frames) > 36_000 {
            return Err(
                "frame report needs positive warmup and samples, total at most 36000".into(),
            );
        }
        if cli
            .replay
            .as_ref()
            .is_some_and(|t| t.ticks() != warmup + frames)
        {
            return Err("replay ticks must equal warmup plus measured frames".into());
        }
        if self
            .output
            .as_ref()
            .zip(self.image.as_ref())
            .is_some_and(|(p, q)| same_file(p, q))
            || self.output.iter().chain(&self.image).any(|p| {
                [
                    Some(&cli.target),
                    self.tape_path.as_ref(),
                    cli.save.as_ref(),
                    cli.load.as_ref(),
                ]
                .into_iter()
                .flatten()
                .any(|other| same_file(p, other))
            })
        {
            return Err("report and input/save paths must be distinct".into());
        }
        Ok(())
    }

    fn counts(&self, tape: Option<&Replay>) -> (u32, u32) {
        let warmup = self.warmup.unwrap_or(60);
        (
            warmup,
            self.frames
                .unwrap_or_else(|| tape.map_or(300, |t| t.ticks().saturating_sub(warmup))),
        )
    }

    pub fn begin(
        self,
        viewport: [u32; 2],
        initial_tick: u64,
        tape: Option<Replay>,
    ) -> Option<FrameReport> {
        let (warmup, count) = self.counts(tape.as_ref());
        Some(FrameReport {
            path: self.output?,
            image: self.image,
            viewport,
            warmup,
            total: warmup + count,
            completed: 0,
            initial_tick,
            mode: if self.unthrottled {
                wgpu::PresentMode::AutoNoVsync
            } else {
                wgpu::PresentMode::Fifo
            },
            tape,
            observations: Vec::new(),
            retry: None,
            retries: 0,
            last_outcome: None,
            measured_retries: 0,
            last_transitions: 0,
            last_present: Instant::now(),
            samples: Vec::with_capacity(count as usize),
            gpu_timing: self.gpu_timing,
            timestamps: None,
            display: None,
        })
    }
}

impl FrameReport {
    pub fn request_final_image(&self, surface: &mut SceneSurface) -> Result<(), String> {
        if self.image.is_some()
            && self.completed + 1 == self.total
            && !surface.frame_capture_pending()
        {
            surface.request_frame_capture().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn configure(&mut self, surface: &mut SceneSurface) -> Result<(), String> {
        if self.gpu_timing {
            self.display = surface.trace_display(self.total);
            self.timestamps = Some(voxy_render::FrameTimestampBatch::new(
                surface.device(),
                surface.queue(),
                self.total - self.warmup,
            )?);
        }
        surface.measure_surface_acquire();
        if self.mode == wgpu::PresentMode::AutoNoVsync {
            self.mode = surface
                .enable_unthrottled_presentation()
                .map_err(|e| e.to_string())?;
        }
        self.last_present = Instant::now();
        Ok(())
    }

    pub fn frame_timestamps(&self) -> Option<voxy_render::FrameTimestamps<'_>> {
        let index = self.completed.checked_sub(self.warmup)?;
        self.timestamps.as_ref()?.frame(index)
    }

    pub fn stalled(&self) -> bool {
        self.last_present.elapsed().as_secs() > 60
    }

    pub fn stall_reason(&self) -> String {
        format!(
            "frame report timed out waiting for presentation after {} of {} frames, {} surface retries, last outcome {:?}",
            self.completed, self.total, self.retries, self.last_outcome
        )
    }

    /// A transient surface miss retries the same completed tick. Never repeat
    /// input edges, animation events or physics for a pending presentation.
    pub fn before_frame(
        &mut self,
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
    ) -> Result<bool, String> {
        if self.viewport != size {
            return Err(format!("expected window {:?}, got {size:?}", self.viewport));
        }
        if self.retry.is_some() {
            return Ok(false);
        }
        if let Some(tape) = &self.tape {
            if self.completed == 0 && tape.samples_at(0) {
                self.observations.push(tape.sample(0, runtime)?);
            }
            tape.deliver(self.completed, runtime)?;
        }
        Ok(true)
    }

    pub fn present(
        &mut self,
        runtime: &StandaloneRuntime,
        outcome: RenderOutcome,
        begin: Instant,
        updated: Instant,
        prepared: Instant,
        acquire: std::time::Duration,
    ) -> Result<bool, String> {
        let now = Instant::now();
        let ms =
            |later: Instant, earlier: Instant| later.duration_since(earlier).as_secs_f64() * 1000.0;
        if runtime.ticks.checked_sub(self.initial_tick) != Some(u64::from(self.completed) + 1) {
            return Err(format!(
                "frame report clock diverged after {} submissions, tick {} (initial {})",
                self.completed, runtime.ticks, self.initial_tick
            ));
        }
        self.last_outcome = Some(outcome);
        let mut frame = self.retry.take().unwrap_or_default();
        frame.update += ms(updated, begin);
        frame.prepare += ms(prepared, updated);
        frame.submit += ms(now, prepared);
        frame.acquire += acquire.as_secs_f64() * 1000.;
        if outcome == RenderOutcome::SkippedValidation {
            return Err("frame report lost presentation to a validation error".into());
        }
        if outcome != RenderOutcome::Presented {
            self.retries = self.retries.saturating_add(1);
            if self.completed >= self.warmup {
                self.measured_retries = self.measured_retries.saturating_add(1);
            }
            self.retry = Some(frame);
            return Ok(false);
        }
        self.complete_frame(runtime, frame, now)
    }

    fn complete_frame(
        &mut self,
        runtime: &StandaloneRuntime,
        mut frame: Frame,
        now: Instant,
    ) -> Result<bool, String> {
        frame.transition = runtime.scene_transitions != self.last_transitions;
        self.last_transitions = runtime.scene_transitions;
        if self.completed >= self.warmup {
            frame.interval = now.duration_since(self.last_present).as_secs_f64() * 1000.;
            self.samples.push(frame);
        }
        self.last_present = now;
        self.completed += 1;
        if let Some(tape) = &self.tape
            && tape.samples_at(self.completed)
        {
            self.observations
                .push(tape.sample(self.completed, runtime)?);
        }
        Ok(self.completed == self.total)
    }

    pub fn finish(
        self,
        surface: &mut SceneSurface,
        runtime: &StandaloneRuntime,
    ) -> Result<(), String> {
        if self.completed != self.total || self.samples.is_empty() {
            return Err(format!(
                "window closed after {} of {} requested frames",
                self.completed, self.total
            ));
        }
        if let Some(message) = surface.device_failure() {
            return Err(format!("device failure: {message}"));
        }
        let capture = if let Some(path) = &self.image {
            surface
                .device()
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(std::time::Duration::from_secs(30)),
                })
                .map_err(|e| e.to_string())?;
            let (frame, result) = surface
                .take_frame_capture()
                .ok_or("missing final surface frame")?;
            let (png, size) = result?;
            if size != self.viewport {
                return Err("captured frame dimensions differ from the replay".into());
            }
            super::window_chrome::write_screenshot_png(path, &png, size)?;
            Some(json!({"frame":frame, "png_blake3":blake3::hash(&png).to_hex().to_string()}))
        } else {
            None
        };
        let gpu_samples = self
            .timestamps
            .map(voxy_render::FrameTimestampBatch::read_ms)
            .transpose()?;
        if gpu_samples
            .as_ref()
            .is_some_and(|samples| samples.len() != self.samples.len())
        {
            return Err("GPU sample count differs from presented workload".into());
        }
        let display = self
            .display
            .map(|clock| clock.read(std::time::Duration::from_secs(5)))
            .transpose()?
            .map(|times| display_evidence(&times, self.warmup));
        let info = surface.adapter_info();
        let metric = |get: fn(&Frame) -> f64| statistics(self.samples.iter().map(get).collect());
        let report = json!({
            "version": 1, "build_profile": BUILD_PROFILE,
            "project": runtime.project.descriptor.name, "scene":runtime.project.active_scene_path,
            "adapter": info.name, "backend": format!("{:?}", info.backend),
            "device_type": format!("{:?}", info.device_type),
            "driver": info.driver, "driver_info": info.driver_info,
            "present_mode": format!("{:?}", self.mode),
            "surface_format": format!("{:?}", surface.color_format()),
            "world_samples": surface.scene_sample_count(),
            "viewport": self.viewport, "warmup": self.warmup,
            "samples": self.samples.len(), "presented": self.completed,
            "surface_retries": self.retries, "measured_retries": self.measured_retries,
            "initial_tick": self.initial_tick, "ticks": runtime.ticks,
            "scene_transitions": runtime.scene_transitions,
            "capture": capture,
            "replay": self.observations,
            "audio_output": "offline",
            "timing": "CPU milliseconds between successful present submissions, one fixed 60 Hz simulation tick per frame",
            "gpu_scene_ms": gpu_samples.as_ref().map(|v| statistics(v.clone())),
            "gpu_scene_samples_ms": gpu_samples,
            "display": display,
            "interval_ms": metric(|s|s.interval),
            "cpu_update_ms": metric(|s|s.update),
            "cpu_prepare_ms": metric(|s|s.prepare),
            "cpu_submit_ms": metric(|s|s.submit),
            "surface_acquire_ms": metric(|s|s.acquire),
            "cpu_submit_excluding_acquire_ms": metric(|s|(s.submit - s.acquire).max(0.0)),
            "intervals_ms": self.samples.iter().map(|s| s.interval).collect::<Vec<_>>(),
            "cpu_update_samples_ms": self.samples.iter().map(|s| s.update).collect::<Vec<_>>(),
            "cpu_prepare_samples_ms": self.samples.iter().map(|s| s.prepare).collect::<Vec<_>>(),
            "cpu_submit_samples_ms": self.samples.iter().map(|s| s.submit).collect::<Vec<_>>(),
            "surface_acquire_samples_ms": self.samples.iter().map(|s| s.acquire).collect::<Vec<_>>(),
            "transition_frames": transition_frames(&self.samples),
        });
        let bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
        voxy_assets::save_atomic_new_file(&self.path, &bytes, 8 * 1024 * 1024)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_display_intervals_keep_the_anchor_and_every_skipped_frame() {
        let mut times = [None, Some(1.), Some(1.125), Some(1.375)];
        let clock = display_evidence(&times, 2);
        assert_eq!(clock["interval_ms"]["mean"], 187.5);
        assert_eq!(clock["interval_ms"]["max"], 250.);
        assert_eq!(clock["seconds_including_anchor"], json!([1., 1.125, 1.375]));
        for bad in [None, Some(0.), Some(1.), Some(0.75)] {
            times[2] = bad;
            assert!(display_evidence(&times, 2)["interval_ms"].is_null());
        }
        times[2] = Some(1.125);
        times[1] = None;
        assert!(display_evidence(&times, 2)["interval_ms"].is_null());
    }

    #[test]
    fn transient_surface_misses_keep_one_input_and_one_tick_and_count_the_delay() {
        use crate::loader::{LoadedPlayerProject, build_player_registry};
        use voxy_player::replay::ReplayHost;
        let registry = build_player_registry().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-3d-action");
        let project = LoadedPlayerProject::open(&root, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        let tape = Replay::parse(
            br#"{"version":1,"viewport":[960,540],"ticks":2,
            "events":[{"tick":0,"action":{"press":"W"}},{"tick":1,"action":{"release":"W"}}],
            "samples":[0,1,2]}"#,
        )
        .unwrap();
        let size = tape.viewport();
        let opts = FrameOptions {
            output: Some("report.json".into()),
            warmup: Some(1),
            ..Default::default()
        };
        let mut report = opts.begin(size, 0, Some(tape)).unwrap();
        for (index, outcome) in [
            RenderOutcome::SkippedOccluded,
            RenderOutcome::Presented,
            RenderOutcome::Reconfigured,
            RenderOutcome::SkippedTimeout,
            RenderOutcome::Presented,
        ]
        .into_iter()
        .enumerate()
        {
            let advance = report.before_frame(&mut runtime, size).unwrap();
            assert_eq!(advance, matches!(index, 0 | 2));
            if advance {
                runtime.step(size).unwrap();
            }
            let now = Instant::now();
            assert_eq!(
                report
                    .present(
                        &runtime,
                        outcome,
                        now,
                        now,
                        now,
                        std::time::Duration::from_micros(100)
                    )
                    .unwrap(),
                index == 4
            );
        }
        assert_eq!(runtime.ticks, 2);
        assert_eq!(report.observations.len(), 3);
        assert_eq!(report.samples.len(), 1);
        assert_eq!(report.completed, 2);
        assert_eq!(report.retries, 3);
        assert_eq!(report.measured_retries, 2);
        assert!((report.samples[0].acquire - 0.3).abs() < 1e-8);
        assert!(!runtime.input.state("move_z").unwrap().held);
    }

    #[test]
    fn nearest_rank_keeps_tail_spikes_and_separates_percentiles() {
        let sample = statistics((1..=100).rev().map(f64::from).collect());
        assert_eq!(sample["p50"], 50.0);
        assert_eq!(sample["p95"], 95.0);
        assert_eq!(sample["p99"], 99.0);
        assert_eq!(sample["max"], 100.0);
        assert_eq!(statistics(vec![0.25])["p99"], 0.25);
    }

    #[test]
    fn offscreen_report_has_its_own_output_and_cannot_request_presentation() {
        let parse =
            |flags: &str| super::super::parse_cli(flags.split_whitespace().map(str::to_owned));
        let good =
            parse("project --offscreen-report gpu.json --frames 30 --warmup 4 --frame-png out.png")
                .unwrap();
        assert_eq!(good.profile.counts(None), (4, 30));
        assert!(good.profile.gpu_timing);
        assert!(good.needs_checkpoint());
        for flags in [
            "project --offscreen-report",
            "project --offscreen-report a --frame-report b",
            "project --frame-report b --offscreen-report a",
            "project --offscreen-report a --offscreen-report b",
            "project --offscreen-report a --unthrottled",
            "project --offscreen-report a --fullscreen",
            "project --offscreen-report a --headless",
            "project --offscreen-report a --frame-png a",
            "project --offscreen-report a --save ./a",
            "project --offscreen-report a --paused",
            "project --offscreen-report a --ticks 1",
            "project --offscreen-report a --warmup 0",
            "project --offscreen-report a --frames 36001",
            "project --offscreen-report a --width 3841",
            "project --offscreen-report a --height 2161",
        ] {
            assert!(parse(flags).is_err(), "{flags}");
        }
    }

    #[test]
    fn invalid_frame_reports_are_rejected_before_opening_a_window() {
        let parse =
            |flags: &str| super::super::parse_cli(flags.split_whitespace().map(str::to_owned));
        for flags in [
            "project --frame-png image.png",
            "project --gpu-timing",
            "project --frame-report image.png --frame-png image.png",
            "project --frame-report report.json --frame-png ./slot --save slot",
            "project --frames 10",
            "project --warmup 1",
            "project --frame-report out --frames 0",
            "project --frame-report out --warmup 0",
            "project --frame-report out --warmup 50 --frames 35951",
            "project --frame-report out --paused",
            "project --frame-report out --headless",
            "project --frame-report project",
            "project --frame-report out --save out",
            "project --frame-report ./out --save out",
            "project --frame-report out --width 100",
            "project --frame-report out --height 2161",
        ] {
            assert!(parse(flags).is_err(), "{flags}");
        }
        let good =
            parse("project --frame-report out --frames 100 --warmup 30 --unthrottled").unwrap();
        assert_eq!(good.profile.counts(None), (30, 100));
        assert!(!good.profile.gpu_timing);
        assert!(
            parse("project --frame-report out --gpu-timing")
                .unwrap()
                .profile
                .gpu_timing
        );
    }
}
