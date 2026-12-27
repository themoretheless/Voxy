//! Zones that let everything through and tell who is inside.
use crate::narrow::{Posed, cast, gap};
use crate::shape::{Shape, widest_axis};
use crate::{Layers, Trigger};
use v2_ecs::{Entity, World};
use v2_math::{DVec3, Vec3};

/// What touches a zone is inside.
const NEAR: f32 = 0.001;
/// What is inside stays there up to this distance, so that nothing comes and goes at the border.
const FAR: f32 = 0.01;

/// A shape at the end of a step and the way that it has gone.
#[derive(Debug)]
pub(crate) struct Moving {
    /// Body or character that the shape belongs to, or the zone itself.
    pub owner: Entity,
    pub layers: Layers,
    pub shape: Shape,
    pub axes: [Vec3; 3],
    pub from: DVec3,
    pub to: DVec3,
}

impl Moving {
    /// Centre and half size of the box around everything that the shape has passed.
    fn bounds(&self) -> (DVec3, Vec3) {
        let half_way = (self.to - self.from).as_vec3() * 0.5;
        let size = self.shape.extents(&self.axes) + Vec3::splat(FAR);
        (self.from + half_way.as_dvec3(), half_way.abs() + size)
    }

    fn posed(&self) -> Posed<'_> {
        Posed {
            shape: &self.shape,
            axes: &self.axes,
        }
    }
}

/// Brings the lists of all zones up to date. A zone without a shape is empty. The last part of
/// `zones` is what carries them, which they do not tell.
pub(crate) fn report(
    world: &mut World,
    zones: &[(Entity, Option<Moving>, Vec<Entity>)],
    visitors: impl Iterator<Item = Moving>,
) {
    let mut order: Vec<(f64, (DVec3, Vec3), Moving)> =
        visitors.map(|v| (0.0, v.bounds(), v)).collect();
    let axis = widest_axis(order.iter().map(|o| o.1.0));
    let ends = |(center, half): (DVec3, Vec3)| {
        let (at, half) = (center.to_array()[axis], half.to_array()[axis] as f64);
        (at - half, at + half)
    };
    for o in &mut order {
        o.0 = ends(o.1).0;
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let widest = order.iter().map(|o| ends(o.1).1 - o.0).fold(0.0, f64::max);
    for (entity, zone, carriers) in zones {
        let Some(old) = world.get::<Trigger>(*entity) else {
            continue;
        };
        let mut before = old.inside.clone();
        before.sort_unstable();
        let was_inside = |e: &Entity| before.binary_search(e).is_ok();
        let (mut inside, mut passed) = (Vec::new(), Vec::new());
        if let Some(zone) = zone {
            let (center, half) = zone.bounds();
            let (min, max) = ends((center, half));
            let first = order.partition_point(|o| o.0 < min - widest);
            for (_, bounds, v) in order[first..].iter().take_while(|o| o.0 <= max) {
                let apart = (bounds.0 - center).as_vec3().abs() - bounds.1 - half;
                let apart = apart.x.max(apart.y).max(apart.z) > 0.0;
                if apart || carriers.contains(&v.owner) || !zone.layers.interacts(v.layers) {
                    continue;
                }
                let known = was_inside(&v.owner);
                let limit = if known { FAR } else { NEAR };
                let from = (v.from - zone.from).as_vec3();
                let to = (v.to - zone.to).as_vec3();
                let (zone, v_posed) = (zone.posed(), v.posed());
                if gap(zone, v_posed, to).is_some_and(|(apart, _)| apart <= limit) {
                    inside.push(v.owner);
                } else if !known && cast(zone, v_posed, from, to - from, NEAR).is_some() {
                    passed.push(v.owner);
                }
            }
        }
        let sorted = |mut list: Vec<Entity>| {
            list.sort_unstable();
            list.dedup();
            list
        };
        // Bodies made of several shapes are there once.
        let inside = sorted(inside);
        let is_inside = |e: &Entity| inside.binary_search(e).is_ok();
        passed.retain(|e| !is_inside(e));
        let new = inside.iter().filter(|e| !was_inside(e));
        let entered = sorted(new.chain(&passed).copied().collect());
        let gone = before.iter().filter(|e| !is_inside(e));
        let left = sorted(gone.chain(&passed).copied().collect());
        let now = Trigger {
            inside,
            entered,
            left,
        };
        if *old != now
            && let Some(trigger) = world.get_mut::<Trigger>(*entity)
        {
            *trigger = now;
        }
    }
}
