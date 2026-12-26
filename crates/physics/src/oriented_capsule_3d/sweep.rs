//! # Conservative sweeps
//!
//! A pair is swept against a fixed candidate axis `n`. For a shape with centre
//! `c(t) = c + v t` and support radius `r(t)` on `n`, the projected gap is
//! `g_n(t) = (c_b - c_a + (v_b - v_a) t) . n - r_a(t) - r_b(t)`. Contact needs
//! `g_n(t) <= tolerance` for every axis, so if a fixed axis satisfies
//! `g_n(t) > tolerance` for `t <= h` the pair cannot touch before `h`.
//! For a static or non-rotating convex shape `r(t)` is constant. For a rotating
//! capsule with angular velocity `w` about unit axis `k`, the axis component
//! along `n` is `A + B cos(|w| t) + C sin(|w| t)` with `A = (a.k)(k.n)`,
//! `B = a_perp.n`, `C = k.(a_perp x n)`; the maximum of `|A + R cos(theta - phi)|`
//! over the interval `theta in [0, |w| h]` is evaluated exactly at the interval
//! ends and at included multiples of `pi`. The resulting support bound is
//! nondecreasing in `h` and tight at `h = 0`, so the projected-gap lower bound
//! `G(h) = (speed >= 0 ? offset : offset + speed*h) - r_a(h) - r_b(h) - tolerance`
//! is nonincreasing; its root is a conservative lower bound on the impact
//! time. Pure-translation pairs reduce to the exact closed form
//! `gap / closing_speed`; rotating pairs use this conservative bound, so the
//! continuous solver is conservative rather than closed-form for spin.
use super::contacts::{Shape, capsule_shape_proximity};
use super::primitive::{OrientedBox3D, OrientedCapsule3};
use super::{add3, cross3, dot3, finite3, neg3, norm3, normalize3, scale3, sub3};

/// Bisection steps in the rotating conservative sweep bound.
const SWEEP_BISECTION_STEPS: usize = 60;
/// Iteration budget for public conservative sweep queries.
const MAX_SWEEP_ITERATIONS: usize = 256;

#[derive(Clone, Copy, Debug)]
pub(super) enum SweepGeometry {
    Capsule {
        axis: [f64; 3],
        half_segment: f64,
        radius: f64,
    },
    Sphere {
        radius: f64,
    },
    Box {
        axes: [[f64; 3]; 3],
        half_extents: [f64; 3],
    },
}

/// Shape plus constant linear/angular velocity used by conservative sweeps.
#[derive(Clone, Copy, Debug)]
pub(super) struct SweepShape {
    pub(super) geometry: SweepGeometry,
    pub(super) center: [f64; 3],
    pub(super) velocity: [f64; 3],
    pub(super) angular_velocity: [f64; 3],
}

impl SweepShape {
    pub(super) fn from_shape(
        shape: Shape,
        velocity: [f64; 3],
        angular_velocity: [f64; 3],
    ) -> Option<Self> {
        if !shape.valid() || !finite3(velocity) || !finite3(angular_velocity) {
            return None;
        }
        let (geometry, center) = match shape {
            Shape::Capsule(capsule) => (
                SweepGeometry::Capsule {
                    axis: capsule.axis,
                    half_segment: capsule.half_segment,
                    radius: capsule.radius,
                },
                capsule.center,
            ),
            Shape::Sphere { center, radius } => (SweepGeometry::Sphere { radius }, center),
            Shape::Box(obb) => (
                SweepGeometry::Box {
                    axes: obb.axes(),
                    half_extents: obb.half_extents,
                },
                obb.center,
            ),
        };
        Some(Self {
            geometry,
            center,
            velocity,
            angular_velocity,
        })
    }

    /// Maximum support radius on fixed unit axis `n` over `[0, h]`.
    pub(super) fn support_bound(&self, n: [f64; 3], h: f64) -> f64 {
        match self.geometry {
            SweepGeometry::Capsule {
                axis,
                half_segment,
                radius,
            } => {
                half_segment * capsule_axis_support_bound(axis, self.angular_velocity, n, h)
                    + radius
            }
            SweepGeometry::Sphere { radius } => radius,
            SweepGeometry::Box { axes, half_extents } => {
                if h <= 0.0 || norm3(self.angular_velocity) == 0.0 {
                    half_extents[0] * dot3(axes[0], n).abs()
                        + half_extents[1] * dot3(axes[1], n).abs()
                        + half_extents[2] * dot3(axes[2], n).abs()
                } else {
                    norm3(half_extents)
                }
            }
        }
    }

    pub(super) fn support_exact(&self, n: [f64; 3]) -> f64 {
        self.support_bound(n, 0.0)
    }
}

/// Exact maximum of `|a(t) . n|` for a capsule symmetry axis rotating with
/// constant angular velocity over `[0, h]`.
fn capsule_axis_support_bound(
    axis: [f64; 3],
    angular_velocity: [f64; 3],
    n: [f64; 3],
    h: f64,
) -> f64 {
    let speed = norm3(angular_velocity);
    if speed == 0.0 || h <= 0.0 {
        return dot3(axis, n).abs();
    }
    let k = scale3(angular_velocity, speed.recip());
    let parallel = scale3(k, dot3(axis, k));
    let perpendicular = sub3(axis, parallel);
    let constant = dot3(parallel, n);
    let cos_coefficient = dot3(perpendicular, n);
    let sin_coefficient = dot3(cross3(k, perpendicular), n);
    let amplitude = libm::hypot(cos_coefficient, sin_coefficient);
    if amplitude == 0.0 || !amplitude.is_finite() {
        return constant.abs();
    }
    let phase = libm::atan2(sin_coefficient, cos_coefficient);
    // a(t).n = constant + amplitude * cos(speed*t - phase).
    let low = -phase;
    let high = speed * h - phase;
    let evaluate = |theta: f64| -> f64 { (constant + amplitude * libm::cos(theta)).abs() };
    let mut best = evaluate(low).max(evaluate(high));
    if high.is_finite() && low.is_finite() {
        let first = (low / std::f64::consts::PI).ceil();
        let last = (high / std::f64::consts::PI).floor();
        if first <= last {
            if last > first {
                best = best.max(constant.abs() + amplitude);
            } else {
                let parity = (first.round() as i64).rem_euclid(2);
                let sign = if parity == 0 { 1.0 } else { -1.0 };
                best = best.max((constant + amplitude * sign).abs());
            }
        }
    }
    best
}

/// Result of a conservative pair sweep.
#[derive(Clone, Copy, Debug)]
pub(super) enum SweptBound {
    /// A candidate axis provably keeps the projected gap above tolerance for
    /// the whole horizon: the pair cannot touch.
    Separated,
    /// Conservative lower bound on the impact time given the current poses.
    Lower(f64),
}

/// Candidate separating axes for a swept pair: the current closest direction,
/// the shapes' own axes and axis crosses, and the centre difference. The list
/// is rotation-equivariant so whole-scene rotations preserve trajectories.
pub(super) fn candidate_sweep_axes(
    a: &SweepShape,
    b: &SweepShape,
    closest_direction: Option<[f64; 3]>,
) -> Vec<[f64; 3]> {
    let mut axes: Vec<[f64; 3]> = Vec::with_capacity(14);
    let mut push = |vector: [f64; 3]| {
        if let Some(unit) = normalize3(vector) {
            axes.push(unit);
        }
    };
    if let Some(direction) = closest_direction {
        push(direction);
    }
    // Candidate axes come from the pair geometry only (closest direction,
    // shape axes and their crosses, centre difference) so the conservative
    // sweeps are rotation-equivariant; world coordinate axes are deliberately
    // not used.
    push(sub3(b.center, a.center));
    let mut collect = |geometry: SweepGeometry| match geometry {
        SweepGeometry::Capsule { axis, .. } => push(axis),
        SweepGeometry::Box { axes, .. } => {
            for axis in axes {
                push(axis);
            }
        }
        SweepGeometry::Sphere { .. } => {}
    };
    collect(a.geometry);
    collect(b.geometry);
    if let (
        SweepGeometry::Capsule { axis: axis_a, .. },
        SweepGeometry::Capsule { axis: axis_b, .. },
    ) = (a.geometry, b.geometry)
    {
        push(cross3(axis_a, axis_b));
    }
    axes
}

/// Conservative lower bound on the first time a pair of moving shapes can
/// approach within `tolerance`, or [`SweptBound::Separated`] when a candidate
/// axis provably keeps them apart for the whole horizon.
///
/// `closest_direction` is the current unit normal from `a` toward `b` when the
/// shapes are separated; it gives the exact current gap as the projected gap
/// and therefore the tightest pure-translation bound.
#[must_use]
pub(super) fn swept_pair_bound(
    a: &SweepShape,
    b: &SweepShape,
    closest_direction: Option<[f64; 3]>,
    extra_axes: &[[f64; 3]],
    horizon: f64,
    tolerance: f64,
) -> SweptBound {
    if !horizon.is_finite() || horizon <= 0.0 || !tolerance.is_finite() || tolerance < 0.0 {
        return SweptBound::Lower(0.0);
    }
    let mut axes: Vec<[f64; 3]> = Vec::with_capacity(extra_axes.len() + 1);
    if let Some(direction) = closest_direction.and_then(normalize3) {
        axes.push(direction);
    }
    for axis in extra_axes {
        if let Some(unit) = normalize3(*axis) {
            axes.push(unit);
        }
    }
    if axes.is_empty() {
        return SweptBound::Lower(0.0);
    }
    let rotating = norm3(a.angular_velocity) > 0.0 || norm3(b.angular_velocity) > 0.0;
    let mut lower = 0.0_f64;
    for axis in axes {
        let offset = dot3(sub3(b.center, a.center), axis);
        let speed = dot3(sub3(b.velocity, a.velocity), axis);
        let initial_gap = offset - a.support_exact(axis) - b.support_exact(axis) - tolerance;
        if initial_gap <= 0.0 {
            continue;
        }
        if !rotating {
            if speed >= 0.0 {
                return SweptBound::Separated;
            }
            let time = initial_gap / (-speed);
            if time > horizon {
                return SweptBound::Separated;
            }
            lower = lower.max(time);
            continue;
        }
        let gap_at = |h: f64| -> f64 {
            let linear = if speed >= 0.0 {
                offset
            } else {
                offset + speed * h
            };
            linear - a.support_bound(axis, h) - b.support_bound(axis, h) - tolerance
        };
        if gap_at(horizon) > 0.0 {
            return SweptBound::Separated;
        }
        let mut low = 0.0_f64;
        let mut high = horizon;
        for _ in 0..SWEEP_BISECTION_STEPS {
            let mid = 0.5 * (low + high);
            if gap_at(mid) > 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        lower = lower.max(low);
    }
    SweptBound::Lower(lower)
}

/// Conservative sweep query for a translating capsule against a fixed target
/// shape.
///
/// Returns `(fraction, normal, point)` where `fraction` is in `[0, 1]` along
/// `displacement`; `normal` is the unit outward target normal pointing toward
/// the moving capsule (opposing approach); `point` is the contact point at
/// impact. A pair already inside `tolerance` reports fraction `0`. Pure
/// translation reduces to the exact entry time; the iteration is conservative
/// when a target's candidate axes require several refinement steps.
fn sweep_capsule_against_shape(
    capsule: OrientedCapsule3,
    displacement: [f64; 3],
    target: Shape,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    if !capsule.valid()
        || !target.valid()
        || !finite3(displacement)
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return None;
    }
    let target_sweep = SweepShape::from_shape(target, [0.0; 3], [0.0; 3])?;
    let mut time = 0.0_f64;
    for _ in 0..MAX_SWEEP_ITERATIONS {
        let moving_capsule = OrientedCapsule3 {
            center: add3(capsule.center, scale3(displacement, time)),
            ..capsule
        };
        let proximity = capsule_shape_proximity(moving_capsule, target);
        let slack = 1e-13
            * (capsule.half_segment + capsule.radius)
                .max(target.extent())
                .max(1.0);
        if proximity.gap <= tolerance + slack {
            return Some((time, neg3(proximity.normal), proximity.point));
        }
        if time >= 1.0 {
            return None;
        }
        let moving = SweepShape {
            geometry: SweepGeometry::Capsule {
                axis: capsule.axis,
                half_segment: capsule.half_segment,
                radius: capsule.radius,
            },
            center: moving_capsule.center,
            velocity: displacement,
            angular_velocity: [0.0; 3],
        };
        let axes = candidate_sweep_axes(&moving, &target_sweep, Some(proximity.normal));
        let bound = swept_pair_bound(
            &moving,
            &target_sweep,
            Some(proximity.normal),
            &axes,
            1.0 - time,
            tolerance,
        );
        match bound {
            SweptBound::Separated => return None,
            SweptBound::Lower(step) => {
                if step <= 0.0 || !step.is_finite() {
                    return None;
                }
                time = (time + step).min(1.0);
            }
        }
    }
    None
}

/// Sweeps a translating capsule against a fixed capsule.
///
/// `displacement` is the full displacement over fraction `1`. Returns
/// `(fraction, normal, point)` with `normal` pointing from the target toward
/// the moving capsule. On an initial contact inside `tolerance` the fraction is
/// `0`.
#[must_use]
pub fn sweep_capsule_against_capsule_3d(
    capsule: OrientedCapsule3,
    displacement: [f64; 3],
    target: OrientedCapsule3,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    sweep_capsule_against_shape(capsule, displacement, Shape::Capsule(target), tolerance)
}

/// Sweeps a translating capsule against a fixed sphere.
///
/// Semantics match [`sweep_capsule_against_capsule_3d`].
#[must_use]
pub fn sweep_capsule_against_sphere_3d(
    capsule: OrientedCapsule3,
    displacement: [f64; 3],
    sphere_center: [f64; 3],
    sphere_radius: f64,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    sweep_capsule_against_shape(
        capsule,
        displacement,
        Shape::Sphere {
            center: sphere_center,
            radius: sphere_radius,
        },
        tolerance,
    )
}

/// Sweeps a translating capsule against a fixed oriented box.
///
/// Semantics match [`sweep_capsule_against_capsule_3d`].
#[must_use]
pub fn sweep_capsule_against_obb_3d(
    capsule: OrientedCapsule3,
    displacement: [f64; 3],
    target: OrientedBox3D,
    tolerance: f64,
) -> Option<(f64, [f64; 3], [f64; 3])> {
    sweep_capsule_against_shape(capsule, displacement, Shape::Box(target), tolerance)
}
