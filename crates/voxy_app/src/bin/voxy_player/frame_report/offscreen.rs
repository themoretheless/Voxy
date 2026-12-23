//! Offscreen throughput never supplies evidence of compositor presentation.
use super::{
    BUILD_PROFILE, Frame, FrameReport, Instant, StandaloneRuntime, json, statistics,
    transition_frames,
};
use voxy_native_player::render::OffscreenRenderer;

impl FrameReport {
    pub(crate) fn run_offscreen(mut self, runtime: &mut StandaloneRuntime) -> Result<(), String> {
        let count = self.total - self.warmup;
        let mut target = OffscreenRenderer::profiled(runtime, self.viewport, count)?;
        for _ in 0..self.warmup {
            self.render_one(runtime, &mut target)?;
        }
        // Both fences matter. Exclude warmup work and include the last GPU
        // completion. PNG readback, slot writes and query decoding follow it.
        target.drain()?;
        let start = Instant::now();
        self.last_present = start;
        for _ in 0..count {
            self.render_one(runtime, &mut target)?;
        }
        target.drain()?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        let info = target.adapter_info().clone();
        let world_samples = target.scene_sample_count();
        let png = self.image.as_ref().map(|_| target.png()).transpose()?;
        let model_views = target.last_model_views().to_vec();
        let gpu = target.finish()?;
        if gpu.len() != count as usize
            || self.samples.len() != gpu.len()
            || self.completed != self.total
        {
            return Err("incomplete offscreen workload".into());
        }
        let capture = if let Some((path, encoded)) = self.image.as_ref().zip(png) {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            voxy_assets::save_atomic_new_file(path, &encoded, 64 * 1024 * 1024)
                .map_err(|e| e.to_string())?;
            Some(
                json!({"frame": self.completed, "png_blake3": blake3::hash(&encoded).to_hex().to_string()}),
            )
        } else {
            None
        };
        let metric = |get: fn(&Frame) -> f64| statistics(self.samples.iter().map(get).collect());
        let report = json!({
            "version": 1, "mode": "offscreen", "build_profile": BUILD_PROFILE,
            "project": runtime.project.descriptor.name, "scene":runtime.project.active_scene_path,
            "adapter": info.name, "backend": format!("{:?}",info.backend),
            "device_type": format!("{:?}",info.device_type),
            "driver": info.driver, "driver_info": info.driver_info,
            "display": null, "presented": 0, "rendered": self.completed,
            "output_format": "Rgba8UnormSrgb", "world_samples":world_samples,
            "viewport": self.viewport, "warmup": self.warmup, "samples": count,
            "initial_tick":self.initial_tick, "ticks":runtime.ticks,
            "scene_transitions":runtime.scene_transitions, "capture":capture,
            "replay":self.observations, "audio_output":"offline",
            "timing":"One fixed 60 Hz simulation tick per rendered frame. Elapsed time includes final GPU completion. No display.",
            "elapsed_ms": elapsed,
            "last_model_views": model_views,
            "gpu_scene_ms": statistics(gpu.clone()), "gpu_scene_samples_ms":gpu,
            "cpu_update_ms": metric(|s|s.update),
            "cpu_prepare_and_wait_ms": metric(|s|s.prepare),
            "cpu_submit_ms": metric(|s|s.submit),
            "submission_interval_ms": metric(|s|s.interval),
            "submission_intervals_ms": self.samples.iter().map(|s|s.interval).collect::<Vec<_>>(),
            "cpu_update_samples_ms": self.samples.iter().map(|s|s.update).collect::<Vec<_>>(),
            "cpu_prepare_samples_ms": self.samples.iter().map(|s|s.prepare).collect::<Vec<_>>(),
            "cpu_submit_samples_ms": self.samples.iter().map(|s|s.submit).collect::<Vec<_>>(),
            "transition_frames": transition_frames(&self.samples),
        });
        let bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
        voxy_assets::save_atomic_new_file(&self.path, &bytes, 8 * 1024 * 1024)
            .map_err(|e| e.to_string())
    }

    fn render_one(
        &mut self,
        runtime: &mut StandaloneRuntime,
        target: &mut OffscreenRenderer,
    ) -> Result<(), String> {
        let begin = Instant::now();
        if !self.before_frame(runtime, self.viewport)? {
            return Err("unexpected window retry in offscreen run".into());
        }
        let [w, h] = self.viewport;
        runtime.advance(crate::FIXED_DT, glam::Vec2::new(w as f32, h as f32), None)?;
        let updated = Instant::now();
        if runtime.ticks.checked_sub(self.initial_tick) != Some(u64::from(self.completed) + 1) {
            return Err("offscreen simulation tick diverged".into());
        }
        let prepared = target.submit(runtime, self.completed >= self.warmup)?;
        let end = Instant::now();
        let frame = Frame {
            update: updated.duration_since(begin).as_secs_f64() * 1000.,
            prepare: prepared.duration_since(updated).as_secs_f64() * 1000.,
            submit: end.duration_since(prepared).as_secs_f64() * 1000.,
            ..Default::default()
        };
        self.complete_frame(runtime, frame, end)?;
        Ok(())
    }
}
