//! Scene editing operations: objects, the block brush and Undo. Everything goes through the
//! `CommandBus`, so entity and terrain edits share one history.

use crate::{EditorMode, EditorState};
use std::collections::HashSet;
use v2_ecs::{
    BlockEdit, EditorCommand, Entity, MeshRenderer, Name, Parent, Reflect, TransformComponent,
    TypeRegistry, World, capture_entity,
};
use v2_math::{Aabb, Color, DVec3, IVec3, Quat, Ray, Vec2, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, CharacterController, Joint, JointKind, MeshCollider, PickHit,
    RigidBody, SphereCollider, Trigger, collider_bounds, collider_box, moving_body, overlaps,
    pick_entity_or_voxel, pick_zone,
};
use v2_render::Outline;
use v2_ui::UiTextState;
use v2_world::{BlockId, raycast_blocks};

const REACH: f32 = 120.0;

/// Objects offered by the "Add" menu. All but the last two are built-in mesh names.
pub(crate) const OBJECT_KINDS: [&str; 8] = [
    "cube", "sphere", "cylinder", "capsule", "pyramid", "plane", "trigger", "empty",
];

/// What the left mouse button does in the viewport.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Tool {
    #[default]
    Select,
    /// Paints this block; `BlockId::AIR` erases.
    Brush(BlockId),
    /// Ties the selected object to whatever is clicked next.
    Join(JointKind),
    /// Makes the selected object a part of whatever is clicked next.
    Attach,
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

/// Bounds of an object together with everything below it.
pub(crate) fn assembly_bounds(world: &World, entity: Entity) -> Option<Aabb> {
    let mut all = world.descendants(entity);
    all.push(entity);
    let bounds = all.into_iter().filter_map(|e| collider_bounds(world, e));
    bounds.reduce(|a, b| Aabb::new(a.min.min(b.min), a.max.max(b.max)))
}

/// Whether an object is solid only as long as it does not move.
fn is_only_mesh(world: &World, e: Entity) -> bool {
    let is_shape = world.has::<BoxCollider>(e)
        || world.has::<SphereCollider>(e)
        || world.has::<CapsuleCollider>(e);
    world.has::<MeshCollider>(e) && !is_shape && !world.has::<Trigger>(e)
}

impl EditorState {
    /// Applies an undoable change to the edited scene. Objects below a parent are moved and
    /// deleted together with it.
    pub fn apply(&mut self, cmd: EditorCommand) -> Result<Option<Entity>, String> {
        let cmd = self.with_descendants(cmd);
        let (runtime, types) = (&mut self.edit_runtime, &self.ctx.types);
        let done = self.bus.apply(runtime, types, cmd);
        runtime.sync_colliders(&mut self.ctx);
        done.map_err(|e| e.to_string())
    }

    fn with_descendants(&self, cmd: EditorCommand) -> EditorCommand {
        let world = &self.edit_runtime.world;
        let transform_id = TransformComponent::type_info().id;
        let (entity, after) = match &cmd {
            EditorCommand::Despawn { entity } => {
                let mut all = world.descendants(*entity);
                if all.is_empty() {
                    return cmd;
                }
                // Undo runs backwards and so brings the parents back first.
                all.reverse();
                all.push(*entity);
                let all = all.into_iter();
                return EditorCommand::Batch(
                    all.map(|entity| EditorCommand::Despawn { entity })
                        .collect(),
                );
            }
            EditorCommand::SetField {
                entity,
                component_id,
                field,
                new_value,
                ..
            } if component_id == transform_id && field != "scale" => {
                let mut tr = world.get::<TransformComponent>(*entity).copied();
                let set = tr.as_mut().map(|tr| tr.set_field(field, new_value));
                (*entity, tr.filter(|_| set == Some(Ok(()))))
            }
            EditorCommand::InsertComponent {
                entity,
                component_id,
                value,
            } if component_id == transform_id => {
                let mut tr = TransformComponent::default();
                let set = tr.apply_dynamic(value);
                (*entity, set.is_ok().then_some(tr))
            }
            _ => return cmd,
        };
        let (Some(before), Some(after)) = (world.get::<TransformComponent>(entity), after) else {
            return cmd;
        };
        // Children are listed even when nothing moves yet: a drag that starts with this command
        // is undone through its first step.
        let moves = (before.position, before.rotation) != (after.position, after.rotation);
        let mut cmds = vec![cmd];
        for child in world.descendants(entity) {
            let Some(mut tr) = world.get::<TransformComponent>(child).copied() else {
                continue;
            };
            if moves {
                tr.set_local_pose(&after, before.local_pose(&tr));
            }
            for (field, new_value) in [
                ("position", tr.position.to_dynamic()),
                ("rotation", tr.rotation.to_dynamic()),
            ] {
                cmds.push(EditorCommand::SetField {
                    entity: child,
                    component_id: transform_id.into(),
                    field: field.into(),
                    new_value,
                    merge_key: None,
                });
            }
        }
        if cmds.len() == 1 {
            return cmds.remove(0);
        }
        EditorCommand::Batch(cmds)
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
        self.edit_runtime.sync_colliders(&mut self.ctx);

        // Select what came back; never keep a selection that is gone.
        let world = &self.edit_runtime.world;
        if self.mode != EditorMode::Edit {
            return Ok(done);
        }
        let is_new = |e: &Entity| world.is_alive(*e) && !before.contains(e);
        let below_new = |e: Entity| world.get::<Parent>(e).is_some_and(|p| is_new(&p.entity));
        let mut back = world.entities().into_iter().filter(is_new);
        if let Some(e) = back.find(|&e| !below_new(e)) {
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
            // These were started for the object that was selected.
            if matches!(self.tool, Tool::Join(_) | Tool::Attach) {
                self.tool = Tool::Select;
            }
        }
    }

    /// Creates one of `OBJECT_KINDS` on the surface in the middle of the view and selects it.
    pub fn add_object(&mut self, kind: &str) -> Result<Entity, String> {
        if !OBJECT_KINDS.contains(&kind) {
            return Err(format!("unknown object kind `{kind}`"));
        }
        let mut half_extents = Vec3::splat(0.5);
        match kind {
            "plane" => half_extents.y = 0.02,
            "capsule" => half_extents.y = 1.0,
            "trigger" => half_extents = Vec3::ONE,
            _ => {}
        }
        let cell = self.free_cells_in_view((2.0 * half_extents.y).ceil() as i32);
        let position = cell.as_dvec3() + DVec3::new(0.5, half_extents.y as f64, 0.5);

        let mut label = kind.to_string();
        label[..1].make_ascii_uppercase();
        let name = unique_name(&self.edit_runtime.world, &label);
        self.spawn_built(|_, world, e| {
            world.insert(e, Name::new(name));
            world.insert(e, TransformComponent::from_position(position));
            match kind {
                "empty" => return Ok(()),
                "trigger" => drop(world.insert(e, Trigger::default())),
                mesh => {
                    let look = MeshRenderer {
                        mesh: mesh.into(),
                        ..MeshRenderer::default()
                    };
                    world.insert(e, look);
                }
            }
            match kind {
                "sphere" => drop(world.insert(e, SphereCollider::default())),
                "capsule" => drop(world.insert(e, CapsuleCollider::default())),
                _ => {
                    let is_static = true;
                    let collider = BoxCollider {
                        half_extents,
                        is_static,
                    };
                    world.insert(e, collider);
                }
            }
            Ok(())
        })
    }

    /// Copies the selected object with all its components and everything below it next to the
    /// original.
    pub fn duplicate_selected(&mut self) -> Result<Option<Entity>, String> {
        let Some(source) = self.editable_selection() else {
            return Ok(None);
        };
        let types = &self.ctx.types;
        let mut sources = vec![source];
        sources.extend(self.edit_runtime.world.descendants(source));
        let copies = self.edit_runtime.world.reserve(sources.len());
        let world = &self.edit_runtime.world;
        let bounds = assembly_bounds(world, source);
        let width = bounds.map_or(1.0, |b| b.max.x - b.min.x);
        let step = DVec3::new(width.max(1.0) as f64, 0.0, 0.0);
        let copy_of = |e: Entity| Some(copies[sources.iter().position(|&s| s == e)?]);

        let mut cmds = Vec::new();
        for (&from, &entity) in sources.iter().zip(&copies) {
            // Built in a scratch world, because the references to other copies have to change.
            let mut scratch = World::new();
            let e = scratch.spawn();
            for (id, value) in &capture_entity(world, types, from).components {
                let built = scratch.insert_reflected(types, e, id, value);
                built.map_err(|err| err.to_string())?;
            }
            if let Some(name) = scratch.get_mut::<Name>(e).filter(|_| from == source) {
                name.value = unique_name(world, &name.value);
            }
            if let Some(tr) = scratch.get_mut::<TransformComponent>(e) {
                tr.position += step;
            }
            if let Some(joint) = scratch.get_mut::<Joint>(e)
                && (joint.to_world || copy_of(joint.target).is_none())
            {
                *joint = joint.shifted(world, step);
            }
            for info in types.all_infos() {
                if let Some(ops) = types.ops(info.id) {
                    (ops.visit_entities)(&mut scratch, e, &mut |r| *r = copy_of(*r).unwrap_or(*r));
                }
            }
            let snapshot = capture_entity(&scratch, types, e);
            cmds.push(EditorCommand::Respawn { entity, snapshot });
        }
        self.apply(EditorCommand::Batch(cmds))?;
        self.select(Some(copies[0]));
        self.tool = Tool::Select;
        Ok(Some(copies[0]))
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

    /// Lowest of `height` free cells on top of each other in the middle of the view.
    fn free_cells_in_view(&self, height: i32) -> IVec3 {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let ray = self
            .camera
            .screen_ray(Vec2::new(0.5, 0.5), Vec2::new(1.0, 1.0));
        let mut cell = match pick_entity_or_voxel(world, voxels, ray, REACH) {
            Some(PickHit::Voxel(hit)) => hit.block + hit.normal,
            Some(PickHit::Entity {
                distance, normal, ..
            }) => {
                // The first cell that is wholly in front of a wall or on top of a floor.
                (ray.origin + (ray.dir * distance + normal * 0.99).as_dvec3()).floor()
            }
            None => self.camera.target.floor(),
        };
        let occupied = |cell: IVec3| {
            // Shrunk a little so that merely touching neighbours do not count.
            let (center, half) = (unit_box(cell).center().as_dvec3(), Vec3::splat(0.49));
            // Zones are there to have things in them.
            let fills = |e| !world.has::<Trigger>(e) && overlaps(world, e, center, half);
            voxels.is_solid(cell) || world.iter::<TransformComponent>().any(|(e, _)| fills(e))
        };
        for _ in 0..64 {
            if !(0..height).any(|i| occupied(cell + IVec3::new(0, i, 0))) {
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
            Tool::Select | Tool::Join(_) | Tool::Attach => None,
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
        let body = moving_body(world, owner);
        let other = target.and_then(|t| moving_body(world, t));
        if body.is_none() && other.is_none() {
            return Err("one of the joined objects needs a RigidBody that is not static".into());
        }
        if body == other {
            return Err("both objects belong to the same RigidBody".into());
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

    /// Selects the object under the pointer or, when there is none, a zone in front of the terrain.
    pub(crate) fn select_under(&mut self, ray: Ray) {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let found = match pick_entity_or_voxel(world, voxels, ray, REACH) {
            Some(PickHit::Entity { entity, .. }) => Some(entity),
            Some(PickHit::Voxel(hit)) => pick_zone(world, ray, hit.distance),
            None => pick_zone(world, ray, REACH),
        };
        if found.is_some() {
            self.select(found);
        }
    }

    /// Frames in the edited scene: every zone, the selection and the cell under the brush.
    pub(crate) fn outlines(&self, pointer: Option<Ray>) -> Vec<Outline> {
        let world = &self.edit_runtime.world;
        let (marked, zone) = (Color::hex(0x3FB9B0), Color::hex(0xD29922));
        let zones = world.iter::<Trigger>().filter_map(|(e, _)| {
            let (center, rotation, half) = collider_box(world, e)?;
            Some(Outline {
                center,
                rotation,
                half,
                color: if self.selected == Some(e) {
                    marked
                } else {
                    zone
                },
            })
        });
        let mark = match (self.tool, self.selected) {
            (Tool::Brush(_), _) => pointer.and_then(|ray| self.brush_preview(ray)),
            // The frame goes around everything that moves with the object.
            (_, Some(e)) => assembly_bounds(world, e).or_else(|| {
                let tr = world.get::<TransformComponent>(e)?;
                Some(Aabb::from_center_half(
                    tr.position.as_vec3(),
                    tr.scale * 0.6,
                ))
            }),
            (_, None) => None,
        };
        let mark = mark.map(|b| Outline {
            center: b.center().as_dvec3(),
            rotation: Quat::IDENTITY,
            half: b.half_extents(),
            color: marked,
        });
        zones.chain(mark).collect()
    }

    /// Joins the selection to the object or block under the pointer.
    pub(crate) fn join_under(&mut self, ray: Ray, kind: JointKind) -> Result<(), String> {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let Some(owner) = self.editable_selection() else {
            self.tool = Tool::Select;
            return Ok(());
        };
        let (target, distance) = match pick_entity_or_voxel(world, voxels, ray, REACH) {
            Some(PickHit::Entity {
                entity, distance, ..
            }) => (Some(entity), distance),
            Some(PickHit::Voxel(hit)) => (None, hit.distance),
            None => return Ok(()),
        };
        let pivot = ray.origin + (ray.dir * distance).as_dvec3();
        self.join(owner, target, kind, pivot, Vec3::Y)?;
        self.tool = Tool::Select;
        Ok(())
    }

    /// Makes `entity` a part of the rigid body that `to` is or belongs to. It stays where it is.
    pub fn attach(&mut self, entity: Entity, to: Entity) -> Result<(), String> {
        let world = &self.edit_runtime.world;
        if entity == to || world.descendants(entity).contains(&to) {
            return Err("an object cannot become a part of itself".into());
        }
        if !world.has::<TransformComponent>(entity) {
            return Err("a part needs a transform".into());
        }
        if world.has::<CharacterController>(entity) {
            return Err("a character cannot be a part".into());
        }
        if moving_body(world, to).is_none() {
            return Err("parts need an object with a RigidBody that is not static".into());
        }
        let mut parts = world.descendants(entity);
        parts.push(entity);
        if parts.into_iter().any(|e| is_only_mesh(world, e)) {
            return Err("a MeshCollider cannot move: give the part another collider".into());
        }
        let mut cmds = vec![EditorCommand::InsertComponent {
            entity,
            component_id: Parent::type_info().id.into(),
            value: Parent { entity: to }.to_dynamic(),
        }];
        // With a body of its own it would keep moving separately.
        if world.has::<RigidBody>(entity) {
            cmds.push(EditorCommand::RemoveComponent {
                entity,
                component_id: RigidBody::type_info().id.into(),
            });
        }
        self.apply(EditorCommand::Batch(cmds))?;
        self.last_status = "Part attached".into();
        Ok(())
    }

    /// Attaches the selection to the object under the pointer.
    pub(crate) fn attach_under(&mut self, ray: Ray) -> Result<(), String> {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        if let Some(entity) = self.editable_selection() {
            match pick_entity_or_voxel(world, voxels, ray, REACH) {
                Some(PickHit::Entity { entity: to, .. }) => self.attach(entity, to)?,
                Some(PickHit::Voxel(_)) => return Err("a block cannot have parts".into()),
                None => return Ok(()),
            }
        }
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
