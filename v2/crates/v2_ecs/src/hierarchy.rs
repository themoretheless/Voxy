//! Objects tied to a `Parent`. Transforms stay in world space; whoever moves a parent moves
//! what hangs on it.

use crate::{Active, Entity, Inactive, Parent, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};

/// Rotates in double precision by a quaternion of any length. A place that goes in and out of a
/// turned frame a thousand times would wander with less.
fn turned(q: Quat, v: DVec3) -> DVec3 {
    let [x, y, z, w] = [q.x, q.y, q.z, q.w].map(f64::from);
    let cross = |v: DVec3| DVec3::new(y * v.z - z * v.y, z * v.x - x * v.z, x * v.y - y * v.x);
    let t = cross(v) * (2.0 / (x * x + y * y + z * z + w * w));
    v + t * w + cross(t)
}

impl TransformComponent {
    /// Pose of `child` in the unscaled frame of this object.
    pub fn local_pose(&self, child: &Self) -> (Vec3, Quat) {
        let inv = self.rotation.normalize().conjugate();
        let offset = turned(inv, child.position - self.position);
        (offset.as_vec3(), (inv * child.rotation).normalize())
    }

    /// Puts this object at a pose given in the frame of `parent`. Its scale stays.
    pub fn set_local_pose(&mut self, parent: &Self, (offset, rotation): (Vec3, Quat)) {
        let frame = parent.rotation.normalize();
        self.position = parent.position + turned(frame, offset.as_dvec3());
        self.rotation = (frame * rotation).normalize();
    }
}

/// Visits `top` and everything below it that is not in `seen` yet, parents before children.
fn walk(
    links: &[(Entity, Entity)],
    top: Entity,
    seen: &mut [bool],
    out: &mut Vec<(Entity, usize)>,
) {
    let mut stack = vec![(top, 0)];
    while let Some((entity, depth)) = stack.pop() {
        let Some(seen) = seen.get_mut(entity.index as usize).filter(|s| !**s) else {
            continue;
        };
        *seen = true;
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
        let (mut seen, mut found) = (vec![false; self.slots()], Vec::new());
        walk(&self.parent_links(), entity, &mut seen, &mut found);
        found.into_iter().skip(1).map(|(e, _)| e).collect()
    }

    /// All objects with their depth, children right after their parents.
    pub fn outline(&self) -> Vec<(Entity, usize)> {
        let (links, mut seen) = (self.parent_links(), vec![false; self.slots()]);
        let mut out = Vec::new();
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

    /// Deletes an object and everything below it.
    pub fn despawn_tree(&mut self, entity: Entity) {
        for e in self.descendants(entity) {
            self.despawn(e);
        }
        self.despawn(entity);
    }

    /// Whether `child` would hang on itself with this parent.
    pub fn would_loop(&self, child: Entity, parent: Entity) -> bool {
        child == parent || self.descendants(child).contains(&parent)
    }

    /// Marks what is off as `Inactive`. Has to follow any change to `Active` or `Parent`.
    pub fn sync_active(&mut self) {
        let off = self.iter::<Active>().filter(|(_, a)| !a.on);
        let off: Vec<Entity> = off.map(|(e, _)| e).collect();
        let marked: Vec<Entity> = self.iter::<Inactive>().map(|(e, _)| e).collect();
        if off.is_empty() && marked.is_empty() {
            return;
        }
        let (links, mut seen) = (self.parent_links(), vec![false; self.slots()]);
        let mut found = Vec::new();
        for e in off {
            walk(&links, e, &mut seen, &mut found);
        }
        for e in marked.into_iter().filter(|e| !seen[e.index as usize]) {
            self.remove::<Inactive>(e);
        }
        for (e, _) in found {
            if !self.has::<Inactive>(e) {
                self.insert(e, Inactive);
            }
        }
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

    fn tree(links: &[(usize, usize)], count: usize) -> (World, Vec<Entity>) {
        let mut world = World::new();
        let e: Vec<Entity> = (0..count).map(|_| world.spawn()).collect();
        for &(child, parent) in links {
            world.insert(e[child], Parent { entity: e[parent] });
        }
        (world, e)
    }

    #[test]
    fn despawn_tree_takes_all() {
        let (mut world, e) = tree(&[(1, 0), (2, 1), (3, 1), (4, 5), (6, 7), (7, 6)], 8);
        world.despawn_tree(e[1]);
        assert_eq!(world.entities(), [e[0], e[4], e[5], e[6], e[7]]);
        world.despawn_tree(e[6]);
        assert_eq!(world.entities(), [e[0], e[4], e[5]]);
        world.despawn_tree(e[6]);
        assert!(world.would_loop(e[5], e[4]) && world.would_loop(e[4], e[4]));
        assert!(!world.would_loop(e[4], e[5]) && !world.would_loop(e[4], e[0]));
    }

    #[test]
    fn a_reference_to_nothing_in_the_snapshot_becomes_empty() {
        let mut types = crate::TypeRegistry::new();
        crate::register_core_types(&mut types);
        let (world, _) = tree(&[(0, 1)], 2);
        let mut scene = crate::capture_scene_snapshot(&world, &types);
        scene.entities.remove(1);
        let (mut other, _) = tree(&[], 4);
        let e = crate::restore_snapshot(&scene, &mut other, &types).unwrap()[0];
        assert_eq!(other.get::<Parent>(e).unwrap().entity, Entity::INVALID);
    }

    #[test]
    fn off_reaches_everything_below_and_no_flag_changes() {
        let links = [(1, 0), (2, 1), (3, 0), (5, 6), (6, 5)];
        let (mut world, e) = tree(&links, 7);
        let off = |world: &World| -> Vec<usize> {
            let is_off = |&i: &usize| world.has::<Inactive>(e[i]);
            (0..7).filter(is_off).collect()
        };
        let mut set = |i: usize, on: bool| {
            world.insert(e[i], Active { on });
            world.sync_active();
            off(&world)
        };
        assert!(set(0, true).is_empty());
        assert_eq!(set(1, false), [1, 2]);
        assert_eq!(set(0, false), [0, 1, 2, 3]);
        assert_eq!(
            set(6, false),
            [0, 1, 2, 3, 5, 6],
            "a loop is off as a whole"
        );
        assert_eq!(set(0, true), [1, 2, 5, 6], "a child keeps its own flag");
        assert_eq!(set(6, true), [1, 2]);

        // A parent counts as soon as it is one, and no longer.
        world.advance_tick();
        world.insert(e[4], Parent { entity: e[2] });
        world.sync_active();
        assert_eq!(off(&world), [1, 2, 4]);
        assert_eq!(world.changed_since::<Inactive>(world.tick()), [e[4]]);
        world.remove::<Parent>(e[2]);
        world.sync_active();
        assert_eq!(off(&world), [1]);
    }
}
