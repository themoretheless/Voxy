//! Staged structural motion guarded against swept strand collisions.
use super::*;
use crate::hair::contact::continuous::SweptPairCache;
#[path = "contact_fraction_cache.rs"]
mod fraction_cache;
#[path = "contact_line_certificate.rs"]
mod line_certificate;
#[path = "contact_swept_constraints.rs"]
mod swept_constraints;
struct StrandLimitCache {
    pairs: SweptPairCache,
    motions: Vec<CapsuleMotion>,
    ids: Vec<(usize, usize)>,
    fractions: Option<fraction_cache::FractionCache>,
}
impl Default for StrandLimitCache {
    fn default() -> Self {
        #[cfg(any(test, feature = "experimental-strand-fraction-reuse"))]
        let reuse = std::env::var("VOXY_HAIR_STRAND_FRACTION_REUSE").as_deref() == Ok("1");
        #[cfg(not(any(test, feature = "experimental-strand-fraction-reuse")))]
        let reuse = false;
        Self {
            pairs: Default::default(),
            motions: Vec::new(),
            ids: Vec::new(),
            fractions: reuse.then(fraction_cache::FractionCache::default),
        }
    }
}
#[cfg(any(test, feature = "experimental-strand-fraction-reuse"))]
impl Drop for StrandLimitCache {
    fn drop(&mut self) {
        if std::env::var("VOXY_HAIR_STRAND_FRACTION_PROFILE").as_deref() == Ok("1")
            && let Some(cache) = &self.fractions
        {
            let (hits, misses) = cache.counts();
            eprintln!(
                "STRAND_FRACTION_CACHE hits={hits} misses={misses} scope=one_cache_lifetime_not_admission_or_frame"
            );
        }
    }
}
impl StrandLimitCache {
    fn seed(
        &mut self,
        first: &[CapsuleMotion],
        second: &[CapsuleMotion],
        tolerance: f64,
    ) -> Result<(), &'static str> {
        self.pairs.seed(first, second, tolerance)
    }
}

#[cfg(test)]
pub(in crate::hair) use swept_constraints::with_current_native_normals;

/// Local recovery model only. Its scalar witness merit is never a substitute
/// for independent continuous admission of the final staged trajectory.
pub(super) fn restoration_model(
    rods: &[HairRod],
    start: &[HairRod],
    pairs: &[StrandResponse],
    radius: f64,
) -> Result<(Vec<Constraint>, f64), &'static str> {
    let zero = PositionIncrement {
        linear: rods.iter().map(|rod| vec![[0.; 3]; rod.x.len()]).collect(),
        angular: rods.iter().map(|rod| vec![[0.; 3]; rod.q.len()]).collect(),
    };
    let (mut rows, _) = position_constraints(rods, pairs, radius)?;
    let mut groups = pairs.to_vec();
    let mut cuts = Vec::new();
    swept_constraints::activate_current_normals(
        &mut rows,
        rods,
        start,
        &zero,
        &mut groups,
        pairs,
        &mut cuts,
        radius,
    )?;
    let merit = swept_constraints::witnessed_merit(rods, start, &cuts, radius, false);
    if !merit.is_finite() {
        return Err("contact restoration merit overflow");
    }
    #[cfg(test)]
    if std::env::var_os("VOXY_HAIR_RESTORATION_WITNESS_TRACE").is_some() {
        swept_constraints::trace_witness_penetrations(rods, start, &cuts, radius);
    }
    Ok((rows, merit))
}

/// Discover proposed path crossings before
/// line search, then reproject the unchanged free load with retained cuts.
#[expect(
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(super) fn project_guarded_restoration_direction(
    rows: &mut Vec<Constraint>,
    rods: &[HairRod],
    start: &[HairRod],
    pairs: &[StrandResponse],
    dt: f64,
    radius: f64,
    free: &PositionIncrement,
    mut solver: Option<&mut dyn crate::hair::HairLinearSolver>,
) -> Result<(PositionIncrement, Vec<StrandResponse>), &'static str> {
    let mut groups = pairs.to_vec();
    let mut cuts = Vec::new();
    let systems = square_root_projection::FrozenSystems::new(rods, dt);
    // One bounded scope record instead of logging every witness or owner.
    // Disabled observation does not read clocks or change physical admission.
    struct Profile {
        start: std::time::Instant,
        initial_rows: usize,
        last_rows: usize,
        solves: usize,
        settled: bool,
    }
    impl Drop for Profile {
        fn drop(&mut self) {
            eprintln!(
                "HAIR GUARDED RESTORATION PROFILE frame={:?} solves={} initial_rows={} final_rows={} settled={} elapsed_ms={} scope=fixed_pose_witness_refinement_not_frame_or_FPS",
                crate::hair::phase_diagnostics::observation_frame(),
                self.solves,
                self.initial_rows,
                self.last_rows,
                self.settled,
                self.start.elapsed().as_secs_f64() * 1000.
            );
        }
    }
    let mut profile = std::env::var_os("VOXY_HAIR_GUARDED_RESTORATION_PROFILE").map(|_| Profile {
        start: std::time::Instant::now(),
        initial_rows: rows.len(),
        last_rows: rows.len(),
        solves: 0,
        settled: false,
    });
    for _ in 0..128 {
        if let Some(profile) = &mut profile {
            profile.solves += 1;
            profile.last_rows = rows.len();
        }
        for row in rows.iter_mut() {
            row.multiplier = 0.;
        }
        let direction = match solver
            .as_mut()
            .filter(|backend| backend.joint_contact_coordinates_enabled())
        {
            Some(backend) => square_root_projection::solve_accelerated_prepared(
                rows,
                &systems,
                free.clone(),
                1e-14,
                &mut **backend,
            )?,
            None => square_root_projection::solve_prepared(rows, &systems, free.clone(), 1e-14)?,
        };
        if !swept_constraints::activate_from_origin(
            rows,
            rods,
            start,
            &direction,
            &mut groups,
            pairs,
            &mut cuts,
            radius,
            None,
            false,
        )? {
            if let Some(profile) = &mut profile {
                profile.last_rows = rows.len();
                profile.settled = true;
            }
            return Ok((direction, groups));
        }
        if let Some(profile) = &mut profile {
            profile.last_rows = rows.len();
        }
    }
    Err("guarded restoration exhausted fixed-pose witness refinement")
}
/// Experimental correction rows for the complete staged trajectory, using
/// the same witness discovery as the runtime swept solver.
#[cfg(test)]
pub(super) fn correction_trajectory_rows(
    constraints: &mut Vec<Constraint>,
    rods: &[HairRod],
    start: &[HairRod],
    groups: &mut Vec<StrandResponse>,
    radius: f64,
) -> Result<bool, &'static str> {
    let zero = PositionIncrement {
        linear: rods.iter().map(|rod| vec![[0.; 3]; rod.x.len()]).collect(),
        angular: rods.iter().map(|rod| vec![[0.; 3]; rod.q.len()]).collect(),
    };
    let base = groups.clone();
    if std::env::var("VOXY_HAIR_CURRENT_WITNESS_NORMALS").as_deref() == Ok("1") {
        return swept_constraints::activate_current_normals(
            constraints,
            rods,
            start,
            &zero,
            groups,
            &base,
            &mut Vec::new(),
            radius,
        );
    }
    swept_constraints::activate(
        constraints,
        rods,
        start,
        &zero,
        groups,
        &base,
        &mut Vec::new(),
        radius,
    )
}

#[cfg(test)]
pub(super) fn correction_trajectory_merit(
    rods: &[HairRod],
    radius: f64,
) -> Result<f64, &'static str> {
    let mut start = rods.to_vec();
    for rod in &mut start {
        rod.x.clone_from(&rod.old_x);
    }
    let zero = PositionIncrement {
        linear: rods.iter().map(|rod| vec![[0.; 3]; rod.x.len()]).collect(),
        angular: rods.iter().map(|rod| vec![[0.; 3]; rod.q.len()]).collect(),
    };
    let mut cuts = Vec::new();
    if std::env::var("VOXY_HAIR_CURRENT_WITNESS_NORMALS").as_deref() == Ok("1") {
        swept_constraints::activate_current_normals(
            &mut Vec::new(),
            rods,
            &start,
            &zero,
            &mut Vec::new(),
            &[],
            &mut cuts,
            radius,
        )?;
    } else {
        swept_constraints::activate(
            &mut Vec::new(),
            rods,
            &start,
            &zero,
            &mut Vec::new(),
            &[],
            &mut cuts,
            radius,
        )?;
    }
    let signed_plane = std::env::var("VOXY_HAIR_TRAJECTORY_SIGNED_MERIT").as_deref() == Ok("1");
    let merit = swept_constraints::witnessed_merit(rods, &start, &cuts, radius, signed_plane);
    if std::env::var_os("VOXY_HAIR_WITNESS_ORIENTATION_TRACE").is_some() {
        let (opposite, minimum) = swept_constraints::witnessed_orientation(rods, &start, &cuts);
        eprintln!(
            "WITNESS ORIENTATION count={} opposite={opposite} minimum_cosine={minimum:e} merit={merit:e}",
            cuts.len()
        );
    }
    if merit.is_finite() {
        Ok(merit)
    } else {
        Err("trajectory merit overflow")
    }
}
use crate::hair::{
    CapsuleMotion, CapsuleSweep, CapsuleSweepOptions, sweep_capsules, swept_capsule_pairs,
};

/// Admit a prefix of a proposed rod motion. Prescribed roots are caller-owned.
/// Neighbor exclusions and the permitted follicle corner match static contacts.
pub(in crate::hair) fn strand_fraction(
    rods: &[HairRod],
    end: &[Vec<V>],
    radius: f64,
) -> Result<f64, &'static str> {
    Ok(strand_limits(rods, end, radius)?
        .iter()
        .map(|pair| pair.2)
        .fold(1., f64::min))
}
/// Independently admit the complete staged interval, including every later
/// mesh/contact correction. Safe endpoints alone cannot certify this path.
pub(in crate::hair) fn admit_staged_strands(
    rods: &[HairRod],
    radius: f64,
) -> Result<(), &'static str> {
    let mut start = rods.to_vec();
    for rod in &mut start {
        rod.x.clone_from(&rod.old_x);
    }
    let end: Vec<_> = rods.iter().map(|rod| rod.x.clone()).collect();
    if strand_fraction(&start, &end, radius)? != 1. {
        return Err("complete staged strand trajectory is not admitted");
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn correction_strand_limits(
    rods: &[HairRod],
    radius: f64,
) -> Result<Vec<(usize, usize, f64)>, &'static str> {
    let mut start = rods.to_vec();
    for rod in &mut start {
        rod.x.clone_from(&rod.old_x);
    }
    let end = rods.iter().map(|rod| rod.x.clone()).collect::<Vec<_>>();
    strand_limits(&start, &end, radius)
}

#[test]
#[ignore = "requires terminal VHR and four VOXY_HAIR_TERMINAL_SEGMENTS indices"]
fn captured_terminal_primitive_audit() {
    let (_, radius, _, _, rods, _, _) = crate::hair::contact_replay::tests::load_replay_with_mode();
    let ids = std::env::var("VOXY_HAIR_TERMINAL_SEGMENTS")
        .unwrap()
        .split(',')
        .map(|v| v.parse::<usize>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 4);
    assert!(
        ids[1] != 0 || ids[3] != 0,
        "root/root requires canonical follicle trimming"
    );
    let motion = |r: usize, i: usize| CapsuleMotion {
        start: [rods[r].old_x[i], rods[r].old_x[i + 1]],
        end: [rods[r].x[i], rods[r].x[i + 1]],
        radius,
    };
    let a = motion(ids[0], ids[1]);
    let b = motion(ids[2], ids[3]);
    let gap = |time: f64| {
        let at = |m: CapsuleMotion| {
            std::array::from_fn::<_, 2, _>(|i| {
                add(m.start[i], mul(sub(m.end[i], m.start[i]), time))
            })
        };
        let aa = at(a);
        let bb = at(b);
        let (_, _, p, q) = super::super::segment_pair(aa[0], aa[1], bb[0], bb[1]);
        len(sub(p, q)) - 2. * radius
    };
    let minimum = (0..=4096)
        .map(|i| {
            let time = i as f64 / 4096.;
            (time, gap(time))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    eprintln!(
        "TERMINAL PRIMITIVE ids={ids:?} start_gap_m={:e} end_gap_m={:e} sampled_minimum={minimum:?} sweep={:?} admitted={:?} line_clear={}",
        gap(0.),
        gap(1.),
        sweep_capsules(
            a,
            b,
            CapsuleSweepOptions {
                tolerance_m: 5e-11,
                ..Default::default()
            }
        ),
        pair_fraction(
            a,
            b,
            CapsuleSweepOptions {
                tolerance_m: 5e-11,
                ..Default::default()
            }
        ),
        line_certificate::clear(a, b, 512)
    );
    assert!(minimum.0.is_finite() && minimum.1.is_finite());
}
fn strand_limits(
    rods: &[HairRod],
    end: &[Vec<V>],
    radius: f64,
) -> Result<Vec<(usize, usize, f64)>, &'static str> {
    strand_limits_cached(rods, end, radius, None)
}
fn strand_limits_cached(
    rods: &[HairRod],
    end: &[Vec<V>],
    radius: f64,
    cache: Option<&mut StrandLimitCache>,
) -> Result<Vec<(usize, usize, f64)>, &'static str> {
    strand_limits_with_workers(rods, end, radius, cache, None, None)
}
fn fill_strand_motions(
    rods: &[HairRod],
    end: &[Vec<V>],
    radius: f64,
    motions: &mut Vec<CapsuleMotion>,
    ids: &mut Vec<(usize, usize)>,
) -> Result<(), &'static str> {
    motions.clear();
    ids.clear();
    for (r, (rod, points)) in rods.iter().zip(end).enumerate() {
        if rod.x.len() != points.len() {
            return Err("swept strand shape mismatch");
        }
        for i in 0..points.len() - 1 {
            ids.push((r, i));
            motions.push(CapsuleMotion {
                start: [rod.x[i], rod.x[i + 1]],
                end: [points[i], points[i + 1]],
                radius,
            });
        }
    }
    Ok(())
}

fn strand_limits_with_workers(
    rods: &[HairRod],
    end: &[Vec<V>],
    radius: f64,
    cache: Option<&mut StrandLimitCache>,
    workers: Option<usize>,
    // Only the fixed-pose backtrack has a complete prior query at the
    // reference scales. All other callers must check every candidate.
    changed: Option<&[bool]>,
) -> Result<Vec<(usize, usize, f64)>, &'static str> {
    if rods.len() != end.len() || !radius.is_finite() || radius <= 0. {
        return Err("invalid swept strand motion");
    }
    let mut local_motions = Vec::new();
    let mut local_ids = Vec::new();
    let (motions, ids, broad, fractions) = match cache {
        Some(c) => (
            &mut c.motions,
            &mut c.ids,
            Some(&mut c.pairs),
            c.fractions.as_ref(),
        ),
        None => (&mut local_motions, &mut local_ids, None, None),
    };
    fill_strand_motions(rods, end, radius, motions, ids)?;
    // Stop inside the static activation band (1e-10 m), so the next
    // Newton solve owns a newly reached contact instead of stopping forever
    // just outside the band's boundary.
    let options = CapsuleSweepOptions {
        tolerance_m: 5e-11,
        ..Default::default()
    };
    let trace_limits = std::env::var_os("VOXY_HAIR_SWEEP_LIMIT_TRACE").is_some();
    let fractions = if trace_limits { None } else { fractions };
    let pairs = match broad {
        Some(c) => std::borrow::Cow::Borrowed(c.query(motions, options.tolerance_m)?),
        None => std::borrow::Cow::Owned(swept_capsule_pairs(motions, options.tolerance_m)?),
    };
    let workers = workers.unwrap_or_else(|| {
        if pairs.len() >= 1024 && !trace_limits {
            std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(8)
        } else {
            1
        }
    });
    let evaluate = |&(a, b): &(usize, usize),
                    shard: Option<&mut fraction_cache::FractionShard<'_>>| {
        let (ra, ia) = ids[a];
        let (rb, ib) = ids[b];
        if ra == rb && ia.abs_diff(ib) <= 2 {
            return Ok(None);
        }
        if let Some(changed) = changed
            && !changed[ra]
            && !changed[rb]
        {
            return Ok(None);
        }
        let ma = motions[a];
        let mb = motions[b];
        let admit = |ma, mb| {
            let value = pair_fraction(ma, mb, options).inspect_err(|error| {
                eprintln!("HAIR SWEPT PAIR REJECT a=({ra},{ia}) b=({rb},{ib}) reason={error}");
            })?;
            if trace_limits && value < 1. {
                eprintln!(
                    "HAIR SWEPT LIMIT a=({ra},{ia}) b=({rb},{ib}) fraction={value} start_a={:?} start_b={:?} end_a={:?} end_b={:?}",
                    ma.start, mb.start, ma.end, mb.end
                );
            }
            if value <= 0. {
                eprintln!(
                    "HAIR SWEPT PAIR ZERO a=({ra},{ia}) b=({rb},{ib}) start_a={:?} start_b={:?} end_a={:?} end_b={:?}",
                    ma.start, mb.start, ma.end, mb.end
                );
            }
            Ok::<f64, &'static str>(value)
        };
        let compute = || {
            if ia == 0 && ib == 0 {
                // The permitted root/root corner is the only excluded region.
                Ok(admit(trim(ma), mb)?.min(admit(ma, trim(mb))?))
            } else {
                admit(ma, mb)
            }
        };
        let fraction = match shard {
            Some(cache) => cache.evaluate((a, b), ma, mb, ia == 0 && ib == 0, options, compute)?,
            None => compute()?,
        };
        if !fraction.is_finite() || fraction <= 0. {
            return Err("swept strand motion has no admissible progress");
        }
        Ok((fraction < 1.).then_some((ra, rb, fraction)))
    };
    if let Some(cache) = fractions {
        cache.query_ordered(&pairs, workers, |pair, shard| evaluate(pair, Some(shard)))
    } else {
        ordered_query_results(&pairs, workers, |pair| evaluate(pair, None))
    }
}

use crate::hair::ordered_queries::ordered_query_results;

// Canonical minimum-index roots keep grouping independent of pair traversal.
fn component(parent: &[usize], mut index: usize) -> usize {
    while parent[index] != index {
        index = parent[index];
    }
    index
}
fn join(parent: &mut [usize], a: usize, b: usize) -> bool {
    fn compress(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }
    let a = compress(parent, a);
    let b = compress(parent, b);
    if a == b {
        return false;
    }
    parent[a.max(b)] = a.min(b);
    true
}
fn group_minimum(parent: &[usize], scales: &mut [f64], minimum: &mut [f64]) {
    minimum.fill(1.);
    for (rod, &scale) in scales.iter().enumerate() {
        let root = component(parent, rod);
        minimum[root] = minimum[root].min(scale);
    }
    for (rod, scale) in scales.iter_mut().enumerate() {
        *scale = minimum[component(parent, rod)];
    }
}
pub(super) fn trust_components(
    rods: &[HairRod],
    increment: &PositionIncrement,
    responses: &[StrandResponse],
) -> Result<(Vec<usize>, Vec<f64>), &'static str> {
    if increment.angular.len() != rods.len()
        || increment.linear.len() != rods.len()
        || rods.iter().enumerate().any(|(r, rod)| {
            increment.angular[r].len() != rod.q.len() || increment.linear[r].len() != rod.x.len()
        })
    {
        return Err("swept structural increment shape mismatch");
    }
    let mut parent: Vec<_> = (0..rods.len()).collect();
    for pair in responses {
        if pair.a.0 >= rods.len() || pair.b.0 >= rods.len() {
            return Err("swept contact component index out of range");
        }
        join(&mut parent, pair.a.0, pair.b.0);
    }
    let mut scales = Vec::with_capacity(rods.len());
    for angles in &increment.angular {
        let mut maximum: f64 = 0.;
        for &angle in angles {
            if !finite(angle) {
                return Err("swept angular trust overflow");
            }
            maximum = maximum.max(len(angle));
        }
        if !maximum.is_finite() {
            return Err("swept angular trust overflow");
        }
        scales.push(if maximum > 0.35 { 0.35 / maximum } else { 1. });
    }
    group_minimum(&parent, &mut scales, &mut vec![1.; rods.len()]);
    Ok((parent, scales))
}
/// A reduced component can create a collision with a formerly clear moving
/// neighbor. Re-query every proposed motion after every merge/reduction;
/// publish only when ALL final component trajectories admit their full step.
fn component_scales(
    rods: &[HairRod],
    increment: &PositionIncrement,
    responses: &[StrandResponse],
    radius: f64,
) -> Result<Vec<f64>, &'static str> {
    component_scales_from(rods, rods, increment, responses, radius)
}
// Search Newton scale space, not physical time. Root/staged displacement is
// affine and does not shrink with a free correction. Newly colliding neighbors
// must join the restricted component before another candidate is constructed.
#[expect(
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn checked_component_backtrack(
    rods: &[HairRod],
    start: &[HairRod],
    increment: &PositionIncrement,
    radius: f64,
    parent: &[usize],
    scales: &[f64],
    initial_limits: &[(usize, usize, f64)],
    cache: &mut StrandLimitCache,
) -> Result<Option<Vec<f64>>, &'static str> {
    let mut parent = parent.to_vec();
    let mut restricted = vec![false; rods.len()];
    for &(a, b, _) in initial_limits {
        restricted[a] = true;
        restricted[b] = true;
    }
    let mut fraction = 0.5;
    // Scratch belongs to this backtrack only. Every candidate overwrites all
    // coordinates before the unchanged whole-trajectory query consumes them.
    let mut end: Vec<Vec<V>> = rods.iter().map(|rod| rod.x.clone()).collect();
    let mut groups = vec![false; rods.len()];
    let mut changed = vec![false; rods.len()];
    let mut candidate = scales.to_vec();
    let mut minimum = vec![1.; rods.len()];
    for _ in 0..32 {
        groups.fill(false);
        for (r, &active) in restricted.iter().enumerate() {
            if active {
                groups[component(&parent, r)] = true;
            }
        }
        candidate.copy_from_slice(scales);
        for r in 0..rods.len() {
            if groups[component(&parent, r)] {
                candidate[r] *= fraction;
            }
        }
        group_minimum(&parent, &mut candidate, &mut minimum);
        for (r, (rod, points)) in rods.iter().zip(&mut end).enumerate() {
            for (p, (&x, point)) in rod.x.iter().zip(points).enumerate() {
                *point = add(x, mul(increment.linear[r][p], candidate[r]));
            }
        }
        // The complete query at `scales` returned every non-clear pair
        // in initial_limits. Both of its owners remain restricted throughout
        // this search. Two unchanged rods therefore have the same certified
        // path. A merge can change either endpoint, so recompute this mask
        // against the original query (never the preceding candidate).
        for (r, s) in scales.iter().enumerate() {
            changed[r] = candidate[r] != *s;
        }
        let limits =
            strand_limits_with_workers(start, &end, radius, Some(cache), None, Some(&changed))?;
        if limits.is_empty() {
            return Ok(Some(candidate));
        }
        let mut merged = false;
        for &(a, b, _) in &limits {
            merged |= join(&mut parent, a, b);
            restricted[a] = true;
            restricted[b] = true;
        }
        // Changing connectivity changes the candidate itself. Requery the
        // same scale after merging; only a rejected fixed graph shrinks it.
        if !merged {
            fraction *= 0.5;
        }
    }
    Ok(None)
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn component_scales_from(
    rods: &[HairRod],
    start: &[HairRod],
    increment: &PositionIncrement,
    responses: &[StrandResponse],
    radius: f64,
) -> Result<Vec<f64>, &'static str> {
    if rods.len() != start.len() {
        return Err("swept structural start shape mismatch");
    }
    let (mut parent, mut scales) = trust_components(rods, increment, responses)?;
    let mut candidates = StrandLimitCache::default();
    let capacity = rods.iter().map(|r| r.x.len() - 1).sum();
    let mut zero = Vec::with_capacity(capacity);
    let mut full = Vec::with_capacity(capacity);
    for (r, (rod, old)) in rods.iter().zip(start).enumerate() {
        if rod.x.len() != old.x.len() {
            return Err("swept strand shape mismatch");
        }
        for i in 0..rod.x.len() - 1 {
            let base = CapsuleMotion {
                start: [old.x[i], old.x[i + 1]],
                end: [rod.x[i], rod.x[i + 1]],
                radius,
            };
            zero.push(base);
            full.push(CapsuleMotion {
                end: std::array::from_fn(|p| {
                    add(base.end[p], mul(increment.linear[r][i + p], scales[r]))
                }),
                ..base
            });
        }
    }
    candidates.seed(&zero, &full, 5e-11)?;
    drop(zero);
    candidates.motions = full;
    candidates.ids.reserve(capacity);
    let mut unchanged_limits = None;

    let mut tried_scale_search = false;
    let trace_components = std::env::var_os("VOXY_HAIR_SWEEP_COMPONENT_TRACE").is_some();
    let mut end: Vec<_> = rods.iter().map(|rod| rod.x.clone()).collect();
    let mut next = scales.clone();
    let mut minimum = vec![1.; rods.len()];
    let mut moving_components = vec![false; rods.len()];
    for iteration in 0..64 {
        for (r, (rod, endpoint)) in rods.iter().zip(&mut end).enumerate() {
            for (p, (position, end_position)) in rod.x.iter().zip(endpoint).enumerate() {
                *end_position = add(*position, mul(increment.linear[r][p], scales[r]));
            }
        }
        let limits = if let Some(same) = unchanged_limits.take() {
            same
        } else {
            strand_limits_cached(start, &end, radius, Some(&mut candidates))?
        };
        if trace_components {
            let limiting = limits.iter().min_by(|a, b| a.2.total_cmp(&b.2));
            eprintln!(
                "HAIR COMPONENT CLOCK iteration={iteration} minimum_scale={} limits={} first={limiting:?}",
                scales.iter().copied().fold(1., f64::min),
                limits.len()
            );
        }
        if limits.is_empty() {
            return Ok(scales);
        }
        let mut merged = false;
        for &(a, b, _) in &limits {
            merged |= join(&mut parent, a, b);
        }
        if merged {
            // Connectivity alone does not enter CCD. If unifying the
            // clocks changes even one scale, query the whole path again.
            next.copy_from_slice(&scales);
            group_minimum(&parent, &mut scales, &mut minimum);
            if next == scales {
                unchanged_limits = Some(limits);
            }
            continue;
        }
        // A rejected component whose rounded endpoint already equals its
        // staged base cannot change by shrinking this nonnegative scale.
        // Ask the caller for a new constrained direction rather than repeating
        // identical CCD queries until the scale underflows. Roots and the
        // original substep trajectory remain unchanged and still rejected.
        moving_components.fill(false);
        for (r, rod) in rods.iter().enumerate() {
            if end[r] != rod.x {
                moving_components[component(&parent, r)] = true;
            }
        }
        if limits
            .iter()
            .any(|&(a, _, _)| !moving_components[component(&parent, a)])
        {
            export_motion_failure(rods, start, increment, responses, radius);
            return Err("swept strand components have no admissible progress");
        }
        if !tried_scale_search {
            tried_scale_search = true;
            if let Some(candidate) = checked_component_backtrack(
                rods,
                start,
                increment,
                radius,
                &parent,
                &scales,
                &limits,
                &mut candidates,
            )? {
                return Ok(candidate);
            }
        }
        next.copy_from_slice(&scales);
        for &(a, _, fraction) in &limits {
            next[a] = next[a].min(scales[a] * fraction * 0.9);
        }
        group_minimum(&parent, &mut next, &mut minimum);
        if next.iter().any(|value| !value.is_finite() || *value <= 0.) || next == scales {
            let limiting = limits.iter().min_by(|a, b| a.2.total_cmp(&b.2));
            eprintln!(
                "HAIR SWEPT COMPONENT STALLED minimum_scale={} minimum_next={} limiting_pair={limiting:?} restricted_pairs={}",
                scales.iter().copied().fold(1., f64::min),
                next.iter().copied().fold(1., f64::min),
                limits.len()
            );
            export_motion_failure(rods, start, increment, responses, radius);
            return Err("swept strand components have no admissible progress");
        }
        std::mem::swap(&mut scales, &mut next);
    }
    export_motion_failure(rods, start, increment, responses, radius);
    Err("swept strand component admission did not converge")
}

#[cold]
fn export_motion_failure(
    rods: &[HairRod],
    start: &[HairRod],
    increment: &PositionIncrement,
    responses: &[StrandResponse],
    radius: f64,
) {
    let Some(path) = std::env::var_os("VOXY_HAIR_ROOT_MOTION_FAILURE_EXPORT") else {
        return;
    };
    let bytes = motion_failure_bytes(rods, start, increment, responses, radius);
    match std::fs::write(&path, &bytes) {
        Ok(()) => eprintln!(
            "HAIR ROOT MOTION FAILURE EXPORT {} rods={} bytes={}",
            std::path::Path::new(&path).display(),
            rods.len(),
            bytes.len()
        ),
        Err(error) => eprintln!("HAIR ROOT MOTION FAILURE EXPORT ERROR {error}"),
    }
}

fn motion_failure_bytes(
    rods: &[HairRod],
    start: &[HairRod],
    increment: &PositionIncrement,
    responses: &[StrandResponse],
    radius: f64,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VJR1");
    bytes.extend_from_slice(&(rods.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&radius.to_le_bytes());
    for (r, rod) in rods.iter().enumerate() {
        bytes.extend_from_slice(&(rod.x.len() as u32).to_le_bytes());
        for points in [
            &start[r].x,
            &rod.x,
            &increment.linear[r],
            &increment.angular[r],
        ] {
            for point in points {
                for value in point {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
    }
    bytes.extend_from_slice(&(responses.len() as u32).to_le_bytes());
    // Only rod connectivity enters component admission; geometry and full
    // free/angular candidate increments are captured above without rounding.
    for response in responses {
        bytes.extend_from_slice(&(response.a.0 as u32).to_le_bytes());
        bytes.extend_from_slice(&(response.b.0 as u32).to_le_bytes());
    }
    bytes
}
// Keep the actual input separate from the terminal constraint groups. Feeding
// generated cuts back as initial contacts changes both the solve and its clock.
#[derive(serde::Serialize, serde::Deserialize)]
struct SweepInput {
    contact_only: bool,
    external_solver: bool,
    approaching: Vec<StrandResponse>,
}

// VJR1 alone reconstructs rest lengths from current geometry. Preserve native
// rod state alongside it so elastic and angular admission can be replayed.
#[expect(
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn save_swept_failure_state(
    directory: &std::path::Path,
    rods: &[HairRod],
    previous: &[HairRod],
    increment: &PositionIncrement,
    groups: &[StrandResponse],
    dt: f64,
    radius: f64,
    refinement_count: usize,
    constraints: usize,
    cuts: usize,
    input: &SweepInput,
    admission: &Result<Vec<f64>, &'static str>,
) -> std::io::Result<()> {
    std::fs::create_dir(directory)?;
    crate::hair::contact_replay::save(
        &directory.join("current.vhr"),
        rods,
        &[],
        dt,
        radius,
        true,
        0.,
        false,
    )?;
    crate::hair::contact_replay::save(
        &directory.join("previous.vhr"),
        previous,
        &[],
        dt,
        radius,
        true,
        0.,
        false,
    )?;
    std::fs::write(
        directory.join("motion.vjr"),
        motion_failure_bytes(rods, previous, increment, groups, radius),
    )?;
    let contacts: Vec<_> = rods.iter().map(|rod| rod.contacts.as_slice()).collect();
    let mut writer =
        std::io::BufWriter::new(std::fs::File::create(directory.join("contacts.json"))?);
    serde_json::to_writer(&mut writer, &contacts)?;
    std::io::Write::flush(&mut writer)?;
    let mut writer = std::io::BufWriter::new(std::fs::File::create(
        directory.join("strand-responses.json"),
    )?);
    serde_json::to_writer(&mut writer, groups)?;
    std::io::Write::flush(&mut writer)?;
    std::fs::write(
        directory.join("sweep-input.json"),
        serde_json::to_vec(input)?,
    )?;
    let contact_only = input.contact_only;
    let elastic = admission
        .as_ref()
        .map(|scales| elastic_motion_limited(rods, increment, scales));
    let trust = trust_components(rods, increment, groups).map(|(_, scales)| scales);
    // Written last: its presence means the companion files completed.
    std::fs::write(
        directory.join("summary.txt"),
        format!(
            "scope=failed swept refinement; not admitted pose or complete mesh state\nframe={:?}\nrefinements={refinement_count} constraints={constraints} cuts={cuts} contact_only={contact_only}\nadmission={admission:?}\nelastic_limited={elastic:?}\nangular_trust={trust:?}\n",
            crate::hair::phase_diagnostics::observation_frame()
        ),
    )
}
#[expect(
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn export_swept_failure_state(
    rods: &[HairRod],
    previous: &[HairRod],
    increment: &PositionIncrement,
    groups: &[StrandResponse],
    dt: f64,
    radius: f64,
    refinement_count: usize,
    constraints: usize,
    cuts: usize,
    contact_only: bool,
    external_solver: bool,
    approaching: &[StrandResponse],
    admission: &Result<Vec<f64>, &'static str>,
) {
    let root = std::env::var_os("VOXY_HAIR_SWEEP_FAILURE_STATE_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("VOXY_HAIR_FAILED_ISLAND_CONTEXT")
                .map(|p| std::path::PathBuf::from(p).join("swept-motion"))
        });
    let Some(root) = root else {
        return;
    };
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let directory = root.join(format!(
        "{}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let result = std::fs::create_dir_all(&root).and_then(|()| {
        save_swept_failure_state(
            &directory,
            rods,
            previous,
            increment,
            groups,
            dt,
            radius,
            refinement_count,
            constraints,
            cuts,
            &SweepInput {
                contact_only,
                external_solver,
                approaching: approaching.to_vec(),
            },
            admission,
        )
    });
    match result {
        Ok(()) => eprintln!("HAIR SWEPT FAILURE STATE {}", directory.display()),
        Err(error) => eprintln!("HAIR SWEPT FAILURE STATE ERROR {error}"),
    }
}

fn trim(mut motion: CapsuleMotion) -> CapsuleMotion {
    motion.start[0] = add(
        motion.start[0],
        mul(sub(motion.start[1], motion.start[0]), 0.2),
    );
    motion.end[0] = add(motion.end[0], mul(sub(motion.end[1], motion.end[0]), 0.2));
    motion
}
fn pair_fraction(
    a: CapsuleMotion,
    b: CapsuleMotion,
    options: CapsuleSweepOptions,
) -> Result<f64, &'static str> {
    pair_fraction_with_plane_probe::<true>(a, b, options)
}
fn pair_fraction_with_plane_probe<const PROBE: bool>(
    a: CapsuleMotion,
    b: CapsuleMotion,
    options: CapsuleSweepOptions,
) -> Result<f64, &'static str> {
    // A successful one-node prefix is exactly the existing full interval-plane
    // certificate. Unknown/numeric refusal preserves the original fallback.
    let plane_probe = || PROBE && matches!(interval_planes_clear(a, b, 1), Ok(true));
    let (outcome, certificate) =
        crate::hair::contact::continuous::sweep_capsules_selective(a, b, options, || {
            plane_probe() || line_certificate::clear(a, b, 512)
        })?;
    if outcome == CapsuleSweep::Clear {
        return Ok(1.);
    }
    // A failed certificate belongs to this exact immutable pair and must not
    // be evaluated again after resuming conservative advancement.
    if (certificate.is_none() && (plane_probe() || line_certificate::clear(a, b, 512)))
        || interval_planes_clear(a, b, 32768)?
    {
        return Ok(1.);
    }
    match outcome {
        CapsuleSweep::Approach { fraction, .. } | CapsuleSweep::IterationLimit { fraction, .. }
            if fraction > 0. =>
        {
            Ok(fraction)
        }
        _ => initial_support_fraction(a, b),
    }
}

#[cfg(test)]
fn pair_fraction_reference(
    a: CapsuleMotion,
    b: CapsuleMotion,
    options: CapsuleSweepOptions,
) -> Result<f64, &'static str> {
    let outcome = sweep_capsules(a, b, options)?;
    if outcome == CapsuleSweep::Clear {
        return Ok(1.);
    }
    // One initial plane can reject safe rotating near-contact trajectories.
    // A union of certified intervals may prove the complete path instead.
    if line_certificate::clear(a, b, 512) || interval_planes_clear(a, b, 32768)? {
        return Ok(1.);
    }
    match outcome {
        CapsuleSweep::Approach { fraction, .. } | CapsuleSweep::IterationLimit { fraction, .. }
            if fraction > 0. =>
        {
            Ok(fraction)
        }
        _ => initial_support_fraction(a, b),
    }
}
fn interval_planes_clear(
    a: CapsuleMotion,
    b: CapsuleMotion,
    budget: usize,
) -> Result<bool, &'static str> {
    let scale = a
        .start
        .iter()
        .chain(&a.end)
        .chain(&b.start)
        .chain(&b.end)
        .flatten()
        .map(|v| v.abs())
        .fold(a.radius + b.radius, f64::max);
    let margin = 512. * f64::EPSILON * scale;
    if margin >= 1e-10 {
        return Err("interval contact precision requires recentering");
    }
    let at = |m: CapsuleMotion, t: f64| {
        std::array::from_fn::<_, 2, _>(|p| add(m.start[p], mul(sub(m.end[p], m.start[p]), t)))
    };
    // Keep the first interval inline: a complete one-plane proof needs no
    // allocation. Allocate deferred branches only when subdivision is needed.
    let mut first = Some((0f64, 1f64));
    let mut stack = Vec::new();
    let mut visited = 0;
    while let Some((lo, hi)) = first.take().or_else(|| stack.pop()) {
        visited += 1;
        if visited > budget {
            return Ok(false);
        }
        let mid = (lo + hi) * 0.5;
        let aa = at(a, mid);
        let bb = at(b, mid);
        let (_, _, p, q) = super::super::segment_pair(aa[0], aa[1], bb[0], bb[1]);
        let delta = sub(p, q);
        let distance = len(delta);
        if !distance.is_finite() {
            return Err("interval contact geometry overflow");
        }
        if distance < a.radius + b.radius - 1e-10 {
            return Ok(false);
        }
        if distance <= 0. {
            return Ok(false);
        }
        let normal = mul(delta, 1. / distance);
        let norm_upper = len(normal) * (1. + 8. * f64::EPSILON);
        let threshold = (a.radius + b.radius - 1e-10 + margin) * norm_upper;
        let certified = [lo, hi].iter().all(|&time| {
            let aa = at(a, time);
            let bb = at(b, time);
            aa.iter()
                .all(|p| bb.iter().all(|q| dot(sub(*p, *q), normal) >= threshold))
        });
        if certified {
            continue;
        }
        if mid <= lo || mid >= hi {
            return Ok(false);
        }
        if visited == budget {
            return Ok(false);
        }
        // Each endpoint pair projection is affine in time; passing at both
        // ends bounds every barycentric capsule point throughout this interval.
        stack.push((mid, hi));
        stack.push((lo, mid));
    }
    Ok(true)
}
fn initial_support_fraction(a: CapsuleMotion, b: CapsuleMotion) -> Result<f64, &'static str> {
    let (_, _, p, q) = super::super::segment_pair(a.start[0], a.start[1], b.start[0], b.start[1]);
    let delta = sub(p, q);
    let distance = len(delta);
    if distance - a.radius - b.radius < -1e-10 {
        eprintln!(
            "HAIR SWEPT INITIAL PENETRATION gap_m={} start_a={:?} start_b={:?}",
            distance - a.radius - b.radius,
            a.start,
            b.start
        );
        return Err("swept strand motion starts in penetration");
    }
    if distance <= 0. {
        return Err("swept strand initial contact has no separating normal");
    }
    let normal = mul(delta, 1. / distance);
    let scale = a
        .start
        .iter()
        .chain(&a.end)
        .chain(&b.start)
        .chain(&b.end)
        .flatten()
        .map(|v| v.abs())
        .fold(a.radius + b.radius, f64::max);
    let threshold = a.radius + b.radius - 1e-10 + 64. * f64::EPSILON * scale;
    // This plane bounds every convex barycentric point for the complete
    // linear prefix, rather than testing only the closest point at its end.
    let mut fraction = 1f64;
    for i in 0..2 {
        for j in 0..2 {
            let start = dot(sub(a.start[i], b.start[j]), normal);
            let end = dot(sub(a.end[i], b.end[j]), normal);
            if start < threshold {
                return Err("initial strand separating plane cannot certify motion");
            }
            if end < threshold {
                fraction = fraction.min((start - threshold) / (start - end));
            }
        }
    }
    Ok(fraction)
}

fn elastic_motion_limited(
    rods: &[HairRod],
    increment: &PositionIncrement,
    scales: &[f64],
) -> Result<bool, &'static str> {
    for (r, rod) in rods.iter().enumerate() {
        if scales[r] >= 1. {
            continue;
        }
        for (i, &rest) in rod.lengths.iter().enumerate() {
            let a = add(rod.x[i], mul(increment.linear[r][i], scales[r]));
            let b = add(rod.x[i + 1], mul(increment.linear[r][i + 1], scales[r]));
            let strain = len(sub(b, a)) / rest - 1.;
            if !strain.is_finite() {
                return Err("swept elastic candidate overflow");
            }
            if strain.abs() > 0.05 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn contact_motion_limited(
    rods: &[HairRod],
    increment: &PositionIncrement,
    scales: &[f64],
    groups: &[StrandResponse],
) -> Result<bool, &'static str> {
    if elastic_motion_limited(rods, increment, scales)? {
        return Ok(true);
    }
    let (_, trust) = trust_components(rods, increment, groups)?;
    // A collision prefix is not the end of the implicit solve. Activate the
    // blocking space-time witness even when its capped pose has little strain;
    // otherwise every later iteration stops at the same activation band.
    Ok(scales
        .iter()
        .zip(trust)
        .any(|(scale, trust)| *scale < trust))
}

// Optional per-owner observation separates the free solve, contact projection
// and swept admission hidden behind the outer "structural" phase label.
fn trace_increment(
    phase: &str,
    refinement: usize,
    rods: &[HairRod],
    increment: &PositionIncrement,
    scales: Option<&[f64]>,
) {
    let Some(index) = std::env::var("VOXY_HAIR_SWEPT_INCREMENT_TRACE_ROD")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
    else {
        return;
    };
    let (Some(rod), Some(linear), Some(angular)) = (
        rods.get(index),
        increment.linear.get(index),
        increment.angular.get(index),
    ) else {
        return;
    };
    let scale = scales.and_then(|values| values.get(index)).copied();
    eprintln!(
        "HAIR SWEPT INCREMENT phase={phase} refinement={refinement} rod={index} scale={scale:?} positions={:?} orientations={:?} linear={linear:?} angular={angular:?}",
        rod.x, rod.q
    );
}

pub(in crate::hair) fn advance(
    rods: &mut [HairRod],
    dt: f64,
    radius: f64,
    solver: Option<&mut dyn crate::hair::HairLinearSolver>,
    history: &mut Vec<StrandResponse>,
    start: Option<&[HairRod]>,
) -> Result<f64, &'static str> {
    advance_mode(rods, dt, radius, solver, history, start, false, &[])
}
// Contact-only corrections share the same swept proof and active-set owner,
// while structural advance retains unconstrained elastic motion for all rods.
#[allow(
    dead_code,
    reason = "contact-only advance of the swept path, kept for the in-progress solver"
)]
pub(in crate::hair) fn advance_contacts(
    rods: &mut [HairRod],
    dt: f64,
    radius: f64,
    solver: Option<&mut dyn crate::hair::HairLinearSolver>,
    history: &mut Vec<StrandResponse>,
    start: Option<&[HairRod]>,
) -> Result<f64, &'static str> {
    advance_mode(rods, dt, radius, solver, history, start, true, &[])
}
pub(in crate::hair) fn advance_contacts_with_pairs(
    rods: &mut [HairRod],
    dt: f64,
    radius: f64,
    solver: Option<&mut dyn crate::hair::HairLinearSolver>,
    history: &mut Vec<StrandResponse>,
    start: Option<&[HairRod]>,
    pairs: &[StrandResponse],
) -> Result<f64, &'static str> {
    advance_mode(rods, dt, radius, solver, history, start, true, pairs)
}
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn advance_mode(
    rods: &mut [HairRod],
    dt: f64,
    radius: f64,
    mut solver: Option<&mut dyn crate::hair::HairLinearSolver>,
    history: &mut Vec<StrandResponse>,
    start: Option<&[HairRod]>,
    contact_only: bool,
    approaching: &[StrandResponse],
) -> Result<f64, &'static str> {
    let trace_refinement = std::env::var_os("VOXY_HAIR_SWEEP_REFINEMENT_TRACE").is_some();
    let profile_started = trace_refinement.then(std::time::Instant::now);
    let mut responses = super::super::refresh_strand_responses(rods, radius, &[]);
    if !contact_only && let Some(previous) = start {
        swept_constraints::orient_staged_root_contacts(rods, previous, &mut responses, radius);
    }
    for pair in approaching {
        if !responses
            .iter()
            .any(|old| old.a == pair.a && old.b == pair.b && old.normal == pair.normal)
        {
            let mut pair = pair.clone();
            pair.impulse = 0.;
            responses.push(pair);
        }
    }
    let (mut constraints, aliases) = position_constraints(rods, &responses, radius)?;
    let native_step = if contact_only
        || solver
            .as_ref()
            .is_none_or(|backend| backend.joint_contact_coordinates_enabled())
    {
        Some(NativeNewtonStep::new(rods, dt, 1e-14)?)
    } else {
        None
    };
    if let Some(step) = &native_step {
        trace_increment("free", 0, rods, &step.free, None);
    }
    let initial_setup_ms = profile_started.map(|started| started.elapsed().as_secs_f64() * 1000.);
    let mut increment = if let Some(backend) = solver.as_mut() {
        if let Some(step) = &native_step {
            if contact_only {
                step.project_contacts_with_solver(&mut constraints, 1e-14, Some(&mut **backend))?
            } else {
                step.project_with_solver(&mut constraints, 1e-14, Some(&mut **backend))?
            }
        } else {
            constrained_newton_increment(&mut constraints, rods, dt, Some(&mut **backend), 1e-14)?
        }
    } else {
        if contact_only {
            native_step.as_ref().unwrap().project_contacts_with_solver(
                &mut constraints,
                1e-14,
                None,
            )?
        } else {
            native_step
                .as_ref()
                .unwrap()
                .project(&mut constraints, 1e-14)?
        }
    };
    trace_increment("projected", 0, rods, &increment, None);
    let initial_projection_ms = profile_started
        .map(|started| started.elapsed().as_secs_f64() * 1000. - initial_setup_ms.unwrap());
    let mut groups = responses.clone();
    let mut cuts = Vec::new();
    let mut admission = if let Some(previous) = start {
        component_scales_from(rods, previous, &increment, &groups, radius)
    } else {
        component_scales(rods, &increment, &groups, radius)
    };
    let initial_admission_ms = profile_started.map(|started| {
        started.elapsed().as_secs_f64() * 1000.
            - initial_setup_ms.unwrap()
            - initial_projection_ms.unwrap()
    });
    let mut refinement_count = 0;
    let mut origin_admitted = None;
    let mut refinement_witness_ms = 0.;
    let mut refinement_projection_ms = 0.;
    let mut refinement_admission_ms = 0.;
    {
        let previous = start.unwrap_or(rods);
        for _ in 0..32 {
            let limited = match &admission {
                Ok(scales) => contact_motion_limited(rods, &increment, scales, &groups)?,
                Err(_) => false,
            };
            if !limited
                && !matches!(
                    &admission,
                    Err("swept strand component admission did not converge"
                        | "swept strand components have no admissible progress"
                        | "swept strand motion has no admissible progress")
                )
            {
                break;
            }
            let witness_started = profile_started.map(|_| std::time::Instant::now());
            let admitted = *origin_admitted.get_or_insert_with(|| {
                swept_constraints::origin_path_admitted(rods, previous, radius)
            });
            let activated = swept_constraints::activate_from_origin(
                &mut constraints,
                rods,
                previous,
                &increment,
                &mut groups,
                &responses,
                &mut cuts,
                radius,
                None,
                admitted,
            )?;
            if let Some(started) = witness_started {
                refinement_witness_ms += started.elapsed().as_secs_f64() * 1000.;
            }
            if !activated {
                if limited {
                    export_motion_failure(rods, previous, &increment, &groups, radius);
                    if profile_started.is_some() {
                        eprintln!(
                            "HAIR SWEPT WITNESS STALLED cuts={} constraints={} groups={}",
                            cuts.len(),
                            constraints.len(),
                            groups.len()
                        );
                    }
                }
                break;
            }
            refinement_count += 1;
            let projection_started = profile_started.map(|_| std::time::Instant::now());
            // Each projection starts from the free Newton solution. Old dual
            // reactions must not remain without their corresponding primal load.
            for constraint in &mut constraints {
                constraint.multiplier = 0.;
            }
            increment = if let Some(backend) = solver.as_mut() {
                if let Some(step) = &native_step {
                    if contact_only {
                        step.project_contacts_with_solver(
                            &mut constraints,
                            1e-14,
                            Some(&mut **backend),
                        )?
                    } else {
                        step.project_with_solver(&mut constraints, 1e-14, Some(&mut **backend))?
                    }
                } else {
                    constrained_newton_increment(
                        &mut constraints,
                        rods,
                        dt,
                        Some(&mut **backend),
                        1e-14,
                    )?
                }
            } else {
                if contact_only {
                    native_step.as_ref().unwrap().project_contacts_with_solver(
                        &mut constraints,
                        1e-14,
                        None,
                    )?
                } else {
                    native_step
                        .as_ref()
                        .unwrap()
                        .project(&mut constraints, 1e-14)?
                }
            };
            if let Some(started) = projection_started {
                refinement_projection_ms += started.elapsed().as_secs_f64() * 1000.;
            }
            trace_increment("projected", refinement_count, rods, &increment, None);
            let admission_started = profile_started.map(|_| std::time::Instant::now());
            admission = component_scales_from(rods, previous, &increment, &groups, radius);
            if let Some(started) = admission_started {
                refinement_admission_ms += started.elapsed().as_secs_f64() * 1000.;
            }
            if trace_refinement {
                let status = match &admission {
                    Ok(scales) => format!("fraction={}", scales.iter().copied().fold(1., f64::min)),
                    Err(error) => format!("error={error}"),
                };
                eprintln!(
                    "HAIR SWEPT REFINEMENT count={refinement_count} cuts={} constraints={} {status}",
                    cuts.len(),
                    constraints.len()
                );
            }
        }
    }
    let exhausted = refinement_count == 32
        && match &admission {
            Ok(scales) => contact_motion_limited(rods, &increment, scales, &groups)?,
            Err(_) => true,
        };
    if let Some(started) = profile_started {
        let minimum_scale = admission.as_ref().map_or_else(
            |_| "none".to_owned(),
            |v| v.iter().copied().fold(1., f64::min).to_string(),
        );
        let status = if exhausted {
            "exhausted"
        } else if admission.is_err() {
            "rejected"
        } else {
            "completed"
        };
        eprintln!(
            "HAIR SWEPT SOLVE PROFILE elapsed_ms={} initial_setup_ms={} initial_projection_ms={} initial_admission_ms={} refinements={refinement_count} cuts={} constraints={} groups={} minimum_scale={minimum_scale} dt={dt} contact_only={contact_only} status={status}",
            started.elapsed().as_secs_f64() * 1000.,
            initial_setup_ms.unwrap(),
            initial_projection_ms.unwrap(),
            initial_admission_ms.unwrap(),
            cuts.len(),
            constraints.len(),
            groups.len(),
        );
        eprintln!(
            "HAIR SWEPT REFINEMENT PROFILE witness_ms={refinement_witness_ms} projection_ms={refinement_projection_ms} admission_ms={refinement_admission_ms}"
        );
    }
    if exhausted {
        if let Some(frame) = crate::hair::phase_diagnostics::observation_frame() {
            let minimum_fraction = admission
                .as_ref()
                .ok()
                .map(|scales| scales.iter().copied().fold(1., f64::min));
            eprintln!(
                "HAIR SWEPT BUDGET frame={frame} dt={dt} cuts={} constraints={} minimum_fraction={minimum_fraction:?} error={:?}",
                cuts.len(),
                constraints.len(),
                admission.as_ref().err()
            );
        }
        export_motion_failure(rods, start.unwrap_or(rods), &increment, &groups, radius);
        export_swept_failure_state(
            rods,
            start.unwrap_or(rods),
            &increment,
            &groups,
            dt,
            radius,
            refinement_count,
            constraints.len(),
            cuts.len(),
            contact_only,
            solver.is_some(),
            approaching,
            &admission,
        );
        return Err("swept contact refinement budget exhausted");
    }
    let scales = admission?;
    trace_increment(
        "admitted",
        refinement_count,
        rods,
        &increment,
        Some(&scales),
    );
    drop(native_step);
    if profile_started.is_some() {
        let (_, trust) = trust_components(rods, &increment, &groups)?;
        let collision_limited = scales
            .iter()
            .zip(&trust)
            .any(|(scale, limit)| scale < limit);
        let elastic_limited = elastic_motion_limited(rods, &increment, &scales)?;
        let maximum_free_translation = increment
            .linear
            .iter()
            .flatten()
            .map(|value| len(*value))
            .fold(0., f64::max);
        let maximum_accepted_translation = increment
            .linear
            .iter()
            .zip(&scales)
            .flat_map(|(values, scale)| values.iter().map(move |value| len(*value) * scale))
            .fold(0., f64::max);
        eprintln!(
            "HAIR SWEPT COMPLETION collision_limited={collision_limited} elastic_limited={elastic_limited} minimum_trust={} maximum_free_translation_m={maximum_free_translation} maximum_accepted_translation_m={maximum_accepted_translation}",
            trust.iter().copied().fold(1., f64::min)
        );
    }
    // Everything has been checked before publishing any pose. The enclosing
    // HairSystem transaction still owns nonlinear mesh/contact admission.
    for (r, rod) in rods.iter_mut().enumerate() {
        for p in 1..rod.x.len() {
            rod.x[p] = add(rod.x[p], mul(increment.linear[r][p], scales[r]));
            if p < rod.q.len() {
                apply(&mut rod.q[p], mul(increment.angular[r][p], scales[r]));
            }
        }
    }
    let mut multiplicity = vec![0usize; constraints.len()];
    for index in aliases.iter().flatten() {
        multiplicity[*index] += 1;
    }
    for (response, index) in responses.iter_mut().zip(aliases) {
        response.impulse = index.map_or(0., |index| {
            constraints[index].multiplier * scales[response.a.0] / multiplicity[index] as f64
        });
    }
    history.extend(responses);
    Ok(scales.into_iter().fold(1., f64::min))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hair::{HairLinearSolver, HairLinearSystem, HairMaterial, HairSystem, RootPose};
    fn restore_captured_contacts(
        directory: &std::path::Path,
        rods: &mut [HairRod],
    ) -> std::io::Result<bool> {
        let file = match std::fs::File::open(directory.join("contacts.json")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        let contacts: Vec<Vec<crate::hair::RodContact>> =
            serde_json::from_reader(std::io::BufReader::new(file))?;
        if contacts.len() != rods.len() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "contact capture guide count mismatch",
            ));
        }
        for (rod, contacts) in rods.iter_mut().zip(contacts) {
            rod.contacts = contacts;
        }
        Ok(true)
    }

    fn assert_sweep_companions(root: &std::path::Path) {
        let input: SweepInput =
            serde_json::from_slice(&std::fs::read(root.join("sweep-input.json")).unwrap()).unwrap();
        assert!(!input.contact_only && !input.external_solver);
        assert_eq!(input.approaching.len(), 1);
        assert_eq!(input.approaching[0].a, (0, 0, 0.375));
        assert_eq!(
            std::fs::read(root.join("strand-responses.json")).unwrap(),
            b"[]"
        );
        assert!(root.join("summary.txt").exists());
    }

    #[test]
    fn swept_failure_state_preserves_original_rest_and_elastic_admission() {
        let previous = HairRod::new(
            vec![[0., 0., 0.], [0., 0.01, 0.], [0., 0.02, 0.], [0., 0.03, 0.]],
            HairMaterial::default(),
        )
        .unwrap();
        let mut rod = previous.clone();
        for p in &mut rod.x {
            p[1] *= 1.1;
        }
        rod.velocity[1] = [1., 2., 3.];
        rod.omega[1] = [0.1, 0.2, 0.3];
        apply(&mut rod.q[1], [0., 0.1, 0.]);
        rod.contacts.push(crate::hair::RodContact {
            segment: 1,
            fraction: 0.25,
            normal: [1., 0., 0.],
            target: [0.001, 0.014, 0.],
            source: ContactSource::Mesh(0),
            surface_velocity: [0.001, 0., 0.],
            metric_scale: 0.125,
            trajectory_time: Some(0.125),
        });
        let rods = vec![rod];
        let increment = PositionIncrement {
            linear: vec![vec![[0.; 3]; 4]],
            angular: vec![vec![[0.; 3]; 3]],
        };
        let root = std::env::temp_dir().join(format!(
            "voxy-sweep-state-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        save_swept_failure_state(
            &root,
            &rods,
            &[previous],
            &increment,
            &[],
            1. / 120.,
            80e-6,
            32,
            7,
            4,
            &SweepInput {
                contact_only: false,
                external_solver: false,
                approaching: vec![StrandResponse {
                    a: (0, 0, 0.375),
                    b: (0, 2, 0.25),
                    normal: [1., 0., 0.],
                    impulse: 0.,
                }],
            },
            &Ok(vec![0.5]),
        )
        .unwrap();
        let (dt, radius, _, _, mut loaded, meshes, _) =
            crate::hair::contact_replay::tests::read_replay(root.join("current.vhr"));
        assert!(restore_captured_contacts(&root, &mut loaded).unwrap());
        assert_eq!(
            format!("{:?}", loaded[0].contacts),
            format!("{:?}", rods[0].contacts)
        );
        assert_eq!(dt, 1. / 120.);
        assert_eq!(radius, 80e-6);
        assert!(meshes.is_empty());
        for (a, b) in [
            (&rods[0].rest_x, &loaded[0].rest_x),
            (&rods[0].x, &loaded[0].x),
            (&rods[0].velocity, &loaded[0].velocity),
            (&rods[0].omega, &loaded[0].omega),
        ] {
            assert_eq!(
                a.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>()
            );
        }
        assert_eq!(rods[0].q, loaded[0].q);
        assert_eq!(rods[0].lengths, loaded[0].lengths);
        assert!(elastic_motion_limited(&rods, &increment, &[0.5]).unwrap());
        assert!(elastic_motion_limited(&loaded, &increment, &[0.5]).unwrap());
        let legacy = HairRod::new(rods[0].x.clone(), HairMaterial::default()).unwrap();
        assert!(!elastic_motion_limited(&[legacy], &increment, &[0.5]).unwrap());
        assert_eq!(
            &std::fs::read(root.join("motion.vjr")).unwrap()[..4],
            b"VJR1"
        );
        assert_sweep_companions(&root);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn safe_newton_segments_do_not_certify_the_chord_of_one_physical_interval() {
        let a = HairRod::new(
            vec![
                [-0.001, -0.001, 0.],
                [-0.001, -0.001, 0.1],
                [-0.001, -0.001, 0.2],
            ],
            HairMaterial::default(),
        )
        .unwrap();
        let b = HairRod::new(
            vec![[0., 0., 0.1], [0., 0., 0.16], [0., 0., 0.2]],
            HairMaterial::default(),
        )
        .unwrap();
        let start = vec![a, b];
        let mut waypoint = start.clone();
        for p in &mut waypoint[0].x[1..] {
            p[1] = 0.001;
        }
        let mut end: Vec<_> = waypoint.iter().map(|r| r.x.clone()).collect();
        for p in &mut end[0][1..] {
            p[0] = 0.001;
        }
        let middle: Vec<_> = waypoint.iter().map(|r| r.x.clone()).collect();
        assert_eq!(strand_fraction(&start, &middle, 40e-6).unwrap(), 1.);
        assert_eq!(strand_fraction(&waypoint, &end, 40e-6).unwrap(), 1.);
        assert!(
            strand_fraction(&start, &end, 40e-6).unwrap() < 1.,
            "iteration paths cannot replace the physical clock"
        );
        let increment = PositionIncrement {
            linear: waypoint
                .iter()
                .zip(&end)
                .map(|(r, end)| r.x.iter().zip(end).map(|(a, b)| sub(*b, *a)).collect())
                .collect(),
            angular: waypoint.iter().map(|r| vec![[0.; 3]; r.q.len()]).collect(),
        };
        assert!(
            component_scales(&waypoint, &increment, &[], 40e-6)
                .unwrap()
                .iter()
                .all(|s| *s == 1.)
        );
        let scales = component_scales_from(&waypoint, &start, &increment, &[], 40e-6).unwrap();
        assert!(scales.iter().any(|s| *s < 1.));
        assert_eq!(
            strand_fraction(&start, &scaled_end(&waypoint, &increment, &scales), 40e-6).unwrap(),
            1.
        );
    }
    #[test]
    fn collision_limited_low_strain_step_activates_reactions_before_publication() {
        let radius = 40e-6;
        let mut rods: Vec<_> = [-0.5e-3, 0.5e-3]
            .into_iter()
            .map(|x| {
                HairRod::new(
                    vec![[x, 0., 0.], [x, 0., 0.1], [x, 0., 0.2]],
                    HairMaterial::default(),
                )
                .unwrap()
            })
            .collect();
        for (r, rod) in rods.iter_mut().enumerate() {
            for p in &mut rod.predicted_x[1..] {
                p[0] += if r == 0 { 0.55e-3 } else { -0.55e-3 };
            }
        }
        let start = rods.clone();
        let free = constrained_newton_increment(&mut [], &rods, 1. / 240., None, 1e-14).unwrap();
        let scales = component_scales(&rods, &free, &[], radius).unwrap();
        assert!(
            scales.iter().any(|scale| *scale < 1.),
            "fixture must expose an unseen closing pair"
        );
        assert!(
            !elastic_motion_limited(&rods, &free, &scales).unwrap(),
            "the old strain-only refinement rule misses this case"
        );
        let mut history = Vec::new();
        assert_eq!(
            advance(&mut rods, 1. / 240., radius, None, &mut history, None).unwrap(),
            1.,
            "a collision prefix is not a solved contact step"
        );
        let end: Vec<_> = rods.iter().map(|rod| rod.x.clone()).collect();
        assert_eq!(strand_fraction(&start, &end, radius).unwrap(), 1.);
        let pairs = crate::hair::contact::refresh_strand_responses(&mut rods, radius, &[]);
        assert!(crate::hair::contact::strand_geometry_admitted(&rods, &pairs, radius).unwrap());
        for (rod, old) in rods.iter().zip(&start) {
            assert_eq!(rod.x[0], old.x[0]);
            assert!((rod.x[2][0] - old.x[2][0]).abs() > 0.3e-3);
        }
    }
    fn rod(x: f64) -> HairRod {
        HairRod::new(
            vec![[x, 0., 0.], [x, 0.01, 0.], [x, 0.02, 0.]],
            HairMaterial::default(),
        )
        .unwrap()
    }
    #[test]
    fn backtrack_checks_new_neighbors_and_matches_fresh_ordered_limits() {
        let rods = vec![rod(0.), rod(0.001), rod(-0.001), rod(1.), rod(1.001)];
        let mut increment = increment_for(&rods);
        for (r, dx) in [0.01, 0.006, 0.006, 0.01, 0.01].into_iter().enumerate() {
            for p in 1..3 {
                increment.linear[r][p][0] = dx;
            }
        }
        let radius = 40e-6;
        let reference = scaled_end(&rods, &increment, &[1.; 5]);
        let mut cache = StrandLimitCache::default();
        let initial = strand_limits_cached(&rods, &reference, radius, Some(&mut cache)).unwrap();
        assert!(!initial.is_empty() && initial.iter().all(|&(a, b, _)| a < 2 && b < 2));
        let mut new_neighbor = false;
        for scale in [0.5, 0.25, 0.125, 0.0625] {
            let end = scaled_end(&rods, &increment, &[scale, scale, 1., 1., 1.]);
            let all = strand_limits(&rods, &end, radius).unwrap();
            new_neighbor |= all.iter().any(|&(a, b, _)| a == 2 || b == 2);
            for workers in [1, 4] {
                let limited = strand_limits_with_workers(
                    &rods,
                    &end,
                    radius,
                    Some(&mut cache),
                    Some(workers),
                    Some(&[true, true, false, false, false]),
                )
                .unwrap();
                assert_eq!(limited, all);
            }
        }
        assert!(new_neighbor);
    }

    #[test]
    fn checked_scale_search_merges_new_neighbors_and_preserves_independent_motion() {
        let rods = vec![rod(0.), rod(0.001), rod(-0.001), rod(1.)];
        let mut increment = increment_for(&rods);
        for (r, dx) in [0.01, 0.006, 0.006, 0.01].into_iter().enumerate() {
            for p in 1..3 {
                increment.linear[r][p][0] = dx;
            }
        }
        let original =
            strand_limits(&rods, &scaled_end(&rods, &increment, &[1.; 4]), 40e-6).unwrap();
        assert!(original.iter().any(|&(a, b, _)| a == 0 && b == 1));
        assert!(original.iter().all(|&(a, b, _)| a != 2 && b != 2));
        let parent: Vec<_> = (0..4).collect();
        let scales = checked_component_backtrack(
            &rods,
            &rods,
            &increment,
            40e-6,
            &parent,
            &[1.; 4],
            &original,
            &mut StrandLimitCache::default(),
        )
        .unwrap()
        .unwrap();
        assert!(
            scales[2] < 1.,
            "reducing the first pair introduces a moving neighbor"
        );
        assert_eq!(scales[3], 1., "disconnected guide retains its free motion");
        assert_eq!(
            strand_fraction(&rods, &scaled_end(&rods, &increment, &scales), 40e-6).unwrap(),
            1.
        );
        for (r, end) in scaled_end(&rods, &increment, &scales).iter().enumerate() {
            assert_eq!(end[0], rods[r].x[0]);
        }
    }
    #[test]
    fn reduced_free_motion_cannot_hide_prescribed_root_compression() {
        let mut rods = vec![rod(0.)];
        rods[0].x[0][1] += 0.002;
        let increment = PositionIncrement {
            linear: vec![vec![[0.; 3], [0., 0.002, 0.], [0., 0.002, 0.]]],
            angular: vec![vec![[0.; 3]; 2]],
        };
        assert!(elastic_motion_limited(&rods, &increment, &[0.001]).unwrap());
        assert!(!elastic_motion_limited(&rods, &increment, &[0.9]).unwrap());
        assert!(!elastic_motion_limited(&rods, &increment, &[1.]).unwrap());
        assert_eq!(increment.linear[0][0], [0.; 3]);
    }
    fn roots(system: &HairSystem) -> Vec<RootPose> {
        system
            .rods()
            .iter()
            .map(|rod| RootPose {
                position: rod.x[0],
                rotation: [0., 0., 0., 1.],
            })
            .collect()
    }
    fn increment_for(rods: &[HairRod]) -> PositionIncrement {
        PositionIncrement {
            linear: rods.iter().map(|r| vec![[0.; 3]; r.x.len()]).collect(),
            angular: rods.iter().map(|r| vec![[0.; 3]; r.q.len()]).collect(),
        }
    }
    fn scaled_end(rods: &[HairRod], increment: &PositionIncrement, scales: &[f64]) -> Vec<Vec<V>> {
        rods.iter()
            .enumerate()
            .map(|(r, rod)| {
                rod.x
                    .iter()
                    .enumerate()
                    .map(|(p, x)| add(*x, mul(increment.linear[r][p], scales[r])))
                    .collect()
            })
            .collect()
    }
    #[test]
    #[ignore = "requires a captured joint-root motion fixture"]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn captured_witness_sampling_matches_before_change_reference() {
        use std::io::Read;
        fn integer(reader: &mut std::io::Cursor<Vec<u8>>) -> usize {
            let mut b = [0; 4];
            reader.read_exact(&mut b).unwrap();
            u32::from_le_bytes(b) as usize
        }
        fn scalar(reader: &mut std::io::Cursor<Vec<u8>>) -> f64 {
            let mut b = [0; 8];
            reader.read_exact(&mut b).unwrap();
            let value = f64::from_le_bytes(b);
            assert!(value.is_finite());
            value
        }
        fn points(reader: &mut std::io::Cursor<Vec<u8>>, count: usize) -> Vec<V> {
            (0..count)
                .map(|_| std::array::from_fn(|_| scalar(reader)))
                .collect()
        }
        let path =
            std::env::var("VOXY_HAIR_ROOT_MOTION_FAILURE_FIXTURE").expect("root motion fixture");
        let mut reader = std::io::Cursor::new(std::fs::read(path).unwrap());
        let mut magic = [0; 4];
        reader.read_exact(&mut magic).unwrap();
        assert_eq!(&magic, b"VJR1");
        let count = integer(&mut reader);
        assert!((1..=8192).contains(&count));
        let radius = scalar(&mut reader);
        assert!(radius > 0.);
        let mut rods = Vec::new();
        let mut start = Vec::new();
        let mut increment = PositionIncrement {
            linear: Vec::new(),
            angular: Vec::new(),
        };
        for _ in 0..count {
            let n = integer(&mut reader);
            assert!((3..=1024).contains(&n));
            let previous = points(&mut reader, n);
            let current = points(&mut reader, n);
            let rod = HairRod::new(current, HairMaterial::default()).unwrap();
            let mut old = rod.clone();
            old.x = previous;
            rods.push(rod);
            start.push(old);
            increment.linear.push(points(&mut reader, n));
            increment.angular.push(points(&mut reader, n - 1));
        }
        let pairs = integer(&mut reader);
        assert!(pairs <= 1_000_000);
        let mut responses = Vec::new();
        for _ in 0..pairs {
            let a = integer(&mut reader);
            let b = integer(&mut reader);
            assert!(a < count && b < count);
            responses.push(StrandResponse {
                a: (a, 1, 0.),
                b: (b, 1, 0.),
                normal: [1., 0., 0.],
                impulse: 0.,
            });
        }
        assert_eq!(reader.position() as usize, reader.get_ref().len());
        let mut timings = Vec::new();
        for repeat in 0..3 {
            let run = |mode| {
                let mut groups = responses.clone();
                let base = Vec::new();
                let mut cuts = Vec::new();
                let mut constraints = Vec::new();
                let began = std::time::Instant::now();
                let changed = match mode {
                    0 => swept_constraints::activate_reference(
                        &mut constraints,
                        &rods,
                        &start,
                        &increment,
                        &mut groups,
                        &base,
                        &mut cuts,
                        radius,
                    ),
                    1 => swept_constraints::activate_with_workers(
                        &mut constraints,
                        &rods,
                        &start,
                        &increment,
                        &mut groups,
                        &base,
                        &mut cuts,
                        radius,
                        Some(1),
                    ),
                    2 => swept_constraints::activate_with_workers(
                        &mut constraints,
                        &rods,
                        &start,
                        &increment,
                        &mut groups,
                        &base,
                        &mut cuts,
                        radius,
                        Some(8),
                    ),
                    _ => swept_constraints::activate_with_workers(
                        &mut constraints,
                        &rods,
                        &start,
                        &increment,
                        &mut groups,
                        &base,
                        &mut cuts,
                        radius,
                        None,
                    ),
                }
                .unwrap();
                let seconds = began.elapsed().as_secs_f64();
                let signature: Vec<_> = constraints
                    .iter()
                    .map(|c| {
                        (
                            c.bound.to_bits(),
                            c.entries
                                .iter()
                                .map(|e| (e.rod, e.point, e.gradient.map(f64::to_bits)))
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect();
                let groups: Vec<_> = groups
                    .iter()
                    .map(|g| {
                        (
                            (g.a.0, g.a.1, g.a.2.to_bits()),
                            (g.b.0, g.b.1, g.b.2.to_bits()),
                            g.normal.map(f64::to_bits),
                            g.impulse.to_bits(),
                        )
                    })
                    .collect();
                (changed, (signature, groups), seconds)
            };
            let (old, new) = if repeat % 2 == 0 {
                (run(0), run(2))
            } else {
                let new = run(2);
                (run(0), new)
            };
            let serial = run(1);
            assert_eq!(old.0, new.0);
            assert_eq!(old.1, new.1);
            assert_eq!(serial.0, new.0);
            assert_eq!(serial.1, new.1);
            let production = run(3);
            assert_eq!(production.0, new.0);
            assert_eq!(production.1, new.1);
            timings.push((old.2, serial.2, new.2));
        }
        eprintln!(
            "full-groom witness original/current-serial/current-parallel seconds={timings:?}"
        );
    }
    #[test]
    fn parallel_pair_queries_preserve_order_and_first_rejection() {
        let pairs: Vec<_> = (0..4096).collect();
        let evaluate =
            |&id: &usize| Ok((id % 3 == 0).then_some((id, id + 1, (id as f64 + 1.) / 4097.)));
        let expected = ordered_query_results(&pairs, 1, evaluate).unwrap();
        for workers in [2, 4, 8] {
            assert_eq!(
                ordered_query_results(&pairs, workers, evaluate).unwrap(),
                expected
            );
            let rejected = ordered_query_results(&pairs, workers, |&id| {
                if id == 31 {
                    Err("first rejection")
                } else if id == 2048 {
                    Err("later rejection")
                } else {
                    evaluate(&id)
                }
            });
            assert_eq!(rejected, Err("first rejection"));
        }
    }
    #[test]
    #[ignore = "requires a captured joint-root motion fixture"]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn captured_joint_root_motion_admission() {
        use std::io::Read;
        fn integer(reader: &mut std::io::Cursor<Vec<u8>>) -> usize {
            let mut b = [0; 4];
            reader.read_exact(&mut b).unwrap();
            u32::from_le_bytes(b) as usize
        }
        fn scalar(reader: &mut std::io::Cursor<Vec<u8>>) -> f64 {
            let mut b = [0; 8];
            reader.read_exact(&mut b).unwrap();
            let value = f64::from_le_bytes(b);
            assert!(value.is_finite());
            value
        }
        fn points(reader: &mut std::io::Cursor<Vec<u8>>, count: usize) -> Vec<V> {
            (0..count)
                .map(|_| std::array::from_fn(|_| scalar(reader)))
                .collect()
        }
        let path =
            std::env::var("VOXY_HAIR_ROOT_MOTION_FAILURE_FIXTURE").expect("root motion fixture");
        let mut reader = std::io::Cursor::new(std::fs::read(&path).unwrap());
        let mut magic = [0; 4];
        reader.read_exact(&mut magic).unwrap();
        assert_eq!(&magic, b"VJR1");
        let count = integer(&mut reader);
        assert!((1..=8192).contains(&count));
        let radius = scalar(&mut reader);
        assert!(radius > 0.);
        let mut rods = Vec::new();
        let mut start = Vec::new();
        let mut increment = PositionIncrement {
            linear: Vec::new(),
            angular: Vec::new(),
        };
        for _ in 0..count {
            let n = integer(&mut reader);
            assert!((3..=1024).contains(&n));
            let previous = points(&mut reader, n);
            let current = points(&mut reader, n);
            let rod = HairRod::new(current, HairMaterial::default()).unwrap();
            let mut old = rod.clone();
            old.x = previous;
            rods.push(rod);
            start.push(old);
            increment.linear.push(points(&mut reader, n));
            increment.angular.push(points(&mut reader, n - 1));
        }
        let pairs = integer(&mut reader);
        assert!(pairs <= 1_000_000);
        let mut responses = Vec::new();
        for _ in 0..pairs {
            let a = integer(&mut reader);
            let b = integer(&mut reader);
            assert!(a < count && b < count);
            responses.push(StrandResponse {
                a: (a, 1, 0.),
                b: (b, 1, 0.),
                normal: [1., 0., 0.],
                impulse: 0.,
            });
        }
        assert_eq!(reader.position() as usize, reader.get_ref().len());
        let require_full =
            std::env::var("VOXY_HAIR_REPLAY_PROJECTION_TRACE").as_deref() == Ok("verify");
        if require_full || std::env::var_os("VOXY_HAIR_REPLAY_SWEPT_FAILURE").is_some() {
            let directory = std::path::Path::new(&path).parent().unwrap();
            let (dt, captured_radius, _, _, mut current, _, _) =
                crate::hair::contact_replay::tests::read_replay(directory.join("current.vhr"));
            let (old_dt, old_radius, _, _, previous, _, _) =
                crate::hair::contact_replay::tests::read_replay(directory.join("previous.vhr"));
            assert_eq!((dt, captured_radius), (old_dt, radius));
            assert_eq!(old_radius, radius);
            if require_full {
                for file in ["summary.txt", "strand-responses.json", "sweep-input.json"] {
                    assert!(
                        directory.join(file).is_file(),
                        "missing sweep companion {file}"
                    );
                }
            }
            assert_eq!(current.len(), rods.len());
            assert_eq!(previous.len(), start.len());
            assert!(current.iter().zip(&rods).all(|(a, b)| a.x == b.x));
            assert!(previous.iter().zip(&start).all(|(a, b)| a.x == b.x));
            match std::fs::File::open(directory.join("strand-responses.json")) {
                Ok(file) => {
                    responses = serde_json::from_reader(std::io::BufReader::new(file)).unwrap();
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("cannot read strand responses: {error}"),
            }
            let contacts_restored = restore_captured_contacts(directory, &mut current).unwrap();
            eprintln!("CAPTURED SWEPT CONTACTS restored={contacts_restored}");
            if std::env::var_os("VOXY_HAIR_REPLAY_PROJECTION_TRACE").is_some() {
                let input: SweepInput = match std::fs::read(directory.join("sweep-input.json")) {
                    Ok(bytes) => {
                        assert!(
                            contacts_restored,
                            "sweep input missing captured mesh contacts"
                        );
                        serde_json::from_slice(&bytes).unwrap()
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                        eprintln!("CAPTURED LEGACY approximate replay using terminal groups");
                        SweepInput {
                            contact_only: true,
                            external_solver: false,
                            approaching: responses.clone(),
                        }
                    }
                    Err(err) => panic!("cannot read sweep input: {err}"),
                };
                if input.external_solver {
                    assert!(
                        !require_full,
                        "native replay cannot validate an external solver"
                    );
                    eprintln!("CAPTURED EXTERNAL approximate replay using native solver");
                }
                // advance_mode logs its own free and projected increments. A
                // separate pre-projection would duplicate the expensive solve.
                trace_increment("replay_captured", 0, &current, &increment, None);
                let mut replay = current.clone();
                let result = advance_mode(
                    &mut replay,
                    dt,
                    radius,
                    None,
                    &mut Vec::new(),
                    Some(&previous),
                    input.contact_only,
                    &input.approaching,
                );
                eprintln!("CAPTURED REFINEMENT REPLAY result={result:?}");
                if require_full {
                    // This is one frozen projection only. Mesh geometry and
                    // subsequent nonlinear iterations belong to the cycle.
                    assert_eq!(result, Ok(1.));
                    assert!(replay.iter().zip(&current).all(|(r, c)| r.x[0] == c.x[0]));
                    let end = replay.iter().map(|r| r.x.clone()).collect::<Vec<_>>();
                    assert_eq!(strand_fraction(&previous, &end, radius).unwrap(), 1.);
                }
            }
            let scales = component_scales_from(&current, &previous, &increment, &responses, radius);
            let minimum = scales
                .as_ref()
                .map(|values| values.iter().copied().fold(1., f64::min));
            let limited = scales.as_ref().map(|values| {
                contact_motion_limited(&current, &increment, values, &responses).unwrap()
            });
            eprintln!("CAPTURED SWEPT FAILURE minimum={minimum:?} limited={limited:?}");
            assert!(scales.is_err() || limited == Ok(true));
            if std::env::var_os("VOXY_HAIR_ROOT_MOTION_RESTORATION_ZERO_FREE").is_some() {
                for values in increment.linear.iter_mut().chain(&mut increment.angular) {
                    values.fill([0.; 3]);
                }
                let pairs =
                    crate::hair::contact::refresh_strand_responses(&mut current, radius, &[]);
                let (mut rows, _) = position_constraints(&current, &pairs, radius).unwrap();
                let use_current_normals =
                    std::env::var_os("VOXY_HAIR_CURRENT_WITNESS_NORMALS").is_some();
                let (direction, groups) =
                    swept_constraints::with_current_native_normals(use_current_normals, || {
                        project_guarded_restoration_direction(
                            &mut rows, &current, &previous, &pairs, dt, radius, &increment, None,
                        )
                    })
                    .unwrap();
                let scales =
                    component_scales_from(&current, &previous, &direction, &groups, radius)
                        .unwrap();
                let minimum = scales.iter().copied().fold(1., f64::min);
                let limited =
                    contact_motion_limited(&current, &direction, &scales, &groups).unwrap();
                eprintln!("CAPTURED ZERO FREE minimum={minimum:?} limited={limited:?}");
                assert!(!limited);
                assert_eq!(
                    strand_fraction(
                        &previous,
                        &scaled_end(&current, &direction, &scales),
                        radius
                    )
                    .unwrap(),
                    1.
                );
            }
            return;
        }
        if std::env::var_os("VOXY_HAIR_SWEEP_COMPONENT_TRACE").is_some() {
            for fraction in [0., 0.000001, 0.00001, 0.001, 0.1, 0.5, 1.] {
                let end = scaled_end(&rods, &increment, &vec![fraction; rods.len()]);
                let limits = strand_limits(&start, &end, radius);
                eprintln!(
                    "HAIR CAPTURE SCALE {fraction} limits={:?}",
                    limits
                        .as_ref()
                        .map(|v| (v.len(), v.iter().min_by(|a, b| a.2.total_cmp(&b.2))))
                );
            }
        }
        // Pair-list equality alone does not qualify the physical clock.
        // Compare complete narrow-phase fractions (or identical rejection)
        // with fresh queries on the captured old/staged/free trajectories.
        let full_end = scaled_end(&rods, &increment, &vec![1.; rods.len()]);
        let mut zero = Vec::new();
        let mut full = Vec::new();
        for (r, rod) in rods.iter().enumerate() {
            for i in 0..rod.x.len() - 1 {
                let motion = CapsuleMotion {
                    start: [start[r].x[i], start[r].x[i + 1]],
                    end: [rod.x[i], rod.x[i + 1]],
                    radius,
                };
                zero.push(motion);
                full.push(CapsuleMotion {
                    end: [full_end[r][i], full_end[r][i + 1]],
                    ..motion
                });
            }
        }
        let mut cache = StrandLimitCache::default();
        cache.seed(&zero, &full, 5e-11).unwrap();
        for fraction in [1., 0.5, 0.25, 0.125, 0.0625, 0.03125, 0.00001, 0.] {
            let end = scaled_end(&rods, &increment, &vec![fraction; rods.len()]);
            let began = std::time::Instant::now();
            let serial = strand_limits_with_workers(&start, &end, radius, None, Some(1), None);
            let serial_seconds = began.elapsed().as_secs_f64();
            for workers in [2, 4, 8] {
                let began = std::time::Instant::now();
                let parallel = strand_limits_with_workers(
                    &start,
                    &end,
                    radius,
                    Some(&mut cache),
                    Some(workers),
                    None,
                );
                assert_eq!(
                    parallel, serial,
                    "parallel physical clock changed at scale {fraction} workers {workers}"
                );
                let parallel_seconds = began.elapsed().as_secs_f64();
                let began = std::time::Instant::now();
                let cached_serial = strand_limits_with_workers(
                    &start,
                    &end,
                    radius,
                    Some(&mut cache),
                    Some(1),
                    None,
                );
                let cached_serial_seconds = began.elapsed().as_secs_f64();
                assert_eq!(cached_serial, serial);
                eprintln!(
                    "captured physical clock scale={fraction} workers={workers} serial_seconds={serial_seconds} cached_serial_seconds={cached_serial_seconds} parallel_cached_seconds={parallel_seconds}"
                );
            }
        }
        if let Some(fractions) = &cache.fractions {
            let (hits, misses) = fractions.counts();
            assert!(
                hits > 0,
                "captured unchanged physical queries never reused a proof"
            );
            eprintln!(
                "STRAND FRACTION REUSE captured_original_queries_admitted=true hits={hits} misses={misses}"
            );
        }
        if let Ok(dt) = std::env::var("VOXY_HAIR_ROOT_MOTION_RESTORATION_DT") {
            let dt = dt.parse::<f64>().unwrap();
            assert!(dt.is_finite() && dt > 0.);
            if std::env::var_os("VOXY_HAIR_ROOT_MOTION_RESTORATION_ZERO_FREE").is_some() {
                for values in increment.linear.iter_mut().chain(&mut increment.angular) {
                    values.fill([0.; 3]);
                }
            }
            // VJR1 records connectivity only. Rebuild geometric contact rows
            // from the staged pose before attempting a physical correction.
            let pairs = crate::hair::contact::refresh_strand_responses(&mut rods, radius, &[]);
            let (mut rows, _) = position_constraints(&rods, &pairs, radius).unwrap();
            (increment, responses) = project_guarded_restoration_direction(
                &mut rows, &rods, &start, &pairs, dt, radius, &increment, None,
            )
            .expect("captured joint root motion restoration must settle");
        }
        let scales = component_scales_from(&rods, &start, &increment, &responses, radius)
            .expect("captured joint root motion must admit a full checked path");
        let end = scaled_end(&rods, &increment, &scales);
        assert_eq!(strand_fraction(&start, &end, radius).unwrap(), 1.);
        for (r, points) in end.iter().enumerate() {
            assert_eq!(points[0], rods[r].x[0]);
        }
    }
    fn root_crossing_fixture() -> (Vec<HairRod>, Vec<HairRod>) {
        let start = vec![
            HairRod::new(
                vec![
                    [-0.01, 0., 0.],
                    [0., 0., 0.],
                    [0.01, 0., 0.],
                    [0.02, 0., 0.],
                ],
                HairMaterial::default(),
            )
            .unwrap(),
            HairRod::new(
                vec![
                    [0.005, 100e-6, 0.],
                    [0.005, 100e-6, 0.01],
                    [0.005, 100e-6, 0.02],
                ],
                HairMaterial::default(),
            )
            .unwrap(),
        ];
        let mut staged = start.clone();
        staged[1].x[0][1] = -20e-6;
        (start, staged)
    }

    #[test]
    fn prescribed_root_crossing_preserves_the_original_side_and_entire_path() {
        let (start, mut staged) = root_crossing_fixture();
        let radius = 40e-6;
        let end = |rods: &[HairRod]| rods.iter().map(|r| r.x.clone()).collect::<Vec<_>>();
        assert_eq!(strand_fraction(&start, &end(&start), radius).unwrap(), 1.);
        assert!(strand_fraction(&start, &end(&staged), radius).unwrap() < 1.);
        let root = staged[1].x[0];
        let mut pairs = super::super::super::refresh_strand_responses(&mut staged, radius, &[]);
        assert!(!pairs.is_empty());
        let original = pairs.clone();
        swept_constraints::orient_staged_root_contacts(&staged, &start, &mut pairs, radius);
        assert!(
            pairs
                .iter()
                .zip(&original)
                .all(|(p, q)| p.normal == mul(q.normal, -1.))
        );
        let fraction = advance(
            &mut staged,
            1. / 3840.,
            radius,
            None,
            &mut Vec::new(),
            Some(&start),
        )
        .unwrap();
        assert_eq!(fraction, 1.);
        assert_eq!(staged[1].x[0], root);
        assert_eq!(strand_fraction(&start, &end(&staged), radius).unwrap(), 1.);
    }

    #[test]
    fn root_orientation_requires_penetration_and_a_separating_previous_plane() {
        let (start, mut staged) = root_crossing_fixture();
        let radius = 40e-6;
        let original = super::super::super::refresh_strand_responses(&mut staged, radius, &[]);
        assert!(!original.is_empty());
        let unchanged = |old: &[HairRod], current: &[HairRod]| {
            let mut pairs = original.clone();
            swept_constraints::orient_staged_root_contacts(current, old, &mut pairs, radius);
            assert!(
                pairs
                    .iter()
                    .zip(&original)
                    .all(|(p, q)| p.normal == q.normal)
            );
        };
        let mut clear = staged.clone();
        clear[1].x[0][1] = -120e-6;
        unchanged(&start, &clear);
        let mut oblique = start.clone();
        oblique[1].x[0] = [0.005, 30e-6, 120e-6];
        unchanged(&oblique, &staged);
        let mut same_side = start.clone();
        same_side[1].x[0][1] = -100e-6;
        unchanged(&same_side, &staged);
        let mut sliding = staged.clone();
        sliding[0].x[1][0] += 1e-6;
        unchanged(&start, &sliding);
    }

    #[test]
    fn moving_root_contact_can_redirect_free_segment() {
        let a = [
            [-0.001, 0., 0.],
            [0., 0., 0.],
            [0.001, 0., 0.],
            [0.002, 0., 0.],
        ];
        let b = [
            [0.0005, 0.00009, 0.],
            [0.0005, 0.00012, 0.001],
            [0.0005, 0.00012, 0.002],
        ];
        let start = vec![
            HairRod::new(a.to_vec(), HairMaterial::default()).unwrap(),
            HairRod::new(b.to_vec(), HairMaterial::default()).unwrap(),
        ];
        let mut rods = start.clone();
        rods[1].x[0][1] = 0.00005;
        let radius = 4e-5;
        let free = PositionIncrement {
            linear: rods.iter().map(|rod| vec![[0.; 3]; rod.x.len()]).collect(),
            angular: rods.iter().map(|rod| vec![[0.; 3]; rod.q.len()]).collect(),
        };
        assert!(component_scales_from(&rods, &start, &free, &[], radius).is_err());
        let (direction, groups) = project_guarded_restoration_direction(
            &mut Vec::new(),
            &rods,
            &start,
            &[],
            1. / 120.,
            radius,
            &free,
            None,
        )
        .unwrap();
        let scales = component_scales_from(&rods, &start, &direction, &groups, radius).unwrap();
        let end = scaled_end(&rods, &direction, &scales);
        assert_eq!(end[1][0], rods[1].x[0]);
        assert_eq!(strand_fraction(&start, &end, radius).unwrap(), 1.);
    }
    #[test]
    fn interval_planes_do_not_admit_a_tunnel_or_exhausted_query() {
        let a = CapsuleMotion {
            start: [[-0.001, 0., 0.], [-0.001, 0.01, 0.]],
            end: [[0.001, 0., 0.], [0.001, 0.01, 0.]],
            radius: 40e-6,
        };
        let b = CapsuleMotion {
            start: [[0., 0., 0.], [0., 0.01, 0.]],
            end: [[0., 0., 0.], [0., 0.01, 0.]],
            radius: 40e-6,
        };
        assert!(!interval_planes_clear(a, b, 32768).unwrap());
        assert!(!interval_planes_clear(a, b, 0).unwrap());
        let mut clear = a;
        clear.end = clear.start;
        assert!(interval_planes_clear(clear, b, 1).unwrap());
    }
    #[test]
    fn stationary_correction_cannot_admit_a_colliding_root_trajectory() {
        let start = vec![rod(0.), rod(0.001)];
        let mut staged = start.clone();
        for rod in &mut staged {
            rod.x[0][0] += 0.2;
        }
        let increment = increment_for(&staged);
        let end = scaled_end(&staged, &increment, &[1., 1.]);
        assert!(strand_fraction(&start, &end, 40e-6).unwrap() < 1.);
        let before: Vec<_> = staged.iter().map(|rod| rod.x.clone()).collect();
        assert_eq!(
            component_scales_from(&staged, &start, &increment, &[], 40e-6),
            Err("swept strand components have no admissible progress")
        );
        assert_eq!(
            staged.iter().map(|rod| rod.x.clone()).collect::<Vec<_>>(),
            before
        );
    }
    #[test]
    fn root_and_free_motion_are_admitted_as_one_path() {
        let start = vec![rod(0.), rod(0.001)];
        let mut staged = start.clone();
        for rod in &mut staged {
            rod.x[0][0] += 0.2;
        }
        let root_only: Vec<_> = staged.iter().map(|rod| rod.x.clone()).collect();
        assert!(strand_fraction(&start, &root_only, 40e-6).unwrap() < 1.);
        let mut increment = increment_for(&staged);
        for r in 0..2 {
            for p in 1..3 {
                increment.linear[r][p][0] = 0.2;
            }
        }
        let scales = component_scales_from(&staged, &start, &increment, &[], 40e-6).unwrap();
        assert_eq!(scales, vec![1., 1.]);
        let end = scaled_end(&staged, &increment, &scales);
        assert_eq!(strand_fraction(&start, &end, 40e-6).unwrap(), 1.);
        for (r, points) in end.iter().enumerate() {
            assert_eq!(points[0], staged[r].x[0]);
        }
    }
    #[test]
    fn runtime_moving_roots_remain_exact_and_elastic_nodes_follow() {
        let mut system = HairSystem::new(vec![rod(0.), rod(0.05)]).unwrap();
        system.joint_contact_positions = true;
        system.swept_strand_positions = true;
        system.substeps = 2;
        system.iterations = 6;
        let mut attachment = roots(&system);
        for frame in 1..=8 {
            attachment[0].position[0] = frame as f64 * 0.00005;
            attachment[1].position[0] = 0.05 + frame as f64 * 0.00005;
            system
                .step(1. / 120., &attachment, [0.; 3], [0.; 3], &[])
                .unwrap();
            for (rod, root) in system.rods().iter().zip(&attachment) {
                assert_eq!(rod.x[0], root.position);
                assert!(rod.max_relative_stretch() < 0.05);
            }
        }
        assert!(system.rods()[0].x[1][0] > 0.0003);
    }
    #[test]
    fn contact_group_does_not_slow_an_independent_guide() {
        let rods = vec![rod(0.), rod(0.001), rod(0.05)];
        let mut increment = increment_for(&rods);
        for p in 1..3 {
            increment.linear[0][p][0] = 0.002;
            increment.linear[2][p][0] = 0.002;
        }
        let scales = component_scales(&rods, &increment, &[], 40e-6).unwrap();
        assert!(scales[0] > 0. && scales[0] < 1.);
        assert_eq!(scales[0], scales[1]);
        assert_eq!(scales[2], 1.);
        assert_eq!(
            strand_fraction(&rods, &scaled_end(&rods, &increment, &scales), 40e-6).unwrap(),
            1.
        );
    }
    #[test]
    fn reducing_one_group_rechecks_and_merges_a_new_neighbor_collision() {
        let rods = vec![rod(0.), rod(0.001), rod(0.0012)];
        let mut increment = increment_for(&rods);
        for p in 1..3 {
            increment.linear[1][p][0] = -0.002;
            increment.linear[2][p][0] = -0.001;
        }
        let full = scaled_end(&rods, &increment, &[1.; 3]);
        let initial = strand_limits(&rods, &full, 40e-6).unwrap();
        assert!(initial.iter().any(|&(a, b, _)| a == 0 && b == 1));
        assert!(!initial.iter().any(|&(a, b, _)| a == 1 && b == 2));
        let blocked = strand_fraction(&rods[..2], &full[..2], 40e-6).unwrap() * 0.9;
        let reduced = scaled_end(&rods, &increment, &[blocked, blocked, 1.]);
        assert!(
            strand_limits(&rods, &reduced, 40e-6)
                .unwrap()
                .iter()
                .any(|&(a, b, _)| a == 1 && b == 2)
        );
        let scales = component_scales(&rods, &increment, &[], 40e-6).unwrap();
        assert_eq!(scales[0], scales[1]);
        assert_eq!(scales[1], scales[2]);
        assert!(scales[2] < 1.);
        assert_eq!(
            strand_fraction(&rods, &scaled_end(&rods, &increment, &scales), 40e-6).unwrap(),
            1.
        );
    }
    #[test]
    fn angular_trust_region_is_local_to_the_contact_component() {
        let rods = vec![rod(0.), rod(0.05), rod(0.1)];
        let mut increment = increment_for(&rods);
        increment.angular[2][1] = [0., 0., 1.];
        let scales = component_scales(&rods, &increment, &[], 40e-6).unwrap();
        assert_eq!(scales, vec![1., 1., 0.35]);
        let pairs = [StrandResponse {
            a: (1, 1, 0.),
            b: (2, 1, 0.),
            normal: [-1., 0., 0.],
            impulse: 0.,
        }];
        let scales = component_scales(&rods, &increment, &pairs, 40e-6).unwrap();
        assert_eq!(scales, vec![1., 0.35, 0.35]);
    }
    #[test]
    fn initial_plane_allows_opening_and_sliding_but_bounds_closing() {
        let a = CapsuleMotion {
            start: [[0., 0., 0.], [0., 0.01, 0.]],
            end: [[-0.001, 0.001, 0.], [-0.001, 0.011, 0.]],
            radius: 40e-6,
        };
        let b = CapsuleMotion {
            start: [[80e-6, 0., 0.], [80e-6, 0.01, 0.]],
            end: [[80e-6, 0., 0.], [80e-6, 0.01, 0.]],
            radius: 40e-6,
        };
        assert_eq!(pair_fraction(a, b, Default::default()).unwrap(), 1.);
        let mut sliding = a;
        sliding.end = [[0., 0.001, 0.], [0., 0.011, 0.]];
        assert_eq!(pair_fraction(sliding, b, Default::default()).unwrap(), 1.);
        let mut closing = a;
        closing.end = [[0.001, 0., 0.], [0.001, 0.01, 0.]];
        let fraction = pair_fraction(closing, b, Default::default()).unwrap();
        assert!(fraction > 0. && fraction < 1e-6);
        let delta = sub(closing.end[0], closing.start[0]);
        let moved = add(closing.start[0], mul(delta, fraction));
        assert!(b.start[0][0] - moved[0] >= 80e-6 - 1e-10);
    }
    #[test]
    fn opening_pair_above_initial_band_does_not_return_zero_progress() {
        let a = CapsuleMotion {
            start: [[0., 0., 0.], [0., 0.01, 0.]],
            end: [[-0.001, 0., 0.], [-0.001, 0.01, 0.]],
            radius: 40e-6,
        };
        let b = CapsuleMotion {
            start: [[80e-6 + 9e-11, 0., 0.], [80e-6 + 9e-11, 0.01, 0.]],
            end: [[80e-6 + 9e-11, 0., 0.], [80e-6 + 9e-11, 0.01, 0.]],
            radius: 40e-6,
        };
        let options = CapsuleSweepOptions {
            tolerance_m: 5e-11,
            ..Default::default()
        };
        assert!(matches!(
            sweep_capsules(a, b, options).unwrap(),
            CapsuleSweep::Approach { fraction: 0., .. }
        ));
        assert_eq!(pair_fraction(a, b, options).unwrap(), 1.);
    }
    #[test]
    fn stopped_new_collision_enters_the_next_contact_active_set() {
        let mut rods = vec![rod(0.), rod(0.001)];
        let mut end: Vec<_> = rods.iter().map(|r| r.x.clone()).collect();
        for point in 1..3 {
            end[0][point][0] += 0.002;
        }
        let fraction = strand_fraction(&rods, &end, 40e-6).unwrap();
        assert!(fraction > 0. && fraction < 1.);
        for (rod, target) in rods.iter_mut().zip(end) {
            for (point, t) in rod.x.iter_mut().zip(target) {
                *point = add(*point, mul(sub(t, *point), fraction));
            }
        }
        let contacts = super::super::super::refresh_strand_responses(&mut rods, 40e-6, &[]);
        assert!(
            !contacts.is_empty(),
            "CCD must stop inside the next contact activation band"
        );
        let (constraints, _) = position_constraints(&rods, &contacts, 40e-6).unwrap();
        assert!(!constraints.is_empty());
    }
    #[test]
    fn follicle_corner_permission_keeps_distal_crossings_visible() {
        let a = HairRod::new(
            vec![[0., 0., 0.], [-0.01, 0.01, 0.], [-0.02, 0.02, 0.]],
            HairMaterial::default(),
        )
        .unwrap();
        let b = HairRod::new(
            vec![[0., 0., 0.], [0.01, 0.01, 0.], [0.02, 0.02, 0.]],
            HairMaterial::default(),
        )
        .unwrap();
        let rods = vec![a, b];
        let mut end: Vec<_> = rods.iter().map(|r| r.x.clone()).collect();
        assert_eq!(strand_fraction(&rods, &end, 40e-6).unwrap(), 1.);
        end[0][1] = [0.015, 0.01, 0.];
        let fraction = strand_fraction(&rods, &end, 40e-6).unwrap();
        assert!(fraction > 0. && fraction < 1.);
    }
    #[test]
    fn runtime_swept_mode_uses_response_backend_and_preserves_exact_roots() {
        struct ResponsesOnly;
        impl HairLinearSolver for ResponsesOnly {
            fn solve(&mut self, _: &[HairLinearSystem]) -> Result<Vec<Vec<f64>>, &'static str> {
                panic!("unconstrained structural bypass");
            }
            fn contact_responses_enabled(&self) -> bool {
                true
            }
        }
        let mut native = HairSystem::new(vec![rod(0.), rod(0.05)]).unwrap();
        native.joint_contact_positions = true;
        native.swept_strand_positions = true;
        native.joint_contact_velocities = true;
        native.iterations = 6;
        native.substeps = 2;
        let attachment = roots(&native);
        let mut external = native.clone();
        for _ in 0..8 {
            native
                .step(1. / 120., &attachment, [0., -9.81, 0.], [0.1, 0., 0.], &[])
                .unwrap();
            external
                .step_with_solver(
                    1. / 120.,
                    &attachment,
                    [0., -9.81, 0.],
                    [0.1, 0., 0.],
                    &[],
                    &mut ResponsesOnly,
                )
                .unwrap();
            for ((a, b), root) in native.rods().iter().zip(external.rods()).zip(&attachment) {
                assert_eq!(a.x, b.x);
                assert_eq!(a.q, b.q);
                assert_eq!(a.x[0], root.position);
                assert_eq!(a.q[0], a.rest_q[0]);
                assert!(a.max_relative_stretch() < 0.05);
            }
        }
        assert!(native.rods()[0].x[2][0] > 1e-9);
        let rebased = native
            .rebased(native.rods().iter().map(|r| r.rest_x.clone()).collect())
            .unwrap();
        assert!(rebased.swept_strand_positions);
    }
    #[test]
    fn penetrating_start_and_invalid_modes_roll_back_complete_runtime_state() {
        let mut system = HairSystem::new(vec![rod(0.), rod(20e-6)]).unwrap();
        system.joint_contact_positions = true;
        system.swept_strand_positions = true;
        let original = system.clone();
        let attachment = roots(&system);
        assert!(
            system
                .step(1. / 120., &attachment, [0., -9.81, 0.], [0.; 3], &[])
                .is_err()
        );
        for (a, b) in system.rods().iter().zip(original.rods()) {
            assert_eq!(a.x, b.x);
            assert_eq!(a.q, b.q);
            assert_eq!(a.velocity, b.velocity);
            assert_eq!(a.old_x, b.old_x);
        }
        system.terminal_contact_iterations = 1;
        assert_eq!(
            system
                .step(1. / 120., &attachment, [0.; 3], [0.; 3], &[])
                .unwrap_err(),
            "swept strand motion requires joint self contacts and no terminal structural bypass"
        );
    }
}

#[test]
fn capsule_plane_probe_preserves_original_fraction_and_error() {
    let options = CapsuleSweepOptions {
        tolerance_m: 5e-11,
        ..Default::default()
    };
    let a = CapsuleMotion {
        start: [[0., 0., 0.], [0., 0., 0.02]],
        end: [[0., 0., 0.], [0., 0., 0.02]],
        radius: 40e-6,
    };
    for gap in [-2e-10, -5e-11, 0., 5e-11, 2e-10, 1e-7, 1e-5] {
        for (dx, dz) in [
            (0., 0.),
            (1e-7, 0.),
            (-1e-7, 0.),
            (0., 0.001),
            (0.001, 0.002),
            (-0.001, 0.002),
        ] {
            let x = 80e-6 + gap;
            let b = CapsuleMotion {
                start: [[x, 0., 0.], [x, 0., 0.02]],
                end: [[x + dx, 0., dz], [x - dx, 0., 0.02 + dz]],
                radius: 40e-6,
            };
            for iterations in [1, 16, 17, 64] {
                let options = CapsuleSweepOptions {
                    max_iterations: iterations,
                    ..options
                };
                let bits = |r: Result<f64, &'static str>| r.map(f64::to_bits);
                assert_eq!(
                    bits(pair_fraction_with_plane_probe::<true>(a, b, options)),
                    bits(pair_fraction_with_plane_probe::<false>(a, b, options)),
                    "gap={gap} dx={dx} dz={dz} iterations={iterations}"
                );
            }
        }
    }
    let b = CapsuleMotion {
        start: [[80e-6, 0., 0.], [80e-6, 0., 0.02]],
        end: [[80e-6, 0., 0.], [80e-6, 0., 0.02]],
        radius: 40e-6,
    };
    assert!(
        interval_planes_clear(a, b, 1).unwrap(),
        "fixture must exercise a complete one-plane certificate"
    );
    assert_eq!(pair_fraction(a, b, options).unwrap(), 1.);
    for invalid in [f64::NAN, f64::INFINITY] {
        let mut b = b;
        b.end[0][0] = invalid;
        assert_eq!(
            pair_fraction_with_plane_probe::<true>(a, b, options),
            pair_fraction_with_plane_probe::<false>(a, b, options)
        );
    }
}
