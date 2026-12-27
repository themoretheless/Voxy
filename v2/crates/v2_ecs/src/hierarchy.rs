//! Objects tied to a `Parent`. Transforms stay in world space; whoever moves a parent moves
//! what hangs on it.

use crate::{Entity, Parent, TransformComponent, World};
use std::collections::HashSet;
use v2_math::{Quat, Vec3};

impl TransformComponent {
    /// Pose of `child` in the unscaled frame of this object.
    pub fn local_pose(&self, child: &Self) -> (Vec3, Quat) {
        let inv = self.rotation.normalize().conjugate();
        let offset = (child.position - self.position).as_vec3();
        let rotation = (inv * child.rotation).normalize();
        (inv.rotate_vec3(offset), rotation)
    }

    /// Puts this object at a pose given in the frame of `parent`. Its scale stays.
    pub fn set_local_pose(&mut self, parent: &Self, (offset, rotation): (Vec3, Quat)) {
        let frame = parent.rotation.normalize();
        self.position = parent.position + frame.rotate_vec3(offset).as_dvec3();
        self.rotation = (frame * rotation).normalize();
    }
}

/// Visits `top` and everything below it that is not in `seen` yet, parents before children.
fn walk(
    links: &[(Entity, Entity)],
    top: Entity,
    seen: &mut HashSet<Entity>,
    out: &mut Vec<(Entity, usize)>,
) {
    let mut stack = vec![(top, 0)];
    while let Some((entity, depth)) = stack.pop() {
        if !seen.insert(entity) {
            continue;
        }
        out.push((entity, depth));
        let start = links.partition_point(|l| l.0 < entity);
        let len = links[start..].partition_point(|l| l.0 == entity);
        let children = links[start..start + len].iter().rev();
        stack.extend(children.map(|l| (l.1, depth + 1)));
    }
}

impl World {
    /// Pairs of a parent and its child, ordered.
    fn parent_links(&self) -> Vec<(Entity, Entity)> {
        let links = self.iter::<Parent>().map(|(child, p)| (p.entity, child));
        let mut links: Vec<_> = links.collect();
        links.sort_unstable();
        links
    }

    /// Everything below an object, parents before their children. A loop is followed only once.
    pub fn descendants(&self, entity: Entity) -> Vec<Entity> {
        let mut found = Vec::new();
        walk(
            &self.parent_links(),
            entity,
            &mut HashSet::new(),
            &mut found,
        );
        found.into_iter().skip(1).map(|(e, _)| e).collect()
    }

    /// All objects with their depth, children right after their parents.
    pub fn outline(&self) -> Vec<(Entity, usize)> {
        let (links, mut seen, mut out) = (self.parent_links(), HashSet::new(), Vec::new());
        let entities = self.entities();
        let is_top = |e: Entity| {
            let parent = self.get::<Parent>(e);
            parent.is_none_or(|p| !self.is_alive(p.entity))
        };
        // The second round finds objects in a loop, which hang on nothing.
        for &e in entities.iter().filter(|&&e| is_top(e)).chain(&entities) {
            walk(&links, e, &mut seen, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_lists_every_object_once() {
        let mut world = World::new();
        let e: Vec<Entity> = (0..8).map(|_| world.spawn()).collect();
        let dead = world.spawn();
        world.despawn(dead);
        // 5 -> (0 -> 3, 2), a loop 4 <-> 6, 7 hangs on something deleted.
        for (child, parent) in [
            (0, e[5]),
            (2, e[5]),
            (3, e[0]),
            (4, e[6]),
            (6, e[4]),
            (7, dead),
        ] {
            world.insert(e[child], Parent { entity: parent });
        }
        let rows = [
            (1, 0),
            (5, 0),
            (0, 1),
            (3, 2),
            (2, 1),
            (7, 0),
            (4, 0),
            (6, 1),
        ];
        assert_eq!(world.outline(), rows.map(|(i, depth)| (e[i], depth)));
        assert_eq!(world.descendants(e[5]), [e[0], e[3], e[2]]);
        assert_eq!(world.descendants(e[4]), [e[6]]);
        assert!(world.descendants(e[1]).is_empty());
    }
}
