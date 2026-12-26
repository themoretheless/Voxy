//! Banded Gauss-Newton solve of the implicit Cosserat rod energy.
//! Each station holds position (3 DOFs) and segment-frame rotation (3 DOFs).
use super::{HairRod, math::*};
pub(super) const BAND: usize = 9;
#[path = "contact_active_set.rs"]
mod contact_active_set;
#[path = "direct_energy.rs"]
mod energy;
pub(super) fn structural_energy(rod: &HairRod, dt: f64) -> Result<f64, &'static str> {
    energy::structural(rod, dt)
}

pub(super) fn structural_delta(
    rod: &HairRod,
    x: &[V],
    q: &[Q],
    dt: f64,
) -> Result<f64, &'static str> {
    energy::structural_delta(rod, x, q, dt)
}

#[cfg(test)]
pub(super) fn structural_delta_parts(
    rod: &HairRod,
    x: &[V],
    q: &[Q],
    dt: f64,
) -> Result<[f64; 2], &'static str> {
    energy::structural_delta_parts(rod, x, q, dt)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lower_factored_retains_small_response_between_large_terms() {
        let mut factor = vec![0.; 3 * BAND];
        for i in 0..3 {
            factor[i * BAND] = 1.;
        }
        factor[2 * BAND + 2] = 1e16;
        factor[2 * BAND + 1] = -1e16;
        let mut response = vec![1., 1., 1.];
        solve_lower_factored(&factor, &mut response, 0..3);
        assert_eq!(response, vec![1., 1., 1.]);
    }

    #[test]
    fn upper_factored_retains_small_response_between_large_terms() {
        let mut factor = vec![0.; 3 * BAND];
        for i in 0..3 {
            factor[i * BAND] = 1.;
        }
        factor[BAND + 1] = 1e16;
        factor[2 * BAND + 2] = -1e16;
        let mut response = vec![1., 1., 1.];
        solve_upper_factored(&factor, &mut response, 0..3);
        assert_eq!(response, vec![1., 1., 1.]);
    }

    #[test]
    fn separated_contact_within_active_tolerance_has_no_attractive_force() {
        let rest = HairRod::new(
            vec![[0., 0., 0.], [0., 0.01, 0.], [0., 0.02, 0.]],
            super::super::HairMaterial::default(),
        )
        .unwrap();
        let (baseline_matrix, baseline_rhs) = assemble(&mut rest.clone(), 1. / 240.).unwrap();
        let mut separated = rest.clone();
        separated.record_point_contact(
            1,
            [1., 0., 0.],
            [-5e-11, 0.01, 0.],
            super::super::ContactSource::Mesh(0),
        );
        let (matrix, rhs) = assemble(&mut separated, 1. / 240.).unwrap();
        assert_eq!(
            rhs, baseline_rhs,
            "separated contact introduced an attractive force"
        );
        let mut penetrating = rest.clone();
        penetrating.record_point_contact(
            1,
            [1., 0., 0.],
            [5e-11, 0.01, 0.],
            super::super::ContactSource::Mesh(0),
        );
        let (penetrating_matrix, penetrating_rhs) = assemble(&mut penetrating, 1. / 240.).unwrap();
        assert_eq!(
            matrix, baseline_matrix,
            "a separated resting contact must release its stiffness"
        );
        assert!(
            penetrating_matrix[6 * BAND] > baseline_matrix[6 * BAND],
            "penetrating contact stiffness must remain enabled"
        );
        assert!(
            penetrating_rhs[6] > baseline_rhs[6],
            "penetration must generate an outward force"
        );
    }
    #[test]
    fn boundary_contact_releases_opening_motion_and_resists_closing_motion() {
        for predicted in [-1e-4, 1e-4] {
            let mut free = HairRod::new(
                vec![[0., 0., 0.], [0., 0.01, 0.], [0., 0.02, 0.]],
                super::super::HairMaterial::default(),
            )
            .unwrap();
            free.predicted_x[1][0] = predicted;
            let mut contact = free.clone();
            contact.record_point_contact(
                1,
                [1., 0., 0.],
                [0., 0.01, 0.],
                super::super::ContactSource::Mesh(0),
            );
            let (mut free_matrix, mut free_rhs) = assemble(&mut free, 1. / 240.).unwrap();
            let RodStep {
                mut matrix,
                mut rhs,
                correction,
            } = assemble_step(&mut contact, 1. / 240.).unwrap();
            if predicted > 0. {
                assert_eq!(
                    matrix, free_matrix,
                    "opening contact retained adhesive stiffness"
                );
                assert_eq!(rhs, free_rhs);
            }
            let end = rhs.len() - 3;
            cholesky(&mut free_matrix, &mut free_rhs, 6..end);
            cholesky(&mut matrix, &mut rhs, 6..end);
            assert_eq!(correction.unwrap(), rhs, "reuse must match a fresh solve");
            if predicted < 0. {
                assert!(
                    rhs[6] > free_rhs[6],
                    "closing contact failed to resist penetration"
                );
                assert!(
                    rhs[6] <= 0.,
                    "nonadhesive plane pushed beyond the free opening side"
                );
            } else {
                assert_eq!(rhs, free_rhs);
            }
        }
    }
    #[test]
    fn independent_surfaces_keep_two_normal_constraints_without_cross_axis_stiffness() {
        let mut free = HairRod::new(
            vec![[0., 0., 0.], [0., 0., 0.01], [0., 0., 0.02]],
            super::super::HairMaterial::default(),
        )
        .unwrap();
        free.predicted_x[1][0] = -1e-4;
        free.predicted_x[1][1] = -2e-4;
        let mut contact = free.clone();
        contact.record_point_contact(
            1,
            [1., 0., 0.],
            [0., 0., 0.01],
            super::super::ContactSource::Mesh(0),
        );
        contact.record_point_contact(
            1,
            [0., 1., 0.],
            [0., 0., 0.01],
            super::super::ContactSource::Mesh(1),
        );
        let (baseline, _) = assemble(&mut free, 1. / 240.).unwrap();
        let (matrix, _) = assemble(&mut contact, 1. / 240.).unwrap();
        assert!(matrix[6 * BAND] > baseline[6 * BAND]);
        assert!(matrix[7 * BAND] > baseline[7 * BAND]);
        assert_eq!(
            matrix[7 * BAND + 1],
            baseline[7 * BAND + 1],
            "two surfaces were averaged into an artificial diagonal plane"
        );
    }
    #[test]
    fn interior_segment_contact_couples_both_endpoint_positions() {
        let mut free = HairRod::new(
            vec![[0., 0., 0.], [0., 0., 0.01], [0., 0., 0.02]],
            super::super::HairMaterial::default(),
        )
        .unwrap();
        free.predicted_x[1][0] = -1e-4;
        free.predicted_x[2][0] = -1e-4;
        let stiffness = free.material.young_modulus * free.material.area() / 0.01 * 100.;
        let mut contact = free.clone();
        contact.record_contact(
            1,
            0.5,
            [1., 0., 0.],
            [0., 0., 0.015],
            super::super::ContactSource::Mesh(0),
        );
        let (baseline, _) = assemble(&mut free, 1. / 240.).unwrap();
        let (matrix, _) = assemble(&mut contact, 1. / 240.).unwrap();
        for index in [6 * BAND, 12 * BAND, 12 * BAND + 6] {
            assert!(
                ((matrix[index] - baseline[index]) - stiffness * 0.25).abs() < stiffness * 1e-12,
                "segment shape weights missing at {index}"
            );
        }
    }
    #[test]
    fn active_band_solve_recovers_known_solution_and_preserves_fixed_dofs() {
        for n in [12usize, 24, 126] {
            let mut matrix = vec![0.; n * BAND];
            let mut rhs = vec![0.; n];
            let expected: Vec<_> = (0..n)
                .map(|i| {
                    if (6..n - 3).contains(&i) {
                        (i as f64 - 12.) * 0.125
                    } else {
                        0.
                    }
                })
                .collect();
            for i in 0..n {
                matrix[i * BAND] = 1.;
            }
            for i in 6..n - 3 {
                matrix[i * BAND] = 8.;
                rhs[i] = 8. * expected[i];
                for j in 6.max(i.saturating_sub(BAND - 1))..i {
                    let value = 0.125 / (i - j) as f64;
                    matrix[i * BAND + i - j] = value;
                    rhs[i] += value * expected[j];
                    rhs[j] += value * expected[i];
                }
            }
            cholesky(&mut matrix, &mut rhs, 6..n - 3);
            for (actual, expected) in rhs.iter().zip(expected) {
                assert!((actual - expected).abs() < 1e-12);
            }
            for i in (0..6).chain(n - 3..n) {
                assert_eq!(rhs[i], 0.);
                assert_eq!(matrix[i * BAND], 1.);
            }
        }
    }

    #[test]
    fn packed_constraint_matches_analytic_rank_one_matrix_with_fixed_root() {
        let n = 18;
        let mut matrix = vec![0.; n * BAND];
        let mut rhs = vec![0.; n];
        let gradient = [
            (3, 0.25),
            (4, -0.5),
            (5, 0.75),
            (6, -0.125),
            (7, 0.5),
            (8, -0.75),
            (9, 0.125),
            (10, 0.25),
            (11, 0.375),
        ];
        let stiffness = 3.25;
        let residual = 0.175;
        constraint(&mut matrix, &mut rhs, &gradient, residual, stiffness);
        let mut g = vec![0.; n];
        for (index, value) in gradient {
            if index >= 6 {
                g[index] = value;
            }
        }
        for row in 0..n {
            assert_eq!(rhs[row], -stiffness * residual * g[row]);
            for offset in 0..BAND.min(row + 1) {
                let column = row - offset;
                assert_eq!(matrix[row * BAND + offset], stiffness * g[row] * g[column]);
            }
        }
    }
}
fn entry(matrix: &mut [f64], a: usize, b: usize, value: f64) {
    let (a, b) = if a >= b { (a, b) } else { (b, a) };
    if a - b < BAND {
        matrix[a * BAND + a - b] += value;
    }
}
fn constraint(
    matrix: &mut [f64],
    rhs: &mut [f64],
    gradient: &[(usize, f64)],
    value: f64,
    stiffness: f64,
) {
    for &(a, ga) in gradient {
        if a < 6 {
            continue;
        }
        rhs[a] -= stiffness * value * ga;
        for &(b, gb) in gradient {
            if b < 6 || b > a {
                continue;
            }
            entry(matrix, a, b, stiffness * ga * gb);
        }
    }
}
pub(super) fn cholesky(matrix: &mut [f64], rhs: &mut [f64], active: std::ops::Range<usize>) {
    // Right-looking band Cholesky. A pivot contributes a rank-one update
    // to at most eight contiguous row prefixes. Apply pivots in ascending
    // order so each entry sees the original subtraction order.
    let mut column = [0.; BAND];
    for k in active.clone() {
        let diagonal = matrix[k * BAND].max(1e-30).sqrt();
        matrix[k * BAND] = diagonal;
        let count = BAND.min(active.end - k);
        for offset in 1..count {
            let index = (k + offset) * BAND + offset;
            let value = matrix[index] / diagonal;
            matrix[index] = value;
            column[offset] = value;
            let row = &mut matrix[index - offset..index];
            for (entry, &other) in row.iter_mut().zip(column[1..=offset].iter().rev()) {
                *entry -= value * other;
            }
        }
    }
    solve_factored(matrix, rhs, active);
}
pub(super) fn solve_factored(matrix: &[f64], rhs: &mut [f64], active: std::ops::Range<usize>) {
    solve_lower_factored(matrix, rhs, active.clone());
    solve_upper_factored(matrix, rhs, active);
}
/// Forward half of the same canonical Cholesky response, L*w=load.
pub(super) fn solve_lower_factored(
    matrix: &[f64],
    rhs: &mut [f64],
    active: std::ops::Range<usize>,
) {
    let first = active.start;
    let end = active.end;
    for i in first..end {
        rhs[i] = subtract_factored_products(
            rhs[i],
            (i.saturating_sub(BAND - 1).max(first)..i).map(|j| (matrix[i * BAND + i - j], rhs[j])),
        ) / matrix[i * BAND];
    }
}
// Both triangular halves use the same compensated original-equation residual.
fn subtract_factored_products(initial: f64, products: impl Iterator<Item = (f64, f64)>) -> f64 {
    let mut sum = initial;
    let mut correction = 0.;
    for (axis, value) in products {
        let product = -axis * value;
        let next = sum + product;
        correction += if sum.abs() >= product.abs() {
            (sum - next) + product
        } else {
            (product - next) + sum
        };
        correction += (-axis).mul_add(value, -product);
        sum = next;
    }
    sum + correction
}
pub(super) fn solve_upper_factored(
    matrix: &[f64],
    rhs: &mut [f64],
    active: std::ops::Range<usize>,
) {
    let first = active.start;
    let end = active.end;
    for i in (first..end).rev() {
        // Retain cancellation in the original triangular equation before
        // rounding the response; contact clearances can be below a dot ulp.
        rhs[i] = subtract_factored_products(
            rhs[i],
            (i + 1..(i + BAND).min(end)).map(|j| (matrix[j * BAND + j - i], rhs[j])),
        ) / matrix[i * BAND];
    }
}

pub(super) fn assemble(rod: &mut HairRod, dt: f64) -> Result<(Vec<f64>, Vec<f64>), &'static str> {
    let system = assemble_step(rod, dt)?;
    Ok((system.matrix, system.rhs))
}

struct RodStep {
    matrix: Vec<f64>,
    rhs: Vec<f64>,
    correction: Option<Vec<f64>>,
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn assemble_step(rod: &mut HairRod, dt: f64) -> Result<RodStep, &'static str> {
    let n = rod.x.len() * 6;
    let mut matrix = std::mem::take(&mut rod.solve_matrix);
    matrix.resize(n * BAND, 0.);
    matrix.fill(0.);
    let mut rhs = std::mem::take(&mut rod.solve_rhs);
    rhs.resize(n, 0.);
    rhs.fill(0.);
    for i in 0..rod.x.len() {
        for axis in 0..3 {
            let id = i * 6 + axis;
            if i == 0 {
                matrix[id * BAND] = 1.;
            } else {
                let k = 1. / rod.inv_mass[i] / (dt * dt);
                matrix[id * BAND] = k;
                rhs[id] = -k * (rod.x[i][axis] - rod.predicted_x[i][axis]);
            }
        }
        let rotation_inertia = if i == 0 || i >= rod.q.len() {
            None
        } else {
            Some((
                1. / rod.inv_inertia[i] / (dt * dt),
                log(qm(rod.q[i], conj(rod.predicted_q[i]))),
            ))
        };
        for axis in 0..3 {
            let id = i * 6 + 3 + axis;
            if i == 0 || i >= rod.q.len() {
                matrix[id * BAND] = 1.;
            } else {
                let (k, rotation) = rotation_inertia.expect("free segment inertia");
                matrix[id * BAND] = k;
                rhs[id] = -k * rotation[axis];
            }
        }
    }
    let ea = rod.material.young_modulus * rod.material.area();
    let ga = ea / (2. * (1. + rod.material.poisson_ratio));
    for i in 0..rod.q.len() {
        let l = rod.lengths[i];
        let basis: [V; 3] = std::array::from_fn(|axis| {
            let mut e = [0.; 3];
            e[axis] = 1.;
            rotate(rod.q[i], e)
        });
        let d3 = basis[2];
        let delta = sub(sub(rod.x[i + 1], rod.x[i]), mul(d3, l));
        // Material transverse and longitudinal strain; stiffness is EA/l or GA/l.
        for axis in 0..3 {
            let e = basis[axis];
            let gradient = cross(e, sub(rod.x[i + 1], rod.x[i]));
            let mut jac = [(0usize, 0.0); 9];
            for a in 0..3 {
                jac[a * 3] = (i * 6 + a, -e[a]);
                jac[a * 3 + 1] = ((i + 1) * 6 + a, e[a]);
                jac[a * 3 + 2] = (i * 6 + 3 + a, gradient[a]);
            }
            constraint(
                &mut matrix,
                &mut rhs,
                &jac,
                dot(delta, e),
                (if axis == 2 { ea } else { ga }) / l,
            );
        }
    }
    for i in 0..rod.rest_relative.len() {
        let mut rel = qm(conj(rod.q[i]), rod.q[i + 1]);
        let sign = if rel
            .iter()
            .zip(rod.rest_relative[i])
            .map(|(a, b)| a * b)
            .sum::<f64>()
            < 0.
        {
            -1.
        } else {
            1.
        };
        rel = rel.map(|x| x * sign);
        let l = (rod.lengths[i] + rod.lengths[i + 1]) * 0.5;
        let rotation_gradient: [Q; 3] = std::array::from_fn(|a| {
            let mut e = [0.; 4];
            e[a] = 1.;
            qm(qm(conj(rod.q[i]), e), rod.q[i + 1])
        });
        for axis in 0..3 {
            let value = 2. * (rel[axis] - rod.rest_relative[i][axis]);
            let mut jac = [(0usize, 0.0); 6];
            for a in 0..3 {
                let g = sign * rotation_gradient[a][axis];
                jac[a * 2] = (i * 6 + 3 + a, -g);
                jac[a * 2 + 1] = ((i + 1) * 6 + 3 + a, g);
            }
            let rigidity = if axis == 2 {
                rod.material.twisting_rigidity()
            } else {
                rod.material.bending_rigidity()
            };
            constraint(&mut matrix, &mut rhs, &jac, value, rigidity / l);
        }
    }
    // Resolve the entire coupled unilateral set, including contacts whose
    // opening/closing direction changes in response to another contact.
    let mut planes = Vec::new();
    for contact in &rod.contacts {
        let i = contact.segment;
        let t = contact.fraction;
        let normal = mul(contact.normal, contact.metric_scale);
        let position = add(mul(rod.x[i], 1. - t), mul(rod.x[i + 1], t));
        let gap = dot(sub(position, contact.target), normal);
        if gap <= 1e-10 {
            planes.push(contact_active_set::Plane {
                jacobian: std::array::from_fn(|slot| {
                    let axis = slot % 3;
                    let point = if slot < 3 { i } else { i + 1 };
                    let weight = if slot < 3 { 1. - t } else { t };
                    if point == 0 {
                        (6 + axis, 0.)
                    } else {
                        (point * 6 + axis, weight * normal[axis])
                    }
                }),
                gap,
                stiffness: ea
                    * 100.
                    * ((1. - t) / rod.lengths[i.saturating_sub(1)] + t / rod.lengths[i]),
            });
        }
    }
    let correction = if planes.is_empty() {
        None
    } else {
        let solution = contact_active_set::solve_contact_set(&matrix, &rhs, 6..n - 3, &planes)?;
        for (plane, active) in planes.iter().zip(solution.active) {
            if active {
                constraint(
                    &mut matrix,
                    &mut rhs,
                    &plane.jacobian,
                    plane.gap,
                    plane.stiffness,
                );
            }
        }
        // Both convergence exits in solve_contact_set return the exact
        // Cholesky solve for the active planes assembled above (or the free
        // solution when none close). Retain that result for the CPU step.
        Some(solution.correction)
    };
    Ok(RodStep {
        matrix,
        rhs,
        correction,
    })
}

pub(super) fn solve(rod: &mut HairRod, dt: f64) -> Result<(), &'static str> {
    let RodStep {
        mut matrix,
        rhs,
        correction,
    } = assemble_step(rod, dt)?;
    let step = correction.unwrap_or_else(|| {
        // Root DOFs are fixed; the final station has no segment frame.
        let mut step = rhs.clone();
        cholesky(&mut matrix, &mut step, 6..rhs.len() - 3);
        step
    });
    apply_correction(rod, &step, dt, &rhs)?;
    rod.solve_matrix = matrix;
    rod.solve_rhs = rhs;
    Ok(())
}
pub(super) fn apply_correction(
    rod: &mut HairRod,
    rhs: &[f64],
    dt: f64,
    gradient: &[f64],
) -> Result<(), &'static str> {
    let max_angle = (1..rod.q.len())
        .map(|i| len([rhs[i * 6 + 3], rhs[i * 6 + 4], rhs[i * 6 + 5]]))
        .fold(0., f64::max);
    let mut scale = if max_angle > 0.35 {
        0.35 / max_angle
    } else {
        1.
    };
    // A proposal at arithmetic roundoff scale cannot reliably reduce energy. Avoid
    // re-normalizing resting frames and creating artificial roundoff motion.
    let unresolvable = (1..rod.x.len()).all(|i| {
        let magnitude = rod.x[i]
            .iter()
            .map(|v| v.abs())
            .fold(rod.lengths[i - 1], f64::max);
        (0..3).all(|axis| rhs[i * 6 + axis].abs() <= 32. * f64::EPSILON * magnitude)
    }) && max_angle <= 32. * f64::EPSILON;
    if unresolvable {
        return Ok(());
    }
    let before = energy::implicit(rod, dt)?;
    let before_noise = energy::noise_floor(rod, dt)?;
    let slope = -(6..rhs.len() - 3)
        .map(|i| gradient[i] * rhs[i])
        .sum::<f64>();
    if !slope.is_finite() || slope > 0. {
        return Err("hair elastic correction is not descent");
    }
    let x = rod.x.clone();
    let q = rod.q.clone();
    for _ in 0..24 {
        rod.x.clone_from(&x);
        rod.q.clone_from(&q);
        for i in 1..rod.x.len() {
            rod.x[i] = add(
                rod.x[i],
                mul([rhs[i * 6], rhs[i * 6 + 1], rhs[i * 6 + 2]], scale),
            );
            if i < rod.q.len() {
                apply(
                    &mut rod.q[i],
                    mul([rhs[i * 6 + 3], rhs[i * 6 + 4], rhs[i * 6 + 5]], scale),
                );
            }
        }
        let Ok(trial) = energy::implicit(rod, dt) else {
            scale *= 0.5;
            continue;
        };
        let noise = energy::noise_floor(rod, dt)?.max(before_noise);
        let rounding = 8. * f64::EPSILON * (before.abs() + trial.abs())
            + 2. * noise.sqrt() * (before.sqrt() + trial.sqrt())
            + 2. * noise;
        if trial <= before + 1e-4 * scale * slope + rounding {
            return Ok(());
        }
        scale *= 0.5;
    }
    rod.x = x;
    rod.q = q;
    if std::env::var_os("VOXY_HAIR_ENERGY_FAILURE_TRACE").is_some() {
        let max_linear = (1..rod.x.len())
            .map(|i| len([rhs[i * 6], rhs[i * 6 + 1], rhs[i * 6 + 2]]))
            .fold(0., f64::max);
        eprintln!(
            "HAIR ENERGY LINE FAILURE before={before:e} slope={slope:e} max_linear={max_linear:e} max_angle={max_angle:e}"
        );
    }
    Err("hair elastic line search failed")
}

#[test]
fn band_updates_preserve_subtraction_order_and_inactive_rows() {
    for active in [0..1, 1..8, 6..15, 6..123] {
        let mut original: Vec<_> = (0..126 * BAND)
            .map(|i| {
                if i % BAND == 0 {
                    4.0
                } else {
                    ((i * 439) % 101) as f64 / 300. - 0.16
                }
            })
            .collect();
        let mut expected: Vec<_> = (0..126).map(|i| (i as f64).sin()).collect();
        let mut actual = expected.clone();
        let mut factor = original.clone();
        cholesky(&mut factor, &mut actual, active.clone());
        let matrix = &mut original;
        let first = active.start;
        let end = active.end;
        for i in first..end {
            let start = i.saturating_sub(BAND - 1).max(first);
            for j in start..=i {
                let mut sum = matrix[i * BAND + i - j];
                for k in start.max(j.saturating_sub(BAND - 1))..j {
                    sum -= matrix[i * BAND + i - k] * matrix[j * BAND + j - k];
                }
                matrix[i * BAND + i - j] = if i == j {
                    sum.max(1e-30).sqrt()
                } else {
                    sum / matrix[j * BAND]
                };
            }
        }

        solve_factored(matrix, &mut expected, active);
        assert_eq!(factor, original);
        assert_eq!(actual, expected);
    }
}
