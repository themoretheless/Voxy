/// Generational entity handle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct Entity {
    pub index: u32,
    pub generation: u32,
}

impl Entity {
    pub const INVALID: Self = Self {
        index: u32::MAX,
        generation: 0,
    };

    #[inline]
    pub fn is_valid(self) -> bool {
        self.index != u32::MAX
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct EntityAllocator {
    generations: Vec<u32>,
    alive: Vec<bool>,
    free: Vec<u32>,
}

impl EntityAllocator {
    pub(crate) fn slots(&self) -> usize {
        self.generations.len()
    }

    /// Generations of all slots and the free ones, the next one to be taken last.
    pub(crate) fn parts(&self) -> (&[u32], &[u32]) {
        (&self.generations, &self.free)
    }

    pub(crate) fn from_parts(generations: Vec<u32>, free: Vec<u32>) -> Option<Self> {
        let mut alive = vec![true; generations.len()];
        for &index in &free {
            let slot = alive.get_mut(index as usize)?;
            if !std::mem::take(slot) {
                return None;
            }
        }
        (!generations.contains(&0)).then_some(Self {
            generations,
            alive,
            free,
        })
    }

    /// Who lives in a slot.
    pub(crate) fn living(&self, index: u32) -> Option<Entity> {
        let generation = *self.generations.get(index as usize)?;
        Some(Entity { index, generation }).filter(|&e| self.is_alive(e))
    }

    pub(crate) fn spawn(&mut self) -> Entity {
        if let Some(index) = self.free.pop() {
            self.alive[index as usize] = true;
            Entity {
                index,
                generation: self.generations[index as usize],
            }
        } else {
            let index = self.generations.len() as u32;
            self.generations.push(1);
            self.alive.push(true);
            Entity {
                index,
                generation: 1,
            }
        }
    }

    pub(crate) fn despawn(&mut self, entity: Entity) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        let i = entity.index as usize;
        self.alive[i] = false;
        self.generations[i] = self.generations[i].wrapping_add(1).max(1);
        self.free.push(entity.index);
        true
    }

    /// Brings a despawned handle back, so references to it become valid again.
    pub(crate) fn revive(&mut self, entity: Entity) -> bool {
        let i = entity.index as usize;
        if i >= self.alive.len() || self.alive[i] {
            return false;
        }
        self.free.retain(|&f| f != entity.index);
        self.alive[i] = true;
        self.generations[i] = entity.generation;
        true
    }

    #[inline]
    pub(crate) fn is_alive(&self, entity: Entity) -> bool {
        let i = entity.index as usize;
        i < self.generations.len() && self.alive[i] && self.generations[i] == entity.generation
    }

    pub(crate) fn iter_alive(&self) -> impl Iterator<Item = Entity> + '_ {
        self.alive.iter().enumerate().filter_map(|(i, &a)| {
            a.then_some(Entity {
                index: i as u32,
                generation: self.generations[i],
            })
        })
    }
}
