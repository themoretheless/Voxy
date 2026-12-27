use crate::reflect::{DynamicValue, ReflectError, TypeRegistry};
use crate::scene::{EntitySnapshot, capture_entity};
use crate::{Entity, World};
use std::fmt;
use v2_math::IVec3;

/// One terrain change. Block ids are opaque here; the voxel crate gives them meaning.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockEdit {
    pub pos: IVec3,
    pub block: u16,
}

/// What commands act on: always an ECS world, optionally terrain next to it.
pub trait EditTarget {
    fn world(&mut self) -> &mut World;

    /// Writes a block and returns the previous one, or `None` when there is no terrain.
    fn swap_block(&mut self, _edit: BlockEdit) -> Option<u16> {
        None
    }
}

impl EditTarget for World {
    fn world(&mut self) -> &mut World {
        self
    }
}

#[derive(Clone, Debug)]
pub enum EditorCommand {
    Spawn {
        snapshot: EntitySnapshot,
    },
    Despawn {
        entity: Entity,
    },
    /// Inverse of `Despawn`: restores the entity under its original handle.
    Respawn {
        entity: Entity,
        snapshot: EntitySnapshot,
    },
    /// Edits sharing a `stroke` id become one Undo step.
    SetBlocks {
        edits: Vec<BlockEdit>,
        stroke: u64,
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
    /// One Undo step. Merges with the previous one by its first command.
    Batch(Vec<EditorCommand>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    EntityNotFound(Entity),
    Reflect(ReflectError),
    NoTerrain,
    NoComponent(Entity, String),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoComponent(e, id) => write!(f, "entity #{} has no `{id}`", e.index),
            Self::EntityNotFound(e) => write!(f, "entity {:?} is not alive", e),
            Self::Reflect(r) => write!(f, "{r}"),
            Self::NoTerrain => write!(f, "this world has no terrain to edit"),
        }
    }
}

impl std::error::Error for CommandError {}

impl From<ReflectError> for CommandError {
    fn from(e: ReflectError) -> Self {
        Self::Reflect(e)
    }
}

#[derive(Clone, PartialEq)]
enum MergeKey {
    Field(Entity, String, String, u64),
    Stroke(u64),
}

struct HistoryEntry {
    forward: EditorCommand,
    inverse: EditorCommand,
    merge: Option<MergeKey>,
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

impl HistoryEntry {
    /// Extends this step with a later command that has the same merge key.
    fn absorb(&mut self, cmd: EditorCommand, inverse: EditorCommand) {
        match (&mut self.forward, &mut self.inverse, cmd, inverse) {
            (
                EditorCommand::SetBlocks { edits: forward, .. },
                EditorCommand::SetBlocks {
                    edits: backward, ..
                },
                EditorCommand::SetBlocks { edits: new, .. },
                EditorCommand::SetBlocks { edits: undo, .. },
            ) => {
                forward.extend(new);
                // Undo must run newest to oldest in case a block was edited twice.
                backward.splice(0..0, undo);
            }
            // For a field, the first inverse already holds the value before the drag.
            (forward, _, cmd, _) => *forward = cmd,
        }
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
        target: &mut dyn EditTarget,
        types: &TypeRegistry,
        cmd: EditorCommand,
    ) -> Result<Option<Entity>, CommandError> {
        let first = match &cmd {
            EditorCommand::Batch(cmds) => cmds.first(),
            _ => Some(&cmd),
        };
        let merge = match first {
            Some(EditorCommand::SetField {
                entity,
                component_id,
                field,
                merge_key: Some(key),
                ..
            }) => Some(MergeKey::Field(
                *entity,
                component_id.clone(),
                field.clone(),
                *key,
            )),
            Some(EditorCommand::SetBlocks { stroke, .. }) => Some(MergeKey::Stroke(*stroke)),
            _ => None,
        };

        let (inverse, spawned) = exec_command(target, types, &cmd)?;

        if let Some(m) = &merge
            && let Some(top) = self.undo_stack.last_mut()
            && top.merge.as_ref() == Some(m)
        {
            top.absorb(cmd, inverse);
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

    pub fn undo(
        &mut self,
        target: &mut dyn EditTarget,
        types: &TypeRegistry,
    ) -> Result<bool, CommandError> {
        let Some(entry) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let (new_forward, _) = exec_command(target, types, &entry.inverse)?;
        self.redo_stack.push(HistoryEntry {
            forward: new_forward,
            inverse: entry.inverse,
            merge: None,
        });
        Ok(true)
    }

    pub fn redo(
        &mut self,
        target: &mut dyn EditTarget,
        types: &TypeRegistry,
    ) -> Result<bool, CommandError> {
        let Some(entry) = self.redo_stack.pop() else {
            return Ok(false);
        };
        let (new_inverse, _) = exec_command(target, types, &entry.forward)?;
        self.undo_stack.push(HistoryEntry {
            forward: entry.forward,
            inverse: new_inverse,
            merge: None,
        });
        Ok(true)
    }
}

fn insert_components(
    world: &mut World,
    types: &TypeRegistry,
    entity: Entity,
    snapshot: &EntitySnapshot,
) -> Result<(), CommandError> {
    for (id, value) in &snapshot.components {
        if let Err(e) = world.insert_reflected(types, entity, id, value) {
            world.despawn(entity); // never leave a half-built entity behind
            return Err(e.into());
        }
    }
    Ok(())
}

fn exec_command(
    target: &mut dyn EditTarget,
    types: &TypeRegistry,
    cmd: &EditorCommand,
) -> Result<(EditorCommand, Option<Entity>), CommandError> {
    match cmd {
        EditorCommand::SetBlocks { edits, stroke } => {
            let mut old = Vec::with_capacity(edits.len());
            for &edit in edits {
                let block = target.swap_block(edit).ok_or(CommandError::NoTerrain)?;
                old.push(BlockEdit { block, ..edit });
            }
            old.reverse();
            let inverse = EditorCommand::SetBlocks {
                edits: old,
                stroke: *stroke,
            };
            Ok((inverse, None))
        }
        EditorCommand::Batch(cmds) => {
            let mut inverses = Vec::with_capacity(cmds.len());
            for c in cmds {
                match exec_command(target, types, c) {
                    Ok((inverse, _)) => inverses.push(inverse),
                    Err(e) => {
                        // All or nothing.
                        for inverse in inverses.iter().rev() {
                            exec_command(target, types, inverse)?;
                        }
                        return Err(e);
                    }
                }
            }
            inverses.reverse();
            Ok((EditorCommand::Batch(inverses), None))
        }
        _ => exec_entity_command(target.world(), types, cmd),
    }
}

fn exec_entity_command(
    world: &mut World,
    types: &TypeRegistry,
    cmd: &EditorCommand,
) -> Result<(EditorCommand, Option<Entity>), CommandError> {
    match cmd {
        EditorCommand::Spawn { snapshot } => {
            let entity = world.spawn();
            insert_components(world, types, entity, snapshot)?;
            Ok((EditorCommand::Despawn { entity }, Some(entity)))
        }
        EditorCommand::Respawn { entity, snapshot } => {
            if !world.revive(*entity) {
                return Err(CommandError::EntityNotFound(*entity));
            }
            insert_components(world, types, *entity, snapshot)?;
            Ok((EditorCommand::Despawn { entity: *entity }, Some(*entity)))
        }
        EditorCommand::Despawn { entity } => {
            if !world.is_alive(*entity) {
                return Err(CommandError::EntityNotFound(*entity));
            }
            let snapshot = capture_entity(world, types, *entity);
            world.despawn(*entity);
            Ok((
                EditorCommand::Respawn {
                    entity: *entity,
                    snapshot,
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
            let known = types.info(component_id).is_some();
            let old = world
                .remove_reflected(types, *entity, component_id)
                .ok_or_else(|| match known {
                    true => CommandError::NoComponent(*entity, component_id.clone()),
                    false => ReflectError::UnknownType(component_id.clone()).into(),
                })?;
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
        EditorCommand::SetBlocks { .. } | EditorCommand::Batch(_) => {
            unreachable!("handled above")
        }
    }
}
