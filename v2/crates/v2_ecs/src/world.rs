use crate::Entity;
use crate::entity::EntityAllocator;
use crate::reflect::{DynamicValue, ReflectError, TypeRegistry};
use crate::storage::{AnyStorage, ComponentStorage};
use std::any::TypeId;
use std::collections::HashMap;

/// Sparse-set ECS world with tick-based change detection.
pub struct World {
    allocator: EntityAllocator,
    storages: HashMap<TypeId, Box<dyn AnyStorage>>,
    tick: u64,
}

impl std::fmt::Debug for World {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("World")
            .field("tick", &self.tick)
            .field("entities", &self.entities().len())
            .field("component_types", &self.storages.len())
            .finish()
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        Self {
            allocator: EntityAllocator::default(),
            storages: HashMap::new(),
            tick: 1,
        }
    }

    #[inline]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    #[inline]
    pub fn advance_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1).max(1);
    }

    pub fn spawn(&mut self) -> Entity {
        self.allocator.spawn()
    }

    /// Handles for entities that later `EditorCommand::Respawn`s create, so that commands of one
    /// batch can refer to each other's objects.
    pub fn reserve(&mut self, count: usize) -> Vec<Entity> {
        let entities: Vec<Entity> = (0..count).map(|_| self.spawn()).collect();
        for &entity in &entities {
            self.despawn(entity);
        }
        entities
    }

    /// Revives a despawned entity under its original handle (used by Undo). The entity comes
    /// back without components. Fails if its slot is occupied.
    pub(crate) fn revive(&mut self, entity: Entity) -> bool {
        self.allocator.revive(entity)
    }

    pub fn despawn(&mut self, entity: Entity) -> bool {
        if !self.allocator.despawn(entity) {
            return false;
        }
        for storage in self.storages.values_mut() {
            storage.remove_entity(entity);
        }
        true
    }

    #[inline]
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.allocator.is_alive(entity)
    }

    pub fn entities(&self) -> Vec<Entity> {
        self.allocator.iter_alive().collect()
    }

    pub fn insert<T: 'static + Send + Sync>(&mut self, entity: Entity, value: T) -> Option<T> {
        if !self.allocator.is_alive(entity) {
            return None;
        }
        let tick = self.tick;
        let storage = self
            .storages
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(ComponentStorage::<T>::new()));
        storage
            .as_any_mut()
            .downcast_mut::<ComponentStorage<T>>()
            .expect("storage type mismatch")
            .insert(entity, value, tick)
    }

    pub fn remove<T: 'static + Send + Sync>(&mut self, entity: Entity) -> Option<T> {
        self.storages
            .get_mut(&TypeId::of::<T>())?
            .as_any_mut()
            .downcast_mut::<ComponentStorage<T>>()?
            .remove(entity)
    }

    #[inline]
    pub fn has<T: 'static + Send + Sync>(&self, entity: Entity) -> bool {
        self.get::<T>(entity).is_some()
    }

    #[inline]
    pub fn get<T: 'static + Send + Sync>(&self, entity: Entity) -> Option<&T> {
        if !self.allocator.is_alive(entity) {
            return None;
        }
        self.storages
            .get(&TypeId::of::<T>())?
            .as_any()
            .downcast_ref::<ComponentStorage<T>>()?
            .get(entity)
    }

    #[inline]
    pub fn get_mut<T: 'static + Send + Sync>(&mut self, entity: Entity) -> Option<&mut T> {
        if !self.allocator.is_alive(entity) {
            return None;
        }
        let tick = self.tick;
        self.storages
            .get_mut(&TypeId::of::<T>())?
            .as_any_mut()
            .downcast_mut::<ComponentStorage<T>>()?
            .get_mut(entity, tick)
    }

    pub fn iter<T: 'static + Send + Sync>(&self) -> impl Iterator<Item = (Entity, &T)> {
        self.storages
            .get(&TypeId::of::<T>())
            .and_then(|s| s.as_any().downcast_ref::<ComponentStorage<T>>())
            .into_iter()
            .flat_map(ComponentStorage::iter)
    }

    pub fn iter_mut<T: 'static + Send + Sync>(&mut self) -> impl Iterator<Item = (Entity, &mut T)> {
        let tick = self.tick;
        self.storages
            .get_mut(&TypeId::of::<T>())
            .and_then(|s| s.as_any_mut().downcast_mut::<ComponentStorage<T>>())
            .into_iter()
            .flat_map(move |s| s.iter_mut(tick))
    }

    pub fn added_since<T: 'static + Send + Sync>(&self, since_tick: u64) -> Vec<Entity> {
        self.storages
            .get(&TypeId::of::<T>())
            .and_then(|s| s.as_any().downcast_ref::<ComponentStorage<T>>())
            .map(|s| s.added_since(since_tick))
            .unwrap_or_default()
    }

    pub fn changed_since<T: 'static + Send + Sync>(&self, since_tick: u64) -> Vec<Entity> {
        self.storages
            .get(&TypeId::of::<T>())
            .and_then(|s| s.as_any().downcast_ref::<ComponentStorage<T>>())
            .map(|s| s.changed_since(since_tick))
            .unwrap_or_default()
    }

    pub fn insert_reflected(
        &mut self,
        types: &TypeRegistry,
        entity: Entity,
        component_id: &str,
        value: &DynamicValue,
    ) -> Result<(), ReflectError> {
        let ops = types
            .ops(component_id)
            .ok_or_else(|| ReflectError::UnknownType(component_id.to_string()))?;
        (ops.insert_from_dynamic)(self, entity, value)
    }

    pub fn remove_reflected(
        &mut self,
        types: &TypeRegistry,
        entity: Entity,
        component_id: &str,
    ) -> Option<DynamicValue> {
        let ops = types.ops(component_id)?;
        (ops.remove_dynamic)(self, entity)
    }

    pub fn get_reflected(
        &self,
        types: &TypeRegistry,
        entity: Entity,
        component_id: &str,
    ) -> Option<DynamicValue> {
        let ops = types.ops(component_id)?;
        (ops.extract_dynamic)(self, entity)
    }

    pub fn component_ids_for(&self, types: &TypeRegistry, entity: Entity) -> Vec<&'static str> {
        types
            .all_infos()
            .filter_map(|info| self.get_reflected(types, entity, info.id).map(|_| info.id))
            .collect()
    }
}
