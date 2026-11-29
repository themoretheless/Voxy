//! Built-in native CPU/GPU frame-time attribution and VRAM residency profiler for `voxy_editor`.

use crate::frame_attribution::DomainTimingUs;
use crate::panels::Panels;
use crate::{App, ModelGraphics};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use voxy_render::SpriteBatch;

const FRAME_BUDGET_US: u64 = 8_333;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilerSnapshot {
    pub frames_recorded: u64,
    pub fps_x10: u32,
    pub dominant_domain: String,
    pub mean: DomainTimingUs,
    pub p95_total_us: u64,
    pub p99_total_us: u64,
    pub max_total_us: u64,
    pub gpu_geometry_live_bytes: u64,
    pub gpu_geometry_budget_bytes: u64,
    pub gpu_image_live_bytes: u64,
    pub gpu_image_budget_bytes: u64,
    pub gpu_resident_models: usize,
    pub scene_objects: usize,
    pub render_instances: usize,
    pub simulation_ticks: u64,
}

impl App {
    pub(crate) fn capture_profiler_snapshot(&self) -> ProfilerSnapshot {
        let attr = self.frame_attribution.snapshot();
        let fps_x10 = 10_000_000_u64
            .checked_div(attr.mean.total_cpu_us)
            .and_then(|v| u32::try_from(v.min(99_999)).ok())
            .unwrap_or(0);
        let (geo_live, geo_budget, img_live, img_budget, models) =
            self.graphics.as_ref().map_or((0, 0, 0, 0, 0), |g| {
                let model_geo: u64 = g.models.values().map(ModelGraphics::geometry_bytes).sum();
                (
                    g.residency_cache.geometry_live.max(model_geo),
                    g.residency_cache.geometry_budget,
                    g.residency_cache.live_bytes(),
                    g.residency_cache.budget,
                    g.models.len(),
                )
            });
        ProfilerSnapshot {
            frames_recorded: attr.frames_recorded,
            fps_x10,
            dominant_domain: attr.dominant_domain,
            mean: attr.mean,
            p95_total_us: attr.p95.total_cpu_us,
            p99_total_us: attr.p99.total_cpu_us,
            max_total_us: attr.max.total_cpu_us,
            gpu_geometry_live_bytes: geo_live,
            gpu_geometry_budget_bytes: geo_budget,
            gpu_image_live_bytes: img_live,
            gpu_image_budget_bytes: img_budget,
            gpu_resident_models: models,
            scene_objects: self.instances.len(),
            render_instances: self.extraction.instances().len(),
            simulation_ticks: self.play.simulation_ticks,
        }
    }
}

impl Panels {
    pub(crate) fn build_profiler_page(
        &self,
        batch: &mut SpriteBatch,
        snap: &ProfilerSnapshot,
        rx: f32,
        right: f32,
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let bar_w = (right - 12.0).max(24.0);
        let fps_whole = snap.fps_x10 / 10;
        let fps_frac = snap.fps_x10 % 10;
        let p99_ms = snap.p99_total_us as f64 / 1000.0;
        let mean_ms = snap.mean.total_cpu_us as f64 / 1000.0;

        let health_color = if snap.p99_total_us <= FRAME_BUDGET_US {
            [0.18, 0.55, 0.30, 1.0]
        } else if snap.p99_total_us <= FRAME_BUDGET_US * 2 {
            [0.62, 0.45, 0.14, 1.0]
        } else {
            [0.62, 0.20, 0.20, 1.0]
        };
        draw_bar(
            batch,
            [rx + 6.0, 114.0, bar_w, 16.0],
            snap.p99_total_us,
            FRAME_BUDGET_US,
            health_color,
            size,
        )?;
        self.text(
            batch,
            &format!("FPS {fps_whole}.{fps_frac} | avg {mean_ms:.2}ms p99 {p99_ms:.2}ms"),
            Vec2::new(rx + 8.0, 126.0),
            bar_w - 4.0,
            size,
        )?;

        let domains = [
            ("Phys", snap.mean.physics_motion_us),
            ("Anim", snap.mean.animation_us),
            ("Trig", snap.mean.triggers_behaviors_us),
            ("Aud", snap.mean.audio_us),
            ("Extr", snap.mean.scene_extraction_us),
            ("UI", snap.mean.ui_layout_us),
            ("Subm", snap.mean.render_submit_us),
            ("Acq", snap.mean.surface_acquire_us),
            ("IO", snap.mean.asset_io_poll_us),
        ];
        let denom = snap.mean.total_cpu_us.max(1);
        for (i, (name, us)) in domains.into_iter().enumerate() {
            let y = 136.0 + i as f32 * 18.0;
            draw_bar(
                batch,
                [rx + 6.0, y, bar_w, 15.0],
                us,
                denom,
                [0.16, 0.32, 0.48, 1.0],
                size,
            )?;
            self.text(
                batch,
                &format!("{name}: {:.2} ms", us as f64 / 1000.0),
                Vec2::new(rx + 8.0, y + 12.0),
                bar_w - 4.0,
                size,
            )?;
        }

        let geo_mb = snap.gpu_geometry_live_bytes as f64 / (1024.0 * 1024.0);
        let geo_lim_mb = snap.gpu_geometry_budget_bytes as f64 / (1024.0 * 1024.0);
        draw_bar(
            batch,
            [rx + 6.0, 302.0, bar_w, 16.0],
            snap.gpu_geometry_live_bytes,
            snap.gpu_geometry_budget_bytes.max(1),
            [0.24, 0.30, 0.46, 1.0],
            size,
        )?;
        self.text(
            batch,
            &format!("GPU Geo: {geo_mb:.1}/{geo_lim_mb:.0} MiB"),
            Vec2::new(rx + 8.0, 314.0),
            bar_w - 4.0,
            size,
        )?;

        let img_mb = snap.gpu_image_live_bytes as f64 / (1024.0 * 1024.0);
        let img_lim_mb = snap.gpu_image_budget_bytes as f64 / (1024.0 * 1024.0);
        draw_bar(
            batch,
            [rx + 6.0, 322.0, bar_w, 16.0],
            snap.gpu_image_live_bytes,
            snap.gpu_image_budget_bytes.max(1),
            [0.28, 0.24, 0.46, 1.0],
            size,
        )?;
        self.text(
            batch,
            &format!(
                "GPU Tex: {img_mb:.1}/{img_lim_mb:.0} MiB ({} mdl)",
                snap.gpu_resident_models
            ),
            Vec2::new(rx + 8.0, 334.0),
            bar_w - 4.0,
            size,
        )?;
        Ok(())
    }
}

fn draw_bar(
    batch: &mut SpriteBatch,
    rect: [f32; 4],
    value: u64,
    limit: u64,
    fill_color: [f32; 4],
    size: Vec2,
) -> Result<(), Box<dyn std::error::Error>> {
    Panels::solid(batch, rect, size, [0.11, 0.14, 0.18, 1.0])?;
    let ratio = if limit == 0 {
        0.0
    } else {
        (value as f32 / limit as f32).clamp(0.0, 1.0)
    };
    if ratio > 0.0 {
        Panels::solid(
            batch,
            [rect[0], rect[1], (rect[2] * ratio).max(2.0), rect[3]],
            size,
            fill_color,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InspectorMode;
    use crate::panels::Action;
    use winit::keyboard::KeyCode;

    fn render_panels(app: &App, panels: &mut Panels, playing: bool) {
        let doc = app.panel_document().unwrap();
        panels
            .build(
                &doc,
                0,
                Vec2::new(1024.0, 768.0),
                playing,
                None,
                0,
                false,
                app.inspector,
                "Texture: none",
                "Prefab",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
    }

    #[test]
    fn profiler_toggles_via_f3_and_header_in_authoring_and_play_modes() {
        let root = std::env::temp_dir().join(format!(
            "voxy-profiler-panel-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let model = root.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut app = App::new(&model, false).unwrap();

        for _ in 0..8 {
            app.frame_attribution.record(DomainTimingUs {
                physics_motion_us: 900,
                animation_us: 300,
                triggers_behaviors_us: 100,
                audio_us: 50,
                scene_extraction_us: 400,
                ui_layout_us: 250,
                render_submit_us: 1500,
                surface_acquire_us: 300,
                asset_io_poll_us: 200,
                total_cpu_us: 4000,
            });
        }
        let snap = app.capture_profiler_snapshot();
        assert_eq!(snap.frames_recorded, 8);
        assert_eq!(snap.fps_x10, 2500);
        assert_eq!(snap.dominant_domain, "render_submit");
        assert_eq!(snap.p99_total_us, 4000);

        assert_eq!(app.inspector, InspectorMode::Transform);
        app.edit_key(KeyCode::F3).unwrap();
        assert_eq!(app.inspector, InspectorMode::Profiler);

        let mut panels = Panels::new().unwrap();
        panels.profiler = Some(snap);
        render_panels(&app, &mut panels, false);
        let header_rect = panels
            .regions
            .iter()
            .find(|(_, a)| *a == Action::Profiler)
            .unwrap()
            .0;

        app.toggle_play().unwrap();
        assert!(app.play.playing.is_some());
        render_panels(&app, &mut panels, true);
        let hit = panels
            .hit(Vec2::new(
                header_rect[0] + header_rect[2] * 0.5,
                header_rect[1] + header_rect[3] * 0.5,
            ))
            .unwrap();
        assert_eq!(hit, Action::Profiler);
        app.panel_action(hit).unwrap();
        assert_eq!(app.inspector, InspectorMode::Transform);
        app.edit_key(KeyCode::F3).unwrap();
        assert_eq!(app.inspector, InspectorMode::Profiler);

        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
}
