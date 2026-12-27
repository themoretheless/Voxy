//! Prefabs in the edited scene. Placing, making and reverting are single steps of Undo; applying
//! changes a file that other scenes use as well, and so begins a new history.

use crate::EditorState;
use crate::edit::assembly_bounds;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use v2_assets::replace_file;
use v2_ecs::{
    DynamicValue, EditorCommand, Entity, EntitySnapshot, Name, Parent, PrefabInstance, PrefabPart,
    Reflect, TransformComponent, World, WorldSnapshot, capture_scene_snapshot, restore_snapshot,
};
use v2_math::DVec3;
use v2_runtime::prefab::{Instance, Library, Linked, Override, lift, map_refs};
use v2_runtime::{ASSET_DIR, EngineRuntime, SceneDocument};

const PREFAB_DIR: &str = "prefabs";
const PREFAB_SUFFIX: &str = ".prefab.json";
const GONE: &str = "the object does not exist any more";

/// Name of a prefab as people see it.
pub(crate) fn prefab_label(key: &str) -> &str {
    let name = key.rsplit('/').next().unwrap_or(key);
    name.strip_suffix(PREFAB_SUFFIX).unwrap_or(name)
}

fn check_key(key: &str) -> Result<(), String> {
    let is_plain = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.contains('\\');
    match key.ends_with(PREFAB_SUFFIX) && key.split('/').all(is_plain) {
        true => Ok(()),
        false => Err(format!(
            "`{key}` is no path of a prefab like `{PREFAB_DIR}/chair{PREFAB_SUFFIX}`"
        )),
    }
}

impl EditorState {
    fn read_asset(&self) -> impl Fn(&str) -> Result<String, String> {
        |key| self.ctx.read_text(key)
    }

    fn asset_path(&self, key: &str) -> PathBuf {
        self.project_dir.join(ASSET_DIR).join(key)
    }

    /// Asset keys of the prefabs in the project.
    pub fn prefab_keys(&self) -> Vec<String> {
        let dir = std::fs::read_dir(self.asset_path(PREFAB_DIR));
        let names = dir.into_iter().flatten().flatten();
        let names = names.filter_map(|entry| entry.file_name().into_string().ok());
        let keys = names.map(|name| format!("{PREFAB_DIR}/{name}"));
        let mut keys: Vec<_> = keys.filter(|key| check_key(key).is_ok()).collect();
        keys.sort();
        keys
    }

    /// Root of the instance that an object is a part of.
    pub fn instance_of(&self, entity: Entity) -> Option<Entity> {
        let world = &self.edit_runtime.world;
        let root = world.get::<PrefabPart>(entity)?.root;
        let own = world.get::<PrefabPart>(root)?;
        (own.root == root && world.has::<PrefabInstance>(root)).then_some(root)
    }

    fn instance(&self, entity: Entity) -> Result<(Entity, Instance), String> {
        let root = self.instance_of(entity);
        let found = root.and_then(|root| {
            let world = &self.edit_runtime.world;
            let instance = self.library.instance(world, &self.ctx.types, root)?;
            Some((root, instance))
        });
        found.ok_or_else(|| "the object is not part of a prefab instance".into())
    }

    /// How the instance that `entity` belongs to differs from its prefab, by paths of its parts.
    pub fn overrides(&self, entity: Entity) -> Result<BTreeMap<String, Override>, String> {
        Ok(self.instance(entity)?.1.overrides)
    }

    /// Differences of this one object.
    pub(crate) fn own_changes(&self, entity: Entity) -> Vec<(String, Option<String>)> {
        let world = &self.edit_runtime.world;
        let change = self.library.changes(world, &self.ctx.types, entity);
        let change = change.unwrap_or_default();
        let set = change.set.iter().flat_map(|(id, fields)| {
            let fields = fields.keys();
            fields.map(|field| (id.clone(), Some(field.clone())))
        });
        let added = change.added.keys().map(|id| (id.clone(), None));
        set.chain(added).collect()
    }

    /// The edited scene with links to its prefabs.
    pub(crate) fn links(&mut self) -> Result<Linked, String> {
        let scene = capture_scene_snapshot(&self.edit_runtime.world, &self.ctx.types);
        let (ctx, ids) = (&self.ctx, BTreeMap::new());
        let read = |key: &str| ctx.read_text(key);
        self.library.collapse(&scene, &ids, &ctx.types, &read)
    }

    /// Puts another world with the same objects in place of the edited one.
    fn replace_world(
        &mut self,
        runtime: EngineRuntime,
        scene: &WorldSnapshot,
        library: Library,
        entity: Option<Entity>,
    ) -> Option<Entity> {
        let entities = runtime.world.entities();
        let new = |old: Entity| {
            let mut ids = scene.entities.iter();
            let row = ids.position(|e| e.saved_id == old.index)?;
            entities.get(row).copied()
        };
        let (selected, entity) = (self.selected.and_then(new), entity.and_then(new));
        self.edit_runtime = runtime;
        self.library = library;
        self.bus.clear();
        self.stroke = None;
        self.select(selected);
        entity
    }

    /// Builds the scene anew if a prefab file that it uses has changed since. Returns the object
    /// that `entity` is then.
    fn refresh_prefabs(&mut self, entity: Option<Entity>) -> Result<Option<Entity>, String> {
        let is_old = |key: &String| {
            let known = self.library.get(key).map(|p| &p.text);
            (self.ctx.read_text(key)).is_ok_and(|text| Some(&text) != known)
        };
        if !self.library.keys().any(is_old) {
            return Ok(entity);
        }
        let linked = self.links()?;
        let mut library = Library::default();
        let read = |key: &str| {
            let known = self.library.get(key).map(|p| p.text.clone());
            self.ctx.read_text(key).or_else(|e| known.ok_or(e))
        };
        let scene = library.expand(&linked, &self.ctx.types, &read)?;
        let voxels = self.edit_runtime.voxels.clone();
        let runtime = EngineRuntime::from_scene(&mut self.ctx, &scene, voxels)?;
        Ok(self.replace_world(runtime, &scene, library, entity))
    }

    /// The objects of an instance, under the handles that its ids name. Parts without an id get
    /// new handles.
    fn build_instance(
        &mut self,
        instance: &mut Instance,
    ) -> Result<Vec<(Entity, EntitySnapshot)>, String> {
        let prefab = self.library.get(&instance.prefab);
        let prefab = prefab.ok_or("the prefab is not known")?.clone();
        let paths = prefab.parts.iter().map(|p| &p.path);
        let missing: Vec<_> = paths.filter(|p| !instance.ids.contains_key(*p)).collect();
        let world = &mut self.edit_runtime.world;
        let reserved = world.reserve(missing.len());
        for (path, entity) in missing.into_iter().zip(&reserved) {
            instance.ids.insert(path.clone(), entity.index);
        }
        let parent = instance.parent.take();
        let linked = Linked {
            instances: vec![instance.clone()],
            ..Linked::default()
        };
        instance.parent = parent;
        let ctx = &self.ctx;
        let read = |key: &str| ctx.read_text(key);
        let parts = self.library.expand(&linked, &ctx.types, &read)?;
        let all = world.entities().into_iter().chain(reserved);
        let handles: HashMap<u32, Entity> = all.map(|e| (e.index, e)).collect();
        let mut out = Vec::with_capacity(parts.entities.len());
        for mut part in parts.entities {
            for value in part.components.values_mut() {
                map_refs(value, &mut |e| handles.get(&e.index).copied());
            }
            let entity = handles.get(&part.saved_id).copied();
            out.push((entity.ok_or("an object is gone")?, part));
        }
        Ok(out)
    }

    /// Adds an instance of a prefab. Without a position it stands in the middle of the view.
    pub fn place_prefab(&mut self, key: &str, at: Option<DVec3>) -> Result<Entity, String> {
        check_key(key)?;
        self.refresh_prefabs(None)?;
        let ctx = &self.ctx;
        let read = |key: &str| ctx.read_text(key);
        let prefab = self.library.load(key, &ctx.types, &read)?;
        let mut instance = Linked::instance(0, key);
        instance.position = match at {
            Some(at) => at,
            None => {
                let linked = Linked {
                    instances: vec![instance.clone()],
                    ..Linked::default()
                };
                let parts = self.library.expand(&linked, &ctx.types, &read)?;
                let mut scratch = World::new();
                let all = restore_snapshot(&parts, &mut scratch, &ctx.types);
                let all = all.map_err(|e| e.to_string())?;
                let root = all.into_iter().find(|&e| scratch.has::<PrefabInstance>(e));
                let bounds = root.and_then(|root| assembly_bounds(&scratch, root));
                let (low, high) = bounds.map_or((0.0, 1.0), |b| (b.min.y, b.max.y));
                let cell = self.free_cells_in_view((high - low).ceil().max(1.0) as i32);
                cell.as_dvec3() + DVec3::new(0.5, -low as f64, 0.5)
            }
        };
        let parts = self.build_instance(&mut instance)?;
        let root = instance.ids[&prefab.root().path];
        let root = parts.iter().find(|(e, _)| e.index == root);
        let root = root.ok_or("the prefab has no root")?.0;
        let spawn = |(entity, snapshot)| EditorCommand::Respawn { entity, snapshot };
        self.apply(EditorCommand::Batch(parts.into_iter().map(spawn).collect()))?;
        self.select(Some(root));
        self.last_status = format!("Placed {}", prefab_label(key));
        Ok(root)
    }

    /// A file name for a prefab made of this object.
    pub(crate) fn free_prefab_key(&self, entity: Entity) -> String {
        let name = self.edit_runtime.world.get::<Name>(entity);
        let name = name.map_or("prefab", |n| n.value.as_str()).to_lowercase();
        let plain = |c: char| if c.is_alphanumeric() { c } else { '_' };
        let name: String = name.chars().map(plain).collect();
        let base = if name.is_empty() { "prefab" } else { &name };
        let names = std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base}_{n}")));
        let mut keys = names.map(|name| format!("{PREFAB_DIR}/{name}{PREFAB_SUFFIX}"));
        let free = keys.find(|key| !self.asset_path(key).exists());
        free.unwrap_or_default()
    }

    /// Writes an object and everything below it to a new file and makes it an instance of that.
    /// Instances below it stay links in the file.
    pub fn make_prefab(&mut self, entity: Entity, key: &str) -> Result<Entity, String> {
        check_key(key)?;
        let path = self.asset_path(key);
        if path.exists() {
            return Err(format!("`{key}` exists already"));
        }
        let root = self.refresh_prefabs(Some(entity))?;
        let world = &self.edit_runtime.world;
        let root = root.filter(|&e| world.is_alive(e)).ok_or(GONE)?;
        let mut objects = vec![root];
        objects.extend(world.descendants(root));
        let (ctx, ids) = (&self.ctx, BTreeMap::new());
        let flat = lift(world, &ctx.types, &objects);
        let read = |k: &str| ctx.read_text(k);
        let linked = self.library.collapse(&flat, &ids, &ctx.types, &read)?;
        let text = linked.to_json();
        let read = |k: &str| match k == key {
            true => Ok(text.clone()),
            false => ctx.read_text(k),
        };
        // Everything as it is on the disk, to see that others will be able to open it.
        Library::default().load(key, &ctx.types, &read)?;
        let mut library = self.library.clone();
        let prefab = library.load(key, &ctx.types, &read)?;
        let folder = path.parent().map(std::fs::create_dir_all);
        folder.transpose().map_err(|e| format!("`{key}`: {e}"))?;
        replace_file(&path, text.as_bytes()).map_err(|e| format!("`{key}`: {e}"))?;
        self.library = library;

        let paths: HashMap<u32, &str> = (prefab.parts.iter())
            .map(|part| (part.id, part.path.as_str()))
            .collect();
        let (instance_id, part_id) = (PrefabInstance::type_info().id, PrefabPart::type_info().id);
        let mut cmds = Vec::new();
        for (&entity, id) in objects.iter().zip(1..) {
            if entity != root && world.has::<PrefabInstance>(entity) {
                cmds.push(EditorCommand::RemoveComponent {
                    entity,
                    component_id: instance_id.into(),
                });
            }
            let path = paths.get(&id).ok_or("a part is missing")?.to_string();
            cmds.push(EditorCommand::InsertComponent {
                entity,
                component_id: part_id.into(),
                value: PrefabPart { root, path }.to_dynamic(),
            });
        }
        let asset = key.to_string();
        cmds.push(EditorCommand::InsertComponent {
            entity: root,
            component_id: instance_id.into(),
            value: PrefabInstance { asset }.to_dynamic(),
        });
        // Parts that hung elsewhere have lost their instance.
        let objects: HashSet<Entity> = objects.into_iter().collect();
        for (entity, part) in world.iter::<PrefabPart>() {
            if objects.contains(&part.root) && !objects.contains(&entity) {
                cmds.push(EditorCommand::RemoveComponent {
                    entity,
                    component_id: part_id.into(),
                });
            }
        }
        self.apply(EditorCommand::Batch(cmds))?;
        self.last_status = format!("Made {key}");
        Ok(root)
    }

    /// Makes an instance equal to its prefab again. It stays where it is and hangs where it hung,
    /// and what hangs on its parts goes with them.
    pub fn revert_prefab(&mut self, entity: Entity) -> Result<(), String> {
        let (root, mut instance) = self.instance(entity)?;
        if instance.overrides.is_empty() {
            return Ok(());
        }
        instance.overrides.clear();
        let parts = self.build_instance(&mut instance)?;
        let world = &self.edit_runtime.world;
        let transform_id = TransformComponent::type_info().id;
        let guests = self.guests(&parts.iter().map(|(part, _)| *part).collect());
        let mut cmds = Vec::new();
        for (entity, snapshot) in &parts {
            let mut snapshot = snapshot.clone();
            if let Some(parent) = world.get::<Parent>(*entity).filter(|_| *entity == root) {
                let id = Parent::type_info().id.to_string();
                snapshot.components.insert(id, parent.to_dynamic());
            }
            let before = world.get::<TransformComponent>(*entity).copied();
            let mut after = TransformComponent::default();
            let place = snapshot.components.get(transform_id);
            let moves = place.is_some_and(|place| after.apply_dynamic(place).is_ok());
            if let Some(before) = before.filter(|before| moves && *before != after) {
                for &guest in guests.get(entity).into_iter().flatten() {
                    let Some(mut tr) = world.get::<TransformComponent>(guest).copied() else {
                        continue;
                    };
                    tr.set_local_pose(&after, before.local_pose(&tr));
                    for (field, value) in [
                        ("position", tr.position.to_dynamic()),
                        ("rotation", tr.rotation.to_dynamic()),
                    ] {
                        cmds.push(set_field(guest, transform_id, field, value));
                    }
                }
            }
            let entity = *entity;
            if world.is_alive(entity) {
                cmds.push(EditorCommand::Despawn { entity });
            }
            cmds.push(EditorCommand::Respawn { entity, snapshot });
        }
        self.apply(EditorCommand::Batch(cmds))?;
        self.last_status = format!("Reverted to {}", prefab_label(&instance.prefab));
        Ok(())
    }

    /// Objects of the scene that hang on parts of an instance, by the part that moves them.
    fn guests(&self, parts: &HashSet<Entity>) -> HashMap<Entity, Vec<Entity>> {
        let world = &self.edit_runtime.world;
        let (mut movers, mut guests) = (HashMap::new(), HashMap::<_, Vec<Entity>>::new());
        // Parents come first.
        for (e, _) in world.outline() {
            let above = world.get::<Parent>(e).and_then(|p| movers.get(&p.entity));
            let mover = if parts.contains(&e) {
                Some(e)
            } else {
                above.copied()
            };
            if let Some(mover) = mover {
                movers.insert(e, mover);
            }
            if let Some(mover) = mover.filter(|m| *m != e) {
                guests.entry(mover).or_default().push(e);
            }
        }
        guests
    }

    /// Takes one field, or a whole component, of a part from the prefab again.
    pub fn revert_value(
        &mut self,
        entity: Entity,
        component: &str,
        field: Option<&str>,
    ) -> Result<(), String> {
        let (_, mut instance) = self.instance(entity)?;
        instance.overrides.clear();
        let parts = self.build_instance(&mut instance)?;
        let part = parts.into_iter().find(|(e, _)| *e == entity);
        let part = part.ok_or("the object is not in the prefab")?.1;
        let value = part.components.get(component).cloned();
        let component_id = component.to_string();
        let cmd = match (value, field) {
            (Some(DynamicValue::Map(fields)), Some(field)) => {
                let value = fields.get(field).cloned().ok_or("no such field")?;
                set_field(entity, component, field, value)
            }
            (Some(value), _) => EditorCommand::InsertComponent {
                entity,
                component_id,
                value,
            },
            (None, _) => EditorCommand::RemoveComponent {
                entity,
                component_id,
            },
        };
        self.apply(cmd)?;
        Ok(())
    }

    /// Writes the differences of an instance into its prefab, for all other instances to follow.
    /// Nothing changes unless this scene and the rest of the project can be opened with it.
    pub fn apply_prefab(&mut self, entity: Entity) -> Result<Entity, String> {
        let entity = self.refresh_prefabs(Some(entity))?.ok_or(GONE)?;
        let (root, mut instance) = self.instance(entity)?;
        if instance.overrides.is_empty() {
            return Ok(root);
        }
        let key = instance.prefab.clone();
        check_key(&key)?;
        let types = &self.ctx.types;
        let (flat, ids) = self.library.absorb(&mut instance, types)?;
        let ctx = &self.ctx;
        let read = |k: &str| ctx.read_text(k);
        let text = self.library.collapse(&flat, &ids, types, &read)?.to_json();

        let mut linked = self.links()?;
        for other in linked.instances.iter_mut().filter(|i| i.id == root.index) {
            other.overrides = instance.overrides.clone();
        }
        let read = |k: &str| match k == key {
            true => Ok(text.clone()),
            false => self.ctx.read_text(k),
        };
        let (types, mut library) = (&self.ctx.types, Library::default());
        let scene = library.expand(&linked, types, &read)?;
        self.check_files(&key, &read)?;
        let voxels = self.edit_runtime.voxels.clone();
        let runtime = EngineRuntime::from_scene(&mut self.ctx, &scene, voxels)?;
        let path = self.asset_path(&key);
        replace_file(&path, text.as_bytes()).map_err(|e| format!("`{key}`: {e}"))?;
        self.dirty = true;
        let root = self.replace_world(runtime, &scene, library, Some(root));
        self.last_status = format!("Applied to {key}");
        root.ok_or_else(|| GONE.into())
    }

    /// Whether all files that could be opened before still can with the new text of `key`.
    fn check_files(
        &self,
        key: &str,
        read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<(), String> {
        let (types, now) = (&self.ctx.types, self.read_asset());
        let (mut old, mut new) = (Library::default(), Library::default());
        for other in self.prefab_keys().iter().filter(|k| *k != key) {
            if let Err(e) = new.load(other, types, read)
                && old.load(other, types, &now).is_ok()
            {
                return Err(e);
            }
        }
        for name in self.scene_names().iter().filter(|n| **n != self.scene) {
            let Ok(text) = std::fs::read_to_string(self.scene_file(name)?) else {
                continue;
            };
            let open =
                |library: &mut Library, read| SceneDocument::open(&text, library, types, read);
            if let Err(e) = open(&mut new, read)
                && open(&mut old, &now).is_ok()
            {
                return Err(format!("scene `{name}`: {e}"));
            }
        }
        Ok(())
    }
}

fn set_field(
    entity: Entity,
    component: &str,
    field: &str,
    new_value: DynamicValue,
) -> EditorCommand {
    EditorCommand::SetField {
        entity,
        component_id: component.into(),
        field: field.into(),
        new_value,
        merge_key: None,
    }
}
