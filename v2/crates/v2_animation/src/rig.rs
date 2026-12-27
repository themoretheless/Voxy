//! Everything of a model that moves it.

use crate::{Clip, Joint, Skeleton, Trs};
use std::collections::HashSet;
use v2_assets::ModelData;
use v2_math::Affine;

/// Name of the clip that is none: the bind pose.
pub const NO_CLIP: &str = "none";

#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    pub skeleton: Skeleton,
    /// What the vertices hang on: a joint, and the way from where they are stored to its space.
    pub bones: Vec<(usize, Affine)>,
    pub clips: Vec<Clip>,
}

impl Rig {
    pub fn new(model: &ModelData) -> Result<Self, String> {
        let bound = model.bound()?;
        let joints = model.skins.iter().flat_map(|s| &s.joints).copied();
        let joints: HashSet<usize> = joints.collect();
        let channels = model.animations.iter().flat_map(|a| &a.channels);
        let used = channels.map(|c| c.node);
        let used = used.chain(bound.bones.iter().map(|b| b.node));
        let mut place: Vec<Option<usize>> = vec![None; model.nodes.len()];
        let mut names: HashSet<String> = HashSet::new();
        names.extend(joints.iter().map(|&j| model.nodes[j].name.clone()));
        let mut found = Vec::new();
        let mut nodes: Vec<usize> = used.chain(joints.iter().copied()).collect();
        nodes.sort_unstable();
        for node in nodes {
            // A joint takes everything above it along.
            let way = std::iter::successors(Some(node), |&i| model.nodes[i].parent);
            let way: Vec<_> = way.take_while(|&i| place[i].is_none()).collect();
            for i in way.into_iter().rev() {
                let from = &model.nodes[i];
                let is_free = !from.name.is_empty() && names.insert(from.name.clone());
                let name = match joints.contains(&i) || is_free {
                    true => from.name.clone(),
                    false => format!("node {i}"),
                };
                place[i] = Some(found.len());
                found.push(Joint {
                    name,
                    parent: from.parent.and_then(|p| place[p]),
                    bind: Trs {
                        translation: from.translation,
                        rotation: from.rotation,
                        scale: from.scale,
                    },
                });
            }
        }
        let skeleton = Skeleton::new(found)?;
        let bone = |bone: &v2_assets::Bone| {
            let way = Affine::from(&bone.inverse_bind);
            let last = bone.inverse_bind.cols.map(|c| c[3]);
            let name = &model.nodes[bone.node].name;
            if last != [0.0, 0.0, 0.0, 1.0] || !way.is_finite() || !way.inverse().is_finite() {
                return Err(format!("the bind matrix of joint `{name}` is of no use"));
            }
            Ok((place[bone.node].unwrap_or_default(), way))
        };
        let bones = bound.bones.iter().map(bone).collect::<Result<_, _>>()?;
        let clips = model.animations.iter();
        let clips =
            clips.map(|a| Clip::new(a, &skeleton, |node| place.get(node).copied().flatten()));
        let clips = clips.collect::<Result<_, _>>()?;
        Ok(Self {
            skeleton,
            bones,
            clips,
        })
    }

    /// The clip that a component means: the first one without a name, none with `NO_CLIP`.
    pub fn clip(&self, name: &str) -> Result<Option<usize>, String> {
        match name {
            "" => return Ok((!self.clips.is_empty()).then_some(0)),
            NO_CLIP => return Ok(None),
            _ => {}
        }
        let mut found = (0..self.clips.len()).filter(|&i| self.clips[i].name == name);
        match (found.next(), found.next()) {
            (Some(clip), None) => Ok(Some(clip)),
            (None, _) => Err(format!("no clip `{name}`")),
            _ => Err(format!("several clips are called `{name}`")),
        }
    }

    pub fn clip_name(&self, clip: Option<usize>) -> &str {
        clip.map_or(NO_CLIP, |i| &self.clips[i].name)
    }

    pub fn sample(&self, clip: Option<usize>, phase: f32, out: &mut Vec<Trs>) {
        match clip {
            Some(clip) => self.clips[clip].sample(&self.skeleton, phase, out),
            None => {
                out.clear();
                out.extend_from_slice(self.skeleton.bind());
            }
        }
    }

    /// What the vertices are multiplied with in a pose.
    pub fn palette(&self, globals: &[Affine], offset: Affine, out: &mut Vec<Affine>) {
        out.clear();
        let place = |(joint, bind): &(usize, Affine)| offset * globals[*joint] * *bind;
        out.extend(self.bones.iter().map(place));
    }
}
