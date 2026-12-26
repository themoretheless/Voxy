//! Visible project commands. A compact scene or Play keeps the legacy geometry.
use super::{Action, Panels, chrome, icons, side_widths};
use glam::Vec2;
use voxy_render::SpriteBatch;

type Draw = Result<(), Box<dyn std::error::Error>>;
type Color = [f32; 4];
const BAR: Color = [0.016, 0.021, 0.030, 1.];
const BUTTON: Color = [0.041, 0.054, 0.073, 1.];
const TEXT: Color = [0.86, 0.91, 0.99, 1.];
const WARM: Color = [1., 0.63, 0.22, 1.];
const OFF: Color = [0.22, 0.26, 0.31, 1.];
pub(super) const TREE_ORIGIN: f32 = 96.;
pub(super) const TREE_ROW: f32 = 28.;

pub(crate) fn project_header_height(size: Vec2) -> f32 {
    if side_widths(size).0 >= 192. && size.y >= 580. {
        52.
    } else {
        0.
    }
}

impl Panels {
    fn scene_header(&mut self, batch: &mut SpriteBatch, size: Vec2, count: usize) -> Draw {
        let (left, right) = side_widths(size);
        let end = size.x - right;
        let height = project_header_height(size);
        Self::solid(batch, [0., 0., end, height - 1.], size, BAR)?;
        Self::solid(batch, [0., height - 1., end, 1.], size, chrome::OUTLINE)?;
        Self::solid(batch, [left - 1., 0., 1., height], size, chrome::OUTLINE)?;
        self.label(
            batch,
            icons::SCENE,
            Vec2::new(14., 31.),
            18.,
            size,
            chrome::MINT,
        )?;
        self.label(batch, "Scene", Vec2::new(40., 31.), 68., size, TEXT)?;
        let rect = [94., 10., 48., 32.];
        Self::tile(
            batch,
            rect,
            size,
            if self.designing_ui {
                chrome::MINT
            } else {
                BUTTON
            },
        )?;
        self.centered(
            batch,
            Vec2::new(118., 26.),
            size,
            "UI",
            if self.designing_ui { chrome::INK } else { TEXT },
        )?;
        // While designing, both the Scene label and the UI toggle return to
        // the scene. Keep a single keyboard and accessibility target.
        let target = if self.designing_ui {
            [8., 10., 134., 32.]
        } else {
            rect
        };
        self.regions
            .push((target, Action::GameUi(crate::ui_design::Command::Toggle)));
        let count = count.to_string();
        let width = self.measure(&count).ceil() + 18.;
        if left - width - 12. < rect[0] + rect[2] + 6. {
            return Ok(());
        }
        Self::tile(batch, [left - width - 12., 14., width, 24.], size, BUTTON)?;
        self.centered(
            batch,
            Vec2::new(left - width * 0.5 - 12., 26.),
            size,
            &count,
            chrome::MUTED,
        )?;

        Ok(())
    }

    pub(super) fn project_commands(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        count: usize,
    ) -> Draw {
        let (left, right) = side_widths(size);
        let end = size.x - right;
        self.scene_header(batch, size, count)?;
        let play_x = ((left + end) * 0.5).round() - 58.;
        let save_label = if self.import_settings {
            "Save cfg"
        } else {
            "Save  F5"
        };
        let build_ready = self.build_label == Some("Build saved game");
        let build_label = if build_ready {
            "Build saved game"
        } else {
            "Building…"
        };
        let run = self.package_run_label;
        let run_label = if run.is_some_and(|s| s != "Run built game") {
            "Running"
        } else {
            "Run"
        };
        let items = [
            (
                left + 14.,
                108.,
                icons::SAVE,
                save_label,
                Action::Save,
                true,
            ),
            (play_x, 116., icons::PLAY, "Play   F6", Action::Play, true),
            (
                end - 288.,
                172.,
                icons::CUBE,
                build_label,
                Action::BuildGame,
                build_ready,
            ),
            (
                end - 108.,
                94.,
                icons::LAUNCH,
                run_label,
                Action::RunBuiltGame,
                run == Some("Run built game"),
            ),
        ];
        for (x, width, icon, label, action, enabled) in items {
            let rect = [x, 9., width, 34.];
            let (fill, ink) = match action {
                Action::Play => (chrome::MINT, chrome::INK),
                Action::RunBuiltGame if enabled => (chrome::SELECTED, chrome::MINT),
                _ if enabled => (BUTTON, TEXT),
                _ => (chrome::HEADER, OFF),
            };
            Self::tile(batch, rect, size, fill)?;
            let text_width = self.measure(label);
            let start = x + ((width - text_width - 24.) * 0.5).floor().max(6.);
            self.label(batch, icon, Vec2::new(start, 31.), 17., size, ink)?;
            self.label(
                batch,
                label,
                Vec2::new(start + 24., 31.),
                x + width - start - 28.,
                size,
                ink,
            )?;
            if enabled {
                self.regions.push((rect, action));
            }
        }
        let (label, color) = if self.tools.saved {
            ("Saved", chrome::MUTED)
        } else {
            ("Unsaved", WARM)
        };
        let x = left + 136.;
        if self.tools.saved {
            self.label(batch, icons::CHECK, Vec2::new(x, 31.), 18., size, color)?;
        } else {
            Self::tile(batch, [x + 4., 22., 8., 8.], size, color)?;
        }
        self.label(
            batch,
            label,
            Vec2::new(x + 22., 31.),
            play_x - x - 26.,
            size,
            color,
        )?;
        Ok(())
    }

    pub(super) fn project_search(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        width: f32,
        title: &str,
    ) -> Draw {
        let picking = self.follow_pick.is_some();
        let focused = self.hierarchy_search.is_some();
        let rect = [9., 60., width - 18., 30.];
        Self::tile(
            batch,
            rect,
            size,
            if focused {
                chrome::MINT
            } else {
                chrome::OUTLINE
            },
        )?;
        Self::tile(batch, [10., 61., width - 20., 28.], size, chrome::FIELD)?;
        let text_x = if picking { 16. } else { 39. };
        if !picking {
            self.label(
                batch,
                icons::SEARCH,
                Vec2::new(16., 80.),
                18.,
                size,
                chrome::MUTED,
            )?;
            self.regions.push((rect, Action::SearchHierarchy));
        }
        self.label(
            batch,
            title,
            Vec2::new(text_x, 80.),
            width - text_x - 14.,
            size,
            if focused || picking {
                TEXT
            } else {
                chrome::MUTED
            },
        )
    }

    pub(super) fn inspector_header(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        profiler: bool,
        playing: bool,
    ) -> Draw {
        let end = size.x;
        let width = side_widths(size).1;
        let x = end - width;
        self.label(
            batch,
            icons::SLIDERS,
            Vec2::new(x + 12., 23.),
            18.,
            size,
            chrome::MINT,
        )?;
        let (title, switch) = if playing {
            ("Profiler", "Hide   F3")
        } else if profiler {
            ("Profiler", "Inspector  F3")
        } else {
            ("Inspector", "Profiler  F3")
        };
        let badge_width = self.measure(switch).ceil() + 18.;
        let start = end - 8. - badge_width;
        self.label(
            batch,
            title,
            Vec2::new(x + 38., 23.),
            start - x - 42.,
            size,
            TEXT,
        )?;
        Self::tile(batch, [start, 5., badge_width, 25.], size, BUTTON)?;
        self.label(
            batch,
            switch,
            Vec2::new(start + 9., 23.),
            badge_width - 14.,
            size,
            chrome::MUTED,
        )?;
        self.regions
            .push(([x + 4., 4., width - 8., 29.], Action::Profiler));
        Ok(())
    }

    pub(super) fn transform_line(
        &self,
        batch: &mut SpriteBatch,
        size: Vec2,
        rect: [f32; 4],
        index: usize,
        value: &str,
    ) -> Draw {
        let [x, y, w, _] = rect;
        let axis = index % 3;
        let color = [chrome::RED, chrome::MINT, chrome::BLUE][axis];
        if axis == 0 {
            let group = ["Position", "Rotation", "Scale"][index / 3];
            self.label(
                batch,
                group,
                Vec2::new(x + 8., y + 18.),
                72.,
                size,
                chrome::MUTED,
            )?;
        }
        self.label(
            batch,
            ["X", "Y", "Z"][axis],
            Vec2::new(x + 92., y + 18.),
            20.,
            size,
            color,
        )?;
        let start = x + 116.;
        let width = w - 128.;
        let left = start + (width - self.measure(value)).max(0.).round();
        self.label(
            batch,
            value,
            Vec2::new(left, y + 18.),
            x + w - left - 10.,
            size,
            TEXT,
        )
    }
}
