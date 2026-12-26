use crate::reflect::{DynamicValue, ReflectError, TypeRegistry};
use crate::scene::EntitySnapshot;
use crate::{Entity, World};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug)]
pub enum EditorCommand {
    Spawn {
        snapshot: EntitySnapshot,
    },
    Despawn {
        entity: Entity,
    },
    InsertComponent {
        entity: Entity,
        component_id: String,
        value: DynamicValue,
    },
    RemoveComponent {
        entity: Entity,
        component_id: String,
    },
    SetField {
        entity: Entity,
        component_id: String,
        field: String,
        new_value: DynamicValue,
        merge_key: Option<u64>,
    },
    Batch(Vec<EditorCommand>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    EntityNotFound(Entity),
    Reflect(ReflectError),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntityNotFound(e) => write!(f, "entity {:?} is not alive", e),
            Self::Reflect(r) => write!(f, "{r}"),
        }
    }
}

impl std::error::Error for CommandError {}

impl From<ReflectError> for CommandError {
    fn from(e: ReflectError) -> Self {
        Self::Reflect(e)
    }
}

struct HistoryEntry {
    forward: EditorCommand,
    inverse: EditorCommand,
    merge: Option<(Entity, String, String, u64)>,
}

/// Unified mutation bus providing atomic validation and Undo/Redo with drag coalescing.
#[derive(Default)]
pub struct CommandBus {
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
}

impl std::fmt::Debug for CommandBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandBus")
            .field("undo_len", &self.undo_stack.len())
            .field("redo_len", &self.redo_stack.len())
            .finish()
    }
}

impl CommandBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn apply(
        &mut self,
        world: &mut World,
        types: &TypeRegistry,
        cmd: EditorCommand,
    ) -> Result<Option<Entity>, CommandError> {
        let merge = match &cmd {
            EditorCommand::SetField {
                entity,
                component_id,
                field,
                merge_key: Some(key),
                ..
            } => Some((*entity, component_id.clone(), field.clone(), *key)),
            _ => None,
        };

        let (inverse, spawned) = exec_command(world, types, &cmd)?;

        if let Some(m) = &merge
            && let Some(top) = self.undo_stack.last_mut()
            && top.merge.as_ref() == Some(m)
        {
            top.forward = cmd;
            self.redo_stack.clear();
            return Ok(spawned);
        }

        self.undo_stack.push(HistoryEntry {
            forward: cmd,
            inverse,
            merge,
        });
        self.redo_stack.clear();
        Ok(spawned)
    }

    pub fn undo(&mut self, world: &mut World, types: &TypeRegistry) -> Result<bool, CommandError> {
        let Some(entry) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let (new_forward, _) = exec_command(world, types, &entry.inverse)?;
        self.redo_stack.push(HistoryEntry {
            forward: new_forward,
            inverse: entry.inverse,
            merge: None,
        });
        Ok(true)
    }

    pub fn redo(&mut self, world: &mut World, types: &TypeRegistry) -> Result<bool, CommandError> {
        let Some(entry) = self.redo_stack.pop() else {
            return Ok(false);
        };
        let (new_inverse, _) = exec_command(world, types, &entry.forward)?;
        self.undo_stack.push(HistoryEntry {
            forward: entry.forward,
            inverse: new_inverse,
            merge: None,
        });
        Ok(true)
    }
}

fn exec_command(
    world: &mut World,
    types: &TypeRegistry,
    cmd: &EditorCommand,
) -> Result<(EditorCommand, Option<Entity>), CommandError> {
    match cmd {
        EditorCommand::Spawn { snapshot } => {
            let entity = world.spawn();
            for (comp_id, val) in &snapshot.components {
                world.insert_reflected(types, entity, comp_id, val)?;
            }
            Ok((EditorCommand::Despawn { entity }, Some(entity)))
        }
        EditorCommand::Despawn { entity } => {
            if !world.is_alive(*entity) {
                return Err(CommandError::EntityNotFound(*entity));
            }
            let mut components = BTreeMap::new();
            for info in types.all_infos() {
                if let Some(val) = world.get_reflected(types, *entity, info.id) {
                    components.insert(info.id.to_string(), val);
                }
            }
            world.despawn(*entity);
            Ok((
                EditorCommand::Spawn {
                    snapshot: EntitySnapshot {
                        saved_id: entity.index,
                        components,
                    },
                },
                None,
            ))
        }
        EditorCommand::InsertComponent {
            entity,
            component_id,
            value,
        } => {
            if !world.is_alive(*entity) {
                return Err(CommandError::EntityNotFound(*entity));
            }
            let prev = world.get_reflected(types, *entity, component_id);
            world.insert_reflected(types, *entity, component_id, value)?;
            let inv = match prev {
                Some(old) => EditorCommand::InsertComponent {
                    entity: *entity,
                    component_id: component_id.clone(),
                    value: old,
                },
                None => EditorCommand::RemoveComponent {
                    entity: *entity,
                    component_id: component_id.clone(),
                },
            };
            Ok((inv, None))
        }
        EditorCommand::RemoveComponent {
            entity,
            component_id,
        } => {
            if !world.is_alive(*entity) {
                return Err(CommandError::EntityNotFound(*entity));
            }
            let old = world
                .remove_reflected(types, *entity, component_id)
                .ok_or_else(|| ReflectError::UnknownType(component_id.clone()))?;
            Ok((
                EditorCommand::InsertComponent {
                    entity: *entity,
                    component_id: component_id.clone(),
                    value: old,
                },
                None,
            ))
        }
        EditorCommand::SetField {
            entity,
            component_id,
            field,
            new_value,
            merge_key,
        } => {
            if !world.is_alive(*entity) {
                return Err(CommandError::EntityNotFound(*entity));
            }
            let ops = types
                .ops(component_id)
                .ok_or_else(|| ReflectError::UnknownType(component_id.clone()))?;
            let old_val = (ops.set_field)(world, *entity, field, new_value)?;
            Ok((
                EditorCommand::SetField {
                    entity: *entity,
                    component_id: component_id.clone(),
                    field: field.clone(),
                    new_value: old_val,
                    merge_key: *merge_key,
                },
                None,
            ))
        }
        EditorCommand::Batch(cmds) => {
            let mut inverses = Vec::with_capacity(cmds.len());
            for c in cmds {
                let (inv, _) = exec_command(world, types, c)?;
                inverses.push(inv);
            }
            inverses.reverse();
            Ok((EditorCommand::Batch(inverses), None))
        }
    }
}
