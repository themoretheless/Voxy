//! Built-in native CPU/GPU frame-time attribution and VRAM residency profiler for `voxy_editor`.

use crate::frame_attribution::DomainTimingUs;
use crate::{App, ModelGraphics};
use serde::{Deserialize, Serialize};

/// Conservative text metrics shared with the Play controls and overlap tests.
pub(crate) const PANEL_TEXT_ASCENT: f32 = 14.;
pub(crate) const PANEL_TEXT_HEIGHT: f32 = 17.;
pub(crate) const PROFILER_NAVIGATION_BASELINE_GAP: f32 = 16.;
pub(crate) const PROFILER_NAVIGATION_ROW_STEP: f32 = 22.;
pub(crate) const PROFILER_NAVIGATION_RULE_GAP: f32 = 14.;
pub(crate) const PROFILER_NAVIGATION_NEXT_GAP: f32 = 10.;

/// Height-aware placement of the Play navigation rows below reserved controls.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProfilerNavigationLayout {
    pub baselines: Vec<f32>,
    pub row_rects: Vec<[f32; 4]>,
    pub rule_y: f32,
    pub next_y: f32,
}

/// Places navigation rows after the reserved Play-control region (`next`) and
/// clips them to the available panel height. The section starts below the
/// Pause/Step buttons, Playing/Paused tick line and selected-object translation
/// block, so it can never overlap those controls.
pub(crate) fn profiler_navigation_layout(
    next: f32,
    x: f32,
    width: f32,
    size: glam::Vec2,
    rows: usize,
) -> Option<ProfilerNavigationLayout> {
    if rows == 0 {
        return None;
    }
    let start = next + PROFILER_NAVIGATION_BASELINE_GAP;
    let limit = size.y - 4.;
    let first_bottom = start - PANEL_TEXT_ASCENT + PANEL_TEXT_HEIGHT;
    if first_bottom > limit {
        return None;
    }
    let fit = ((limit - first_bottom) / PROFILER_NAVIGATION_ROW_STEP).floor() as usize + 1;
    let count = rows.min(fit);
    let baselines: Vec<f32> = (0..count)
        .map(|index| start + index as f32 * PROFILER_NAVIGATION_ROW_STEP)
        .collect();
    let last = *baselines.last()?;
    let rule_y = last + PROFILER_NAVIGATION_RULE_GAP;
    let next_y = rule_y + PROFILER_NAVIGATION_NEXT_GAP;
    let row_rects = baselines
        .iter()
        .map(|baseline| [x, baseline - PANEL_TEXT_ASCENT, width, PANEL_TEXT_HEIGHT])
        .collect();
    Some(ProfilerNavigationLayout {
        baselines,
        row_rects,
        rule_y,
        next_y,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigation: Option<crate::play_session::PlayNavigationDiagnostics>,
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
            navigation: self.play_navigation_diagnostics(),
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
        render_panels_at(app, panels, playing, Vec2::new(1024.0, 768.0));
    }

    fn render_panels_at(app: &App, panels: &mut Panels, playing: bool, size: Vec2) {
        let doc = app.panel_document().unwrap();
        panels
            .build(
                &doc,
                0,
                size,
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

    fn label_report(panels: &Panels) -> Vec<(String, [f32; 2])> {
        let mut labels = Vec::new();
        let mut offset = 0;
        loop {
            let report = panels
                .labels
                .borrow()
                .report(
                    panels,
                    &crate::ui_probe::Query {
                        limit: Some(64),
                        offset,
                        ..Default::default()
                    },
                )
                .unwrap();
            let nodes = report["nodes"].as_array().unwrap();
            for node in nodes {
                if let Some(text) = node["text"].as_str()
                    && let Some(baseline) = node["baseline"].as_array()
                    && baseline.len() == 2
                {
                    labels.push((
                        text.to_owned(),
                        [
                            baseline[0].as_f64().unwrap() as f32,
                            baseline[1].as_f64().unwrap() as f32,
                        ],
                    ));
                }
            }
            offset += nodes.len();
            let total = report["total"].as_u64().unwrap_or(0) as usize;
            if nodes.is_empty() || offset >= total {
                break;
            }
        }
        labels
    }

    fn label_texts(panels: &Panels) -> Vec<String> {
        label_report(panels)
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    fn overlaps(left: [f32; 4], right: [f32; 4]) -> bool {
        left[0] < right[0] + right[2]
            && right[0] < left[0] + left[2]
            && left[1] < right[1] + right[3]
            && right[1] < left[1] + left[3]
    }

    fn navigation_keys() -> [&'static str; 8] {
        [
            "Navigation",
            "Routes",
            "Replan",
            "Refresh",
            "Graph",
            "Removed",
            "Unreach",
            "Error",
        ]
    }

    /// Asserts rendered navigation rows match the height-aware layout and never
    /// overlap Pause/Step buttons, the Playing/Paused tick line or the selected
    /// object/translation block.
    fn assert_navigation_layout(
        panels: &Panels,
        size: Vec2,
        rows: usize,
        expected_keys: &[&str],
    ) -> Option<ProfilerNavigationLayout> {
        let (_, right) = crate::panels::side_widths(size);
        let rx = size.x - right;
        let controls = Panels::play_control_rects(size, rx, right, panels.play_position.is_some());
        for (rect, action) in &panels.regions {
            if matches!(action, Action::PausePlay | Action::StepPlay) {
                assert!(
                    controls.iter().any(|control| control == rect),
                    "rendered play control {rect:?} missing from layout {controls:?}"
                );
            }
        }
        let next = if panels.play_position.is_some() && size.y >= 492. {
            492.
        } else {
            407.
        };
        let layout = profiler_navigation_layout(next, rx + 10., (right - 20.).max(24.), size, rows);
        let keys = navigation_keys();
        let actual: Vec<(String, f32)> = label_report(panels)
            .into_iter()
            .filter(|(text, _)| keys.contains(&text.as_str()))
            .map(|(text, baseline)| (text, baseline[1]))
            .collect();
        let expected_baselines = layout
            .as_ref()
            .map_or_else(Vec::new, |layout| layout.baselines.clone());
        assert_eq!(
            actual.len(),
            expected_keys.len(),
            "navigation labels {actual:?} vs expected {expected_keys:?}"
        );
        for expected_key in expected_keys {
            let (_, baseline) = actual
                .iter()
                .find(|(text, _)| text == expected_key)
                .unwrap_or_else(|| panic!("missing navigation key {expected_key:?} in {actual:?}"));
            let expected_y = expected_baselines[expected_keys
                .iter()
                .position(|key| key == expected_key)
                .unwrap()];
            assert!(
                (baseline - expected_y).abs() < 0.01,
                "{expected_key} baseline {baseline} != layout {expected_y}"
            );
        }
        if let Some(layout) = &layout {
            for rect in &layout.row_rects {
                for control in &controls {
                    assert!(
                        !overlaps(*rect, *control),
                        "navigation row {rect:?} overlaps play control {control:?}"
                    );
                }
            }
            if let Some(first) = layout.row_rects.first() {
                for control in &controls {
                    assert!(
                        first[1] >= control[1] + control[3],
                        "navigation starts inside play controls: {first:?} vs {control:?}"
                    );
                }
            }
        }
        layout
    }

    fn navigation_diagnostics() -> crate::play_session::PlayNavigationDiagnostics {
        crate::play_session::PlayNavigationDiagnostics {
            revision: 3,
            last_state: Some(voxy_gameplay::NavigationRefreshState::Rebuilt),
            refresh_attempts: 12,
            rejected_refreshes: 0,
            route_count: 1,
            grid_count: 1,
            has_navmesh: true,
            navmesh_is_baked: false,
            bake_metadata: None,
            preserved_routes: 1,
            frozen_routes: 0,
            recomputed_routes: 0,
            removed_routes: 0,
            unreachable_routes: 0,
            last_error: None,
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers live/explicit layout, controls non-overlap, errors, height clipping and reset"
    )]
    #[test]
    fn profiler_renders_live_navigation_diagnostics_and_errors() {
        let root = std::env::temp_dir().join(format!(
            "voxy-profiler-navigation-{}-{}",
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
        app.edit_key(KeyCode::F3).unwrap();
        let mut panels = Panels::new().unwrap();
        let size = Vec2::new(1600., 900.);
        // Selected-object controls reserve up to y=492; navigation must start below them.
        panels.play_position = Some([1., 2., 3.]);

        let snapshot = ProfilerSnapshot {
            navigation: Some(navigation_diagnostics()),
            ..Default::default()
        };
        panels.profiler = Some(snapshot);
        render_panels_at(&app, &mut panels, true, size);
        let layout = assert_navigation_layout(
            &panels,
            size,
            navigation_diagnostics().summary_rows().len(),
            &[
                "Navigation",
                "Routes",
                "Replan",
                "Refresh",
                "Graph",
                "Removed",
                "Unreach",
            ],
        )
        .expect("full-height profiler shows all navigation rows");
        assert_eq!(layout.baselines.len(), 7);
        assert!(layout.baselines[0] > 492. + PANEL_TEXT_ASCENT);
        let labels = label_texts(&panels);
        for expected in [
            "Navigation",
            "rebuilt · rev 3",
            "Routes",
            "1 · preserved 1",
            "Replan",
            "recomputed 0",
            "Refresh",
            "12 attempts · 0 rejected",
            "Graph",
            "1 grid + navmesh",
            "Removed",
            "Unreach",
        ] {
            assert!(
                labels.iter().any(|label| label == expected),
                "missing {expected:?} in {labels:?}"
            );
        }
        assert!(
            labels.iter().any(|label| label == "Playing   Tick 0"),
            "{labels:?}"
        );

        let mut rejected = navigation_diagnostics();
        rejected.last_state = Some(voxy_gameplay::NavigationRefreshState::Unchanged);
        rejected.rejected_refreshes = 1;
        rejected.last_error = Some("goal outside region".into());
        let rejected_rows = rejected.summary_rows().len();
        let snapshot = ProfilerSnapshot {
            navigation: Some(rejected),
            ..Default::default()
        };
        panels.profiler = Some(snapshot);
        render_panels_at(&app, &mut panels, true, size);
        let rejected_layout = assert_navigation_layout(
            &panels,
            size,
            rejected_rows,
            &[
                "Navigation",
                "Routes",
                "Replan",
                "Refresh",
                "Graph",
                "Removed",
                "Unreach",
                "Error",
            ],
        )
        .expect("rejected refresh keeps all rows including Error");
        assert_eq!(rejected_layout.baselines.len(), rejected_rows);
        let labels = label_texts(&panels);
        assert!(labels.iter().any(|label| label == "Error"), "{labels:?}");
        assert!(
            labels.iter().any(|label| label == "goal outside region"),
            "{labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|label| label == "12 attempts · 1 rejected")
        );

        // Without selected-object controls the reserved region ends after the
        // Playing/Paused tick line (y=407), still clear of buttons and status.
        panels.play_position = None;
        panels.profiler = Some(ProfilerSnapshot {
            navigation: Some(navigation_diagnostics()),
            ..Default::default()
        });
        render_panels_at(&app, &mut panels, true, size);
        let compact_layout = assert_navigation_layout(
            &panels,
            size,
            navigation_diagnostics().summary_rows().len(),
            &[
                "Navigation",
                "Routes",
                "Replan",
                "Refresh",
                "Graph",
                "Removed",
                "Unreach",
            ],
        )
        .expect("unselected Play still renders all navigation rows");
        assert_eq!(
            compact_layout.baselines[0],
            407. + PROFILER_NAVIGATION_BASELINE_GAP
        );

        // Height-aware clipping: at 560 the three rows above the graph fit and
        // all remaining rows are omitted; at 420 the section is skipped.
        panels.play_position = Some([1., 2., 3.]);
        panels.profiler = Some(ProfilerSnapshot {
            navigation: Some(navigation_diagnostics()),
            ..Default::default()
        });
        let clipped_size = Vec2::new(1600., 560.);
        render_panels_at(&app, &mut panels, true, clipped_size);
        let clipped = assert_navigation_layout(
            &panels,
            clipped_size,
            navigation_diagnostics().summary_rows().len(),
            &["Navigation", "Routes", "Replan"],
        )
        .expect("560px height clips to three navigation rows");
        assert_eq!(clipped.baselines.len(), 3);
        let clipped_labels = label_texts(&panels);
        for omitted in ["Refresh", "Graph", "Removed", "Unreach"] {
            assert!(
                !clipped_labels.iter().any(|label| label == omitted),
                "clipped row {omitted:?} still rendered: {clipped_labels:?}"
            );
        }

        let tiny_size = Vec2::new(1600., 420.);
        render_panels_at(&app, &mut panels, true, tiny_size);
        assert!(
            assert_navigation_layout(
                &panels,
                tiny_size,
                navigation_diagnostics().summary_rows().len(),
                &[],
            )
            .is_none(),
            "42px controls leave no room for navigation rows"
        );
        let tiny_labels = label_texts(&panels);
        assert!(
            !tiny_labels.iter().any(|label| label == "Navigation"),
            "{tiny_labels:?}"
        );

        panels.profiler = Some(ProfilerSnapshot::default());
        render_panels_at(&app, &mut panels, true, size);
        let labels = label_texts(&panels);
        assert!(
            !labels.iter().any(|label| label == "Navigation"),
            "{labels:?}"
        );
        assert_navigation_layout(&panels, size, 0, &[]);

        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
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
