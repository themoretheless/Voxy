//! Time of decals, and the marks that zones leave.

use v2_ecs::{Decal, Entity, Inactive, TransformComponent, TriggerDecal, World};
use v2_physics::Trigger;

/// The oldest go when there are more.
const MAX_MARKS: usize = 1024;

/// Put next to a decal that was made by a zone. No scene file has it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MarkOf {
    zone: Entity,
    number: u64,
}

v2_ecs::pack!(MarkOf { zone, number });

/// All of them in order, for a save.
pub(crate) fn marks(world: &World) -> Vec<(Entity, MarkOf)> {
    let mut marks: Vec<_> = world.iter::<MarkOf>().map(|(e, m)| (e, *m)).collect();
    marks.sort_unstable_by_key(|(e, _)| *e);
    marks
}

/// A decal with a lifetime as it was in the last step, to notice when it is changed.
struct Seen(Decal);

/// Lets one step of time pass for the decals, then does what the zones say, which `Trigger` tells
/// only until the next step.
pub(crate) fn step_decals(world: &mut World, dt: f32) {
    age(world, dt);

    let zones = world.iter::<TriggerDecal>().filter_map(|(e, mark)| {
        let trigger = world.get::<Trigger>(e)?;
        let takes_back = mark.despawn_on_exit && !trigger.left.is_empty();
        let count = trigger.entered.len();
        let tr = world.get::<TransformComponent>(e)?;
        (takes_back || count > 0).then(|| (e, count, takes_back, *tr, mark.decal()))
    });
    let zones: Vec<_> = zones.collect();
    if zones.is_empty() {
        return;
    }
    let marks = world.iter::<MarkOf>().map(|(e, mark)| (mark.number, e));
    let mut marks: Vec<_> = marks.collect();
    marks.sort_unstable_by_key(|m| m.0);
    let mut number = marks.last().map_or(0, |m| m.0);
    for (zone, count, takes_back, tr, decal) in zones {
        for _ in 0..count {
            number += 1;
            let e = world.spawn();
            world.insert(e, tr);
            world.insert(e, decal.clone());
            world.insert(e, MarkOf { zone, number });
            marks.push((number, e));
        }
        if takes_back {
            marks.retain(|&(_, e)| {
                let is_own = world.get::<MarkOf>(e).is_some_and(|m| m.zone == zone);
                !(is_own && world.despawn(e))
            });
        }
    }
    let surplus = marks.len().saturating_sub(MAX_MARKS);
    for &(_, e) in &marks[..surplus] {
        world.despawn(e);
    }
}

fn age(world: &mut World, dt: f32) {
    let (mut changes, mut gone) = (Vec::new(), Vec::new());
    for (e, decal) in world.iter::<Decal>() {
        let seen = world.get::<Seen>(e);
        if world.has::<Inactive>(e) || (decal.lifetime <= 0.0 && seen.is_none()) {
            continue;
        }
        let is_changed = seen.is_some_and(|Seen(old)| {
            let age = old.age;
            *old != Decal {
                age,
                ..decal.clone()
            }
        });
        if is_changed {
            changes.push((e, 0.0, true));
        } else if decal.lifetime > 0.0 && decal.age < decal.lifetime {
            changes.push((e, decal.age + dt, seen.is_none()));
        } else if decal.lifetime > 0.0 && world.has::<MarkOf>(e) {
            // Others stay, because they start again when they are changed.
            gone.push(e);
        }
    }
    for e in gone {
        world.despawn(e);
    }
    for (e, age, is_new) in changes {
        let Some(decal) = world.get_mut::<Decal>(e) else {
            continue;
        };
        decal.age = age;
        if is_new {
            let copy = Seen(decal.clone());
            world.insert(e, copy);
        }
    }
}
