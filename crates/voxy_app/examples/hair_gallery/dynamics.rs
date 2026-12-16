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
use voxy_render::FiberSurfaceFrame;

pub(super) const DEFAULT_TICKS: usize = 24;
pub(super) const DEFAULT_DT: f64 = 1.0 / 120.0;
/// Relaxed-clip time at which the settle starts. `head` yaw is
/// `0.05 * sin(2*pi*t/6)`; at t = 1.25 s it is ~+0.048 rad (~2.8 deg), so the
/// short settle includes a clearly visible head turn relative to the rest groom
/// while the hair also settles under gravity and the built-in air drag.
pub(super) const START_TIME_SECONDS: f64 = 1.25;
pub(super) const HEAD_CENTER: [f32; 3] = [0.0, 0.72, 0.04];

// Stability heuristic bounds. These are conservative "no explosion / no obvious
// body penetration" checks around the solver's own contact admission; they are
// not a body-surface intersection query.
const ROOT_DRIFT_MAX_M: f64 = 0.06;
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

pub(super) fn guide_positions(frames: &[FiberSurfaceFrame], guides: usize) -> Vec<Vec3> {
    let positions: Vec<Vec3> = frames
        .iter()
        .map(|frame| {
            Vec3::from_array([
                frame.position_arc[0],
                frame.position_arc[1],
                frame.position_arc[2],
            ])
        })
        .collect();
    if guides == 0 || positions.len() < guides * 2 || !positions.len().is_multiple_of(guides) {
        return positions;
    }
    positions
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
    if root_displacement.max_m > ROOT_DRIFT_MAX_M {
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
        let metrics = guide_metrics(&rest, &rest, NODES, true, None);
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
        let metrics = guide_metrics(&rest, &settled, NODES, true, None);
        assert!(!metrics.exploded, "{:?}", metrics.flags);
        assert!((metrics.root_displacement_m.mean_m - 0.01).abs() < 1e-5);
        assert!((metrics.node_displacement_m.max_m - 0.01).abs() < 1e-5);
    }

    #[test]
    fn explosions_stretch_and_bounds_are_flagged() {
        let (rest, _) = straight_guides(10, 0.4, Vec3::ZERO, 1.0);
        let far: Vec<Vec3> = rest.iter().map(|p| *p + Vec3::new(0.0, 0.0, 1.2)).collect();
        let metrics = guide_metrics(&rest, &far, NODES, true, None);
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"far_from_head".to_owned()));
        assert!(
            metrics
                .flags
                .contains(&"large_node_displacement".to_owned())
        );
        let (_, stretched) = straight_guides(10, 0.4, Vec3::ZERO, 2.5);
        let metrics = guide_metrics(&rest, &stretched, NODES, true, None);
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"guide_stretch".to_owned()));
        let (_, drifted) = straight_guides(10, 0.4, Vec3::new(0.2, 0.0, 0.0), 1.0);
        let metrics = guide_metrics(&rest, &drifted, NODES, true, None);
        assert!(metrics.flags.contains(&"root_drift".to_owned()));
        let (_, low) = straight_guides(10, 1.4, Vec3::ZERO, 1.0);
        let metrics = guide_metrics(&rest, &low, NODES, true, None);
        assert!(metrics.flags.contains(&"below_body".to_owned()));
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
        );
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"not_admitted".to_owned()));
        let metrics = guide_metrics(&rest[..5], &rest[..5], NODES, true, None);
        assert!(metrics.exploded);
        assert!(metrics.flags.contains(&"invalid_guide_topology".to_owned()));
    }
}
