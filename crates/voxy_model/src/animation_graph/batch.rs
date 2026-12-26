//! Stage all model controllers before publishing a single one.
use super::{ModelAnimationGraph, ModelAsset, Result};
use std::sync::Arc;
use voxy_scene::{NodeId, SceneGraph, SceneId};

#[derive(Debug)]
pub struct ModelGraphBatch {
    scene: SceneId,
    entries: Vec<(NodeId, ModelAnimationGraph)>,
}

impl ModelGraphBatch {
    pub const LIMIT: usize = 128;

    /// A zero step also binds inactive owners for admission and save restoration.
    pub fn prepare(
        scene: &SceneGraph,
        seconds: f64,
        mut resolve: impl FnMut(NodeId) -> Result<Arc<ModelAsset>>,
    ) -> Result<Self> {
        if !seconds.is_finite() || !(0.0..=f64::from(0.1_f32)).contains(&seconds) {
            return Err("Invalid graph fixed step.".into());
        }
        let mut entries = Vec::new();
        for (index, (node, binding)) in scene.components::<ModelAnimationGraph>().enumerate() {
            if index >= Self::LIMIT {
                return Err("Model graph owner limit exceeded.".into());
            }
            if seconds != 0. && !scene.active_in_hierarchy(node).map_err(|e| e.to_string())? {
                continue;
            }
            let speed = ModelAnimationGraph::speed(
                scene
                    .component::<crate::ModelAnimation>(node)
                    .map_err(|e| e.to_string())?,
            )?;
            let asset = resolve(node)?;
            let next = binding.step(&asset, seconds * speed)?;
            entries.push((node, next));
        }
        Ok(Self {
            scene: scene.identity(),
            entries,
        })
    }

    /// Call at the transaction boundary before another system changes the graph.
    pub fn publish(self, scene: &mut SceneGraph) -> Result<()> {
        if self.scene != scene.identity()
            || self.entries.iter().any(|(node, next)| {
                !scene
                    .component::<ModelAnimationGraph>(*node)
                    .ok()
                    .flatten()
                    .is_some_and(|binding| {
                        binding.revision.checked_add(1) == Some(next.revision)
                            && Arc::ptr_eq(&binding.document, &next.document)
                    })
            })
        {
            return Err("A staged animation graph owner changed.".into());
        }
        for (node, next) in self.entries {
            *scene
                .component_mut::<ModelAnimationGraph>(node)
                .map_err(|e| e.to_string())?
                .ok_or("Missing graph owner.")? = next;
        }
        Ok(())
    }
}
