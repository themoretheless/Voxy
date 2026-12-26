//! F3 keeps CPU work, frame submission and confirmed display time separate.
use super::{Action, Panels, chrome};
use crate::{PresentationSnapshot, ProfilerSnapshot};
use glam::Vec2;
use voxy_render::SpriteBatch;

type Draw = Result<(), Box<dyn std::error::Error>>;
type Color = [f32; 4];
const WARN: Color = [1., 0.59, 0.20, 1.];
const HOT: Color = [1., 0.35, 0.31, 1.];
const LABEL: Color = [0.75, 0.82, 0.9, 1.];

fn budget(us: u64) -> Color {
    match us {
        0 => chrome::MUTED,
        1..=8330 => chrome::MINT,
        8331..=16667 => WARN,
        _ => HOT,
    }
}

fn fps(rate: Option<u32>) -> String {
    rate.map_or_else(|| "—".into(), |t| format!("{:.1}", f64::from(t) / 10.))
}

fn p99(time: Option<u64>) -> String {
    time.map_or_else(|| "—".into(), |t| format!("{:.3} ms", t as f64 / 1000.))
}

fn ms(time: Option<u64>) -> String {
    time.map_or_else(|| "—".into(), |t| format!("{:.2} ms", t as f64 / 1000.))
}

struct Table<'a> {
    panels: &'a Panels,
    batch: &'a mut SpriteBatch,
    size: Vec2,
    x: f32,
    width: f32,
}

impl Table<'_> {
    fn row(&mut self, y: f32, key: &str, value: &str, ink: Color) -> Draw {
        let width = self.panels.measure(value).ceil().min(self.width * 0.65);
        self.panels.label(
            self.batch,
            key,
            Vec2::new(self.x, y),
            self.width - width - 5.,
            self.size,
            chrome::MUTED,
        )?;
        self.panels.label(
            self.batch,
            value,
            Vec2::new(self.x + self.width - width, y),
            width + 1.,
            self.size,
            ink,
        )
    }

    fn rule(&mut self, y: f32) -> Draw {
        Panels::solid(
            self.batch,
            [self.x, y, self.width, 1.],
            self.size,
            chrome::OUTLINE,
        )
    }

    fn rates(&mut self, clock: &PresentationSnapshot) -> Draw {
        let display = if clock.display_clock {
            fps(clock.display_fps_x10)
        } else {
            "N/A".into()
        };
        self.row(
            56.,
            "Display FPS",
            &display,
            if clock.display_fps_x10.is_some() {
                chrome::MINT
            } else {
                chrome::MUTED
            },
        )?;
        self.row(78., "Sent FPS", &fps(clock.submitted_fps_x10), LABEL)?;
        self.rule(89.)?;
        if clock.display_clock {
            let lost = clock.skipped + clock.missing + clock.invalid;
            if lost > 0 {
                self.row(109., "Display gaps", &lost.to_string(), HOT)?;
            } else {
                self.row(
                    109.,
                    "Display p99",
                    &p99(clock.display_p99_us),
                    budget(clock.display_p99_us.unwrap_or(0)),
                )?;
            }
        } else {
            self.row(
                109.,
                "Sent p99",
                &p99(clock.submission_p99_us),
                budget(clock.submission_p99_us.unwrap_or(0)),
            )?;
        }
        Ok(())
    }

    fn cpu(&mut self, snap: &ProfilerSnapshot) -> Draw {
        self.row(131., "CPU mean", &ms(Some(snap.mean.total_cpu_us)), LABEL)?;
        self.row(
            153.,
            "CPU p99",
            &p99(Some(snap.p99_total_us)),
            budget(snap.p99_total_us),
        )?;
        self.rule(163.)?;
        let domains = [
            ("Physics", snap.mean.physics_motion_us),
            ("Animation", snap.mean.animation_us),
            ("Triggers", snap.mean.triggers_behaviors_us),
            ("Audio", snap.mean.audio_us),
            ("Extraction", snap.mean.scene_extraction_us),
            ("UI", snap.mean.ui_layout_us),
            ("Submit", snap.mean.render_submit_us),
            ("Acquire", snap.mean.surface_acquire_us),
            ("Asset I/O", snap.mean.asset_io_poll_us),
        ];
        for (index, (domain, time)) in domains.into_iter().enumerate() {
            let y = 182. + index as f32 * 19.;
            if self.width >= 204. {
                let bar = self.width - 170.;
                let fraction = (time as f32 / snap.mean.total_cpu_us.max(1) as f32).min(1.);
                Panels::solid(
                    self.batch,
                    [self.x + 84., y - 7., bar, 4.],
                    self.size,
                    chrome::OUTLINE,
                )?;
                if fraction > 0. {
                    Panels::solid(
                        self.batch,
                        [self.x + 84., y - 7., (bar * fraction).max(1.), 4.],
                        self.size,
                        chrome::MINT,
                    )?;
                }
            }
            self.row(y, domain, &ms(Some(time)), LABEL)?;
        }
        self.rule(344.)
    }

    fn graph(&mut self, y: f32, snap: &PresentationSnapshot) -> Draw {
        let count = snap.submission_intervals_us.len();
        self.rule(y)?;
        self.row(
            y + 21.,
            "Sent p99",
            &p99(snap.submission_p99_us),
            budget(snap.submission_p99_us.unwrap_or(0)),
        )?;
        let bottom = y + 96.;
        Panels::solid(
            self.batch,
            [self.x, y + 30., self.width, 66.],
            self.size,
            chrome::FIELD,
        )?;
        let step = self.width / count.max(1) as f32;
        for (i, &us) in snap.submission_intervals_us.iter().enumerate() {
            let height = (us as f32 * 0.002).clamp(1., 66.);
            let start = (i as f32 * step).round();
            let width = (((i + 1) as f32 * step).round() - start - 1.).max(1.);
            Panels::solid(
                self.batch,
                [self.x + start, bottom - height, width, height],
                self.size,
                budget(us),
            )?;
        }
        Panels::solid(
            self.batch,
            [self.x, bottom - 17., self.width, 1.],
            self.size,
            LABEL,
        )?;
        self.row(bottom + 19., "Target", "8.330 ms", LABEL)?;
        self.row(bottom + 41., "Intervals", &count.to_string(), LABEL)
    }

    fn memory(&mut self, y: f32, snap: &ProfilerSnapshot) -> Draw {
        self.rule(y)?;
        let mib = |bytes: u64| bytes as f64 / 1_048_576.;
        for (index, (name, used, limit)) in [
            (
                "Mesh",
                snap.gpu_geometry_live_bytes,
                snap.gpu_geometry_budget_bytes,
            ),
            (
                "Texture",
                snap.gpu_image_live_bytes,
                snap.gpu_image_budget_bytes,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let value = format!("{:.1} / {:.0} MiB", mib(used), mib(limit));
            self.row(
                y + 22. + 22. * index as f32,
                name,
                &value,
                if limit > 0 && used > limit {
                    HOT
                } else {
                    LABEL
                },
            )?;
        }
        self.row(
            y + 66.,
            "Models",
            &snap.gpu_resident_models.to_string(),
            LABEL,
        )
    }
}

impl Panels {
    pub(super) fn build_profiler_page(
        &self,
        batch: &mut SpriteBatch,
        snap: &ProfilerSnapshot,
        rx: f32,
        right: f32,
        size: Vec2,
        playing: bool,
    ) -> Draw {
        let mut table = Table {
            panels: self,
            batch,
            size,
            x: rx + 10.,
            width: (right - 20.).max(24.),
        };
        table.rates(&snap.presentation)?;
        table.cpu(snap)?;
        let mut next = if !playing {
            354.
        } else if self.play_position.is_some() && size.y >= 492. {
            492.
        } else {
            407.
        };
        if playing && let Some(navigation) = &snap.navigation {
            let rows = navigation.summary_rows();
            if let Some(layout) = crate::profiler_panel::profiler_navigation_layout(
                next,
                table.x,
                table.width,
                size,
                rows.len(),
            ) {
                let state_ink =
                    if navigation.last_error.is_some() || navigation.rejected_refreshes > 0 {
                        WARN
                    } else {
                        match navigation.last_state {
                            Some(voxy_gameplay::NavigationRefreshState::Rebuilt) => chrome::MINT,
                            Some(voxy_gameplay::NavigationRefreshState::Unchanged) => LABEL,
                            None => chrome::MUTED,
                        }
                    };
                for ((key, value), baseline) in rows.iter().zip(&layout.baselines) {
                    let ink = match *key {
                        "Navigation" => state_ink,
                        "Refresh" if navigation.rejected_refreshes > 0 => WARN,
                        "Error" => HOT,
                        "Removed" | "Unreach"
                            if navigation.removed_routes > 0
                                || navigation.unreachable_routes > 0 =>
                        {
                            WARN
                        }
                        _ => LABEL,
                    };
                    table.row(*baseline, key, value, ink)?;
                }
                table.rule(layout.rule_y)?;
                next = layout.next_y;
            }
        }
        if size.y >= next + 220. {
            table.graph(next, &snap.presentation)?;
            next += 148.;
        }
        if size.y >= next + 76. {
            table.memory(next, snap)?;
        }
        if size.y >= next + 122. {
            table.row(
                next + 88.,
                "Retries",
                &snap.presentation.surface_retries.to_string(),
                LABEL,
            )?;
            if snap.presentation.display_clock {
                let gaps = &snap.presentation;
                table.row(
                    next + 110.,
                    "Skipped",
                    &gaps.skipped.to_string(),
                    if gaps.skipped == 0 { LABEL } else { HOT },
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn stop_controls(&mut self, batch: &mut SpriteBatch, size: Vec2, left: f32) -> Draw {
        let width = left - 20.;
        let y = size.y - 150.;
        if y >= 40. {
            Self::solid(batch, [10., y, width, 1.], size, chrome::OUTLINE)?;
            let command = if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            };
            for (line, text) in [
                "Play session".to_string(),
                format!("{command}+P   Pause / resume"),
                format!("{command}+.    Step"),
                "F3   Hide profiler".to_string(),
            ]
            .iter()
            .enumerate()
            {
                self.label(
                    batch,
                    text,
                    Vec2::new(11., y + 22. + line as f32 * 24.),
                    width,
                    size,
                    if line == 0 {
                        chrome::MINT
                    } else {
                        chrome::MUTED
                    },
                )?;
            }
        }
        if size.y >= 84. && width >= 64. {
            let rect = [8., size.y - 44., left - 16., 34.];
            Self::tile(batch, rect, size, [0.19, 0.04, 0.039, 1.])?;
            self.centered(
                batch,
                Vec2::new(left * 0.5, rect[1] + 17.),
                size,
                "Stop  F6",
                [1., 0.76, 0.69, 1.],
            )?;
            self.regions.push((rect, Action::Play));
        }
        Ok(())
    }
}
