//! CLI options and help text for the hair gallery.
//!
//! Split from `hair_gallery.rs` to keep the driver within the 1500-line Rust
//! source budget; option fields are `pub(super)` so the driver and submodules
//! can read them, while parsing/validation stays in one auditable table.

use super::dynamics;
use super::framing;
use super::{DEFAULT_HEIGHT, DEFAULT_WIDTH, VIEW_NAMES};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    Split,
    Sheet,
}

impl Layout {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Sheet => "sheet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Rest,
    Both,
}

impl Mode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Both => "both",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DynamicsMode {
    Settle,
    Motion,
    Both,
}

impl DynamicsMode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Settle => "settle",
            Self::Motion => "motion",
            Self::Both => "both",
        }
    }

    pub(super) fn includes_settle(self) -> bool {
        matches!(self, Self::Settle | Self::Both)
    }

    pub(super) fn includes_motion(self) -> bool {
        matches!(self, Self::Motion | Self::Both)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    Front,
    Side,
    Back,
    CloseUp,
}

impl View {
    pub(super) fn parse(name: &str) -> Option<Self> {
        match name {
            "front" => Some(Self::Front),
            "side" => Some(Self::Side),
            "back" => Some(Self::Back),
            "close-up" | "closeup" => Some(Self::CloseUp),
            _ => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Side => "side",
            Self::Back => "back",
            Self::CloseUp => "close-up",
        }
    }
}

#[derive(Debug)]
pub(super) struct Options {
    pub(super) presets_dir: PathBuf,
    pub(super) labels: Option<PathBuf>,
    pub(super) out_dir: PathBuf,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) samples: u32,
    pub(super) views: Vec<View>,
    pub(super) only: Option<Vec<String>>,
    pub(super) contact_sheet: PathBuf,
    pub(super) metrics: PathBuf,
    pub(super) thumbnails: PathBuf,
    pub(super) save_views: bool,
    pub(super) layout: Layout,
    pub(super) rest_sheet_width: u32,
    pub(super) mode: Mode,
    pub(super) framing: framing::FramingMode,
    pub(super) dynamics_ticks: usize,
    pub(super) dynamics_dt: f64,
    pub(super) dynamics_contact_sheet: PathBuf,
    pub(super) dynamics_mode: DynamicsMode,
    pub(super) motion_start: f64,
    pub(super) motion_duration: f64,
    pub(super) motion_phases: Vec<f64>,
    pub(super) motion_profiles: Vec<dynamics::MotionProfile>,
    pub(super) motion_image_profiles: Vec<dynamics::MotionProfile>,
    pub(super) motion_strips: bool,
    pub(super) motion_frames: bool,
}

impl Options {
    #[expect(
        clippy::too_many_lines,
        reason = "flat CLI parser keeps every flag and validation in one auditable table"
    )]
    pub(super) fn parse() -> Result<Self, String> {
        let mut options = Self {
            presets_dir: PathBuf::from("assets/characters/hair-presets"),
            labels: Some(PathBuf::from("tools/hair-constructor/preset-labels.json")),
            out_dir: PathBuf::from("/tmp/voxy-hair-gallery"),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            samples: 4,
            views: vec![View::Front, View::Side, View::Back, View::CloseUp],
            only: None,
            contact_sheet: PathBuf::new(),
            metrics: PathBuf::new(),
            thumbnails: PathBuf::new(),
            save_views: true,
            layout: Layout::Split,
            rest_sheet_width: 1280,
            mode: Mode::Both,
            framing: framing::FramingMode::Auto,
            dynamics_ticks: dynamics::DEFAULT_TICKS,
            dynamics_dt: dynamics::DEFAULT_DT,
            dynamics_contact_sheet: PathBuf::new(),
            dynamics_mode: DynamicsMode::Motion,
            motion_start: dynamics::DEFAULT_MOTION_START_SECONDS,
            motion_duration: dynamics::DEFAULT_MOTION_DURATION_SECONDS,
            motion_phases: dynamics::DEFAULT_MOTION_PHASES.to_vec(),
            motion_profiles: vec![dynamics::MotionProfile::Relaxed],
            motion_image_profiles: vec![dynamics::MotionProfile::Relaxed],
            motion_strips: true,
            motion_frames: false,
        };
        let mut requested_image_profiles: Option<Vec<dynamics::MotionProfile>> = None;
        let mut arguments = std::env::args().skip(1);
        while let Some(argument) = arguments.next() {
            let mut value = || {
                arguments
                    .next()
                    .ok_or_else(|| format!("{argument} requires a value"))
            };
            match argument.as_str() {
                "--presets-dir" => options.presets_dir = PathBuf::from(value()?),
                "--labels" => {
                    let path = value()?;
                    options.labels = (path != "none").then(|| PathBuf::from(path));
                }
                "--out-dir" => options.out_dir = PathBuf::from(value()?),
                "--width" => options.width = parse_dimension(&value()?, "--width")?,
                "--height" => options.height = parse_dimension(&value()?, "--height")?,
                "--samples" => {
                    let samples = parse_dimension(&value()?, "--samples")?;
                    if samples != 1 && samples != 4 {
                        return Err("--samples must be 1 or 4".to_owned());
                    }
                    options.samples = samples;
                }
                "--views" => options.views = parse_views(&value()?)?,
                "--only" => {
                    options.only = Some(
                        value()?
                            .split(',')
                            .filter(|item| !item.trim().is_empty())
                            .map(|item| item.trim().to_owned())
                            .collect(),
                    );
                }
                "--contact-sheet" => options.contact_sheet = PathBuf::from(value()?),
                "--metrics" => options.metrics = PathBuf::from(value()?),
                "--thumbnails" => options.thumbnails = PathBuf::from(value()?),
                "--layout" => {
                    options.layout = match value()?.as_str() {
                        "split" => Layout::Split,
                        "sheet" => Layout::Sheet,
                        other => {
                            return Err(format!("--layout expects split|sheet, got {other:?}"));
                        }
                    };
                }
                "--rest-sheet-width" => {
                    let width = parse_dimension(&value()?, "--rest-sheet-width")?;
                    if width % 2 != 0 || !(640..=4096).contains(&width) {
                        return Err("--rest-sheet-width must be even and in 640..=4096".to_owned());
                    }
                    options.rest_sheet_width = width;
                }
                "--mode" => {
                    options.mode = match value()?.as_str() {
                        "rest" => Mode::Rest,
                        "both" => Mode::Both,
                        other => return Err(format!("--mode expects rest|both, got {other:?}")),
                    };
                }
                "--framing" => {
                    options.framing = match value()?.as_str() {
                        "auto" => framing::FramingMode::Auto,
                        "fixed" => framing::FramingMode::Fixed,
                        other => {
                            return Err(format!("--framing expects auto|fixed, got {other:?}"));
                        }
                    };
                }
                "--dynamics-mode" => {
                    options.dynamics_mode = match value()?.as_str() {
                        "settle" => DynamicsMode::Settle,
                        "motion" => DynamicsMode::Motion,
                        "both" => DynamicsMode::Both,
                        other => {
                            return Err(format!(
                                "--dynamics-mode expects settle|motion|both, got {other:?}"
                            ));
                        }
                    };
                }
                "--motion-start" => {
                    let start = value()?
                        .parse::<f64>()
                        .map_err(|_| "--motion-start expects seconds".to_owned())?;
                    if !start.is_finite() || !(0.0..=6.0).contains(&start) {
                        return Err("--motion-start must be in 0..=6 seconds".to_owned());
                    }
                    options.motion_start = start;
                }
                "--motion-duration" => {
                    let duration = value()?
                        .parse::<f64>()
                        .map_err(|_| "--motion-duration expects seconds".to_owned())?;
                    if !duration.is_finite() || !(0.2..=3.0).contains(&duration) {
                        return Err("--motion-duration must be in 0.2..=3.0 seconds".to_owned());
                    }
                    options.motion_duration = duration;
                }
                "--motion-phases" => {
                    let phases = value()?
                        .split(',')
                        .filter(|item| !item.trim().is_empty())
                        .map(|item| {
                            item.trim().parse::<f64>().map_err(|_| {
                                "--motion-phases expects comma-separated seconds".to_owned()
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    options.motion_phases = phases;
                }
                "--motion-profile" | "--motion-profiles" => {
                    options.motion_profiles = parse_motion_profiles(&value()?)?;
                }
                "--motion-image-profiles" => {
                    requested_image_profiles = Some(parse_motion_profiles(&value()?)?);
                }
                "--no-motion-strips" => options.motion_strips = false,
                "--motion-frames" => options.motion_frames = true,
                "--dynamics-ticks" => {
                    let ticks = value()?
                        .parse::<usize>()
                        .map_err(|_| "--dynamics-ticks expects a positive integer".to_owned())?;
                    if !(1..=600).contains(&ticks) {
                        return Err("--dynamics-ticks must be in 1..=600".to_owned());
                    }
                    options.dynamics_ticks = ticks;
                }
                "--dynamics-dt" => {
                    let dt = value()?
                        .parse::<f64>()
                        .map_err(|_| "--dynamics-dt expects seconds".to_owned())?;
                    if !dt.is_finite() || !(1.0 / 1000.0..=1.0 / 30.0).contains(&dt) {
                        return Err("--dynamics-dt must be in 0.001..=0.0333 seconds".to_owned());
                    }
                    options.dynamics_dt = dt;
                }
                "--dynamics-contact-sheet" => {
                    options.dynamics_contact_sheet = PathBuf::from(value()?);
                }
                "--no-views" => options.save_views = false,
                "--help" | "-h" => return Err(help_text().to_owned()),
                other => return Err(format!("unknown argument: {other}\n\n{}", help_text())),
            }
        }
        if !(64..=4096).contains(&options.width) || !(64..=4096).contains(&options.height) {
            return Err("--width and --height must be in 64..=4096".to_owned());
        }
        options.rest_sheet_width = options.rest_sheet_width.min(options.width);
        if !options.rest_sheet_width.is_multiple_of(2) {
            options.rest_sheet_width -= 1;
        }
        if options.width.saturating_mul(options.height) > 8_294_400 {
            return Err("render target must not exceed 4096x2025 pixels".to_owned());
        }
        if options.contact_sheet.as_os_str().is_empty() {
            options.contact_sheet = options.out_dir.join("contact-sheet.png");
        }
        if options.metrics.as_os_str().is_empty() {
            options.metrics = options.out_dir.join("metrics.json");
        }
        if options.thumbnails.as_os_str().is_empty() {
            options.thumbnails = options.out_dir.join("thumbnails.json");
        }
        if options.dynamics_contact_sheet.as_os_str().is_empty() {
            options.dynamics_contact_sheet = options.out_dir.join("dynamics/contact-sheet.png");
        }
        options.motion_image_profiles =
            requested_image_profiles.unwrap_or_else(|| options.motion_profiles.clone());
        let mut seen_profiles = Vec::new();
        for profile in &options.motion_profiles {
            if seen_profiles.contains(profile) {
                return Err(format!("duplicate motion profile {:?}", profile.name()));
            }
            seen_profiles.push(*profile);
        }
        let mut seen_images = Vec::new();
        for profile in &options.motion_image_profiles {
            if seen_images.contains(profile) {
                return Err(format!(
                    "duplicate motion image profile {:?}",
                    profile.name()
                ));
            }
            if !options.motion_profiles.contains(profile) {
                return Err(format!(
                    "motion image profile {:?} is not enabled by --motion-profile",
                    profile.name()
                ));
            }
            seen_images.push(*profile);
        }
        if options.mode == Mode::Both && options.dynamics_mode.includes_motion() {
            for profile in &options.motion_profiles {
                let start = if *profile == dynamics::MotionProfile::Relaxed {
                    options.motion_start
                } else {
                    profile.start_time_seconds()
                };
                dynamics::MotionSpec::new(
                    *profile,
                    start,
                    options.motion_duration,
                    options.dynamics_dt,
                    &options.motion_phases,
                )?;
            }
        }
        Ok(options)
    }
}

fn parse_motion_profiles(text: &str) -> Result<Vec<dynamics::MotionProfile>, String> {
    let mut profiles = Vec::new();
    for name in text.split(',') {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let profile = dynamics::MotionProfile::parse(name).ok_or_else(|| {
            format!("unknown motion profile {name:?}; expected relaxed, walk or jog")
        })?;
        profiles.push(profile);
    }
    if profiles.is_empty() {
        return Err("motion profile list must not be empty".to_owned());
    }
    Ok(profiles)
}

fn help_text() -> &'static str {
    "hair_gallery [--presets-dir DIR] [--labels FILE|none] [--out-dir DIR] \
     [--width N] [--height N] [--samples 1|4] [--views front,side,back,close-up] \
     [--only a,b] [--layout split|sheet] [--rest-sheet-width N] [--mode rest|both] [--framing auto|fixed] \
     [--dynamics-mode settle|motion|both] [--dynamics-ticks N] [--dynamics-dt SECONDS] \
     [--motion-profile relaxed,walk,jog] [--motion-image-profiles relaxed,walk] \
     [--motion-start SECONDS] [--motion-duration SECONDS] [--motion-phases 0.2,0.5,0.8,1.0] \
     [--dynamics-contact-sheet FILE] [--no-motion-strips] [--motion-frames] [--contact-sheet FILE] \
     [--metrics FILE] [--thumbnails FILE] [--no-views]"
}

fn parse_dimension(text: &str, name: &str) -> Result<u32, String> {
    text.parse::<u32>()
        .map_err(|_| format!("{name} expects a positive integer, got {text:?}"))
}

fn parse_views(text: &str) -> Result<Vec<View>, String> {
    let mut views = Vec::new();
    for name in text.split(',') {
        let view = View::parse(name.trim()).ok_or_else(|| {
            format!(
                "unknown view {name:?}; expected one of {}",
                VIEW_NAMES.join(", ")
            )
        })?;
        if !views.contains(&view) {
            views.push(view);
        }
    }
    if views.is_empty() {
        return Err("--views must name at least one view".to_owned());
    }
    Ok(views)
}
