//! Bends a chain of two bones so that its end gets where it should be.

use crate::{Skeleton, Trs};
use v2_math::{Affine, Quat, Vec3};

/// Everything in the space of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub target: Vec3,
    /// Point that the middle joint bends towards.
    pub pole: Vec3,
    /// Turns the end from how the pose has it. `None` lets it turn with the bones.
    pub turn: Option<Quat>,
    /// 0 to 1.
    pub weight: f32,
}

/// The same turn seen from inside of `frame`, which may mirror but not squeeze.
fn turn_in(frame: &Affine, turn: Quat) -> Quat {
    let axis = Vec3::new(turn.x, turn.y, turn.z);
    let side = frame.determinant().signum();
    let part = |i: usize| frame.axis(i).normalize_or_zero().dot(axis) * side;
    Quat::new(part(0), part(1), part(2), turn.w).normalize()
}

fn perpendicular(dir: Vec3, wanted: Vec3) -> Option<Vec3> {
    let side = wanted - dir * dir.dot(wanted);
    (side.length() > 1e-4 * wanted.length()).then(|| side.normalize())
}

/// Joints from `tip` up to the second one above it, if they are neighbours.
pub fn check_chain(skeleton: &Skeleton, chain: [usize; 3]) -> Result<(), String> {
    let name = |i: usize| &skeleton.joints[chain[i]].name;
    for i in 0..2 {
        if skeleton.joints[chain[i + 1]].parent != Some(chain[i]) {
            return Err(format!("`{}` does not hang on `{}`", name(i + 1), name(i)));
        }
    }
    Ok(())
}

/// Turns the joints of `chain`, the highest one first. Lengths stay as they are. Returns whether
/// the target is out of reach; the end is as near as it gets then.
pub fn solve_two_bone(
    skeleton: &Skeleton,
    pose: &mut [Trs],
    globals: &[Affine],
    chain: [usize; 3],
    reach: &Reach,
) -> Result<bool, String> {
    let [root, middle, tip] = chain;
    check_chain(skeleton, chain)?;
    for i in skeleton.above(tip) {
        let [x, y, z] = pose[i].scale.abs().to_array();
        if (x - y).abs().max((x - z).abs()) > 1e-4 * x {
            let name = &skeleton.joints[i].name;
            return Err(format!("joint `{name}` above the bones is squeezed"));
        }
    }
    let is_unit = reach.turn.is_none_or(|q| (q.length() - 1.0).abs() < 1e-3);
    let points = [reach.target, reach.pole];
    if !points.iter().all(|p| p.is_finite()) || !(0.0..=1.0).contains(&reach.weight) || !is_unit {
        return Err("the target of the bones is not finite".into());
    }
    let [start, knee, end] = chain.map(|i| globals[i].origin());
    let (first, second) = ((knee - start).length(), (end - knee).length());
    if first.min(second) <= 1e-6 * first.max(second) || !(first + second).is_finite() {
        return Err("a bone has no length".into());
    }
    let away = reach.target - start;
    let wanted = away.length();
    let ways = [away, end - start, knee - start];
    let dir = ways.into_iter().map(Vec3::normalize_or_zero);
    let dir = dir.into_iter().find(|d| d.length_sq() > 0.0);
    let dir = dir.unwrap_or(Vec3::Y);
    let distance = wanted.clamp((first - second).abs(), first + second);
    let bend = perpendicular(dir, reach.pole - start).or_else(|| perpendicular(dir, knee - start));
    let axis = if dir.x.abs() < 0.6 { Vec3::X } else { Vec3::Y };
    let bend = bend.unwrap_or_else(|| (axis - dir * dir.dot(axis)).normalize());
    let along = if distance > 0.0 {
        ((first - second) * (first + second) + distance * distance) / (2.0 * distance)
    } else {
        0.0
    };
    let height = ((first - along) * (first + along)).max(0.0).sqrt();
    let new_knee = start + dir * along + bend * height;
    let new_end = start + dir * distance;

    let turn = |from: Vec3, to: Vec3| Quat::between(from.normalize(), to.normalize());
    let upper = turn(knee - start, new_knee - start);
    let lower = turn(upper.rotate_vec3(end - knee), new_end - new_knee);
    let both = (lower * upper).normalize();
    // Every joint is turned within the frame of its parent, as that stands by then.
    let frame = skeleton.joints[root]
        .parent
        .map_or(Affine::IDENTITY, |p| globals[p]);
    let turned = |q: Quat, frame: &Affine| Affine::from_trs(Vec3::ZERO, q, Vec3::ONE) * *frame;
    let mut turns = vec![
        (root, turn_in(&frame, upper)),
        (middle, turn_in(&turned(upper, &globals[root]), lower)),
    ];
    if let Some(wish) = reach.turn {
        let rest = (wish * both.conjugate()).normalize();
        turns.push((tip, turn_in(&turned(both, &globals[middle]), rest)));
    }
    for (joint, turn) in turns {
        let old = pose[joint].rotation;
        let new = (turn * old).normalize();
        pose[joint].rotation = match reach.weight {
            1.0 => new,
            weight => old.slerp(new, weight),
        };
    }
    let slack = 1e-5 * (first + second);
    Ok((wanted - distance).abs() > slack)
}
