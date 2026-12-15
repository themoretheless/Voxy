//! Built-in native CPU/GPU frame-time attribution and VRAM residency profiler for `voxy_editor`.

use crate::frame_attribution::DomainTimingUs;
use crate::{App, ModelGraphics};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilerSnapshot {
    pub frames_recorded: u64,
    /// Legacy reciprocal CPU work rate. Actual frame clocks are in presentation.
    pub fps_x10: u32,
    #[serde(default)]
    pub presentation: crate::PresentationSnapshot,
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
    #[serde(default)]
    pub play_paused: bool,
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
            presentation: self.live_pacing.snapshot(),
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
            play_paused: self.play_paused,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InspectorMode;
    use crate::panels::{Action, Panels};
    use glam::Vec2;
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

        for (action, paused, ticks) in [
            (Action::PausePlay, true, 0),
            (Action::StepPlay, true, 1),
            (Action::PausePlay, false, 1),
        ] {
            panels.profiler = Some(app.capture_profiler_snapshot());
            render_panels(&app, &mut panels, true);
            assert_eq!(
                panels.regions.iter().any(|(_, a)| *a == Action::StepPlay),
                app.play_paused
            );
            let (rect, _) = *panels.regions.iter().find(|(_, a)| *a == action).unwrap();
            let hit = panels
                .hit(Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + 10.))
                .unwrap();
            assert_eq!(hit, action);
            app.panel_action(hit).unwrap();
            assert_eq!(app.play_paused, paused);
            assert_eq!(app.play.simulation_ticks, ticks);
        }

        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
}
