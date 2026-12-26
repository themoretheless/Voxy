//! Scene editing operations: objects, the block brush and Undo. Everything goes through the
//! `CommandBus`, so entity and terrain edits share one history.

use crate::{EditorMode, EditorState};
use std::collections::HashSet;
use v2_ecs::{
    BlockEdit, EditorCommand, Entity, MeshRenderer, Name, Reflect, TransformComponent,
    TypeRegistry, World, capture_entity,
};
use v2_math::{Aabb, DVec3, IVec3, Ray, Vec2, Vec3};
use v2_physics::{
    BoxCollider, Joint, JointKind, PickHit, RigidBody, SphereCollider, collider_bounds,
    pick_entity_or_voxel,
};
use v2_ui::UiTextState;
use v2_world::{BlockId, raycast_blocks};

const REACH: f32 = 120.0;

/// Objects offered by the "Add" menu. All but the last are built-in mesh names.
pub(crate) const OBJECT_KINDS: [&str; 6] =
    ["cube", "sphere", "cylinder", "pyramid", "plane", "empty"];

/// What the left mouse button does in the viewport.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Tool {
    #[default]
    Select,
    /// Paints this block; `BlockId::AIR` erases.
    Brush(BlockId),
    /// Ties the selected object to whatever is clicked next.
    Join(JointKind),
}

/// One press-drag-release of the brush. The whole drag stays in the block layer it started on,
/// otherwise every new block would become the surface for the next one and grow at the camera.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stroke {
    id: u64,
    block: BlockId,
    layer: Layer,
    last: IVec3,
}

#[derive(Clone, Copy, Debug)]
struct Layer {
    axis: usize,
    /// Block coordinate of the painted cells along `axis`.
    cell: i32,
    /// World coordinate of the face the pointer slides over.
    plane: f64,
}

fn axes(v: IVec3) -> [i32; 3] {
    [v.x, v.y, v.z]
}

impl Layer {
    fn cell_under(&self, ray: Ray) -> Option<IVec3> {
        let origin = [ray.origin.x, ray.origin.y, ray.origin.z];
        let dir = [ray.dir.x, ray.dir.y, ray.dir.z].map(f64::from);
        let t = (self.plane - origin[self.axis]) / dir[self.axis];
        if !(t > 0.0 && t <= REACH as f64) {
            return None;
        }
        let mut cell = [0, 1, 2].map(|i| (origin[i] + dir[i] * t).floor() as i32);
        cell[self.axis] = self.cell;
        Some(IVec3::new(cell[0], cell[1], cell[2]))
    }
}

/// Cells from `a` to `b` without gaps, so a fast drag leaves a continuous line.
fn line(a: IVec3, b: IVec3) -> Vec<IVec3> {
    let (a, b) = (axes(a), axes(b));
    let steps = (0..3).map(|i| (b[i] - a[i]).abs()).max().unwrap_or(0);
    (0..=steps)
        .map(|s| {
            let t = s as f64 / steps.max(1) as f64;
            let c = [0, 1, 2].map(|i| (a[i] as f64 + (b[i] - a[i]) as f64 * t).round() as i32);
            IVec3::new(c[0], c[1], c[2])
        })
        .collect()
}

fn unit_box(cell: IVec3) -> Aabb {
    Aabb::new(cell.as_vec3(), cell.as_vec3() + Vec3::ONE)
}

/// `Crate` -> `Crate 2` -> `Crate 3`: the first name not used in the scene.
fn unique_name(world: &World, wanted: &str) -> String {
    let used: HashSet<&str> = world
        .iter::<Name>()
        .map(|(_, n)| n.value.as_str())
        .collect();
    if !used.contains(wanted) {
        return wanted.to_string();
    }
    let base = match wanted.rsplit_once(' ') {
        Some((base, n)) if n.parse::<u32>().is_ok() => base,
        _ => wanted,
    };
    (2u32..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !used.contains(name.as_str()))
        .unwrap_or_default()
}

impl EditorState {
    /// Applies an undoable change to the edited scene.
    pub fn apply(&mut self, cmd: EditorCommand) -> Result<Option<Entity>, String> {
        self.bus
            .apply(&mut self.edit_runtime, &self.ctx.types, cmd)
            .map_err(|e| e.to_string())
    }

    pub fn undo(&mut self) -> Result<bool, String> {
        self.travel(true)
    }

    pub fn redo(&mut self) -> Result<bool, String> {
        self.travel(false)
    }

    fn travel(&mut self, back: bool) -> Result<bool, String> {
        self.stroke = None;
        let before: HashSet<Entity> = self.edit_runtime.world.entities().into_iter().collect();
        let (runtime, types) = (&mut self.edit_runtime, &self.ctx.types);
        let done = if back {
            self.bus.undo(runtime, types)
        } else {
            self.bus.redo(runtime, types)
        }
        .map_err(|e| e.to_string())?;

        // Select what came back; never keep a selection that is gone.
        let world = &self.edit_runtime.world;
        if self.mode != EditorMode::Edit {
            return Ok(done);
        }
        if let Some(e) = world.entities().into_iter().find(|e| !before.contains(e)) {
            self.select(Some(e));
        } else if self.selected.is_some_and(|e| !world.is_alive(e)) {
            self.select(None);
        }
        Ok(done)
    }

    pub fn select(&mut self, entity: Option<Entity>) {
        if self.selected != entity {
            self.selected = entity;
            self.text_state = UiTextState::default();
            self.inspector_scroll = 0.0;
        }
    }

    /// Creates one of `OBJECT_KINDS` on the surface in the middle of the view and selects it.
    pub fn add_object(&mut self, kind: &str) -> Result<Entity, String> {
        if !OBJECT_KINDS.contains(&kind) {
            return Err(format!("unknown object kind `{kind}`"));
        }
        let cell = self.free_cell_in_view();
        let mut position = cell.as_dvec3() + DVec3::new(0.5, 0.5, 0.5);
        let mut half_extents = Vec3::splat(0.5);
        if kind == "plane" {
            half_extents.y = 0.02;
            position.y = cell.y as f64 + half_extents.y as f64;
        }

        let mut label = kind.to_string();
        label[..1].make_ascii_uppercase();
        let name = unique_name(&self.edit_runtime.world, &label);
        self.spawn_built(|_, world, e| {
            world.insert(e, Name::new(name));
            world.insert(e, TransformComponent::from_position(position));
            if kind != "empty" {
                world.insert(
                    e,
                    MeshRenderer {
                        mesh: kind.into(),
                        ..MeshRenderer::default()
                    },
                );
                if kind == "sphere" {
                    world.insert(e, SphereCollider::default());
                } else {
                    let is_static = true;
                    world.insert(
                        e,
                        BoxCollider {
                            half_extents,
                            is_static,
                        },
                    );
                }
            }
            Ok(())
        })
    }

    /// Copies the selected object with all its components next to the original.
    pub fn duplicate_selected(&mut self) -> Result<Option<Entity>, String> {
        let Some(source) = self.editable_selection() else {
            return Ok(None);
        };
        let world = &self.edit_runtime.world;
        let snapshot = capture_entity(world, &self.ctx.types, source);
        let name = world
            .get::<Name>(source)
            .map(|n| unique_name(world, &n.value));
        let width = collider_bounds(world, source).map_or(1.0, |b| b.max.x - b.min.x);
        let step = DVec3::new(width.max(1.0) as f64, 0.0, 0.0);
        let joint = world.get::<Joint>(source);
        let joint = joint.map(|j| j.shifted(world, step));
        self.spawn_built(|types, world, e| {
            for (id, value) in &snapshot.components {
                world
                    .insert_reflected(types, e, id, value)
                    .map_err(|err| err.to_string())?;
            }
            if let Some(name) = name {
                world.insert(e, Name::new(name));
            }
            if let Some(tr) = world.get_mut::<TransformComponent>(e) {
                tr.position += step;
            }
            if let Some(joint) = joint {
                world.insert(e, joint);
            }
            Ok(())
        })
        .map(Some)
    }

    pub fn delete_selected(&mut self) -> Result<bool, String> {
        let Some(entity) = self.editable_selection() else {
            return Ok(false);
        };
        self.apply(EditorCommand::Despawn { entity })?;
        self.select(None);
        Ok(true)
    }

    fn editable_selection(&self) -> Option<Entity> {
        self.selected
            .filter(|&e| self.mode == EditorMode::Edit && self.edit_runtime.world.is_alive(e))
    }

    /// Builds an entity in a scratch world, then spawns it in the scene as one undoable command.
    fn spawn_built(
        &mut self,
        build: impl FnOnce(&TypeRegistry, &mut World, Entity) -> Result<(), String>,
    ) -> Result<Entity, String> {
        let mut scratch = World::new();
        let e = scratch.spawn();
        build(&self.ctx.types, &mut scratch, e)?;
        let snapshot = capture_entity(&scratch, &self.ctx.types, e);
        let entity = self
            .apply(EditorCommand::Spawn { snapshot })?
            .ok_or("spawn created no entity")?;
        self.select(Some(entity));
        self.tool = Tool::Select;
        Ok(entity)
    }

    fn free_cell_in_view(&self) -> IVec3 {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let ray = self
            .camera
            .screen_ray(Vec2::new(0.5, 0.5), Vec2::new(1.0, 1.0));
        let mut cell = match pick_entity_or_voxel(world, voxels, ray, REACH) {
            Some(PickHit::Voxel(hit)) => hit.block + hit.normal,
            Some(PickHit::Entity { distance, .. }) => {
                (ray.origin + (ray.dir * (distance - 0.01)).as_dvec3()).floor()
            }
            None => self.camera.target.floor(),
        };
        let occupied = |cell: IVec3| {
            voxels.is_solid(cell)
                || world.iter::<TransformComponent>().any(|(e, _)| {
                    collider_bounds(world, e).is_some_and(|b| {
                        // Shrunk a little so that merely touching neighbours do not count.
                        Aabb::from_center_half(b.center(), b.half_extents() * 0.98)
                            .intersects(unit_box(cell))
                    })
                })
        };
        for _ in 0..64 {
            if !occupied(cell) {
                break;
            }
            cell.y += 1;
        }
        cell
    }

    fn brush_block(&self) -> Option<BlockId> {
        match self.tool {
            Tool::Brush(_) if self.shift => Some(BlockId::AIR),
            Tool::Brush(block) => Some(block),
            Tool::Select | Tool::Join(_) => None,
        }
    }

    /// Ties `owner` to `target`, or to the world, at `pivot` and keeps both where they are.
    pub fn join(
        &mut self,
        owner: Entity,
        target: Option<Entity>,
        kind: JointKind,
        pivot: DVec3,
        axis: Vec3,
    ) -> Result<(), String> {
        let world = &self.edit_runtime.world;
        let movable = |e: Entity| world.has::<RigidBody>(e);
        if !movable(owner) && !target.is_some_and(movable) {
            return Err("one of the joined objects needs a RigidBody".into());
        }
        let joint = Joint::connect(world, owner, target, kind, pivot, axis)
            .ok_or("an object can only be joined to another object with a transform")?;
        self.apply(EditorCommand::InsertComponent {
            entity: owner,
            component_id: Joint::type_info().id.into(),
            value: joint.to_dynamic(),
        })?;
        self.last_status = format!("{kind:?} joint added");
        Ok(())
    }

    /// Joins the selection to the object or block under the pointer.
    pub(crate) fn join_under(&mut self, ray: Ray, kind: JointKind) -> Result<(), String> {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let Some(owner) = self.editable_selection() else {
            self.tool = Tool::Select;
            return Ok(());
        };
        let (target, distance) = match pick_entity_or_voxel(world, voxels, ray, REACH) {
            Some(PickHit::Entity { entity, distance }) => (Some(entity), distance),
            Some(PickHit::Voxel(hit)) => (None, hit.distance),
            None => return Ok(()),
        };
        let pivot = ray.origin + (ray.dir * distance).as_dvec3();
        self.join(owner, target, kind, pivot, Vec3::Y)?;
        self.tool = Tool::Select;
        Ok(())
    }

    /// Cell the brush would change under the pointer, for the highlight box.
    pub(crate) fn brush_preview(&self, ray: Ray) -> Option<Aabb> {
        let cell = match &self.stroke {
            Some(stroke) => stroke.layer.cell_under(ray),
            None => self
                .brush_start(ray, self.brush_block()?)
                .map(|(_, cell)| cell),
        };
        cell.map(unit_box)
    }

    fn brush_start(&self, ray: Ray, block: BlockId) -> Option<(Layer, IVec3)> {
        let voxels = &self.edit_runtime.voxels;
        let erase = block == BlockId::AIR;
        let hit = raycast_blocks(voxels, ray.origin, ray.dir, REACH, |id| {
            // The eraser also catches water, which is not solid.
            voxels.blocks.is_solid(id) || (erase && id != BlockId::AIR)
        });
        let Some(hit) = hit else {
            // An empty terrain has nothing to build on, so offer the ground plane.
            let empty = voxels
                .chunk_positions()
                .all(|p| voxels.chunk(p).is_none_or(|c| c.is_empty()));
            let ground = Layer {
                axis: 1,
                cell: 0,
                plane: 0.0,
            };
            return ground
                .cell_under(ray)
                .filter(|_| empty && !erase)
                .map(|cell| (ground, cell));
        };
        let axis = axes(hit.normal).iter().position(|&n| n != 0)?;
        let cell = if erase {
            hit.block
        } else {
            hit.block + hit.normal
        };
        let face = axes(hit.block)[axis] + axes(hit.normal)[axis].max(0);
        let layer = Layer {
            axis,
            cell: axes(cell)[axis],
            plane: face as f64,
        };
        Some((layer, cell))
    }

    /// Advances the brush for this frame. `pressed` starts a stroke, `!down` ends it.
    pub(crate) fn update_brush(
        &mut self,
        ray: Ray,
        pressed: bool,
        down: bool,
    ) -> Result<(), String> {
        let mut result = Ok(());
        if pressed {
            self.stroke = None;
            if let Some(block) = self.brush_block()
                && let Some((layer, cell)) = self.brush_start(ray, block)
            {
                let id = self.next_stroke_id();
                self.stroke = Some(Stroke {
                    id,
                    block,
                    layer,
                    last: cell,
                });
                result = self.paint(id, block, &[cell]);
            }
        } else if down
            && let Some(stroke) = self.stroke
            && let Some(cell) = stroke.layer.cell_under(ray)
            && cell != stroke.last
        {
            result = self.paint(stroke.id, stroke.block, &line(stroke.last, cell));
            if let Some(stroke) = &mut self.stroke {
                stroke.last = cell;
            }
        }
        if !down {
            self.stroke = None;
        }
        result
    }

    /// Fills free cells or clears occupied ones; a drag never replaces existing solid blocks.
    fn paint(&mut self, stroke: u64, block: BlockId, cells: &[IVec3]) -> Result<(), String> {
        let voxels = &self.edit_runtime.voxels;
        let edits: Vec<BlockEdit> = cells
            .iter()
            .filter(|&&pos| {
                let old = voxels.get_block(pos);
                old != block && (block == BlockId::AIR || !voxels.blocks.is_solid(old))
            })
            .map(|&pos| BlockEdit {
                pos,
                block: block.0,
            })
            .collect();
        if edits.is_empty() {
            return Ok(());
        }
        self.apply(EditorCommand::SetBlocks { edits, stroke })
            .map(|_| ())
    }

    pub(crate) fn next_stroke_id(&mut self) -> u64 {
        self.last_stroke_id += 1;
        self.last_stroke_id
    }
}
