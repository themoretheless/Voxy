//! Scene editing operations: objects, the block brush and Undo. Everything goes through the
//! `CommandBus`, so entity and terrain edits share one history.

use crate::ui::UI_KINDS;
use crate::{EditorMode, EditorState};
use std::collections::{HashMap, HashSet};
use v2_assets::{decompose, is_model_key, split_node};
use v2_audio::{AudioSource, ReverbZone};
use v2_ecs::{
    BlockEdit, Decal, EditorCommand, Entity, FogVolume, Inactive, MeshRenderer, Name, Parent,
    PointLight, PrefabPart, Reflect, SpotLight, Sprite, Tilemap, TransformComponent, TypeRegistry,
    World, capture_entity,
};
use v2_math::{Aabb, Color, DVec3, IVec3, Mat4, Quat, Ray, Vec2, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, CharacterController, Joint, JointKind, MeshCollider, PickHit,
    RigidBody, SphereCollider, Trigger, collider_bounds, collider_box, moving_body, overlaps,
    pick_from_outside, pick_zone,
};
use v2_render::{MeshPool, Outline};
use v2_runtime::{InputAction, MAX_FILL, Terrain};
use v2_ui::UiTextState;
use v2_world::{BlockId, raycast_blocks};

const REACH: f32 = 120.0;

/// Objects offered by the "Add" menu. Up to "plane" they are built-in mesh names.
pub(crate) const OBJECT_KINDS: [&str; 20] = [
    "cube",
    "sphere",
    "cylinder",
    "capsule",
    "pyramid",
    "plane",
    "trigger",
    "empty",
    "input action",
    "sound",
    "room",
    "hall",
    "cave",
    "terrain",
    "sprite",
    "tilemap",
    "point light",
    "spot light",
    "fog",
    "decal",
];

/// Size, absorption, wet, damping and pre-delay of the zones among them.
fn reverb_zone(kind: &str) -> Option<ReverbZone> {
    let (size, absorption, wet, damping, pre_delay) = match kind {
        "room" => ((6.0, 3.0, 6.0), 0.3, 0.2, 0.4, 0.01),
        "hall" => ((14.0, 8.0, 20.0), 0.2, 0.3, 0.3, 0.03),
        "cave" => ((12.0, 6.0, 12.0), 0.1, 0.4, 0.15, 0.02),
        _ => return None,
    };
    Some(ReverbZone {
        size: Vec3::new(size.0, size.1, size.2),
        absorption,
        wet,
        damping,
        pre_delay,
        ..ReverbZone::default()
    })
}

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

/// Box of something that has neither a mesh nor a shape to click on.
struct BareFrame {
    entity: Entity,
    frame: Outline,
    is_fog: bool,
}

impl BareFrame {
    /// Distance at which a ray from outside meets it.
    fn hit(&self, ray: Ray, limit: f32) -> Option<f32> {
        let back = self.frame.rotation.conjugate();
        let origin = back.rotate_vec3((ray.origin - self.frame.center).as_vec3());
        let ray = Ray::new(origin.as_dvec3(), back.rotate_vec3(ray.dir));
        let shape = Aabb::from_center_half(Vec3::ZERO, self.frame.half);
        shape.intersect_ray(ray, limit).filter(|&t| t > 0.0)
    }
}

/// Fog, decals and the lights that are not in a lamp.
fn bare_frames(world: &World) -> impl Iterator<Item = BareFrame> {
    let frame = |entity, half: Vec3, color, is_fog| {
        let tr = world.get::<TransformComponent>(entity)?;
        let frame = Outline {
            center: tr.position,
            rotation: tr.rotation,
            half,
            color,
        };
        Some(BareFrame {
            entity,
            frame,
            is_fog,
        })
    };
    let scaled = |entity, half: Vec3| {
        let tr = world.get::<TransformComponent>(entity);
        tr.map_or(half, |tr| (half * tr.scale).abs())
    };
    let points = world.iter::<PointLight>().map(|(e, l)| (e, l.color));
    let spots = world.iter::<SpotLight>().map(|(e, l)| (e, l.color));
    let is_bare = |&(e, _): &(Entity, Color)| !world.has::<MeshRenderer>(e);
    let lights = points.chain(spots).filter(is_bare);
    let lights = lights.filter_map(move |(e, color)| frame(e, Vec3::splat(0.125), color, false));
    let decals = world.iter::<Decal>().filter_map(move |(e, decal)| {
        let half = Vec3::new(decal.size.x * 0.5, decal.size.y * 0.5, 0.01);
        frame(e, scaled(e, half), Color::hex(0x8B6FD6), false)
    });
    let fogs = world.iter::<FogVolume>().filter_map(move |(e, fog)| {
        let color = Color::hex(0x7F8FA0);
        frame(e, scaled(e, fog.size * 0.5), color, true)
    });
    lights.chain(decals).chain(fogs)
}

/// `Crate` -> `Crate 2` -> `Crate 3`: the first name not used in the scene.
pub(crate) fn unique_name(world: &World, wanted: &str) -> String {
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

/// Name of a model file without folders and ending.
pub(crate) fn model_name(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(name, _)| name)
}

/// Corners of a sprite or a map of tiles.
fn flat_corners(world: &World, entity: Entity) -> Option<[DVec3; 4]> {
    let tr = world.get::<TransformComponent>(entity)?;
    let sprite = world.get::<Sprite>(entity).map(|s| s.corners(tr));
    sprite.or_else(|| Some(world.get::<Tilemap>(entity)?.corners(tr)))
}

/// The sprite or tile seen under a ray, if nothing solid within `reach` hides it.
fn pick_flat(world: &World, ray: Ray, reach: f32) -> Option<Entity> {
    let hit = |entity: Entity| {
        if world.has::<Inactive>(entity) {
            return None;
        }
        let corners = flat_corners(world, entity)?;
        let [a, right, _, up] = corners.map(|p| (p - ray.origin).as_vec3());
        let (right, up) = (right - a, up - a);
        let normal = right.cross(up);
        let distance = a.dot(normal) / ray.dir.dot(normal);
        let p = ray.dir * distance - a;
        let (x, y) = (p.dot(right) / right.length_sq(), p.dot(up) / up.length_sq());
        let is_inside = (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y);
        (is_inside && distance > 0.0 && distance <= reach).then_some((x, y))
    };
    let sprites = world.iter::<Sprite>().filter_map(|(e, s)| {
        hit(e)?;
        Some((s.layer, s.order, e))
    });
    let maps = world.iter::<Tilemap>().filter_map(|(e, m)| {
        let (x, y) = hit(e)?;
        let (x, y) = (x * m.width as f32, y * m.height as f32);
        let cell = y as usize * m.width as usize + x as usize;
        let is_there = m.cells().ok()?.get(cell)?.is_some();
        is_there.then_some((m.layer, m.order, e))
    });
    sprites.chain(maps).max().map(|(_, _, e)| e)
}

/// Bounds of an object together with everything below it.
pub(crate) fn assembly_bounds(world: &World, entity: Entity) -> Option<Aabb> {
    let mut all = world.descendants(entity);
    all.push(entity);
    let of = |e| {
        let flat = flat_corners(world, e).map(|corners| {
            let around = corners.map(DVec3::as_vec3);
            let min = around.into_iter().fold(around[0], Vec3::min);
            Aabb::new(min, around.into_iter().fold(around[0], Vec3::max))
        });
        [collider_bounds(world, e), flat]
    };
    let bounds = all.into_iter().flat_map(of).flatten();
    bounds.reduce(|a, b| Aabb::new(a.min.min(b.min), a.max.max(b.max)))
}

/// Whether an object is solid only as long as it does not move.
fn is_only_mesh(world: &World, e: Entity) -> bool {
    let is_shape = world.has::<BoxCollider>(e)
        || world.has::<SphereCollider>(e)
        || world.has::<CapsuleCollider>(e);
    world.has::<MeshCollider>(e) && !is_shape && !world.has::<Trigger>(e)
}

/// On what objects hang after a command, as far as it says so.
fn new_parents(cmd: &EditorCommand, out: &mut HashMap<Entity, Option<Entity>>) {
    let id = Parent::type_info().id;
    let mut parent = Parent::default();
    let (entity, found) = match cmd {
        EditorCommand::Batch(cmds) => return cmds.iter().for_each(|c| new_parents(c, out)),
        EditorCommand::SetField {
            entity,
            component_id,
            field,
            new_value,
            ..
        } if component_id == id => (entity, parent.set_field(field, new_value).is_ok()),
        EditorCommand::InsertComponent {
            entity,
            component_id,
            value,
        } if component_id == id => (entity, parent.apply_dynamic(value).is_ok()),
        EditorCommand::RemoveComponent {
            entity,
            component_id,
        } if component_id == id => (entity, false),
        EditorCommand::Respawn { entity, snapshot } => {
            let value = snapshot.components.get(id);
            (
                entity,
                value.is_some_and(|v| parent.apply_dynamic(v).is_ok()),
            )
        }
        _ => return,
    };
    out.insert(*entity, found.then_some(parent.entity));
}

impl EditorState {
    /// Applies an undoable change to the edited scene. Objects below a parent are moved and
    /// deleted together with it.
    pub fn apply(&mut self, cmd: EditorCommand) -> Result<Option<Entity>, String> {
        self.check_loops(&cmd)?;
        let cmd = self.with_descendants(cmd);
        let (runtime, types) = (&mut self.edit_runtime, &self.ctx.types);
        let done = self.bus.apply(runtime, types, cmd);
        runtime.sync_derived(&mut self.ctx);
        self.dirty |= done.is_ok();
        done.map_err(|e| e.to_string())
    }

    /// An object that hangs on itself would neither move nor show up in the list as expected.
    fn check_loops(&self, cmd: &EditorCommand) -> Result<(), String> {
        let mut parents = HashMap::new();
        new_parents(cmd, &mut parents);
        let world = &self.edit_runtime.world;
        let above = |e: Entity| {
            let now = || world.get::<Parent>(e).map(|p| p.entity);
            parents.get(&e).copied().unwrap_or_else(now)
        };
        for &start in parents.keys() {
            let (mut seen, mut at) = (HashSet::new(), above(start));
            while let Some(e) = at.filter(|&e| seen.insert(e)) {
                if e == start {
                    let error = "an object cannot hang on itself or on something below it";
                    return Err(error.into());
                }
                at = above(e);
            }
        }
        Ok(())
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
        self.edit_runtime.sync_derived(&mut self.ctx);
        self.dirty |= done;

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
            if let Some(old) = self.selected {
                self.stop_pose(old);
            }
            self.selected = entity;
            self.text_state = UiTextState::default();
            self.inspector_scroll = 0.0;
            // These were started for the object that was selected.
            if matches!(self.tool, Tool::Join(_) | Tool::Attach) {
                self.tool = Tool::Select;
            }
        }
    }

    /// Creates one of `OBJECT_KINDS` on the surface in the middle of the view, or one of `UI_KINDS`
    /// in front of it, and selects it.
    pub fn add_object(&mut self, kind: &str) -> Result<Entity, String> {
        if UI_KINDS.contains(&kind) {
            return self.add_ui(kind);
        }
        if !OBJECT_KINDS.contains(&kind) {
            return Err(format!("unknown object kind `{kind}`"));
        }
        let mut half_extents = Vec3::splat(0.5);
        match kind {
            "plane" => half_extents.y = 0.02,
            "capsule" => half_extents.y = 1.0,
            "trigger" => half_extents = Vec3::ONE,
            "tilemap" => half_extents.y = 1.0,
            "fog" => half_extents.y = 1.5,
            "decal" => half_extents.y = 0.0,
            _ => {}
        }
        let zone = reverb_zone(kind);
        if let Some(zone) = zone {
            half_extents.y = 0.5 * zone.size.y;
        }
        match kind {
            "input action" => return self.add_input_action(),
            "terrain" => return self.add_terrain(),
            _ => {}
        }
        let cell = self.free_cells_in_view((2.0 * half_extents.y).ceil() as i32);
        let height = match kind {
            "point light" => 2.0,
            "spot light" => 3.0,
            "decal" => 0.01,
            _ => half_extents.y as f64,
        };
        let position = cell.as_dvec3() + DVec3::new(0.5, height, 0.5);

        let mut label = kind.to_string();
        label[..1].make_ascii_uppercase();
        let name = unique_name(&self.edit_runtime.world, &label);
        self.spawn_built(|_, world, e| {
            world.insert(e, Name::new(name));
            let mut tr = TransformComponent::from_position(position);
            if matches!(kind, "spot light" | "decal") {
                // The light shines down, and the picture lies on the ground.
                tr.rotation = Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
            }
            world.insert(e, tr);
            if let Some(zone) = zone {
                world.insert(e, zone);
                return Ok(());
            }
            match kind {
                "empty" => return Ok(()),
                "point light" => {
                    world.insert(e, PointLight::default());
                    return Ok(());
                }
                "spot light" => {
                    world.insert(e, SpotLight::default());
                    return Ok(());
                }
                "fog" => {
                    let fog = FogVolume {
                        size: Vec3::new(6.0, 3.0, 6.0),
                        extinction: 0.1,
                        ..FogVolume::default()
                    };
                    world.insert(e, fog);
                    return Ok(());
                }
                "decal" => {
                    world.insert(e, Decal::default());
                    return Ok(());
                }
                "sound" => {
                    let source = AudioSource {
                        looping: true,
                        playing: true,
                        ..AudioSource::default()
                    };
                    world.insert(e, source);
                    return Ok(());
                }
                "sprite" => {
                    world.insert(e, Sprite::default());
                    return Ok(());
                }
                "tilemap" => {
                    let map = Tilemap {
                        width: 4,
                        height: 2,
                        origin: Vec2::new(-2.0, -1.0),
                        tiles: "0 0 0 0 / 0 0 0 0".into(),
                        ..Tilemap::default()
                    };
                    world.insert(e, map);
                    return Ok(());
                }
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

    pub fn model_files(&self) -> Result<Vec<String>, String> {
        let mut files = self.ctx.list_assets()?;
        files.retain(|key| is_model_key(key));
        Ok(files)
    }

    /// Stands a model file on the surface in the middle of the view and selects it.
    pub fn add_model(&mut self, file: &str) -> Result<Entity, String> {
        let bounds = self.ctx.model(file)?.bounds();
        let (min, max) = bounds.ok_or_else(|| format!("`{file}` has nothing to show"))?;
        let cell = self.free_cells_in_view(((max.y - min.y).ceil() as i32).clamp(1, 64));
        let middle = (min + max) * 0.5;
        let corner = Vec3::new(middle.x - 0.5, min.y, middle.z - 0.5);
        let mut label = model_name(file).to_string();
        if let Some(first) = label.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let name = unique_name(&self.edit_runtime.world, &label);
        self.spawn_built(|_, world, e| {
            let place = TransformComponent::from_position(cell.as_dvec3() - corner.as_dvec3());
            world.insert(e, Name::new(name));
            world.insert(e, place);
            let look = MeshRenderer {
                mesh: file.into(),
                base_color: Color::WHITE,
                ..MeshRenderer::default()
            };
            world.insert(e, look);
            world.insert(e, MeshCollider::default());
            Ok(())
        })
    }

    /// Of several only one would be loaded.
    fn add_terrain(&mut self) -> Result<Entity, String> {
        if self.edit_runtime.world.iter::<Terrain>().next().is_some() {
            return Err("the scene has a Terrain already".into());
        }
        self.spawn_built(|_, world, e| {
            world.insert(e, Name::new("Terrain"));
            world.insert(e, Terrain::default());
            Ok(())
        })
    }

    /// It has no place in the world, only a name that no other action has.
    fn add_input_action(&mut self) -> Result<Entity, String> {
        let world = &self.edit_runtime.world;
        let object = unique_name(world, "Input action");
        let is_free = |name: &String| !world.iter::<InputAction>().any(|(_, a)| a.name == *name);
        let names = (1u32..).map(|n| match n {
            1 => "action".to_string(),
            n => format!("action_{n}"),
        });
        let name = names.into_iter().find(is_free).unwrap_or_default();
        self.spawn_built(|_, world, e| {
            world.insert(e, Name::new(object));
            world.insert(e, InputAction::new(&name, "", ""));
            Ok(())
        })
    }

    /// Turns an object that shows a whole model file into a tree with one object for each node of
    /// it. The object itself stays as their parent. Returns how many there are.
    pub fn expand_model(&mut self, entity: Entity) -> Result<usize, String> {
        let world = &self.edit_runtime.world;
        let look = world.get::<MeshRenderer>(entity).cloned();
        let look = look.ok_or("the object shows no model")?;
        let root = world.get::<TransformComponent>(entity);
        let root = root.ok_or("the object has no transform")?.to_transform();
        let file = look.mesh.clone();
        if split_node(&file).1.is_some() {
            return Err("this is already one node of a model".into());
        }
        if MeshPool::is_builtin(&file) {
            return Err("a built-in shape has no nodes".into());
        }
        let model = self.ctx.model(&file)?;
        if model.nodes.is_empty() {
            return Err(format!("`{file}` has no nodes"));
        }
        if !model.skins.is_empty() {
            return Err(format!("the skeleton holds `{file}` together"));
        }
        let name = |(i, name): (usize, &String)| match name.trim() {
            "" => format!("Node {i}"),
            _ => name.clone(),
        };
        let names = model.nodes.iter().map(|n| &n.name).enumerate().map(name);
        let parents = model.nodes.iter().map(|n| n.parent);
        let nodes: Vec<_> = names.zip(parents).collect();
        let shows: Vec<_> = model.nodes.iter().map(|n| !n.parts.is_empty()).collect();
        // Relative to the object, so that nothing is lost far from the origin.
        let base = Mat4::from_trs(Vec3::ZERO, root.rotation, root.scale);
        let places: Vec<_> = model
            .world()
            .iter()
            .map(|m| decompose(&(base * *m)))
            .collect();

        let copies = self.edit_runtime.world.reserve(nodes.len());
        let types = &self.ctx.types;
        let mut cmds = Vec::new();
        for (i, ((name, parent), place)) in nodes.into_iter().zip(places).enumerate() {
            let place = place.filter(|(_, _, scale)| scale.x.min(scale.y).min(scale.z) > 0.0);
            let (translation, rotation, scale) = place.ok_or_else(|| {
                format!("node `{name}` is mirrored, skewed or flat, which an object cannot be")
            })?;
            let mut scratch = World::new();
            let e = scratch.spawn();
            scratch.insert(e, Name::new(name));
            let place = TransformComponent {
                position: root.translation + translation.as_dvec3(),
                rotation,
                scale,
            };
            scratch.insert(e, place);
            let parent = parent.map_or(entity, |p| copies[p]);
            scratch.insert(e, Parent { entity: parent });
            if shows[i] {
                let mesh = format!("{file}#{i}");
                scratch.insert(
                    e,
                    MeshRenderer {
                        mesh,
                        ..look.clone()
                    },
                );
            }
            let snapshot = capture_entity(&scratch, types, e);
            let entity = copies[i];
            cmds.push(EditorCommand::Respawn { entity, snapshot });
        }
        // The collider took its triangles from what the object showed.
        let world = &self.edit_runtime.world;
        if world
            .get::<MeshCollider>(entity)
            .is_some_and(|c| c.mesh.is_empty())
        {
            cmds.push(EditorCommand::SetField {
                entity,
                component_id: MeshCollider::type_info().id.into(),
                field: "mesh".into(),
                new_value: file.to_dynamic(),
                merge_key: None,
            });
        }
        cmds.push(EditorCommand::RemoveComponent {
            entity,
            component_id: MeshRenderer::type_info().id.into(),
        });
        self.apply(EditorCommand::Batch(cmds))?;
        self.select(Some(entity));
        self.last_status = format!("{file}: {} objects", copies.len());
        Ok(copies.len())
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
            // A part without its instance is an ordinary object.
            if (scratch.get::<PrefabPart>(e)).is_some_and(|p| !copies.contains(&p.root)) {
                scratch.remove::<PrefabPart>(e);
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
    pub(crate) fn spawn_built(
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
    pub(crate) fn free_cells_in_view(&self, height: i32) -> IVec3 {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let ray = self
            .camera
            .screen_ray(Vec2::new(0.5, 0.5), Vec2::new(1.0, 1.0));
        let mut cell = match pick_from_outside(world, voxels, ray, REACH) {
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
    /// Lights and decals come first, because they are often on or in something.
    pub(crate) fn select_under(&mut self, ray: Ray) {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let solid = pick_from_outside(world, voxels, ray, REACH);
        let limit = match &solid {
            Some(PickHit::Entity { distance, .. }) => *distance,
            Some(PickHit::Voxel(hit)) => hit.distance,
            None => REACH,
        };
        let nearest = |of_fog: bool, limit| {
            let frames = bare_frames(world).filter(|f| f.is_fog == of_fog);
            let hits = frames.filter_map(|f| Some((f.entity, f.hit(ray, limit)?)));
            hits.min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
        };
        let marked = nearest(false, limit + 0.05).or_else(|| pick_flat(world, ray, limit));
        let found = marked.or_else(|| match solid {
            Some(PickHit::Entity { entity, .. }) => Some(entity),
            _ => pick_zone(world, ray, limit).or_else(|| nearest(true, limit)),
        });
        if found.is_some() {
            self.select(found);
        }
    }

    /// Frames in the edited scene: every zone, the selection and the cell under the brush.
    pub(crate) fn outlines(&self, pointer: Option<Ray>) -> Vec<Outline> {
        let world = &self.edit_runtime.world;
        let (marked, zone) = (Color::hex(0x3FB9B0), Color::hex(0xD29922));
        let (room, fades) = (Color::hex(0x4A5CC8), Color::hex(0x2A3058));
        let rooms = world.iter::<ReverbZone>().filter_map(|(e, zone)| {
            let tr = world.get::<TransformComponent>(e)?;
            let is_selected = self.selected == Some(e);
            let frame = |more: f32, color| Outline {
                center: tr.position,
                rotation: tr.rotation,
                half: zone.size * 0.5 + Vec3::splat(more),
                color,
            };
            let inner = frame(0.0, if is_selected { marked } else { room });
            // Up to there the echo fades.
            let outer = (zone.falloff > 0.0).then(|| frame(zone.falloff, fades));
            Some([Some(inner), outer].into_iter().flatten())
        });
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
        let bare = bare_frames(world).map(|f| Outline {
            color: match self.selected == Some(f.entity) {
                true => marked,
                false => f.frame.color,
            },
            ..f.frame
        });
        let is_framed = |e| bare_frames(world).any(|f| f.entity == e);
        let mark = match (self.tool, self.selected) {
            (Tool::Brush(_), _) => pointer.and_then(|ray| self.brush_preview(ray)),
            // The frame goes around everything that moves with the object.
            // Rooms, lights and the like have a frame already.
            (_, Some(e)) if world.has::<ReverbZone>(e) || is_framed(e) => None,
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
        let all = zones.chain(rooms.flatten()).chain(bare);
        all.chain(mark).collect()
    }

    /// Joins the selection to the object or block under the pointer.
    pub(crate) fn join_under(&mut self, ray: Ray, kind: JointKind) -> Result<(), String> {
        let (world, voxels) = (&self.edit_runtime.world, &self.edit_runtime.voxels);
        let Some(owner) = self.editable_selection() else {
            self.tool = Tool::Select;
            return Ok(());
        };
        let (target, distance) = match pick_from_outside(world, voxels, ray, REACH) {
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
        if world.would_loop(entity, to) {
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
            match pick_from_outside(world, voxels, ray, REACH) {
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
            let empty = voxels.window().is_none()
                && voxels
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
                voxels.can_edit(pos)
                    && old != block
                    && (block == BlockId::AIR || !voxels.blocks.is_solid(old))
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

    /// Fills a box of blocks as one step of Undo and returns how many have changed.
    pub fn fill(&mut self, a: IVec3, b: IVec3, block: BlockId) -> Result<usize, String> {
        let cells = (self.edit_runtime.voxels).fill_cells(a, b, block, MAX_FILL)?;
        let edits = cells.into_iter().map(|pos| BlockEdit {
            pos,
            block: block.0,
        });
        let edits: Vec<_> = edits.collect();
        let count = edits.len();
        if count > 0 {
            let stroke = self.next_stroke_id();
            self.apply(EditorCommand::SetBlocks { edits, stroke })?;
        }
        Ok(count)
    }

    pub(crate) fn next_stroke_id(&mut self) -> u64 {
        self.last_stroke_id += 1;
        self.last_stroke_id
    }
}
