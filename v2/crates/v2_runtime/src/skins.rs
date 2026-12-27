//! Skeletons, state machines and retarget maps of the assets, and the objects that use them.

use crate::EngineContext;
use std::collections::HashMap;
use std::sync::Arc;
use v2_animation::{
    AnimState, AnimationGraph, Graph, Retarget, RetargetMap, Retargeting, Rig, Skin, wants_skeleton,
};
use v2_assets::{ModelData, split_node};
use v2_ecs::{Entity, Inactive, MeshRenderer, Name, Palette, World};
use v2_render::MeshPool;

/// A map between two models, and what it was made of.
#[derive(Debug)]
struct Bound {
    map: Arc<RetargetMap>,
    source: Arc<Rig>,
    target: Arc<Rig>,
    joints: Arc<Retargeting>,
}

/// The last good version of every file. All objects share them.
#[derive(Debug, Default)]
pub(crate) struct Rigs {
    /// By model file. Models in which nothing can move have none.
    rigs: HashMap<String, Option<Arc<Rig>>>,
    /// Model files that can be drawn but not moved, and why.
    useless: HashMap<String, String>,
    graphs: HashMap<String, Arc<Graph>>,
    maps: HashMap<String, Arc<RetargetMap>>,
    /// By map, source and target.
    bound: HashMap<[String; 3], Bound>,
}

impl Rigs {
    pub fn has_graph(&self, key: &str) -> bool {
        self.graphs.contains_key(key)
    }

    pub fn has_map(&self, key: &str) -> bool {
        self.maps.contains_key(key)
    }
}

/// Nothing for a model in which nothing can move.
pub(crate) fn make_rig(model: &ModelData) -> Result<Option<Rig>, String> {
    model.is_animated().then(|| Rig::new(model)).transpose()
}

impl EngineContext {
    /// Remembers the skeleton of a model file that has just been read.
    pub(crate) fn keep_rig(&mut self, file: &str, rig: Result<Option<Rig>, String>) {
        let done = rig.map(|rig| {
            self.rigs.rigs.insert(file.into(), rig.map(Arc::new));
        });
        match &done {
            Ok(()) => self.rigs.useless.remove(file),
            Err(e) => {
                self.rigs.rigs.entry(file.into()).or_default();
                self.rigs.useless.insert(file.into(), e.clone())
            }
        };
        self.note(&format!("{file} (skeleton)"), done);
    }

    /// Skeleton and clips of a model file, if it has any.
    pub fn rig(&mut self, file: &str) -> Option<Arc<Rig>> {
        // A single node of a file is drawn as it is.
        if MeshPool::is_builtin(file) || file.is_empty() || split_node(file).1.is_some() {
            return None;
        }
        if self.is_wanted(file, self.rigs.rigs.contains_key(file)) {
            self.load_mesh(file, None);
        }
        // The file is not read again, but its use is still wrong.
        if let Some(e) = self.rigs.useless.get(file).cloned() {
            self.note(&format!("{file} (skeleton)"), Err(e));
        }
        self.rigs.rigs.get(file).cloned().flatten()
    }

    pub fn graph(&mut self, key: &str) -> Option<Arc<Graph>> {
        if !key.is_empty() && self.is_wanted(key, self.rigs.has_graph(key)) {
            self.load_graph(key);
        }
        self.rigs.graphs.get(key).cloned()
    }

    pub(crate) fn load_graph(&mut self, key: &str) {
        let graph = self.assets.load_text(key).and_then(|t| Graph::parse(&t));
        let done = graph.map(|graph| {
            self.rigs.graphs.insert(key.into(), Arc::new(graph));
        });
        self.note(key, done);
    }

    pub(crate) fn load_map(&mut self, key: &str) {
        let map = self.assets.load_text(key);
        let done = map.and_then(|t| RetargetMap::parse(&t)).map(|map| {
            self.rigs.maps.insert(key.into(), Arc::new(map));
        });
        self.note(key, done);
    }

    /// The model with the clips, and its joints tied to those of the model that is drawn.
    fn retargeting(
        &mut self,
        own: &Retarget,
        target: &str,
    ) -> Option<(Arc<Rig>, Arc<Retargeting>)> {
        let target_rig = self.rig(target)?;
        let source = self.rig(&own.source)?;
        if self.is_wanted(&own.map, self.rigs.has_map(&own.map)) {
            self.load_map(&own.map);
        }
        let map = self.rigs.maps.get(&own.map)?.clone();
        let key = [&own.map, &own.source, target].map(str::to_string);
        let is_same = |b: &&Bound| {
            let rigs = Arc::ptr_eq(&b.source, &source) && Arc::ptr_eq(&b.target, &target_rig);
            rigs && Arc::ptr_eq(&b.map, &map)
        };
        if let Some(bound) = self.rigs.bound.get(&key).filter(is_same) {
            return Some((source, bound.joints.clone()));
        }
        let problem = format!("{} ({} to {target})", own.map, own.source);
        match map.bind(&source.skeleton, &target_rig.skeleton) {
            Ok(joints) => {
                let joints = Arc::new(joints);
                let bound = Bound {
                    map,
                    source: source.clone(),
                    target: target_rig,
                    joints: joints.clone(),
                };
                self.rigs.bound.insert(key, bound);
                self.note(&problem, Ok(()));
                Some((source, joints))
            }
            Err(e) => {
                self.note(&problem, Err(e));
                None
            }
        }
    }

    /// What the files of an object give for its animation. An error is something that only another
    /// component can cure; files that are missing are told by `asset_error`.
    pub fn skin(&mut self, world: &World, entity: Entity) -> Result<Option<Skin>, String> {
        let mesh = world.get::<MeshRenderer>(entity).map_or("", |r| &r.mesh);
        let Some(rig) = self.rig(mesh) else {
            let is_missing =
                self.failures.contains_key(mesh) || self.rigs.useless.contains_key(mesh);
            let is_asked = wants_skeleton(world, entity);
            return match is_asked && !mesh.is_empty() && !is_missing {
                true => Err(format!("model `{mesh}` has no skeleton")),
                false => Ok(None),
            };
        };
        let mut skin = Skin::new(rig);
        if let Some(own) = world.get::<AnimationGraph>(entity)
            && !own.graph.is_empty()
        {
            skin.graph = self.graph(&own.graph);
            skin.is_broken = skin.graph.is_none();
        }
        if let Some(own) = world.get::<Retarget>(entity)
            && !(own.source.is_empty() && own.map.is_empty())
        {
            skin.source = self.retargeting(own, mesh);
            skin.is_broken |= skin.source.is_none();
        }
        Ok(Some(skin))
    }
}

/// Gives animated objects what their files say. Returns what cannot work.
pub(crate) fn sync_skins(world: &mut World, ctx: &mut EngineContext) -> Vec<String> {
    let (mut changes, mut problems) = (Vec::new(), Vec::new());
    let mut still = String::new();
    for (entity, renderer) in world.iter::<MeshRenderer>() {
        let is_asked = wants_skeleton(world, entity);
        // Most objects are not animated, and neighbours are often alike.
        if !is_asked && (renderer.mesh == still || MeshPool::is_builtin(&renderer.mesh)) {
            if world.has::<Skin>(entity) {
                changes.push((entity, None));
            }
            continue;
        }
        let skin = ctx.skin(world, entity).unwrap_or_else(|e| {
            let name = world.get::<Name>(entity).map_or("", |n| &n.value);
            if !world.has::<Inactive>(entity) {
                problems.push(format!("animation of `{name}`: {e}"));
            }
            None
        });
        if skin.is_none() {
            still.clone_from(&renderer.mesh);
        }
        if skin.as_ref() != world.get::<Skin>(entity) {
            changes.push((entity, skin));
        }
    }
    let lost = world.iter::<Skin>().map(|(e, _)| e);
    changes.extend(
        lost.filter(|&e| !world.has::<MeshRenderer>(e))
            .map(|e| (e, None)),
    );
    for (entity, skin) in changes {
        if let Some(skin) = skin {
            world.insert(entity, skin);
        } else {
            world.remove::<Skin>(entity);
            world.remove::<AnimState>(entity);
            world.remove::<Palette>(entity);
        }
    }
    problems
}
