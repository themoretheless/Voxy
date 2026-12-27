//! A world as bytes: with the same handles, in the same order and with the same ticks.

use crate::reflect::Stored;
use crate::{Pack, Packer, TypeRegistry, Unpacker, World};

impl World {
    /// Writes all registered components and what decides which handles come next. What the game
    /// keeps in types that it has not registered is not there.
    pub fn pack(&self, types: &TypeRegistry, to: &mut Packer) {
        let (generations, free) = self.handles();
        self.tick().pack(to);
        to.list(generations.iter().copied());
        to.list(free.iter().copied());
        let columns = types.all_infos().filter_map(|info| {
            let column = (types.ops(info.id)?.column)(self);
            (!column.is_empty()).then_some((info.id, column))
        });
        for (id, column) in columns {
            true.pack(to);
            to.text(id);
            column.pack(to);
        }
        false.pack(to);
    }

    pub fn unpack(types: &TypeRegistry, from: &mut Unpacker) -> Result<Self, String> {
        let damaged = || "the objects are damaged".to_string();
        let handles = from.read().ok_or_else(damaged)?;
        let mut world = Self::with_handles(handles).ok_or_else(damaged)?;
        while from.read().ok_or_else(damaged)? {
            let id: String = from.read().ok_or_else(damaged)?;
            let ops = types.ops(&id);
            let ops = ops.ok_or_else(|| format!("nobody knows the component `{id}`"))?;
            let column: Vec<Stored> = from.read().ok_or_else(damaged)?;
            for (index, ticks, value) in column {
                let entity = world.living(index).ok_or_else(damaged)?;
                (ops.load)(&mut world, entity, &value, ticks)
                    .map_err(|e| format!("`{id}`: {e}"))?;
            }
        }
        Ok(world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Active, DynamicValue, Entity, Name, Parent, TransformComponent};
    use v2_math::Quat;

    fn types() -> TypeRegistry {
        let mut types = TypeRegistry::new();
        crate::register_core_types(&mut types);
        types
    }

    fn bytes(world: &World) -> Vec<u8> {
        let mut to = Packer::default();
        world.pack(&types(), &mut to);
        to.finish()
    }

    fn again(world: &World) -> World {
        World::unpack(&types(), &mut Unpacker::new(&bytes(world))).unwrap()
    }

    /// Four objects in slots that have been used before, not in the order of their names.
    fn world() -> (World, Vec<Entity>) {
        let mut world = World::new();
        let first: Vec<_> = (0..7).map(|_| world.spawn()).collect();
        for i in [4, 1, 5, 2] {
            world.despawn(first[i]);
        }
        let all = vec![world.spawn(), first[6], first[0], world.spawn(), first[3]];
        for (i, &e) in all.iter().enumerate() {
            world.advance_tick();
            world.insert(e, Name::new(format!("{i}")));
            world.insert(e, Parent { entity: first[4] });
        }
        world.remove::<Name>(all[1]);
        world.advance_tick();
        world.get_mut::<Name>(all[2]).unwrap().value = "changed".into();
        (world, all)
    }

    #[test]
    fn a_world_goes_on_as_it_was() {
        let (mut old, all) = world();
        let mut new = again(&old);
        assert_eq!((new.tick(), new.entities()), (old.tick(), old.entities()));
        let names = |w: &World| {
            let names = w.iter::<Name>().map(|(e, n)| (e, n.value.clone()));
            names.collect::<Vec<_>>()
        };
        assert_eq!(names(&new), names(&old));
        assert!(!names(&old).is_sorted());
        for tick in 0..old.tick() + 2 {
            assert_eq!(new.added_since::<Name>(tick), old.added_since::<Name>(tick));
            let changed = old.changed_since::<Name>(tick);
            assert_eq!(new.changed_since::<Name>(tick), changed);
        }
        // Even who points at something that is gone still does.
        let parent = new.get::<Parent>(all[0]).unwrap().entity;
        assert!(parent.is_valid() && !new.is_alive(parent));
        assert_eq!(Some(parent), old.get::<Parent>(all[0]).map(|p| p.entity));
        assert_eq!(bytes(&new), bytes(&old));
        for i in 0..6 {
            if i == 3 {
                old.despawn(all[2]);
                new.despawn(all[2]);
            }
            assert_eq!(new.spawn(), old.spawn(), "{i}");
        }
    }

    #[test]
    fn what_the_editor_refuses_is_kept_too() {
        let mut old = World::new();
        let e = old.spawn();
        let tr = TransformComponent {
            rotation: Quat::new(0.3, 0.0, f32::NAN, 5.0),
            ..TransformComponent::default()
        };
        old.insert(e, tr);
        let new = again(&old);
        let bits = |w: &World| {
            let q = w.get::<TransformComponent>(e).unwrap().rotation;
            [q.x, q.y, q.z, q.w].map(f32::to_bits)
        };
        assert_eq!(bits(&new), bits(&old));
    }

    #[test]
    fn a_damaged_world_is_refused() {
        let types = types();
        let load = |bytes: &[u8]| World::unpack(&types, &mut Unpacker::new(bytes));
        let good = bytes(&world().0);
        for cut in 0..good.len() {
            assert!(load(&good[..cut]).is_err(), "{cut}");
        }
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 0x55;
            let _ = load(&bad);
        }
        let on = DynamicValue::Map([("on".into(), DynamicValue::Bool(true))].into());
        let make = |generations: Vec<u32>, free: Vec<u32>, id: &str, at: Vec<u32>| {
            let mut to = Packer::default();
            (1u64, generations, free, true).pack(&mut to);
            to.text(id);
            to.list(at.into_iter().map(|i| (i, [1u64; 2], on.clone())));
            false.pack(&mut to);
            to.finish()
        };
        let id = <Active as crate::Reflect>::type_info().id;
        assert!(load(&make(vec![1, 1], vec![1], id, vec![0])).is_ok());
        for bad in [
            make(vec![1, 1], vec![1], id, vec![1]),
            make(vec![1, 1], vec![1], id, vec![2]),
            make(vec![1, 1], vec![1], id, vec![0, 0]),
            make(vec![1, 1], vec![1, 1], id, vec![0]),
            make(vec![1, 1], vec![2], id, vec![0]),
            make(vec![0, 1], vec![1], id, vec![0]),
            make(vec![1, 1], vec![1], "core.none", vec![0]),
        ] {
            assert!(load(&bad).is_err());
        }
    }
}
