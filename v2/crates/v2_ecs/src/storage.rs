use crate::Entity;
use std::any::Any;

pub(crate) trait AnyStorage: Any + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn remove_entity(&mut self, entity: Entity);
}

/// Sparse-set storage with per-component added/changed ticks.
#[derive(Debug)]
pub struct ComponentStorage<T: 'static + Send + Sync> {
    dense_entities: Vec<Entity>,
    values: Vec<T>,
    added_ticks: Vec<u64>,
    changed_ticks: Vec<u64>,
    sparse: Vec<Option<usize>>,
}

impl<T: 'static + Send + Sync> Default for ComponentStorage<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static + Send + Sync> ComponentStorage<T> {
    pub fn new() -> Self {
        Self {
            dense_entities: Vec::new(),
            values: Vec::new(),
            added_ticks: Vec::new(),
            changed_ticks: Vec::new(),
            sparse: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn insert(&mut self, entity: Entity, value: T, tick: u64) -> Option<T> {
        let idx = entity.index as usize;
        if idx >= self.sparse.len() {
            self.sparse.resize(idx + 1, None);
        }
        if let Some(dense_idx) = self.sparse[idx]
            && self.dense_entities[dense_idx] == entity
        {
            self.changed_ticks[dense_idx] = tick;
            return Some(std::mem::replace(&mut self.values[dense_idx], value));
        }
        let dense_idx = self.dense_entities.len();
        self.dense_entities.push(entity);
        self.values.push(value);
        self.added_ticks.push(tick);
        self.changed_ticks.push(tick);
        self.sparse[idx] = Some(dense_idx);
        None
    }

    pub fn remove(&mut self, entity: Entity) -> Option<T> {
        let idx = entity.index as usize;
        let dense_idx = (*self.sparse.get(idx)?)?;
        if self.dense_entities[dense_idx] != entity {
            return None;
        }
        self.sparse[idx] = None;
        let last = self.dense_entities.len() - 1;
        let removed = self.values.swap_remove(dense_idx);
        self.dense_entities.swap_remove(dense_idx);
        self.added_ticks.swap_remove(dense_idx);
        self.changed_ticks.swap_remove(dense_idx);
        if dense_idx < last {
            let moved = self.dense_entities[dense_idx];
            self.sparse[moved.index as usize] = Some(dense_idx);
        }
        Some(removed)
    }

    #[inline]
    pub fn get(&self, entity: Entity) -> Option<&T> {
        let dense_idx = (*self.sparse.get(entity.index as usize)?)?;
        if self.dense_entities.get(dense_idx) == Some(&entity) {
            self.values.get(dense_idx)
        } else {
            None
        }
    }

    #[inline]
    pub fn get_mut(&mut self, entity: Entity, tick: u64) -> Option<&mut T> {
        let dense_idx = (*self.sparse.get(entity.index as usize)?)?;
        if self.dense_entities.get(dense_idx) == Some(&entity) {
            self.changed_ticks[dense_idx] = tick;
            self.values.get_mut(dense_idx)
        } else {
            None
        }
    }

    /// Everything with the ticks at which it was added and changed.
    pub(crate) fn iter_ticks(&self) -> impl Iterator<Item = (Entity, [u64; 2], &T)> {
        let ticks = self.added_ticks.iter().zip(&self.changed_ticks);
        let ticks = ticks.map(|(&added, &changed)| [added, changed]);
        self.iter().zip(ticks).map(|((e, v), ticks)| (e, ticks, v))
    }

    pub(crate) fn mark_changed(&mut self, entity: Entity, tick: u64) {
        self.get_mut(entity, tick);
    }

    pub fn iter(&self) -> impl Iterator<Item = (Entity, &T)> {
        self.dense_entities.iter().copied().zip(self.values.iter())
    }

    pub fn iter_mut(&mut self, tick: u64) -> impl Iterator<Item = (Entity, &mut T)> {
        for ct in &mut self.changed_ticks {
            *ct = tick;
        }
        self.dense_entities
            .iter()
            .copied()
            .zip(self.values.iter_mut())
    }

    pub fn added_since(&self, since_tick: u64) -> Vec<Entity> {
        self.dense_entities
            .iter()
            .zip(self.added_ticks.iter())
            .filter_map(|(&e, &t)| (t >= since_tick).then_some(e))
            .collect()
    }

    /// Whether `changed_since` would find anything.
    pub fn has_changes(&self, since_tick: u64) -> bool {
        self.changed_ticks.iter().any(|&t| t >= since_tick)
    }

    pub fn changed_since(&self, since_tick: u64) -> Vec<Entity> {
        self.dense_entities
            .iter()
            .zip(self.changed_ticks.iter())
            .filter_map(|(&e, &t)| (t >= since_tick).then_some(e))
            .collect()
    }
}

impl<T: 'static + Send + Sync> AnyStorage for ComponentStorage<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn remove_entity(&mut self, entity: Entity) {
        let _ = self.remove(entity);
    }
}
