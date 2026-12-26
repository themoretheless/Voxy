//! Small authored voxel sets. The scene owns durable per-cell occupancy, so
//! checkpoint restore, undo and a fresh launch can all project the same world.
//! A transaction operates on a detached world and publishes a single group to
//! the normal simulation barrier. A rejected edit leaves no second live cache.
use crate::{BoxCollider, CharacterBody, GameplayError, UiElement};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_core::{VoxelPos, WorldEpoch, split_voxel};
use voxy_scene::{NodeId, SceneCommands, SceneGraph};
use voxy_world::{
    BlockDef, BlockRegistry, BlockStateId, ChunkData, CollisionShape, EditSource, EditTxn,
    GeneratedChunk, MaterialId, Occlusion, RenderKind, ResourceKey, Sample, VoxelView, VoxelWrite,
    World, WorldLimits,
};

const MAX_CELLS: usize = 128;
const MAX_CHUNKS: usize = 8;
pub const VOXEL_EDIT_ACTION: &str = "voxy.voxel.edit";

/// A static, unparented unit cube. Its center is (x + 0.5, y + 0.5, z + 0.5).
/// The local active flag is the durable solid/air bit. Empty cells retain their
/// model and collision descriptor, allowing later fills without allocating IDs.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VoxelCell {}

/// Edits authored cells in an inclusive region. Never expands untrusted bounds
/// into a dense volume. A fill covering a character is rejected as a whole.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VoxelEdit {
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub filled: bool,
}

impl VoxelEdit {
    fn contains(self, pos: VoxelPos) -> bool {
        [pos.x, pos.y, pos.z]
            .into_iter()
            .enumerate()
            .all(|(i, x)| (i64::from(self.min[i])..=i64::from(self.max[i])).contains(&x))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoxelEditResult {
    Queued { cells: usize },
    Occupied,
}

type Cells = BTreeMap<VoxelPos, NodeId>;

fn collect_cells(scene: &SceneGraph, capacity: usize) -> Result<Cells, GameplayError> {
    let mut cells = Cells::new();
    let mut chunks = BTreeSet::new();
    for (node, _) in scene.components::<VoxelCell>() {
        if cells.len() >= capacity.min(MAX_CELLS) {
            return Err("voxel cell budget exceeded".into());
        }
        let t = scene.local(node)?;
        if scene.parent(node)?.is_some()
            || t.scale != glam::Vec3::ONE
            || t.rotation != glam::Quat::IDENTITY
            || scene
                .component::<BoxCollider>(node)?
                .map(|b| b.half_extents)
                != Some([0.5; 3])
            || scene.component::<CharacterBody>(node)?.is_some()
            || scene.component::<crate::KinematicBody>(node)?.is_some()
            || scene.component::<crate::LiquidBody>(node)?.is_some()
            || scene.component::<crate::AngularMotion>(node)?.is_some()
            || scene.component::<crate::RigidBody3D>(node)?.is_some()
        {
            return Err("voxel cells require static root unit boxes".into());
        }
        let center = scene.local_translation_f64(node)?;
        let corner = center.floor();
        if !corner.is_finite()
            || corner.abs().max_element() > 8_388_607.0
            || center != corner + glam::DVec3::splat(0.5)
        {
            return Err("voxel cell center must be on the half-unit grid".into());
        }
        let [x, y, z] = corner.as_i64vec3().to_array();
        let pos = VoxelPos { x, y, z };
        if cells.insert(pos, node).is_some() {
            return Err("duplicate voxel cell".into());
        }
        chunks.insert(split_voxel(pos).0);
        if chunks.len() > MAX_CHUNKS {
            return Err("voxel chunk budget exceeded".into());
        }
    }
    Ok(cells)
}

pub(crate) fn validate(scene: &SceneGraph, capacity: usize) -> Result<(), GameplayError> {
    let cells = collect_cells(scene, capacity)?;
    for (node, edit) in scene.components::<VoxelEdit>() {
        if !cells.keys().any(|&p| edit.contains(p)) {
            return Err("voxel edit region contains no authored cell".into());
        }
        if scene
            .component::<UiElement>(node)?
            .and_then(|ui| ui.action.as_deref())
            != Some(VOXEL_EDIT_ACTION)
        {
            return Err("voxel edit requires a voxy.voxel.edit UI action".into());
        }
    }
    for (node, ui) in scene.components::<UiElement>() {
        if ui.action.as_deref() == Some(VOXEL_EDIT_ACTION)
            && scene.component::<VoxelEdit>(node)?.is_none()
        {
            return Err("voxy.voxel.edit requires game.voxel-edit.v1".into());
        }
    }
    Ok(())
}

fn block(key: &str, solid: bool) -> Result<BlockDef, GameplayError> {
    Ok(BlockDef {
        key: ResourceKey::parse(key).map_err(|e| e.to_string())?,
        render: if solid {
            RenderKind::Opaque
        } else {
            RenderKind::Invisible
        },
        occlusion: if solid {
            Occlusion::FullCube
        } else {
            Occlusion::None
        },
        collision: if solid {
            CollisionShape::FullCube
        } else {
            CollisionShape::Empty
        },
        face_materials: [MaterialId(u16::from(solid)); 6],
        translucent_interface_group: None,
        emission: 0,
        blast_resistance: 0,
    })
}

/// Read-only projection of all authored cells at a scene barrier.
#[derive(Debug)]
pub struct SceneVoxels {
    world: World,
    cells: Cells,
    solid: BlockStateId,
}

impl SceneVoxels {
    /// Rebuild from existing scene identities, including inactive cells.
    /// # Errors
    /// Rejects invalid geometry, duplicate cells and world budget failures.
    pub fn snapshot(scene: &SceneGraph) -> Result<Self, GameplayError> {
        let cells = collect_cells(scene, MAX_CELLS)?;
        let solid = block("voxy:solid", true)?;
        let key = solid.key.clone();
        let registry = BlockRegistry::new(vec![block("voxy:air", false)?, solid])
            .map_err(|e| e.to_string())?;
        let solid = registry.find(&key).ok_or("missing solid voxel")?;
        let mut world = World::new(
            WorldEpoch::new(1).expect("nonzero epoch"),
            registry.into(),
            WorldLimits {
                max_writes_per_transaction: MAX_CELLS,
                max_chunks_per_transaction: MAX_CHUNKS,
                max_unloaded_revisions: 0,
            },
        );
        let mut writes = Vec::new();
        for (&pos, &node) in &cells {
            let chunk = split_voxel(pos).0;
            if world.chunk(chunk).is_none() {
                world
                    .insert_generated(GeneratedChunk {
                        pos: chunk,
                        data: ChunkData::uniform(BlockStateId::AIR),
                    })
                    .map_err(|e| e.to_string())?;
            }
            if scene.active_self(node)? {
                writes.push(VoxelWrite { pos, block: solid });
            }
        }
        if !writes.is_empty() {
            world
                .commit(EditTxn {
                    source: EditSource::Replay,
                    expected: vec![],
                    writes,
                })
                .map_err(|e| e.to_string())?;
        }
        Ok(Self {
            world,
            cells,
            solid,
        })
    }

    /// Query with ordinary world coordinates and loaded/unloaded semantics.
    #[must_use]
    pub const fn world(&self) -> &World {
        &self.world
    }

    /// Stages an absolute edit. Repeated writes to the same region in one tick
    /// retain input order, including a fill immediately following a clear.
    /// # Errors
    /// Rejects invalid targets, world transaction failures and full or foreign queues.
    pub fn edit(
        scene: &SceneGraph,
        edit: VoxelEdit,
        commands: &mut SceneCommands,
    ) -> Result<VoxelEditResult, GameplayError> {
        if commands.scene_identity() != scene.identity() {
            return Err("voxel edit targets a different scene".into());
        }
        let mut snapshot = Self::snapshot(scene)?;
        let block = if edit.filled {
            snapshot.solid
        } else {
            BlockStateId::AIR
        };
        let mut writes = Vec::new();
        for &pos in snapshot.cells.keys().filter(|&&p| edit.contains(p)) {
            if edit.filled && character_occupies(scene, pos)? {
                return Ok(VoxelEditResult::Occupied);
            }
            writes.push(VoxelWrite { pos, block });
        }
        if writes.is_empty() {
            return Err("empty voxel edit".into());
        }
        let receipt = snapshot
            .world
            .commit(EditTxn {
                source: EditSource::Player(0),
                expected: vec![],
                writes,
            })
            .map_err(|e| e.to_string())?;
        let mut changes = Vec::new();
        for write in &receipt.inverse.writes {
            let pos = write.pos;
            let Sample::Loaded(current) = snapshot.world.sample(pos) else {
                return Err("missing committed voxel".into());
            };
            let node = *snapshot.cells.get(&pos).ok_or("unknown committed voxel")?;
            changes.push((node, current != BlockStateId::AIR));
        }
        commands.set_active_group(&changes)?;
        Ok(VoxelEditResult::Queued {
            cells: changes.len(),
        })
    }
}

fn character_occupies(scene: &SceneGraph, pos: VoxelPos) -> Result<bool, GameplayError> {
    let center = glam::DVec3::new(pos.x as f64, pos.y as f64, pos.z as f64) + 0.5;
    for (id, body) in scene.active_components::<CharacterBody>() {
        let transform = scene.precise_world_matrix(id)?;
        let half = glam::Vec3::from_array(body.half_extents).as_dvec3();
        let extent = transform.x_axis.truncate().abs() * half.x
            + transform.y_axis.truncate().abs() * half.y
            + transform.z_axis.truncate().abs() * half.z;
        if (transform.w_axis.truncate() - center)
            .abs()
            .cmplt(extent + 0.5)
            .all()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    const CLEAR: VoxelEdit = VoxelEdit {
        min: [-1, 0, -1],
        max: [0, 0, -1],
        filled: false,
    };
    const FILL: VoxelEdit = VoxelEdit {
        filled: true,
        ..CLEAR
    };

    fn cell(scene: &mut SceneGraph, center_x: f32) -> NodeId {
        let node = scene
            .spawn(
                None,
                Transform {
                    translation: glam::vec3(center_x, 0.5, -0.5),
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(node, VoxelCell {}).unwrap();
        scene
            .insert_component(
                node,
                BoxCollider {
                    half_extents: [0.5; 3],
                },
            )
            .unwrap();
        node
    }

    fn check_world(scene: &SceneGraph, filled: bool) {
        let snapshot = SceneVoxels::snapshot(scene).unwrap();
        for x in [-1, 0] {
            let pos = VoxelPos { x, y: 0, z: -1 };
            assert_eq!(
                snapshot.world().sample(pos),
                Sample::Loaded(if filled {
                    snapshot.solid
                } else {
                    BlockStateId::AIR
                })
            );
        }
        assert!(matches!(
            snapshot.world().sample(VoxelPos { x: 1, y: 0, z: 0 }),
            Sample::Unloaded { .. }
        ));
    }

    #[test]
    fn edits_cross_negative_chunk_boundary_and_keep_atomic_queue_limits() {
        let mut scene = SceneGraph::new(4);
        cell(&mut scene, -0.5);
        cell(&mut scene, 0.5);
        let mut short = SceneCommands::new(&scene, 1);
        assert!(SceneVoxels::edit(&scene, CLEAR, &mut short).is_err());
        assert!(short.apply(&mut scene).unwrap().is_empty());
        check_world(&scene, true);
        let mut commands = SceneCommands::new(&scene, 4);
        assert_eq!(
            SceneVoxels::edit(&scene, CLEAR, &mut commands).unwrap(),
            VoxelEditResult::Queued { cells: 2 }
        );
        check_world(&scene, true);
        assert_eq!(commands.apply(&mut scene).unwrap(), [Ok(())]);
        check_world(&scene, false);
        SceneVoxels::edit(&scene, FILL, &mut commands).unwrap();
        SceneVoxels::edit(&scene, CLEAR, &mut commands).unwrap();
        assert_eq!(commands.apply(&mut scene).unwrap(), [Ok(()), Ok(())]);
        check_world(&scene, false);
        SceneVoxels::edit(&scene, FILL, &mut commands).unwrap();
        assert_eq!(commands.apply(&mut scene).unwrap(), [Ok(())]);
        check_world(&scene, true);
    }

    #[test]
    fn character_crosses_only_after_edit_and_prevents_fill_until_clear() {
        let mut scene = SceneGraph::new(4);
        cell(&mut scene, -0.5);
        cell(&mut scene, 0.5);
        let actor = scene
            .spawn(
                None,
                Transform {
                    translation: glam::vec3(0.5, 0.5, 1.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                actor,
                CharacterBody {
                    speed: 3.0,
                    gravity: 0.0,
                    half_extents: [0.25; 3],
                    ..Default::default()
                },
            )
            .unwrap();
        let mut physics = crate::CharacterPhysics::new(&scene, 4, 4);
        let mut input = crate::player_input().unwrap();
        input.event(crate::FORWARD, 1.0).unwrap();
        let mut walk = |scene: &mut SceneGraph, steps| {
            for _ in 0..steps {
                physics.fixed_step(scene, &mut input, 1.0 / 60.0).unwrap();
                input.finish_frame();
            }
            scene.local(actor).unwrap().translation.z
        };
        let mut commands = SceneCommands::new(&scene, 2);
        let stopped = walk(&mut scene, 30);
        assert!((0.249..0.26).contains(&stopped), "wall at {stopped}");
        SceneVoxels::edit(&scene, CLEAR, &mut commands).unwrap();
        assert_eq!(commands.apply(&mut scene).unwrap(), [Ok(())]);
        assert!(walk(&mut scene, 15) < -0.4);
        assert_eq!(
            SceneVoxels::edit(&scene, FILL, &mut commands).unwrap(),
            VoxelEditResult::Occupied
        );
        assert!(commands.apply(&mut scene).unwrap().is_empty());
        check_world(&scene, false);
        assert!(walk(&mut scene, 20) < -1.4);
        SceneVoxels::edit(&scene, FILL, &mut commands).unwrap();
        assert_eq!(commands.apply(&mut scene).unwrap(), [Ok(())]);
        check_world(&scene, true);
    }

    #[test]
    fn rejects_duplicate_cells_off_grid_dynamic_and_empty_operations() {
        let mut scene = SceneGraph::new(8);
        let first = cell(&mut scene, -0.5);
        assert!(validate(&scene, 0).is_err());
        let second = cell(&mut scene, -0.5);
        assert!(SceneVoxels::snapshot(&scene).is_err());
        scene.remove_subtree(second).unwrap();
        let invalid = cell(&mut scene, 0.2);
        assert!(SceneVoxels::snapshot(&scene).is_err());
        scene.remove_subtree(invalid).unwrap();
        let mut commands = SceneCommands::new(&scene, 2);
        assert!(
            SceneVoxels::edit(
                &scene,
                VoxelEdit {
                    min: [0, 0, 0],
                    ..CLEAR
                },
                &mut commands
            )
            .is_err()
        );
        scene
            .insert_component(first, CharacterBody::default())
            .unwrap();
        assert!(SceneVoxels::snapshot(&scene).is_err());
    }
}
