//! The graph player owns transition selection, trigger consumption, sync,
//! clocks and blending. A one-second clip per state provides a timing preview
//! without a rig. With a project model each state node indexes its real clips.
use super::{Document, Result};
use crate::import;
use glam::{Mat4, Vec3};
use std::{path::Path, sync::Arc};
use voxy_animation::{
    AnimationClip, GraphPlayer, Joint, JointTrack, MachineStatus, NodeId, ParamId,
    ParamValue as Value, Playback, Skeleton, Transform,
};
use voxy_assets::{FileInputs, ImportInputs, SourcePath};
use voxy_model::ModelAsset;

pub(super) fn check(doc: &Document) -> Result<()> {
    Preview::new(doc, None).map(drop)
}

pub(super) fn load_model(root: &Path, source: &SourcePath) -> Result<import::EditorAsset> {
    let provider = FileInputs::new(root).map_err(|e| e.to_string())?;
    let mut inputs = ImportInputs::new(import::MODEL_INPUTS, import::MODEL_INPUT_BYTES);
    let asset = import::load_from(
        source,
        &|id, limit| provider.read_optional(id, limit),
        &mut inputs,
    )
    .map_err(|e| e.to_string())?;
    if asset
        .animated
        .as_ref()
        .is_none_or(|m| m.animations.is_empty())
    {
        return Err("This model has no animation clips.".into());
    }
    Ok(asset)
}

fn timing_rig() -> Result<(Skeleton, Arc<AnimationClip>)> {
    let skeleton = Skeleton::new(vec![Joint {
        name: "root".into(),
        parent: None,
        bind_local: Transform::IDENTITY,
        inverse_bind: Mat4::IDENTITY,
    }])
    .map_err(|e| e.to_string())?;
    let clip = AnimationClip::new(
        "Timing",
        1.,
        Playback::Loop,
        vec![JointTrack::default()],
        &skeleton,
    )
    .map_err(|e| e.to_string())?;
    Ok((skeleton, Arc::new(clip)))
}

pub(super) struct Preview {
    player: GraphPlayer,
    machine: NodeId,
    pub(super) running: bool,
    pub(super) params: Vec<(String, ParamId)>,
    pub(super) samples: u64,
    pub(super) model: Option<Arc<ModelAsset>>,
    pub(super) joints: Vec<Vec3>,
    pub(super) angle: f32,
    pub(super) view: Option<Box<super::model_view::ModelView>>,
    pub(super) rig_only: bool,
}

impl Preview {
    pub(super) fn new(doc: &Document, model: Option<Arc<ModelAsset>>) -> Result<Self> {
        let voxy_model::CompiledClipGraph {
            player,
            machine,
            params,
        } = if let Some(model) = &model {
            model.compile_clip_graph(doc)?
        } else {
            let (timer, clip) = timing_rig()?;
            voxy_model::compile_clip_graph(doc, &timer, |_, _| Ok(clip.clone()))?
        };
        Ok(Self {
            player,
            machine,
            running: true,
            params,
            samples: 0,
            model,
            joints: vec![],
            angle: 1.32,
            view: None,
            rig_only: false,
        })
    }

    pub(super) fn status(&self) -> Option<MachineStatus> {
        self.player.machine_status(self.machine)
    }
    pub(super) fn param(&self, id: ParamId) -> Option<Value> {
        self.player.param(id)
    }
    pub(super) fn set(&mut self, id: ParamId, value: Value) -> Result<()> {
        self.player.set_param(id, value).map_err(|e| e.to_string())
    }
    pub(super) fn tick(&mut self, dt: f64) -> Result<()> {
        let frame = self.player.advance(dt).map_err(|e| e.to_string())?;
        self.samples += 1;
        if let Some(m) = &self.model {
            let mut matrices = Vec::<Mat4>::with_capacity(frame.pose.local().len());
            self.joints.clear();
            for (joint, local) in m.skeleton.joints().iter().zip(frame.pose.local()) {
                let parent = joint
                    .parent
                    .map_or(Mat4::IDENTITY, |id| matrices[usize::from(id)]);
                let transform = parent * local.matrix();
                matrices.push(transform);
                self.joints.push(transform.transform_point3(Vec3::ZERO));
            }
            let weight = self.status().map_or(1., |s| s.weight);
            if let Some(view) = &mut self.view {
                view.publish(m, frame, self.samples, weight)
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}
