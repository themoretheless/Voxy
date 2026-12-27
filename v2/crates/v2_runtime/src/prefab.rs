//! Prefab files and the scenes that use them. A file keeps a link to each prefab with what differs
//! from it. `expand` makes ordinary objects of that and `collapse` finds the links again, so the
//! rest of the engine knows nothing but objects.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use v2_ecs::{
    DynamicValue, Entity, EntitySnapshot, JsonValue, Parent, PrefabInstance, PrefabPart, Reflect,
    TransformComponent, TypeRegistry, World, WorldSnapshot, capture_entity, clear_dead_refs,
    dynamic_from_json, dynamic_to_json, parse_json, snapshot_from_value, snapshot_to_value,
    to_json_pretty,
};
use v2_math::{DVec3, Quat};

/// Version of files that may have links.
pub(crate) const LINKED_VERSION: u32 = 3;
const MAX_DEPTH: usize = 32;
const MAX_INSTANCES: usize = 4096;
const MAX_OBJECTS: usize = 65_536;

const TRANSFORM: &str = "core.transform";
const PARENT: &str = "core.parent";
const INSTANCE: &str = "core.prefab";
const PART: &str = "core.prefab_part";
const JOINT: &str = "physics.joint";

pub type Components = BTreeMap<String, DynamicValue>;
/// Reads the text of an asset.
pub type ReadText<'a> = &'a dyn Fn(&str) -> Result<String, String>;

type LoadPrefab<'a> = &'a mut dyn FnMut(&mut Library, &str) -> Result<Arc<Prefab>, String>;
/// Objects of a file: its own, or those of one instance in it.
type Section<'a> = (Option<&'a Instance>, Vec<Part>);

/// How one object of an instance differs from the prefab. References mean objects of the file that
/// the instance is in, places are relative to the root of the instance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Override {
    /// Takes everything below it along.
    pub deleted: bool,
    /// Fields by component.
    pub set: BTreeMap<String, Components>,
    /// Whole components, also in place of one that has no fields.
    pub added: Components,
    pub removed: BTreeSet<String>,
}

/// A linked copy of a prefab.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    /// Begins the paths of its parts when the file is a prefab itself.
    pub id: u32,
    pub prefab: String,
    pub parent: Option<u32>,
    pub position: DVec3,
    pub rotation: Quat,
    /// Ids of the parts in this file, by their paths in the prefab.
    pub ids: BTreeMap<String, u32>,
    pub overrides: BTreeMap<String, Override>,
}

/// Objects and links of one file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linked {
    pub entities: Vec<EntitySnapshot>,
    pub instances: Vec<Instance>,
}

/// One object of a prefab, with those of the prefabs inside of it.
#[derive(Clone, Debug)]
pub struct Part {
    pub path: String,
    /// Id in the file.
    pub id: u32,
    pub components: Components,
}

/// A prefab file with everything that it uses.
#[derive(Debug)]
pub struct Prefab {
    pub text: String,
    pub linked: Linked,
    pub parts: Vec<Part>,
    root: usize,
    by_path: HashMap<String, usize>,
    by_id: HashMap<u32, usize>,
    depth: usize,
    instances: usize,
}

/// The prefabs that a world was built with. Differences are found against these, whatever has
/// happened to the files since.
#[derive(Clone, Debug, Default)]
pub struct Library {
    prefabs: BTreeMap<String, Arc<Prefab>>,
}

/// Place of an instance.
struct Pose {
    position: DVec3,
    rotation: Quat,
}

impl Prefab {
    pub fn part(&self, path: &str) -> Option<&Part> {
        self.by_path.get(path).map(|&i| &self.parts[i])
    }

    pub fn root(&self) -> &Part {
        &self.parts[self.root]
    }

    fn parent(&self, part: usize) -> Option<usize> {
        let id = parent_of(&self.parts[part].components)?;
        self.by_id.get(&id).copied()
    }
}

impl Library {
    pub fn get(&self, key: &str) -> Option<&Arc<Prefab>> {
        self.prefabs.get(key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.prefabs.keys()
    }

    /// The prefab in a file, read unless it is known already.
    pub fn load(
        &mut self,
        key: &str,
        types: &TypeRegistry,
        read: ReadText,
    ) -> Result<Arc<Prefab>, String> {
        self.load_below(key, types, read, &mut Vec::new())
    }

    fn load_below(
        &mut self,
        key: &str,
        types: &TypeRegistry,
        read: ReadText,
        above: &mut Vec<String>,
    ) -> Result<Arc<Prefab>, String> {
        if let Some(known) = self.prefabs.get(key) {
            return Ok(known.clone());
        }
        above.push(key.to_string());
        if above[..above.len() - 1].iter().any(|k| k == key) {
            return Err(format!(
                "prefabs contain each other: {}",
                above.join(" -> ")
            ));
        }
        if above.len() > MAX_DEPTH {
            return Err(format!("prefabs are nested deeper than {MAX_DEPTH}"));
        }
        let prefab = read(key).and_then(|text| self.parse(text, types, read, above));
        let prefab = Arc::new(prefab.map_err(|e| match e.starts_with("prefab") {
            true => e,
            false => format!("prefab `{key}`: {e}"),
        })?);
        above.pop();
        self.prefabs.insert(key.to_string(), prefab.clone());
        Ok(prefab)
    }

    fn parse(
        &mut self,
        text: String,
        types: &TypeRegistry,
        read: ReadText,
        above: &mut Vec<String>,
    ) -> Result<Prefab, String> {
        let value = parse_json(&text).map_err(|e| e.to_string())?;
        let version = value.get("version").and_then(JsonValue::as_f64);
        if version != Some(LINKED_VERSION as f64) {
            return Err("unsupported version".into());
        }
        let linked = Linked::from_value(&value)?;
        let mut depth = 1;
        let mut instances = 0;
        let parts = self.flatten(&linked, types, &mut |library, key| {
            let inner = library.load_below(key, types, read, above)?;
            depth = depth.max(inner.depth + 1);
            instances += inner.instances + 1;
            Ok(inner)
        })?;
        if depth > MAX_DEPTH {
            return Err(format!("prefabs are nested deeper than {MAX_DEPTH}"));
        }
        let mut all = Vec::new();
        for (instance, mut parts) in parts {
            if let Some(instance) = instance {
                for part in &mut parts {
                    part.path = format!("{}/{}", instance.id, part.path);
                }
            }
            all.append(&mut parts);
        }
        let parts = all;
        let by_id = parts.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        let by_path = parts.iter().enumerate().map(|(i, p)| (p.path.clone(), i));
        let mut prefab = Prefab {
            by_path: by_path.collect(),
            text,
            linked,
            parts,
            root: 0,
            by_id,
            depth,
            instances,
        };
        prefab.root = prefab.find_root()?;
        Ok(prefab)
    }

    /// Objects of a file and, for each instance in it, those of the prefab under their ids in the
    /// file. `load` gives the prefabs.
    fn flatten<'a>(
        &mut self,
        linked: &'a Linked,
        types: &TypeRegistry,
        load: LoadPrefab<'_>,
    ) -> Result<Vec<Section<'a>>, String> {
        let (mut objects, mut instances) = (linked.entities.len(), linked.instances.len());
        let mut sources = Vec::with_capacity(linked.instances.len());
        for instance in &linked.instances {
            let source = load(self, &instance.prefab)?;
            // Counted before anything is copied, because nesting multiplies.
            objects += source.parts.len();
            instances += source.instances;
            if objects > MAX_OBJECTS || instances > MAX_INSTANCES {
                return Err(format!(
                    "more than {MAX_OBJECTS} objects or {MAX_INSTANCES} prefab instances"
                ));
            }
            sources.push(source);
        }
        let used = linked.entities.iter().map(|e| e.saved_id);
        let used = used.chain(
            linked
                .instances
                .iter()
                .flat_map(|i| i.ids.values().copied()),
        );
        let mut next_id = used.max().map_or(0, |id| id.saturating_add(1));

        let mut own = Vec::with_capacity(linked.entities.len());
        for entity in &linked.entities {
            let (id, mut components) = (entity.saved_id, entity.components.clone());
            unmark(&mut components);
            let components = typed(types, components).map_err(|e| format!("object #{id}: {e}"))?;
            own.push(Part {
                path: id.to_string(),
                id,
                components,
            });
        }
        let mut out = vec![(None, own)];
        for (instance, source) in linked.instances.iter().zip(&sources) {
            let parts = instance.build(source, types, &mut next_id);
            let parts = parts.map_err(|e| format!("instance of `{}`: {e}", instance.prefab))?;
            out.push((Some(instance), parts));
        }
        Ok(out)
    }

    /// Makes ordinary objects of a scene with links.
    pub fn expand(
        &mut self,
        linked: &Linked,
        types: &TypeRegistry,
        read: ReadText,
    ) -> Result<WorldSnapshot, String> {
        let load = &mut |library: &mut Self, key: &str| library.load(key, types, read);
        let mut entities = Vec::new();
        let mut parents = Vec::new();
        for (instance, parts) in self.flatten(linked, types, load)? {
            parents.extend(instance.and_then(|i| i.parent));
            let root = instance.and_then(|i| self.get(&i.prefab)).map(|p| p.root);
            let root = root.map(|r| parts[r].id);
            for part in parts
                .into_iter()
                .filter(|p| !p.components.contains_key(GONE))
            {
                let mut components = part.components;
                if let (Some(instance), Some(root)) = (instance, root) {
                    mark(
                        &mut components,
                        &instance.prefab,
                        (root, part.id),
                        part.path,
                    );
                }
                entities.push(EntitySnapshot {
                    saved_id: part.id,
                    components,
                });
            }
        }
        // As in a scene without links, so that both make the same world.
        entities.sort_by_key(|e| e.saved_id);
        for id in parents {
            if entities.binary_search_by_key(&id, |e| e.saved_id).is_err() {
                return Err(format!(
                    "a prefab hangs on object #{id}, which is not there"
                ));
            }
        }
        Ok(WorldSnapshot {
            version: 1,
            entities,
        })
    }

    /// Finds the links and differences in the objects of a scene. `ids` renames instances, which
    /// otherwise are called like their roots.
    pub fn collapse(
        &mut self,
        scene: &WorldSnapshot,
        ids: &BTreeMap<u32, u32>,
        types: &TypeRegistry,
        read: ReadText,
    ) -> Result<Linked, String> {
        let objects = scene.entities.iter().map(|e| (e.saved_id, &e.components));
        let objects: HashMap<u32, &Components> = objects.collect();
        let mut members: BTreeMap<u32, Vec<(u32, &str)>> = BTreeMap::new();
        for entity in &scene.entities {
            if let Some((root, path)) = part_of(&entity.components) {
                let all = members.entry(root).or_default();
                all.push((entity.saved_id, path));
            }
        }
        let (mut linked, mut taken) = (Linked::default(), BTreeSet::new());
        for (root, members) in members {
            let asset = objects.get(&root).and_then(|c| asset_of(c));
            let Some(asset) = asset else { continue };
            let prefab = self.load(asset, types, read)?;
            let Some(claimed) = prefab.claim(root, &members) else {
                continue;
            };
            let mut instance =
                prefab.compare(asset, root, &claimed, &|id| objects.get(&id).copied());
            instance.id = ids.get(&root).copied().unwrap_or(root);
            taken.extend(claimed.into_iter().flatten());
            linked.instances.push(instance);
        }
        let rest = scene.entities.iter();
        for entity in rest.filter(|e| !taken.contains(&e.saved_id)) {
            let mut entity = entity.clone();
            unmark(&mut entity.components);
            linked.entities.push(entity);
        }
        Ok(linked)
    }

    /// The instance that an object of a world is the root of, with its differences.
    pub fn instance(&self, world: &World, types: &TypeRegistry, root: Entity) -> Option<Instance> {
        let asset = &world.get::<PrefabInstance>(root)?.asset;
        let prefab = self.get(asset)?;
        let parts = world.iter::<PrefabPart>().filter(|(_, p)| p.root == root);
        let members: Vec<_> = parts.map(|(e, p)| (e.index, p.path.as_str())).collect();
        let entities = world.iter::<PrefabPart>().filter(|(_, p)| p.root == root);
        let objects: HashMap<u32, Components> = entities
            .map(|(e, _)| (e.index, capture(world, types, e)))
            .collect();
        let claimed = prefab.claim(root.index, &members)?;
        Some(prefab.compare(asset, root.index, &claimed, &|id| objects.get(&id)))
    }

    /// Differences of one part alone, which costs little enough to ask for them in every frame.
    pub fn changes(&self, world: &World, types: &TypeRegistry, part: Entity) -> Option<Override> {
        let PrefabPart { root, path } = world.get(part)?;
        let prefab = self.get(&world.get::<PrefabInstance>(*root)?.asset)?;
        let parts = world.iter::<PrefabPart>().filter(|(_, p)| p.root == *root);
        let members: Vec<_> = parts.map(|(e, p)| (e.index, p.path.as_str())).collect();
        let claimed = prefab.claim(root.index, &members)?;
        let i = *prefab.by_path.get(path)?;
        let pose = Pose::of(&capture(world, types, *root));
        let is_part = claimed[i] == Some(part.index);
        is_part.then(|| prefab.change(i, &capture(world, types, part), &pose, &claimed))
    }
}

impl Library {
    /// Objects of the prefab file after the changes of an instance have gone into it, and the names
    /// of the links in it, both for `collapse`. The instance keeps on what outside its parts hang.
    pub fn absorb(
        &self,
        instance: &mut Instance,
        types: &TypeRegistry,
    ) -> Result<(WorldSnapshot, BTreeMap<u32, u32>), String> {
        let prefab = self
            .get(&instance.prefab)
            .ok_or("the prefab is not known")?;
        let changes = std::mem::take(&mut instance.overrides);
        let ids = instance.ids.iter();
        let file_ids: HashMap<u32, u32> = ids
            .filter_map(|(path, &id)| Some((id, prefab.part(path)?.id)))
            .collect();
        let left: BTreeSet<u32> = file_ids.values().copied().collect();
        // Path of the root of each prefab inside of this one, by the name of the link.
        let mut inner = BTreeMap::new();
        for link in &prefab.linked.instances {
            let source = self.get(&link.prefab).ok_or("a prefab is not known")?;
            let root = prefab.part(&format!("{}/{}", link.id, source.root().path));
            let root = root.map(|part| (link, part.id));
            inner.insert(link.id.to_string(), root.filter(|r| left.contains(&r.1)));
        }
        let mut entities = Vec::new();
        for part in prefab.parts.iter().filter(|p| left.contains(&p.id)) {
            let mut components = part.components.clone();
            for value in components.values_mut() {
                map_refs(value, &mut |e| Some(e).filter(|e| left.contains(&e.index)));
            }
            if let Some(change) = changes.get(&part.path) {
                let mut change = change.clone();
                let parent = change.set.get(PARENT).and_then(|p| p.get("entity"));
                let is_inside = |id| file_ids.contains_key(&id);
                if parent.is_some_and(|p| !entity_of(Some(p)).is_some_and(is_inside)) {
                    let mut kept = Override::default();
                    kept.set.extend(change.set.remove_entry(PARENT));
                    instance.overrides.insert(part.path.clone(), kept);
                }
                // Taken off without a trace is the same as hanging on nothing.
                if let Some(id) = change.removed.take(PARENT) {
                    let mut kept = Override::default();
                    kept.removed.insert(id);
                    instance.overrides.insert(part.path.clone(), kept);
                }
                let mut outside = None;
                let values = change.set.values_mut().flat_map(|f| f.values_mut());
                for value in values.chain(change.added.values_mut()) {
                    map_refs(value, &mut |e| {
                        let id = file_ids.get(&e.index).copied();
                        outside = outside.or(id.is_none().then_some(e.index));
                        id.map(|index| Entity {
                            index,
                            generation: 1,
                        })
                    });
                }
                let fail = |e: String| format!("part `{}`: {e}", part.path);
                if let Some(id) = outside {
                    let e = format!("refers to object #{id}, which is not in the prefab");
                    return Err(fail(e));
                }
                components = change.apply(components, types).map_err(fail)?;
            }
            if let Some((link, path)) = part.path.split_once('/')
                && let Some(Some((link, root))) = inner.get(link)
            {
                mark(&mut components, &link.prefab, (*root, part.id), path.into());
            }
            entities.push(EntitySnapshot {
                saved_id: part.id,
                components,
            });
        }
        let names = inner
            .into_values()
            .flatten()
            .map(|(link, root)| (root, link.id));
        let version = 1;
        Ok((WorldSnapshot { version, entities }, names.collect()))
    }
}

/// Copies objects for a file of their own, in the frame of the first one, which hangs on nothing
/// there. Their ids count from one.
pub fn lift(world: &World, types: &TypeRegistry, objects: &[Entity]) -> WorldSnapshot {
    let ids = objects.iter().zip(1..).map(|(&e, id)| (e, id));
    let ids: HashMap<Entity, u32> = ids.collect();
    let mut pose = None;
    let mut entities = Vec::with_capacity(objects.len());
    for e in objects {
        let mut components = capture(world, types, *e);
        for value in components.values_mut() {
            map_refs(value, &mut |e| {
                let index = *ids.get(&e)?;
                Some(Entity {
                    index,
                    generation: 1,
                })
            });
        }
        let is_root = pose.is_none();
        let pose = pose.get_or_insert_with(|| Pose::of(&components));
        pose.enter(&mut components);
        if is_root {
            components.remove(PARENT);
            if let Some(DynamicValue::Map(fields)) = components.get_mut(TRANSFORM) {
                fields.insert("position".into(), DVec3::ZERO.to_dynamic());
                fields.insert("rotation".into(), Quat::IDENTITY.to_dynamic());
            }
        }
        entities.push(EntitySnapshot {
            saved_id: ids[e],
            components,
        });
    }
    WorldSnapshot {
        version: 1,
        entities,
    }
}

/// All components of an object, with references to living ones only.
pub fn capture(world: &World, types: &TypeRegistry, entity: Entity) -> Components {
    let mut components = capture_entity(world, types, entity).components;
    for value in components.values_mut() {
        clear_dead_refs(world, value);
    }
    components
}

impl Prefab {
    /// The one object that hangs on nothing. All others have to hang on it.
    fn find_root(&self) -> Result<usize, String> {
        let mut roots = Vec::new();
        // The part from which each one was reached first, so that nobody goes up a way twice.
        let mut reached = vec![None; self.parts.len()];
        for (i, part) in self.parts.iter().enumerate() {
            if part.components.contains_key(GONE) {
                continue;
            }
            let mut at = i;
            while reached[at].is_none() {
                reached[at] = Some(i);
                let Some(id) = parent_of(&self.parts[at].components) else {
                    roots.push(at);
                    break;
                };
                let above = self.by_id.get(&id).copied();
                let above = above.filter(|&i| !self.parts[i].components.contains_key(GONE));
                at = above.ok_or_else(|| {
                    let path = &self.parts[at].path;
                    format!("part `{path}` hangs on #{id}, which is not there")
                })?;
                if reached[at] == Some(i) {
                    return Err(format!("part `{}` hangs on itself", self.parts[at].path));
                }
            }
        }
        let [root] = roots[..] else {
            let n = roots.len();
            return Err(format!("needs one object that hangs on nothing, has {n}"));
        };
        let pose = Pose::of(&self.parts[root].components);
        if !near(pose.position, DVec3::ZERO, 0.0) || !same_turn(pose.rotation, Quat::IDENTITY) {
            return Err("its root must be at the origin and not turned".into());
        }
        Ok(root)
    }

    /// Which object is which part. None of them when the root is not the one of this prefab.
    fn claim(&self, root: u32, members: &[(u32, &str)]) -> Option<Vec<Option<u32>>> {
        let mut claimed = vec![None; self.parts.len()];
        let is_root = |&(id, path): &(u32, &str)| id == root && path == self.root().path;
        members.iter().find(|m| is_root(m))?;
        claimed[self.root] = Some(root);
        for (id, path) in members {
            if let Some(&i) = self.by_path.get(*path)
                && i != self.root
            {
                claimed[i] = Some(claimed[i].map_or(*id, |other: u32| other.min(*id)));
            }
        }
        Some(claimed)
    }

    /// Finds out how the objects differ from the parts that they are.
    fn compare<'a>(
        &self,
        asset: &str,
        root: u32,
        claimed: &[Option<u32>],
        object: &dyn Fn(u32) -> Option<&'a Components>,
    ) -> Instance {
        let own = object(root);
        let pose = own.map_or_else(Pose::default, Pose::of);
        let mut overrides = BTreeMap::new();
        for (i, part) in self.parts.iter().enumerate() {
            if part.components.contains_key(GONE) {
                continue;
            }
            let Some(now) = claimed[i].and_then(object) else {
                // What hangs on something deleted goes with it.
                if self.parent(i).is_none_or(|p| claimed[p].is_some()) {
                    let deleted = Override {
                        deleted: true,
                        ..Override::default()
                    };
                    overrides.insert(part.path.clone(), deleted);
                }
                continue;
            };
            let change = self.change(i, now, &pose, claimed);
            if change != Override::default() {
                overrides.insert(part.path.clone(), change);
            }
        }
        let ids = self.parts.iter().zip(claimed);
        let ids = ids.filter_map(|(p, id)| Some((p.path.clone(), (*id)?)));
        Instance {
            id: root,
            prefab: asset.to_string(),
            parent: own.and_then(parent_of),
            position: pose.position,
            rotation: pose.rotation,
            ids: ids.collect(),
            overrides,
        }
    }

    /// How an object differs from the part that it is, in an instance that stands at `pose`.
    fn change(
        &self,
        part: usize,
        now: &Components,
        pose: &Pose,
        claimed: &[Option<u32>],
    ) -> Override {
        let id_of = |id: u32| claimed[*self.by_id.get(&id)?];
        let mut now = now.clone();
        unmark(&mut now);
        pose.enter(&mut now);
        let mut before = self.parts[part].components.clone();
        for (id, value) in &mut before {
            // An object whose parent was deleted, but not the object itself, has none on
            // purpose. That has to be said.
            let missing = (id == PARENT).then_some(Entity::INVALID);
            map_refs(value, &mut |e| match id_of(e.index) {
                Some(index) => Some(Entity {
                    index,
                    generation: 1,
                }),
                None => missing,
            });
        }
        if part == self.root {
            before.remove(PARENT);
            now.remove(PARENT);
            let at = |c: &Components| c.get(TRANSFORM).cloned();
            if let (Some(DynamicValue::Map(was)), Some(DynamicValue::Map(is))) =
                (at(&before), now.get_mut(TRANSFORM))
            {
                let place = was.into_iter().filter(|(field, _)| field != "scale");
                is.extend(place);
            }
        }
        difference(&before, &now)
    }
}

impl Instance {
    /// The objects of the instance, in the order of the parts. Deleted ones stay in their place
    /// with the component `GONE`.
    pub fn build(
        &self,
        prefab: &Prefab,
        types: &TypeRegistry,
        next_id: &mut u32,
    ) -> Result<Vec<Part>, String> {
        for path in self.overrides.keys() {
            match prefab.by_path.get(path) {
                Some(&i) if !prefab.parts[i].components.contains_key(GONE) => {}
                _ => {
                    return Err(format!(
                        "an override names part `{path}`, which is not there"
                    ));
                }
            }
        }
        let new_id = |part: &Part| match self.ids.get(&part.path) {
            Some(&id) => Ok(id),
            None if *next_id == u32::MAX => Err("there are no ids left for new parts"),
            None => {
                *next_id += 1;
                Ok(*next_id - 1)
            }
        };
        let ids: Result<Vec<u32>, _> = prefab.parts.iter().map(new_id).collect();
        let ids = ids?;
        let pose = Pose {
            position: self.position,
            rotation: self.rotation,
        };
        let mut out = Vec::with_capacity(ids.len());
        for (part, &id) in prefab.parts.iter().zip(&ids) {
            let mut components = part.components.clone();
            for value in components.values_mut() {
                map_refs(value, &mut |e| {
                    let index = ids[*prefab.by_id.get(&e.index)?];
                    Some(Entity {
                        index,
                        generation: 1,
                    })
                });
            }
            if let Some(change) = self.overrides.get(&part.path) {
                let changed = change.apply(components, types);
                components = changed.map_err(|e| format!("part `{}`: {e}", part.path))?;
            }
            pose.leave(&mut components);
            out.push(Part {
                path: part.path.clone(),
                id,
                components,
            });
        }
        let root = &mut out[prefab.root].components;
        if root.contains_key(GONE) {
            return Err("its root cannot be deleted by an override".into());
        }
        root.remove(PARENT);
        if let Some(index) = self.parent {
            let entity = Entity {
                index,
                generation: 1,
            };
            root.insert(PARENT.into(), Parent { entity }.to_dynamic());
        }
        delete_below(&mut out);
        Ok(out)
    }
}

/// Deletes what hangs on something deleted, and all references to it.
fn delete_below(parts: &mut [Part]) {
    let is_gone = |p: &Part| p.components.contains_key(GONE);
    if !parts.iter().any(is_gone) {
        return;
    }
    let place: HashMap<u32, usize> = parts.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
    let above = |at: usize| place.get(&parent_of(&parts[at].components)?).copied();
    let mut gone: Vec<Option<bool>> = parts.iter().map(|p| is_gone(p).then_some(true)).collect();
    for i in 0..parts.len() {
        let (mut way, mut at) = (Vec::new(), Some(i));
        while let Some(i) = at.filter(|&i| gone[i].is_none()) {
            // Ends a loop, too.
            gone[i] = Some(false);
            way.push(i);
            at = above(i);
        }
        let end = at.and_then(|i| gone[i]);
        way.into_iter().for_each(|i| gone[i] = end.or(Some(false)));
    }
    let gone: Vec<bool> = gone.into_iter().map(|g| g == Some(true)).collect();
    for (i, part) in parts.iter_mut().enumerate() {
        if gone[i] {
            part.components = Components::from([(GONE.to_string(), DynamicValue::Null)]);
            continue;
        }
        for value in part.components.values_mut() {
            let dead = |e: &Entity| place.get(&e.index).is_some_and(|&i| gone[i]);
            map_refs(value, &mut |e| Some(e).filter(|e| !dead(e)));
        }
    }
}

/// Stands for all components of a deleted object.
const GONE: &str = "deleted";

impl Override {
    fn apply(
        &self,
        mut components: Components,
        types: &TypeRegistry,
    ) -> Result<Components, String> {
        if self.deleted {
            return Ok(Components::from([(GONE.to_string(), DynamicValue::Null)]));
        }
        let mut changed = Components::new();
        for id in &self.removed {
            let old = components.remove(id);
            old.ok_or_else(|| format!("has no `{id}` to remove"))?;
        }
        changed.extend(self.added.clone());
        for (id, fields) in &self.set {
            let value = components.get(id).cloned();
            let Some(DynamicValue::Map(mut value)) = value else {
                return Err(format!("has no `{id}` with fields to change"));
            };
            for (field, new) in fields {
                let old = value.get_mut(field);
                *old.ok_or_else(|| format!("`{id}` has no field `{field}`"))? = new.clone();
            }
            changed.insert(id.clone(), DynamicValue::Map(value));
        }
        components.extend(typed(types, changed)?);
        Ok(components)
    }

    pub fn to_value(&self) -> JsonValue {
        let object = |c: &Components| dynamic_to_json(&DynamicValue::Map(c.clone()));
        let mut out = BTreeMap::new();
        if self.deleted {
            out.insert("deleted".to_string(), JsonValue::Bool(true));
        }
        if !self.set.is_empty() {
            let set = self.set.iter().map(|(id, f)| (id.clone(), object(f)));
            out.insert("set".into(), JsonValue::Object(set.collect()));
        }
        if !self.added.is_empty() {
            out.insert("added".into(), object(&self.added));
        }
        if !self.removed.is_empty() {
            let ids = self.removed.iter().cloned().map(JsonValue::String);
            out.insert("removed".into(), JsonValue::Array(ids.collect()));
        }
        JsonValue::Object(out)
    }

    fn from_value(value: &JsonValue) -> Result<Self, String> {
        let mut out = Self::default();
        let wrong = |key: &str| format!("`{key}` in an override is wrong");
        for (key, value) in value.as_object().ok_or("an override must be an object")? {
            let fail = || wrong(key);
            match key.as_str() {
                "deleted" => out.deleted = value.as_bool().ok_or_else(fail)?,
                "set" => {
                    for (id, fields) in value.as_object().ok_or_else(fail)? {
                        out.set
                            .insert(id.clone(), fields_of(fields).ok_or_else(fail)?);
                    }
                }
                "added" => out.added = fields_of(value).ok_or_else(fail)?,
                "removed" => {
                    for id in value.as_array().ok_or_else(fail)? {
                        out.removed
                            .insert(id.as_str().ok_or_else(fail)?.to_string());
                    }
                }
                _ => return Err(format!("an override has no `{key}`")),
            }
        }
        Ok(out)
    }
}

fn fields_of(value: &JsonValue) -> Option<Components> {
    let fields = value.as_object()?.iter();
    Some(
        fields
            .map(|(k, v)| (k.clone(), dynamic_from_json(v)))
            .collect(),
    )
}

impl Linked {
    /// Reads the objects and links of a file. Every object and instance needs an id of its own.
    pub(crate) fn from_value(root: &JsonValue) -> Result<Self, String> {
        let entities = snapshot_from_value(root)
            .map_err(|e| e.to_string())?
            .entities;
        let mut used = BTreeSet::new();
        let mut unique = |id: Option<u32>| match id {
            Some(id) if used.insert(id) => Ok(id),
            Some(id) => Err(format!("id {id} is used twice")),
            None => Err("an object has no id".to_string()),
        };
        for item in root
            .get("entities")
            .and_then(JsonValue::as_array)
            .unwrap_or(&[])
        {
            unique(item.get("id").and_then(whole))?;
        }
        let (mut instances, mut names) = (Vec::new(), BTreeSet::new());
        let list = root
            .get("instances")
            .map(|v| v.as_array().ok_or("`instances` is no list"));
        for item in list.transpose()?.unwrap_or(&[]) {
            let id = item
                .get("id")
                .and_then(whole)
                .ok_or("an instance has no id")?;
            if !names.insert(id) {
                return Err(format!("instance id {id} is used twice"));
            }
            let fail = |what: &str| format!("`{what}` of instance {id} is wrong");
            let prefab = item.get("prefab").and_then(JsonValue::as_str);
            let mut instance = Self::instance(id, prefab.ok_or_else(|| fail("prefab"))?);
            instance.parent = match item.get("parent") {
                None | Some(JsonValue::Null) => None,
                Some(value) => Some(whole(value).ok_or_else(|| fail("parent"))?),
            };
            for (key, to) in [
                ("position", &mut instance.position as &mut dyn Reflect),
                ("rotation", &mut instance.rotation),
            ] {
                if let Some(value) = item.get(key) {
                    let set = to.apply_dynamic(&dynamic_from_json(value));
                    set.map_err(|_| fail(key))?;
                }
            }
            let part = |key: &str| {
                item.get(key)
                    .and_then(JsonValue::as_object)
                    .into_iter()
                    .flatten()
            };
            for (path, id) in part("ids") {
                instance.ids.insert(path.clone(), unique(whole(id))?);
            }
            for (path, change) in part("overrides") {
                let change = Override::from_value(change)?;
                instance.overrides.insert(path.clone(), change);
            }
            instances.push(instance);
        }
        Ok(Self {
            entities,
            instances,
        })
    }

    pub fn instance(id: u32, prefab: &str) -> Instance {
        Instance {
            id,
            prefab: prefab.to_string(),
            parent: None,
            position: DVec3::ZERO,
            rotation: Quat::IDENTITY,
            ids: BTreeMap::new(),
            overrides: BTreeMap::new(),
        }
    }

    /// The sections of the file, for a scene to add its terrain.
    pub(crate) fn to_value(&self) -> BTreeMap<String, JsonValue> {
        let scene = snapshot_to_value(&WorldSnapshot {
            version: LINKED_VERSION,
            entities: self.entities.clone(),
        });
        let number = |n: u32| JsonValue::Number(n as f64);
        let instances = self.instances.iter().map(|i| {
            let ids = i.ids.iter().map(|(path, id)| (path.clone(), number(*id)));
            let overrides = i
                .overrides
                .iter()
                .map(|(path, o)| (path.clone(), o.to_value()));
            JsonValue::Object(BTreeMap::from([
                ("id".into(), number(i.id)),
                ("prefab".into(), JsonValue::String(i.prefab.clone())),
                ("parent".into(), i.parent.map_or(JsonValue::Null, number)),
                ("position".into(), dynamic_to_json(&i.position.to_dynamic())),
                ("rotation".into(), dynamic_to_json(&i.rotation.to_dynamic())),
                ("ids".into(), JsonValue::Object(ids.collect())),
                ("overrides".into(), JsonValue::Object(overrides.collect())),
            ]))
        });
        let instances = JsonValue::Array(instances.collect());
        let mut root = scene.as_object().cloned().unwrap_or_default();
        root.insert("instances".into(), instances);
        root
    }

    /// Text of a prefab file.
    pub fn to_json(&self) -> String {
        to_json_pretty(&JsonValue::Object(self.to_value()))
    }
}

fn whole(value: &JsonValue) -> Option<u32> {
    let n = value.as_f64()?;
    (n >= 0.0 && n < u32::MAX as f64 && n.fract() == 0.0).then_some(n as u32)
}

/// Components the way a world holds them, so that they can be compared with those of a world.
fn typed(types: &TypeRegistry, components: Components) -> Result<Components, String> {
    let (mut world, mut out) = (World::new(), Components::new());
    let e = world.spawn();
    for (id, mut value) in components {
        // What a component corrects in its values, like a length of one, takes a few rounds to
        // settle to the last digit.
        for _ in 0..8 {
            let set = world.insert_reflected(types, e, &id, &value);
            set.map_err(|e| e.to_string())?;
            let next = world
                .get_reflected(types, e, &id)
                .unwrap_or(DynamicValue::Null);
            if std::mem::replace(&mut value, next) == value {
                break;
            }
        }
        out.insert(id, value);
    }
    Ok(out)
}

fn field<'a>(components: &'a Components, id: &str, name: &str) -> Option<&'a DynamicValue> {
    match components.get(id)? {
        DynamicValue::Map(fields) => fields.get(name),
        _ => None,
    }
}

fn entity_of(value: Option<&DynamicValue>) -> Option<u32> {
    match value? {
        DynamicValue::Entity(Some(e)) if e.is_valid() => Some(e.index),
        _ => None,
    }
}

fn parent_of(components: &Components) -> Option<u32> {
    entity_of(field(components, PARENT, "entity"))
}

fn text_of<'a>(components: &'a Components, id: &str, name: &str) -> Option<&'a str> {
    match field(components, id, name)? {
        DynamicValue::String(text) => Some(text),
        _ => None,
    }
}

fn asset_of(components: &Components) -> Option<&str> {
    text_of(components, INSTANCE, "asset")
}

fn part_of(components: &Components) -> Option<(u32, &str)> {
    let root = entity_of(field(components, PART, "root"))?;
    Some((root, text_of(components, PART, "path")?))
}

fn unmark(components: &mut Components) {
    components.remove(INSTANCE);
    components.remove(PART);
}

/// Tells an object which part it is.
pub fn mark(components: &mut Components, asset: &str, (root, id): (u32, u32), path: String) {
    if id == root {
        let asset = asset.to_string();
        components.insert(INSTANCE.into(), PrefabInstance { asset }.to_dynamic());
    }
    let root = Entity {
        index: root,
        generation: 1,
    };
    components.insert(PART.into(), PrefabPart { root, path }.to_dynamic());
}

/// Changes all references in a value. Without a new one a reference becomes empty.
pub fn map_refs(value: &mut DynamicValue, to: &mut dyn FnMut(Entity) -> Option<Entity>) {
    match value {
        DynamicValue::Entity(Some(e)) => *value = DynamicValue::Entity(to(*e)),
        DynamicValue::List(items) => items.iter_mut().for_each(|v| map_refs(v, to)),
        DynamicValue::Map(map) => map.values_mut().for_each(|v| map_refs(v, to)),
        _ => {}
    }
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            position: DVec3::ZERO,
            rotation: Quat::IDENTITY,
        }
    }
}

impl Pose {
    fn of(components: &Components) -> Self {
        let mut pose = Self::default();
        if let Some(DynamicValue::DVec3(p)) = field(components, TRANSFORM, "position") {
            pose.position = *p;
        }
        if let Some(DynamicValue::Quat(q)) = field(components, TRANSFORM, "rotation") {
            pose.rotation = *q;
        }
        pose
    }

    /// Takes everything that is said in world space into the frame of the instance.
    fn enter(&self, components: &mut Components) {
        let (inv, frame) = (self.rotation.normalize().conjugate(), self.frame());
        Self::turn(components, inv, &|p| {
            let at = TransformComponent::from_position(p);
            frame.local_pose(&at).0.as_dvec3()
        });
    }

    /// The way back.
    fn leave(&self, components: &mut Components) {
        let (turn, frame) = (self.rotation.normalize(), self.frame());
        Self::turn(components, turn, &|p| {
            let mut at = TransformComponent::default();
            at.set_local_pose(&frame, (p.as_vec3(), Quat::IDENTITY));
            at.position
        });
    }

    fn frame(&self) -> TransformComponent {
        TransformComponent {
            position: self.position,
            rotation: self.rotation,
            ..TransformComponent::default()
        }
    }

    fn turn(components: &mut Components, turn: Quat, place: &dyn Fn(DVec3) -> DVec3) {
        let to_world = is_true(field(components, JOINT, "to_world"));
        for (id, names) in [
            (TRANSFORM, ["position", "rotation", ""]),
            (JOINT, ["target_anchor", "rest_rotation", "axis"]),
        ] {
            let Some(DynamicValue::Map(fields)) = components.get_mut(id) else {
                continue;
            };
            // A joint to another object is said in the frames of the two.
            if id == JOINT && !to_world {
                continue;
            }
            for name in names {
                match fields.get_mut(name) {
                    Some(DynamicValue::DVec3(p)) => *p = place(*p),
                    Some(DynamicValue::Quat(q)) => *q = (turn * *q).normalize(),
                    Some(DynamicValue::Vec3(v)) => *v = turn.rotate_vec3(*v),
                    _ => {}
                }
            }
        }
    }
}

fn is_true(value: Option<&DynamicValue>) -> bool {
    matches!(value, Some(DynamicValue::Bool(true)))
}

/// Moving a whole instance rounds the places of its parts, which is no change to them.
fn near(a: DVec3, b: DVec3, reach: f64) -> bool {
    (a - b).length() <= 1e-4 + 1e-6 * reach
}

fn same_turn(a: Quat, b: Quat) -> bool {
    let apart = |s: f32| {
        let d = [a.x - s * b.x, a.y - s * b.y, a.z - s * b.z, a.w - s * b.w];
        d.iter().all(|d| d.abs() <= 1e-4)
    };
    apart(1.0) || apart(-1.0)
}

/// What has to be done to `before` to get `now`.
fn difference(before: &Components, now: &Components) -> Override {
    let mut out = Override::default();
    let gone = before.keys().filter(|id| !now.contains_key(*id));
    out.removed = gone.cloned().collect();
    for (id, now_value) in now {
        let (was, is) = match (before.get(id), now_value) {
            (Some(DynamicValue::Map(was)), DynamicValue::Map(is)) => (was, is),
            (Some(was), is) if was == is => continue,
            _ => {
                out.added.insert(id.clone(), now_value.clone());
                continue;
            }
        };
        let is_posed = id == TRANSFORM || id == JOINT && is_true(is.get("to_world"));
        for (name, value) in is {
            let same = match was.get(name) {
                Some(old) if is_posed && name != "scale" => is_near(old, value),
                Some(old) => is_same(old, value),
                None => false,
            };
            if !same {
                let fields = out.set.entry(id.clone()).or_default();
                fields.insert(name.clone(), value.clone());
            }
        }
    }
    out
}

fn is_near(a: &DynamicValue, b: &DynamicValue) -> bool {
    match (a, b) {
        (DynamicValue::DVec3(a), DynamicValue::DVec3(b)) => near(*a, *b, a.length()),
        (DynamicValue::Quat(a), DynamicValue::Quat(b)) => same_turn(*a, *b),
        (DynamicValue::Vec3(a), DynamicValue::Vec3(b)) => {
            near(a.as_dvec3(), b.as_dvec3(), a.length() as f64)
        }
        _ => is_same(a, b),
    }
}

/// Generations of handles do not count, and there are two ways to write that there is nothing.
fn is_same(a: &DynamicValue, b: &DynamicValue) -> bool {
    use DynamicValue::{Entity, List, Null};
    match (a, b) {
        (Entity(None) | Null, Entity(None) | Null) => true,
        (Entity(Some(a)), Entity(Some(b))) => a.index == b.index,
        (List(a), List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b)),
        _ => a == b,
    }
}
