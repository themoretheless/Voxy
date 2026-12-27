//! What stands between the listener and the sounds around it.

use std::collections::BTreeMap;
use v2_audio::{AudioSource, active_listener, occlusion};
use v2_ecs::{Entity, Inactive, TransformComponent, World};
use v2_math::DVec3;
use v2_physics::objects_between;
use v2_world::{VoxelWorld, blocks_between};

/// Sources that are looked for in one step.
const CHECKS: usize = 16;

#[derive(Clone, Debug, Default)]
pub(crate) struct Hearing {
    step: u64,
    /// The last step in which a source was looked for.
    checked: BTreeMap<Entity, u64>,
}

v2_ecs::pack!(Hearing { step, checked });

impl Hearing {
    /// Those that have waited longest are next, of equals the nearest.
    pub fn update(&mut self, world: &mut World, voxels: &VoxelWorld) {
        let Some((owner, ears, tr)) = active_listener(world) else {
            return;
        };
        if !ears.occlusion {
            return;
        }
        let ear = tr.position;
        self.step += 1;
        self.checked.retain(|&e, _| world.is_alive(e));
        let mut sources: Vec<(u64, f64, Entity, DVec3)> = Vec::new();
        for (e, source) in world.iter::<AudioSource>() {
            if let Some(tr) = world.get::<TransformComponent>(e)
                && source.playing
                && !world.has::<Inactive>(e)
                && source.spatial
                && source.gain > 0.0
            {
                let distance = (tr.position - ear).length();
                if distance < source.max_distance as f64 {
                    let last = self.checked.get(&e).copied().unwrap_or(0);
                    sources.push((last, distance, e, tr.position));
                }
            }
        }
        sources.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        sources.truncate(CHECKS);
        let ends: Vec<_> = sources.iter().map(|s| (s.2, s.3)).collect();
        let objects = objects_between(world, (owner, ear), &ends);
        for ((e, at), objects) in ends.into_iter().zip(objects) {
            let gain = occlusion(objects, blocks_between(voxels, ear, at));
            world.insert(e, gain);
            self.checked.insert(e, self.step);
        }
    }
}
