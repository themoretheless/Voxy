use v2_ecs::{ComponentStorage, Entity, Parent, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};
use v2_physics::{CharacterController, RigidBody, moving_body};

const NONE: u32 = u32::MAX;
/// Ends the search in a loop of parents without places.
const MAX_DEPTH: usize = 4096;

type Pose = (DVec3, Quat);

/// A child and its place in the frame of its parent.
#[derive(Clone, Copy, Debug)]
struct Link {
    child: Entity,
    parent: Entity,
    /// Link of the parent, which comes earlier.
    above: u32,
    at: Vec3,
    turn: Quat,
    /// World poses that were read or written last.
    seen: Pose,
    seen_parent: Pose,
}

/// Moves children along with their parents. Transforms are in world space, so the place in the
/// frame of the parent is remembered here and stays exact until somebody moves the child itself.
///
/// Bodies that can move and characters go their own way. The physics takes the parts of a body along
/// itself, and they are found where they belong then.
#[derive(Debug, Default)]
pub(crate) struct Carrier {
    /// Parents before their children.
    links: Vec<Link>,
    /// How many objects had a parent. In a loop some of them have no link.
    parents: usize,
    /// When the poses and the parents were looked at last.
    tick: u64,
}

v2_ecs::pack!(Link {
    child,
    parent,
    above,
    at,
    turn,
    seen,
    seen_parent
});
v2_ecs::pack!(Carrier {
    links,
    parents,
    tick
});

/// The nearest object above that has a place, or the parent when none has.
fn holder(world: &World, child: Entity) -> Option<Entity> {
    let above = |e: &Entity| world.get::<Parent>(*e).map(|p| p.entity);
    let mut way = std::iter::successors(above(&child), above).take(MAX_DEPTH);
    let has_place = |e: &Entity| world.has::<TransformComponent>(*e);
    way.find(has_place).or_else(|| above(&child))
}

fn pose(tr: &TransformComponent) -> Pose {
    (tr.position, tr.rotation)
}

impl Carrier {
    /// Whether it can belong to this world.
    pub fn is_sound(&self, world: &World) -> bool {
        let fits = |e: Entity| (e.index as usize) < world.slots();
        self.links.iter().all(|l| fits(l.child))
    }

    /// Learns who hangs on whom. Has to see a new parent before it is moved.
    pub fn learn(&mut self, world: &World) {
        let parents = world.column::<Parent>();
        let count = parents.map_or(0, ComponentStorage::len);
        if count == self.parents && !parents.is_some_and(|p| p.has_changes(self.tick)) {
            return;
        }
        let old = std::mem::take(&mut self.links);
        let mut place: Vec<u32> = Vec::new();
        let mut put = |e: Entity, i: usize| {
            let slot = e.index as usize;
            place.resize(place.len().max(slot + 1), NONE);
            std::mem::replace(&mut place[slot], i as u32)
        };
        for (i, link) in old.iter().enumerate() {
            put(link.child, i);
        }
        let known: Vec<_> = (world.outline().into_iter())
            // The first object of a loop would be moved by its own children.
            .filter(|&(_, depth)| depth > 0)
            .filter_map(|(child, _)| Some((child, holder(world, child)?)))
            .map(|(child, parent)| {
                let i = put(child, NONE as usize);
                let link = old.get(i as usize).copied();
                (child, parent, link.filter(|l| l.child == child))
            })
            .collect();
        let transforms = world.column::<TransformComponent>();
        for (child, parent, link) in known {
            let above = place.get(parent.index as usize).copied().unwrap_or(NONE);
            let is_above = |l: &Link| l.child == parent;
            let above = match self.links.get(above as usize).is_some_and(is_above) {
                true => above,
                false => NONE,
            };
            place[child.index as usize] = self.links.len() as u32;
            let new = || {
                let tr = |e| transforms.and_then(|t| t.get(e)).copied();
                let (own, parent_tr) = (tr(child).unwrap_or_default(), tr(parent));
                let parent_tr = parent_tr.unwrap_or_default();
                let (at, turn) = parent_tr.local_pose(&own);
                Link {
                    child,
                    parent,
                    above,
                    at,
                    turn,
                    seen: pose(&own),
                    seen_parent: pose(&parent_tr),
                }
            };
            let link = link.filter(|l| l.parent == parent);
            self.links
                .push(link.map_or_else(new, |l| Link { above, ..l }));
        }
        self.parents = count;
    }

    /// Puts every child where its parent takes it. What the game has moved itself stays there, and
    /// what nobody has moved is not touched.
    pub fn carry(&mut self, world: &mut World) {
        self.learn(world);
        let since = std::mem::replace(&mut self.tick, world.tick());
        let transforms = world.column::<TransformComponent>();
        let Some(transforms) = transforms.filter(|t| t.has_changes(since)) else {
            return;
        };
        let bodies = world.column::<RigidBody>();
        let walkers = world.column::<CharacterController>();
        let is_body = |e: Entity| bodies.is_some_and(|b| b.get(e).is_some());
        let mut out = Vec::new();
        for i in 0..self.links.len() {
            let (earlier, rest) = self.links.split_at_mut(i);
            let link = &mut rest[0];
            let above = earlier.get(link.above as usize);
            let parent =
                above.map_or_else(|| transforms.get(link.parent).map(pose), |l| Some(l.seen));
            let (Some(tr), Some(parent)) = (transforms.get(link.child), parent) else {
                continue;
            };
            let now = pose(tr);
            if now == link.seen && parent == link.seen_parent {
                continue;
            }
            let walks = walkers.is_some_and(|w| w.get(link.child).is_some());
            let own_way = walks || is_body(link.child) && moving_body(world, link.child).is_some();
            let next = link.follow(now, parent, own_way);
            if next != now {
                out.push((link.child, next));
            }
        }
        let tick = world.tick();
        if let Some(transforms) = world.column_mut::<TransformComponent>() {
            for (child, next) in out {
                if let Some(tr) = transforms.get_mut(child, tick) {
                    (tr.position, tr.rotation) = next;
                }
            }
        }
    }
}

impl Link {
    /// Brings the link up to date and returns where the child belongs now.
    fn follow(&mut self, now: Pose, parent: Pose, own_way: bool) -> Pose {
        let (mut tr, frame) = (posed(now), posed(parent));
        // Place and rotation separately: the game may turn a door and move the house at once.
        let stays = (
            own_way || now.0 != self.seen.0,
            own_way || now.1 != self.seen.1,
        );
        if stays.0 || stays.1 {
            let (at, turn) = frame.local_pose(&tr);
            self.at = if stays.0 { at } else { self.at };
            self.turn = if stays.1 { turn } else { self.turn };
        }
        if parent != self.seen_parent {
            tr.set_local_pose(&frame, (self.at, self.turn));
        }
        let next = pose(&tr);
        self.seen_parent = parent;
        self.seen = (
            if stays.0 { now.0 } else { next.0 },
            if stays.1 { now.1 } else { next.1 },
        );
        self.seen
    }
}

fn posed((position, rotation): Pose) -> TransformComponent {
    TransformComponent {
        position,
        rotation,
        ..TransformComponent::default()
    }
}
