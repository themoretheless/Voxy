//! Hair gallery dynamics: settle configuration and stability metrics.
//!
//! Dynamics mode advances the real `FemaleDemo` (hair + skin solvers) on a frozen
//! groom for a fixed number of deterministic ticks. `FemaleDemo::advance` applies
//! gravity (`-9.81 m/s²`) and the built-in small sinusoidal air drag; the relaxed
//! rig clip adds gentle idle motion including `±0.05 rad` head yaw (period 6 s).
//! Everything here is deterministic; wall-clock timings are reported separately
//! on stdout and never stored in the deterministic metrics payload.

use super::framing::CameraInfo;
use super::metrics::ViewMetrics;
use glam::Vec3;
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Instant;
use voxy_demos::female_demo::FemaleDemo;
use voxy_demos::hair_parameters::{HairParameters, HairSurfaceMaterial};
use voxy_demos::humanoid_locomotion::LocomotionClip;
use voxy_render::{FiberSurfaceFrame, SceneMesh};

pub(super) const DEFAULT_TICKS: usize = 24;
pub(super) const DEFAULT_DT: f64 = 1.0 / 120.0;
/// Multi-phase motion starts near the relaxed clip's maximum head yaw and arm
/// raise so the 1 s sequence shows a real head turn plus shoulder/arm gesture.
pub(super) const DEFAULT_MOTION_START_SECONDS: f64 = 1.8;
pub(super) const DEFAULT_MOTION_DURATION_SECONDS: f64 = 1.0;
pub(super) const DEFAULT_MOTION_PHASES: [f64; 4] = [0.2, 0.5, 0.8, 1.0];
/// Relaxed-clip time at which the settle starts. `head` yaw is
/// `0.05 * sin(2*pi*t/6)`; at t = 1.25 s it is ~+0.048 rad (~2.8 deg), so the
/// short settle includes a clearly visible head turn relative to the rest groom
/// while the hair also settles under gravity and the built-in air drag.
pub(super) const START_TIME_SECONDS: f64 = 1.25;
pub(super) const HEAD_CENTER: [f32; 3] = [0.0, 0.72, 0.04];

// Stability heuristic bounds. These are conservative "no explosion / no obvious
// body penetration" checks around the solver's own contact admission; they are
// not a body-surface intersection query.
pub(super) const ROOT_DRIFT_MAX_M: f64 = 0.06;
/// Gait profiles (walk/jog) translate the head/pelvis in place by several
/// centimetres over a 1 s cycle; root displacement is measured against the
/// gait t=0 groom, so allow the in-place body travel before calling it drift.
const GAIT_ROOT_DRIFT_MAX_M: f64 = 0.25;
const NODE_DISPLACEMENT_MAX_M: f64 = 0.75;
const LARGE_MOTION_WARN_M: f64 = 0.45;
const GUIDE_LENGTH_RATIO_MIN: f64 = 0.5;
const GUIDE_LENGTH_RATIO_MAX: f64 = 1.6;
const MAX_RADIUS_FROM_HEAD_M: f64 = 1.05;
const MIN_Y_M: f64 = -0.35;
const MAX_ABS_X_M: f64 = 0.95;
const MAX_ABS_Z_M: f64 = 1.0;

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct DynamicsConfig {
    pub ticks: usize,
    pub dt_seconds: f64,
    pub start_time_seconds: f64,
    pub simulated_seconds: f64,
    pub gravity_m_s2: f64,
    pub wind: &'static str,
    pub head_motion: &'static str,
    pub solver: &'static str,
}

impl DynamicsConfig {
    pub(super) fn new(ticks: usize, dt: f64) -> Self {
        Self {
            ticks,
            dt_seconds: dt,
            start_time_seconds: START_TIME_SECONDS,
            simulated_seconds: ticks as f64 * dt,
            gravity_m_s2: 9.81,
            wind: "built-in sinusoidal air drag [0.05*sin(1.7t), 0, 0.02*sin(2.3t)] m/s",
            head_motion: "relaxed rig idle clip started at t=1.25 s: head yaw ~+0.048 rad (~2.8 deg) plus small spine/chest sway and arm gesture; rest groom is canonical t=0",
            solver: "FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled",
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct Dispersion {
    pub mean_m: f64,
    pub max_m: f64,
}

#[derive(Debug, Serialize)]
pub(super) struct DynamicsPresetMetrics {
    pub admitted: bool,
    pub error: Option<String>,
    pub mesh_blake3: String,
    /// Cameras fitted to the union of rest and settled guide bounds.
    pub cameras: BTreeMap<String, CameraInfo>,
    pub stability: StabilityMetrics,
    /// Settled per-view image metrics (full-resolution frames; images are
    /// stored in the dynamics contact sheet, so `file` is `None`).
    pub views: BTreeMap<String, ViewMetrics>,
}

#[derive(Debug, Serialize)]
pub(super) struct StabilityMetrics {
    pub admitted: bool,
    pub error: Option<String>,
    pub finite: bool,
    /// Root-node displacement from rest: the head-yaw/idle motion baseline.
    pub root_displacement_m: Dispersion,
    pub tip_displacement_m: Dispersion,
    pub node_displacement_m: Dispersion,
    pub guide_length_ratio_min: f64,
    pub guide_length_ratio_max: f64,
    pub max_radius_from_head_m: f64,
    pub min_y_m: f64,
    pub max_abs_x_m: f64,
    pub max_abs_z_m: f64,
    /// True when any fatal stability heuristic fires (see `flags`).
    pub exploded: bool,
    pub flags: Vec<String>,
    pub notes: &'static str,
}

/// Extracts guide-node world positions from GPU-surface frames.
///
/// Topology (nodes per guide) is validated where it is consumed: `guide_metrics`
/// checks `rest.len() == settled.len()` and `is_multiple_of(nodes_per_guide)` and
/// reports `invalid_guide_topology`; this helper is a pure projection.
pub(super) fn guide_positions(frames: &[FiberSurfaceFrame]) -> Vec<Vec3> {
    frames
        .iter()
        .map(|frame| {
            Vec3::from_array([
                frame.position_arc[0],
                frame.position_arc[1],
                frame.position_arc[2],
            ])
        })
        .collect()
}

fn dispersion(displacements: &[f64]) -> Dispersion {
    if displacements.is_empty() {
        return Dispersion {
            mean_m: 0.0,
            max_m: 0.0,
        };
    }
    let sum: f64 = displacements.iter().sum();
    let max = displacements
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    Dispersion {
        mean_m: round(sum / displacements.len() as f64),
        max_m: round(max),
    }
}

fn round(value: f64) -> f64 {
    let rounded = (value * 1e6).round() / 1e6;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn arc_length(points: &[Vec3]) -> f64 {
    points
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).length() as f64)
        .sum()
}

/// Computes stability metrics between rest and settled guide-node positions.
///
/// `nodes_per_guide` is `frames.len() / guide_count` (21 for the current groom).
#[expect(
    clippy::too_many_lines,
    reason = "one pass collects displacement, stretch and bounds so the heuristics stay auditable together"
)]
pub(super) fn guide_metrics(
    rest: &[Vec3],
    settled: &[Vec3],
    nodes_per_guide: usize,
    admitted: bool,
    error: Option<String>,
    root_drift_max_m: f64,
) -> StabilityMetrics {
    let mut flags = Vec::new();
    if !admitted {
        flags.push("not_admitted".to_owned());
    }
    if nodes_per_guide < 2
        || rest.is_empty()
        || rest.len() != settled.len()
        || !rest.len().is_multiple_of(nodes_per_guide)
    {
        flags.push("invalid_guide_topology".to_owned());
        return StabilityMetrics {
            admitted,
            error,
            finite: false,
            root_displacement_m: dispersion(&[]),
            tip_displacement_m: dispersion(&[]),
            node_displacement_m: dispersion(&[]),
            guide_length_ratio_min: 0.0,
            guide_length_ratio_max: 0.0,
            max_radius_from_head_m: 0.0,
            min_y_m: 0.0,
            max_abs_x_m: 0.0,
            max_abs_z_m: 0.0,
            exploded: true,
            flags,
            notes: STABILITY_NOTES,
        };
    }
    let finite = rest.iter().chain(settled).all(|point| point.is_finite());
    if !finite {
        flags.push("non_finite".to_owned());
    }
    let guides = rest.len() / nodes_per_guide;
    let mut root_displacements = Vec::with_capacity(guides);
    let mut tip_displacements = Vec::with_capacity(guides);
    let mut node_displacements = Vec::with_capacity(rest.len());
    let mut ratio_min = f64::INFINITY;
    let mut ratio_max = 0.0_f64;
    let mut max_radius = 0.0_f64;
    let mut min_y = f64::INFINITY;
    let mut max_abs_x = 0.0_f64;
    let mut max_abs_z = 0.0_f64;
    let head_center = Vec3::from_array(HEAD_CENTER);
    for guide in 0..guides {
        let start = guide * nodes_per_guide;
        let end = start + nodes_per_guide;
        let rest_guide = &rest[start..end];
        let settled_guide = &settled[start..end];
        root_displacements.push((settled_guide[0] - rest_guide[0]).length() as f64);
        tip_displacements.push(
            (settled_guide[nodes_per_guide - 1] - rest_guide[nodes_per_guide - 1]).length() as f64,
        );
        for (settled_point, rest_point) in settled_guide.iter().zip(rest_guide) {
            node_displacements.push((*settled_point - *rest_point).length() as f64);
            let radius = (*settled_point - head_center).length() as f64;
            max_radius = max_radius.max(radius);
            min_y = min_y.min(f64::from(settled_point.y));
            max_abs_x = max_abs_x.max(f64::from(settled_point.x.abs()));
            max_abs_z = max_abs_z.max(f64::from(settled_point.z.abs()));
        }
        let rest_length = arc_length(rest_guide);
        let settled_length = arc_length(settled_guide);
        if rest_length > 1e-6 {
            let ratio = settled_length / rest_length;
            ratio_min = ratio_min.min(ratio);
            ratio_max = ratio_max.max(ratio);
        }
    }
    let root_displacement = dispersion(&root_displacements);
    let tip_displacement = dispersion(&tip_displacements);
    let node_displacement = dispersion(&node_displacements);
    if root_displacement.max_m > root_drift_max_m {
        flags.push("root_drift".to_owned());
    }
    if node_displacement.max_m > NODE_DISPLACEMENT_MAX_M {
        flags.push("large_node_displacement".to_owned());
    } else if node_displacement.max_m > LARGE_MOTION_WARN_M {
        flags.push("large_motion".to_owned());
    }
    if ratio_min < GUIDE_LENGTH_RATIO_MIN || ratio_max > GUIDE_LENGTH_RATIO_MAX {
        flags.push("guide_stretch".to_owned());
    }
    if max_radius > MAX_RADIUS_FROM_HEAD_M {
        flags.push("far_from_head".to_owned());
    }
    if min_y < MIN_Y_M {
        flags.push("below_body".to_owned());
    }
    if max_abs_x > MAX_ABS_X_M || max_abs_z > MAX_ABS_Z_M {
        flags.push("lateral_excursion".to_owned());
    }
    let exploded = flags.iter().any(|flag| flag != "large_motion");
    StabilityMetrics {
        admitted,
        error,
        finite,
        root_displacement_m: root_displacement,
        tip_displacement_m: tip_displacement,
        node_displacement_m: node_displacement,
        guide_length_ratio_min: round(ratio_min),
        guide_length_ratio_max: round(ratio_max),
        max_radius_from_head_m: round(max_radius),
        min_y_m: round(min_y),
        max_abs_x_m: round(max_abs_x),
        max_abs_z_m: round(max_abs_z),
        exploded,
        flags,
        notes: STABILITY_NOTES,
    }
}

const STABILITY_NOTES: &str = "Heuristic bounds around the solver's own contact/self-contact admission (root drift, node displacement, guide stretch, distance/height bounds, finiteness); not a body-surface intersection query. Visual review of the dynamics contact sheet complements it.";

pub(super) struct SettledDynamics {
    pub material: HairSurfaceMaterial,
    pub settled_guides: Vec<Vec3>,
    pub stability: StabilityMetrics,
    pub admitted: bool,
    pub error: Option<String>,
}

/// Short 0.2 s settle (legacy `--dynamics-mode settle`): one capture after the
/// groom is released under gravity/air from clip time 1.25 s.
pub(super) fn settle_dynamics(
    demo: &mut FemaleDemo,
    entry_id: &str,
    entry_text: &str,
    ticks: usize,
    dt: f64,
) -> Result<SettledDynamics, Box<dyn std::error::Error>> {
    let parameters = HairParameters::from_json(entry_text)
        .map_err(|error| format!("preset {entry_id}: {error}"))?;
    demo.preview_pose(START_TIME_SECONDS);
    demo.set_hair_parameters(parameters)
        .map_err(|error| format!("preset {entry_id}: {error}"))?;
    let material = demo.hair_surface_material();
    let rest_frames = demo.gpu_hair_surface_frames();
    let guides = demo.hair_guide_count();
    let nodes_per_guide = if guides > 0 && rest_frames.len().is_multiple_of(guides) {
        rest_frames.len() / guides
    } else {
        0
    };
    let rest_guides = guide_positions(&rest_frames);
    let started = Instant::now();
    let mut admitted = true;
    let mut error = None;
    for _ in 0..ticks {
        if let Err(failure) = demo.advance(dt) {
            admitted = false;
            error = Some(failure.to_owned());
            break;
        }
    }
    let settle_ms = started.elapsed().as_secs_f64() * 1000.0;
    let simulated_seconds = ticks as f64 * dt;
    let avg_step_ms = settle_ms / ticks.max(1) as f64;
    let start_s = START_TIME_SECONDS;
    println!(
        "DYNAMICS id={entry_id} ticks={ticks} start_s={start_s:.3} simulated_s={simulated_seconds:.3} settle_ms={settle_ms:.1} avg_step_ms={avg_step_ms:.2} admitted={admitted}"
    );
    let settled_frames = demo.gpu_hair_surface_frames();
    let settled_guides = guide_positions(&settled_frames);
    let stability = guide_metrics(
        &rest_guides,
        &settled_guides,
        nodes_per_guide,
        admitted,
        error.clone(),
        ROOT_DRIFT_MAX_M,
    );
    Ok(SettledDynamics {
        material,
        settled_guides,
        stability,
        admitted,
        error,
    })
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct MotionPhaseSpec {
    pub label: String,
    pub offset_seconds: f64,
    pub time_seconds: f64,
    pub ticks: usize,
}

/// Motion profile captured by the gallery: the round-30 relaxed idle-clip
/// gesture, or a real in-place authored walk/jog gait whose skeletal pose is
/// coupled to the hair solver (`gait_hair_physics`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum MotionProfile {
    Relaxed,
    Walk,
    Jog,
}

impl MotionProfile {
    pub(super) fn parse(name: &str) -> Option<Self> {
        match name {
            "relaxed" => Some(Self::Relaxed),
            "walk" => Some(Self::Walk),
            "jog" => Some(Self::Jog),
            _ => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Relaxed => "relaxed",
            Self::Walk => "walk",
            Self::Jog => "jog",
        }
    }

    /// Clip time at which the 1 s sequence starts: relaxed idle motion starts
    /// near maximum head yaw/arm raise; authored gaits start at clip t=0.
    pub(super) fn start_time_seconds(self) -> f64 {
        match self {
            Self::Relaxed => DEFAULT_MOTION_START_SECONDS,
            Self::Walk | Self::Jog => 0.0,
        }
    }

    pub(super) fn gait_clip(self) -> Option<LocomotionClip> {
        match self {
            Self::Relaxed => None,
            Self::Walk => Some(LocomotionClip::Walk),
            Self::Jog => Some(LocomotionClip::Jog),
        }
    }

    pub(super) fn mode(self) -> &'static str {
        match self {
            Self::Relaxed => "relaxed_idle_clip",
            Self::Walk => "authored_gait_walk_in_place",
            Self::Jog => "authored_gait_jog_in_place",
        }
    }

    pub(super) fn motion(self) -> &'static str {
        match self {
            Self::Relaxed => {
                "relaxed rig idle clip over 1.8..2.8 s: head yaw turns from ~+0.0476 rad (~+2.7 deg) to ~+0.0104 rad (~+0.6 deg) (a ~2.1 deg turn toward centre), right arm raises to its hold, spine/chest sway and shoulder/upper-arm gesture; rest groom is canonical t=0 (head yaw 0)"
            }
            Self::Walk => {
                "real authored Walk gait (quaternius humanoid locomotion, in place, no world translation) over clip 0..1.0 s: full-body walk cycle (leg/arm swing, pelvis bob/rotation, spine/head counter-rotation); the published skeletal pose drives hair roots (head matrix) and the posed body collider every tick; rest groom is the canonical t=0 groom"
            }
            Self::Jog => {
                "real authored Jog gait (quaternius humanoid locomotion, in place, no world translation) over clip 0..1.0 s: faster, higher-amplitude run cycle with stronger arm swing and pelvis bob; the published skeletal pose drives hair roots (head matrix) and the posed body collider every tick; rest groom is the canonical t=0 groom"
            }
        }
    }

    pub(super) fn root_drift_max_m(self) -> f64 {
        match self {
            Self::Relaxed => ROOT_DRIFT_MAX_M,
            Self::Walk | Self::Jog => GAIT_ROOT_DRIFT_MAX_M,
        }
    }

    pub(super) fn solver(self) -> &'static str {
        match self {
            Self::Relaxed => {
                "FemaleDemo::advance: Cosserat hair (CPU) + elastic skin solver, contacts/self-contact enabled"
            }
            Self::Walk | Self::Jog => {
                "FemaleDemo::advance with animation_only=true + enable_authored_gait(Walk/Jog) + gait_hair_physics=true: one transactional hair solve per tick against the freshly published skeletal pose (roots follow head; posed body collider); no elastic skin solver, no world translation"
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct MotionSpec {
    pub profile: MotionProfile,
    pub start_time_seconds: f64,
    pub duration_seconds: f64,
    pub dt_seconds: f64,
    pub ticks: usize,
    pub phases: Vec<MotionPhaseSpec>,
}

impl MotionSpec {
    pub(super) fn new(
        profile: MotionProfile,
        start_time: f64,
        duration: f64,
        dt: f64,
        offsets: &[f64],
    ) -> Result<Self, String> {
        if !start_time.is_finite() || !(0.0..=6.0).contains(&start_time) {
            return Err("--motion-start must be in 0..=6 seconds".to_owned());
        }
        if profile != MotionProfile::Relaxed && start_time != 0.0 {
            return Err("walk/jog motion always starts at gait clip t=0".to_owned());
        }
        if !duration.is_finite() || !(0.2..=3.0).contains(&duration) {
            return Err("--motion-duration must be in 0.2..=3.0 seconds".to_owned());
        }
        if !dt.is_finite() || !(1.0 / 1000.0..=1.0 / 30.0).contains(&dt) {
            return Err("--dynamics-dt must be in 0.001..=0.0333 seconds".to_owned());
        }
        if offsets.is_empty() || offsets.len() > 6 {
            return Err("--motion-phases must list 1..=6 offsets in seconds".to_owned());
        }
        let ticks = (duration / dt).round() as usize;
        if ticks < 2 {
            return Err("--motion-duration is shorter than two ticks".to_owned());
        }
        let mut phases = Vec::with_capacity(offsets.len());
        let mut previous_ticks = 0usize;
        for &offset in offsets {
            if !offset.is_finite() || offset <= 0.0 || offset > duration + 1e-9 {
                return Err(format!(
                    "--motion-phases offset {offset} must be positive and <= duration"
                ));
            }
            let phase_ticks = ((offset / dt).round() as usize).clamp(1, ticks);
            if phase_ticks <= previous_ticks {
                return Err("--motion-phases must be strictly increasing".to_owned());
            }
            previous_ticks = phase_ticks;
            phases.push(MotionPhaseSpec {
                label: format!("+{offset:.1}s"),
                offset_seconds: offset,
                time_seconds: start_time + offset,
                ticks: phase_ticks,
            });
        }
        Ok(Self {
            profile,
            start_time_seconds: start_time,
            duration_seconds: duration,
            dt_seconds: dt,
            ticks,
            phases,
        })
    }

    pub(super) fn labels(&self) -> Vec<String> {
        self.phases
            .iter()
            .map(|phase| phase.label.clone())
            .collect()
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct MotionConfig {
    pub profile: &'static str,
    pub mode: &'static str,
    pub start_time_seconds: f64,
    pub duration_seconds: f64,
    pub dt_seconds: f64,
    pub ticks: usize,
    pub phases: Vec<MotionPhaseSpec>,
    pub gravity_m_s2: f64,
    pub air: &'static str,
    pub motion: &'static str,
    pub solver: &'static str,
}

impl MotionConfig {
    pub(super) fn new(spec: &MotionSpec) -> Self {
        Self {
            profile: spec.profile.name(),
            mode: spec.profile.mode(),
            start_time_seconds: spec.start_time_seconds,
            duration_seconds: spec.duration_seconds,
            dt_seconds: spec.dt_seconds,
            ticks: spec.ticks,
            phases: spec.phases.clone(),
            gravity_m_s2: 9.81,
            air: "built-in sinusoidal air drag [0.05*sin(1.7t), 0, 0.02*sin(2.3t)] m/s acting on hair (gentle; no separate gust API); gait profiles are in-place and add no world translation",
            motion: spec.profile.motion(),
            solver: spec.profile.solver(),
        }
    }
}

pub(super) struct SimulatedPhase {
    pub spec: MotionPhaseSpec,
    pub guides: Vec<Vec3>,
    pub mesh: SceneMesh,
    pub admitted: bool,
    pub error: Option<String>,
}

pub(super) struct MotionSimulation {
    /// Composed hair material captured from the simulation demo before it is
    /// dropped (gait profiles own a per-preset demo).
    pub material: HairSurfaceMaterial,
    /// Canonical rest groom for relaxed, gait t=0 groom for walk/jog; stability
    /// and continuity are measured against this baseline.
    pub baseline_guides: Vec<Vec3>,
    pub phases: Vec<SimulatedPhase>,
    pub admitted: bool,
    pub error: Option<String>,
    pub nodes_per_guide: usize,
}

/// Advances the real `FemaleDemo` through a deterministic multi-phase motion
/// sequence, capturing guide positions and a scene mesh at each phase.
///
/// The sequence is a single continuous `advance(dt)` run: gravity, the built-in
/// air oscillation and the relaxed rig clip's head/arm/spine motion all act on
/// the solver. Mesh snapshots are kept in memory until the shared union camera
/// plan is known, so one simulation pass is enough for both framing and capture.
#[expect(
    clippy::too_many_lines,
    reason = "one continuous advance loop collects phases, admission, guide metrics and mesh snapshots so the relaxed and gait paths stay auditable together"
)]
pub(super) fn simulate_motion(
    relaxed_demo: Option<&mut FemaleDemo>,
    spec: &MotionSpec,
    entry_id: &str,
    entry_text: &str,
) -> Result<MotionSimulation, Box<dyn std::error::Error>> {
    let parameters = HairParameters::from_json(entry_text)
        .map_err(|error| format!("preset {entry_id}: {error}"))?;
    let mut gait_demo: Option<FemaleDemo> = None;
    let demo: &mut FemaleDemo = match spec.profile {
        MotionProfile::Relaxed => {
            let demo = relaxed_demo
                .ok_or_else(|| format!("preset {entry_id}: relaxed motion demo was not created"))?;
            demo.preview_pose(spec.start_time_seconds);
            demo.set_hair_parameters(parameters)
                .map_err(|error| format!("preset {entry_id}: {error}"))?;
            demo
        }
        MotionProfile::Walk | MotionProfile::Jog => {
            let clip = spec
                .profile
                .gait_clip()
                .ok_or("walk/jog profile is missing its authored gait clip")?;
            let mut fresh = FemaleDemo::new()
                .map_err(|error| format!("preset {entry_id}: gait demo: {error}"))?;
            // Authored gait requires animation_only + t=0/steps=0; the
            // gait_hair_physics opt-in makes each advance() step the hair
            // solver against the freshly published skeletal pose (the gait
            // preview itself never modifies the hair system).
            fresh.animation_only = true;
            fresh.simulate_hair = true;
            fresh.show_hair = true;
            fresh.secondary_only = false;
            fresh.gait_hair_physics = true;
            // The groom is built canonically (hairline fitting needs the
            // upright body), then its guide roots are moved exactly onto the
            // authored gait t=0 scalp targets; otherwise the first gait tick
            // snaps every root by the whole walk/jog pose offset and fails
            // axial-strain admission.
            let canonical_head = fresh.hair_head_pose();
            fresh
                .set_hair_parameters(parameters)
                .map_err(|error| format!("preset {entry_id}: {error}"))?;
            fresh
                .enable_authored_gait(clip)
                .map_err(|error| format!("preset {entry_id}: enable authored gait: {error}"))?;
            fresh
                .align_initial_hair_to_gait_pose(canonical_head)
                .map_err(|error| format!("preset {entry_id}: align gait groom: {error}"))?;
            gait_demo.insert(fresh)
        }
    };
    let material = demo.hair_surface_material();
    let rest_frames = demo.gpu_hair_surface_frames();
    let baseline_guides = guide_positions(&rest_frames);
    let guides = demo.hair_guide_count();
    let nodes_per_guide = if guides > 0 && rest_frames.len().is_multiple_of(guides) {
        rest_frames.len() / guides
    } else {
        0
    };
    let started = Instant::now();
    let mut admitted = true;
    let mut error: Option<String> = None;
    let mut advancing = true;
    let mut next_phase = 0usize;
    let mut phases: Vec<SimulatedPhase> = Vec::with_capacity(spec.phases.len());
    for tick in 1..=spec.ticks {
        if advancing && let Err(failure) = demo.advance(spec.dt_seconds) {
            eprintln!(
                "MOTION_FAILURE profile={} id={entry_id} tick={tick} error={failure}",
                spec.profile.name()
            );
            admitted = false;
            error = Some(failure.to_owned());
            advancing = false;
        }
        if std::env::var_os("VOXY_GAIT_DEBUG").is_some() && tick <= 4 {
            let frames = demo.gpu_hair_surface_frames();
            let root = frames.first().map(|frame| frame.position_arc);
            let mid = frames.get(frames.len() / 2).map(|frame| frame.position_arc);
            eprintln!(
                "GAITDBG profile={} tick={tick} t={:.4} root={root:?} mid={mid:?}",
                spec.profile.name(),
                demo.simulation_time()
            );
        }
        while let Some(phase_spec) = spec.phases.get(next_phase)
            && phase_spec.ticks == tick
        {
            let frames = demo.gpu_hair_surface_frames();
            let mesh = demo.mesh_with_hair_ribbons()?;
            phases.push(SimulatedPhase {
                spec: phase_spec.clone(),
                guides: guide_positions(&frames),
                mesh,
                admitted,
                error: error.clone(),
            });
            next_phase += 1;
        }
    }
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let avg_step_ms = elapsed_ms / spec.ticks.max(1) as f64;
    println!(
        "MOTION profile={} id={entry_id} ticks={} start_s={:.3} simulated_s={:.3} settle_ms={elapsed_ms:.1} avg_step_ms={avg_step_ms:.2} admitted={admitted} phases={}",
        spec.profile.name(),
        spec.ticks,
        spec.start_time_seconds,
        spec.duration_seconds,
        phases.len()
    );
    Ok(MotionSimulation {
        material,
        baseline_guides,
        phases,
        admitted,
        error,
        nodes_per_guide,
    })
}

#[derive(Debug, Serialize)]
pub(super) struct MotionPhaseMetrics {
    pub label: String,
    pub offset_seconds: f64,
    pub time_seconds: f64,
    pub ticks: usize,
    /// Stability versus the canonical rest groom (t=0).
    pub stability: StabilityMetrics,
    /// Full-resolution per-view image metrics for this phase; images live in
    /// the motion contact sheet / motion strips, so `file` is `None`.
    pub views: BTreeMap<String, ViewMetrics>,
}

#[derive(Debug, Serialize)]
pub(super) struct MotionContinuity {
    /// Node displacement between consecutive captured phases.
    pub inter_phase_node_displacement_m: Vec<Dispersion>,
    pub first_interval_mean_m: f64,
    pub last_interval_mean_m: f64,
    pub decay_ratio: f64,
    pub state: &'static str,
    pub notes: &'static str,
}

#[derive(Debug, Serialize)]
pub(super) struct MotionSummary {
    pub phase_count: usize,
    pub all_finite: bool,
    pub exploded: bool,
    pub flags: Vec<String>,
    pub max_node_displacement_m: f64,
    pub max_tip_displacement_m: f64,
    pub max_root_displacement_m: f64,
    pub max_radius_from_head_m: f64,
    pub min_y_m: f64,
    pub guide_length_ratio_min: f64,
    pub guide_length_ratio_max: f64,
    pub notes: &'static str,
}

#[derive(Debug, Serialize)]
pub(super) struct MotionPresetMetrics {
    pub admitted: bool,
    pub error: Option<String>,
    pub start_time_seconds: f64,
    pub duration_seconds: f64,
    /// Hash of the last phase's **hair** vertices (uv.x == -7): positions, uv and
    /// colour. Body/skin vertices are excluded because long concurrent skin+hair
    /// runs can jitter in thread reduction order, while the hair groom state is
    /// deterministic; motion frames still compare within the documented GPU
    /// pixel tolerance.
    pub hair_mesh_blake3: String,
    /// Cameras fitted to the union of rest and all motion-phase guide bounds;
    /// the rest render and every phase reuse this exact plan.
    pub cameras: BTreeMap<String, CameraInfo>,
    pub phases: Vec<MotionPhaseMetrics>,
    pub continuity: MotionContinuity,
    pub summary: MotionSummary,
}

const STAGNATION_LAST_INTERVAL_MEAN_M: f64 = 0.0005;
const MOTION_NOTES: &str = "Multi-phase motion is one continuous real FemaleDemo::advance run (gravity, built-in sinusoidal air, relaxed-clip head turn + arm/shoulder gesture); per-phase stability is measured against the canonical rest groom. Continuity compares consecutive phases: state is `settling` when the last interval's mean node displacement <= 1.05x the first interval's, `stagnant` below 0.5 mm, `active_motion` otherwise, `unstable` if any stability flag is fatal. These are heuristics around the solver's own contact admission, not a body-surface intersection query, and 1 s is not a long walk/wind-tunnel test.";
const GAIT_NOTES: &str = "Multi-phase motion is one continuous real FemaleDemo::advance run in animation_only mode with an authored in-place Walk/Jog gait and gait_hair_physics=true (hair roots follow the published head matrix, collider uses the posed body; no world translation, no elastic skin solve); per-phase stability is measured against the gait t=0 groom (not the canonical rest groom), with the root-drift bound widened to 0.25 m for in-place head/pelvis travel. Continuity compares consecutive phases: state is `settling` when the last interval's mean node displacement <= 1.05x the first interval's, `stagnant` below 0.5 mm, `active_motion` otherwise, `unstable` if any stability flag is fatal. These are heuristics around the solver's own contact admission, not a body-surface intersection query, and 1 s is not a long walk/run/wind-tunnel test.";

/// Builds per-phase stability, continuity and aggregate motion metrics.
#[expect(
    clippy::too_many_lines,
    reason = "one pass over phase stability/continuity; splitting would hide the shared summary fields"
)]
pub(super) fn motion_metrics(
    rest_guides: &[Vec3],
    phases: &[(&[Vec3], bool, Option<String>)],
    nodes_per_guide: usize,
    profile: MotionProfile,
) -> (Vec<StabilityMetrics>, MotionContinuity, MotionSummary) {
    let root_drift_max_m = profile.root_drift_max_m();
    let stability: Vec<StabilityMetrics> = phases
        .iter()
        .map(|(guides, admitted, error)| {
            guide_metrics(
                rest_guides,
                guides,
                nodes_per_guide,
                *admitted,
                error.clone(),
                root_drift_max_m,
            )
        })
        .collect();
    let mut inter_phase = Vec::new();
    for pair in phases.windows(2) {
        // Slice pattern avoids indexing (and its panic location) here.
        let [left_phase, right_phase] = pair else {
            continue;
        };
        let left = left_phase.0;
        let right = right_phase.0;
        let displacements: Vec<f64> = left
            .iter()
            .zip(right)
            .map(|(a, b)| (*b - *a).length() as f64)
            .collect();
        inter_phase.push(dispersion(&displacements));
    }
    let first_interval_mean_m = inter_phase.first().map_or(0.0, |value| value.mean_m);
    let last_interval_mean_m = inter_phase.last().map_or(0.0, |value| value.mean_m);
    let decay_ratio = if first_interval_mean_m > 1e-9 {
        round(last_interval_mean_m / first_interval_mean_m)
    } else {
        1.0
    };
    let mut flags: Vec<String> = Vec::new();
    for phase in &stability {
        for flag in &phase.flags {
            if !flags.contains(flag) {
                flags.push(flag.clone());
            }
        }
    }
    let all_finite = stability.iter().all(|phase| phase.finite);
    let exploded = stability.iter().any(|phase| phase.exploded);
    let max_node = stability
        .iter()
        .map(|phase| phase.node_displacement_m.max_m)
        .fold(0.0_f64, f64::max);
    let max_tip = stability
        .iter()
        .map(|phase| phase.tip_displacement_m.max_m)
        .fold(0.0_f64, f64::max);
    let max_root = stability
        .iter()
        .map(|phase| phase.root_displacement_m.max_m)
        .fold(0.0_f64, f64::max);
    let max_radius = stability
        .iter()
        .map(|phase| phase.max_radius_from_head_m)
        .fold(0.0_f64, f64::max);
    let min_y = stability
        .iter()
        .map(|phase| phase.min_y_m)
        .fold(f64::INFINITY, f64::min);
    let ratio_min = stability
        .iter()
        .map(|phase| phase.guide_length_ratio_min)
        .fold(f64::INFINITY, f64::min);
    let ratio_max = stability
        .iter()
        .map(|phase| phase.guide_length_ratio_max)
        .fold(0.0_f64, f64::max);
    let state = if exploded {
        "unstable"
    } else if last_interval_mean_m < STAGNATION_LAST_INTERVAL_MEAN_M {
        "stagnant"
    } else if last_interval_mean_m <= first_interval_mean_m * 1.05 {
        "settling"
    } else {
        "active_motion"
    };
    let notes = match profile {
        MotionProfile::Relaxed => MOTION_NOTES,
        MotionProfile::Walk | MotionProfile::Jog => GAIT_NOTES,
    };
    let continuity = MotionContinuity {
        inter_phase_node_displacement_m: inter_phase,
        first_interval_mean_m: round(first_interval_mean_m),
        last_interval_mean_m: round(last_interval_mean_m),
        decay_ratio,
        state,
        notes,
    };
    let summary = MotionSummary {
        phase_count: stability.len(),
        all_finite,
        exploded,
        flags,
        max_node_displacement_m: round(max_node),
        max_tip_displacement_m: round(max_tip),
        max_root_displacement_m: round(max_root),
        max_radius_from_head_m: round(max_radius),
        min_y_m: if min_y.is_finite() { round(min_y) } else { 0.0 },
        guide_length_ratio_min: if ratio_min.is_finite() {
            round(ratio_min)
        } else {
            0.0
        },
        guide_length_ratio_max: round(ratio_max),
        notes,
    };
    (stability, continuity, summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODES: usize = 21;

    fn straight_guides(
        count: usize,
        length: f32,
        shift: Vec3,
        stretch: f32,
    ) -> (Vec<Vec3>, Vec<Vec3>) {
        let mut rest = Vec::new();
        let mut settled = Vec::new();
        for guide in 0..count {
            let x = (guide as f32 - count as f32 * 0.5) * 0.004;
            for node in 0..NODES {
                let t = node as f32 / (NODES - 1) as f32;
                let point = Vec3::new(x, 0.78 - length * t, 0.03);
                rest.push(point);
                settled.push(Vec3::new(x, 0.78 - length * t * stretch, 0.03) + shift);
            }
        }
        (rest, settled)
    }

    #[test]
    fn identical_rest_and_settled_has_zero_motion_and_no_flags() {
        let (rest, _) = straight_guides(10, 0.4, Vec3::ZERO, 1.0);
        let metrics = guide_metrics(&rest, &rest, NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(metrics.admitted);
        assert!(metrics.finite);
        assert!(!metrics.exploded);
        assert!(metrics.flags.is_empty(), "{:?}", metrics.flags);
        assert_eq!(metrics.node_displacement_m.max_m, 0.0);
        assert_eq!(metrics.guide_length_ratio_min, 1.0);
        assert_eq!(metrics.guide_length_ratio_max, 1.0);
    }

    #[test]
    fn head_motion_baseline_is_reported_as_root_displacement() {
        let (rest, _) = straight_guides(10, 0.4, Vec3::ZERO, 1.0);
        let settled: Vec<Vec3> = rest
            .iter()
            .map(|p| *p + Vec3::new(0.01, 0.0, 0.0))
            .collect();
        let metrics = guide_metrics(&rest, &settled, NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(!metrics.exploded, "{:?}", metrics.flags);
        assert!((metrics.root_displacement_m.mean_m - 0.01).abs() < 1e-5);
        assert!((metrics.node_displacement_m.max_m - 0.01).abs() < 1e-5);
    }

    #[test]
    fn explosions_stretch_and_bounds_are_flagged() {
        let (rest, _) = straight_guides(10, 0.4, Vec3::ZERO, 1.0);
        let far: Vec<Vec3> = rest.iter().map(|p| *p + Vec3::new(0.0, 0.0, 1.2)).collect();
        let metrics = guide_metrics(&rest, &far, NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"far_from_head".to_owned()));
        assert!(
            metrics
                .flags
                .contains(&"large_node_displacement".to_owned())
        );
        let (_, stretched) = straight_guides(10, 0.4, Vec3::ZERO, 2.5);
        let metrics = guide_metrics(&rest, &stretched, NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"guide_stretch".to_owned()));
        let (_, drifted) = straight_guides(10, 0.4, Vec3::new(0.2, 0.0, 0.0), 1.0);
        let metrics = guide_metrics(&rest, &drifted, NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(metrics.flags.contains(&"root_drift".to_owned()));
        let (_, low) = straight_guides(10, 1.4, Vec3::ZERO, 1.0);
        let metrics = guide_metrics(&rest, &low, NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(metrics.flags.contains(&"below_body".to_owned()));
    }

    #[test]
    fn guide_positions_projects_frame_positions_without_a_noop_guard() {
        let frames = [
            FiberSurfaceFrame {
                position_arc: [0.1, 0.2, 0.3, 0.0],
                u_red: [1.0, 0.0, 0.0, 0.0],
                v_green: [0.0, 1.0, 0.0, 0.0],
                w_blue: [0.0, 0.0, 1.0, 0.0],
            },
            FiberSurfaceFrame {
                position_arc: [0.4, 0.5, 0.6, 0.5],
                u_red: [1.0, 0.0, 0.0, 0.0],
                v_green: [0.0, 1.0, 0.0, 0.0],
                w_blue: [0.0, 0.0, 1.0, 0.0],
            },
        ];
        let positions = guide_positions(&frames);
        assert_eq!(
            positions,
            vec![Vec3::new(0.1, 0.2, 0.3), Vec3::new(0.4, 0.5, 0.6)]
        );
    }

    #[test]
    fn motion_spec_validates_offsets_and_builds_labels_and_ticks() {
        let spec = MotionSpec::new(
            MotionProfile::Relaxed,
            1.8,
            1.0,
            1.0 / 120.0,
            &[0.2, 0.5, 0.8, 1.0],
        )
        .expect("spec");
        assert_eq!(spec.ticks, 120);
        assert_eq!(spec.labels(), vec!["+0.2s", "+0.5s", "+0.8s", "+1.0s"]);
        let ticks: Vec<usize> = spec.phases.iter().map(|phase| phase.ticks).collect();
        assert_eq!(ticks, vec![24, 60, 96, 120]);
        assert!((spec.phases[3].time_seconds - 2.8).abs() < 1e-9);
        for (bad_start, bad_duration, bad_offsets) in [
            (f64::NAN, 1.0, vec![0.2]),
            (1.8, 0.1, vec![0.05]),
            (1.8, 1.0, vec![]),
            (1.8, 1.0, vec![0.5, 0.5]),
            (1.8, 1.0, vec![1.2]),
            (1.8, 1.0, vec![-0.1]),
            (1.8, 1.0, vec![0.2, 0.1]),
        ] {
            assert!(
                MotionSpec::new(
                    MotionProfile::Relaxed,
                    bad_start,
                    bad_duration,
                    1.0 / 120.0,
                    &bad_offsets,
                )
                .is_err(),
                "expected rejection for start={bad_start} duration={bad_duration} offsets={bad_offsets:?}"
            );
        }
    }

    #[test]
    fn motion_metrics_track_per_phase_stability_and_continuity() {
        let (rest, _) = straight_guides(10, 0.4, Vec3::ZERO, 1.0);
        let phase1: Vec<Vec3> = rest
            .iter()
            .map(|p| *p + Vec3::new(0.0, -0.03, 0.0))
            .collect();
        let phase2: Vec<Vec3> = rest
            .iter()
            .map(|p| *p + Vec3::new(0.0, -0.05, 0.0))
            .collect();
        let phase3: Vec<Vec3> = rest
            .iter()
            .map(|p| *p + Vec3::new(0.0, -0.06, 0.0))
            .collect();
        let phases = [
            (phase1.as_slice(), true, None),
            (phase2.as_slice(), true, None),
            (phase3.as_slice(), true, None),
        ];
        let (stability, continuity, summary) =
            motion_metrics(&rest, &phases, NODES, MotionProfile::Relaxed);
        assert_eq!(stability.len(), 3);
        assert_eq!(summary.phase_count, 3);
        assert!(summary.all_finite);
        assert!(!summary.exploded);
        assert!(summary.flags.is_empty());
        assert!((summary.max_node_displacement_m - 0.06).abs() < 1e-4);
        assert_eq!(continuity.inter_phase_node_displacement_m.len(), 2);
        assert!(continuity.last_interval_mean_m < continuity.first_interval_mean_m);
        assert_eq!(continuity.state, "settling");
    }

    #[test]
    fn motion_metrics_flag_explosion_stagnation_and_active_motion() {
        let (rest, _) = straight_guides(10, 0.4, Vec3::ZERO, 1.0);
        let far: Vec<Vec3> = rest.iter().map(|p| *p + Vec3::new(0.0, 0.0, 1.2)).collect();
        let phases = [(rest.as_slice(), true, None), (far.as_slice(), true, None)];
        let (_, continuity, summary) =
            motion_metrics(&rest, &phases, NODES, MotionProfile::Relaxed);
        assert!(summary.exploded);
        assert!(summary.flags.contains(&"far_from_head".to_owned()));
        assert_eq!(continuity.state, "unstable");
        // Identical phases -> stagnant.
        let phases = [(rest.as_slice(), true, None), (rest.as_slice(), true, None)];
        let (_, continuity, summary) =
            motion_metrics(&rest, &phases, NODES, MotionProfile::Relaxed);
        assert!(!summary.exploded);
        assert_eq!(continuity.state, "stagnant");
        // Growing step sizes -> active motion.
        let first: Vec<Vec3> = rest
            .iter()
            .map(|p| *p + Vec3::new(0.0, -0.01, 0.0))
            .collect();
        let second: Vec<Vec3> = rest
            .iter()
            .map(|p| *p + Vec3::new(0.0, -0.04, 0.0))
            .collect();
        let phases = [
            (rest.as_slice(), true, None),
            (first.as_slice(), true, None),
            (second.as_slice(), true, None),
        ];
        let (_, continuity, _) = motion_metrics(&rest, &phases, NODES, MotionProfile::Relaxed);
        assert!(continuity.last_interval_mean_m > continuity.first_interval_mean_m);
        assert_eq!(continuity.state, "active_motion");
        // Admission failure propagates as a fatal flag.
        let phases = [(rest.as_slice(), false, Some("solver rejected".to_owned()))];
        let (_, _, summary) = motion_metrics(&rest, &phases, NODES, MotionProfile::Relaxed);
        assert!(summary.exploded);
        assert!(summary.flags.contains(&"not_admitted".to_owned()));
    }

    #[test]
    fn not_admitted_and_invalid_topology_are_fatal() {
        let (rest, _) = straight_guides(4, 0.4, Vec3::ZERO, 1.0);
        let metrics = guide_metrics(
            &rest,
            &rest,
            NODES,
            false,
            Some("solver rejected".to_owned()),
            ROOT_DRIFT_MAX_M,
        );
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"not_admitted".to_owned()));
        let metrics = guide_metrics(&rest[..5], &rest[..5], NODES, true, None, ROOT_DRIFT_MAX_M);
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"invalid_guide_topology".to_owned()));
    }
}
